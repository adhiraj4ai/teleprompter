//! How the Prompter window looks.

use super::Placement;

/// An opaque colour. Text colours are always opaque, so this type has no alpha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub const WHITE: Self = Self(255, 255, 255);
    pub const BLACK: Self = Self(0, 0, 0);
}

/// Font size in points, kept between 16 and 120.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct FontSize(f32);

impl FontSize {
    pub const MIN: f32 = 16.0;
    pub const MAX: f32 = 120.0;
    pub const DEFAULT: Self = Self(40.0);
    /// How much one Cmd/Ctrl + or − changes the size.
    pub const STEP: f32 = 4.0;

    pub fn new(points: f32) -> Self {
        if points.is_finite() {
            Self(points.clamp(Self::MIN, Self::MAX))
        } else {
            Self::DEFAULT
        }
    }

    pub fn points(self) -> f32 {
        self.0
    }

    pub fn larger(self) -> Self {
        Self::new(self.0 + Self::STEP)
    }

    pub fn smaller(self) -> Self {
        Self::new(self.0 - Self::STEP)
    }
}

impl Default for FontSize {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// The typeface the Script is read in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum ReadingFont {
    /// Atkinson Hyperlegible, bundled: made for telling letters apart at a glance.
    #[default]
    Hyperlegible,
    /// The system's own sans serif: San Francisco on macOS, Segoe UI on Windows.
    System,
    /// The system's serif: New York on macOS, Georgia on Windows.
    Serif,
}

impl ReadingFont {
    pub const ALL: [Self; 3] = [Self::Hyperlegible, Self::System, Self::Serif];

    pub fn label(self) -> &'static str {
        match self {
            Self::Hyperlegible => "Atkinson Hyperlegible",
            Self::System if cfg!(target_os = "windows") => "Segoe UI",
            Self::System => "San Francisco",
            Self::Serif if cfg!(target_os = "windows") => "Georgia",
            Self::Serif => "New York",
        }
    }

    /// The name used in the settings file.
    pub fn key_name(self) -> &'static str {
        match self {
            Self::Hyperlegible => "hyperlegible",
            Self::System => "system",
            Self::Serif => "serif",
        }
    }

    /// The font a settings-file name stands for; unknown names get the default.
    pub fn from_key(name: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|font| font.key_name() == name)
            .unwrap_or_default()
    }
}

/// Everything about how the Prompter window looks and sits on screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Appearance {
    pub font: ReadingFont,
    pub font_size: FontSize,
    pub text_color: Rgb,
    pub background_color: Rgb,
    /// 0.0 is a solid background, 1.0 fully see-through. Only the background fades.
    pub transparency: f32,
    pub always_on_top: bool,
    pub mirror: bool,
    /// The window ignores the mouse. Never restored as on at launch.
    pub click_through: bool,
    pub placement: Placement,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            font: ReadingFont::default(),
            font_size: FontSize::DEFAULT,
            text_color: Rgb::WHITE,
            background_color: Rgb::BLACK,
            transparency: 0.4,
            always_on_top: true,
            mirror: false,
            click_through: false,
            placement: Placement::TopCenter,
        }
    }
}

impl Appearance {
    /// Background colour with Transparency applied as alpha (unmultiplied RGBA).
    pub fn background_rgba(&self) -> [u8; 4] {
        let Rgb(r, g, b) = self.background_color;
        let opacity = 1.0 - self.transparency.clamp(0.0, 1.0);
        [r, g, b, (opacity * 255.0).round() as u8]
    }

    /// Text colour as RGBA. Always fully opaque, whatever the Transparency.
    pub fn text_rgba(&self) -> [u8; 4] {
        let Rgb(r, g, b) = self.text_color;
        [r, g, b, 255]
    }

    pub fn set_transparency(&mut self, transparency: f32) {
        self.transparency = if transparency.is_finite() {
            transparency.clamp(0.0, 1.0)
        } else {
            0.0
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_size_is_clamped_and_steps() {
        assert_eq!(FontSize::new(4.0).points(), 16.0);
        assert_eq!(FontSize::new(500.0).points(), 120.0);
        assert_eq!(FontSize::new(f32::NAN), FontSize::DEFAULT);
        assert_eq!(FontSize::DEFAULT.larger().points(), 44.0);
        assert_eq!(FontSize::DEFAULT.smaller().points(), 36.0);
        assert_eq!(FontSize::new(118.0).larger().points(), 120.0);
        assert_eq!(FontSize::new(17.0).smaller().points(), 16.0);
    }

    #[test]
    fn transparency_fades_only_the_background() {
        let mut appearance = Appearance {
            text_color: Rgb(250, 240, 10),
            background_color: Rgb(10, 20, 30),
            ..Appearance::default()
        };
        appearance.set_transparency(1.0);
        assert_eq!(appearance.background_rgba(), [10, 20, 30, 0]);
        assert_eq!(appearance.text_rgba(), [250, 240, 10, 255]);

        appearance.set_transparency(0.0);
        assert_eq!(appearance.background_rgba()[3], 255);
        assert_eq!(appearance.text_rgba()[3], 255);
    }

    #[test]
    fn transparency_is_clamped() {
        let mut appearance = Appearance::default();
        appearance.set_transparency(3.0);
        assert_eq!(appearance.transparency, 1.0);
        appearance.set_transparency(-1.0);
        assert_eq!(appearance.transparency, 0.0);
        appearance.set_transparency(f32::NAN);
        assert_eq!(appearance.transparency, 0.0);
    }

    #[test]
    fn defaults_match_the_spec() {
        let appearance = Appearance::default();
        assert!(appearance.always_on_top);
        assert!(!appearance.mirror);
        assert!(!appearance.click_through);
        assert_eq!(appearance.placement, Placement::TopCenter);
        assert_eq!(appearance.font_size.points(), 40.0);
    }
}
