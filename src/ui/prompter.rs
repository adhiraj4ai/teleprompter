//! The Prompter window: scrolls the Script past the Reading line.

use eframe::egui;

use crate::reading::{Anchors, Phase, Reading};
use crate::script::ScriptDocument;

use super::layout::{Content, Placed, ScriptLayout, TextStyle};

pub const FONT_SIZE: f32 = 40.0;
/// The Reading line sits this far down the window.
const READING_LINE_FRACTION: f32 = 0.4;
const MARGIN: f32 = 32.0;
const CUE_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 92, 138);
const LINK_COLOR: egui::Color32 = egui::Color32::from_rgb(143, 211, 255);

/// What happened in the Prompter window this frame.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct PrompterOutput {
    pub toggle_play: bool,
    /// A Script file dropped onto the Prompter window.
    pub dropped_file: Option<std::path::PathBuf>,
    /// Scroll offset that puts the last line on the Reading line, from this frame's layout.
    pub end_offset: f32,
    /// Paragraph and Section jump targets from this frame's layout.
    pub anchors: Anchors,
}

pub fn viewport_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("prompter")
}

pub fn show(ctx: &egui::Context, document: &ScriptDocument, reading: &Reading) -> PrompterOutput {
    let builder = egui::ViewportBuilder::default()
        .with_title(format!("Prompter: {}", document.display_name()))
        .with_inner_size([800.0, 300.0])
        .with_always_on_top()
        .with_drag_and_drop(true);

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
                    cue_color: CUE_COLOR,
                    link_color: LINK_COLOR,
                };
                let layout = ScriptLayout::build(
                    ui.ctx(),
                    document.blocks(),
                    style,
                    rect.width() - 2.0 * MARGIN,
                );
                output.end_offset = layout.end_offset;
                output.anchors = layout.anchors(document.blocks());

                let line_y = rect.top() + rect.height() * READING_LINE_FRACTION;
                paint_script(&painter, &layout, rect, line_y - reading.offset());
                paint_reading_line(&painter, rect, line_y);
                if let Some(seconds) = reading.countdown_display() {
                    paint_countdown(&painter, rect, seconds);
                }

                output.toggle_play |= play_button(ui, rect, reading.phase());
                output.toggle_play |= ui.input(|i| i.key_pressed(egui::Key::Space));
                output.dropped_file = super::editor::first_dropped_file(ui.ctx());
            });
        output
    })
}

fn paint_script(painter: &egui::Painter, layout: &ScriptLayout, rect: egui::Rect, script_top: f32) {
    for placed in &layout.items {
        let top = script_top + placed.top;
        if top + placed.height < rect.top() || top > rect.bottom() {
            continue;
        }
        paint_item(
            painter,
            placed,
            egui::pos2(rect.left() + MARGIN + placed.x, top),
            rect,
        );
    }
}

fn paint_item(painter: &egui::Painter, placed: &Placed, at: egui::Pos2, rect: egui::Rect) {
    let muted = egui::Color32::from_white_alpha(90);
    for depth in 0..placed.quote_depth {
        let x = rect.left() + MARGIN + f32::from(depth) * FONT_SIZE * 1.2 + 4.0;
        painter.vline(
            x,
            at.y..=at.y + placed.height,
            egui::Stroke::new(4.0, muted),
        );
    }
    if let Some(marker) = &placed.marker {
        let marker_at = at - egui::vec2(marker.size().x + FONT_SIZE * 0.3, 0.0);
        painter.galley(marker_at, marker.clone(), egui::Color32::WHITE);
    }
    match &placed.content {
        Content::Text(galley) => painter.galley(at, galley.clone(), egui::Color32::WHITE),
        Content::Code(galley) => {
            let frame = egui::Rect::from_min_size(at, galley.size()).expand(8.0);
            painter.rect_filled(frame, 6.0, egui::Color32::from_white_alpha(20));
            painter.galley(at, galley.clone(), egui::Color32::WHITE);
        }
        Content::Image { texture } => {
            let image_rect = egui::Rect::from_min_size(at, texture.size);
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            painter.image(texture.id, image_rect, uv, egui::Color32::WHITE);
        }
        Content::Table { cells, size } => {
            let stroke = egui::Stroke::new(1.0, muted);
            painter.rect_stroke(
                egui::Rect::from_min_size(at, *size),
                0.0,
                stroke,
                egui::StrokeKind::Inside,
            );
            for cell in cells {
                let cell_rect = cell.rect.translate(at.to_vec2());
                painter.rect_stroke(cell_rect, 0.0, stroke, egui::StrokeKind::Inside);
                let pad = (cell_rect.height() - cell.galley.size().y) / 2.0;
                painter.galley(
                    cell_rect.left_top() + egui::vec2(pad, pad),
                    cell.galley.clone(),
                    egui::Color32::WHITE,
                );
            }
        }
        Content::Rule => {
            let y = at.y + placed.height / 2.0;
            painter.hline(
                at.x..=rect.right() - MARGIN,
                y,
                egui::Stroke::new(2.0, muted),
            );
        }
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
