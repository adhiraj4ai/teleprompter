use std::cell::RefCell;
use std::rc::Rc;

use super::*;
use crate::persist::StoreError;
use crate::reading::{Phase, SpeedLevel};
use crate::settings::Rgb;

/// Dialogs that answer from a script of canned replies.
#[derive(Default)]
struct FakeDialogs {
    open: RefCell<Vec<Option<PathBuf>>>,
    save: RefCell<Vec<Option<PathBuf>>>,
}

impl FakeDialogs {
    fn opening(path: Option<PathBuf>) -> Self {
        Self {
            open: RefCell::new(vec![path]),
            ..Self::default()
        }
    }

    fn saving(path: Option<PathBuf>) -> Self {
        Self {
            save: RefCell::new(vec![path]),
            ..Self::default()
        }
    }
}

impl FileDialogs for FakeDialogs {
    fn pick_script(&self) -> Option<PathBuf> {
        self.open.borrow_mut().pop().flatten()
    }

    fn pick_save_path(&self, _default_name: &str) -> Option<PathBuf> {
        self.save.borrow_mut().pop().flatten()
    }

    fn pick_voice_model(&self) -> Option<PathBuf> {
        None
    }
}

/// What a [`MemoryStore`] holds, shared with the test so it can look inside.
#[derive(Default)]
struct Saved {
    settings: Option<Settings>,
    state: Option<AppState>,
    load_notice: Option<String>,
    fail_saves: bool,
    saves: usize,
    recovery: Option<String>,
}

#[derive(Default, Clone)]
struct MemoryStore(Rc<RefCell<Saved>>);

impl Store for MemoryStore {
    fn load_settings(&self) -> Loaded<Settings> {
        let saved = self.0.borrow();
        Loaded {
            value: saved.settings.clone().unwrap_or_default(),
            notice: saved.load_notice.clone(),
        }
    }

    fn save_settings(&self, settings: &Settings) -> Result<(), StoreError> {
        let mut saved = self.0.borrow_mut();
        saved.saves += 1;
        if saved.fail_saves {
            return Err(StoreError::Encode {
                path: PathBuf::from("settings.toml"),
                message: "disk full".into(),
            });
        }
        saved.settings = Some(settings.clone());
        Ok(())
    }

    fn load_state(&self) -> Loaded<AppState> {
        Loaded::ok(self.0.borrow().state.clone().unwrap_or_default())
    }

    fn save_state(&self, state: &AppState) -> Result<(), StoreError> {
        self.0.borrow_mut().state = Some(state.clone());
        Ok(())
    }

    fn load_recovery(&self) -> Option<String> {
        self.0.borrow().recovery.clone()
    }

    fn save_recovery(&self, text: &str) -> Result<(), StoreError> {
        self.0.borrow_mut().recovery = Some(text.to_owned());
        Ok(())
    }

    fn clear_recovery(&self) {
        self.0.borrow_mut().recovery = None;
    }
}

fn app(dialogs: FakeDialogs) -> LecternApp {
    app_with(dialogs, MemoryStore::default())
}

fn app_with(dialogs: FakeDialogs, store: MemoryStore) -> LecternApp {
    app_with_hotkeys(dialogs, store, FakeHotkeys::default())
}

fn app_with_hotkeys(dialogs: FakeDialogs, store: MemoryStore, hotkeys: FakeHotkeys) -> LecternApp {
    LecternApp::new(Services {
        dialogs: Box::new(dialogs),
        store: Box::new(store),
        hotkeys: Box::new(hotkeys),
        // A real promise, so the first-launch tip stays out of unrelated tests.
        share_safety: ShareSafety::Hidden,
        share_tester: Box::new(crate::platform::NoShareTest),
        voice: Box::new(crate::voice::NoVoice),
        downloads: Box::new(crate::voice::NoDownloads),
    })
}

/// What a [`FakeHotkeys`] was asked to do, shared with the test.
#[derive(Default)]
struct HotkeyLog {
    registrations: Vec<Bindings>,
    /// Bindings the "OS" refuses.
    refuse: Vec<Binding>,
    pressed: Vec<HotkeyAction>,
}

#[derive(Default, Clone)]
struct FakeHotkeys(Rc<RefCell<HotkeyLog>>);

impl HotkeyService for FakeHotkeys {
    fn register(&mut self, bindings: &Bindings) -> Vec<crate::hotkeys::RegistrationError> {
        let mut log = self.0.borrow_mut();
        log.registrations.push(bindings.clone());
        bindings
            .bound()
            .filter(|(_, binding)| log.refuse.contains(binding))
            .map(|(action, binding)| crate::hotkeys::RegistrationError {
                action,
                binding,
                reason: "taken".into(),
            })
            .collect()
    }

    fn poll(&mut self) -> Vec<HotkeyAction> {
        std::mem::take(&mut self.0.borrow_mut().pressed)
    }
}

fn file(dir: &tempfile::TempDir, name: &str, text: &str) -> PathBuf {
    let path = dir.path().join(name);
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn opening_a_script_replaces_the_document_and_editor_text() {
    let dir = tempfile::tempdir().unwrap();
    let path = file(&dir, "talk.txt", "Hi.");
    let mut app = app(FakeDialogs::opening(Some(path)));

    app.handle(EditorAction::Open);

    assert_eq!(app.document().display_name(), "talk.txt");
    assert_eq!(app.edit_buffer, "Hi.");
    assert!(app.notices().items().is_empty());
}

#[test]
fn a_failed_open_becomes_a_notice_and_keeps_the_document() {
    let mut app = app(FakeDialogs::opening(Some("/nope/missing.txt".into())));
    app.handle(EditorAction::Open);
    assert_eq!(app.document().display_name(), "Untitled");
    assert_eq!(app.notices().items().len(), 1);
}

#[test]
fn cancelling_the_dialog_does_nothing() {
    let mut app = app(FakeDialogs::opening(None));
    app.handle(EditorAction::Open);
    assert!(app.notices().items().is_empty());
}

#[test]
fn controls_reach_the_reading() {
    let mut app = app(FakeDialogs::default());
    app.handle(EditorAction::Faster);
    app.handle(EditorAction::SetCountdown(false));
    app.handle(EditorAction::TogglePlay);
    assert_eq!(app.reading().speed().get(), 6);
    assert_eq!(app.reading().phase(), Phase::Playing);
}

#[test]
fn editing_updates_the_script_and_keeps_the_reading_position() {
    let mut app = app(FakeDialogs::default());
    app.edit("First paragraph.");
    app.reading.seek(30.0, 100.0);

    app.edit("First paragraph, edited.");

    assert_eq!(app.document().text(), "First paragraph, edited.");
    assert!(app.document().is_dirty());
    assert_eq!(app.reading().offset(), 30.0);
}

#[test]
fn opening_with_unsaved_changes_asks_first() {
    let dir = tempfile::tempdir().unwrap();
    let other = file(&dir, "other.txt", "Other");
    let mut app = app(FakeDialogs::default());
    app.edit("unsaved");

    app.handle(EditorAction::OpenPath(other.clone()));
    assert!(matches!(
        app.pending(),
        Some(PendingChoice::UnsavedChanges { .. })
    ));
    assert_eq!(app.document().text(), "unsaved");

    app.handle(EditorAction::DiscardThenContinue);
    assert_eq!(app.document().text(), "Other");
    assert!(app.pending().is_none());
}

#[test]
fn cancel_keeps_the_unsaved_script() {
    let mut app = app(FakeDialogs::default());
    app.edit("unsaved");
    app.handle(EditorAction::New);
    app.handle(EditorAction::CancelChoice);
    assert_eq!(app.document().text(), "unsaved");
    assert!(app.pending().is_none());
}

#[test]
fn save_then_continue_saves_an_untitled_script_via_save_as() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("new.md");
    let mut app = app(FakeDialogs::saving(Some(target.clone())));
    app.edit("# Draft");

    app.handle(EditorAction::New);
    app.handle(EditorAction::SaveThenContinue);

    assert_eq!(std::fs::read_to_string(&target).unwrap(), "# Draft");
    assert_eq!(app.document().display_name(), "Untitled");
    assert_eq!(app.document().text(), "");
}

