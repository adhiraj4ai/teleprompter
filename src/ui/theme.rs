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
pub const POPUP_FILL: Color32 = Color32::from_rgb(24, 25, 30);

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

    /// Cues and the accent must stay easy to tell apart.
    #[test]
    fn cues_and_the_accent_differ_clearly_in_hue() {
        let hue = |c: Color32| eframe::egui::ecolor::Hsva::from(c).h;
        let gap = (hue(CUE) - hue(ACCENT)).abs();
        let gap = gap.min(1.0 - gap);
        assert!(gap > 0.08, "hue gap {gap}");
    }
}
