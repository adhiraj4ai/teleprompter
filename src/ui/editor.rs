//! The editor window (the root viewport): menu, controls and the Script.

use eframe::egui;

use crate::script::ScriptDocument;

use super::notices::Notices;

/// What the presenter asked for in the editor window this frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorAction {
    Open,
}

pub fn show(
    ui: &mut egui::Ui,
    document: &ScriptDocument,
    notices: &mut Notices,
) -> Vec<EditorAction> {
    let mut actions = Vec::new();
    egui::Panel::top("menu").show(ui, |ui| {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.button("Open…").clicked() {
                    actions.push(EditorAction::Open);
                }
            });
        });
        notices.show(ui);
    });
    egui::CentralPanel::default().show(ui, |ui| {
        ui.heading(document.display_name());
        egui::ScrollArea::vertical().show(ui, |ui| {
            let mut text = document.text();
            ui.add_sized(ui.available_size(), egui::TextEdit::multiline(&mut text));
        });
    });
    actions
}
