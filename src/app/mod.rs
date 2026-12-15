//! Composition root: owns app state, runs the windows and carries out their actions.

mod dialogs;

use std::path::{Path, PathBuf};

use eframe::egui;

pub use dialogs::{FileDialogs, NativeDialogs};

use crate::reading::{Anchors, Reading};
use crate::script::{ScriptDocument, ScriptError};
use crate::settings::{Appearance, FontSize, Placement};
use crate::ui::editor::{self, EditorAction, EditorView, PendingChoice};
use crate::ui::prompter::{PrompterEvent, PrompterView, PrompterWindow};
use crate::ui::{exclusion::ScreenShareExclusion, notices::Notices, prompter};

/// Longest frame step fed to the Reading, so a stall never jumps the Script far ahead.
const MAX_FRAME_SECONDS: f32 = 0.1;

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
            let mut app = TeleprompterApp::new(Box::new(NativeDialogs));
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
    prompter_window: PrompterWindow,
    /// From the Prompter window's last layout.
    end_offset: f32,
    anchors: Anchors,
    notices: Notices,
    pending: Option<PendingChoice<Next>>,
    quit_confirmed: bool,
    exclusion: ScreenShareExclusion,
    dialogs: Box<dyn FileDialogs>,
}

impl TeleprompterApp {
    pub fn new(dialogs: Box<dyn FileDialogs>) -> Self {
        Self {
            document: ScriptDocument::new_untitled(),
            edit_buffer: String::new(),
            reading: Reading::default(),
            appearance: Appearance::default(),
            prompter_window: PrompterWindow::default(),
            end_offset: 0.0,
            anchors: Anchors::default(),
            notices: Notices::default(),
            pending: None,
            quit_confirmed: false,
            exclusion: ScreenShareExclusion::default(),
            dialogs,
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
            EditorAction::SaveThenContinue => self.resolve_unsaved(true),
            EditorAction::DiscardThenContinue => self.resolve_unsaved(false),
            EditorAction::OpenLossy => self.open_lossy(),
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
        match ScriptDocument::load(path) {
            Ok(document) => self.replace_document(document),
            Err(ScriptError::InvalidEncoding { path }) => {
                self.pending = Some(PendingChoice::OpenLossy { path });
            }
            Err(err) => self.notices.error(err.to_string()),
        }
    }

    fn open_lossy(&mut self) {
        let Some(PendingChoice::OpenLossy { path }) = self.pending.take() else {
            return;
        };
        match ScriptDocument::load_lossy(&path) {
            Ok(document) => {
                self.replace_document(document);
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
        self.report_save(result)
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
            pending: self.pending.as_ref(),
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
        self.end_offset = prompter.end_offset;
        self.anchors = prompter.anchors;
        self.reading.clamp_to(self.end_offset);
        for event in prompter.events {
            self.handle_prompter(event);
        }

        self.exclusion.ensure(&ctx, egui::ViewportId::ROOT);
        self.exclusion.ensure(&ctx, prompter::viewport_id());
        self.handle_close_request(&ctx);
        if self.reading.is_animating() {
            ctx.request_repaint();
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Transparent, so the Prompter's own background alpha decides what shows through.
        [0.0; 4]
    }
}

#[cfg(test)]
mod tests;
