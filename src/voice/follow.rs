//! Turning what the presenter said into where the Script should scroll.

use super::{ScriptWords, Tracker};

/// How many words before the presenter's place the hint starts, so the recogniser sees
/// the words it is hearing as well as the ones coming up.
const HINT_BEHIND: usize = 4;
/// How many words the hint holds. Whisper keeps only the last part of a long prompt.
const HINT_WORDS: usize = 40;

/// Follows the presenter through the laid-out Script.
#[derive(Debug, Clone, Default)]
pub struct VoiceFollow {
    words: ScriptWords,
    tracker: Tracker,
}

impl VoiceFollow {
    /// Takes the Script's words from the latest layout. Returns true when they changed
    /// (an edit, a new font size, a resize), so the place should be found again.
    pub fn set_words(&mut self, words: ScriptWords) -> bool {
        if words == self.words {
            return false;
        }
        self.words = words;
        true
    }

    /// Carries on from the Script scrolled to `offset`, for example after a jump.
    pub fn anchor(&mut self, offset: f32) {
        let index = self.words.index_at(offset).unwrap_or(0);
        self.tracker.reset(index);
    }

    /// Takes in recently heard words and returns the offset that puts the word just said
    /// on the Reading line, or `None` if it couldn't be placed.
    pub fn hear(&mut self, heard: &[String]) -> Option<f32> {
        let index = self.tracker.hear(self.words.plain(), heard)?;
        self.words.offset_of(index)
    }

    /// The scroll offset for having said `position` words, partway through the next
    /// word if fractional. Moves smoothly down the Script as `position` grows.
    pub fn offset_at(&self, position: f32) -> Option<f32> {
        self.words.offset_at(position)
    }

    /// How many of the Script's words the presenter has already said: those before the
    /// next word they are expected to say.
    pub fn spoken(&self) -> usize {
        self.tracker.position().min(self.words.len())
    }

    /// The words around the presenter's place, to prime the recogniser.
    pub fn hint(&self) -> String {
        let from = self.tracker.position().saturating_sub(HINT_BEHIND);
        self.words.text_from(from, HINT_WORDS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::words::words;

    /// Three lines of the Script at 0, 40 and 80 px.
    fn follow() -> VoiceFollow {
        let mut script = ScriptWords::default();
        script.push_text("Good morning and welcome to the show", |_| 0.0);
        script.push_text("Tonight we talk about rivers and lakes", |_| 40.0);
        script.push_text("and how the water gets there", |_| 80.0);
        let mut follow = VoiceFollow::default();
        assert!(follow.set_words(script));
        follow
    }

    #[test]
    fn hearing_a_line_scrolls_to_it() {
        let mut follow = follow();
        assert_eq!(follow.hear(&words("tonight we talk")), Some(40.0));
        assert_eq!(follow.hear(&words("rivers and lakes and how")), Some(80.0));
    }

    #[test]
    fn anchoring_starts_from_the_line_on_the_reading_line() {
        let mut follow = follow();
        follow.anchor(80.0);
        assert!(follow.hint().starts_with("about rivers and lakes and how"));
        assert_eq!(follow.hear(&words("the water gets")), Some(80.0));
    }

    #[test]
    fn the_words_before_the_place_count_as_spoken() {
        let mut follow = follow();
        assert_eq!(follow.spoken(), 0);
        follow.hear(&words("good morning and welcome"));
        assert_eq!(follow.spoken(), 4);
        follow.anchor(80.0);
        assert_eq!(follow.spoken(), 14);
        follow.anchor(10_000.0);
        assert!(follow.spoken() <= 20);
    }

    #[test]
    fn the_same_words_are_not_a_change() {
        let mut follow = follow();
        let same = follow.words.clone();
        assert!(!follow.set_words(same));
        assert!(follow.set_words(ScriptWords::default()));
    }

    #[test]
    fn nothing_placed_gives_no_offset() {
        let mut follow = follow();
        assert_eq!(follow.hear(&words("completely different")), None);
    }
}