#[test]
fn cancelling_save_as_during_save_then_continue_does_not_continue() {
    let mut app = app(FakeDialogs::saving(None));
    app.edit("keep me");
    app.handle(EditorAction::New);
    app.handle(EditorAction::SaveThenContinue);
    assert_eq!(app.document().text(), "keep me");
}

#[test]
fn quit_with_unsaved_changes_waits_for_an_answer() {
    let mut app = app(FakeDialogs::default());
    app.edit("unsaved");
    app.handle(EditorAction::Quit);
    assert!(!app.quit_confirmed());
    app.handle(EditorAction::DiscardThenContinue);
    assert!(app.quit_confirmed());
}

#[test]
fn quit_without_changes_is_immediate() {
    let mut app = app(FakeDialogs::default());
    app.handle(EditorAction::Quit);
    assert!(app.quit_confirmed());
}

#[test]
fn save_writes_back_to_the_open_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = file(&dir, "talk.md", "old");
    let mut app = app(FakeDialogs::default());
    app.open_path(&path);
    app.edit("new");

    app.handle(EditorAction::Save);

    assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
    assert!(!app.document().is_dirty());
}

#[test]
fn a_failed_save_is_a_notice() {
    let mut app = app(FakeDialogs::saving(Some("/no/such/dir/x.md".into())));
    app.edit("text");
    app.handle(EditorAction::Save);
    assert_eq!(app.notices().items().len(), 1);
    assert!(app.document().is_dirty());
}

#[test]
fn unreadable_bytes_offer_a_lossy_open() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("odd.txt");
    std::fs::write(&path, [b'a', 0xFF]).unwrap();
    let mut app = app(FakeDialogs::default());

    app.open_path(&path);
    assert!(matches!(
        app.pending(),
        Some(PendingChoice::OpenLossy { .. })
    ));

    app.handle(EditorAction::OpenLossy);
    assert_eq!(app.document().text(), "a\u{FFFD}");
    assert_eq!(app.notices().items().len(), 1);
}

#[test]
fn opening_a_new_script_restarts_the_reading_but_keeps_speed() {
    let dir = tempfile::tempdir().unwrap();
    let path = file(&dir, "talk.txt", "x");
    let mut app = app(FakeDialogs::default());
    app.handle(EditorAction::Faster);
    app.reading.seek(50.0, 100.0);

    app.open_path(&path);

    assert_eq!(app.reading().offset(), 0.0);
    assert_eq!(app.reading().speed().get(), 6);
}

#[test]
fn jump_actions_use_the_last_layout() {
    let mut app = app(FakeDialogs::default());
    app.anchors = Anchors::new(vec![0.0, 60.0, 120.0], vec![0.0, 120.0]);
    app.end_offset = 150.0;

    app.handle(EditorAction::Jump(crate::reading::Jump::NextSection));
    assert_eq!(app.reading().offset(), 120.0);
    app.handle(EditorAction::Jump(crate::reading::Jump::PreviousParagraph));
    assert_eq!(app.reading().offset(), 60.0);
}

#[test]
fn font_shortcuts_change_the_prompter_font_within_limits() {
    let mut app = app(FakeDialogs::default());
    app.handle(EditorAction::FontLarger);
    assert_eq!(app.appearance().font_size.points(), 44.0);
    for _ in 0..40 {
        app.handle_prompter(PrompterEvent::FontSmaller);
    }
    assert_eq!(app.appearance().font_size.points(), FontSize::MIN);
    app.handle_prompter(PrompterEvent::FontReset);
    assert_eq!(app.appearance().font_size, FontSize::DEFAULT);
}

#[test]
fn dragging_the_prompter_makes_a_custom_placement() {
    let mut app = app(FakeDialogs::default());
    let point = crate::settings::Point { x: 10.0, y: 20.0 };
    app.handle_prompter(PrompterEvent::Moved(point));
    assert_eq!(app.appearance().placement, Placement::Custom(point));
}

#[test]
fn appearance_changes_from_the_editor_are_applied() {
    let mut app = app(FakeDialogs::default());
    let mut changed = app.appearance().clone();
    changed.mirror = true;
    changed.always_on_top = false;
    app.handle(EditorAction::SetAppearance(changed.clone()));
    assert_eq!(app.appearance(), &changed);
}

#[test]
fn a_file_dropped_on_the_prompter_opens() {
    let dir = tempfile::tempdir().unwrap();
    let path = file(&dir, "dropped.md", "# Hi");
    let mut app = app(FakeDialogs::default());
    app.handle_prompter(PrompterEvent::Dropped(path));
    assert_eq!(app.document().display_name(), "dropped.md");
}

// ----- Remembering settings, recent Scripts and positions -----

const SECTIONED: &str = "Welcome, everyone.\n\n## Demo\n\nShow it.\n\n## Q&A\n\nAsk away.\n";

/// The layout a Prompter would report for [`SECTIONED`]: three paragraphs, two Sections.
fn sectioned_layout() -> (f32, Anchors) {
    (
        600.0,
        Anchors::new(vec![0.0, 100.0, 200.0, 300.0, 400.0], vec![100.0, 300.0]),
    )
}

fn notice_texts(app: &LecternApp) -> Vec<String> {
    app.notices()
        .items()
        .iter()
        .map(|n| n.text.clone())
        .collect()
}

#[test]
fn saved_settings_are_used_at_launch_but_click_through_starts_off() {
    let store = MemoryStore::default();
    let mut saved = Settings::default();
    saved.appearance.text_color = Rgb(255, 230, 0);
    saved.appearance.click_through = true;
    saved.speed = SpeedLevel::new(12);
    saved.countdown = false;
    store.0.borrow_mut().settings = Some(saved);

    let app = app_with(FakeDialogs::default(), store);

    assert_eq!(app.appearance().text_color, Rgb(255, 230, 0));
    assert!(!app.appearance().click_through);
    assert_eq!(app.reading().speed().get(), 12);
    assert!(!app.reading().countdown_enabled());
}

