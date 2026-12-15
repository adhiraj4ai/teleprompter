//! A Reading: one pass through a Script, with Countdown, auto-scroll and Scroll speed.
//!
//! Pure logic with no egui dependency. The UI feeds it time and layout facts
//! (`tick`), and draws whatever it reports.

mod easing;
mod jump;
mod speed;
mod state;

pub use easing::Eased;
pub use jump::{Anchors, Jump};
pub use speed::SpeedLevel;
pub use state::{COUNTDOWN_SECONDS, Phase, Reading};
