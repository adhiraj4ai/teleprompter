//! The Prompter window: a frameless strip that scrolls the Script past the Reading line.

use std::path::PathBuf;

use eframe::egui;

use crate::reading::{Anchors, Phase, Reading};
use crate::script::ScriptDocument;
use crate::settings::{Appearance, MouseInput, Placement, Point, Size, WheelNotches};

use super::layout::{Content, Placed, ScriptLayout, TextStyle};

/// The Reading line sits this far down the window.
const READING_LINE_FRACTION: f32 = 0.4;
const MARGIN: f32 = 32.0;
const HANDLE_HEIGHT: f32 = 22.0;
const GRIP_SIZE: f32 = 18.0;
const CUE_COLOR: egui::Color32 = egui::Color32::from_rgb(255, 92, 138);
const LINK_COLOR: egui::Color32 = egui::Color32::from_rgb(143, 211, 255);
const DEFAULT_SIZE: Size = Size {
    width: 900.0,
    height: 280.0,
};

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
}

pub struct PrompterView<'a> {
    pub document: &'a ScriptDocument,
    pub reading: &'a Reading,
    pub appearance: &'a Appearance,
    /// Hidden windows stay alive, so their screen-share exclusion holds when shown again.
    pub visible: bool,
    /// Warn that this system can't keep the window out of shares.
    pub share_badge: bool,
}

pub fn viewport_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("prompter")
}

/// Window-level state the OS holds, so commands are only sent when something changes.
#[derive(Default)]
pub struct PrompterWindow {
    always_on_top: Option<bool>,
    click_through: Option<bool>,
    placement: Option<Placement>,
    dragging: bool,
    wheel_notches: WheelNotches,
}

impl PrompterWindow {
    pub fn show(&mut self, ctx: &egui::Context, view: PrompterView<'_>) -> PrompterOutput {
        let builder = egui::ViewportBuilder::default()
            .with_title(format!("Prompter: {}", view.document.display_name()))
            .with_inner_size([DEFAULT_SIZE.width, DEFAULT_SIZE.height])
            .with_min_inner_size([240.0, 120.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_has_shadow(false)
            .with_resizable(true)
            .with_drag_and_drop(true)
            .with_visible(view.visible);

        ctx.show_viewport_immediate(viewport_id(), builder, |ui, _class| {
            let mut output = PrompterOutput::default();
            output
                .events
                .extend(self.sync_window(ui.ctx(), view.appearance));
            egui::CentralPanel::default()
                .frame(egui::Frame::new())
                .show(ui, |ui| self.contents(ui, &view, &mut output));
            input_events(ui.ctx(), &mut output.events);
            output
        })
    }

    fn contents(
        &mut self,
        ui: &mut egui::Ui,
        view: &PrompterView<'_>,
        output: &mut PrompterOutput,
    ) {
        let rect = ui.max_rect();
        let appearance = view.appearance;
        let [r, g, b, a] = appearance.background_rgba();
        ui.painter()
            .rect_filled(rect, 8.0, egui::Color32::from_rgba_unmultiplied(r, g, b, a));
        // Claimed before the buttons, so the buttons on top still get their own clicks.
        self.mouse_input(ui, rect, &mut output.events);

        let [r, g, b, _] = appearance.text_rgba();
        let font_size = appearance.font_size.points();
        let style = TextStyle {
            font_size,
            color: egui::Color32::from_rgb(r, g, b),
            cue_color: CUE_COLOR,
            link_color: LINK_COLOR,
        };
        let layout = ScriptLayout::build(
            ui.ctx(),
            view.document.blocks(),
            style,
            rect.width() - 2.0 * MARGIN,
        );
        output.end_offset = layout.end_offset;
        output.anchors = layout.anchors(view.document.blocks());

        let line_y = rect.top() + rect.height() * READING_LINE_FRACTION;
        let mut shapes = Vec::new();
        script_shapes(
            &mut shapes,
            &layout,
            rect,
            line_y - view.reading.offset(),
            font_size,
        );
        let clip = rect.shrink2(egui::vec2(0.0, HANDLE_HEIGHT / 2.0));
        if appearance.mirror {
            shapes = mirrored(ui.ctx(), shapes, clip);
        }
        ui.painter().with_clip_rect(clip).extend(shapes);

        paint_reading_line(ui.painter(), rect, line_y);
        if view.share_badge {
            paint_share_badge(ui.painter(), rect);
        }
        if let Some(seconds) = view.reading.countdown_display() {
            paint_countdown(ui.painter(), rect, seconds);
        }
        if play_button(ui, rect, view.reading.phase()) {
            output.events.push(PrompterEvent::TogglePlay);
        }
        if let Some(point) = self.drag_handle(ui, rect) {
            output.events.push(PrompterEvent::Moved(point));
        }
        resize_grip(ui, rect);
    }

    /// Applies always-on-top, click-through and placement when they change.
    /// Reports when a saved spot had to be replaced because it was off screen.
    fn sync_window(
        &mut self,
        ctx: &egui::Context,
        appearance: &Appearance,
    ) -> Option<PrompterEvent> {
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
        if self.placement != Some(appearance.placement) && !self.dragging {
            let info = ctx.input(|i| i.viewport().clone());
            if let (Some(monitor), Some(outer)) = (info.monitor_size, info.outer_rect) {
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
                if placement != appearance.placement {
                    return Some(PrompterEvent::PlacementReset);
                }
            }
        }
        None
    }

    /// Turns the wheel, clicks and double clicks over the window into events.
    fn mouse_input(
        &mut self,
        ui: &mut egui::Ui,
        rect: egui::Rect,
        events: &mut Vec<PrompterEvent>,
    ) {
        let response = ui.interact(rect, ui.scope_id().with("text"), egui::Sense::click());
        if response.double_clicked() {
            events.push(PrompterEvent::Mouse(MouseInput::DoubleClick));
        } else if response.clicked() {
            events.push(PrompterEvent::Mouse(MouseInput::Click));
        }
        if !response.contains_pointer() {
            return;
        }
        let pixels = ui.input(|i| i.smooth_scroll_delta.y);
        if pixels != 0.0 {
            let notches = self.wheel_notches.add(pixels);
            events.push(PrompterEvent::Mouse(MouseInput::Wheel { pixels, notches }));
        }
    }

    /// Draws the drag strip. Returns the window's new spot when a drag ends.
    fn drag_handle(&mut self, ui: &mut egui::Ui, rect: egui::Rect) -> Option<Point> {
        let handle = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), HANDLE_HEIGHT));
        let response = ui.interact(
            handle,
            ui.scope_id().with("drag-handle"),
            egui::Sense::drag(),
        );
        let alpha = if response.hovered() { 120 } else { 40 };
        ui.painter().text(
            handle.center(),
            egui::Align2::CENTER_CENTER,
            "⠿ drag to move",
            egui::FontId::proportional(12.0),
            egui::Color32::from_white_alpha(alpha),
        );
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
        Some(point)
    }
}

