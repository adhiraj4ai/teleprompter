//! A Reading: one pass through a Script, with Countdown, auto-scroll at the Scroll speed
//! or following the presenter's voice.
//!
//! Pure logic with no egui dependency. The UI feeds it time and layout facts
//! (`tick`), and draws whatever it reports.

mod command;
mod easing;
mod jump;
pub mod pace;
mod speed;
mod state;

pub use command::Command;
pub use easing::Eased;
pub use jump::{Anchors, Jump};
pub use speed::SpeedLevel;
pub use state::{COUNTDOWN_SECONDS, Drive, Phase, Reading};
