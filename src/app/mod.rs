//! Composition root: owns app state, runs the window and carries out its actions.

mod dialogs;
mod voice;

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use eframe::egui;

pub use dialogs::{FileDialogs, NativeDialogs};

use crate::hotkeys::{
    Binding, Bindings, GlobalHotkeys, HotkeyAction, HotkeyService, NoHotkeys, known_clash,
    needs_permission,
};
use crate::persist::{FileStore, Loaded, NullStore, Store};
use crate::platform::{Os, ShareSafety, ShareTestResult, ShareTester};
use crate::reading::{Anchors, Command, Jump, Phase, Reading, SpeedLevel};
use crate::script::autosave::Debounce;
use crate::script::watch::{FileWatch, Stamp, remap_section};
use crate::script::{
    ScriptDocument, ScriptError, SectionTopic, section_starts, section_title, section_topics,
};
use crate::settings::{AppState, Appearance, FontSize, MouseActions, Placement, Settings};
use crate::ui::editor::{self, EditorAction, PendingChoice};
use crate::ui::menu_bar::{self, MenuCommand};
use crate::ui::native_menu::{MenuState, NativeMenu};
use crate::ui::player::{self, Player, PlayerView};
use crate::ui::prompter::PrompterEvent;
use crate::ui::{exclusion::ScreenShareExclusion, notices::Notices};
use crate::voice::{ModelDownloads, VoiceService};
use voice::VoiceControl;

/// Longest frame step fed to the Reading, so a stall never jumps the Script far ahead.
const MAX_FRAME_SECONDS: f32 = 0.1;

/// How many frames the focus hotkey keeps asking the OS to bring the window forward.
const FOCUS_FRAMES: u8 = 3;

/// How long all the app's windows must be without focus before the Reading pauses.
/// Moving between the app's own windows passes through a moment with none focused.
const BLUR_GRACE_SECONDS: f64 = 0.25;

/// Tracks a stretch of time in which none of the app's windows has focus.
#[derive(Debug, Default)]
struct BlurWatch {
    since: Option<f64>,
    /// This stretch has already paused the Reading, so playing on isn't undone.
    handled: bool,
    /// The Reading is paused because of this stretch, so coming back may carry on.
    paused: bool,
}

impl BlurWatch {
    /// Updates the stretch and returns when it started, if one is under way.
    fn update(&mut self, app_focused: bool, now: f64) -> Option<f64> {
        if app_focused {
            self.since = None;
            self.handled = false;
        } else if self.since.is_none() {
            self.since = Some(now);
        }
        self.since
    }
}

/// Everything the pause-on-outside-click rule looks at.
#[derive(Debug, Clone, Copy)]
pub struct AutoPause {
    pub app_focused: bool,
    pub unfocused_for: f64,
    pub already_handled: bool,
    pub playing: bool,
    pub click_through: bool,
    pub enabled: bool,
}

/// Pause when the setting is on, the Script is moving, click-through is off (it's
/// meant for clicking behind the window) and focus has been in another app for a
/// moment. Only once per trip away, so playing on from a hotkey isn't undone.
pub fn should_auto_pause(state: AutoPause) -> bool {
    state.enabled
        && state.playing
        && !state.click_through
        && !state.app_focused
        && !state.already_handled
        && state.unfocused_for >= BLUR_GRACE_SECONDS
}

/// Shown when clicking outside pauses the Reading.
const PAUSED_NOTICE: &str = "Paused: you clicked outside.";
/// Shown when coming back carries on.
const RESUMED_NOTICE: &str = "Resumed.";

/// Actions after which a pause from clicking outside is the presenter's to undo, not
/// the app's: playing or pausing, moving the Reading, or changing the Script.
fn touches_the_reading(action: &EditorAction) -> bool {
    matches!(
        action,
        EditorAction::TogglePlay
            | EditorAction::Seek(_)
            | EditorAction::GoToSection(_)
            | EditorAction::Jump(_)
            | EditorAction::Clicker(_)
            | EditorAction::Resume
            | EditorAction::TextChanged
            | EditorAction::New
            | EditorAction::Open
            | EditorAction::OpenPath(_)
    )
}

/// Everything the carry-on-when-back rule looks at.
#[derive(Debug, Clone, Copy)]
pub struct AutoResume {
    /// Focus has just come back to one of the app's windows.
    pub came_back: bool,
    /// The last pause came from clicking outside, not from the presenter.
    pub paused_by_blur: bool,
    /// Nothing has started the Reading again since.
    pub still_paused: bool,
    pub enabled: bool,
}

/// Carry on only after a pause the app made itself: a pause the presenter chose, or a
/// Reading they've already restarted or stopped, is left alone.
pub fn should_auto_resume(state: AutoResume) -> bool {
    state.enabled && state.came_back && state.paused_by_blur && state.still_paused
}

/// Changed settings are written at most this often while the app runs, and always on exit.
const SAVE_INTERVAL: Duration = Duration::from_secs(1);

