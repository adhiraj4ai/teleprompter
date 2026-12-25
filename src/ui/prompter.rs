//! The Prompter: the part of the window that scrolls the Script past the Reading line.

use std::path::PathBuf;

use eframe::egui;

use crate::reading::{Anchors, Reading};
use crate::script::ScriptDocument;
use crate::settings::{Appearance, MouseInput, Point, WheelNotches};
use crate::voice::ScriptWords;

use super::layout::{Content, LINE_HEIGHT, Placed, ScriptLayout, TextStyle};
use super::theme;

/// The Reading line sits this far down the Prompter.
pub(super) const MARGIN: f32 = 32.0;
/// Room left at the top for the title bar, so the share badge sits under it.
const TOP_INSET: f32 = 52.0;

/// Something the presenter did in the Prompter window.
#[derive(Debug, Clone, PartialEq)]
pub enum PrompterEvent {
    TogglePlay,
    FontLarger,
    FontSmaller,
    FontReset,
    /// A Script file dropped onto the window.
    Dropped(PathBuf),
    /// The window was dragged to a new spot.
    Moved(Point),
    /// The saved spot was off screen, so the window went back to top-centre.
    PlacementReset,
    /// The wheel, a click or a double click over the text.
    Mouse(MouseInput),
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct PrompterOutput {
    pub events: Vec<PrompterEvent>,
    /// Scroll offset that puts the last line on the Reading line, from this frame's layout.
    pub end_offset: f32,
    /// Paragraph and Section jump targets from this frame's layout.
    pub anchors: Anchors,
    /// The spoken words and where they sit, while Voice follow is on.
    pub words: Option<ScriptWords>,
}

pub struct PrompterView<'a> {
    pub document: &'a ScriptDocument,
    pub reading: &'a Reading,
    pub appearance: &'a Appearance,
    /// Warn that this system can't keep the window out of shares.
    /// A warning to show over the Script, such as "Visible in shares".
    pub share_badge: Option<&'static str>,
    /// Voice follow is on, so the spoken words' places are needed.
    pub voice_follow: bool,
    /// How many words of the Script have been said, to grey them. Zero greys nothing.
    pub spoken: usize,
}

/// Draws the Script and turns the mouse over it into events. Remembers the last layout,
/// so a frame that skips drawing (a hidden Prompter) still reports where things are.
#[derive(Default)]
pub struct Stage {
    wheel_notches: WheelNotches,
    last_end_offset: f32,
    last_anchors: Anchors,
    last_words: Option<ScriptWords>,
}

impl Stage {
    /// The layout from the last frame the Prompter was drawn.
    pub fn last_layout(&self) -> (f32, Anchors) {
        (self.last_end_offset, self.last_anchors.clone())
    }

    /// The spoken words from the last frame the Prompter was drawn with Voice follow on.
    pub fn last_words(&self) -> Option<ScriptWords> {
        self.last_words.clone()
    }

