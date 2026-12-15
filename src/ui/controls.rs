//! The media-player chrome: a top bar to move the window, and a bottom bar with the
//! transport buttons, speed, text size, see-through and a progress bar.

use std::path::PathBuf;

use eframe::egui;

use crate::platform::ShareSafety;
use crate::reading::{Jump, Phase, Reading};
use crate::script::ScriptDocument;
use crate::settings::{Appearance, FontSize};

use super::action::UiAction;
use super::stage::LINK_COLOR;

pub const TOP_BAR_HEIGHT: f32 = 34.0;
pub const BOTTOM_BAR_HEIGHT: f32 = 64.0;
const ACCENT: egui::Color32 = LINK_COLOR;
/// Bar widths below which the text-size and see-through groups are left out.
const ROOM_FOR_TEXT_SIZE: f32 = 640.0;
const ROOM_FOR_SEE_THROUGH: f32 = 800.0;

/// What the bars show.
pub struct ControlsView<'a> {
    pub document: &'a ScriptDocument,
    pub reading: &'a Reading,
    pub appearance: &'a Appearance,
    pub end_offset: f32,
    /// Where each Section starts, for ticks on the progress bar.
    pub sections: &'a [f32],
    pub share: ShareSafety,
    pub recent: &'a [PathBuf],
}

/// Window-level toggles the bars ask for; the player owns their state.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Toggles {
    pub edit: bool,
    pub settings: bool,
    pub minimise: bool,
}

/// The bar across the top: drag to move, the Script's name, share status, window buttons.
/// Returns the drag-sensing response so the caller can move the window with it.
pub fn top_bar(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    view: &ControlsView<'_>,
    actions: &mut Vec<UiAction>,
    toggles: &mut Toggles,
) -> egui::Response {
    let drag = ui.interact(
        rect,
        egui::Id::unique("top-bar-drag"),
        egui::Sense::click_and_drag(),
    );
    ui.painter().rect_filled(rect, corner_top(), bar_fill());
    let inner = rect.shrink2(egui::vec2(10.0, 4.0));
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.label(egui::RichText::new("⠿").color(egui::Color32::from_white_alpha(90)));
            let dirty = if view.document.is_dirty() { " •" } else { "" };
            ui.label(
                egui::RichText::new(format!("{}{dirty}", view.document.display_name()))
                    .strong()
                    .color(egui::Color32::from_white_alpha(220)),
            );
            let (icon, colour) = super::settings_panel::share_badge(view.share);
            ui.label(
                egui::RichText::new(format!("{icon} {}", view.share.label()))
                    .small()
                    .color(colour),
            )
            .on_hover_text(view.share.explanation());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, "✕", "Quit").clicked() {
                    actions.push(UiAction::Quit);
                }
                if icon_button(ui, "🗕", "Minimise").clicked() {
                    toggles.minimise = true;
                }
            });
        },
    );
    drag
}

/// The control bar along the bottom, like a media player's.
pub fn bottom_bar(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    view: &ControlsView<'_>,
    editing: bool,
    settings_open: bool,
    actions: &mut Vec<UiAction>,
    toggles: &mut Toggles,
) {
    ui.painter().rect_filled(rect, corner_bottom(), bar_fill());
    let progress = egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.top() + 10.0));
    if !editing {
        progress_bar(ui, progress, view, actions);
    }
    let row = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 12.0, progress.bottom()),
        egui::pos2(
            rect.right() - 12.0 - super::window::GRIP_SIZE,
            rect.bottom() - 4.0,
        ),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(row)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            if editing {
                edit_controls(ui, view, actions, toggles);
            } else {
                // Narrow windows drop the less-used groups; they stay in Settings.
                let width = row.width();
                transport(ui, view.reading, actions);
                ui.add_space(10.0);
                speed(ui, view.reading, actions);
                if width >= ROOM_FOR_TEXT_SIZE {
                    ui.add_space(10.0);
                    text_size(ui, view.appearance, actions);
                }
                if width >= ROOM_FOR_SEE_THROUGH {
                    ui.add_space(10.0);
                    see_through(ui, view.appearance, actions);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let settings = toggle_button(ui, "⚙", "Settings", settings_open);
                if settings.clicked() {
                    toggles.settings = true;
                }
                if !editing {
                    if icon_button(ui, "✏", "Edit the Script").clicked() {
                        toggles.edit = true;
                    }
                    open_menu(ui, view.recent, actions);
                }
            });
        },
    );
}