#[test]
fn a_load_problem_is_shown_as_a_notice() {
    let store = MemoryStore::default();
    store.0.borrow_mut().load_notice = Some("settings were corrupt".into());

    let app = app_with(FakeDialogs::default(), store);

    assert_eq!(notice_texts(&app), ["settings were corrupt"]);
}

#[test]
fn only_changed_settings_are_written() {
    let store = MemoryStore::default();
    let mut app = app_with(FakeDialogs::default(), store.clone());

    app.persist();
    assert_eq!(store.0.borrow().saves, 0, "nothing changed yet");

    app.handle(EditorAction::Faster);
    app.persist();
    app.persist();

    let saved = store.0.borrow();
    assert_eq!(saved.saves, 1);
    assert_eq!(
        saved.settings.as_ref().map(|s| s.speed),
        Some(SpeedLevel::DEFAULT.faster())
    );
}

#[test]
fn a_failed_save_becomes_a_notice() {
    let store = MemoryStore::default();
    store.0.borrow_mut().fail_saves = true;
    let mut app = app_with(FakeDialogs::default(), store);

    app.handle(EditorAction::FontLarger);
    app.persist();

    assert_eq!(app.notices().items().len(), 1);
    assert!(notice_texts(&app)[0].contains("disk full"));
}

#[test]
fn opening_adds_the_script_to_the_recent_list_and_saves_it() {
    let dir = tempfile::tempdir().unwrap();
    let a = file(&dir, "a.md", "A");
    let b = file(&dir, "b.txt", "B");
    let store = MemoryStore::default();
    let mut app = app_with(FakeDialogs::default(), store.clone());

    app.open_path(&a);
    app.open_path(&b);
    app.persist();

    let expected = [b.canonicalize().unwrap(), a.canonicalize().unwrap()];
    assert_eq!(app.state().recent.paths(), expected);
    let saved = store.0.borrow();
    assert_eq!(saved.state.as_ref().unwrap().recent.paths(), expected);
}

#[test]
fn saving_as_a_new_file_adds_it_to_the_recent_list() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("new.md");
    let mut app = app(FakeDialogs::saving(Some(target.clone())));
    app.edit("Hello");

    app.handle(EditorAction::Save);

    assert_eq!(app.state().recent.paths(), [target]);
}

#[test]
fn a_recent_script_that_is_gone_is_dropped_with_a_notice() {
    let dir = tempfile::tempdir().unwrap();
    let path = file(&dir, "gone.md", "Bye");
    let mut app = app(FakeDialogs::default());
    app.open_path(&path);
    let remembered = app.state().recent.paths()[0].clone();
    std::fs::remove_file(&path).unwrap();
    app.handle(EditorAction::New);

    app.handle(EditorAction::OpenPath(remembered));

    assert!(app.state().recent.paths().is_empty());
    assert!(notice_texts(&app)[0].contains("removed from Open Recent"));
}

#[test]
fn clear_recent_empties_the_list() {
    let dir = tempfile::tempdir().unwrap();
    let path = file(&dir, "a.md", "A");
    let mut app = app(FakeDialogs::default());
    app.open_path(&path);

    app.handle(EditorAction::ClearRecent);

    assert!(app.state().recent.paths().is_empty());
}

#[test]
fn the_section_being_read_is_remembered() {
    let dir = tempfile::tempdir().unwrap();
    let path = file(&dir, "talk.md", SECTIONED);
    let mut app = app(FakeDialogs::default());
    app.open_path(&path);
    let (end, anchors) = sectioned_layout();
    app.apply_layout(end, anchors.clone());

    app.handle(EditorAction::Jump(crate::reading::Jump::NextSection));
    app.handle(EditorAction::Jump(crate::reading::Jump::NextSection));
    app.apply_layout(end, anchors);

    let path = path.canonicalize().unwrap();
    assert_eq!(app.state().section(&path), Some(1));
}

/// Opens [`SECTIONED`] in a fresh app that remembers the presenter was in Section `section`.
fn reopen_at_section(section: usize) -> (tempfile::TempDir, LecternApp) {
    let dir = tempfile::tempdir().unwrap();
    let path = file(&dir, "talk.md", SECTIONED).canonicalize().unwrap();
    let mut state = AppState::default();
    state.opened(&path);
    state.set_section(&path, Some(section));
    let store = MemoryStore::default();
    store.0.borrow_mut().state = Some(state);
    let mut app = app_with(FakeDialogs::default(), store);
    app.open_path(&path);
    (dir, app)
}

#[test]
fn reopening_offers_to_resume_from_the_last_section() {
    let (_dir, app) = reopen_at_section(1);

    assert_eq!(
        app.pending(),
        Some(&PendingChoice::Resume {
            title: "Q&A".into(),
            section: 1
        })
    );
}

#[test]
fn resuming_moves_to_that_section_once_the_layout_is_known() {
    let (_dir, mut app) = reopen_at_section(1);

    app.handle(EditorAction::Resume);
    let (end, anchors) = sectioned_layout();
    app.apply_layout(end, anchors);

    assert!(app.pending().is_none());
    assert_eq!(app.reading().offset(), 300.0);
}

#[test]
fn starting_to_read_turns_the_resume_offer_down() {
    let (_dir, mut app) = reopen_at_section(1);
    let (end, anchors) = sectioned_layout();
    app.apply_layout(end, anchors.clone());
    assert!(app.pending().is_some());

    app.handle(EditorAction::TogglePlay);
    app.apply_layout(end, anchors);
    assert!(app.pending().is_none());
    assert_eq!(app.reading().offset(), 0.0);
}

#[test]
fn starting_from_the_top_keeps_the_offset_and_the_position_is_not_overwritten_while_asking() {
    let (_dir, mut app) = reopen_at_section(1);
    let path = app.document().path().unwrap().to_owned();
    let (end, anchors) = sectioned_layout();

    app.apply_layout(end, anchors.clone());
    assert_eq!(app.state().section(&path), Some(1), "still asking");

    app.handle(EditorAction::CancelChoice);
    app.apply_layout(end, anchors);
    assert_eq!(app.reading().offset(), 0.0);
    assert_eq!(app.state().section(&path), None);
}

#[test]
fn no_resume_is_offered_for_a_section_that_no_longer_exists() {
    let (_dir, app) = reopen_at_section(5);

    assert!(app.pending().is_none());
}

#[test]
fn no_resume_is_offered_when_the_section_is_the_top_of_the_script() {
    let dir = tempfile::tempdir().unwrap();
    let path = file(&dir, "talk.md", "# Hello\n\nText.\n")
        .canonicalize()
        .unwrap();
    let mut state = AppState::default();
    state.opened(&path);
    state.set_section(&path, Some(0));
    let store = MemoryStore::default();
    store.0.borrow_mut().state = Some(state);
    let mut app = app_with(FakeDialogs::default(), store);

    app.open_path(&path);

    assert!(app.pending().is_none());
}