    /// Draws the Prompter into `rect` (the caller paints the window background).
    /// Call before anything drawn on top of it, so those widgets still get their own clicks.
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        view: &PrompterView<'_>,
        output: &mut PrompterOutput,
    ) {
        let appearance = view.appearance;
        self.mouse_input(ui, rect, &mut output.events);

        let [r, g, b, _] = appearance.text_rgba();
        let font_size = appearance.font_size.points();
        let style = TextStyle {
            font: appearance.font,
            font_size,
            color: egui::Color32::from_rgb(r, g, b),
            cue_color: theme::CUE,
            link_color: theme::ACCENT,
        };
        let layout = ScriptLayout::build(
            ui.ctx(),
            view.document.blocks(),
            style,
            rect.width() - 2.0 * MARGIN,
            view.spoken,
        );
        output.end_offset = layout.end_offset;
        output.anchors = layout.anchors(view.document.blocks());
        // Placing every word costs a little, so only while Voice follow needs it.
        output.words = view.voice_follow.then(|| layout.spoken_words());
        self.last_end_offset = output.end_offset;
        self.last_anchors = output.anchors.clone();
        self.last_words = output.words.clone();

        let line_y = reading_line_y(rect, appearance.placement.reading_line_fraction());
        if view.document.blocks().is_empty() {
            paint_empty_hint(ui.painter(), rect);
        }
        let mut shapes = Vec::new();
        script_shapes(
            &mut shapes,
            &layout,
            rect,
            line_y - view.reading.offset(),
            font_size,
        );
        let clip = rect.shrink(2.0);
        if appearance.mirror {
            shapes = mirrored(ui.ctx(), shapes, clip);
        }
        // Behind the text, so it lights the line being read without crossing it out.
        let height = layout
            .line_height_at(view.reading.offset())
            .unwrap_or(font_size * LINE_HEIGHT);
        // Eased, so the band doesn't jump between a heading and the text under it.
        let height =
            ui.ctx()
                .animate_value_with_time(egui::Id::unique("reading-band-height"), height, 0.25);
        paint_reading_line(ui.painter(), rect, line_y, height);
        ui.painter().with_clip_rect(clip).extend(shapes);

        if let Some(text) = view.share_badge {
            paint_share_badge(ui.painter(), rect, text);
        }
        if let Some(seconds) = view.reading.countdown_display() {
            paint_countdown(ui.painter(), rect, seconds);
        }
    }

    /// Turns the wheel, clicks and double clicks over the Prompter into events.
    fn mouse_input(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        events: &mut Vec<PrompterEvent>,
    ) {
        let response = ui.interact(
            rect,
            ui.scope_id().with("prompter-text"),
            egui::Sense::click(),
        );
        if response.double_clicked() {
            events.push(PrompterEvent::Mouse(MouseInput::DoubleClick));
        } else if response.clicked() {
            events.push(PrompterEvent::Mouse(MouseInput::Click));
        }
        if !response.hovered() {
            return;
        }
        let pixels = ui.input(|i| i.smooth_scroll_delta.y);
        if pixels != 0.0 {
            let notches = self.wheel_notches.add(pixels);
            events.push(PrompterEvent::Mouse(MouseInput::Wheel { pixels, notches }));
        }
    }
}

/// Where the Reading line sits in a Prompter of `rect`.
pub fn reading_line_y(rect: egui::Rect, fraction: f32) -> f32 {
    rect.top() + rect.height() * fraction
}

fn paint_empty_hint(painter: &egui::Painter, rect: egui::Rect) {
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "Open a Script (⌘O), drop a .md or .txt file here,\nor click ✏ Script to type one.",
        egui::FontId::proportional(18.0),
        egui::Color32::from_white_alpha(150),
    );
}

/// "May be visible in shares", in the top-left corner under the drag strip.
fn paint_share_badge(painter: &egui::Painter, rect: egui::Rect, text: &str) {
    let at = rect.left_top() + egui::vec2(MARGIN, TOP_INSET);
    let galley = painter.layout_no_wrap(
        text.to_owned(),
        egui::FontId::proportional(13.0),
        egui::Color32::from_rgb(40, 20, 0),
    );
    let badge = egui::Rect::from_min_size(at, galley.size()).expand2(egui::vec2(9.0, 4.0));
    painter.rect_filled(badge, 11.0, egui::Color32::from_rgb(250, 200, 90));
    painter.galley(at, galley, egui::Color32::PLACEHOLDER);
}

pub(super) fn script_shapes(
    shapes: &mut Vec<egui::Shape>,
    layout: &ScriptLayout,
    rect: egui::Rect,
    script_top: f32,
    font_size: f32,
) {
    for placed in &layout.items {
        let top = script_top + placed.top;
        if top + placed.height < rect.top() || top > rect.bottom() {
            continue;
        }
        let at = egui::pos2(rect.left() + MARGIN + placed.x, top);
        item_shapes(shapes, placed, at, rect, font_size);
    }
}

