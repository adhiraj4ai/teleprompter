//! Mac-style close, minimise and full-screen buttons for the frameless main window.
//!
//! The Script and Settings windows keep macOS's own buttons; these match them.

use eframe::egui;

/// Diameter of each button, in points.
pub const DIAMETER: f32 = 12.0;
/// Gap between buttons, in points.
pub const GAP: f32 = 8.0;
/// Gap between the window's left edge and the first button, in points.
pub const LEFT: f32 = 12.0;
/// The width the buttons take from the window's left edge, with a gap after them.
pub const WIDTH: f32 = LEFT + 3.0 * DIAMETER + 2.0 * GAP + 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    Close,
    Minimise,
    FullScreen,
}

impl Light {
    pub const ALL: [Light; 3] = [Light::Close, Light::Minimise, Light::FullScreen];

    fn colour(self) -> egui::Color32 {
        match self {
            Light::Close => egui::Color32::from_rgb(0xFF, 0x5F, 0x57),
            Light::Minimise => egui::Color32::from_rgb(0xFE, 0xBC, 0x2E),
            Light::FullScreen => egui::Color32::from_rgb(0x28, 0xC8, 0x40),
        }
    }

    fn tooltip(self) -> &'static str {
        match self {
            Light::Close => "Quit (⌘Q)",
            Light::Minimise => "Minimise (⌘M)",
            Light::FullScreen => "Full screen",
        }
    }
}

/// How a button is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    /// The window has focus; unfocused windows show grey buttons, as macOS does.
    pub focused: bool,
    /// The pointer is over one of the buttons, which shows every button's symbol.
    pub group_hovered: bool,
    /// This button is pressed.
    pub pressed: bool,
}

const UNFOCUSED: egui::Color32 = egui::Color32::from_gray(0x4D);

/// The button's fill: its colour, grey when the window isn't focused (unless hovered,
/// as on macOS), a little darker while pressed.
pub fn fill(light: Light, state: State) -> egui::Color32 {
    if !state.focused && !state.group_hovered {
        return UNFOCUSED;
    }
    let colour = light.colour();
    if state.pressed {
        darker(colour, 0.8)
    } else {
        colour
    }
}

/// Whether the symbol (× − ⤢) shows: only while the pointer is over the buttons.
pub fn shows_symbol(state: State) -> bool {
    state.group_hovered
}

fn darker(colour: egui::Color32, by: f32) -> egui::Color32 {
    let [r, g, b, a] = colour.to_array();
    let scale = |c: u8| (c as f32 * by).round() as u8;
    egui::Color32::from_rgba_premultiplied(scale(r), scale(g), scale(b), a)
}

/// Where each button goes in a title strip `bar`: from the left, centred vertically.
pub fn layout(bar: egui::Rect) -> [egui::Rect; 3] {
    std::array::from_fn(|i| {
        let x = bar.left() + LEFT + i as f32 * (DIAMETER + GAP);
        egui::Rect::from_min_size(
            egui::pos2(x, bar.center().y - DIAMETER / 2.0),
            egui::vec2(DIAMETER, DIAMETER),
        )
    })
}

