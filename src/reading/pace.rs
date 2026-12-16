//! A target length for the talk: how far ahead or behind the presenter is, and the
//! speed that would finish the Script on time.

use super::SpeedLevel;

/// How the Reading is doing against its target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pace {
    /// Seconds spent scrolling so far.
    pub elapsed: f32,
    pub target: f32,
    /// Seconds behind where the target puts this point of the Script; negative is ahead.
    pub behind: f32,
}

/// Compares `elapsed` against where a `target`-second talk would be `progress` (0–1)
/// of the way through.
pub fn pace(elapsed: f32, progress: f32, target: f32) -> Pace {
    let expected = progress.clamp(0.0, 1.0) * target.max(0.0);
    Pace {
        elapsed: elapsed.max(0.0),
        target: target.max(0.0),
        behind: elapsed.max(0.0) - expected,
    }
}

/// A gap this small, in seconds, counts as on time.
pub const ON_TIME_SECONDS: f32 = 5.0;

impl Pace {
    /// "+0:30 behind", "−0:20 ahead" or "on time".
    pub fn label(&self) -> String {
        if self.behind.abs() < ON_TIME_SECONDS {
            return "on time".to_owned();
        }
        let gap = minutes_seconds(self.behind.abs());
        if self.behind > 0.0 {
            format!("+{gap} behind")
        } else {
            format!("−{gap} ahead")
        }
    }

    pub fn is_behind(&self) -> bool {
        self.behind >= ON_TIME_SECONDS
    }
}

/// The level that scrolls the rest of the Script (`remaining_px` of it) in
/// `seconds_left`, at `font_size`. Rounded to the nearest level.
pub fn fit_speed(remaining_px: f32, seconds_left: f32, font_size: f32) -> Option<SpeedLevel> {
    if remaining_px <= 0.0 || seconds_left <= 0.0 {
        return None;
    }
    let per_level = SpeedLevel::new(1).px_per_sec(font_size);
    if per_level <= 0.0 {
        return None;
    }
    let level = (remaining_px / seconds_left / per_level).round();
    Some(SpeedLevel::new(
        level.clamp(f32::from(SpeedLevel::MIN), f32::from(SpeedLevel::MAX)) as u8,
    ))
}

/// "12:00" or "1:05": minutes and seconds.
pub fn minutes_seconds(seconds: f32) -> String {
    let total = seconds.max(0.0).round() as u32;
    format!("{}:{:02}", total / 60, total % 60)
}

/// Reads "12:00", "12" (minutes) or "1:05:00", for the target length field.
pub fn parse_length(text: &str) -> Option<u32> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    let numbers: Option<Vec<u32>> = parts.iter().map(|p| p.trim().parse().ok()).collect();
    let seconds = match numbers?.as_slice() {
        [m] => m * 60,
        [m, s] if *s < 60 => m * 60 + s,
        [h, m, s] if *m < 60 && *s < 60 => h * 3600 + m * 60 + s,
        _ => return None,
    };
    (seconds > 0).then_some(seconds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halfway_through_a_twelve_minute_talk_at_six_minutes_is_on_time() {
        let p = pace(360.0, 0.5, 720.0);
        assert_eq!(p.behind, 0.0);
        assert_eq!(p.label(), "on time");
    }

    #[test]
    fn running_slow_shows_how_far_behind() {
        let p = pace(390.0, 0.5, 720.0);
        assert_eq!(p.label(), "+0:30 behind");
        assert!(p.is_behind());
    }

    #[test]
    fn running_fast_shows_how_far_ahead() {
        let p = pace(340.0, 0.5, 720.0);
        assert_eq!(p.label(), "−0:20 ahead");
        assert!(!p.is_behind());
    }

    #[test]
    fn the_fitted_speed_finishes_on_time() {
        // At 40 pt one level is 3.2 px/s: 2304 px in 120 s needs 19.2 px/s, level 6.
        assert_eq!(fit_speed(2304.0, 120.0, 40.0), Some(SpeedLevel::new(6)));
        assert_eq!(
            fit_speed(1.0e6, 10.0, 40.0),
            Some(SpeedLevel::new(SpeedLevel::MAX))
        );
        assert_eq!(
            fit_speed(10.0, 1.0e6, 40.0),
            Some(SpeedLevel::new(SpeedLevel::MIN))
        );
        assert_eq!(fit_speed(0.0, 60.0, 40.0), None);
        assert_eq!(fit_speed(100.0, 0.0, 40.0), None);
    }

    #[test]
    fn lengths_parse_the_way_people_type_them() {
        assert_eq!(parse_length("12:00"), Some(720));
        assert_eq!(parse_length(" 12 "), Some(720));
        assert_eq!(parse_length("1:05"), Some(65));
        assert_eq!(parse_length("1:05:00"), Some(3900));
        assert_eq!(parse_length("1:75"), None);
        assert_eq!(parse_length("abc"), None);
        assert_eq!(parse_length("0:00"), None);
        assert_eq!(minutes_seconds(720.0), "12:00");
        assert_eq!(minutes_seconds(65.4), "1:05");
    }
}
