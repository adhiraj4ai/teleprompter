//! Composition root: owns app state, runs the windows and carries out their actions.

use std::path::PathBuf;

use eframe::egui;

use crate::script::ScriptDocument;
use crate::ui::{
    editor, editor::EditorAction, exclusion::ScreenShareExclusion, notices::Notices, prompter,
};

/// Asks the presenter for a Script file. A trait so the app can be tested without dialogs.
pub trait ScriptPicker {
    fn pick_script(&self) -> Option<PathBuf>;
}

/// Native file dialogs.
pub struct NativePicker;

impl ScriptPicker for NativePicker {
    fn pick_script(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("Script", &["txt", "md", "markdown"])
            .pick_file()
    }
}

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Teleprompter")
            .with_inner_size([560.0, 680.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Teleprompter",
        options,
        Box::new(|_cc| Ok(Box::new(TeleprompterApp::new(Box::new(NativePicker))))),
    )
}

pub struct TeleprompterApp {
    document: ScriptDocument,
    notices: Notices,
    exclusion: ScreenShareExclusion,
    picker: Box<dyn ScriptPicker>,
}

impl TeleprompterApp {
    pub fn new(picker: Box<dyn ScriptPicker>) -> Self {
        Self {
            document: ScriptDocument::new_untitled(),
            notices: Notices::default(),
            exclusion: ScreenShareExclusion::default(),
            picker,
        }
    }

    pub fn document(&self) -> &ScriptDocument {
        &self.document
    }

    pub fn notices(&self) -> &Notices {
        &self.notices
    }

    pub fn handle(&mut self, action: EditorAction) {
        match action {
            EditorAction::Open => self.open(),
        }
    }

    fn open(&mut self) {
        let Some(path) = self.picker.pick_script() else {
            return;
        };
        match ScriptDocument::load(&path) {
            Ok(document) => self.document = document,
            Err(err) => self.notices.error(err.to_string()),
        }
    }
}

impl eframe::App for TeleprompterApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        for action in editor::show(ui, &self.document, &mut self.notices) {
            self.handle(action);
        }
        prompter::show(&ctx, &self.document);
        self.exclusion.ensure(&ctx, egui::ViewportId::ROOT);
        self.exclusion.ensure(&ctx, prompter::viewport_id());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FixedPicker(Option<PathBuf>);

    impl ScriptPicker for FixedPicker {
        fn pick_script(&self) -> Option<PathBuf> {
            self.0.clone()
        }
    }

    #[test]
    fn opening_a_script_replaces_the_document() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("talk.txt");
        std::fs::write(&path, "Hi.").unwrap();
        let mut app = TeleprompterApp::new(Box::new(FixedPicker(Some(path))));

        app.handle(EditorAction::Open);

        assert_eq!(app.document().display_name(), "talk.txt");
        assert!(app.notices().items().is_empty());
    }

    #[test]
    fn a_failed_open_becomes_a_notice_and_keeps_the_document() {
        let mut app = TeleprompterApp::new(Box::new(FixedPicker(Some("/nope/missing.txt".into()))));

        app.handle(EditorAction::Open);

        assert_eq!(app.document().display_name(), "Untitled");
        assert_eq!(app.notices().items().len(), 1);
    }

    #[test]
    fn cancelling_the_dialog_does_nothing() {
        let mut app = TeleprompterApp::new(Box::new(FixedPicker(None)));
        app.handle(EditorAction::Open);
        assert!(app.notices().items().is_empty());
    }
}