fn transport(ui: &mut egui::Ui, reading: &Reading, actions: &mut Vec<UiAction>) {
    let jumps_before = [
        ("⏮", "Back to the top", Jump::Top),
        ("⏪", "Previous Section", Jump::PreviousSection),
        ("◀", "Back a paragraph", Jump::PreviousParagraph),
    ];
    for (icon, tip, jump) in jumps_before {
        if icon_button(ui, icon, tip).clicked() {
            actions.push(UiAction::Jump(jump));
        }
    }
    if play_button(ui, reading.phase()).clicked() {
        actions.push(UiAction::TogglePlay);
    }
    let jumps_after = [
        ("▶", "Forward a paragraph", Jump::NextParagraph),
        ("⏩", "Next Section", Jump::NextSection),
    ];
    for (icon, tip, jump) in jumps_after {
        if icon_button(ui, icon, tip).clicked() {
            actions.push(UiAction::Jump(jump));
        }
    }
}

fn speed(ui: &mut egui::Ui, reading: &Reading, actions: &mut Vec<UiAction>) {
    caption(ui, "SPEED");
    if icon_button(ui, "−", "Slower (⌃⌥↓)").clicked() {
        actions.push(UiAction::Slower);
    }
    ui.label(
        egui::RichText::new(reading.speed().get().to_string())
            .monospace()
            .strong()
            .color(egui::Color32::WHITE),
    );
    if icon_button(ui, "+", "Faster (⌃⌥↑)").clicked() {
        actions.push(UiAction::Faster);
    }
}

fn text_size(ui: &mut egui::Ui, appearance: &Appearance, actions: &mut Vec<UiAction>) {
    caption(ui, "TEXT");
    if icon_button(ui, "A−", "Smaller text (⌘−)").clicked() {
        actions.push(UiAction::FontSmaller);
    }
    let points = appearance.font_size.points();
    let label = egui::Label::new(
        egui::RichText::new(format!("{points:.0}"))
            .monospace()
            .color(egui::Color32::WHITE),
    )
    .sense(egui::Sense::click());
    let reset_tip = format!("Double-click for {:.0} (⌘0)", FontSize::DEFAULT.points());
    if ui.add(label).on_hover_text(reset_tip).double_clicked() {
        actions.push(UiAction::FontReset);
    }
    if icon_button(ui, "A+", "Larger text (⌘+)").clicked() {
        actions.push(UiAction::FontLarger);
    }
}

fn see_through(ui: &mut egui::Ui, appearance: &Appearance, actions: &mut Vec<UiAction>) {
    caption(ui, "◐");
    let mut transparency = appearance.transparency;
    let slider = egui::Slider::new(&mut transparency, 0.0..=1.0).show_value(false);
    let response = ui
        .add_sized([90.0, 18.0], slider)
        .on_hover_text("See-through: how much of the screen behind shows through");
    if response.changed() {
        let mut edited = appearance.clone();
        edited.set_transparency(transparency);
        actions.push(UiAction::SetAppearance(edited));
    }
}

fn edit_controls(
    ui: &mut egui::Ui,
    view: &ControlsView<'_>,
    actions: &mut Vec<UiAction>,
    toggles: &mut Toggles,
) {
    let done = egui::Button::new(egui::RichText::new("✔ Done").strong()).fill(accent_fill());
    if ui.add(done).on_hover_text("Back to reading").clicked() {
        toggles.edit = true;
    }
    if ui.button("Save").on_hover_text("⌘S").clicked() {
        actions.push(UiAction::Save);
    }
    if ui.button("Save As…").clicked() {
        actions.push(UiAction::SaveAs);
    }
    ui.label(
        egui::RichText::new(format!("Editing {}", view.document.display_name()))
            .color(egui::Color32::from_white_alpha(160)),
    );
}

/// 📂: new, open, and the recent Scripts.
fn open_menu(ui: &mut egui::Ui, recent: &[PathBuf], actions: &mut Vec<UiAction>) {
    let button = egui::Button::new(
        egui::RichText::new("Open ⏷")
            .size(14.0)
            .color(egui::Color32::from_white_alpha(230)),
    )
    .frame(false);
    egui::containers::menu::MenuButton::from_button(button)
        .ui(ui, |ui| {
            if ui.button("Open…   ⌘O").clicked() {
                actions.push(UiAction::Open);
            }
            if ui.button("New Script   ⌘N").clicked() {
                actions.push(UiAction::New);
            }
            if !recent.is_empty() {
                ui.separator();
                ui.label(egui::RichText::new("Recent").small().weak());
                for path in recent {
                    let name = path.file_name().map_or_else(
                        || path.display().to_string(),
                        |n| n.to_string_lossy().into_owned(),
                    );
                    if ui
                        .button(name)
                        .on_hover_text(path.display().to_string())
                        .clicked()
                    {
                        actions.push(UiAction::OpenPath(path.clone()));
                    }
                }
            }
        })
        .0
        .on_hover_text("Open a Script");
}

