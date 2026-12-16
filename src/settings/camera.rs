//! "Under the camera": a narrow Prompter docked just below the webcam, so the eyes stay
//! close to the lens while reading.

use super::{Point, Size};

/// Share of the camera screen's width the strip takes.
pub const WIDTH_FRACTION: f32 = 0.4;
/// Share of the camera screen's height the strip takes.
pub const HEIGHT_FRACTION: f32 = 0.25;
/// The strip never gets smaller than the Prompter's own minimum size.
pub const MIN_WIDTH: f32 = 480.0;
pub const MIN_HEIGHT: f32 = 220.0;

/// One display, in the desktop's coordinates: points, top-left origin, the main display's
/// corner at (0, 0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    pub origin: Point,
    pub size: Size,
    /// What the menu bar, or the notch, covers along the top.
    pub top_inset: f32,
    /// The laptop's own display, the one with the camera in its bezel.
    pub built_in: bool,
}

/// Where the Prompter goes and how big it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Strip {
    pub at: Point,
    pub size: Size,
}

/// The display with the camera: the built-in one, or else the main display, which is
/// listed first and is where an external webcam usually sits.
pub fn camera_screen(screens: &[Screen]) -> Option<&Screen> {
    screens
        .iter()
        .find(|screen| screen.built_in)
        .or_else(|| screens.first())
}

/// The strip on `screen`: centred, right under the menu bar or notch.
pub fn strip(screen: &Screen) -> Strip {
    let usable_height = (screen.size.height - screen.top_inset).max(0.0);
    let width = (screen.size.width * WIDTH_FRACTION)
        .max(MIN_WIDTH)
        .min(screen.size.width);
    let height = (screen.size.height * HEIGHT_FRACTION)
        .max(MIN_HEIGHT)
        .min(usable_height);
    Strip {
        at: Point {
            x: screen.origin.x + (screen.size.width - width) / 2.0,
            y: screen.origin.y + screen.top_inset,
        },
        size: Size { width, height },
    }
}

/// The strip on the camera's display, if any display is known.
pub fn camera_strip(screens: &[Screen]) -> Option<Strip> {
    camera_screen(screens).map(strip)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(x: f32, y: f32, w: f32, h: f32, inset: f32, built_in: bool) -> Screen {
        Screen {
            origin: Point { x, y },
            size: Size {
                width: w,
                height: h,
            },
            top_inset: inset,
            built_in,
        }
    }

    fn parts(strip: Strip) -> (f32, f32, f32, f32) {
        (strip.at.x, strip.at.y, strip.size.width, strip.size.height)
    }

    #[test]
    fn a_plain_display_gets_a_centred_strip_under_the_menu_bar() {
        let s = strip(&screen(0.0, 0.0, 1440.0, 900.0, 24.0, true));
        assert_eq!(parts(s), (432.0, 24.0, 576.0, 225.0));
    }

    #[test]
    fn a_notched_display_starts_the_strip_below_the_notch() {
        let s = strip(&screen(0.0, 0.0, 1512.0, 982.0, 38.0, true));
        assert_eq!(s.at.y, 38.0);
        assert!((s.size.width - 604.8).abs() < 0.01);
        assert!(
            (s.at.x + s.size.width / 2.0 - 756.0).abs() < 0.01,
            "centred"
        );
    }

    #[test]
    fn a_small_display_keeps_the_minimum_size() {
        let s = strip(&screen(0.0, 0.0, 1024.0, 640.0, 24.0, true));
        assert_eq!((s.size.width, s.size.height), (MIN_WIDTH, MIN_HEIGHT));
        assert_eq!(s.at.x, 272.0);
    }

    #[test]
    fn the_strip_never_runs_past_a_tiny_display() {
        let s = strip(&screen(0.0, 0.0, 400.0, 200.0, 24.0, true));
        assert_eq!((s.size.width, s.size.height), (400.0, 176.0));
        assert_eq!(s.at, Point { x: 0.0, y: 24.0 });
    }

    #[test]
    fn with_an_external_main_display_the_laptop_screen_has_the_camera() {
        let screens = [
            screen(0.0, 0.0, 2560.0, 1440.0, 25.0, false),
            screen(-1512.0, 400.0, 1512.0, 982.0, 38.0, true),
        ];
        let s = camera_strip(&screens).expect("a strip");
        assert_eq!(s.at.y, 438.0);
        assert!((s.at.x - (-1512.0 + (1512.0 - 604.8) / 2.0)).abs() < 0.01);
    }

    #[test]
    fn with_the_lid_closed_the_main_display_is_used() {
        let screens = [
            screen(0.0, 0.0, 2560.0, 1440.0, 25.0, false),
            screen(2560.0, 0.0, 1920.0, 1080.0, 25.0, false),
        ];
        assert_eq!(camera_screen(&screens), Some(&screens[0]));
        assert_eq!(camera_strip(&screens).expect("a strip").at.x, 768.0);
    }

    #[test]
    fn no_known_display_means_no_strip() {
        assert_eq!(camera_strip(&[]), None);
    }
}