/// Keyboard shortcuts and dropped files, turned into Prompter events.
fn input_events(ctx: &egui::Context, events: &mut Vec<PrompterEvent>) {
    use egui::{Key, KeyboardShortcut, Modifiers};
    if ctx.input(|i| i.key_pressed(Key::Space)) {
        events.push(PrompterEvent::TogglePlay);
    }
    let zoom = [
        (Key::Plus, PrompterEvent::FontLarger),
        (Key::Equals, PrompterEvent::FontLarger),
        (Key::Minus, PrompterEvent::FontSmaller),
        (Key::Num0, PrompterEvent::FontReset),
    ];
    ctx.input_mut(|input| {
        for (key, event) in zoom {
            if input.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, key)) {
                events.push(event);
            }
        }
    });
    if let Some(path) = super::editor::first_dropped_file(ctx) {
        events.push(PrompterEvent::Dropped(path));
    }
}

/// "May be visible in shares", in the top-left corner under the drag strip.
fn paint_share_badge(painter: &egui::Painter, rect: egui::Rect) {
    let at = rect.left_top() + egui::vec2(MARGIN, HANDLE_HEIGHT + 4.0);
    let galley = painter.layout_no_wrap(
        "⚠ May be visible in shares".to_owned(),
        egui::FontId::proportional(13.0),
        egui::Color32::from_rgb(40, 20, 0),
    );
    let badge = egui::Rect::from_min_size(at, galley.size()).expand2(egui::vec2(6.0, 3.0));
    painter.rect_filled(badge, 4.0, egui::Color32::from_rgb(250, 200, 90));
    painter.galley(at, galley, egui::Color32::PLACEHOLDER);
}

fn script_shapes(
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

fn paint_reading_line(painter: &egui::Painter, rect: egui::Rect, line_y: f32) {
    let stroke = egui::Stroke::new(2.0, LINK_COLOR);
    painter.hline(rect.x_range(), line_y, stroke);
    let tip = egui::pos2(rect.left() + MARGIN * 0.75, line_y);
    let arrow = vec![
        tip,
        tip + egui::vec2(-12.0, -8.0),
        tip + egui::vec2(-12.0, 8.0),
    ];
    painter.add(egui::Shape::convex_polygon(
        arrow,
        CUE_COLOR,
        egui::Stroke::NONE,
    ));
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

fn play_button(ui: &mut egui::Ui, rect: egui::Rect, phase: Phase) -> bool {
    let label = match phase {
        Phase::Playing | Phase::Countdown { .. } => "⏸ Pause",
        Phase::Idle | Phase::Paused | Phase::Finished => "▶ Play",
    };
    let size = egui::vec2(96.0, 32.0);
    let at = egui::Rect::from_min_size(
        rect.right_bottom() - size - egui::vec2(GRIP_SIZE + 8.0, 12.0),
        size,
    );
    ui.put(at, egui::Button::new(label)).clicked()
}

fn resize_grip(ui: &mut egui::Ui, rect: egui::Rect) {
    let grip = egui::Rect::from_min_size(
        rect.right_bottom() - egui::vec2(GRIP_SIZE, GRIP_SIZE),
        egui::vec2(GRIP_SIZE, GRIP_SIZE),
    );
    let response = ui
        .interact(grip, ui.scope_id().with("resize-grip"), egui::Sense::drag())
        .on_hover_cursor(egui::CursorIcon::ResizeNwSe);
    let color = egui::Color32::from_white_alpha(if response.hovered() { 160 } else { 60 });
    for i in 1..=3 {
        let d = i as f32 * 5.0;
        ui.painter().line_segment(
            [
                grip.right_bottom() - egui::vec2(d, 2.0),
                grip.right_bottom() - egui::vec2(2.0, d),
            ],
            egui::Stroke::new(1.5, color),
        );
    }
    if response.drag_started() {
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::BeginResize(
                egui::ResizeDirection::SouthEast,
            ));
    }
}
