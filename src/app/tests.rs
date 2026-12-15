use std::cell::RefCell;

use super::*;
use crate::reading::Phase;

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
}

fn app(dialogs: FakeDialogs) -> TeleprompterApp {
    TeleprompterApp::new(Box::new(dialogs))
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
