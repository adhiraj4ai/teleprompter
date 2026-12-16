//! Rules for the window's chrome (title bar, control bar and pop-ups), kept free of egui
//! so they can be tested: when the controls fade and which control groups fit.

/// While a Reading plays, the controls fade this long after the presenter last moved
/// the mouse or pressed a key.
pub const FADE_AFTER_SECS: f64 = 2.0;

/// Which pop-up windows are open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Popups {
    /// The Script editor pop-up window.
    pub script: bool,
    /// The Settings pop-up window.
    pub settings: bool,
}

impl Popups {
    pub fn any_open(self) -> bool {
        self.script || self.settings
    }
}

/// Decides whether the title bar and control bar are showing.
///
/// They always show while the Script isn't moving or a pop-up is open. During a Reading
/// they fade once the presenter has left the mouse and keyboard alone for a moment, so
/// the whole window is the Script, like a video player going full-screen.
#[derive(Debug, Clone, Copy, Default)]
pub struct ChromeFade {
    last_activity: f64,
}

impl ChromeFade {
    /// The presenter moved the mouse over the window, clicked or typed at `now` (seconds).
    pub fn note_activity(&mut self, now: f64) {
        self.last_activity = now;
    }

    pub fn visible(&self, now: f64, playing: bool, popups: Popups) -> bool {
        !playing || popups.any_open() || now - self.last_activity < FADE_AFTER_SECS
    }

    /// Seconds until the controls fade, if they are waiting to, so the UI can wake then.
    pub fn fades_in(&self, now: f64, playing: bool, popups: Popups) -> Option<f64> {
        let left = FADE_AFTER_SECS - (now - self.last_activity);
        (playing && !popups.any_open() && left > 0.0).then_some(left)
    }
}

/// Which optional groups of the control bar fit at a given width. Play, Section jumps,
/// speed and the scrub bar always show; the rest drops out as the window narrows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlGroups {
    /// Back / forward a paragraph.
    pub paragraphs: bool,
    /// Transparency and font size.
    pub look: bool,
    /// The "Speed 5" readout beside the speed slider.
    pub speed_label: bool,
}

impl ControlGroups {
    pub fn for_width(width: f32) -> Self {
        Self {
            paragraphs: width >= 600.0,
            look: width >= 900.0,
            speed_label: width >= 700.0,
        }
    }
}

/// The three parts of the control bar's lower row, as x ranges: speed on the left, the
/// play controls in the middle and the look controls on the right.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowZones {
    pub left: (f32, f32),
    pub centre: (f32, f32),
    pub right: (f32, f32),
}

/// Splits the row from `left` to `right` so a block `centre_width` wide sits exactly in
/// the middle, with `gap` kept clear on each side of it. When the row is narrower than
/// the block, the block starts at the left edge and the side zones are empty.
pub fn row_zones(left: f32, right: f32, centre_width: f32, gap: f32) -> RowZones {
    let start = ((left + right - centre_width) / 2.0).max(left);
    let end = start + centre_width;
    let right_start = (end + gap).min(right);
    RowZones {
        left: (left, (start - gap).max(left)),
        centre: (start, end),
        right: (right_start, right),
    }
}

/// Keeps the current topic in view in the topics list: reports a topic to scroll to
/// only when the Reading moves into a different one, so the presenter can still
/// scroll the list by hand in between.
#[derive(Debug, Clone, Copy, Default)]
pub struct TopicFollower {
    last: Option<usize>,
}

impl TopicFollower {
    pub fn update(&mut self, current: Option<usize>) -> Option<usize> {
        if current == self.last {
            return None;
        }
        self.last = current;
        current
    }
}

/// Where a topic sits relative to the Reading line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TopicState {
    /// Already read.
    Done,
    /// The Reading line is in it; the fraction (0.0 to 1.0) says how far through.
    Current(f32),
    Ahead,
}

/// The state of topic `index`, given where each topic starts, where the Script ends and
/// where the Reading line is (all as scroll offsets).
pub fn topic_state(starts: &[f32], end_offset: f32, offset: f32, index: usize) -> TopicState {
    let Some(&start) = starts.get(index) else {
        return TopicState::Ahead;
    };
    let current = starts.iter().rposition(|&s| s <= offset + 1.0);
    match current {
        Some(c) if c > index => TopicState::Done,
        Some(c) if c == index => {
            let stop = starts.get(index + 1).copied().unwrap_or(end_offset);
            let length = stop - start;
            let fraction = if length > 0.0 {
                ((offset - start) / length).clamp(0.0, 1.0)
            } else {
                1.0
            };
            TopicState::Current(fraction)
        }
        _ => TopicState::Ahead,
    }
}