pub fn run(initial_script: Option<PathBuf>) -> eframe::Result {
    // Settings and models from when the app was called Teleprompter come across first.
    crate::persist::migrate_legacy_folders();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Lectern")
        .with_inner_size(player::DEFAULT_SIZE)
        .with_min_inner_size(player::MIN_SIZE)
        .with_decorations(false)
        .with_transparent(true)
        .with_has_shadow(false)
        .with_resizable(true)
        .with_drag_and_drop(true);
    if let Some(icon) = crate::ui::brand::window_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "Lectern",
        options,
        Box::new(|cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);
            // Cmd/Ctrl + and − size the Prompter text instead of zooming the whole UI.
            cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
            let font_report = crate::ui::fonts::install(&cc.egui_ctx);
            crate::ui::theme::install(&cc.egui_ctx);
            let store: Box<dyn Store> = match FileStore::in_config_dir() {
                Some(store) => Box::new(store),
                None => Box::new(NullStore),
            };
            let voice_ctx = cc.egui_ctx.clone();
            let voice = crate::voice::listen::voice_service(move || voice_ctx.request_repaint());
            let downloads_ctx = cc.egui_ctx.clone();
            let downloads =
                crate::voice::listen::model_downloads(move || downloads_ctx.request_repaint());
            let ctx = cc.egui_ctx.clone();
            let (hotkeys, hotkey_error): (Box<dyn HotkeyService>, _) =
                match GlobalHotkeys::new(move || ctx.request_repaint()) {
                    Ok(service) => (Box::new(service), None),
                    Err(err) => (Box::new(NoHotkeys), Some(err)),
                };
            let mut app = LecternApp::new(Services {
                dialogs: Box::new(NativeDialogs),
                store,
                hotkeys,
                share_safety: Os::current().share_safety(),
                share_tester: crate::platform::share_tester(),
                voice,
                downloads,
            });
            if font_report.unavailable.contains(&app.appearance.font) {
                app.report_error(format!(
                    "The font {} isn't on this computer, so the Script uses Atkinson Hyperlegible.",
                    app.appearance.font.label()
                ));
            }
            if let Some(err) = hotkey_error {
                app.report_error(format!(
                    "Global hotkeys are unavailable ({err}). The app still works with its own controls."
                ));
            }
            match crate::ui::native_menu::NativeMenu::install(&cc.egui_ctx) {
                Ok(menu) => app.menu = Some(menu),
                Err(err) => app.report_error(format!(
                    "The menu bar could not be set up ({err}). The app's own menus still work."
                )),
            }
            if let Some(path) = initial_script {
                app.open_path(&path);
            }
            Ok(Box::new(app))
        }),
    )
}

/// What the app talks to outside itself. Tests pass fakes.
pub struct Services {
    pub dialogs: Box<dyn FileDialogs>,
    pub store: Box<dyn Store>,
    pub hotkeys: Box<dyn HotkeyService>,
    /// How far this OS keeps the windows out of shares.
    pub share_safety: ShareSafety,
    pub share_tester: Box<dyn ShareTester>,
    /// Listens to the presenter for Voice follow.
    pub voice: Box<dyn VoiceService>,
    /// Fetches the speech models Voice follow recognises with.
    pub downloads: Box<dyn ModelDownloads>,
}

/// What to do once unsaved changes have been dealt with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    OpenPicked,
    OpenPath(PathBuf),
    New,
    Quit,
}

pub struct LecternApp {
    document: ScriptDocument,
    /// The editor's text buffer. Copied into the document only when it changes.
    edit_buffer: String,
    reading: Reading,
    appearance: Appearance,
    mouse: MouseActions,
    hotkeys: Bindings,
    clicker: crate::settings::clicker::Clicker,
    player: Player,
    prompter_visible: bool,
    /// From the Prompter window's last layout.
    end_offset: f32,
    anchors: Anchors,
    notices: Notices,
    pending: Option<PendingChoice<Next>>,
    quit_confirmed: bool,
    /// Section to go to once the Prompter has laid out the Script.
    resume_to: Option<usize>,
    exclusion: ScreenShareExclusion,
    dialogs: Box<dyn FileDialogs>,
    store: Box<dyn Store>,
    hotkey_service: Box<dyn HotkeyService>,
    /// What the OS currently has registered, so changes are re-registered once.
    registered_hotkeys: Option<Bindings>,
    share_safety: ShareSafety,
    share_tester: Box<dyn ShareTester>,
    /// Where a running share test will report.
    share_test: Option<mpsc::Receiver<ShareTestResult>>,
    state: AppState,
    /// What was last written, so only real changes are saved.
    saved_settings: Settings,
    saved_state: AppState,
    last_save: Option<Instant>,
    /// The macOS menu bar, once it's set up. Tests and other platforms run without it.
    menu: Option<NativeMenu>,
    /// Frames left in which to keep bringing the window forward.
    focus_frames: u8,
    /// Pause when the presenter clicks into another app.
    pause_on_blur: bool,
    /// Carry on when the presenter comes back after an outside-click pause.
    resume_on_focus: bool,
    /// The talk's target length in seconds, if any.
    target_seconds: Option<u32>,
    /// Whether, and since when, none of the app's windows has had focus.
    blur: BlurWatch,
    /// Where the Prompter was before it was docked under the camera.
    placement_before_camera: Option<Placement>,
    /// Watches the open Script's file for changes made in other apps.
    file_watch: FileWatch,
    /// When the file was last looked at, in egui seconds.
    file_checked_at: f64,
    /// After a reload: the place to go back to once the new layout is known.
    restore_place: Option<Place>,
    /// Save the Script by itself a moment after typing stops.
    autosave: bool,
    autosave_timer: Debounce,
    /// Keep the windows out of screen shares.
    hide_from_shares: bool,
    /// Scrolls the Script with the presenter's voice.
    voice: VoiceControl,
}

/// Where the presenter was in a Script, found again after it's reloaded.
#[derive(Debug, Clone)]
struct Place {
    section: Option<(usize, Option<String>)>,
    paragraphs_in: usize,
}

/// How often the open Script's file is looked at for changes.
const FILE_CHECK_SECONDS: f64 = 1.0;