#[test]
fn an_off_screen_spot_resets_to_top_centre_with_a_notice() {
    let mut app = app(FakeDialogs::default());
    app.handle_prompter(PrompterEvent::Moved(crate::settings::Point {
        x: 9e3,
        y: 0.0,
    }));

    app.handle_prompter(PrompterEvent::PlacementReset);

    assert_eq!(app.appearance().placement, Placement::TopCenter);
    assert_eq!(app.notices().items().len(), 1);
}

// ----- Mouse actions -----

use crate::settings::{DoubleClickAction, MouseInput, WheelAction};

fn wheel(pixels: f32, notches: i32) -> PrompterEvent {
    PrompterEvent::Mouse(MouseInput::Wheel { pixels, notches })
}

/// An app showing [`SECTIONED`] with its layout known, playing.
fn playing_app(store: MemoryStore) -> (tempfile::TempDir, LecternApp) {
    let dir = tempfile::tempdir().unwrap();
    let path = file(&dir, "talk.md", SECTIONED);
    let mut app = app_with(FakeDialogs::default(), store);
    app.open_path(&path);
    let (end, anchors) = sectioned_layout();
    app.apply_layout(end, anchors);
    app.handle(EditorAction::SetCountdown(false));
    app.handle(EditorAction::TogglePlay);
    (dir, app)
}

#[test]
fn by_default_the_wheel_pauses_and_scrolls() {
    let (_dir, mut app) = playing_app(MemoryStore::default());

    app.handle_prompter(wheel(-80.0, -1));

    assert_eq!(app.reading().phase(), Phase::Paused);
    assert_eq!(app.reading().offset(), 80.0);
}

#[test]
fn the_wheel_can_change_speed_instead() {
    let (_dir, mut app) = playing_app(MemoryStore::default());
    let mouse = MouseActions {
        wheel: WheelAction::ChangeSpeed,
        ..app.mouse()
    };
    app.handle(EditorAction::SetMouse(mouse));

    app.handle_prompter(wheel(100.0, 2));

    assert_eq!(app.reading().phase(), Phase::Playing);
    assert_eq!(app.reading().offset(), 0.0);
    assert_eq!(app.reading().speed(), SpeedLevel::DEFAULT.faster().faster());
}

#[test]
fn a_click_plays_and_pauses_by_default() {
    let (_dir, mut app) = playing_app(MemoryStore::default());

    app.handle_prompter(PrompterEvent::Mouse(MouseInput::Click));

    assert_eq!(app.reading().phase(), Phase::Paused);
}

#[test]
fn a_double_click_can_jump_to_the_next_section() {
    let (_dir, mut app) = playing_app(MemoryStore::default());
    app.handle_prompter(PrompterEvent::Mouse(MouseInput::DoubleClick));
    assert_eq!(app.reading().offset(), 0.0, "does nothing by default");

    let mouse = MouseActions {
        double_click: DoubleClickAction::NextSection,
        ..app.mouse()
    };
    app.handle(EditorAction::SetMouse(mouse));
    app.handle_prompter(PrompterEvent::Mouse(MouseInput::DoubleClick));

    assert_eq!(app.reading().offset(), 100.0);
}

#[test]
fn mouse_choices_are_saved_and_restored() {
    let store = MemoryStore::default();
    let mut app = app_with(FakeDialogs::default(), store.clone());
    let mouse = MouseActions {
        wheel: WheelAction::ScrollAndKeepPlaying,
        ..MouseActions::default()
    };
    app.handle(EditorAction::SetMouse(mouse));
    app.persist();

    let relaunched = app_with(FakeDialogs::default(), store);

    assert_eq!(relaunched.mouse(), mouse);
}

// ----- Global hotkeys -----

use crate::hotkeys::{Key, Modifiers};

fn ctrl_alt(key: Key) -> Binding {
    Binding::new(Modifiers::CTRL_ALT, key)
}

#[test]
fn hotkeys_are_registered_once_and_again_after_a_change() {
    let hotkeys = FakeHotkeys::default();
    let mut app = app_with_hotkeys(
        FakeDialogs::default(),
        MemoryStore::default(),
        hotkeys.clone(),
    );

    app.run_hotkeys();
    app.run_hotkeys();
    assert_eq!(hotkeys.0.borrow().registrations, [Bindings::default()]);

    app.handle(EditorAction::SetHotkey(
        HotkeyAction::Faster,
        Some(ctrl_alt(Key::F5)),
    ));
    app.run_hotkeys();

    let log = hotkeys.0.borrow();
    assert_eq!(log.registrations.len(), 2);
    assert_eq!(
        log.registrations[1].get(HotkeyAction::Faster),
        Some(ctrl_alt(Key::F5))
    );
}

#[test]
fn a_refused_registration_is_shown_as_an_error() {
    let hotkeys = FakeHotkeys::default();
    hotkeys.0.borrow_mut().refuse.push(ctrl_alt(Key::Space));
    let mut app = app_with_hotkeys(FakeDialogs::default(), MemoryStore::default(), hotkeys);

    app.run_hotkeys();

    let texts = notice_texts(&app);
    assert_eq!(texts.len(), 1);
    assert!(texts[0].contains("Play / pause"), "{}", texts[0]);
}

#[test]
fn many_refused_registrations_show_one_notice() {
    let hotkeys = FakeHotkeys::default();
    for key in [Key::Space, Key::Up, Key::Down] {
        hotkeys.0.borrow_mut().refuse.push(ctrl_alt(key));
    }
    let mut app = app_with_hotkeys(FakeDialogs::default(), MemoryStore::default(), hotkeys);

    app.run_hotkeys();
    app.run_hotkeys();

    let texts = notice_texts(&app);
    assert_eq!(texts.len(), 1, "{texts:?}");
    assert!(texts[0].starts_with("3 global hotkeys"), "{}", texts[0]);
}

#[test]
fn pressed_hotkeys_drive_the_reading() {
    let hotkeys = FakeHotkeys::default();
    let (_dir, mut app) = {
        let dir = tempfile::tempdir().unwrap();
        let path = file(&dir, "talk.md", SECTIONED);
        let mut app = app_with_hotkeys(
            FakeDialogs::default(),
            MemoryStore::default(),
            hotkeys.clone(),
        );
        app.open_path(&path);
        let (end, anchors) = sectioned_layout();
        app.apply_layout(end, anchors);
        (dir, app)
    };
    hotkeys.0.borrow_mut().pressed = vec![
        HotkeyAction::Faster,
        HotkeyAction::NextSection,
        HotkeyAction::NextParagraph,
    ];

    app.run_hotkeys();

    assert_eq!(app.reading().speed(), SpeedLevel::DEFAULT.faster());
    assert_eq!(app.reading().offset(), 200.0);
}

