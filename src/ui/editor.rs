//! The Script drawer, and the actions every part of the window reports.

use std::path::PathBuf;

use eframe::egui;

use crate::hotkeys::{Binding, HotkeyAction};
use crate::platform::{SHARE_TIP, ShareSafety};
use crate::reading::{Jump, SpeedLevel};
use crate::script::{ScriptDocument, ScriptStats, stats};
use crate::settings::{Appearance, MouseActions};

/// What the presenter asked for this frame.
#[derive(Debug, Clone, PartialEq)]
pub enum EditorAction {
    Open,
    OpenPath(PathBuf),
    New,
    Save,
    SaveAs,
    Quit,
    /// The editor buffer changed.
    TextChanged,
    TogglePlay,
    Faster,
    Slower,
    /// Pick a Scroll speed level directly.
    SetSpeed(u8),
    SetCountdown(bool),
    Jump(Jump),
    /// Scrub to this fraction (0.0 to 1.0) of the Script.
    Seek(f32),
    /// Go to the start of Section `index`, counted from 0.
    GoToSection(usize),
    FontLarger,
    FontSmaller,
    FontReset,
    SetAppearance(Appearance),
    SetMouse(MouseActions),
    /// Bind (or with `None`, unbind) a global hotkey.
    SetHotkey(HotkeyAction, Option<Binding>),
    ResetHotkeys,
    /// Go ahead with a binding that needs an OS permission.
    AllowPermission,
    SetPrompterVisible(bool),
    ShowShareTip,
    DismissShareTip,
    TestShare,
    SaveThenContinue,
    DiscardThenContinue,
    OpenLossy,
    /// Go to the Section the presenter was in last time.
    Resume,
    ClearRecent,
    CancelChoice,
}

/// A question waiting for the presenter's answer before the app goes on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingChoice<Next> {
    UnsavedChanges {
        name: String,
        then: Next,
    },
    OpenLossy {
        path: PathBuf,
    },
    /// Offer to go back to Section `section`, titled `title`.
    Resume {
        title: String,
        section: usize,
    },
    /// Explain the permission `binding` needs before binding it to `action`.
    HotkeyPermission {
        action: HotkeyAction,
        binding: Binding,
    },
    /// The safe-setup advice for screen sharing.
    ShareTip,
}

/// What the editor shows about screen-share safety.
#[derive(Debug, Clone, Copy)]
pub struct ShareView {
    pub safety: ShareSafety,
    /// "Test my share" exists on this OS.
    pub test_available: bool,
    pub test_running: bool,
}

/// The Script pop-up: file buttons above a text editor.
pub fn script_popup(
    ui: &mut egui::Ui,
    document: &ScriptDocument,
    speed: SpeedLevel,
    buffer: &mut String,
    recent: &[PathBuf],
    actions: &mut Vec<EditorAction>,
) {
    ui.horizontal(|ui| {
        let name = document.display_name();
        let (text, tip, color) = if document.is_dirty() {
            (
                format!("● {name}"),
                "Unsaved changes",
                ui.visuals().warn_fg_color,
            )
        } else {
            (name, "Saved", ui.visuals().weak_text_color())
        };
        ui.label(egui::RichText::new(text).strong().color(color))
            .on_hover_text(tip);
    });
    ui.add_space(2.0);
    file_buttons(ui, recent, actions);
    ui.add_space(4.0);
    egui::Panel::bottom("script-stats")
        .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(0, 6)))
        .show_separator_line(false)
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new(stats_line(stats(document.blocks()), speed))
                    .small()
                    .weak(),
            )
            .on_hover_text(
                "Spoken words only: headings, code and Cues aren't counted. \
                 The time is at the current Scroll speed.",
            );
        });
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let edit = egui::TextEdit::multiline(buffer)
                .hint_text(
                    "Type or paste your Script here. ## headings start Topics; [PAUSE] is a Cue.",
                )
                .font(egui::TextStyle::Monospace)
                .desired_width(f32::INFINITY)
                .lock_focus(true);
            if ui.add_sized(ui.available_size(), edit).changed() {
                actions.push(EditorAction::TextChanged);
            }
        });
}

