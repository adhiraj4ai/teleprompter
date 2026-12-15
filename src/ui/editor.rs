//! The editor window (the root viewport): menu, Reading controls and the Script.

use std::path::PathBuf;

use eframe::egui;

use crate::hotkeys::{Binding, Bindings, HotkeyAction};
use crate::platform::{SHARE_TIP, ShareSafety};
use crate::reading::{Jump, Phase, Reading};
use crate::script::ScriptDocument;
use crate::settings::{
    Appearance, ClickAction, DoubleClickAction, FontSize, MouseActions, Placement, Rgb, WheelAction,
};

use super::notices::Notices;

/// What the presenter asked for in the editor window this frame.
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
    SetCountdown(bool),
    Jump(Jump),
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

/// Read-only state the editor window draws.
pub struct EditorView<'a, Next> {
    pub document: &'a ScriptDocument,
    pub reading: &'a Reading,
    pub appearance: &'a Appearance,
    pub mouse: MouseActions,
    pub hotkeys: &'a Bindings,
    pub prompter_visible: bool,
    pub share: ShareView,
    pub pending: Option<&'a PendingChoice<Next>>,
    /// Recently opened Scripts, newest first.
    pub recent: &'a [PathBuf],
}

pub fn show<Next>(
    ui: &mut egui::Ui,
    view: EditorView<'_, Next>,
    buffer: &mut String,
    notices: &mut Notices,
) -> Vec<EditorAction> {
    let mut actions = Vec::new();
    let ctx = ui.ctx().clone();
    set_title(&ctx, view.document);
    super::hotkeys::capture_keys(&ctx, &mut actions);
    shortcuts(&ctx, &mut actions);
    dropped_files(&ctx, &mut actions);

    egui::Panel::top("menu").show(ui, |ui| {
        menu(ui, view.recent, view.share, &mut actions);
        share_status(ui, view.share, &mut actions);
        notices.show(ui);
        reading_controls(ui, view.reading, &mut actions);
        appearance_controls(ui, view.appearance, view.prompter_visible, &mut actions);
        mouse_controls(ui, view.mouse, &mut actions);
        super::hotkeys::controls(ui, view.hotkeys, &mut actions);
    });
    egui::CentralPanel::default().show(ui, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            let edit = egui::TextEdit::multiline(buffer)
                .hint_text("Type or paste your Script, or open a .md or .txt file…")
                .desired_width(f32::INFINITY);
            if ui.add_sized(ui.available_size(), edit).changed() {
                actions.push(EditorAction::TextChanged);
            }
        });
    });
    if let Some(choice) = view.pending {
        choice_dialog(&ctx, choice, &mut actions);
    }
    actions
}

fn set_title(ctx: &egui::Context, document: &ScriptDocument) {
    let marker = if document.is_dirty() { "• " } else { "" };
    let title = format!("{marker}{} — Teleprompter", document.display_name());
    ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
}

fn menu(ui: &mut egui::Ui, recent: &[PathBuf], share: ShareView, actions: &mut Vec<EditorAction>) {
    egui::MenuBar::new().ui(ui, |ui| {
        ui.menu_button("File", |ui| {
            menu_items(
                ui,
                actions,
                [("New", EditorAction::New), ("Open…", EditorAction::Open)],
            );
            ui.add_enabled_ui(!recent.is_empty(), |ui| {
                ui.menu_button("Open Recent", |ui| recent_menu(ui, recent, actions));
            });
            ui.separator();
            menu_items(
                ui,
                actions,
                [
                    ("Save", EditorAction::Save),
                    ("Save As…", EditorAction::SaveAs),
                ],
            );
            ui.separator();
            menu_items(ui, actions, [("Quit", EditorAction::Quit)]);
        });
        ui.menu_button("Help", |ui| {
            menu_items(
                ui,
                actions,
                [("Screen-share tips", EditorAction::ShowShareTip)],
            );
            if share.test_available {
                let test = ui.add_enabled(!share.test_running, egui::Button::new("Test my share"));
                if test.clicked() {
                    actions.push(EditorAction::TestShare);
                }
            }
        });
    });
}

/// One line saying how far the windows are kept out of shares, with "Test my share".
fn share_status(ui: &mut egui::Ui, share: ShareView, actions: &mut Vec<EditorAction>) {
    ui.horizontal(|ui| {
        let (icon, colour) = match share.safety {
            ShareSafety::Hidden => ("✔", egui::Color32::from_rgb(120, 200, 140)),
            ShareSafety::HiddenWhereAllowed => ("ℹ", egui::Color32::from_rgb(230, 200, 110)),
            ShareSafety::MayBeVisible => ("⚠", egui::Color32::from_rgb(240, 120, 110)),
        };
        ui.colored_label(colour, format!("{icon} {}", share.safety.label()))
            .on_hover_text(share.safety.explanation());
        if share.test_available {
            let label = if share.test_running {
                "Testing…"
            } else {
                "Test my share"
            };
            let button = ui
                .add_enabled(!share.test_running, egui::Button::new(label).small())
                .on_hover_text(
                    "Asks macOS whether the Prompter can be captured. Needs Screen Recording \
                     permission. A good sign, not proof.",
                );
            if button.clicked() {
                actions.push(EditorAction::TestShare);
            }
        }
    });
}