/// Seconds as "m:ss", or "h:mm:ss" past an hour.
pub fn format_duration(seconds: f32) -> String {
    let total = seconds.max(0.0).round() as u64;
    let (h, m, s) = (total / 3600, (total / 60) % 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Popups = Popups {
        script: false,
        settings: false,
    };
    const SCRIPT: Popups = Popups {
        script: true,
        settings: false,
    };

    #[test]
    fn controls_stay_while_not_playing() {
        let fade = ChromeFade::default();
        assert!(fade.visible(100.0, false, NONE));
        assert_eq!(fade.fades_in(100.0, false, NONE), None);
    }

    #[test]
    fn controls_fade_a_while_after_the_last_activity_during_a_reading() {
        let mut fade = ChromeFade::default();
        fade.note_activity(10.0);
        assert!(fade.visible(11.0, true, NONE));
        assert_eq!(fade.fades_in(11.5, true, NONE), Some(0.5));
        assert!(!fade.visible(12.5, true, NONE));
        assert_eq!(fade.fades_in(12.5, true, NONE), None);
    }

    #[test]
    fn an_open_popup_keeps_the_controls() {
        let fade = ChromeFade::default();
        assert!(fade.visible(100.0, true, SCRIPT));
        assert_eq!(fade.fades_in(100.0, true, SCRIPT), None);
    }

    #[test]
    fn narrow_windows_drop_the_optional_controls_first() {
        let narrow = ControlGroups::for_width(500.0);
        assert!(!narrow.paragraphs && !narrow.look && !narrow.speed_label);
        let middle = ControlGroups::for_width(750.0);
        assert!(middle.paragraphs && middle.speed_label && !middle.look);
        let wide = ControlGroups::for_width(960.0);
        assert!(wide.paragraphs && wide.speed_label && wide.look);
    }

    #[test]
    fn durations_read_like_a_media_player() {
        assert_eq!(format_duration(0.0), "0:00");
        assert_eq!(format_duration(65.4), "1:05");
        assert_eq!(format_duration(3725.0), "1:02:05");
        assert_eq!(format_duration(-3.0), "0:00");
    }

    #[test]
    fn the_follower_reports_a_topic_only_when_it_changes() {
        let mut follower = TopicFollower::default();
        assert_eq!(follower.update(None), None);
        assert_eq!(follower.update(Some(0)), Some(0));
        assert_eq!(follower.update(Some(0)), None);
        assert_eq!(follower.update(Some(2)), Some(2));
        assert_eq!(follower.update(None), None);
        assert_eq!(follower.update(Some(2)), Some(2));
    }

    #[test]
    fn topics_are_done_current_or_ahead_with_progress_through_the_current_one() {
        let starts = [100.0, 300.0];
        assert_eq!(topic_state(&starts, 600.0, 0.0, 0), TopicState::Ahead);
        assert_eq!(
            topic_state(&starts, 600.0, 200.0, 0),
            TopicState::Current(0.5)
        );
        assert_eq!(topic_state(&starts, 600.0, 200.0, 1), TopicState::Ahead);
        assert_eq!(topic_state(&starts, 600.0, 450.0, 0), TopicState::Done);
        // The last topic runs to the end of the Script.
        assert_eq!(
            topic_state(&starts, 600.0, 450.0, 1),
            TopicState::Current(0.5)
        );
        assert_eq!(topic_state(&starts, 600.0, 450.0, 5), TopicState::Ahead);
    }

    #[test]
    fn the_play_controls_sit_in_the_exact_middle() {
        let zones = row_zones(0.0, 1000.0, 200.0, 10.0);
        assert_eq!(zones.centre, (400.0, 600.0));
        assert_eq!(zones.left, (0.0, 390.0));
        assert_eq!(zones.right, (610.0, 1000.0));

        // Offset rows centre on their own middle.
        let zones = row_zones(100.0, 500.0, 100.0, 0.0);
        assert_eq!(zones.centre, (250.0, 350.0));
    }

    #[test]
    fn a_row_too_narrow_for_the_play_controls_starts_them_at_the_left() {
        let zones = row_zones(0.0, 100.0, 150.0, 10.0);
        assert_eq!(zones.centre, (0.0, 150.0));
        assert_eq!(zones.left, (0.0, 0.0));
        assert_eq!(zones.right.0, zones.right.1);
    }
}
