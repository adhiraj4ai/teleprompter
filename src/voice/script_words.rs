//! The spoken words of a laid-out Script, each with the scroll offset that puts its line on
//! the Reading line.

use super::words::tokenize;

/// One spoken word of the Script.
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptWord {
    /// Normalised, as [`super::words::normalize`] makes it.
    pub word: String,
    /// The scroll offset that puts this word's line on the Reading line.
    pub offset: f32,
}

/// Every spoken word of the Script, in reading order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScriptWords {
    words: Vec<ScriptWord>,
    /// The same words, without offsets, for matching.
    plain: Vec<String>,
}

impl ScriptWords {
    /// Adds the words of one laid-out piece of text. `offset_of` gives the scroll offset
    /// of the line holding the `char` at an index. Pieces are added top to bottom.
    pub fn push_text(&mut self, text: &str, offset_of: impl Fn(usize) -> f32) {
        for token in tokenize(text) {
            let offset = offset_of(token.char_index);
            self.plain.push(token.word.clone());
            self.words.push(ScriptWord {
                word: token.word,
                offset,
            });
        }
    }

    pub fn len(&self) -> usize {
        self.words.len()
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }

    /// The words alone, for the [`super::Tracker`].
    pub fn plain(&self) -> &[String] {
        &self.plain
    }

    /// The scroll offset of word `index`.
    pub fn offset_of(&self, index: usize) -> Option<f32> {
        self.words.get(index).map(|word| word.offset)
    }

    /// The first word on or after the Reading line when the Script is scrolled to
    /// `offset`: where the presenter would start reading from there.
    pub fn index_at(&self, offset: f32) -> Option<usize> {
        if self.words.is_empty() {
            return None;
        }
        // Allow half a pixel so the word sitting exactly on the line counts.
        let index = self
            .words
            .partition_point(|word| word.offset < offset - 0.5);
        Some(index.min(self.words.len() - 1))
    }

    /// The scroll offset for having said `position` words (a fraction counts partway
    /// through the next one): the top of the line the next word is on, moving smoothly
    /// towards the following line as that line's words are said.
    pub fn offset_at(&self, position: f32) -> Option<f32> {
        if self.words.is_empty() || !position.is_finite() {
            return None;
        }
        let last = self.words.len() - 1;
        let position = position.clamp(0.0, self.words.len() as f32);
        let line = self.words[(position.floor() as usize).min(last)].offset;
        // The words sharing this line, as a range of indexes.
        let first = self.words.partition_point(|word| word.offset < line - 0.5);
        let end = self.words.partition_point(|word| word.offset <= line + 0.5);
        let next = self.words.get(end).map_or(line, |word| word.offset);
        let through = ((position - first as f32) / (end - first) as f32).clamp(0.0, 1.0);
        Some(line + through * (next - line))
    }

    /// Up to `count` words from `index` on, joined with spaces: a hint of what the
    /// presenter is about to say.
    pub fn text_from(&self, index: usize, count: usize) -> String {
        self.plain
            .iter()
            .skip(index)
            .take(count)
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two lines: chars before 12 on the line at 0, the rest at 50; a second piece at 120.
    fn sample() -> ScriptWords {
        let mut words = ScriptWords::default();
        words.push_text("Good morning everyone, [PAUSE] welcome", |at| {
            if at < 12 { 0.0 } else { 50.0 }
        });
        words.push_text("Let's begin.", |_| 120.0);
        words
    }

    #[test]
    fn words_carry_the_offset_of_their_line() {
        let words = sample();
        assert_eq!(
            words.plain(),
            ["good", "morning", "everyone", "welcome", "lets", "begin"]
        );
        assert_eq!(words.offset_of(0), Some(0.0));
        assert_eq!(words.offset_of(2), Some(50.0));
        assert_eq!(words.offset_of(5), Some(120.0));
        assert_eq!(words.offset_of(6), None);
    }

    #[test]
    fn the_word_at_an_offset_is_the_first_on_or_below_the_reading_line() {
        let words = sample();
        assert_eq!(words.index_at(0.0), Some(0));
        assert_eq!(words.index_at(50.0), Some(2));
        assert_eq!(words.index_at(60.0), Some(4));
        assert_eq!(words.index_at(10_000.0), Some(5));
        assert_eq!(ScriptWords::default().index_at(0.0), None);
    }

    #[test]
    fn the_offset_moves_smoothly_through_a_line_and_into_the_next() {
        let words = sample();
        // Words 0-1 sit on the line at 0, words 2-3 on the line at 50, 4-5 at 120.
        assert_eq!(words.offset_at(0.0), Some(0.0));
        assert_eq!(words.offset_at(1.0), Some(25.0));
        assert_eq!(words.offset_at(2.0), Some(50.0));
        assert_eq!(words.offset_at(3.0), Some(85.0));
        assert_eq!(words.offset_at(4.0), Some(120.0));
        // The last line has nowhere further to go.
        assert_eq!(words.offset_at(5.5), Some(120.0));
        assert_eq!(words.offset_at(99.0), Some(120.0));
        assert_eq!(ScriptWords::default().offset_at(0.0), None);
        assert_eq!(words.offset_at(f32::NAN), None);
    }

    #[test]
    fn the_hint_is_the_next_few_words() {
        assert_eq!(sample().text_from(3, 2), "welcome lets");
        assert_eq!(sample().text_from(5, 10), "begin");
        assert_eq!(sample().text_from(9, 3), "");
    }
}