#[test]
fn hotkeys_toggle_click_through_and_the_prompter() {
    let mut app = app(FakeDialogs::default());

    app.hotkey(HotkeyAction::ToggleClickThrough);
    app.hotkey(HotkeyAction::TogglePrompter);
    assert!(app.appearance().click_through);
    assert!(!app.prompter_visible());

    app.hotkey(HotkeyAction::ToggleClickThrough);
    app.handle(EditorAction::SetPrompterVisible(true));
    assert!(!app.appearance().click_through);
    assert!(app.prompter_visible());
}

#[test]
fn a_binding_already_in_use_is_refused_with_a_notice() {
    let mut app = app(FakeDialogs::default());

    app.handle(EditorAction::SetHotkey(
        HotkeyAction::Slower,
        Some(ctrl_alt(Key::Up)),
    ));

    assert_eq!(app.hotkeys(), &Bindings::default());
    assert!(notice_texts(&app)[0].contains("Faster"));
}

#[test]
fn space_alone_cannot_become_a_global_hotkey() {
    let mut app = app(FakeDialogs::default());
    let space = Binding::new(Modifiers::NONE, Key::Space);

    app.handle(EditorAction::SetHotkey(
        HotkeyAction::PlayPause,
        Some(space),
    ));

    assert_eq!(app.hotkeys(), &Bindings::default());
    assert_eq!(app.notices().items().len(), 1);
}

#[test]
fn media_keys_ask_first_only_where_they_need_a_permission() {
    let mut app = app(FakeDialogs::default());
    let media = Binding::new(Modifiers::NONE, Key::MediaPlayPause);

    app.handle(EditorAction::SetHotkey(
        HotkeyAction::PlayPause,
        Some(media),
    ));

    if cfg!(target_os = "macos") {
        assert_eq!(
            app.pending(),
            Some(&PendingChoice::HotkeyPermission {
                action: HotkeyAction::PlayPause,
                binding: media
            })
        );
        assert_ne!(app.hotkeys().get(HotkeyAction::PlayPause), Some(media));
        app.handle(EditorAction::AllowPermission);
    }
    assert!(app.pending().is_none());
    assert_eq!(app.hotkeys().get(HotkeyAction::PlayPause), Some(media));
}

#[test]
fn hotkeys_are_saved_and_reset_to_defaults() {
    let store = MemoryStore::default();
    let mut app = app_with(FakeDialogs::default(), store.clone());
    app.handle(EditorAction::SetHotkey(HotkeyAction::TogglePrompter, None));
    app.persist();
    let relaunched = app_with(FakeDialogs::default(), store);
    assert_eq!(relaunched.hotkeys().get(HotkeyAction::TogglePrompter), None);

    app.handle(EditorAction::ResetHotkeys);
    assert_eq!(app.hotkeys(), &Bindings::default());
}

#[test]
fn broken_saved_hotkeys_are_reported_at_launch() {
    let store = MemoryStore::default();
    let mut saved = Settings::default();
    saved
        .hotkeys
        .assign(HotkeyAction::Faster, Some(ctrl_alt(Key::Space)));
    store.0.borrow_mut().settings = Some(saved);

    let app = app_with(FakeDialogs::default(), store);

    assert!(notice_texts(&app)[0].starts_with("Global hotkeys:"));
}

// ----- Screen-share safety -----

use crate::platform::{ShareTestError, ShareTestOutcome};

/// Answers with a canned result, now or (with `None`) never.
struct FakeShareTest(Option<ShareTestResult>);

impl ShareTester for FakeShareTest {
    fn available(&self) -> bool {
        true
    }

    fn start(&self, done: Box<dyn FnOnce(ShareTestResult) + Send>) {
        if let Some(result) = self.0.clone() {
            done(result);
        }
    }
}

fn app_on(safety: ShareSafety, store: MemoryStore, tester: FakeShareTest) -> LecternApp {
    LecternApp::new(Services {
        dialogs: Box::new(FakeDialogs::default()),
        store: Box::new(store),
        hotkeys: Box::new(FakeHotkeys::default()),
        share_safety: safety,
        share_tester: Box::new(tester),
        voice: Box::new(crate::voice::NoVoice),
        downloads: Box::new(crate::voice::NoDownloads),
    })
}

#[test]
fn the_share_tip_shows_once_on_first_launch() {
    let store = MemoryStore::default();
    let mut app = app_on(
        ShareSafety::HiddenWhereAllowed,
        store.clone(),
        FakeShareTest(None),
    );
    assert_eq!(app.pending(), Some(&PendingChoice::ShareTip));

    app.handle(EditorAction::DismissShareTip);
    app.persist();
    assert!(app.pending().is_none());

    let relaunched = app_on(ShareSafety::HiddenWhereAllowed, store, FakeShareTest(None));
    assert!(relaunched.pending().is_none());
}

#[test]
fn the_share_tip_is_skipped_where_exclusion_is_a_real_promise() {
    let app = app_on(
        ShareSafety::Hidden,
        MemoryStore::default(),
        FakeShareTest(None),
    );
    assert!(app.pending().is_none());
}

#[test]
fn the_share_tip_can_be_shown_again_from_help() {
    let mut app = app(FakeDialogs::default());
    app.handle(EditorAction::ShowShareTip);
    assert_eq!(app.pending(), Some(&PendingChoice::ShareTip));
}

#[test]
fn a_share_test_result_becomes_a_notice() {
    let tester = FakeShareTest(Some(Ok(ShareTestOutcome::PrompterVisible)));
    let mut app = app_on(ShareSafety::Hidden, MemoryStore::default(), tester);

    app.handle(EditorAction::TestShare);
    app.poll_share_test();

    assert!(!app.share_test_running());
    let notice = &app.notices().items()[0];
    assert_eq!(notice.level, crate::ui::notices::NoticeLevel::Error);
    assert!(notice.text.contains("can be captured"));
}

#[test]
fn a_hidden_prompter_is_reported_as_good_news() {
    let tester = FakeShareTest(Some(Ok(ShareTestOutcome::PrompterHidden)));
    let mut app = app_on(ShareSafety::Hidden, MemoryStore::default(), tester);

    app.handle(EditorAction::TestShare);
    app.poll_share_test();

    let notice = &app.notices().items()[0];
    assert_eq!(notice.level, crate::ui::notices::NoticeLevel::Info);
}

#[test]
fn a_share_test_that_never_answers_ends_with_an_error() {
    let mut app = app_on(
        ShareSafety::Hidden,
        MemoryStore::default(),
        FakeShareTest(None),
    );

    app.handle(EditorAction::TestShare);
    app.handle(EditorAction::TestShare);
    app.poll_share_test();

    // The fake dropped its callback without answering: that ends the test with an error.
    assert!(!app.share_test_running());
    assert!(notice_texts(&app)[0].contains("could not run"));
}

