//! Turning text into the words a presenter would say, in a form that compares well with
//! what a speech recogniser hears.

/// One spoken word found in a piece of text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// The word, normalised with [`normalize`].
    pub word: String,
    /// Where the word starts in the text, counted in `char`s.
    pub char_index: usize,
}

/// The spoken words of `text`, skipping Cues such as `[PAUSE]`, which are never said.
pub fn tokenize(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut start = 0;
    let mut in_cue = false;
    for (index, ch) in text.chars().enumerate() {
        if in_cue {
            in_cue = ch != ']';
            continue;
        }
        if ch == '[' {
            flush(&mut current, start, &mut tokens);
            in_cue = true;
        } else if is_word_char(ch) {
            if current.is_empty() {
                start = index;
            }
            current.push(ch);
        } else {
            flush(&mut current, start, &mut tokens);
        }
    }
    flush(&mut current, start, &mut tokens);
    tokens
}

/// The spoken words of `text` without their positions, as a recogniser's output is used.
pub fn words(text: &str) -> Vec<String> {
    tokenize(text).into_iter().map(|token| token.word).collect()
}

/// Lower-cases a word and drops apostrophes, so "Don't" and "dont" compare equal.
/// `None` when nothing speakable is left.
pub fn normalize(raw: &str) -> Option<String> {
    let word: String = raw
        .chars()
        .filter(|ch| ch.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect();
    (!word.is_empty()).then_some(word)
}

/// Letters, digits and the apostrophes inside contractions belong to a word.
fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '\'' || ch == '’'
}

fn flush(current: &mut String, start: usize, tokens: &mut Vec<Token>) {
    if let Some(word) = normalize(current) {
        tokens.push(Token {
            word,
            char_index: start,
        });
    }
    current.clear();
}

/// Whether two normalised words are close enough to count as the same spoken word.
///
/// Recognisers often get endings and short slips wrong ("presenting" for "present",
/// "colour" for "color"), so longer words may differ by a little.
pub fn sounds_alike(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let shorter = a.chars().count().min(b.chars().count());
    if shorter < 4 {
        return false;
    }
    let allowed = if shorter >= 7 { 2 } else { 1 };
    edit_distance_within(a, b, allowed)
}

/// Levenshtein distance between `a` and `b` is at most `limit`.
fn edit_distance_within(a: &str, b: &str, limit: usize) -> bool {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > limit {
        return false;
    }
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut current = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            let substitution = previous[j] + usize::from(ca != cb);
            current[j + 1] = substitution.min(previous[j + 1] + 1).min(current[j] + 1);
        }
        if current.iter().all(|&d| d > limit) {
            return false;
        }
        previous = current;
    }
    previous[b.len()] <= limit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_lower_cased_and_stripped_of_punctuation() {
        assert_eq!(
            words("Hello, World! Don't stop."),
            ["hello", "world", "dont", "stop"]
        );
        assert_eq!(
            words("It’s 2026 — café time"),
            ["its", "2026", "café", "time"]
        );
    }

    #[test]
    fn tokens_remember_where_they_start_in_chars() {
        let tokens = tokenize("Ünïcode is fine");
        assert_eq!(tokens[1].char_index, 8);
        assert_eq!(tokens[2].char_index, 11);
    }

    #[test]
    fn cues_are_not_spoken() {
        assert_eq!(words("Welcome [PAUSE] everyone"), ["welcome", "everyone"]);
        let tokens = tokenize("[SMILE] Hi");
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].char_index, 8);
    }

    #[test]
    fn an_unclosed_bracket_hides_the_rest() {
        assert_eq!(words("one [two three"), ["one"]);
    }

    #[test]
    fn nothing_speakable_gives_no_words() {
        assert!(words(" -- ... !! ").is_empty());
        assert_eq!(normalize("'"), None);
    }

    #[test]
    fn close_long_words_sound_alike_but_short_ones_must_match() {
        assert!(sounds_alike("colour", "color"));
        assert!(sounds_alike("presentation", "presentations"));
        assert!(sounds_alike("recognise", "recognize"));
        assert!(!sounds_alike("cat", "car"));
        assert!(!sounds_alike("present", "absent"));
        assert!(sounds_alike("a", "a"));
    }
}
