//! Icons drawn with egui's painter rather than font glyphs, so they stay crisp at any
//! scale and look the same on every system. Each icon fills a square `rect`.

use std::f32::consts::TAU;

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2, vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Play,
    Pause,
    /// Back to the top: a bar and a left-pointing triangle.
    SkipToStart,
    PreviousSection,
    NextSection,
    PreviousParagraph,
    NextParagraph,
    Minus,
    Plus,
    Menu,
    Close,
    Minimise,
    Topics,
    Script,
    Settings,
    Transparency,
    /// Two sliders: the look of the text.
    Tune,
    /// A new, blank page.
    NewFile,
    OpenFile,
    Save,
    Recent,
    /// See the Script rendered: an eye.
    Preview,
}

/// Draws `icon` centred in `rect`.
pub fn paint(painter: &Painter, icon: Icon, rect: Rect, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let stroke = Stroke::new((s * 0.11).max(1.5), color);
    match icon {
        Icon::Play => {
            // Nudged right so the triangle's centre of mass, not its box, is centred.
            let h = s * 0.42;
            triangle(painter, c + vec2(s * 0.06, 0.0), h, Side::Right, color);
        }
        Icon::Pause => {
            let size = vec2(s * 0.17, s * 0.6);
            for dx in [-0.16, 0.16] {
                let bar = Rect::from_center_size(c + vec2(s * dx, 0.0), size);
                painter.rect_filled(bar, s * 0.04, color);
            }
        }
        Icon::SkipToStart => {
            let bar = Rect::from_center_size(c + vec2(-s * 0.24, 0.0), vec2(s * 0.1, s * 0.5));
            painter.rect_filled(bar, 1.0, color);
            triangle(
                painter,
                c + vec2(s * 0.06, 0.0),
                s * 0.26,
                Side::Left,
                color,
            );
        }
        Icon::PreviousSection | Icon::NextSection => {
            let side = if icon == Icon::NextSection {
                Side::Right
            } else {
                Side::Left
            };
            for dx in [-0.13, 0.13] {
                triangle(painter, c + vec2(s * dx, 0.0), s * 0.26, side, color);
            }
        }
        Icon::PreviousParagraph | Icon::NextParagraph => {
            let dir = if icon == Icon::NextParagraph {
                1.0
            } else {
                -1.0
            };
            let points = vec![
                c + vec2(-dir * s * 0.1, -s * 0.24),
                c + vec2(dir * s * 0.14, 0.0),
                c + vec2(-dir * s * 0.1, s * 0.24),
            ];
            painter.add(Shape::line(points, stroke));
        }
        Icon::Minus => {
            painter.line_segment([c - vec2(s * 0.25, 0.0), c + vec2(s * 0.25, 0.0)], stroke);
        }
        Icon::Plus => {
            painter.line_segment([c - vec2(s * 0.25, 0.0), c + vec2(s * 0.25, 0.0)], stroke);
            painter.line_segment([c - vec2(0.0, s * 0.25), c + vec2(0.0, s * 0.25)], stroke);
        }
        Icon::Menu => {
            for dy in [-0.2, 0.0, 0.2] {
                let y = c.y + s * dy;
                painter.line_segment([pos2(c.x - s * 0.26, y), pos2(c.x + s * 0.26, y)], stroke);
            }
        }
        Icon::Close => {
            let d = s * 0.22;
            painter.line_segment([c + vec2(-d, -d), c + vec2(d, d)], stroke);
            painter.line_segment([c + vec2(-d, d), c + vec2(d, -d)], stroke);
        }
        Icon::Minimise => {
            painter.line_segment([c - vec2(s * 0.22, 0.0), c + vec2(s * 0.22, 0.0)], stroke);
        }
        Icon::Topics => {
            for dy in [-0.22, 0.0, 0.22] {
                let y = c.y + s * dy;
                painter.circle_filled(pos2(c.x - s * 0.24, y), s * 0.06, color);
                painter.line_segment([pos2(c.x - s * 0.1, y), pos2(c.x + s * 0.28, y)], stroke);
            }
        }
        Icon::Script => pencil(painter, c, s, color, stroke),
        Icon::Settings => gear(painter, c, s, color, stroke),
        Icon::Tune => {
            for (dy, knob) in [(-0.2, 0.16), (0.2, -0.16)] {
                let y = c.y + s * dy;
                painter.line_segment([pos2(c.x - s * 0.4, y), pos2(c.x + s * 0.4, y)], stroke);
                painter.circle_filled(pos2(c.x + s * knob, y), s * 0.13, color);
            }
        }
        Icon::Transparency => {
            let r = s * 0.3;
            painter.add(Shape::convex_polygon(half_disc(c, r), color, Stroke::NONE));
            painter.circle_stroke(c, r, Stroke::new(stroke.width * 0.8, color));
        }
        Icon::NewFile => {
            // A page with a folded corner.
            let (l, r, t, b) = (c.x - s * 0.22, c.x + s * 0.22, c.y - s * 0.3, c.y + s * 0.3);
            let fold = s * 0.14;
            let outline = vec![
                pos2(l, t),
                pos2(r - fold, t),
                pos2(r, t + fold),
                pos2(r, b),
                pos2(l, b),
                pos2(l, t),
            ];
            let thin = Stroke::new(stroke.width * 0.8, color);
            painter.add(Shape::line(outline, thin));
            painter.add(Shape::line(
                vec![
                    pos2(r - fold, t),
                    pos2(r - fold, t + fold),
                    pos2(r, t + fold),
                ],
                thin,
            ));
        }
        Icon::OpenFile => {
            // A folder: a tab on top of a body.
            let body = Rect::from_min_max(
                pos2(c.x - s * 0.3, c.y - s * 0.12),
                pos2(c.x + s * 0.3, c.y + s * 0.26),
            );
            let tab = Rect::from_min_max(
                pos2(c.x - s * 0.3, c.y - s * 0.24),
                pos2(c.x - s * 0.04, c.y - s * 0.08),
            );
            painter.rect_filled(tab, s * 0.04, color);
            painter.rect_filled(body, s * 0.05, color);
        }
        Icon::Save => {
            // A tray with an arrow coming down into it.
            let thin = Stroke::new(stroke.width * 0.9, color);
            painter.add(Shape::line(
                vec![
                    c + vec2(-s * 0.28, s * 0.06),
                    c + vec2(-s * 0.28, s * 0.28),
                    c + vec2(s * 0.28, s * 0.28),
                    c + vec2(s * 0.28, s * 0.06),
                ],
                thin,
            ));
            painter.line_segment([c + vec2(0.0, -s * 0.3), c + vec2(0.0, s * 0.08)], thin);
            painter.add(Shape::line(
                vec![
                    c + vec2(-s * 0.13, -s * 0.06),
                    c + vec2(0.0, s * 0.08),
                    c + vec2(s * 0.13, -s * 0.06),
                ],
                thin,
            ));
        }
        Icon::Preview => {
            let thin = Stroke::new(stroke.width * 0.9, color);
            let (w, h) = (s * 0.34, s * 0.2);
            let steps = 12;
            let lid = |sign: f32| -> Vec<Pos2> {
                (0..=steps)
                    .map(|i| {
                        let t = i as f32 / steps as f32;
                        let x = -w + 2.0 * w * t;
                        let y = sign * h * (1.0 - (x / w).powi(2));
                        c + vec2(x, y)
                    })
                    .collect()
            };
            painter.add(Shape::line(lid(-1.0), thin));
            painter.add(Shape::line(lid(1.0), thin));
            painter.circle_filled(c, s * 0.09, color);
        }
        Icon::Recent => {
            let thin = Stroke::new(stroke.width * 0.9, color);
            painter.circle_stroke(c, s * 0.28, thin);
            painter.add(Shape::line(
                vec![c + vec2(0.0, -s * 0.16), c, c + vec2(s * 0.12, s * 0.08)],
                thin,
            ));
        }
    }
}