#[test]
fn a_refused_permission_explains_where_to_allow_it() {
    let tester = FakeShareTest(Some(Err(ShareTestError::PermissionDenied)));
    let mut app = app_on(ShareSafety::Hidden, MemoryStore::default(), tester);

    app.handle(EditorAction::TestShare);
    app.poll_share_test();

    assert!(notice_texts(&app)[0].contains("Screen Recording"));
}

// The control bar: scrub, speed slider and Section picker.

#[test]
fn the_scrub_bar_moves_to_a_share_of_the_script() {
    let (_dir, mut app) = playing_app(MemoryStore::default());

    app.handle(EditorAction::Seek(0.5));

    assert_eq!(app.reading().offset(), 300.0);
}

#[test]
fn the_speed_slider_sets_a_level_within_limits() {
    let mut app = app(FakeDialogs::default());

    app.handle(EditorAction::SetSpeed(12));
    assert_eq!(app.reading().speed(), SpeedLevel::new(12));
    app.handle(EditorAction::SetSpeed(99));
    assert_eq!(app.reading().speed(), SpeedLevel::new(SpeedLevel::MAX));
    assert_eq!(app.settings().speed, SpeedLevel::new(SpeedLevel::MAX));
}

#[test]
fn the_section_picker_lists_sections_and_goes_to_one() {
    let (_dir, mut app) = playing_app(MemoryStore::default());
    assert_eq!(app.section_titles(), vec!["Demo", "Q&A"]);

    app.handle(EditorAction::GoToSection(1));
    assert_eq!(app.reading().offset(), 300.0);

    // A Section the layout doesn't know about is ignored.
    app.handle(EditorAction::GoToSection(7));
    assert_eq!(app.reading().offset(), 300.0);
}

#[test]
fn menu_bar_toggles_flip_the_matching_settings() {
    let mut app = app(FakeDialogs::default());
    let ctx = egui::Context::default();
    let mirror = app.appearance().mirror;
    let on_top = app.appearance().always_on_top;

    app.menu_command(&ctx, MenuCommand::Mirror);
    app.menu_command(&ctx, MenuCommand::AlwaysOnTop);

    assert_eq!(app.appearance().mirror, !mirror);
    assert_eq!(app.appearance().always_on_top, !on_top);
}

#[test]
fn menu_bar_speed_items_act_like_the_keys() {
    let mut app = app(FakeDialogs::default());
    let ctx = egui::Context::default();
    let before = app.reading().speed().get();

    app.menu_command(&ctx, MenuCommand::Faster);

    assert_eq!(app.reading().speed().get(), before + 1);
}

#[test]
fn the_focus_hotkey_shows_the_prompter_and_keeps_click_through() {
    let mut app = app(FakeDialogs::default());
    app.hotkey(HotkeyAction::ToggleClickThrough);
    app.hotkey(HotkeyAction::TogglePrompter);
    assert!(app.appearance().click_through);

    app.hotkey(HotkeyAction::Focus);

    assert!(app.focus_pending());
    assert!(app.prompter_visible());
    assert!(
        app.appearance().click_through,
        "click-through is left alone"
    );
}

fn auto_pause() -> AutoPause {
    AutoPause {
        app_focused: false,
        unfocused_for: 1.0,
        already_handled: false,
        playing: true,
        click_through: false,
        enabled: true,
    }
}

#[test]
fn clicking_outside_while_playing_pauses() {
    assert!(should_auto_pause(auto_pause()));
}

#[test]
fn outside_clicks_are_ignored_when_they_should_be() {
    let cases = [
        AutoPause {
            app_focused: true,
            ..auto_pause()
        },
        AutoPause {
            unfocused_for: 0.05,
            ..auto_pause()
        },
        AutoPause {
            already_handled: true,
            ..auto_pause()
        },
        AutoPause {
            playing: false,
            ..auto_pause()
        },
        AutoPause {
            click_through: true,
            ..auto_pause()
        },
        AutoPause {
            enabled: false,
            ..auto_pause()
        },
    ];
    for case in cases {
        assert!(!should_auto_pause(case), "{case:?}");
    }
}

#[test]
fn the_reading_pauses_once_focus_has_been_away_a_moment() {
    let (_dir, mut app) = playing_app(MemoryStore::default());
    assert!(app.reading().is_animating());
    app.on_focus(true, 0.0);
    app.on_focus(false, 1.0);
    assert!(app.reading().is_animating(), "not straight away");
    app.on_focus(false, 1.5);
    assert!(!app.reading().is_animating());
    assert!(
        notice_texts(&app)
            .iter()
            .any(|t| t.contains("clicked outside"))
    );
}

#[test]
fn a_quick_hop_between_the_apps_own_windows_does_not_pause() {
    let (_dir, mut app) = playing_app(MemoryStore::default());
    assert!(app.reading().is_animating());
    app.on_focus(true, 0.0);
    app.on_focus(false, 1.0);
    app.on_focus(true, 1.1);
    app.on_focus(false, 5.0);
    app.on_focus(false, 5.1);
    assert!(app.reading().is_animating());
}

#[test]
fn playing_on_while_away_is_not_paused_again() {
    let (_dir, mut app) = playing_app(MemoryStore::default());
    assert!(app.reading().is_animating());
    app.on_focus(false, 0.0);
    app.on_focus(false, 1.0);
    assert!(!app.reading().is_animating());
    app.handle(EditorAction::TogglePlay);
    app.on_focus(false, 2.0);
    assert!(app.reading().is_animating());
}

#[test]
fn the_pause_on_outside_click_setting_can_be_turned_off() {
    let (_dir, mut app) = playing_app(MemoryStore::default());
    assert!(app.reading().is_animating());
    app.handle(EditorAction::SetPauseOnBlur(false));
    app.on_focus(false, 0.0);
    app.on_focus(false, 1.0);
    assert!(app.reading().is_animating());
    assert!(!app.settings().pause_on_blur);
}

#[test]
fn click_through_keeps_reading_when_focus_moves_away() {
    let (_dir, mut app) = playing_app(MemoryStore::default());
    assert!(app.reading().is_animating());
    app.hotkey(HotkeyAction::ToggleClickThrough);
    app.on_focus(false, 0.0);
    app.on_focus(false, 1.0);
    assert!(app.reading().is_animating());
}

fn auto_resume() -> AutoResume {
    AutoResume {
        came_back: true,
        paused_by_blur: true,
        still_paused: true,
        enabled: true,
    }
}

#[test]
fn coming_back_after_an_outside_click_pause_carries_on() {
    assert!(should_auto_resume(auto_resume()));
    for case in [
        AutoResume {
            came_back: false,
            ..auto_resume()
        },
        AutoResume {
            paused_by_blur: false,
            ..auto_resume()
        },
        AutoResume {
            still_paused: false,
            ..auto_resume()
        },
        AutoResume {
            enabled: false,
            ..auto_resume()
        },
    ] {
        assert!(!should_auto_resume(case), "{case:?}");
    }
}

