//! The control bar's widgets: icon buttons, the Play button, pill toggles and thin
//! sliders. All share one look (see [`theme`]) and fixed sizes, so the bar can be laid
//! out by arithmetic.

use std::ops::RangeInclusive;

use eframe::egui::{self, Color32, Response, Sense, Stroke, Ui, Widget, pos2, vec2};

use super::icons::{self, Icon};
use super::theme;

/// The hit area of every icon button.
pub const ICON_BUTTON: f32 = 32.0;
/// The glyph inside it.
pub const ICON_GLYPH: f32 = 18.0;
/// The Play button's diameter.
pub const PLAY_BUTTON: f32 = 44.0;
/// Height of a pill toggle.
pub const PILL_HEIGHT: f32 = 24.0;

const HOVER_SECONDS: f32 = 0.12;

/// How far towards "hovered" a widget is, animated.
fn hover_amount(ui: &Ui, response: &Response) -> f32 {
    ui.ctx().animate_bool_with_time(
        response.id.with("hover"),
        response.hovered() && response.enabled(),
        HOVER_SECONDS,
    )
}

/// A 32×32 button with a drawn icon (and optionally a text label after it).
///
/// Normal: a soft white glyph, no frame. Hover: a rounded background and a full white
/// glyph. Pressed: a darker background and the glyph down a pixel. Selected (for
/// toggles such as Topics): an orange wash and an orange glyph. Disabled: faded.
pub struct IconButton<'a> {
    icon: Icon,
    tooltip: &'a str,
    label: Option<&'a str>,
    selected: bool,
    enabled: bool,
}

impl<'a> IconButton<'a> {
    /// `tooltip` should name the button's keyboard shortcut, if it has one.
    pub fn new(icon: Icon, tooltip: &'a str) -> Self {
        Self {
            icon,
            tooltip,
            label: None,
            selected: false,
            enabled: true,
        }
    }

    pub fn label(mut self, label: &'a str) -> Self {
        self.label = Some(label);
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

impl Widget for IconButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let galley = self.label.map(|text| {
            ui.painter().layout_no_wrap(
                text.to_owned(),
                egui::FontId::proportional(13.0),
                Color32::PLACEHOLDER,
            )
        });
        let label_width = galley.as_ref().map_or(0.0, |g| g.size().x + 10.0);
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let (rect, response) =
            ui.allocate_exact_size(vec2(ICON_BUTTON + label_width, ICON_BUTTON), sense);
        let response = if self.enabled {
            response.on_hover_text(self.tooltip)
        } else {
            response.on_disabled_hover_text(self.tooltip)
        };
        if !ui.is_rect_visible(rect) {
            return response;
        }

        let hover = hover_amount(ui, &response);
        let pressed = response.is_pointer_button_down_on();
        let painter = ui.painter();
        let background = if pressed {
            Color32::from_white_alpha(14)
        } else if self.selected {
            theme::ACCENT_TINT
        } else {
            Color32::from_white_alpha((26.0 * hover) as u8)
        };
        painter.rect_filled(rect, 8.0, background);

        let color = if !self.enabled {
            Color32::from_white_alpha(76)
        } else if self.selected {
            theme::ACCENT
        } else {
            let alpha = 191.0 + 64.0 * hover;
            Color32::from_white_alpha(alpha as u8)
        };
        let nudge = if pressed {
            vec2(0.0, 1.0)
        } else {
            vec2(0.0, 0.0)
        };
        let glyph = egui::Rect::from_center_size(
            pos2(rect.left() + ICON_BUTTON / 2.0, rect.center().y) + nudge,
            vec2(ICON_GLYPH, ICON_GLYPH),
        );
        icons::paint(painter, self.icon, glyph, color);
        if let Some(galley) = galley {
            let at = pos2(
                rect.left() + ICON_BUTTON - 2.0,
                rect.center().y - galley.size().y / 2.0,
            ) + nudge;
            painter.galley(at, galley, color);
        }
        response
    }
}

/// The round orange Play / Pause button: the bar's main control.
pub struct PlayButton<'a> {
    playing: bool,
    tooltip: &'a str,
}

impl<'a> PlayButton<'a> {
    pub fn new(playing: bool, tooltip: &'a str) -> Self {
        Self { playing, tooltip }
    }
}

