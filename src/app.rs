//! Composition root: owns app state, runs the windows and carries out their actions.

use std::path::PathBuf;

use eframe::egui;

use crate::reading::Reading;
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

pub fn run(initial_script: Option<PathBuf>) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Teleprompter")
            .with_inner_size([560.0, 680.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Teleprompter",
        options,
        Box::new(|cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);
            crate::ui::fonts::install(&cc.egui_ctx);
            let mut app = TeleprompterApp::new(Box::new(NativePicker));
            if let Some(path) = initial_script {
                app.open_path(&path);
            }
            Ok(Box::new(app))
        }),
    )
}

/// Longest frame step fed to the Reading, so a stall never jumps the Script far ahead.
const MAX_FRAME_SECONDS: f32 = 0.1;

pub struct TeleprompterApp {
    document: ScriptDocument,
    reading: Reading,
    /// From the Prompter window's last layout.
    end_offset: f32,
    notices: Notices,
    exclusion: ScreenShareExclusion,
    picker: Box<dyn ScriptPicker>,
}

impl TeleprompterApp {
    pub fn new(picker: Box<dyn ScriptPicker>) -> Self {
        Self {
            document: ScriptDocument::new_untitled(),
            reading: Reading::default(),
            end_offset: 0.0,
            notices: Notices::default(),
            exclusion: ScreenShareExclusion::default(),
            picker,
        }
    }

    pub fn document(&self) -> &ScriptDocument {
        &self.document
    }

    pub fn reading(&self) -> &Reading {
        &self.reading
    }

    pub fn notices(&self) -> &Notices {
        &self.notices
    }

    pub fn handle(&mut self, action: EditorAction) {
        match action {
            EditorAction::Open => self.open(),
            EditorAction::TogglePlay => self.reading.toggle_play(),
            EditorAction::Faster => self.reading.faster(),
            EditorAction::Slower => self.reading.slower(),
            EditorAction::SetCountdown(enabled) => self.reading.set_countdown_enabled(enabled),
        }
    }

    fn open(&mut self) {
        if let Some(path) = self.picker.pick_script() {
            self.open_path(&path);
        }
    }

    /// Opens the Script at `path`. A failure becomes a notice and keeps the current Script.
    pub fn open_path(&mut self, path: &std::path::Path) {
        match ScriptDocument::load(path) {
            Ok(document) => {
                self.document = document;
                self.reading = Reading::new(self.reading.speed(), self.reading.countdown_enabled());
            }
            Err(err) => self.notices.error(err.to_string()),
        }
    }
}

impl eframe::App for TeleprompterApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let dt = ctx.input(|i| i.stable_dt).min(MAX_FRAME_SECONDS);
        self.reading.tick(dt, prompter::FONT_SIZE, self.end_offset);

        for action in editor::show(ui, &self.document, &self.reading, &mut self.notices) {
            self.handle(action);
        }
        let prompter = prompter::show(&ctx, &self.document, &self.reading);
        self.end_offset = prompter.end_offset;
        if prompter.toggle_play {
            self.handle(EditorAction::TogglePlay);
        }
        if self.reading.is_animating() {
            ctx.request_repaint();
        }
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
    fn controls_reach_the_reading() {
        let mut app = TeleprompterApp::new(Box::new(FixedPicker(None)));
        app.handle(EditorAction::Faster);
        app.handle(EditorAction::SetCountdown(false));
        app.handle(EditorAction::TogglePlay);

        assert_eq!(app.reading().speed().get(), 6);
        assert_eq!(app.reading().phase(), crate::reading::Phase::Playing);
    }

    #[test]
    fn cancelling_the_dialog_does_nothing() {
        let mut app = TeleprompterApp::new(Box::new(FixedPicker(None)));
        app.handle(EditorAction::Open);
        assert!(app.notices().items().is_empty());
    }
}
