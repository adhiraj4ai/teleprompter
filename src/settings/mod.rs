//! The presenter's settings and remembered state: plain data with no egui or file-system
//! dependency. Loading and saving live in [`crate::persist`].

mod appearance;
pub mod camera;
pub mod clicker;
mod mouse;
mod placement;
mod recent;
mod state;

pub use appearance::{Appearance, FontSize, ReadingFont, Rgb};
pub use mouse::{
    ClickAction, DoubleClickAction, MouseActions, MouseInput, WheelAction, WheelNotches,
};
pub use placement::{Placement, Point, Size};
pub use recent::RecentScripts;
pub use state::{AppState, WindowFrame, WindowLayout};

use std::path::PathBuf;

use crate::hotkeys::Bindings;
use crate::reading::SpeedLevel;

/// Everything kept in the settings file.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub appearance: Appearance,
    pub speed: SpeedLevel,
    /// Count 3-2-1 before scrolling starts.
    pub countdown: bool,
    /// Pause the Reading when the presenter clicks into another app.
    pub pause_on_blur: bool,
    /// Carry on when the presenter comes back, after a pause from clicking outside.
    pub resume_on_focus: bool,
    /// How long the talk should take, in seconds. `None`: no target.
    pub target_seconds: Option<u32>,
    /// Save the Script by itself a moment after typing stops.
    pub autosave: bool,
    /// Keep the app's windows out of screen shares and recordings.
    pub hide_from_shares: bool,
    /// The Whisper model file Voice follow recognises speech with, once chosen.
    pub voice_model: Option<PathBuf>,
    pub mouse: MouseActions,
    /// Global hotkeys.
    pub hotkeys: Bindings,
    /// Presentation clicker keys, used while the app is in front.
    pub clicker: clicker::Clicker,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            appearance: Appearance::default(),
            speed: SpeedLevel::default(),
            countdown: true,
            pause_on_blur: true,
            resume_on_focus: true,
            target_seconds: None,
            autosave: true,
            hide_from_shares: true,
            voice_model: None,
            mouse: MouseActions::default(),
            hotkeys: Bindings::default(),
            clicker: clicker::Clicker::default(),
        }
    }
}

impl Settings {
    /// Settings as they should start a session: click-through is never restored as on,
    /// so the Prompter can always be reached with the mouse after launch.
    pub fn for_launch(mut self) -> Self {
        self.appearance.click_through = false;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_through_is_never_restored_as_on() {
        let mut saved = Settings::default();
        saved.appearance.click_through = true;
        saved.appearance.mirror = true;

        let launched = saved.for_launch();

        assert!(!launched.appearance.click_through);
        assert!(launched.appearance.mirror, "other settings are kept");
    }
}
