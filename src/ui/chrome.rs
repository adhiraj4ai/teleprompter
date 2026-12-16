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

/// Which optional controls the bar shows. Play, topic jumps, speed and the scrub bar
/// always show; the rest drops out when the window is too narrow for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlGroups {
    /// Back / forward a paragraph, in the centre group.
    pub paragraphs: bool,
    /// Transparency and font size, in the right group.
    pub look: bool,
    /// The "Speed 5" readout, in the left group.
    pub speed_label: bool,
}

impl ControlGroups {
    pub const ALL: Self = Self {
        paragraphs: true,
        look: true,
        speed_label: true,
    };
}

/// How wide each part of the lower row is for some choice of [`ControlGroups`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroupWidths {
    pub left: f32,
    pub centre: f32,
    pub right: f32,
    /// How far into the centre group its focal point (the Play button's middle) sits.
    /// That point, not the group's middle, goes at the middle of the row.
    pub anchor: f32,
}

/// Picks the controls that fit a row `row_width` wide with the centre group exactly in
/// the middle and `gap` kept clear beside it. Optional controls drop in this order until
/// both side groups fit beside the centre: look, then the speed readout, then the
/// paragraph steps (which narrows the centre itself).
pub fn fit_groups(
    row_width: f32,
    gap: f32,
    widths: impl Fn(ControlGroups) -> GroupWidths,
) -> ControlGroups {
    let drops: [fn(&mut ControlGroups); 3] = [
        |g| g.look = false,
        |g| g.speed_label = false,
        |g| g.paragraphs = false,
    ];
    let mut groups = ControlGroups::ALL;
    for drop in drops {
        if fits(row_width, gap, widths(groups)) {
            return groups;
        }
        drop(&mut groups);
    }
    groups
}

fn fits(row_width: f32, gap: f32, widths: GroupWidths) -> bool {
    let zones = row_zones(0.0, row_width, widths.centre, widths.anchor, gap);
    zones.left.1 - zones.left.0 >= widths.left && zones.right.1 - zones.right.0 >= widths.right
}

/// The three parts of the control bar's lower row, as x ranges: speed on the left, the
/// play controls in the middle and the look controls on the right.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowZones {
    pub left: (f32, f32),
    pub centre: (f32, f32),
    pub right: (f32, f32),
}

/// Splits the row from `left` to `right` so the point `anchor` into a block
/// `centre_width` wide sits exactly in the middle, with `gap` kept clear on each side of
/// the block. When the row is too narrow, the block starts at the left edge and the side
/// zones shrink to nothing.
pub fn row_zones(left: f32, right: f32, centre_width: f32, anchor: f32, gap: f32) -> RowZones {
    let start = ((left + right) / 2.0 - anchor).max(left);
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

    /// Widths like the real bar's: look is the widest optional group.
    fn sample_widths(g: ControlGroups) -> GroupWidths {
        GroupWidths {
            left: 160.0 + if g.speed_label { 70.0 } else { 0.0 },
            centre: 140.0 + if g.paragraphs { 76.0 } else { 0.0 },
            right: 150.0 + if g.look { 230.0 } else { 0.0 },
            anchor: (140.0 + if g.paragraphs { 76.0 } else { 0.0 }) / 2.0,
        }
    }

    #[test]
    fn wide_rows_keep_every_control() {
        assert_eq!(fit_groups(1100.0, 16.0, sample_widths), ControlGroups::ALL);
    }

    #[test]
    fn side_groups_that_would_overlap_the_centre_drop_in_order() {
        // Look goes first...
        let g = fit_groups(900.0, 16.0, sample_widths);
        assert!(!g.look && g.speed_label && g.paragraphs);
        // ...then the speed readout...
        let g = fit_groups(640.0, 16.0, sample_widths);
        assert!(!g.look && !g.speed_label && g.paragraphs);
        // ...then the paragraph steps.
        let g = fit_groups(520.0, 16.0, sample_widths);
        assert!(!g.look && !g.speed_label && !g.paragraphs);
        // Nothing left to drop: the smallest set, even if it still doesn't fit.
        assert_eq!(fit_groups(100.0, 16.0, sample_widths), g);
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
        let zones = row_zones(0.0, 1000.0, 200.0, 100.0, 10.0);
        assert_eq!(zones.centre, (400.0, 600.0));
        assert_eq!(zones.left, (0.0, 390.0));
        assert_eq!(zones.right, (610.0, 1000.0));

        // Offset rows centre on their own middle.
        let zones = row_zones(100.0, 500.0, 100.0, 50.0, 0.0);
        assert_eq!(zones.centre, (250.0, 350.0));
    }

    #[test]
    fn an_off_centre_focal_point_lands_in_the_middle() {
        // Play's middle is 136 into a 234-wide group: the group shifts left to suit.
        let zones = row_zones(0.0, 1000.0, 234.0, 136.0, 10.0);
        assert_eq!(zones.centre, (364.0, 598.0));
        assert_eq!(zones.centre.0 + 136.0, 500.0);
        assert_eq!(zones.left, (0.0, 354.0));
        assert_eq!(zones.right, (608.0, 1000.0));
    }

    #[test]
    fn a_row_too_narrow_for_the_play_controls_starts_them_at_the_left() {
        let zones = row_zones(0.0, 100.0, 150.0, 75.0, 10.0);
        assert_eq!(zones.centre, (0.0, 150.0));
        assert_eq!(zones.left, (0.0, 0.0));
        assert_eq!(zones.right.0, zones.right.1);
    }
}
