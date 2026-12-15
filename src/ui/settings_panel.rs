//! The settings drawer: everything that isn't on the control bar, in collapsible sections.

use std::path::PathBuf;

use eframe::egui;

use crate::hotkeys::Bindings;
use crate::platform::{SHARE_TIP, ShareSafety};
use crate::reading::Reading;
use crate::settings::{
    Appearance, ClickAction, DoubleClickAction, FontSize, MouseActions, Placement, Rgb, WheelAction,
};

use super::action::{ShareView, UiAction};

/// What the drawer shows.
pub struct SettingsView<'a> {
    pub reading: &'a Reading,
    pub appearance: &'a Appearance,
    pub mouse: MouseActions,
    pub hotkeys: &'a Bindings,
    pub share: ShareView,
    pub recent: &'a [PathBuf],
}

pub const WIDTH: f32 = 340.0;

/// Draws the drawer's contents into `ui`.
pub fn show(ui: &mut egui::Ui, view: &SettingsView<'_>, actions: &mut Vec<UiAction>) {
    ui.horizontal(|ui| {
        ui.heading("Settings");
    });
    ui.separator();
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            look(ui, view.appearance, actions);
            reading(ui, view.reading, actions);
            position(ui, view.appearance, actions);
            mouse(ui, view.mouse, actions);
            super::hotkeys::controls(ui, view.hotkeys, actions);
            sharing(ui, view.share, actions);
            files(ui, view.recent, actions);
        });
}

fn section(ui: &mut egui::Ui, title: &str, open: bool, body: impl FnOnce(&mut egui::Ui)) {
    egui::CollapsingHeader::new(egui::RichText::new(title).strong())
        .default_open(open)
        .show(ui, body);
}

fn look(ui: &mut egui::Ui, appearance: &Appearance, actions: &mut Vec<UiAction>) {
    let mut edited = appearance.clone();
    section(ui, "Look", true, |ui| {
        let mut points = edited.font_size.points();
        ui.add(egui::Slider::new(&mut points, FontSize::MIN..=FontSize::MAX).text("Text size"));
        edited.font_size = FontSize::new(points);

        let mut transparency = edited.transparency;
        ui.add(egui::Slider::new(&mut transparency, 0.0..=1.0).text("See-through"));
        edited.set_transparency(transparency);

        egui::Grid::new("colours").num_columns(2).show(ui, |ui| {
            ui.label("Text colour");
            colour_picker(ui, &mut edited.text_color);
            ui.end_row();
            ui.label("Background");
            colour_picker(ui, &mut edited.background_color);
            ui.end_row();
        });
        ui.checkbox(&mut edited.mirror, "Mirror (for a beam-splitter)");
    });
    if &edited != appearance {
        actions.push(UiAction::SetAppearance(edited));
    }
}

fn reading(ui: &mut egui::Ui, reading: &Reading, actions: &mut Vec<UiAction>) {
    section(ui, "Reading", false, |ui| {
        let mut countdown = reading.countdown_enabled();
        if ui
            .checkbox(&mut countdown, "3-2-1 countdown before scrolling")
            .changed()
        {
            actions.push(UiAction::SetCountdown(countdown));
        }
    });
}

fn position(ui: &mut egui::Ui, appearance: &Appearance, actions: &mut Vec<UiAction>) {
    let mut edited = appearance.clone();
    section(ui, "Window", false, |ui| {
        ui.checkbox(&mut edited.always_on_top, "Always on top");
        ui.checkbox(&mut edited.click_through, "Click-through")
            .on_hover_text(
                "The window ignores the mouse. Turn it off with the global hotkey \
                 (⌃⌥C / Ctrl+Alt+C by default).",
            );
        ui.label("Snap to");
        ui.horizontal_wrapped(|ui| {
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
        actions.push(UiAction::SetAppearance(edited));
    }
}

fn colour_picker(ui: &mut egui::Ui, colour: &mut Rgb) {
    let mut rgb = [colour.0, colour.1, colour.2];
    if ui.color_edit_button_srgb(&mut rgb).changed() {
        *colour = Rgb(rgb[0], rgb[1], rgb[2]);
    }
}

fn mouse(ui: &mut egui::Ui, mouse: MouseActions, actions: &mut Vec<UiAction>) {
    section(ui, "Mouse", false, |ui| {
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
            actions.push(UiAction::SetMouse(edited));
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

fn sharing(ui: &mut egui::Ui, share: ShareView, actions: &mut Vec<UiAction>) {
    section(ui, "Screen sharing", false, |ui| {
        let (icon, colour) = share_badge(share.safety);
        ui.colored_label(colour, format!("{icon} {}", share.safety.label()));
        ui.label(share.safety.explanation());
        ui.label(egui::RichText::new(SHARE_TIP).italics());
        ui.horizontal(|ui| {
            if share.test_available {
                let label = if share.test_running {
                    "Testing…"
                } else {
                    "Test my share"
                };
                let button = ui
                    .add_enabled(!share.test_running, egui::Button::new(label))
                    .on_hover_text(
                        "Asks macOS whether the window can be captured. Needs Screen \
                         Recording permission. A good sign, not proof.",
                    );
                if button.clicked() {
                    actions.push(UiAction::TestShare);
                }
            }
            if ui.button("Show the tip").clicked() {
                actions.push(UiAction::ShowShareTip);
            }
        });
    });
}

/// Icon and colour for a share-safety status.
pub fn share_badge(safety: ShareSafety) -> (&'static str, egui::Color32) {
    match safety {
        ShareSafety::Hidden => ("✔", egui::Color32::from_rgb(120, 200, 140)),
        ShareSafety::HiddenWhereAllowed => ("ℹ", egui::Color32::from_rgb(230, 200, 110)),
        ShareSafety::MayBeVisible => ("⚠", egui::Color32::from_rgb(240, 120, 110)),
    }
}

fn files(ui: &mut egui::Ui, recent: &[PathBuf], actions: &mut Vec<UiAction>) {
    section(ui, "Files", false, |ui| {
        ui.horizontal(|ui| {
            if ui.button("Save As…").clicked() {
                actions.push(UiAction::SaveAs);
            }
            let clear = ui.add_enabled(!recent.is_empty(), egui::Button::new("Clear recent"));
            if clear.clicked() {
                actions.push(UiAction::ClearRecent);
            }
        });
        ui.label(
            egui::RichText::new("Settings are saved automatically.")
                .weak()
                .small(),
        );
    });
}