#[derive(Clone, Copy)]
enum Side {
    Left,
    Right,
}

/// A filled triangle of half-height `h`, pointing to `side`, centred on `c`.
fn triangle(painter: &Painter, c: Pos2, h: f32, side: Side, color: Color32) {
    let w = h * 1.15;
    let dir = match side {
        Side::Right => 1.0,
        Side::Left => -1.0,
    };
    let points = vec![
        c + vec2(-dir * w / 2.0, -h),
        c + vec2(dir * w / 2.0, 0.0),
        c + vec2(-dir * w / 2.0, h),
    ];
    painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
}

/// The left half of a disc, as a polygon.
fn half_disc(c: Pos2, r: f32) -> Vec<Pos2> {
    (0..=16)
        .map(|i| {
            let a = TAU / 4.0 + (i as f32 / 16.0) * TAU / 2.0;
            c + vec2(a.cos(), a.sin()) * r
        })
        .collect()
}

fn pencil(painter: &Painter, c: Pos2, s: f32, color: Color32, stroke: Stroke) {
    // A pencil lying from bottom-left to top-right.
    let along = vec2(1.0, -1.0).normalized();
    let across = vec2(along.y, -along.x);
    let half_len = s * 0.3;
    let half_w = s * 0.09;
    let tip = c - along * (half_len + s * 0.12);
    let back = c + along * half_len;
    let front = c - along * half_len;
    painter.add(Shape::convex_polygon(
        vec![
            back + across * half_w,
            back - across * half_w,
            front - across * half_w,
            front + across * half_w,
        ],
        color,
        Stroke::NONE,
    ));
    painter.add(Shape::convex_polygon(
        vec![front + across * half_w, front - across * half_w, tip],
        color,
        Stroke::NONE,
    ));
    let _ = stroke;
}

