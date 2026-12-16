/// Scroll speed as the presenter sees it: a level from 1 to 20.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SpeedLevel(u8);

/// Pixels per second added by one level, per point of font size.
///
/// At the default level (5) and font size (40 pt) this gives 16 px/s, which is
/// about 150 words per minute for a typical line length.
const PX_PER_SEC_PER_LEVEL_PER_PT: f32 = 0.08;

impl SpeedLevel {
    pub const MIN: u8 = 1;
    pub const MAX: u8 = 20;
    pub const DEFAULT: Self = Self(5);

    /// Clamps any value into the valid range.
    pub fn new(level: u8) -> Self {
        Self(level.clamp(Self::MIN, Self::MAX))
    }

    pub fn get(self) -> u8 {
        self.0
    }

    pub fn faster(self) -> Self {
        Self::new(self.0.saturating_add(1))
    }

    pub fn slower(self) -> Self {
        Self::new(self.0.saturating_sub(1))
    }

    /// Scroll speed in pixels per second, scaled by font size so the reading
    /// pace stays the same when the text is made bigger or smaller.
    pub fn px_per_sec(self, font_size: f32) -> f32 {
        f32::from(self.0) * font_size.max(0.0) * PX_PER_SEC_PER_LEVEL_PER_PT
    }
}

impl SpeedLevel {
    /// Roughly how many words a minute this level scrolls past: about 30 per level, so the
    /// default is about 150. Font size doesn't change it, as speed scales with the text.
    pub fn words_per_minute(self) -> f32 {
        f32::from(self.0) * WORDS_PER_MINUTE_PER_LEVEL
    }

    /// About how long `words` take to read at this level, in seconds.
    pub fn reading_seconds(self, words: usize) -> f32 {
        words as f32 / self.words_per_minute() * 60.0
    }
}

/// See [`PX_PER_SEC_PER_LEVEL_PER_PT`]: level 5 is about 150 words a minute.
const WORDS_PER_MINUTE_PER_LEVEL: f32 = 30.0;

impl Default for SpeedLevel {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_five() {
        assert_eq!(SpeedLevel::default().get(), 5);
    }

    #[test]
    fn new_clamps_to_range() {
        assert_eq!(SpeedLevel::new(0).get(), 1);
        assert_eq!(SpeedLevel::new(200).get(), 20);
    }

    #[test]
    fn faster_and_slower_step_by_one_and_stop_at_the_ends() {
        assert_eq!(SpeedLevel::new(5).faster().get(), 6);
        assert_eq!(SpeedLevel::new(5).slower().get(), 4);
        assert_eq!(SpeedLevel::new(20).faster().get(), 20);
        assert_eq!(SpeedLevel::new(1).slower().get(), 1);
    }

    #[test]
    fn speed_scales_with_font_size() {
        let level = SpeedLevel::new(5);
        assert!((level.px_per_sec(40.0) - 16.0).abs() < 1e-4);
        assert!((level.px_per_sec(80.0) - 2.0 * level.px_per_sec(40.0)).abs() < 1e-4);
    }

    #[test]
    fn speed_scales_with_level() {
        let slow = SpeedLevel::new(2).px_per_sec(40.0);
        let fast = SpeedLevel::new(4).px_per_sec(40.0);
        assert!((fast - 2.0 * slow).abs() < 1e-4);
    }

    #[test]
    fn reading_time_follows_the_level() {
        assert_eq!(SpeedLevel::DEFAULT.words_per_minute(), 150.0);
        assert_eq!(SpeedLevel::DEFAULT.reading_seconds(300), 120.0);
        assert_eq!(SpeedLevel::new(10).reading_seconds(300), 60.0);
        assert_eq!(SpeedLevel::new(10).reading_seconds(0), 0.0);
    }
}
