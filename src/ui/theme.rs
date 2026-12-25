//! The app's colours, in one place. Orange is the single accent.

use eframe::egui::Color32;

/// The accent: Play, slider fills, the scrub bar, the Reading line, active toggles, the
/// current topic and links.
pub const ACCENT: Color32 = Color32::from_rgb(0xFF, 0x8A, 0x1F);
/// The accent when hovered or pressed.
pub const ACCENT_DARK: Color32 = Color32::from_rgb(0xE0, 0x6F, 0x00);
/// A soft wash of the accent (about 15%) for hover and selected backgrounds.
pub const ACCENT_TINT: Color32 = Color32::from_rgba_premultiplied(38, 20, 4, 38);
/// Text and icons drawn on the accent.
pub const ON_ACCENT: Color32 = Color32::from_rgb(24, 14, 4);
/// Cues such as `[PAUSE]`: magenta, so they never read as part of the orange accent.
pub const CUE: Color32 = Color32::from_rgb(236, 84, 214);

/// Bars floating over the Prompter.
pub const BAR_FILL: Color32 = Color32::from_rgba_premultiplied(16, 17, 21, 232);
/// Pop-up window backgrounds.
pub const POPUP_FILL: Color32 = Color32::from_rgb(20, 21, 25);
/// Title strip of the Script and Settings windows: solid, a shade darker than their body.
pub const POPUP_TITLE_FILL: Color32 = Color32::from_rgb(20, 21, 25);

/// Sets egui's look for every window from these colours, so stock widgets (buttons,
/// checkboxes, combo boxes, sliders, text fields, links) match the custom ones.
pub fn install(ctx: &eframe::egui::Context) {
    use eframe::egui::{CornerRadius, Stroke, Visuals, vec2};
    ctx.set_visuals(Visuals::dark());
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = vec2(8.0, 6.0);
        style.spacing.button_padding = vec2(10.0, 5.0);
        style.spacing.interact_size.y = 26.0;
        let v = &mut style.visuals;
        v.panel_fill = POPUP_FILL;
        v.window_fill = POPUP_FILL;
        v.extreme_bg_color = Color32::from_rgb(16, 17, 21);
        v.hyperlink_color = ACCENT;
        v.selection.bg_fill = ACCENT_DARK.gamma_multiply(0.7);
        v.selection.stroke = Stroke::new(1.5, ACCENT);
        v.text_edit_bg_color = Some(Color32::from_rgb(16, 17, 21));
        v.slider_trailing_fill = true;
        v.handle_shape = eframe::egui::style::HandleShape::Circle;
        let radius = CornerRadius::same(10);
        for widget in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            widget.corner_radius = radius;
        }
        v.widgets.inactive.weak_bg_fill = Color32::from_white_alpha(14);
        v.widgets.inactive.bg_fill = Color32::from_white_alpha(28);
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, Color32::from_white_alpha(24));
        v.widgets.hovered.weak_bg_fill = ACCENT_TINT;
        v.widgets.hovered.bg_fill = ACCENT_TINT;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
        v.widgets.hovered.fg_stroke = Stroke::new(1.5, Color32::WHITE);
        v.widgets.active.weak_bg_fill = ACCENT_DARK;
        v.widgets.active.bg_fill = ACCENT_DARK;
        v.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
        v.widgets.active.fg_stroke = Stroke::new(1.5, ON_ACCENT);
        v.widgets.open.weak_bg_fill = ACCENT_TINT;
        v.widgets.open.bg_stroke = Stroke::new(1.0, ACCENT);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tint is the accent at about 15% (premultiplied).
    #[test]
    fn the_tint_is_a_light_wash_of_the_accent() {
        let [r, g, b, a] = ACCENT_TINT.to_array();
        assert_eq!(a, 38);
        let scale = |c: u8| (u16::from(c) * 38 / 255) as u8;
        assert_eq!([r, g, b], [scale(0xFF), scale(0x8A), scale(0x1F)]);
    }

    #[test]
    fn stock_widgets_take_the_orange_accent() {
        let ctx = eframe::egui::Context::default();
        install(&ctx);
        let style = ctx.style_of(eframe::egui::Theme::Dark);
        assert_eq!(style.visuals.hyperlink_color, ACCENT);
        assert_eq!(style.visuals.selection.stroke.color, ACCENT);
        assert_eq!(style.visuals.widgets.active.bg_fill, ACCENT_DARK);
        assert_eq!(style.visuals.widgets.hovered.bg_stroke.color, ACCENT);
    }

    /// Cues and the accent must stay easy to tell apart.
    #[test]
    fn cues_and_the_accent_differ_clearly_in_hue() {
        let hue = |c: Color32| eframe::egui::ecolor::Hsva::from(c).h;
        let gap = (hue(CUE) - hue(ACCENT)).abs();
        let gap = gap.min(1.0 - gap);
        assert!(gap > 0.08, "hue gap {gap}");
    }
}
