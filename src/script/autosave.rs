//! When to save the Script by itself: a moment after the typing stops.

/// How long after the last keystroke the Script is saved.
pub const DELAY_SECONDS: f64 = 1.5;

/// Waits for a pause in the typing.
#[derive(Debug, Clone, Default)]
pub struct Debounce {
    /// When the latest edit was seen.
    edited_at: Option<f64>,
    /// An edit came in since the last tick, whose time is the next tick's.
    unstamped: bool,
}

impl Debounce {
    /// Notes an edit. Its time is taken at the next [`Debounce::tick`].
    pub fn note_edit(&mut self) {
        self.unstamped = true;
    }

    /// True when it's time to save: there are unsaved edits (`dirty`) and nothing has
    /// been typed for [`DELAY_SECONDS`]. Fires once per pause.
    pub fn tick(&mut self, now: f64, dirty: bool) -> bool {
        if std::mem::take(&mut self.unstamped) {
            self.edited_at = Some(now);
        }
        if !dirty {
            self.edited_at = None;
            return false;
        }
        match self.edited_at {
            Some(at) if now - at >= DELAY_SECONDS => {
                self.edited_at = None;
                true
            }
            _ => false,
        }
    }

    /// Seconds until the next save is due, to wake the UI then.
    pub fn due_in(&self, now: f64) -> Option<f64> {
        if self.unstamped {
            return Some(DELAY_SECONDS);
        }
        self.edited_at.map(|at| (at + DELAY_SECONDS - now).max(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_once_typing_has_stopped_for_a_moment() {
        let mut d = Debounce::default();
        d.note_edit();
        assert!(!d.tick(0.0, true));
        assert!(!d.tick(1.0, true));
        assert!(d.tick(1.6, true));
        assert!(!d.tick(5.0, true), "once per pause");
    }

    #[test]
    fn each_keystroke_pushes_the_save_back() {
        let mut d = Debounce::default();
        d.note_edit();
        d.tick(0.0, true);
        d.note_edit();
        assert!(!d.tick(1.0, true));
        assert!(!d.tick(2.0, true));
        assert!(d.tick(2.6, true));
    }

    #[test]
    fn nothing_to_save_means_no_save() {
        let mut d = Debounce::default();
        d.note_edit();
        d.tick(0.0, false);
        assert!(!d.tick(10.0, false));
        assert_eq!(d.due_in(10.0), None);
    }

    #[test]
    fn the_ui_is_woken_when_the_save_is_due() {
        let mut d = Debounce::default();
        d.note_edit();
        assert_eq!(d.due_in(0.0), Some(DELAY_SECONDS));
        d.tick(2.0, true);
        assert_eq!(d.due_in(3.0), Some(0.5));
    }
}
