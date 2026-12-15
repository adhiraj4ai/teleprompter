//! The Prompter window: scrolls the Script past the Reading line.

use eframe::egui;

use crate::reading::{Phase, Reading};
use crate::script::ScriptDocument;

use super::layout::{ScriptLayout, TextStyle};

pub const FONT_SIZE: f32 = 40.0;
/// The Reading line sits this far down the window.
const READING_LINE_FRACTION: f32 = 0.4;
const MARGIN: f32 = 32.0;

/// What happened in the Prompter window this frame.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct PrompterOutput {
    pub toggle_play: bool,
    /// Scroll offset that puts the last line on the Reading line, from this frame's layout.
    pub end_offset: f32,
}

pub fn viewport_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("prompter")
}

pub fn show(ctx: &egui::Context, document: &ScriptDocument, reading: &Reading) -> PrompterOutput {
    let builder = egui::ViewportBuilder::default()
        .with_title(format!("Prompter: {}", document.display_name()))
        .with_inner_size([800.0, 300.0])
        .with_always_on_top();

    ctx.show_viewport_immediate(viewport_id(), builder, |ui, _class| {
        let mut output = PrompterOutput::default();
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(egui::Color32::from_gray(12)))
            .show(ui, |ui| {
                let rect = ui.max_rect();
                let painter = ui.painter_at(rect);
                let style = TextStyle {
                    font_size: FONT_SIZE,
                    color: egui::Color32::WHITE,
                };
                let layout = ScriptLayout::build(
                    &painter,
                    document.blocks(),
                    style,
                    rect.width() - 2.0 * MARGIN,
                );
                output.end_offset = layout.end_offset;

                let line_y = rect.top() + rect.height() * READING_LINE_FRACTION;
                paint_script(&painter, &layout, rect, line_y - reading.offset());
                paint_reading_line(&painter, rect, line_y);
                if let Some(seconds) = reading.countdown_display() {
                    paint_countdown(&painter, rect, seconds);
                }

                output.toggle_play |= play_button(ui, rect, reading.phase());
                output.toggle_play |= ui.input(|i| i.key_pressed(egui::Key::Space));
            });
        output
    })
}

fn paint_script(painter: &egui::Painter, layout: &ScriptLayout, rect: egui::Rect, script_top: f32) {
    for placed in &layout.blocks {
        let top = script_top + placed.top;
        let bottom = top + placed.galley.size().y;
        if bottom < rect.top() || top > rect.bottom() {
            continue;
        }
        painter.galley(
            egui::pos2(rect.left() + MARGIN, top),
            placed.galley.clone(),
            egui::Color32::WHITE,
        );
    }
}

fn paint_reading_line(painter: &egui::Painter, rect: egui::Rect, line_y: f32) {
    let stroke = egui::Stroke::new(2.0, egui::Color32::from_rgb(143, 211, 255));
    painter.hline(rect.x_range(), line_y, stroke);
    let tip = egui::pos2(rect.left() + MARGIN * 0.75, line_y);
    let arrow = vec![
        tip,
        tip + egui::vec2(-12.0, -8.0),
        tip + egui::vec2(-12.0, 8.0),
    ];
    painter.add(egui::Shape::convex_polygon(
        arrow,
        egui::Color32::from_rgb(255, 92, 138),
        egui::Stroke::NONE,
    ));
}

fn paint_countdown(painter: &egui::Painter, rect: egui::Rect, seconds: u32) {
    painter.rect_filled(rect, 0.0, egui::Color32::from_black_alpha(140));
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        seconds.to_string(),
        egui::FontId::proportional(rect.height() * 0.5),
        egui::Color32::WHITE,
    );
}

fn play_button(ui: &mut egui::Ui, rect: egui::Rect, phase: Phase) -> bool {
    let label = match phase {
        Phase::Playing | Phase::Countdown { .. } => "⏸ Pause",
        Phase::Idle | Phase::Paused | Phase::Finished => "▶ Play",
    };
    let size = egui::vec2(96.0, 32.0);
    let at = egui::Rect::from_min_size(rect.right_bottom() - size - egui::vec2(12.0, 12.0), size);
    ui.put(at, egui::Button::new(label)).clicked()
}
