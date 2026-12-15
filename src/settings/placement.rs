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
    /// Dragged by hand: the window's top-left corner.
    Custom(Point),
}

/// Gap kept between a preset window and the screen edge.
const EDGE_MARGIN: f32 = 24.0;

impl Placement {
    pub const PRESETS: [Placement; 5] = [
        Placement::TopCenter,
        Placement::TopLeft,
        Placement::TopRight,
        Placement::Center,
        Placement::BottomCenter,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Placement::TopCenter => "Top centre",
            Placement::TopLeft => "Top left",
            Placement::TopRight => "Top right",
            Placement::Center => "Centre",
            Placement::BottomCenter => "Bottom centre",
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
            Placement::TopCenter => Point {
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
}
