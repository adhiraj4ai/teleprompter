//! Composition root: owns app state, runs the windows and carries out their actions.

mod dialogs;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eframe::egui;

pub use dialogs::{FileDialogs, NativeDialogs};

use crate::persist::{FileStore, Loaded, NullStore, Store};
use crate::reading::{Anchors, Reading};
use crate::script::{ScriptDocument, ScriptError, section_starts, section_title};
use crate::settings::{AppState, Appearance, FontSize, MouseActions, Placement, Settings};
use crate::ui::editor::{self, EditorAction, EditorView, PendingChoice};
use crate::ui::prompter::{PrompterEvent, PrompterView, PrompterWindow};
use crate::ui::{exclusion::ScreenShareExclusion, notices::Notices, prompter};

/// Longest frame step fed to the Reading, so a stall never jumps the Script far ahead.
const MAX_FRAME_SECONDS: f32 = 0.1;

/// Changed settings are written at most this often while the app runs, and always on exit.
const SAVE_INTERVAL: Duration = Duration::from_secs(1);

pub fn run(initial_script: Option<PathBuf>) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Teleprompter")
            .with_inner_size([560.0, 680.0])
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "Teleprompter",
        options,
        Box::new(|cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);
            // Cmd/Ctrl + and − size the Prompter text instead of zooming the whole UI.
            cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
            crate::ui::fonts::install(&cc.egui_ctx);
            let store: Box<dyn Store> = match FileStore::in_config_dir() {
                Some(store) => Box::new(store),
                None => Box::new(NullStore),
            };
            let mut app = TeleprompterApp::new(Box::new(NativeDialogs), store);
            if let Some(path) = initial_script {
                app.open_path(&path);
            }
            Ok(Box::new(app))
        }),
    )
}

/// What to do once unsaved changes have been dealt with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    OpenPicked,
    OpenPath(PathBuf),
    New,
    Quit,
}

pub struct TeleprompterApp {
    document: ScriptDocument,
    /// The editor's text buffer. Copied into the document only when it changes.
    edit_buffer: String,
    reading: Reading,
    appearance: Appearance,
    mouse: MouseActions,
    prompter_window: PrompterWindow,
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
    state: AppState,
    /// What was last written, so only real changes are saved.
    saved_settings: Settings,
    saved_state: AppState,
    last_save: Option<Instant>,
}

impl TeleprompterApp {
    /// Starts with the settings and recent Scripts from `store`.
    pub fn new(dialogs: Box<dyn FileDialogs>, store: Box<dyn Store>) -> Self {
        let mut notices = Notices::default();
        let settings = take_notice(store.load_settings(), &mut notices);
        let state = take_notice(store.load_state(), &mut notices);
        let launch = settings.clone().for_launch();
        Self {
            document: ScriptDocument::new_untitled(),
            edit_buffer: String::new(),
            reading: Reading::new(launch.speed, launch.countdown),
            appearance: launch.appearance,
            mouse: launch.mouse,
            prompter_window: PrompterWindow::default(),
            end_offset: 0.0,
            anchors: Anchors::default(),
            notices,
            pending: None,
            quit_confirmed: false,
            resume_to: None,
            exclusion: ScreenShareExclusion::default(),
            dialogs,
            store,
            saved_state: state.clone(),
            state,
            saved_settings: settings,
            last_save: None,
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
            mouse: self.mouse,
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
        let deciding = matches!(self.pending, Some(PendingChoice::Resume { .. }));
        if let (Some(path), false) = (self.document.path(), deciding) {
            let section = self.anchors.section_at(self.reading.offset());
            self.state.set_section(path, section);
        }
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
            EditorAction::TextChanged => self.document.set_text(self.edit_buffer.clone()),
            EditorAction::TogglePlay => self.reading.toggle_play(),
            EditorAction::Faster => self.reading.faster(),
            EditorAction::Slower => self.reading.slower(),
            EditorAction::SetCountdown(enabled) => self.reading.set_countdown_enabled(enabled),
            EditorAction::Jump(jump) => self.reading.jump(jump, &self.anchors, self.end_offset),
            EditorAction::FontLarger => {
                self.appearance.font_size = self.appearance.font_size.larger()
            }
            EditorAction::FontSmaller => {
                self.appearance.font_size = self.appearance.font_size.smaller()
            }
            EditorAction::FontReset => self.appearance.font_size = FontSize::DEFAULT,
            EditorAction::SetAppearance(appearance) => self.appearance = appearance,
            EditorAction::SetMouse(mouse) => self.mouse = mouse,
            EditorAction::SaveThenContinue => self.resolve_unsaved(true),
            EditorAction::DiscardThenContinue => self.resolve_unsaved(false),
            EditorAction::OpenLossy => self.open_lossy(),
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
        if !save_first || self.save() {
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
        self.edit_buffer = document.text().to_owned();
        self.document = document;
        self.reading = Reading::new(self.reading.speed(), self.reading.countdown_enabled());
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
        self.report_save(result)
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
        let saved = self.report_save(result);
        if saved && let Some(path) = self.document.path().map(Path::to_owned) {
            self.state.opened(&path);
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

impl eframe::App for TeleprompterApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let dt = ctx.input(|i| i.stable_dt).min(MAX_FRAME_SECONDS);
        self.reading
            .tick(dt, self.appearance.font_size.points(), self.end_offset);

        let view = EditorView {
            document: &self.document,
            reading: &self.reading,
            appearance: &self.appearance,
            mouse: self.mouse,
            pending: self.pending.as_ref(),
            recent: self.state.recent.paths(),
        };
        let actions = editor::show(ui, view, &mut self.edit_buffer, &mut self.notices);
        for action in actions {
            self.handle(action);
        }

        let view = PrompterView {
            document: &self.document,
            reading: &self.reading,
            appearance: &self.appearance,
        };
        let prompter = self.prompter_window.show(&ctx, view);
        self.apply_layout(prompter.end_offset, prompter.anchors);
        for event in prompter.events {
            self.handle_prompter(event);
        }

        self.exclusion.ensure(&ctx, egui::ViewportId::ROOT);
        self.exclusion.ensure(&ctx, prompter::viewport_id());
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
