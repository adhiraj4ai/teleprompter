use super::{Anchors, Eased, Jump, SpeedLevel};

pub const COUNTDOWN_SECONDS: f32 = 3.0;
const SPEED_EASE_SECONDS: f32 = 0.25;

/// Where a Reading is in its life.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Phase {
    Idle,
    Countdown { remaining: f32 },
    Playing,
    Paused,
    Finished,
}

/// One pass through a Script.
///
/// `offset` is how far the Script has scrolled, in pixels: 0 puts the first
/// line on the Reading line, and `end_offset` (from the layout) puts the last
/// line there.
#[derive(Debug, Clone)]
pub struct Reading {
    phase: Phase,
    offset: f32,
    speed: SpeedLevel,
    speed_px: Eased,
    countdown_enabled: bool,
    /// Seconds spent scrolling since this Reading started, for the talk timer.
    elapsed: f32,
}

impl Default for Reading {
    fn default() -> Self {
        Self::new(SpeedLevel::default(), true)
    }
}

impl Reading {
    pub fn new(speed: SpeedLevel, countdown_enabled: bool) -> Self {
        Self {
            phase: Phase::Idle,
            offset: 0.0,
            speed,
            speed_px: Eased::new(0.0, SPEED_EASE_SECONDS),
            countdown_enabled,
            elapsed: 0.0,
        }
    }

    /// Seconds spent scrolling since the Reading started. Pauses and the Countdown
    /// don't count.
    pub fn elapsed(&self) -> f32 {
        self.elapsed
    }