#[test]
fn the_reading_carries_on_when_focus_comes_back() {
    let (_dir, mut app) = playing_app(MemoryStore::default());
    app.on_focus(false, 0.0);
    app.on_focus(false, 1.0);
    assert!(!app.reading().is_animating());

    app.on_focus(true, 3.0);

    assert!(app.reading().is_animating());
}

#[test]
fn a_pause_the_presenter_chose_stays_paused_when_focus_comes_back() {
    let (_dir, mut app) = playing_app(MemoryStore::default());
    app.handle(EditorAction::TogglePlay);
    app.on_focus(false, 0.0);
    app.on_focus(false, 1.0);
    app.on_focus(true, 3.0);
    assert!(!app.reading().is_animating());
}

#[test]
fn carrying_on_when_back_can_be_turned_off() {
    let (_dir, mut app) = playing_app(MemoryStore::default());
    app.handle(EditorAction::SetResumeOnFocus(false));
    app.on_focus(false, 0.0);
    app.on_focus(false, 1.0);
    app.on_focus(true, 3.0);
    assert!(!app.reading().is_animating());
    assert!(!app.settings().resume_on_focus);
}

#[test]
fn moving_the_reading_while_away_means_no_carrying_on() {
    let (_dir, mut app) = playing_app(MemoryStore::default());
    app.on_focus(false, 0.0);
    app.on_focus(false, 1.0);
    app.handle(EditorAction::Jump(Jump::NextSection));
    app.on_focus(true, 3.0);
    assert!(!app.reading().is_animating());
}

#[test]
fn clicking_play_to_come_back_plays_once_without_a_second_toggle() {
    let (_dir, mut app) = playing_app(MemoryStore::default());
    app.on_focus(false, 0.0);
    app.on_focus(false, 1.0);
    // The click lands on Play in the same frame focus comes back.
    app.handle(EditorAction::TogglePlay);
    app.on_focus(true, 3.0);
    assert!(app.reading().is_animating());
}

#[test]
fn the_pause_notice_says_how_it_will_carry_on() {
    let (_dir, mut app) = playing_app(MemoryStore::default());
    app.on_focus(false, 0.0);
    app.on_focus(false, 1.0);
    assert!(
        notice_texts(&app)
            .iter()
            .any(|t| t.ends_with("Click back to resume."))
    );
    app.on_focus(true, 3.0);
    let texts = notice_texts(&app);
    assert!(!texts.iter().any(|t| t.starts_with("Paused")), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Resumed."), "{texts:?}");
}

#[test]
fn placing_under_the_camera_and_back_restores_the_old_spot() {
    let mut app = app(FakeDialogs::default());
    let mut appearance = app.appearance().clone();
    appearance.placement = Placement::BottomCenter;
    app.handle(EditorAction::SetAppearance(appearance));

    app.handle(EditorAction::ToggleUnderCamera);
    assert_eq!(app.appearance().placement, Placement::UnderCamera);
    app.handle(EditorAction::ToggleUnderCamera);
    assert_eq!(app.appearance().placement, Placement::BottomCenter);
}

#[test]
fn choosing_under_the_camera_in_settings_also_remembers_the_old_spot() {
    let mut app = app(FakeDialogs::default());
    let mut appearance = app.appearance().clone();
    appearance.placement = Placement::TopLeft;
    app.handle(EditorAction::SetAppearance(appearance.clone()));
    appearance.placement = Placement::UnderCamera;
    app.handle(EditorAction::SetAppearance(appearance));

    app.handle(EditorAction::ToggleUnderCamera);
    assert_eq!(app.appearance().placement, Placement::TopLeft);
}

#[test]
fn leaving_the_camera_with_nothing_remembered_goes_to_the_top_centre() {
    let mut app = app(FakeDialogs::default());
    let mut appearance = app.appearance().clone();
    appearance.placement = Placement::UnderCamera;
    app.handle(EditorAction::SetAppearance(appearance));
    app.handle(EditorAction::ToggleUnderCamera);
    app.handle(EditorAction::ToggleUnderCamera);
    app.handle(EditorAction::ToggleUnderCamera);
    assert_eq!(app.appearance().placement, Placement::TopCenter);
}

#[test]
fn clicker_buttons_move_and_play_the_script() {
    use crate::settings::clicker::ClickerAction as A;
    let (_dir, mut app) = playing_app(MemoryStore::default());
    app.handle(EditorAction::Clicker(A::Pause));
    assert!(!app.reading().is_animating());
    app.handle(EditorAction::Clicker(A::Resume));
    assert!(app.reading().is_animating());
    app.handle(EditorAction::Clicker(A::NextParagraph));
    let moved = app.reading().offset();
    assert!(moved > 0.0);
    app.handle(EditorAction::Clicker(A::PlayFromTop));
    assert_eq!(app.reading().offset(), 0.0);
    assert!(app.reading().is_animating());
    app.handle(EditorAction::Clicker(A::PlayPause));
    assert!(!app.reading().is_animating());
}

#[test]
fn a_clicker_key_the_app_already_uses_is_refused_with_a_notice() {
    use crate::settings::clicker::{ClickerAction, ClickerKey};
    let mut app = app(FakeDialogs::default());
    app.handle(EditorAction::SetClickerKey(
        ClickerAction::Pause,
        ClickerKey::new("Space"),
    ));
    assert!(app.settings().clicker.custom.is_empty());
    assert!(notice_texts(&app).iter().any(|t| t.contains("Space")));
}

#[test]
fn fitting_the_speed_to_the_target_picks_a_level_that_ends_on_time() {
    let (_dir, mut app) = playing_app(MemoryStore::default());
    app.handle(EditorAction::TogglePlay);
    app.handle(EditorAction::SetTarget(Some(1)));
    app.handle(EditorAction::FitSpeedToTarget);
    assert_eq!(app.reading().speed().get(), crate::reading::SpeedLevel::MAX);
    app.handle(EditorAction::SetTarget(Some(100_000)));
    app.handle(EditorAction::FitSpeedToTarget);
    assert_eq!(app.reading().speed().get(), crate::reading::SpeedLevel::MIN);
    assert!(
        notice_texts(&app)
            .iter()
            .any(|t| t.starts_with("Speed set to"))
    );
    assert_eq!(app.settings().target_seconds, Some(100_000));
}

#[test]
fn fitting_without_a_target_does_nothing() {
    let (_dir, mut app) = playing_app(MemoryStore::default());
    let before = app.reading().speed();
    app.handle(EditorAction::FitSpeedToTarget);
    assert_eq!(app.reading().speed(), before);
}

/// An app with [`SECTIONED`] open from a file and laid out, paused in the Q&A Section.
fn app_in_qa() -> (tempfile::TempDir, PathBuf, LecternApp) {
    let dir = tempfile::tempdir().unwrap();
    let path = file(&dir, "talk.md", SECTIONED);
    let mut app = app(FakeDialogs::default());
    app.open_path(&path);
    let (end, anchors) = sectioned_layout();
    app.apply_layout(end, anchors);
    app.handle(EditorAction::Jump(Jump::NextSection));
    app.handle(EditorAction::Jump(Jump::NextSection));
    assert_eq!(app.reading().offset(), 300.0);
    (dir, path, app)
}

const SECTIONED_WITH_NEW_TOP: &str =
    "Welcome, everyone.\n\n## Agenda\n\nToday.\n\n## Demo\n\nShow it.\n\n## Q&A\n\nAsk away.\n";

#[test]
fn a_script_changed_in_another_app_reloads_and_keeps_the_place() {
    let (_dir, path, mut app) = app_in_qa();
    std::fs::write(&path, SECTIONED_WITH_NEW_TOP).unwrap();

    app.check_file(10.0);
    assert_eq!(
        app.document().text(),
        SECTIONED,
        "waits for the change to settle"
    );
    app.check_file(11.0);
    assert_eq!(app.document().text(), SECTIONED_WITH_NEW_TOP);
    assert!(notice_texts(&app).iter().any(|t| t.starts_with("Reloaded")));

    // The new layout has one more Section above Q&A.
    app.apply_layout(
        800.0,
        Anchors::new(
            vec![0.0, 100.0, 200.0, 300.0, 400.0, 500.0, 600.0],
            vec![100.0, 300.0, 500.0],
        ),
    );
    assert_eq!(app.reading().offset(), 500.0, "still at Q&A");
}

#[test]
fn unsaved_edits_ask_before_reloading() {
    let (_dir, path, mut app) = app_in_qa();
    app.edit_buffer.push_str("\nMy edit.\n");
    app.handle(EditorAction::TextChanged);
    std::fs::write(&path, SECTIONED_WITH_NEW_TOP).unwrap();
    app.check_file(10.0);
    app.check_file(11.0);
    assert!(matches!(
        app.pending,
        Some(PendingChoice::ChangedOnDisk { .. })
    ));
    assert!(app.document().text().ends_with("My edit.\n"));

    app.handle(EditorAction::ReloadFromDisk);
    assert_eq!(app.document().text(), SECTIONED_WITH_NEW_TOP);
    assert!(app.pending.is_none());
}

#[test]
fn the_apps_own_save_does_not_trigger_a_reload() {
    let (_dir, _path, mut app) = app_in_qa();
    app.edit_buffer.push_str("\nMore.\n");
    app.handle(EditorAction::TextChanged);
    app.handle(EditorAction::Save);
    app.check_file(10.0);
    app.check_file(11.0);
    assert!(!notice_texts(&app).iter().any(|t| t.starts_with("Reloaded")));
    assert!(app.pending.is_none());
}

#[test]
fn the_script_saves_itself_a_moment_after_typing_stops() {
    let (_dir, path, mut app) = app_in_qa();
    app.edit_buffer.push_str("\nAdded.\n");
    app.handle(EditorAction::TextChanged);
    app.autosave_tick(0.0);
    app.autosave_tick(1.0);
    assert!(app.document().is_dirty(), "not while typing");
    app.autosave_tick(1.6);
    assert!(!app.document().is_dirty());
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .ends_with("Added.\n")
    );
    // Its own save is not reported as a change from another app.
    app.check_file(5.0);
    app.check_file(6.0);
    assert!(!notice_texts(&app).iter().any(|t| t.starts_with("Reloaded")));
}