impl Widget for PlayButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, response) =
            ui.allocate_exact_size(vec2(PLAY_BUTTON, PLAY_BUTTON), Sense::click());
        let response = response.on_hover_text(self.tooltip);
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let hover = hover_amount(ui, &response);
        let pressed = response.is_pointer_button_down_on();
        let painter = ui.painter();
        let c = rect.center();
        let scale = if pressed { 0.96 } else { 1.0 + 0.06 * hover };
        let r = PLAY_BUTTON / 2.0 * scale - 2.0;
        // A soft glow: a few wider, fainter rings of the accent.
        for (grow, alpha) in [(6.0, 18u8), (4.0, 28), (2.0, 40)] {
            let glow = theme::ACCENT.gamma_multiply(f32::from(alpha) / 255.0 * (0.6 + hover));
            painter.circle_filled(c, r + grow * (0.5 + hover * 0.5), glow);
        }
        let fill = if pressed || hover > 0.5 {
            theme::ACCENT_DARK
        } else {
            theme::ACCENT
        };
        painter.circle_filled(c, r, fill);
        let icon = if self.playing {
            Icon::Pause
        } else {
            Icon::Play
        };
        let glyph = egui::Rect::from_center_size(c, vec2(r * 1.05, r * 1.05));
        icons::paint(painter, icon, glyph, theme::ON_ACCENT);
        response
    }
}

/// A pill-shaped on/off toggle with a short label, such as Mirror or 3·2·1.
pub struct PillToggle<'a> {
    on: &'a mut bool,
    label: &'a str,
    tooltip: &'a str,
    width: f32,
}

impl<'a> PillToggle<'a> {
    pub fn new(on: &'a mut bool, label: &'a str, tooltip: &'a str, width: f32) -> Self {
        Self {
            on,
            label,
            tooltip,
            width,
        }
    }
}

impl Widget for PillToggle<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, mut response) =
            ui.allocate_exact_size(vec2(self.width, ICON_BUTTON), Sense::click());
        if response.clicked() {
            *self.on = !*self.on;
            response.mark_changed();
        }
        let response = response.on_hover_text(self.tooltip);
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let hover = hover_amount(ui, &response);
        let pill = egui::Rect::from_center_size(rect.center(), vec2(self.width, PILL_HEIGHT));
        let painter = ui.painter();
        let (fill, text, stroke) = if *self.on {
            let fill = if hover > 0.5 {
                theme::ACCENT_DARK
            } else {
                theme::ACCENT
            };
            (fill, theme::ON_ACCENT, Stroke::NONE)
        } else {
            (
                Color32::from_white_alpha((10.0 + 16.0 * hover) as u8),
                Color32::from_white_alpha((190.0 + 65.0 * hover) as u8),
                Stroke::new(1.0, Color32::from_white_alpha(40)),
            )
        };
        painter.rect(
            pill,
            PILL_HEIGHT / 2.0,
            fill,
            stroke,
            egui::StrokeKind::Inside,
        );
        painter.text(
            pill.center(),
            egui::Align2::CENTER_CENTER,
            self.label,
            egui::FontId::proportional(12.5),
            text,
        );
        response
    }
}

/// A slider with a thin track, an orange filled part and a round handle.
pub struct ThinSlider<'a> {
    value: &'a mut f32,
    range: RangeInclusive<f32>,
    width: f32,
    tooltip: &'a str,
    /// Values snap to whole steps of this size.
    step: Option<f32>,
}

impl<'a> ThinSlider<'a> {
    pub fn new(
        value: &'a mut f32,
        range: RangeInclusive<f32>,
        width: f32,
        tooltip: &'a str,
    ) -> Self {
        Self {
            value,
            range,
            width,
            tooltip,
            step: None,
        }
    }

    pub fn step(mut self, step: f32) -> Self {
        self.step = Some(step);
        self
    }
}