/// "412 words · 3 Cues · about 2:45 at speed 5".
pub fn stats_line(stats: ScriptStats, speed: SpeedLevel) -> String {
    let words = match stats.words {
        1 => "1 word".to_owned(),
        n => format!("{n} words"),
    };
    let cues = match stats.cues {
        0 => String::new(),
        1 => " · 1 Cue".to_owned(),
        n => format!(" · {n} Cues"),
    };
    let time = super::chrome::format_duration(speed.reading_seconds(stats.words));
    format!("{words}{cues} · about {time} at speed {}", speed.get())
}

fn file_buttons(ui: &mut egui::Ui, recent: &[PathBuf], actions: &mut Vec<EditorAction>) {
    const BUTTON_HEIGHT: f32 = 26.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.spacing_mut().button_padding = egui::vec2(10.0, 4.0);
        for (label, tip, action) in [
            ("🗋 New", "New Script (⌘N)", EditorAction::New),
            (
                "📂 Open…",
                "Open a .md or .txt file (⌘O)",
                EditorAction::Open,
            ),
        ] {
            if ui
                .add(egui::Button::new(label).min_size(egui::vec2(0.0, BUTTON_HEIGHT)))
                .on_hover_text(tip)
                .clicked()
            {
                actions.push(action);
            }
        }
        ui.add_enabled_ui(!recent.is_empty(), |ui| {
            ui.menu_button("Recent ▾", |ui| recent_menu(ui, recent, actions));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            for (label, tip, action) in [
                ("Save As…", "Save to a new file (⇧⌘S)", EditorAction::SaveAs),
                ("💾 Save", "Save (⌘S)", EditorAction::Save),
            ] {
                if ui
                    .add(egui::Button::new(label).min_size(egui::vec2(0.0, BUTTON_HEIGHT)))
                    .on_hover_text(tip)
                    .clicked()
                {
                    actions.push(action);
                }
            }
        });
    });
}

/// The ☰ menu in the title bar.
pub fn main_menu(
    ui: &mut egui::Ui,
    recent: &[PathBuf],
    share: ShareView,
    actions: &mut Vec<EditorAction>,
) {
    for (label, action) in [("New", EditorAction::New), ("Open…", EditorAction::Open)] {
        if ui.button(label).clicked() {
            actions.push(action);
        }
    }
    ui.add_enabled_ui(!recent.is_empty(), |ui| {
        ui.menu_button("Open Recent", |ui| recent_menu(ui, recent, actions));
    });
    ui.separator();
    for (label, action) in [
        ("Save", EditorAction::Save),
        ("Save As…", EditorAction::SaveAs),
    ] {
        if ui.button(label).clicked() {
            actions.push(action);
        }
    }
    ui.separator();
    if ui.button("Screen-share tips").clicked() {
        actions.push(EditorAction::ShowShareTip);
    }
    if share.test_available {
        let test = ui.add_enabled(!share.test_running, egui::Button::new("Test my share"));
        if test.clicked() {
            actions.push(EditorAction::TestShare);
        }
    }
    ui.separator();
    if ui.button("Quit").clicked() {
        actions.push(EditorAction::Quit);
    }
}

fn recent_menu(ui: &mut egui::Ui, recent: &[PathBuf], actions: &mut Vec<EditorAction>) {
    for path in recent {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let button = ui.button(name).on_hover_text(path.display().to_string());
        if button.clicked() {
            actions.push(EditorAction::OpenPath(path.clone()));
        }
    }
    ui.separator();
    if ui.button("Clear Recent").clicked() {
        actions.push(EditorAction::ClearRecent);
    }
}