/// A thin bar showing how far through the Script the Reading is, with a tick per
/// Section. Click or drag to move.
fn progress_bar(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    view: &ControlsView<'_>,
    actions: &mut Vec<UiAction>,
) {
    let response = ui.interact(
        rect,
        egui::Id::unique("progress"),
        egui::Sense::click_and_drag(),
    );
    let track = egui::Rect::from_center_size(
        rect.center(),
        egui::vec2(
            rect.width() - 24.0,
            if response.hovered() { 6.0 } else { 3.0 },
        ),
    );
    let painter = ui.painter();
    painter.rect_filled(track, 2.0, egui::Color32::from_white_alpha(40));
    let end = view.end_offset.max(1.0);
    let fraction = (view.reading.offset() / end).clamp(0.0, 1.0);
    let done = egui::Rect::from_min_max(
        track.min,
        egui::pos2(track.left() + track.width() * fraction, track.bottom()),
    );
    painter.rect_filled(done, 2.0, ACCENT);
    for &section in view.sections {
        let x = track.left() + track.width() * (section / end).clamp(0.0, 1.0);
        painter.vline(
            x,
            track.top() - 2.0..=track.bottom() + 2.0,
            egui::Stroke::new(2.0, egui::Color32::from_white_alpha(140)),
        );
    }
    if response.hovered() || response.dragged() {
        painter.circle_filled(egui::pos2(done.right(), track.center().y), 6.0, ACCENT);
    }
    if (response.clicked() || response.dragged())
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let at = ((pointer.x - track.left()) / track.width()).clamp(0.0, 1.0);
        actions.push(UiAction::Seek(at * end));
    }
}

fn play_button(ui: &mut egui::Ui, phase: Phase) -> egui::Response {
    let (icon, tip) = match phase {
        Phase::Playing | Phase::Countdown { .. } => ("⏸", "Pause (Space)"),
        Phase::Idle | Phase::Paused | Phase::Finished => ("▶", "Play (Space)"),
    };
    let button = egui::Button::new(
        egui::RichText::new(icon)
            .size(20.0)
            .color(egui::Color32::BLACK),
    )
    .fill(ACCENT)
    .corner_radius(20.0)
    .min_size(egui::vec2(40.0, 40.0));
    ui.add(button).on_hover_text(tip)
}

fn icon_button(ui: &mut egui::Ui, icon: &str, tip: &str) -> egui::Response {
    let text = egui::RichText::new(icon)
        .size(16.0)
        .color(egui::Color32::from_white_alpha(230));
    ui.add(
        egui::Button::new(text)
            .frame(false)
            .min_size(egui::vec2(26.0, 26.0)),
    )
    .on_hover_text(tip)
}

fn toggle_button(ui: &mut egui::Ui, icon: &str, tip: &str, on: bool) -> egui::Response {
    let colour = if on {
        ACCENT
    } else {
        egui::Color32::from_white_alpha(230)
    };
    let text = egui::RichText::new(icon).size(18.0).color(colour);
    ui.add(
        egui::Button::new(text)
            .frame(false)
            .min_size(egui::vec2(26.0, 26.0)),
    )
    .on_hover_text(tip)
}

fn caption(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .small()
            .color(egui::Color32::from_white_alpha(120)),
    );
}

fn bar_fill() -> egui::Color32 {
    egui::Color32::from_rgb(18, 18, 22)
}

fn accent_fill() -> egui::Color32 {
    egui::Color32::from_rgb(40, 90, 120)
}

fn corner_top() -> egui::CornerRadius {
    egui::CornerRadius {
        nw: 10,
        ne: 10,
        sw: 0,
        se: 0,
    }
}

fn corner_bottom() -> egui::CornerRadius {
    egui::CornerRadius {
        nw: 0,
        ne: 0,
        sw: 10,
        se: 10,
    }
}
