//! The modal questions the app asks before it goes on.

use eframe::egui;

use crate::platform::SHARE_TIP;

use super::action::{PendingChoice, UiAction};

/// Shows `choice` as a modal and records the presenter's answer.
pub fn show<Next>(ctx: &egui::Context, choice: &PendingChoice<Next>, actions: &mut Vec<UiAction>) {
    egui::Modal::new(egui::Id::unique("pending-choice")).show(ctx, |ui| {
        ui.set_max_width(360.0);
        match choice {
            PendingChoice::UnsavedChanges { name, .. } => {
                ui.heading(format!("Save changes to \"{name}\"?"));
                ui.label("Your edits will be lost if you don't save them.");
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        actions.push(UiAction::SaveThenContinue);
                    }
                    if ui.button("Don't save").clicked() {
                        actions.push(UiAction::DiscardThenContinue);
                    }
                    if ui.button("Cancel").clicked() {
                        actions.push(UiAction::CancelChoice);
                    }
                });
            }
            PendingChoice::Resume { title, .. } => {
                ui.heading(format!("Resume from \"{title}\"?"));
                ui.label("You were in this Section the last time you read this Script.");
                ui.horizontal(|ui| {
                    if ui.button("Resume").clicked() {
                        actions.push(UiAction::Resume);
                    }
                    if ui.button("Start from the top").clicked() {
                        actions.push(UiAction::CancelChoice);
                    }
                });
            }
            PendingChoice::HotkeyPermission { binding, .. } => {
                ui.heading(format!("{} needs a permission", binding.label()));
                ui.label(
                    "macOS only lets apps watch media keys with Accessibility permission. \
                     After you continue, allow Teleprompter in System Settings › Privacy & \
                     Security › Accessibility. Ordinary key combinations need no permission.",
                );
                ui.horizontal(|ui| {
                    if ui.button("Continue").clicked() {
                        actions.push(UiAction::AllowPermission);
                    }
                    if ui.button("Cancel").clicked() {
                        actions.push(UiAction::CancelChoice);
                    }
                });
            }
            PendingChoice::ShareTip => {
                ui.heading("Keeping the Prompter out of your share");
                ui.label(SHARE_TIP);
                ui.label(
                    egui::RichText::new("You can see this again in Settings › Screen sharing.")
                        .weak(),
                );
                if ui.button("Got it").clicked() {
                    actions.push(UiAction::DismissShareTip);
                }
            }
            PendingChoice::OpenLossy { path } => {
                ui.heading("This file isn't UTF-8 or UTF-16 text");
                ui.label(format!(
                    "\"{}\" can still be opened, but characters that can't be read will be replaced.",
                    path.display()
                ));
                ui.horizontal(|ui| {
                    if ui.button("Open anyway").clicked() {
                        actions.push(UiAction::OpenLossy);
                    }
                    if ui.button("Cancel").clicked() {
                        actions.push(UiAction::CancelChoice);
                    }
                });
            }
        }
    });
}