pub fn shortcuts(ctx: &egui::Context, actions: &mut Vec<EditorAction>) {
    use egui::{Key, KeyboardShortcut, Modifiers};
    let table = [
        (
            KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::S),
            EditorAction::SaveAs,
        ),
        (
            KeyboardShortcut::new(Modifiers::COMMAND, Key::S),
            EditorAction::Save,
        ),
        (
            KeyboardShortcut::new(Modifiers::COMMAND, Key::O),
            EditorAction::Open,
        ),
        (
            KeyboardShortcut::new(Modifiers::COMMAND, Key::N),
            EditorAction::New,
        ),
        (
            KeyboardShortcut::new(Modifiers::COMMAND, Key::Q),
            EditorAction::Quit,
        ),
    ];
    ctx.input_mut(|input| {
        for (shortcut, action) in table {
            if input.consume_shortcut(&shortcut) {
                actions.push(action);
            }
        }
    });
}

/// Files dropped on the window. Only the first is opened.
pub fn first_dropped_file(ctx: &egui::Context) -> Option<PathBuf> {
    ctx.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .map(|f| f.path().to_path_buf())
            .find(|p| !p.as_os_str().is_empty())
    })
}

pub fn dropped_files(ctx: &egui::Context, actions: &mut Vec<EditorAction>) {
    if let Some(path) = first_dropped_file(ctx) {
        actions.push(EditorAction::OpenPath(path));
    }
}

pub fn choice_dialog<Next>(
    ctx: &egui::Context,
    choice: &PendingChoice<Next>,
    actions: &mut Vec<EditorAction>,
) {
    egui::Modal::new(egui::Id::unique("pending-choice")).show(ctx, |ui| {
        ui.set_max_width(360.0);
        match choice {
            PendingChoice::UnsavedChanges { name, .. } => {
                ui.heading(format!("Save changes to \"{name}\"?"));
                ui.label("Your edits will be lost if you don't save them.");
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        actions.push(EditorAction::SaveThenContinue);
                    }
                    if ui.button("Don't save").clicked() {
                        actions.push(EditorAction::DiscardThenContinue);
                    }
                    if ui.button("Cancel").clicked() {
                        actions.push(EditorAction::CancelChoice);
                    }
                });
            }
            PendingChoice::Resume { title, .. } => {
                ui.heading(format!("Resume from \"{title}\"?"));
                ui.label("You were in this Section the last time you read this Script.");
                ui.horizontal(|ui| {
                    if ui.button("Resume").clicked() {
                        actions.push(EditorAction::Resume);
                    }
                    if ui.button("Start from the top").clicked() {
                        actions.push(EditorAction::CancelChoice);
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
                        actions.push(EditorAction::AllowPermission);
                    }
                    if ui.button("Cancel").clicked() {
                        actions.push(EditorAction::CancelChoice);
                    }
                });
            }
            PendingChoice::ShareTip => {
                ui.heading("Keeping the Prompter out of your share");
                ui.label(SHARE_TIP);
                ui.label(
                    egui::RichText::new("You can see this again under ☰ › Screen-share tips.")
                        .weak(),
                );
                if ui.button("Got it").clicked() {
                    actions.push(EditorAction::DismissShareTip);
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
                        actions.push(EditorAction::OpenLossy);
                    }
                    if ui.button("Cancel").clicked() {
                        actions.push(EditorAction::CancelChoice);
                    }
                });
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stats_line_reads_naturally() {
        let one = ScriptStats { words: 1, cues: 0 };
        assert_eq!(
            stats_line(one, SpeedLevel::DEFAULT),
            "1 word · about 0:00 at speed 5"
        );
        let talk = ScriptStats {
            words: 450,
            cues: 3,
        };
        assert_eq!(
            stats_line(talk, SpeedLevel::DEFAULT),
            "450 words · 3 Cues · about 3:00 at speed 5"
        );
        assert_eq!(
            stats_line(
                ScriptStats {
                    words: 450,
                    cues: 1
                },
                SpeedLevel::new(10)
            ),
            "450 words · 1 Cue · about 1:30 at speed 10"
        );
    }
}