fn menu_items<const N: usize>(
    ui: &mut egui::Ui,
    actions: &mut Vec<EditorAction>,
    items: [(&str, EditorAction); N],
) {
    for (label, action) in items {
        if ui.button(label).clicked() {
            actions.push(action);
        }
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

fn shortcuts(ctx: &egui::Context, actions: &mut Vec<EditorAction>) {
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
    ];
    ctx.input_mut(|input| {
        for (shortcut, action) in table {
            if input.consume_shortcut(&shortcut) {
                actions.push(action);
            }
        }
    });
}

/// Files dropped on a window. Only the first is opened.
pub fn first_dropped_file(ctx: &egui::Context) -> Option<PathBuf> {
    ctx.input(|i| {
        i.raw
            .dropped_files
            .iter()
            .map(|f| f.path().to_path_buf())
            .find(|p| !p.as_os_str().is_empty())
    })
}

fn dropped_files(ctx: &egui::Context, actions: &mut Vec<EditorAction>) {
    if let Some(path) = first_dropped_file(ctx) {
        actions.push(EditorAction::OpenPath(path));
    }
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
        let jumps = [
            ("⏮", "Back to the top", Jump::Top),
            ("«", "Previous Section", Jump::PreviousSection),
            ("‹", "Back a paragraph", Jump::PreviousParagraph),
            ("›", "Forward a paragraph", Jump::NextParagraph),
            ("»", "Next Section", Jump::NextSection),
        ];
        for (label, tip, jump) in jumps {
            if ui.button(label).on_hover_text(tip).clicked() {
                actions.push(EditorAction::Jump(jump));
            }
        }
        ui.separator();
        let mut countdown = reading.countdown_enabled();
        if ui.checkbox(&mut countdown, "3-2-1 countdown").changed() {
            actions.push(EditorAction::SetCountdown(countdown));
        }
    });
}

fn appearance_controls(
    ui: &mut egui::Ui,
    appearance: &Appearance,
    prompter_visible: bool,
    actions: &mut Vec<EditorAction>,
) {
    let mut edited = appearance.clone();
    egui::CollapsingHeader::new("Prompter window")
        .id_salt("appearance")
        .show(ui, |ui| {
            let mut visible = prompter_visible;
            if ui.checkbox(&mut visible, "Show the Prompter").changed() {
                actions.push(EditorAction::SetPrompterVisible(visible));
            }
            let mut points = edited.font_size.points();
            ui.add(
                egui::Slider::new(&mut points, FontSize::MIN..=FontSize::MAX)
                    .text("Font size (pt)"),
            );
            edited.font_size = FontSize::new(points);

            let mut transparency = edited.transparency;
            ui.add(egui::Slider::new(&mut transparency, 0.0..=1.0).text("Background transparency"));
            edited.set_transparency(transparency);

            ui.horizontal(|ui| {
                ui.label("Text");
                color_picker(ui, &mut edited.text_color);
                ui.label("Background");
                color_picker(ui, &mut edited.background_color);
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut edited.always_on_top, "Always on top");
                ui.checkbox(&mut edited.mirror, "Mirror");
                ui.checkbox(&mut edited.click_through, "Click-through")
                    .on_hover_text("The Prompter ignores the mouse. Untick here to get it back.");
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Position");
                for preset in Placement::PRESETS {
                    if ui
                        .selectable_label(edited.placement == preset, preset.label())
                        .clicked()
                    {
                        edited.placement = preset;
                    }
                }
            });
        });
    if &edited != appearance {
        actions.push(EditorAction::SetAppearance(edited));
    }
}

fn color_picker(ui: &mut egui::Ui, color: &mut Rgb) {
    let mut rgb = [color.0, color.1, color.2];
    if ui.color_edit_button_srgb(&mut rgb).changed() {
        *color = Rgb(rgb[0], rgb[1], rgb[2]);
    }
}

/// The three "what the mouse does over the Prompter" choices.
fn mouse_controls(ui: &mut egui::Ui, mouse: MouseActions, actions: &mut Vec<EditorAction>) {
    egui::CollapsingHeader::new("Mouse over the Prompter").show(ui, |ui| {
        let mut edited = mouse;
        egui::Grid::new("mouse-actions")
            .num_columns(2)
            .show(ui, |ui| {
                choice(ui, "Wheel", &mut edited.wheel, &WheelAction::ALL, |a| {
                    a.label()
                });
                choice(ui, "Click", &mut edited.click, &ClickAction::ALL, |a| {
                    a.label()
                });
                choice(
                    ui,
                    "Double click",
                    &mut edited.double_click,
                    &DoubleClickAction::ALL,
                    |a| a.label(),
                );
            });
        if edited != mouse {
            actions.push(EditorAction::SetMouse(edited));
        }
    });
}

/// A labelled drop-down row in a two-column grid.
fn choice<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut T,
    options: &[T],
    name: fn(T) -> &'static str,
) {
    ui.label(label);
    egui::ComboBox::from_id_salt(label)
        .selected_text(name(*value))
        .show_ui(ui, |ui| {
            for &option in options {
                ui.selectable_value(value, option, name(option));
            }
        });
    ui.end_row();
}

fn choice_dialog<Next>(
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
                    egui::RichText::new("You can see this again under Help › Screen-share tips.")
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