    /// Starts the talk timer again from zero.
    pub fn reset_elapsed(&mut self) {
        self.elapsed = 0.0;
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn offset(&self) -> f32 {
        self.offset
    }

    pub fn speed(&self) -> SpeedLevel {
        self.speed
    }

    pub fn countdown_enabled(&self) -> bool {
        self.countdown_enabled
    }

    pub fn set_countdown_enabled(&mut self, enabled: bool) {
        self.countdown_enabled = enabled;
    }

    /// Whole seconds left in the Countdown, for display (3, 2, 1).
    pub fn countdown_display(&self) -> Option<u32> {
        match self.phase {
            Phase::Countdown { remaining } => Some(remaining.ceil().max(1.0) as u32),
            _ => None,
        }
    }

    /// True while the Script is moving or about to move, so the UI keeps repainting.
    pub fn is_animating(&self) -> bool {
        matches!(self.phase, Phase::Countdown { .. } | Phase::Playing)
    }

    /// Starts or resumes. Resuming from a pause never re-runs the Countdown.
    pub fn play(&mut self) {
        self.phase = match self.phase {
            Phase::Idle => {
                self.elapsed = 0.0;
                self.start_phase()
            }
            Phase::Finished => {
                self.offset = 0.0;
                self.elapsed = 0.0;
                self.start_phase()
            }
            Phase::Paused => Phase::Playing,
            running @ (Phase::Countdown { .. } | Phase::Playing) => running,
        };
    }

    /// Pauses playback. Pausing during the Countdown cancels it.
    pub fn pause(&mut self) {
        self.phase = match self.phase {
            Phase::Playing => Phase::Paused,
            Phase::Countdown { .. } => Phase::Idle,
            other => other,
        };
    }

    pub fn toggle_play(&mut self) {
        if self.is_animating() {
            self.pause();
        } else {
            self.play();
        }
    }

    pub fn faster(&mut self) {
        self.speed = self.speed.faster();
    }

    pub fn slower(&mut self) {
        self.speed = self.speed.slower();
    }

    pub fn set_speed(&mut self, speed: SpeedLevel) {
        self.speed = speed;
    }

    /// Moves the Script to `offset`, clamped to the Script. Ignored during the
    /// Countdown. Moving away from the end of a Finished Reading pauses it, so
    /// play carries on from there.
    pub fn seek(&mut self, offset: f32, end_offset: f32) {
        if matches!(self.phase, Phase::Countdown { .. }) {
            return;
        }
        self.offset = offset.clamp(0.0, end_offset.max(0.0));
        if self.phase == Phase::Finished && self.offset < end_offset {
            self.phase = Phase::Paused;
        }
    }

    /// Moves the text by `delta` pixels, as the mouse wheel does. Ignored during the
    /// Countdown. With `pause`, a playing Reading pauses so Play resumes from here.
    pub fn scroll_by(&mut self, delta: f32, pause: bool, end_offset: f32) {
        if matches!(self.phase, Phase::Countdown { .. }) || !delta.is_finite() {
            return;
        }
        if pause && self.phase == Phase::Playing {
            self.phase = Phase::Paused;
        }
        self.seek(self.offset + delta, end_offset);
    }

    /// Jumps by paragraph or Section. Ignored during the Countdown or when there is
    /// nowhere to go.
    pub fn jump(&mut self, jump: Jump, anchors: &Anchors, end_offset: f32) {
        if let Some(target) = anchors.target(jump, self.offset) {
            self.seek(target, end_offset);
        }
    }

    /// Keeps the position inside the Script after it got shorter (for example after an edit).
    pub fn clamp_to(&mut self, end_offset: f32) {
        let end_offset = end_offset.max(0.0);
        if self.offset > end_offset {
            self.offset = end_offset;
        }
    }

    /// How far through the Script the Reading line is, from 0.0 to 1.0.
    pub fn progress(&self, end_offset: f32) -> f32 {
        if end_offset <= 0.0 {
            return 0.0;
        }
        (self.offset / end_offset).clamp(0.0, 1.0)
    }

    /// Moves to `fraction` of the way through the Script, as a scrub bar does.
    pub fn seek_fraction(&mut self, fraction: f32, end_offset: f32) {
        if fraction.is_finite() {
            self.seek(fraction.clamp(0.0, 1.0) * end_offset.max(0.0), end_offset);
        }
    }

    /// Seconds left until the last line reaches the Reading line at the chosen speed
    /// (ignoring the Countdown and any easing).
    pub fn remaining_seconds(&self, end_offset: f32, font_size: f32) -> f32 {
        let px_per_sec = self.speed.px_per_sec(font_size);
        if px_per_sec <= 0.0 {
            return 0.0;
        }
        (end_offset - self.offset).max(0.0) / px_per_sec
    }

    /// Advances time by `dt` seconds.
    pub fn tick(&mut self, dt: f32, font_size: f32, end_offset: f32) {
        let dt = dt.max(0.0);
        let end_offset = end_offset.max(0.0);
        self.speed_px.set_target(self.speed.px_per_sec(font_size));
        self.speed_px.advance(dt);

        match self.phase {
            Phase::Countdown { remaining } => {
                let left = remaining - dt;
                if left > 0.0 {
                    self.phase = Phase::Countdown { remaining: left };
                } else {
                    self.phase = Phase::Playing;
                    self.scroll(-left, end_offset);
                }
            }
            Phase::Playing => self.scroll(dt, end_offset),
            Phase::Idle | Phase::Paused | Phase::Finished => {}
        }
    }

    fn scroll(&mut self, dt: f32, end_offset: f32) {
        self.elapsed += dt;
        self.offset += self.speed_px.value() * dt;
        if self.offset >= end_offset {
            self.offset = end_offset;
            self.phase = Phase::Finished;
        }
    }

    fn start_phase(&mut self) -> Phase {
        // Start at full speed: easing is for changes during a Reading.
        self.speed_px.snap(self.speed_px.target());
        if self.countdown_enabled {
            Phase::Countdown {
                remaining: COUNTDOWN_SECONDS,
            }
        } else {
            Phase::Playing
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FONT: f32 = 40.0;
    const END: f32 = 10_000.0;

    fn playing(countdown: bool) -> Reading {
        let mut reading = Reading::new(SpeedLevel::DEFAULT, countdown);
        reading.tick(0.0, FONT, END);
        reading.play();
        reading
    }

    #[test]
    fn starts_idle_at_the_top() {
        let reading = Reading::default();
        assert_eq!(reading.phase(), Phase::Idle);
        assert_eq!(reading.offset(), 0.0);
    }

    #[test]
    fn play_runs_a_countdown_then_scrolls() {
        let mut reading = playing(true);
        assert_eq!(reading.countdown_display(), Some(3));

        reading.tick(1.5, FONT, END);
        assert_eq!(reading.countdown_display(), Some(2));
        assert_eq!(reading.offset(), 0.0);

        reading.tick(2.0, FONT, END);
        assert_eq!(reading.phase(), Phase::Playing);
        // 0.5 s of leftover time scrolled at 16 px/s.
        assert!(
            (reading.offset() - 8.0).abs() < 1e-3,
            "{}",
            reading.offset()
        );
    }

    #[test]
    fn countdown_can_be_switched_off() {
        let mut reading = playing(false);
        assert_eq!(reading.phase(), Phase::Playing);
        reading.tick(1.0, FONT, END);
        assert!((reading.offset() - 16.0).abs() < 1e-3);
    }

    #[test]
    fn resume_skips_the_countdown() {
        let mut reading = playing(true);
        reading.tick(4.0, FONT, END);
        reading.pause();
        assert_eq!(reading.phase(), Phase::Paused);

        let paused_at = reading.offset();
        reading.tick(1.0, FONT, END);
        assert_eq!(reading.offset(), paused_at);

        reading.play();
        assert_eq!(reading.phase(), Phase::Playing);
    }

    #[test]
    fn pausing_during_countdown_cancels_it() {
        let mut reading = playing(true);
        reading.pause();
        assert_eq!(reading.phase(), Phase::Idle);
    }

    #[test]
    fn toggle_play_flips_between_playing_and_paused() {
        let mut reading = playing(false);
        reading.toggle_play();
        assert_eq!(reading.phase(), Phase::Paused);
        reading.toggle_play();
        assert_eq!(reading.phase(), Phase::Playing);
    }

    #[test]
    fn stops_when_the_last_line_reaches_the_reading_line() {
        let mut reading = playing(false);
        reading.tick(100.0, FONT, 50.0);
        assert_eq!(reading.phase(), Phase::Finished);
        assert_eq!(reading.offset(), 50.0);
        assert!(!reading.is_animating());
    }

    #[test]
    fn play_after_finishing_starts_again_from_the_top() {
        let mut reading = playing(false);
        reading.tick(100.0, FONT, 50.0);
        reading.play();
        assert_eq!(reading.offset(), 0.0);
        assert_eq!(reading.phase(), Phase::Playing);
    }

    #[test]
    fn speed_changes_ease_in() {
        let mut reading = playing(false);
        reading.tick(1.0, FONT, END);
        let before = reading.offset();

        for _ in 0..10 {
            reading.faster();
        }
        reading.tick(0.05, FONT, END);
        let eased_step = reading.offset() - before;
        // Full speed at level 15 is 48 px/s, so 0.05 s would be 2.4 px. Easing gives less.
        assert!(eased_step < 2.4 && eased_step > 0.8, "{eased_step}");
    }

    #[test]
    fn faster_and_slower_are_clamped() {
        let mut reading = Reading::default();
        for _ in 0..30 {
            reading.faster();
        }
        assert_eq!(reading.speed().get(), SpeedLevel::MAX);
        for _ in 0..30 {
            reading.slower();
        }
        assert_eq!(reading.speed().get(), SpeedLevel::MIN);
    }

    #[test]
    fn seek_clamps_and_is_ignored_during_countdown() {
        let mut reading = Reading::default();
        reading.seek(-5.0, 100.0);
        assert_eq!(reading.offset(), 0.0);
        reading.seek(500.0, 100.0);
        assert_eq!(reading.offset(), 100.0);

        let mut counting = playing(true);
        counting.seek(40.0, 100.0);
        assert_eq!(counting.offset(), 0.0);
    }

    #[test]
    fn clamp_to_pulls_the_position_back_inside_a_shorter_script() {
        let mut reading = Reading::default();
        reading.seek(80.0, 100.0);
        reading.clamp_to(50.0);
        assert_eq!(reading.offset(), 50.0);
        reading.clamp_to(200.0);
        assert_eq!(reading.offset(), 50.0);
    }

    #[test]
    fn jumps_move_the_position_and_respect_the_countdown() {
        let anchors = Anchors::new(vec![0.0, 40.0, 90.0], vec![0.0, 90.0]);
        let mut reading = Reading::default();
        reading.jump(Jump::NextParagraph, &anchors, 100.0);
        assert_eq!(reading.offset(), 40.0);
        reading.jump(Jump::NextSection, &anchors, 100.0);
        assert_eq!(reading.offset(), 90.0);
        reading.jump(Jump::Top, &anchors, 100.0);
        assert_eq!(reading.offset(), 0.0);

        let mut counting = playing(true);
        counting.jump(Jump::NextParagraph, &anchors, 100.0);
        assert_eq!(counting.offset(), 0.0);
    }

    #[test]
    fn jumping_back_from_finished_pauses_so_play_continues() {
        let anchors = Anchors::new(vec![0.0, 40.0], vec![]);
        let mut reading = playing(false);
        reading.tick(100.0, FONT, 50.0);
        reading.jump(Jump::PreviousParagraph, &anchors, 50.0);
        assert_eq!(reading.phase(), Phase::Paused);
        assert_eq!(reading.offset(), 40.0);
    }

    #[test]
    fn seeking_back_from_finished_pauses() {
        let mut reading = playing(false);
        reading.tick(100.0, FONT, 50.0);
        reading.seek(10.0, 50.0);
        assert_eq!(reading.phase(), Phase::Paused);
    }

    #[test]
    fn wheel_scroll_pauses_a_playing_reading_and_moves_the_text() {
        let mut reading = playing(false);
        reading.scroll_by(120.0, true, END);
        assert_eq!(reading.phase(), Phase::Paused);
        assert_eq!(reading.offset(), 120.0);
    }

    #[test]
    fn wheel_scroll_can_keep_playing() {
        let mut reading = playing(false);
        reading.scroll_by(120.0, false, END);
        assert_eq!(reading.phase(), Phase::Playing);
        assert_eq!(reading.offset(), 120.0);
    }

    #[test]
    fn wheel_scroll_is_clamped_to_the_script() {
        let mut reading = Reading::default();
        reading.scroll_by(-50.0, true, END);
        assert_eq!(reading.offset(), 0.0);
        reading.scroll_by(2.0 * END, true, END);
        assert_eq!(reading.offset(), END);
    }

    #[test]
    fn wheel_scroll_is_ignored_during_the_countdown() {
        let mut reading = playing(true);
        reading.scroll_by(120.0, true, END);
        assert!(matches!(reading.phase(), Phase::Countdown { .. }));
        assert_eq!(reading.offset(), 0.0);
    }

    #[test]
    fn progress_is_the_share_of_the_script_passed() {
        let mut reading = Reading::default();
        assert_eq!(reading.progress(0.0), 0.0);
        reading.seek(2_500.0, END);
        assert_eq!(reading.progress(END), 0.25);
    }

    #[test]
    fn scrubbing_seeks_to_a_fraction_of_the_script() {
        let mut reading = Reading::default();
        reading.seek_fraction(0.5, END);
        assert_eq!(reading.offset(), 5_000.0);
        reading.seek_fraction(3.0, END);
        assert_eq!(reading.offset(), END);
        reading.seek_fraction(f32::NAN, END);
        assert_eq!(reading.offset(), END);
    }

    #[test]
    fn remaining_time_follows_speed_and_position() {
        let mut reading = Reading::default();
        // Level 5 at 40 pt is 16 px/s.
        assert_eq!(reading.remaining_seconds(1_600.0, FONT), 100.0);
        reading.seek(800.0, 1_600.0);
        assert_eq!(reading.remaining_seconds(1_600.0, FONT), 50.0);
        reading.set_speed(SpeedLevel::new(10));
        assert_eq!(reading.remaining_seconds(1_600.0, FONT), 25.0);
    }

    #[test]
    fn the_talk_timer_counts_only_while_scrolling() {
        let mut reading = Reading::new(SpeedLevel::default(), true);
        reading.play();
        reading.tick(2.0, 40.0, 10_000.0);
        assert_eq!(reading.elapsed(), 0.0, "not during the Countdown");
        reading.tick(1.5, 40.0, 10_000.0);
        assert!((reading.elapsed() - 0.5).abs() < 1e-4);
        reading.pause();
        reading.tick(5.0, 40.0, 10_000.0);
        assert!((reading.elapsed() - 0.5).abs() < 1e-4, "not while paused");
        reading.play();
        reading.tick(1.0, 40.0, 10_000.0);
        assert!((reading.elapsed() - 1.5).abs() < 1e-4);
    }

    #[test]
    fn starting_again_from_the_end_resets_the_timer() {
        let mut reading = Reading::new(SpeedLevel::default(), false);
        reading.play();
        reading.tick(100.0, 40.0, 50.0);
        assert_eq!(reading.phase(), Phase::Finished);
        reading.play();
        assert_eq!(reading.elapsed(), 0.0);
    }
}