fn item_shapes(
    shapes: &mut Vec<egui::Shape>,
    placed: &Placed,
    at: egui::Pos2,
    rect: egui::Rect,
    font_size: f32,
) {
    let muted = egui::Color32::from_white_alpha(90);
    let white = egui::Color32::WHITE;
    for depth in 0..placed.quote_depth {
        let x = rect.left() + MARGIN + f32::from(depth) * font_size * 1.2 + 4.0;
        shapes.push(egui::Shape::vline(
            x,
            at.y..=at.y + placed.height,
            egui::Stroke::new(4.0, muted),
        ));
    }
    if let Some(marker) = &placed.marker {
        let marker_at = at - egui::vec2(marker.size().x + font_size * 0.3, 0.0);
        shapes.push(egui::Shape::galley(marker_at, marker.clone(), white));
    }
    match &placed.content {
        Content::Text(galley) => shapes.push(egui::Shape::galley(at, galley.clone(), white)),
        Content::Code(galley) => {
            let frame = egui::Rect::from_min_size(at, galley.size()).expand(8.0);
            shapes.push(egui::Shape::rect_filled(
                frame,
                6.0,
                egui::Color32::from_white_alpha(20),
            ));
            shapes.push(egui::Shape::galley(at, galley.clone(), white));
        }
        Content::Image { texture } => {
            let image_rect = egui::Rect::from_min_size(at, texture.size);
            let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
            shapes.push(egui::Shape::image(texture.id, image_rect, uv, white));
        }
        Content::Table { cells, size } => {
            let stroke = egui::Stroke::new(1.0, muted);
            let outline = egui::Rect::from_min_size(at, *size);
            shapes.push(egui::Shape::rect_stroke(
                outline,
                0.0,
                stroke,
                egui::StrokeKind::Inside,
            ));
            for cell in cells {
                let cell_rect = cell.rect.translate(at.to_vec2());
                shapes.push(egui::Shape::rect_stroke(
                    cell_rect,
                    0.0,
                    stroke,
                    egui::StrokeKind::Inside,
                ));
                let pad = (cell_rect.height() - cell.galley.size().y) / 2.0;
                shapes.push(egui::Shape::galley(
                    cell_rect.left_top() + egui::vec2(pad, pad),
                    cell.galley.clone(),
                    white,
                ));
            }
        }
        Content::Rule => {
            let y = at.y + placed.height / 2.0;
            shapes.push(egui::Shape::hline(
                at.x..=rect.right() - MARGIN,
                y,
                egui::Stroke::new(2.0, muted),
            ));
        }
    }
}

/// Mirrors shapes left-to-right inside `clip`, for presenters reading through a beam-splitter.
///
/// egui cannot mirror text directly, so the shapes are tessellated to meshes and their
/// vertices flipped. Textures (glyphs, images) come along unchanged.
fn mirrored(ctx: &egui::Context, shapes: Vec<egui::Shape>, clip: egui::Rect) -> Vec<egui::Shape> {
    let clipped = shapes
        .into_iter()
        .map(|shape| egui::epaint::ClippedShape {
            clip_rect: clip,
            shape,
            transform_after_tessellation: egui::emath::TSTransform::IDENTITY,
        })
        .collect();
    let axis = clip.left() + clip.right();
    ctx.tessellate(clipped, ctx.pixels_per_point())
        .into_iter()
        .filter_map(|primitive| match primitive.primitive {
            egui::epaint::Primitive::Mesh(mut mesh) => {
                for vertex in &mut mesh.vertices {
                    vertex.pos.x = axis - vertex.pos.x;
                }
                Some(egui::Shape::mesh(mesh))
            }
            _ => None,
        })
        .collect()
}

/// The Reading line: a soft band behind the line being read, with a bright tab at its left.
fn paint_reading_line(painter: &egui::Painter, rect: egui::Rect, line_y: f32, height: f32) {
    let band = egui::Rect::from_x_y_ranges(
        rect.left() + 10.0..=rect.right() - 10.0,
        line_y - 4.0..=line_y + height + 4.0,
    );
    painter.rect_filled(band, 10.0, theme::ACCENT.gamma_multiply(0.16));
    let tab = egui::Rect::from_min_max(
        band.min + egui::vec2(6.0, 7.0),
        egui::pos2(band.left() + 10.0, band.bottom() - 7.0),
    );
    painter.rect_filled(tab, 2.0, theme::ACCENT);
}

fn paint_countdown(painter: &egui::Painter, rect: egui::Rect, seconds: u32) {
    painter.rect_filled(rect, 8.0, egui::Color32::from_black_alpha(140));
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        seconds.to_string(),
        egui::FontId::proportional(rect.height() * 0.5),
        egui::Color32::WHITE,
    );
}