fn gear(painter: &Painter, c: Pos2, s: f32, color: Color32, stroke: Stroke) {
    let teeth = 8;
    let tooth = Stroke::new(s * 0.14, color);
    for i in 0..teeth {
        let a = i as f32 / teeth as f32 * TAU;
        let d = vec2(a.cos(), a.sin());
        painter.line_segment([c + d * s * 0.24, c + d * s * 0.36], tooth);
    }
    painter.circle_stroke(c, s * 0.22, Stroke::new(stroke.width * 1.2, color));
    painter.circle_filled(c, s * 0.07, color);
}

/// Every icon, for tests and previews.
pub const ALL: [Icon; 22] = [
    Icon::Play,
    Icon::Pause,
    Icon::SkipToStart,
    Icon::PreviousSection,
    Icon::NextSection,
    Icon::PreviousParagraph,
    Icon::NextParagraph,
    Icon::Minus,
    Icon::Plus,
    Icon::Menu,
    Icon::Close,
    Icon::Minimise,
    Icon::Topics,
    Icon::Script,
    Icon::Settings,
    Icon::Transparency,
    Icon::Tune,
    Icon::NewFile,
    Icon::OpenFile,
    Icon::Save,
    Icon::Recent,
    Icon::Preview,
];

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui;

    /// Every icon draws something, and nothing outside its square.
    #[test]
    fn icons_stay_inside_their_square() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let rect = Rect::from_center_size(pos2(100.0, 100.0), vec2(18.0, 18.0));
            for icon in ALL {
                let layer =
                    egui::LayerId::new(egui::Order::Foreground, egui::Id::unique(icon as u8));
                let painter = ui.ctx().layer_painter(layer);
                paint(&painter, icon, rect, Color32::WHITE);
            }
        });
        output.textures_delta.clear();
        let shapes: Vec<_> = output
            .shapes
            .iter()
            .filter(|s| s.clip_rect.is_finite())
            .collect();
        assert!(shapes.len() >= ALL.len());
        let allowed = Rect::from_center_size(pos2(100.0, 100.0), vec2(20.0, 20.0));
        for shape in shapes {
            let bounds = shape.shape.visual_bounding_rect();
            if bounds.is_positive() {
                assert!(
                    allowed.contains_rect(bounds),
                    "{bounds:?} spills out of {allowed:?}"
                );
            }
        }
    }
}