impl LecternApp {
    /// Starts with the settings and recent Scripts from `services.store`.
    pub fn new(services: Services) -> Self {
        let Services {
            dialogs,
            store,
            hotkeys: hotkey_service,
            share_safety,
            share_tester,
            voice,
            downloads,
        } = services;
        let mut notices = Notices::default();
        let settings = take_notice(store.load_settings(), &mut notices);
        let state = take_notice(store.load_state(), &mut notices);
        for problem in settings.hotkeys.problems() {
            notices.error(format!("Global hotkeys: {problem}"));
        }
        let launch = settings.clone().for_launch();
        let pending = (share_safety.needs_tip() && !state.share_tip_seen)
            .then_some(PendingChoice::ShareTip)
            .or_else(|| {
                store
                    .load_recovery()
                    .map(|text| PendingChoice::RecoverUntitled { text })
            });
        Self {
            document: ScriptDocument::new_untitled(),
            edit_buffer: String::new(),
            reading: Reading::new(launch.speed, launch.countdown),
            pause_on_blur: launch.pause_on_blur,
            resume_on_focus: launch.resume_on_focus,
            target_seconds: launch.target_seconds,
            appearance: launch.appearance,
            mouse: launch.mouse,
            hotkeys: launch.hotkeys,
            clicker: launch.clicker,
            player: Player::with_layout(state.layout),
            prompter_visible: true,
            end_offset: 0.0,
            anchors: Anchors::default(),
            notices,
            pending,
            quit_confirmed: false,
            resume_to: None,
            exclusion: ScreenShareExclusion::default(),
            dialogs,
            store,
            hotkey_service,
            registered_hotkeys: None,
            share_safety,
            share_tester,
            share_test: None,
            saved_state: state.clone(),
            state,
            saved_settings: settings,
            last_save: None,
            menu: None,
            focus_frames: 0,
            blur: BlurWatch::default(),
            placement_before_camera: None,
            file_watch: FileWatch::default(),
            file_checked_at: f64::NEG_INFINITY,
            restore_place: None,
            autosave: launch.autosave,
            autosave_timer: Debounce::default(),
            hide_from_shares: launch.hide_from_shares,
            voice: VoiceControl::new(
                voice,
                downloads,
                launch.voice_model.map(|path| {
                    crate::voice::models::relocated(
                        &path,
                        crate::voice::models::models_dir().as_deref(),
                    )
                }),
            ),
        }
    }

    pub fn state(&self) -> &AppState {
        &self.state
    }

    /// The settings as they stand now.
    pub fn settings(&self) -> Settings {
        Settings {
            appearance: self.appearance.clone(),
            speed: self.reading.speed(),
            countdown: self.reading.countdown_enabled(),
            pause_on_blur: self.pause_on_blur,
            resume_on_focus: self.resume_on_focus,
            target_seconds: self.target_seconds,
            autosave: self.autosave,
            hide_from_shares: self.hide_from_shares,
            voice_model: self.voice.model().map(Path::to_owned),
            mouse: self.mouse,
            hotkeys: self.hotkeys.clone(),
            clicker: self.clicker.clone(),
        }
    }

    pub fn hotkeys(&self) -> &Bindings {
        &self.hotkeys
    }

    pub fn prompter_visible(&self) -> bool {
        self.prompter_visible
    }

    /// How safe the windows are from shares, the presenter's choice included.
    pub fn share_safety(&self) -> ShareSafety {
        self.share_safety.with_hiding(self.hide_from_shares)
    }

    pub fn share_test_running(&self) -> bool {
        self.share_test.is_some()
    }

    /// Starts "Test my share". The result arrives through [`Self::poll_share_test`].
    fn start_share_test(&mut self) {
        if self.share_test.is_some() || !self.share_tester.available() {
            return;
        }
        if !self.hide_from_shares {
            self.notices.info(
                "Share test: Hide from Screen Sharing is off, so the Prompter can be captured, \
                 on purpose. Turn it on to keep it out of your share.",
            );
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.share_test = Some(receiver);
        self.share_tester.start(Box::new(move |result| {
            // The app may have quit before the test finished; nothing is waiting then.
            let _ = sender.send(result);
        }));
    }

    /// Turns a finished share test into a notice.
    pub fn poll_share_test(&mut self) {
        let Some(receiver) = &self.share_test else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => Err(crate::platform::ShareTestError::Failed(
                "the test stopped without an answer".into(),
            )),
        };
        self.share_test = None;
        let (good, text) = crate::platform::describe(&result);
        if good {
            self.notices.info(text);
        } else {
            self.notices.error(text);
        }
    }

    /// Shows an error on the notice bar.
    pub fn report_error(&mut self, text: impl Into<String>) {
        self.notices.error(text);
    }

    /// Registers the hotkeys with the OS if they changed, then carries out any that fired.
    pub fn run_hotkeys(&mut self) {
        if self.registered_hotkeys.as_ref() != Some(&self.hotkeys) {
            let refused = self.hotkey_service.register(&self.hotkeys);
            if let Some(text) = crate::hotkeys::refused_notice(&refused) {
                self.notices.error(text);
            }
            self.registered_hotkeys = Some(self.hotkeys.clone());
        }
        for action in self.hotkey_service.poll() {
            self.hotkey(action);
        }
    }

    /// Carries out a global hotkey's action.
    pub fn hotkey(&mut self, action: HotkeyAction) {
        if action != HotkeyAction::Focus {
            self.blur.paused = false;
        }
        let command = match action {
            HotkeyAction::PlayPause => Command::TogglePlay,
            HotkeyAction::Faster => Command::Faster,
            HotkeyAction::Slower => Command::Slower,
            HotkeyAction::PreviousParagraph => Command::Jump(Jump::PreviousParagraph),
            HotkeyAction::NextParagraph => Command::Jump(Jump::NextParagraph),
            HotkeyAction::PreviousSection => Command::Jump(Jump::PreviousSection),
            HotkeyAction::NextSection => Command::Jump(Jump::NextSection),
            HotkeyAction::ToggleClickThrough => {
                self.appearance.click_through = !self.appearance.click_through;
                return;
            }
            HotkeyAction::TogglePrompter => {
                self.prompter_visible = !self.prompter_visible;
                return;
            }
            HotkeyAction::Focus => {
                self.request_focus();
                return;
            }
        };
        self.reading.apply(command, &self.anchors, self.end_offset);
    }

    /// Brings the Prompter to the front with the keyboard, showing it if it was hidden.
    /// Click-through stays as it was: it only lets the mouse through, so keys still work.
    pub fn request_focus(&mut self) {
        self.prompter_visible = true;
        self.focus_frames = FOCUS_FRAMES;
        self.player.flash_focus();
    }

