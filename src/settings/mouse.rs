//! What the mouse does over the Prompter window, and how each mouse gesture becomes
//! Reading commands.

use crate::reading::{Command, Jump};

/// What the wheel does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WheelAction {
    /// Pause auto-scroll and move the text. Play resumes from there.
    #[default]
    PauseAndScroll,
    /// Move the text without stopping auto-scroll.
    ScrollAndKeepPlaying,
    /// Wheel up is faster, wheel down slower.
    ChangeSpeed,
}

/// What a single click on the Prompter does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ClickAction {
    #[default]
    PlayPause,
    Nothing,
}

/// What a double click on the Prompter does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DoubleClickAction {
    #[default]
    Nothing,
    NextSection,
}

/// The presenter's choice for each mouse gesture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MouseActions {
    pub wheel: WheelAction,
    pub click: ClickAction,
    pub double_click: DoubleClickAction,
}

/// A mouse gesture over the Prompter's text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MouseInput {
    /// `pixels` is how far the content moved this frame (positive means down, as on a
    /// touch screen). `notches` counts whole wheel steps, for speed changes.
    Wheel {
        pixels: f32,
        notches: i32,
    },
    Click,
    DoubleClick,
}

impl WheelAction {
    pub const ALL: [Self; 3] = [
        Self::PauseAndScroll,
        Self::ScrollAndKeepPlaying,
        Self::ChangeSpeed,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::PauseAndScroll => "Pause and scroll",
            Self::ScrollAndKeepPlaying => "Scroll, keep playing",
            Self::ChangeSpeed => "Change speed",
        }
    }
}

impl ClickAction {
    pub const ALL: [Self; 2] = [Self::PlayPause, Self::Nothing];

    pub fn label(self) -> &'static str {
        match self {
            Self::PlayPause => "Play / pause",
            Self::Nothing => "Nothing",
        }
    }
}

impl DoubleClickAction {
    pub const ALL: [Self; 2] = [Self::Nothing, Self::NextSection];

    pub fn label(self) -> &'static str {
        match self {
            Self::Nothing => "Nothing",
            Self::NextSection => "Next Section",
        }
    }
}

impl MouseActions {
    /// The Reading commands a gesture stands for under these choices.
    pub fn commands(self, input: MouseInput) -> Vec<Command> {
        match input {
            MouseInput::Wheel { pixels, notches } => self.wheel_commands(pixels, notches),
            MouseInput::Click => match self.click {
                ClickAction::PlayPause => vec![Command::TogglePlay],
                ClickAction::Nothing => vec![],
            },
            MouseInput::DoubleClick => match self.double_click {
                DoubleClickAction::NextSection => vec![Command::Jump(Jump::NextSection)],
                DoubleClickAction::Nothing => vec![],
            },
        }
    }

    fn wheel_commands(self, pixels: f32, notches: i32) -> Vec<Command> {
        // Content moving down means going back up the Script.
        let delta = -pixels;
        match self.wheel {
            WheelAction::PauseAndScroll if delta != 0.0 => {
                vec![Command::ScrollBy { delta, pause: true }]
            }
            WheelAction::ScrollAndKeepPlaying if delta != 0.0 => {
                vec![Command::ScrollBy {
                    delta,
                    pause: false,
                }]
            }
            WheelAction::ChangeSpeed => {
                let step = if notches > 0 {
                    Command::Faster
                } else {
                    Command::Slower
                };
                vec![step; notches.unsigned_abs() as usize]
            }
            _ => vec![],
        }
    }
}

/// Turns smooth wheel movement into whole steps, so one flick of the wheel changes the
/// speed by one level rather than once per frame.
#[derive(Debug, Clone, Copy, Default)]
pub struct WheelNotches {
    pending: f32,
}

impl WheelNotches {
    /// Scroll distance that counts as one step.
    pub const STEP: f32 = 50.0;

    /// Adds `pixels` of movement and returns the whole steps completed (signed).
    pub fn add(&mut self, pixels: f32) -> i32 {
        if !pixels.is_finite() {
            return 0;
        }
        self.pending += pixels;
        let steps = (self.pending / Self::STEP).trunc();
        self.pending -= steps * Self::STEP;
        steps as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_wheel(wheel: WheelAction) -> MouseActions {
        MouseActions {
            wheel,
            ..MouseActions::default()
        }
    }

    const WHEEL_DOWN: MouseInput = MouseInput::Wheel {
        pixels: -30.0,
        notches: -1,
    };

    #[test]
    fn defaults_match_the_spec() {
        let actions = MouseActions::default();
        assert_eq!(actions.wheel, WheelAction::PauseAndScroll);
        assert_eq!(actions.click, ClickAction::PlayPause);
        assert_eq!(actions.double_click, DoubleClickAction::Nothing);
    }

    #[test]
    fn pause_and_scroll_moves_forward_on_wheel_down_and_pauses() {
        assert_eq!(
            with_wheel(WheelAction::PauseAndScroll).commands(WHEEL_DOWN),
            [Command::ScrollBy {
                delta: 30.0,
                pause: true
            }]
        );
    }

    #[test]
    fn scroll_and_keep_playing_does_not_pause() {
        let up = MouseInput::Wheel {
            pixels: 12.0,
            notches: 0,
        };
        assert_eq!(
            with_wheel(WheelAction::ScrollAndKeepPlaying).commands(up),
            [Command::ScrollBy {
                delta: -12.0,
                pause: false
            }]
        );
    }

    #[test]
    fn change_speed_steps_once_per_notch() {
        let actions = with_wheel(WheelAction::ChangeSpeed);
        let up_two = MouseInput::Wheel {
            pixels: 100.0,
            notches: 2,
        };
        assert_eq!(actions.commands(up_two), [Command::Faster, Command::Faster]);
        assert_eq!(actions.commands(WHEEL_DOWN), [Command::Slower]);
        let partial = MouseInput::Wheel {
            pixels: 10.0,
            notches: 0,
        };
        assert!(actions.commands(partial).is_empty());
    }

    #[test]
    fn a_wheel_event_that_moves_nothing_does_nothing() {
        let still = MouseInput::Wheel {
            pixels: 0.0,
            notches: 0,
        };
        assert!(MouseActions::default().commands(still).is_empty());
    }

    #[test]
    fn click_plays_and_pauses_or_does_nothing() {
        let mut actions = MouseActions::default();
        assert_eq!(actions.commands(MouseInput::Click), [Command::TogglePlay]);
        actions.click = ClickAction::Nothing;
        assert!(actions.commands(MouseInput::Click).is_empty());
    }

    #[test]
    fn double_click_does_nothing_or_jumps_to_the_next_section() {
        let mut actions = MouseActions::default();
        assert!(actions.commands(MouseInput::DoubleClick).is_empty());
        actions.double_click = DoubleClickAction::NextSection;
        assert_eq!(
            actions.commands(MouseInput::DoubleClick),
            [Command::Jump(Jump::NextSection)]
        );
    }

    #[test]
    fn notches_accumulate_across_frames_in_both_directions() {
        let mut notches = WheelNotches::default();
        assert_eq!(notches.add(30.0), 0);
        assert_eq!(notches.add(30.0), 1);
        assert_eq!(notches.add(95.0), 2);
        assert_eq!(notches.add(-20.0), 0);
        assert_eq!(notches.add(-60.0), -1);
        assert_eq!(notches.add(f32::NAN), 0);
    }
}
