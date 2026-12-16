//! Where the Prompter window sits on screen.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

/// A preset spot, or wherever the presenter dragged the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Placement {
    /// Docked under the webcam. The default.
    TopCenter,
    TopLeft,
    TopRight,
    Center,
    BottomCenter,
    /// A narrow strip right under the webcam, sized to the camera's display.
    UnderCamera,
    /// Dragged by hand: the window's top-left corner.
    Custom(Point),
}

/// Gap kept between a preset window and the screen edge.
const EDGE_MARGIN: f32 = 24.0;

/// How much of the window, in each direction, must overlap the monitor to count as on screen.
const MIN_VISIBLE: f32 = 48.0;

impl Placement {
    pub const PRESETS: [Placement; 6] = [
        Placement::TopCenter,
        Placement::TopLeft,
        Placement::TopRight,
        Placement::Center,
        Placement::BottomCenter,
        Placement::UnderCamera,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Placement::TopCenter => "Top centre",
            Placement::TopLeft => "Top left",
            Placement::TopRight => "Top right",
            Placement::Center => "Centre",
            Placement::BottomCenter => "Bottom centre",
            Placement::UnderCamera => "Under the camera",
            Placement::Custom(_) => "Custom",
        }
    }

    /// The window's top-left corner on a monitor of `monitor` size.
    /// The window is kept fully on screen where it fits.
    pub fn position(self, monitor: Size, window: Size) -> Point {
        let center_x = (monitor.width - window.width) / 2.0;
        let right_x = monitor.width - window.width - EDGE_MARGIN;
        let center_y = (monitor.height - window.height) / 2.0;
        let bottom_y = monitor.height - window.height - EDGE_MARGIN;
        let raw = match self {
            // Under the camera is placed from the display list; without one it falls
            // back to the top centre.
            Placement::TopCenter | Placement::UnderCamera => Point {
                x: center_x,
                y: 0.0,
            },
            Placement::TopLeft => Point {
                x: EDGE_MARGIN,
                y: 0.0,
            },
            Placement::TopRight => Point { x: right_x, y: 0.0 },
            Placement::Center => Point {
                x: center_x,
                y: center_y,
            },
            Placement::BottomCenter => Point {
                x: center_x,
                y: bottom_y,
            },
            Placement::Custom(point) => point,
        };
        Point {
            x: raw.x.clamp(0.0, (monitor.width - window.width).max(0.0)),
            y: raw.y.clamp(0.0, (monitor.height - window.height).max(0.0)),
        }
    }

    /// How far down the Prompter the Reading line sits. Under the camera it's near the
    /// top, so the eyes stay close to the lens.
    pub fn reading_line_fraction(self) -> f32 {
        match self {
            Placement::UnderCamera => 0.2,
            _ => 0.4,
        }
    }

    /// This placement, or top-centre when a saved custom spot would leave the window
    /// (almost) entirely off the monitor, for example after a display was unplugged.
    pub fn on_screen_or_default(self, monitor: Size, window: Size) -> Placement {
        match self {
            Placement::Custom(point) if !overlaps(point, window, monitor) => Placement::TopCenter,
            other => other,
        }
    }
}

fn overlaps(at: Point, window: Size, monitor: Size) -> bool {
    let visible_x = (at.x + window.width).min(monitor.width) - at.x.max(0.0);
    let visible_y = (at.y + window.height).min(monitor.height) - at.y.max(0.0);
    let needed_x = MIN_VISIBLE.min(window.width);
    let needed_y = MIN_VISIBLE.min(window.height);
    visible_x >= needed_x && visible_y >= needed_y
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: Size = Size {
        width: 1440.0,
        height: 900.0,
    };
    const WINDOW: Size = Size {
        width: 800.0,
        height: 300.0,
    };

    fn at(placement: Placement) -> (f32, f32) {
        let p = placement.position(MONITOR, WINDOW);
        (p.x, p.y)
    }

    #[test]
    fn presets_land_where_named() {
        assert_eq!(at(Placement::TopCenter), (320.0, 0.0));
        assert_eq!(at(Placement::TopLeft), (24.0, 0.0));
        assert_eq!(at(Placement::TopRight), (616.0, 0.0));
        assert_eq!(at(Placement::Center), (320.0, 300.0));
        assert_eq!(at(Placement::BottomCenter), (320.0, 576.0));
    }

    #[test]
    fn custom_positions_are_kept_on_screen() {
        assert_eq!(
            at(Placement::Custom(Point { x: 100.0, y: 50.0 })),
            (100.0, 50.0)
        );
        assert_eq!(
            at(Placement::Custom(Point {
                x: 5000.0,
                y: -40.0
            })),
            (640.0, 0.0)
        );
    }

    #[test]
    fn a_window_bigger_than_the_monitor_sits_at_the_origin() {
        let huge = Size {
            width: 2000.0,
            height: 1200.0,
        };
        let p = Placement::Center.position(MONITOR, huge);
        assert_eq!((p.x, p.y), (0.0, 0.0));
    }

    #[test]
    fn a_custom_spot_mostly_on_screen_is_kept() {
        let spot = Placement::Custom(Point {
            x: 1400.0,
            y: 100.0,
        });
        // Only 40 px would show horizontally: not enough.
        assert_eq!(
            spot.on_screen_or_default(MONITOR, WINDOW),
            Placement::TopCenter
        );
        let spot = Placement::Custom(Point {
            x: 1300.0,
            y: -200.0,
        });
        assert_eq!(spot.on_screen_or_default(MONITOR, WINDOW), spot);
    }

    #[test]
    fn a_custom_spot_off_every_edge_resets_to_top_centre() {
        for (x, y) in [(-900.0, 0.0), (3000.0, 0.0), (0.0, -400.0), (0.0, 2000.0)] {
            let spot = Placement::Custom(Point { x, y });
            assert_eq!(
                spot.on_screen_or_default(MONITOR, WINDOW),
                Placement::TopCenter,
                "({x}, {y})"
            );
        }
    }

    #[test]
    fn presets_are_always_on_screen() {
        for preset in Placement::PRESETS {
            assert_eq!(preset.on_screen_or_default(MONITOR, WINDOW), preset);
        }
    }

    #[test]
    fn under_the_camera_reads_near_the_top() {
        assert!(Placement::UnderCamera.reading_line_fraction() < 0.25);
        assert_eq!(Placement::TopCenter.reading_line_fraction(), 0.4);
        assert_eq!(at(Placement::UnderCamera), at(Placement::TopCenter));
    }
}