#[test]
fn with_autosave_off_edits_wait_for_a_save() {
    let (_dir, path, mut app) = app_in_qa();
    app.handle(EditorAction::SetAutosave(false));
    app.edit_buffer.push_str("\nAdded.\n");
    app.handle(EditorAction::TextChanged);
    app.autosave_tick(0.0);
    app.autosave_tick(5.0);
    assert!(app.document().is_dirty());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), SECTIONED);
    assert!(!app.settings().autosave);
}

#[test]
fn quitting_with_autosave_saves_instead_of_asking() {
    let (_dir, path, mut app) = app_in_qa();
    app.edit_buffer.push_str("\nLast words.\n");
    app.handle(EditorAction::TextChanged);
    app.handle(EditorAction::Quit);
    assert!(app.pending.is_none());
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .ends_with("Last words.\n")
    );
}

#[test]
fn an_untitled_script_is_kept_and_offered_back_next_time() {
    let store = MemoryStore::default();
    let mut app = app_with(FakeDialogs::default(), store.clone());
    app.edit_buffer = "A draft.".to_owned();
    app.handle(EditorAction::TextChanged);
    app.autosave_tick(0.0);
    app.autosave_tick(2.0);
    assert_eq!(store.0.borrow().recovery.as_deref(), Some("A draft."));

    let mut next = app_with(FakeDialogs::default(), store.clone());
    assert!(matches!(
        next.pending,
        Some(PendingChoice::RecoverUntitled { .. })
    ));
    next.handle(EditorAction::RestoreRecovery);
    assert_eq!(next.document().text(), "A draft.");
    assert!(next.document().is_dirty());
}

#[test]
fn discarding_the_kept_script_forgets_it() {
    let store = MemoryStore::default();
    store.0.borrow_mut().recovery = Some("Old draft.".to_owned());
    let mut app = app_with(FakeDialogs::default(), store.clone());
    app.handle(EditorAction::DiscardRecovery);
    assert!(app.pending.is_none());
    assert_eq!(store.0.borrow().recovery, None);
}

#[test]
fn turning_off_hiding_from_shares_warns_and_is_remembered() {
    let mut app = app_on(
        ShareSafety::HiddenWhereAllowed,
        MemoryStore::default(),
        FakeShareTest(None),
    );
    assert!(app.settings().hide_from_shares, "on by default");
    assert_eq!(app.share_safety(), ShareSafety::HiddenWhereAllowed);

    app.handle(EditorAction::SetHideFromShares(false));
    assert!(!app.settings().hide_from_shares);
    assert_eq!(app.share_safety(), ShareSafety::Off);
    assert_eq!(app.share_safety().badge(), Some("● Visible in shares"));
    assert!(
        notice_texts(&app)
            .iter()
            .any(|t| t.contains("now visible in screen shares"))
    );

    app.handle(EditorAction::SetHideFromShares(true));
    assert_eq!(app.share_safety(), ShareSafety::HiddenWhereAllowed);
    assert!(
        notice_texts(&app)
            .iter()
            .any(|t| t.contains("Hidden from screen sharing again"))
    );
}

#[test]
fn the_share_test_says_the_prompter_is_capturable_on_purpose_when_hiding_is_off() {
    let tester = FakeShareTest(Some(Ok(ShareTestOutcome::PrompterVisible)));
    let mut app = app_on(ShareSafety::Hidden, MemoryStore::default(), tester);
    app.handle(EditorAction::SetHideFromShares(false));
    app.handle(EditorAction::TestShare);
    assert!(!app.share_test_running());
    assert!(notice_texts(&app).iter().any(|t| t.contains("on purpose")));
}
