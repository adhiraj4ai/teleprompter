//! The editor window (the root viewport): menu, Reading controls and the Script.

use eframe::egui;

use crate::reading::{Phase, Reading};
use crate::script::ScriptDocument;

use super::notices::Notices;

/// What the presenter asked for in the editor window this frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorAction {
    Open,
    TogglePlay,
    Faster,
    Slower,
    SetCountdown(bool),
}

pub fn show(
    ui: &mut egui::Ui,
    document: &ScriptDocument,
    reading: &Reading,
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
        reading_controls(ui, reading, &mut actions);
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

fn reading_controls(ui: &mut egui::Ui, reading: &Reading, actions: &mut Vec<EditorAction>) {
    ui.horizontal_wrapped(|ui| {
        let play_label = match reading.phase() {
            Phase::Playing | Phase::Countdown { .. } => "⏸ Pause",
            Phase::Idle | Phase::Paused | Phase::Finished => "▶ Play",
        };
        if ui.button(play_label).clicked() {
            actions.push(EditorAction::TogglePlay);
        }
        ui.separator();
        if ui.button("Slower").clicked() {
            actions.push(EditorAction::Slower);
        }
        ui.label(format!("Speed {}", reading.speed().get()));
        if ui.button("Faster").clicked() {
            actions.push(EditorAction::Faster);
        }
        ui.separator();
        let mut countdown = reading.countdown_enabled();
        if ui.checkbox(&mut countdown, "3-2-1 countdown").changed() {
            actions.push(EditorAction::SetCountdown(countdown));
        }
    });
}
