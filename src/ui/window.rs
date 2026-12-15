//! The window itself: level, click-through, placement, moving, resizing and minimising.

use eframe::egui;

use crate::settings::{Appearance, Placement, Point, Size};

use super::action::UiAction;

/// Window state the OS holds, so commands are only sent when something changes.
#[derive(Default)]
pub struct WindowSync {
    always_on_top: Option<bool>,
    click_through: Option<bool>,
    placement: Option<Placement>,
    dragging: bool,
}

impl WindowSync {
    /// Applies always-on-top, click-through and placement when they change.
    /// Reports when a saved spot had to be replaced because it was off screen.
    pub fn sync(&mut self, ctx: &egui::Context, appearance: &Appearance) -> Option<UiAction> {
        if self.always_on_top != Some(appearance.always_on_top) {
            let level = if appearance.always_on_top {
                egui::WindowLevel::AlwaysOnTop
            } else {
                egui::WindowLevel::Normal
            };
            ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
            self.always_on_top = Some(appearance.always_on_top);
        }
        if self.click_through != Some(appearance.click_through) {
            ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(
                appearance.click_through,
            ));
            self.click_through = Some(appearance.click_through);
        }
        if self.placement == Some(appearance.placement) || self.dragging {
            return None;
        }
        let info = ctx.input(|i| i.viewport().clone());
        let (monitor, outer) = (info.monitor_size?, info.outer_rect?);
        let monitor = Size {
            width: monitor.x,
            height: monitor.y,
        };
        let window = Size {
            width: outer.width(),
            height: outer.height(),
        };
        let placement = appearance.placement.on_screen_or_default(monitor, window);
        let at = placement.position(monitor, window);
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(at.x, at.y)));
        self.placement = Some(placement);
        (placement != appearance.placement).then_some(UiAction::PlacementReset)
    }

    /// Makes `response` (a drag-sensing area) move the window. Returns the new spot when
    /// a drag ends.
    pub fn drag_with(&mut self, ui: &egui::Ui, response: &egui::Response) -> Option<UiAction> {
        if response.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            self.dragging = true;
        }
        if !self.dragging || ui.input(|i| i.pointer.any_down()) {
            return None;
        }
        self.dragging = false;
        let outer = ui.input(|i| i.viewport().outer_rect)?;
        let point = Point {
            x: outer.min.x,
            y: outer.min.y,
        };
        // Remember the hand-picked spot so it isn't reapplied as a preset.
        self.placement = Some(Placement::Custom(point));
        Some(UiAction::Moved(point))
    }
}

/// Minimises the window, or brings it back if it is minimised.
pub fn toggle_minimised(ctx: &egui::Context) {
    let minimised = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(!minimised));
    if minimised {
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }
}

pub const GRIP_SIZE: f32 = 16.0;

/// A bottom-right corner grip that resizes the frameless window.
pub fn resize_grip(ui: &mut egui::Ui, rect: egui::Rect) {
    let grip = egui::Rect::from_min_size(
        rect.right_bottom() - egui::vec2(GRIP_SIZE, GRIP_SIZE),
        egui::vec2(GRIP_SIZE, GRIP_SIZE),
    );
    let response = ui
        .interact(grip, egui::Id::unique("resize-grip"), egui::Sense::drag())
        .on_hover_cursor(egui::CursorIcon::ResizeNwSe);
    let colour = egui::Color32::from_white_alpha(if response.hovered() { 160 } else { 60 });
    for i in 1..=3 {
        let d = i as f32 * 4.0;
        ui.painter().line_segment(
            [
                grip.right_bottom() - egui::vec2(d, 2.0),
                grip.right_bottom() - egui::vec2(2.0, d),
            ],
            egui::Stroke::new(1.5, colour),
        );
    }
    if response.drag_started() {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::BeginResize(
                egui::ResizeDirection::SouthEast,
            ));
    }
}