impl Widget for ThinSlider<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, mut response) =
            ui.allocate_exact_size(vec2(self.width, ICON_BUTTON), Sense::click_and_drag());
        let handle_r = 7.0;
        let track =
            egui::Rect::from_center_size(rect.center(), vec2(rect.width() - 2.0 * handle_r, 4.0));
        if (response.dragged() || response.clicked())
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let fraction = ((pointer.x - track.left()) / track.width()).clamp(0.0, 1.0);
            let new = value_at(&self.range, fraction, self.step);
            if new != *self.value {
                *self.value = new;
                response.mark_changed();
            }
        }
        let response = response.on_hover_text(self.tooltip);
        if !ui.is_rect_visible(rect) {
            return response;
        }
        let hover = hover_amount(ui, &response);
        let fraction = fraction_of(&self.range, *self.value);
        let painter = ui.painter();
        painter.rect_filled(track, 2.0, Color32::from_white_alpha(46));
        let filled = egui::Rect::from_min_max(
            track.min,
            pos2(track.left() + track.width() * fraction, track.bottom()),
        );
        painter.rect_filled(filled, 2.0, theme::ACCENT);
        let knob = pos2(filled.right(), track.center().y);
        let dragging = response.dragged();
        let r = handle_r + if dragging { 1.5 } else { hover };
        if hover > 0.0 || dragging {
            painter.circle_filled(knob, r + 4.0, theme::ACCENT_TINT);
        }
        painter.circle_filled(knob, r, Color32::WHITE);
        painter.circle_stroke(knob, r, Stroke::new(1.5, theme::ACCENT));
        response
    }
}

/// Where `value` sits in `range`, from 0.0 to 1.0.
pub fn fraction_of(range: &RangeInclusive<f32>, value: f32) -> f32 {
    let span = range.end() - range.start();
    if span <= 0.0 {
        return 0.0;
    }
    ((value - range.start()) / span).clamp(0.0, 1.0)
}

/// The value at `fraction` of `range`, snapped to `step` when given.
pub fn value_at(range: &RangeInclusive<f32>, fraction: f32, step: Option<f32>) -> f32 {
    let raw = range.start() + (range.end() - range.start()) * fraction.clamp(0.0, 1.0);
    match step {
        Some(step) if step > 0.0 => {
            let snapped = range.start() + ((raw - range.start()) / step).round() * step;
            snapped.clamp(*range.start(), *range.end())
        }
        _ => raw,
    }
}

/// A thin vertical line between groups, `width` wide.
pub fn divider(ui: &mut Ui, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, ICON_BUTTON), Sense::hover());
    ui.painter().vline(
        rect.center().x,
        (rect.top() + 7.0)..=(rect.bottom() - 7.0),
        Stroke::new(1.0, Color32::from_white_alpha(40)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_values_map_to_and_from_the_track() {
        let range = 1.0..=20.0;
        assert_eq!(fraction_of(&range, 1.0), 0.0);
        assert_eq!(fraction_of(&range, 20.0), 1.0);
        assert_eq!(value_at(&range, 0.5, None), 10.5);
        // Whole steps for the speed level.
        assert_eq!(value_at(&range, 0.5, Some(1.0)), 11.0);
        assert_eq!(value_at(&range, 2.0, Some(1.0)), 20.0);
        assert_eq!(fraction_of(&(3.0..=3.0), 3.0), 0.0);
    }

    /// Runs a frame with one widget and returns its size.
    fn size_of(widget: impl FnOnce(&mut Ui) -> Response) -> egui::Vec2 {
        let ctx = egui::Context::default();
        let mut size = egui::Vec2::ZERO;
        let mut widget = Some(widget);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            if let Some(widget) = widget.take() {
                size = widget(ui).rect.size();
            }
        });
        output.textures_delta.clear();
        size
    }

    #[test]
    fn widgets_have_the_fixed_sizes_the_bar_layout_relies_on() {
        assert_eq!(
            size_of(|ui| ui.add(IconButton::new(Icon::Plus, "Faster (↑)"))),
            vec2(ICON_BUTTON, ICON_BUTTON)
        );
        assert_eq!(
            size_of(|ui| ui.add(PlayButton::new(false, "Play (Space)"))),
            vec2(PLAY_BUTTON, PLAY_BUTTON)
        );
        let mut on = false;
        assert_eq!(
            size_of(|ui| ui.add(PillToggle::new(&mut on, "Mirror", "Mirror", 64.0))),
            vec2(64.0, ICON_BUTTON)
        );
        let mut value = 5.0;
        assert_eq!(
            size_of(|ui| ui.add(ThinSlider::new(&mut value, 1.0..=20.0, 90.0, "Speed"))),
            vec2(90.0, ICON_BUTTON)
        );
    }
}