    /// Whether the window is still being brought forward.
    pub fn focus_pending(&self) -> bool {
        self.focus_frames > 0
    }

    /// Sends the window commands that bring it forward. Repeated for a few frames,
    /// because a minimised window has to be restored before it can take focus.
    fn bring_forward(&mut self, ctx: &egui::Context) {
        if self.focus_frames == 0 {
            return;
        }
        self.focus_frames -= 1;
        let root = egui::ViewportId::ROOT;
        ctx.send_viewport_cmd_to(root, egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd_to(root, egui::ViewportCommand::Visible(true));
        // On macOS this also activates the app, taking focus from whichever app had it.
        ctx.send_viewport_cmd_to(root, egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    /// Rebinds `action`, first explaining a permission the binding needs.
    fn request_hotkey(&mut self, action: HotkeyAction, binding: Option<Binding>) {
        match binding {
            Some(binding) if needs_permission(binding) => {
                self.pending = Some(PendingChoice::HotkeyPermission { action, binding });
            }
            _ => self.set_hotkey(action, binding),
        }
    }

    fn set_hotkey(&mut self, action: HotkeyAction, binding: Option<Binding>) {
        match self.hotkeys.set(action, binding) {
            Ok(()) => {
                if let Some(what) = binding.and_then(known_clash) {
                    self.notices.info(format!(
                        "{} is also used for {what}. If it doesn't work, choose another.",
                        binding.map(Binding::label).unwrap_or_default()
                    ));
                }
            }
            Err(err) => self.notices.error(err.to_string()),
        }
    }

    /// Writes settings and remembered state that changed since the last save.
    /// A failed save becomes a notice; it is retried on the next change.
    pub fn persist(&mut self) {
        let settings = self.settings();
        if settings != self.saved_settings {
            if let Err(err) = self.store.save_settings(&settings) {
                self.notices.error(err.to_string());
            }
            self.saved_settings = settings;
        }
        if self.state != self.saved_state {
            if let Err(err) = self.store.save_state(&self.state) {
                self.notices.error(err.to_string());
            }
            self.saved_state = self.state.clone();
        }
    }

    fn persist_now_and_then(&mut self, now: Instant) {
        let due = self
            .last_save
            .is_none_or(|last| now.duration_since(last) >= SAVE_INTERVAL);
        if due {
            self.persist();
            self.last_save = Some(now);
        }
    }

    /// Takes in the Prompter's latest layout: clamps the Reading to it, finishes a pending
    /// Resume, and remembers which Section the presenter is in.
    pub fn apply_layout(&mut self, end_offset: f32, anchors: Anchors) {
        self.end_offset = end_offset;
        self.anchors = anchors;
        self.reading.clamp_to(end_offset);
        if self.anchors.paragraphs.is_empty() {
            return;
        }
        if let Some(section) = self.resume_to.take()
            && let Some(offset) = self.anchors.section_offset(section)
        {
            self.reading.seek(offset, end_offset);
        }
        if let Some(place) = self.restore_place.take() {
            let section = place.section.and_then(|(index, title)| {
                remap_section(title.as_deref(), index, &self.section_titles())
            });
            if let Some(offset) = self.anchors.place_offset(section, place.paragraphs_in) {
                self.reading.seek(offset, end_offset);
            }
        }
        let mut deciding = matches!(self.pending, Some(PendingChoice::Resume { .. }));
        if deciding && (self.reading.is_animating() || self.reading.offset() > 0.0) {
            // Started from here, or moved: that's a "no thanks" to resuming.
            self.pending = None;
            deciding = false;
        }
        if let (Some(path), false) = (self.document.path(), deciding) {
            let section = self.anchors.section_at(self.reading.offset());
            self.state.set_section(path, section);
        }
    }

    /// Section titles, in order, for the Section picker.
    pub fn section_titles(&self) -> Vec<String> {
        let blocks = self.document.blocks();
        (0..section_starts(blocks).len())
            .map(|i| section_title(blocks, i).unwrap_or_else(|| format!("Section {}", i + 1)))
            .collect()
    }

    /// Sections with heading levels for the left-side topic navigation.
    pub fn section_topics(&self) -> Vec<SectionTopic> {
        section_topics(self.document.blocks())
    }

    pub fn document(&self) -> &ScriptDocument {
        &self.document
    }

    pub fn reading(&self) -> &Reading {
        &self.reading
    }

    pub fn appearance(&self) -> &Appearance {
        &self.appearance
    }

    pub fn mouse(&self) -> MouseActions {
        self.mouse
    }

    pub fn notices(&self) -> &Notices {
        &self.notices
    }

    pub fn pending(&self) -> Option<&PendingChoice<Next>> {
        self.pending.as_ref()
    }

    pub fn quit_confirmed(&self) -> bool {
        self.quit_confirmed
    }

    pub fn handle(&mut self, action: EditorAction) {
        if touches_the_reading(&action) {
            // The presenter took over, so coming back won't carry on by itself.
            self.blur.paused = false;
        }
        match action {
            EditorAction::Open => self.request(Next::OpenPicked),
            EditorAction::OpenPath(path) => self.request(Next::OpenPath(path)),
            EditorAction::New => self.request(Next::New),
            EditorAction::Quit => self.request(Next::Quit),
            EditorAction::Save => {
                self.save();
            }
            EditorAction::SaveAs => {
                self.save_as();
            }
            EditorAction::TextChanged => {
                self.document.set_text(self.edit_buffer.clone());
                self.autosave_timer.note_edit();
            }
            EditorAction::SetAutosave(enabled) => self.autosave = enabled,
            EditorAction::SetHideFromShares(hide) => {
                if hide != self.hide_from_shares {
                    self.hide_from_shares = hide;
                    if hide {
                        self.notices.info("Hidden from screen sharing again.");
                    } else {
                        self.notices
                            .info("Lectern is now visible in screen shares and recordings.");
                    }
                }
            }
            EditorAction::SetVoiceFollow(on) => self.set_voice_follow(on),
            EditorAction::ChooseVoiceModel => {
                self.choose_voice_model();
            }
            EditorAction::SelectVoiceModel(model) => {
                self.voice
                    .select(model, &mut self.reading, &mut self.notices);
            }
            EditorAction::CancelModelDownload => self.voice.cancel_download(&mut self.notices),
            EditorAction::RestoreRecovery => {
                if let Some(PendingChoice::RecoverUntitled { text }) = self.pending.take() {
                    self.replace_document(ScriptDocument::new_untitled());
                    self.edit_buffer = text.clone();
                    self.document.set_text(text);
                }
            }
            EditorAction::DiscardRecovery => {
                if matches!(self.pending, Some(PendingChoice::RecoverUntitled { .. })) {
                    self.pending = None;
                }
                self.store.clear_recovery();
            }
            EditorAction::TogglePlay => self.reading.toggle_play(),
            EditorAction::Faster => self.reading.faster(),
            EditorAction::Slower => self.reading.slower(),
            EditorAction::SetSpeed(level) => self.reading.set_speed(SpeedLevel::new(level)),
            EditorAction::Seek(fraction) => self.reading.seek_fraction(fraction, self.end_offset),
            EditorAction::GoToSection(index) => {
                if let Some(offset) = self.anchors.section_offset(index) {
                    self.reading.seek(offset, self.end_offset);
                }
            }
            EditorAction::SetCountdown(enabled) => self.reading.set_countdown_enabled(enabled),
            EditorAction::SetPauseOnBlur(enabled) => self.pause_on_blur = enabled,
            EditorAction::SetResumeOnFocus(enabled) => self.resume_on_focus = enabled,
            EditorAction::Jump(jump) => self.reading.jump(jump, &self.anchors, self.end_offset),
            EditorAction::FontLarger => {
                self.appearance.font_size = self.appearance.font_size.larger()
            }
            EditorAction::FontSmaller => {
                self.appearance.font_size = self.appearance.font_size.smaller()
            }
            EditorAction::FontReset => self.appearance.font_size = FontSize::DEFAULT,
            EditorAction::SetAppearance(appearance) => {
                let docking = appearance.placement == Placement::UnderCamera;
                if docking && self.appearance.placement != Placement::UnderCamera {
                    self.placement_before_camera = Some(self.appearance.placement);
                }
                self.appearance = appearance;
            }
            EditorAction::ToggleUnderCamera => self.toggle_under_camera(),
            EditorAction::SetTarget(target) => self.target_seconds = target,
            EditorAction::FitSpeedToTarget => self.fit_speed_to_target(),
            EditorAction::Clicker(action) => self.clicker_action(action),
            EditorAction::SetClicker(clicker) => self.clicker = clicker,
            EditorAction::SetClickerKey(action, key) => {
                let reserved = crate::ui::clicker::reserved();
                if let Err(err) = self.clicker.set_custom(action, key, &reserved) {
                    self.notices.error(err.to_string());
                }
            }
            EditorAction::SetMouse(mouse) => self.mouse = mouse,
            EditorAction::SetHotkey(action, binding) => self.request_hotkey(action, binding),
            EditorAction::ResetHotkeys => self.hotkeys = Bindings::default(),
            EditorAction::SetPrompterVisible(visible) => self.prompter_visible = visible,
            EditorAction::ShowShareTip => self.pending = Some(PendingChoice::ShareTip),
            EditorAction::DismissShareTip => {
                self.pending = None;
                self.state.share_tip_seen = true;
            }
            EditorAction::TestShare => self.start_share_test(),
            EditorAction::AllowPermission => {
                if let Some(PendingChoice::HotkeyPermission { action, binding }) =
                    self.pending.take()
                {
                    self.set_hotkey(action, Some(binding));
                }
            }
            EditorAction::SaveThenContinue => self.resolve_unsaved(true),
            EditorAction::DiscardThenContinue => self.resolve_unsaved(false),
            EditorAction::OpenLossy => self.open_lossy(),
            EditorAction::ReloadFromDisk => {
                if matches!(self.pending, Some(PendingChoice::ChangedOnDisk { .. })) {
                    self.pending = None;
                }
                self.reload_from_disk();
            }
            EditorAction::Resume => {
                if let Some(PendingChoice::Resume { section, .. }) = self.pending.take() {
                    self.resume_to = Some(section);
                }
            }
            EditorAction::ClearRecent => self.state.clear_recent(),
            EditorAction::CancelChoice => self.pending = None,
        }
    }

    /// Replaces the editor text, as typing would.
    pub fn edit(&mut self, text: &str) {
        self.edit_buffer = text.to_owned();
        self.handle(EditorAction::TextChanged);
    }

    /// Runs `next` now, or first asks about unsaved changes.
    fn request(&mut self, next: Next) {
        if self.autosave && self.document.is_dirty() && self.document.path().is_some() {
            // Auto-save covers it: save now rather than ask.
            if !self.save() {
                return;
            }
        }
        if self.document.is_dirty() {
            self.pending = Some(PendingChoice::UnsavedChanges {
                name: self.document.display_name(),
                then: next,
            });
        } else {
            self.perform(next);
        }
    }

    fn perform(&mut self, next: Next) {
        match next {
            Next::OpenPicked => {
                if let Some(path) = self.dialogs.pick_script() {
                    self.open_path(&path);
                }
            }
            Next::OpenPath(path) => self.open_path(&path),
            Next::New => self.replace_document(ScriptDocument::new_untitled()),
            Next::Quit => self.quit_confirmed = true,
        }
    }

    fn resolve_unsaved(&mut self, save_first: bool) {
        let Some(PendingChoice::UnsavedChanges { then, .. }) = self.pending.take() else {
            return;
        };
        if !save_first {
            if self.document.path().is_none() {
                // "Don't save" on an untitled Script: nothing to keep for next time.
                self.store.clear_recovery();
            }
            self.perform(then);
        } else if self.save() {
            self.perform(then);
        }
    }

    /// Opens the Script at `path`. A failure becomes a notice and keeps the current Script.
    pub fn open_path(&mut self, path: &Path) {
        // One spelling per file, so the recent list and saved positions match up.
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
        match ScriptDocument::load(&path) {
            Ok(document) => self.opened(document),
            Err(ScriptError::InvalidEncoding { path }) => {
                self.pending = Some(PendingChoice::OpenLossy { path });
            }
            Err(err) if !path.exists() && self.state.recent.contains(&path) => {
                self.state.forget(&path);
                self.notices
                    .error(format!("{err} It has been removed from Open Recent."));
            }
            Err(err) => self.notices.error(err.to_string()),
        }
    }

    /// Shows a freshly opened Script, adds it to the recent list and offers to resume.
    fn opened(&mut self, document: ScriptDocument) {
        self.replace_document(document);
        let Some(path) = self.document.path().map(Path::to_owned) else {
            return;
        };
        if let Some(choice) = self.resume_choice(&path) {
            self.pending = Some(choice);
        }
        self.state.opened(&path);
    }

    /// Offers to resume when the presenter left the Script past its start last time.
    fn resume_choice(&self, path: &Path) -> Option<PendingChoice<Next>> {
        let section = self.state.section(path)?;
        let blocks = self.document.blocks();
        let starts_at_block = *section_starts(blocks).get(section)?;
        if starts_at_block == 0 {
            // That Section is the very top: nothing to resume.
            return None;
        }
        let title = section_title(blocks, section)?;
        Some(PendingChoice::Resume { title, section })
    }

    fn open_lossy(&mut self) {
        let Some(PendingChoice::OpenLossy { path }) = self.pending.take() else {
            return;
        };
        match ScriptDocument::load_lossy(&path) {
            Ok(document) => {
                self.opened(document);
                self.notices.info(
                    "Some characters could not be read and were replaced. Saving writes UTF-8.",
                );
            }
            Err(err) => self.notices.error(err.to_string()),
        }
    }

    fn replace_document(&mut self, document: ScriptDocument) {
        self.reading.reset_elapsed();
        self.blur.paused = false;
        self.file_watch = FileWatch::new(document.path().and_then(Stamp::of));
        self.restore_place = None;
        self.edit_buffer = document.text().to_owned();
        self.document = document;
        self.reading = Reading::new(self.reading.speed(), self.reading.countdown_enabled());
        self.reading.set_voice_follow(self.voice.is_on());
        self.end_offset = 0.0;
        self.anchors = Anchors::default();
        self.resume_to = None;
    }

    /// Saves to the Script's own file, or asks where if it has none. True when saved.
    fn save(&mut self) -> bool {
        if self.document.path().is_none() {
            return self.save_as();
        }
        let result = self.document.save();
        self.note_own_write();
        self.report_save(result)
    }

    /// Saves a moment after typing stops: to the Script's file, or for an untitled
    /// Script to a recovery copy that's offered back at the next launch.
    fn run_autosave(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        self.autosave_tick(now);
        if let Some(due) = self.autosave_timer.due_in(now)
            && self.autosave
        {
            ctx.request_repaint_after(Duration::from_secs_f64(due + 0.05));
        }
    }

    /// One look at the auto-save timer at `now` (seconds).
    pub fn autosave_tick(&mut self, now: f64) {
        let due = self.autosave_timer.tick(now, self.document.is_dirty());
        if !(due && self.autosave) {
            return;
        }
        if self.document.path().is_some() {
            let result = self.document.save();
            self.note_own_write();
            self.report_save(result);
        } else if let Err(err) = self.store.save_recovery(self.document.text()) {
            self.notices.error(err.to_string());
        }
    }

    /// The app just wrote the Script's file: that isn't a change to reload.
    fn note_own_write(&mut self) {
        self.file_watch
            .note_write(self.document.path().and_then(Stamp::of));
    }

    /// Looks at the Script's file about once a second, from the UI loop.
    fn watch_file(&mut self, ctx: &egui::Context) {
        if self.document.path().is_none() {
            return;
        }
        let now = ctx.input(|i| i.time);
        if now - self.file_checked_at >= FILE_CHECK_SECONDS {
            self.check_file(now);
        }
        ctx.request_repaint_after(Duration::from_secs_f64(FILE_CHECK_SECONDS));
    }

    /// Reloads the Script if another app changed its file, or asks first when there are
    /// unsaved edits here.
    pub fn check_file(&mut self, now: f64) {
        self.file_checked_at = now;
        let Some(path) = self.document.path() else {
            return;
        };
        if !self.file_watch.poll(Stamp::of(path), now) {
            return;
        }
        if self.document.is_dirty() {
            if matches!(self.pending, None | Some(PendingChoice::Resume { .. })) {
                self.pending = Some(PendingChoice::ChangedOnDisk {
                    name: self.document.display_name(),
                });
            }
        } else {
            self.reload_from_disk();
        }
    }

    /// Loads the Script's file again, keeping the Reading where it was: the same Section
    /// (found by its title) and paragraph.
    fn reload_from_disk(&mut self) {
        let Some(path) = self.document.path().map(Path::to_owned) else {
            return;
        };
        let document = match ScriptDocument::load(&path) {
            Ok(document) => document,
            Err(err) => {
                self.notices.error(err.to_string());
                return;
            }
        };
        let (section, paragraphs_in) = self.anchors.place_at(self.reading.offset());
        let blocks = self.document.blocks();
        self.restore_place = Some(Place {
            section: section.map(|s| (s, section_title(blocks, s))),
            paragraphs_in,
        });
        self.file_watch.note_write(Stamp::of(&path));
        self.edit_buffer = document.text().to_owned();
        self.document = document;
        self.notices.info(format!(
            "Reloaded \"{}\": it changed in another app.",
            self.document.display_name()
        ));
    }

    /// Saves to a new file chosen by the presenter. True when saved.
    fn save_as(&mut self) -> bool {
        let default_name = match self.document.path() {
            Some(_) => self.document.display_name(),
            None => "Untitled.md".to_owned(),
        };
        let Some(path) = self.dialogs.pick_save_path(&default_name) else {
            return false;
        };
        let result = self.document.save_as(&path);
        self.note_own_write();
        let saved = self.report_save(result);
        if saved && let Some(path) = self.document.path().map(Path::to_owned) {
            self.state.opened(&path);
            // The untitled Script has a home now.
            self.store.clear_recovery();
        }
        saved
    }

    fn report_save(&mut self, result: Result<(), ScriptError>) -> bool {
        match result {
            Ok(()) => true,
            Err(err) => {
                self.notices.error(err.to_string());
                false
            }
        }
    }

    /// Turns what happened in the Prompter window into app actions.
    pub fn handle_prompter(&mut self, event: PrompterEvent) {
        let action = match event {
            PrompterEvent::TogglePlay => EditorAction::TogglePlay,
            PrompterEvent::FontLarger => EditorAction::FontLarger,
            PrompterEvent::FontSmaller => EditorAction::FontSmaller,
            PrompterEvent::FontReset => EditorAction::FontReset,
            PrompterEvent::Dropped(path) => EditorAction::OpenPath(path),
            PrompterEvent::Moved(point) => {
                self.appearance.placement = Placement::Custom(point);
                return;
            }
            PrompterEvent::Mouse(input) => {
                for command in self.mouse.commands(input) {
                    self.reading.apply(command, &self.anchors, self.end_offset);
                }
                return;
            }
            PrompterEvent::PlacementReset => {
                self.appearance.placement = Placement::TopCenter;
                self.notices.info(
                    "The Prompter's saved spot is off screen, so it moved to the top centre.",
                );
                return;
            }
        };
        self.handle(action);
    }

    /// Whether the Script follows the presenter's voice.
    pub fn voice_follow(&self) -> bool {
        self.voice.is_on()
    }

    /// Turns Voice follow on or off. With no speech model yet, the default one is
    /// downloaded first.
    fn set_voice_follow(&mut self, on: bool) {
        self.voice.set_on(on, &mut self.reading, &mut self.notices);
    }

    /// Asks for the presenter's own Whisper model file. True when one was chosen.
    fn choose_voice_model(&mut self) -> bool {
        match self.dialogs.pick_voice_model() {
            Some(path) => {
                self.voice
                    .set_model(path, &mut self.reading, &mut self.notices);
                true
            }
            None => false,
        }
    }

    /// Sets the speed that scrolls the rest of the Script in the time left before the
    /// target length.
    fn fit_speed_to_target(&mut self) {
        use crate::reading::pace::{fit_speed, minutes_seconds};
        let Some(target) = self.target_seconds else {
            return;
        };
        let left = target as f32 - self.reading.elapsed();
        let remaining_px = self.end_offset - self.reading.offset();
        let font = self.appearance.font_size.points();
        match fit_speed(remaining_px, left, font) {
            Some(level) => {
                self.reading.set_speed(level);
                self.notices.info(format!(
                    "Speed set to {} to finish in {}.",
                    level.get(),
                    minutes_seconds(left)
                ));
            }
            None if left <= 0.0 => self.notices.info("You're already past the target length."),
            None => self
                .notices
                .info("Open a Script first, then fit the speed."),
        }
    }

    /// What a clicker button does.
    fn clicker_action(&mut self, action: crate::settings::clicker::ClickerAction) {
        use crate::settings::clicker::ClickerAction as A;
        match action {
            A::NextParagraph => self.handle(EditorAction::Jump(Jump::NextParagraph)),
            A::PreviousParagraph => self.handle(EditorAction::Jump(Jump::PreviousParagraph)),
            A::PlayPause => self.handle(EditorAction::TogglePlay),
            A::Pause => self.reading.pause(),
            A::Resume => self.reading.play(),
            A::PlayFromTop => {
                self.reading.jump(Jump::Top, &self.anchors, self.end_offset);
                self.reading.reset_elapsed();
                self.reading.play();
            }
        }
    }

    /// Docks the Prompter under the camera, or puts it back where it was before.
    fn toggle_under_camera(&mut self) {
        self.appearance.placement = if self.appearance.placement == Placement::UnderCamera {
            self.placement_before_camera
                .take()
                .unwrap_or(Placement::TopCenter)
        } else {
            self.placement_before_camera = Some(self.appearance.placement);
            Placement::UnderCamera
        };
    }

    /// Pauses the Reading once the presenter has clicked into another app.
    fn watch_focus(&mut self, ctx: &egui::Context) {
        let focused = |id| ctx.input_for(id, |i| i.viewport().focused) == Some(true);
        let popups = self.player.popups();
        let app_focused = focused(egui::ViewportId::ROOT)
            || (popups.script && focused(player::script_viewport_id()))
            || (popups.settings && focused(player::settings_viewport_id()));
        let now = ctx.input(|i| i.time);
        self.on_focus(app_focused, now);
        if !app_focused && self.reading.is_animating() && !self.blur.handled {
            ctx.request_repaint_after(Duration::from_secs_f64(BLUR_GRACE_SECONDS));
        }
    }

    /// Notes whether any of the app's windows has focus at `now` (seconds), pausing the
    /// Reading the first time it's been away long enough.
    pub fn on_focus(&mut self, app_focused: bool, now: f64) {
        let came_back = app_focused && self.blur.since.is_some();
        let resume = should_auto_resume(AutoResume {
            came_back,
            paused_by_blur: self.blur.paused,
            still_paused: matches!(self.reading.phase(), Phase::Paused | Phase::Idle),
            enabled: self.resume_on_focus,
        });
        if came_back {
            self.blur.paused = false;
        }
        if resume {
            self.reading.play();
            self.notices.dismiss_matching(PAUSED_NOTICE);
            self.notices.info(RESUMED_NOTICE);
        }
        let since = self.blur.update(app_focused, now);
        let pause = should_auto_pause(AutoPause {
            app_focused,
            unfocused_for: since.map_or(0.0, |since| now - since),
            already_handled: self.blur.handled,
            playing: self.reading.is_animating(),
            click_through: self.appearance.click_through,
            enabled: self.pause_on_blur,
        });
        if pause {
            self.blur.handled = true;
            self.blur.paused = true;
            self.reading.pause();
            self.notices.dismiss_matching(RESUMED_NOTICE);
            let how = if self.resume_on_focus {
                "Click back to resume."
            } else {
                "Press Space or Play to go on."
            };
            self.notices.info(format!("{PAUSED_NOTICE} {how}"));
        }
    }

    /// Carries out what was picked in the menu bar, then updates its checkmarks.
    fn run_menu_bar(&mut self, ctx: &egui::Context) {
        let Some(menu) = self.menu.as_mut() else {
            return;
        };
        let commands = menu.poll();
        for command in commands {
            self.menu_command(ctx, command);
        }
        let state = MenuState {
            topics: self.player.topics_shown(),
            presenting: self.player.presenting(),
            preview: editor::preview_shown(ctx),
            preview_available: self.document.format() == crate::script::ScriptFormat::Markdown,
            mirror: self.appearance.mirror,
            always_on_top: self.appearance.always_on_top,
            under_camera: self.appearance.placement == Placement::UnderCamera,
            hide_from_shares: self.hide_from_shares,
            typing: self.player.typing(),
            recent: self.state.recent.paths().to_vec(),
        };
        if let Some(menu) = self.menu.as_mut() {
            menu.sync(&state);
        }
    }

    /// One menu-bar command: the same action as the matching button or key.
    pub fn menu_command(&mut self, ctx: &egui::Context, command: MenuCommand) {
        if let Some(action) = menu_bar::editor_action(command, self.state.recent.paths()) {
            self.handle(action);
            return;
        }
        match command {
            MenuCommand::Mirror => {
                let mut appearance = self.appearance.clone();
                appearance.mirror = !appearance.mirror;
                self.handle(EditorAction::SetAppearance(appearance));
            }
            MenuCommand::AlwaysOnTop => {
                let mut appearance = self.appearance.clone();
                appearance.always_on_top = !appearance.always_on_top;
                self.handle(EditorAction::SetAppearance(appearance));
            }
            MenuCommand::HideFromShares => {
                self.handle(EditorAction::SetHideFromShares(!self.hide_from_shares));
            }
            MenuCommand::Focus => self.request_focus(),
            other => self.player.menu_command(ctx, other),
        }
    }

    fn handle_close_request(&mut self, ctx: &egui::Context) {
        let close_requested = ctx.input(|i| i.viewport().close_requested());
        if close_requested && !self.quit_confirmed {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.handle(EditorAction::Quit);
        }
        if self.quit_confirmed {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for LecternApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let dt = ctx.input(|i| i.stable_dt).min(MAX_FRAME_SECONDS);
        self.reading
            .tick(dt, self.appearance.font_size.points(), self.end_offset);

        crate::ui::fonts::set_current(&ctx, self.appearance.font);
        self.run_menu_bar(&ctx);
        let topics = self.section_topics();
        let view = PlayerView {
            document: &self.document,
            reading: &self.reading,
            appearance: &self.appearance,
            mouse: self.mouse,
            hotkeys: &self.hotkeys,
            clicker: &self.clicker,
            pause_on_blur: self.pause_on_blur,
            resume_on_focus: self.resume_on_focus,
            target_seconds: self.target_seconds,
            autosave: self.autosave,
            visible: self.prompter_visible,
            share: editor::ShareView {
                safety: self.share_safety(),
                test_available: self.share_tester.available(),
                test_running: self.share_test.is_some(),
            },
            share_badge: self.share_safety().badge(),
            pending: self.pending.as_ref(),
            recent: self.state.recent.paths(),
            topics: &topics,
            section_offsets: &self.anchors.sections,
            current_section: self.anchors.section_at(self.reading.offset()),
            end_offset: self.end_offset,
            voice: self.voice.view(),
        };
        let output = self
            .player
            .show(ui, view, &mut self.edit_buffer, &mut self.notices);
        for action in output.actions {
            self.handle(action);
        }
        self.state.layout = self.player.layout();
        self.apply_layout(output.prompter.end_offset, output.prompter.anchors);
        self.voice
            .frame(&mut self.reading, output.prompter.words, &mut self.notices);
        for event in output.prompter.events {
            self.handle_prompter(event);
        }
        if self.voice.advance(dt, &mut self.reading, self.end_offset) {
            ctx.request_repaint();
        }

        let hide = self.hide_from_shares;
        self.exclusion.ensure(&ctx, egui::ViewportId::ROOT, hide);
        let popups = self.player.popups();
        if popups.script {
            self.exclusion
                .ensure(&ctx, player::script_viewport_id(), hide);
        } else {
            self.exclusion.forget(player::script_viewport_id());
        }
        if popups.settings {
            self.exclusion
                .ensure(&ctx, player::settings_viewport_id(), hide);
        } else {
            self.exclusion.forget(player::settings_viewport_id());
        }
        self.watch_focus(&ctx);
        self.watch_file(&ctx);
        self.run_autosave(&ctx);
        self.run_hotkeys();
        self.bring_forward(&ctx);
        self.poll_share_test();
        if self.share_test.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        self.handle_close_request(&ctx);
        self.persist_now_and_then(Instant::now());
        if self.reading.is_animating() {
            ctx.request_repaint();
        }
    }

    fn on_exit(&mut self) {
        self.persist();
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Transparent, so the Prompter's own background alpha decides what shows through.
        [0.0; 4]
    }
}

/// Moves a load notice, if any, onto the notice bar and returns the value.
fn take_notice<T>(loaded: Loaded<T>, notices: &mut Notices) -> T {
    if let Some(notice) = loaded.notice {
        notices.error(notice);
    }
    loaded.value
}

#[cfg(test)]
mod tests;
