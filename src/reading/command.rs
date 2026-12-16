//! Commands that change a Reading, whatever input they came from.

use super::{Anchors, Jump, Reading};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    TogglePlay,
    /// Move the text by `delta` pixels (positive goes further into the Script),
    /// pausing auto-scroll first when `pause` is set.
    ScrollBy {
        delta: f32,
        pause: bool,
    },
    Faster,
    Slower,
    Jump(Jump),
}

impl Reading {
    /// Carries out `command` against a Script laid out with `anchors` and `end_offset`.
    pub fn apply(&mut self, command: Command, anchors: &Anchors, end_offset: f32) {
        match command {
            Command::TogglePlay => self.toggle_play(),
            Command::ScrollBy { delta, pause } => self.scroll_by(delta, pause, end_offset),
            Command::Faster => self.faster(),
            Command::Slower => self.slower(),
            Command::Jump(jump) => self.jump(jump, anchors, end_offset),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading::{Phase, SpeedLevel};

    #[test]
    fn commands_reach_the_reading() {
        let anchors = Anchors::new(vec![0.0, 100.0], vec![0.0, 300.0]);
        let mut reading = Reading::new(SpeedLevel::DEFAULT, false);

        reading.apply(Command::Faster, &anchors, 1000.0);
        assert_eq!(reading.speed(), SpeedLevel::DEFAULT.faster());
        reading.apply(Command::Slower, &anchors, 1000.0);
        assert_eq!(reading.speed(), SpeedLevel::DEFAULT);

        reading.apply(Command::Jump(Jump::NextSection), &anchors, 1000.0);
        assert_eq!(reading.offset(), 300.0);

        reading.apply(Command::TogglePlay, &anchors, 1000.0);
        assert_eq!(reading.phase(), Phase::Playing);

        let back = Command::ScrollBy {
            delta: -50.0,
            pause: true,
        };
        reading.apply(back, &anchors, 1000.0);
        assert_eq!(reading.offset(), 250.0);
        assert_eq!(reading.phase(), Phase::Paused);
    }
}
