/// A value that moves to a new target smoothly over a fixed duration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eased {
    from: f32,
    target: f32,
    elapsed: f32,
    duration: f32,
}

impl Eased {
    pub fn new(value: f32, duration_secs: f32) -> Self {
        Self {
            from: value,
            target: value,
            elapsed: duration_secs,
            duration: duration_secs.max(f32::EPSILON),
        }
    }

    pub fn target(&self) -> f32 {
        self.target
    }

    pub fn value(&self) -> f32 {
        let t = (self.elapsed / self.duration).clamp(0.0, 1.0);
        let smooth = t * t * (3.0 - 2.0 * t);
        self.from + (self.target - self.from) * smooth
    }

    /// Starts easing from the current value towards `target`. The same target again is a no-op.
    pub fn set_target(&mut self, target: f32) {
        if (target - self.target).abs() <= f32::EPSILON {
            return;
        }
        self.from = self.value();
        self.target = target;
        self.elapsed = 0.0;
    }

    /// Jumps straight to `value` with no easing.
    pub fn snap(&mut self, value: f32) {
        *self = Self::new(value, self.duration);
    }

    pub fn advance(&mut self, dt: f32) {
        self.elapsed = (self.elapsed + dt.max(0.0)).min(self.duration);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_settled() {
        let eased = Eased::new(10.0, 0.25);
        assert_eq!(eased.value(), 10.0);
    }

    #[test]
    fn reaches_target_after_duration_and_is_between_before() {
        let mut eased = Eased::new(0.0, 0.25);
        eased.set_target(100.0);
        assert_eq!(eased.value(), 0.0);

        eased.advance(0.125);
        let mid = eased.value();
        assert!(mid > 0.0 && mid < 100.0, "{mid}");

        eased.advance(0.2);
        assert_eq!(eased.value(), 100.0);
    }

    #[test]
    fn retargeting_mid_ease_starts_from_the_current_value() {
        let mut eased = Eased::new(0.0, 0.25);
        eased.set_target(100.0);
        eased.advance(0.125);
        let mid = eased.value();

        eased.set_target(0.0);
        assert!((eased.value() - mid).abs() < 1e-4);
    }

    #[test]
    fn snap_skips_easing() {
        let mut eased = Eased::new(0.0, 0.25);
        eased.snap(42.0);
        assert_eq!(eased.value(), 42.0);
    }
}