/// Draws the buttons in `bar` at `opacity` and returns the one clicked, if any.
pub fn show(ui: &mut egui::Ui, bar: egui::Rect, opacity: f32) -> Option<Light> {
    let rects = layout(bar);
    let id = ui.scope_id().with("traffic-lights");
    let responses: Vec<egui::Response> = Light::ALL
        .iter()
        .zip(rects)
        .map(|(light, rect)| {
            ui.interact(rect, id.with(*light as u8), egui::Sense::click())
                .on_hover_text(light.tooltip())
        })
        .collect();
    let group_hovered = ui
        .input(|i| i.pointer.hover_pos())
        .is_some_and(|p| rects[0].union(rects[2]).expand(4.0).contains(p));
    let focused = ui.input(|i| i.viewport().focused.unwrap_or(true));

    let painter = ui.painter();
    let mut clicked = None;
    for ((light, rect), response) in Light::ALL.iter().zip(rects).zip(&responses) {
        let state = State {
            focused,
            group_hovered,
            pressed: response.is_pointer_button_down_on(),
        };
        let c = rect.center();
        let r = DIAMETER / 2.0;
        painter.circle_filled(c, r, fill(*light, state).gamma_multiply(opacity));
        painter.circle_stroke(
            c,
            r - 0.25,
            egui::Stroke::new(
                0.5,
                egui::Color32::from_black_alpha(70).gamma_multiply(opacity),
            ),
        );
        if shows_symbol(state) {
            let ink = egui::Stroke::new(
                1.2,
                egui::Color32::from_black_alpha(150).gamma_multiply(opacity),
            );
            let d = r * 0.42;
            match light {
                Light::Close => {
                    painter.line_segment([c + egui::vec2(-d, -d), c + egui::vec2(d, d)], ink);
                    painter.line_segment([c + egui::vec2(-d, d), c + egui::vec2(d, -d)], ink);
                }
                Light::Minimise => {
                    painter.line_segment(
                        [c - egui::vec2(d * 1.2, 0.0), c + egui::vec2(d * 1.2, 0.0)],
                        ink,
                    );
                }
                Light::FullScreen => {
                    // Two small corner triangles, as on macOS's full-screen button.
                    let fill = ink.color;
                    let t = r * 0.5;
                    painter.add(egui::Shape::convex_polygon(
                        vec![
                            c + egui::vec2(-t, -t),
                            c + egui::vec2(t * 0.4, -t),
                            c + egui::vec2(-t, t * 0.4),
                        ],
                        fill,
                        egui::Stroke::NONE,
                    ));
                    painter.add(egui::Shape::convex_polygon(
                        vec![
                            c + egui::vec2(t, t),
                            c + egui::vec2(-t * 0.4, t),
                            c + egui::vec2(t, -t * 0.4),
                        ],
                        fill,
                        egui::Stroke::NONE,
                    ));
                }
            }
        }
        if response.clicked() {
            clicked = Some(*light);
        }
    }
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(focused: bool, group_hovered: bool, pressed: bool) -> State {
        State {
            focused,
            group_hovered,
            pressed,
        }
    }

    #[test]
    fn buttons_sit_at_the_left_centred_in_the_strip() {
        let bar = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(900.0, 40.0));
        let [close, minimise, full] = layout(bar);
        assert_eq!(close.left(), LEFT);
        assert_eq!(close.center().y, 20.0);
        assert_eq!(minimise.left() - close.right(), GAP);
        assert_eq!(full.left() - minimise.right(), GAP);
        assert_eq!(close.width(), DIAMETER);
        assert!(full.right() < WIDTH, "room is kept after them");
    }

    #[test]
    fn colours_follow_macos() {
        let on = state(true, false, false);
        assert_eq!(
            fill(Light::Close, on),
            egui::Color32::from_rgb(0xFF, 0x5F, 0x57)
        );
        assert_eq!(
            fill(Light::Minimise, on),
            egui::Color32::from_rgb(0xFE, 0xBC, 0x2E)
        );
        assert_eq!(
            fill(Light::FullScreen, on),
            egui::Color32::from_rgb(0x28, 0xC8, 0x40)
        );
    }

    #[test]
    fn an_unfocused_window_has_grey_buttons_until_hovered() {
        assert_eq!(fill(Light::Close, state(false, false, false)), UNFOCUSED);
        assert_ne!(fill(Light::Close, state(false, true, false)), UNFOCUSED);
    }

    #[test]
    fn pressing_darkens_and_symbols_show_only_on_hover() {
        let pressed = fill(Light::Close, state(true, true, true));
        assert!(pressed.r() < 0xFF);
        assert!(!shows_symbol(state(true, false, false)));
        assert!(shows_symbol(state(true, true, false)));
    }
}
