//! The presenter's settings: plain data with no egui or file-system dependency.

mod appearance;
mod placement;

pub use appearance::{Appearance, FontSize, Rgb};
pub use placement::{Placement, Point, Size};
