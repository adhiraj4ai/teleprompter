//! Finding where in the Script the presenter is, from the words a recogniser heard.
//!
//! The newest heard words are aligned against the Script near the current place with a
//! local alignment (Smith–Waterman), which tolerates misheard, skipped and extra words.
//! The alignment that ends on the newest heard word, close ahead of the current place,
//! wins. When the presenter has wandered off, the whole Script is searched, asking for
//! a stronger match.

use super::words::sounds_alike;

/// How many of the newest heard words are aligned.
const HEARD_TAIL: usize = 8;
/// How far behind the current place a match may land (re-reading a line).
const LOOK_BACK: usize = 12;
/// How far ahead of the current place a match may land (skipping a bit).
const LOOK_AHEAD: usize = 60;
/// Matched words needed just ahead of the current place.
const MIN_MATCHES: usize = 2;
/// How far ahead "just ahead" reaches. Further on, a match needs [`MIN_MATCHES_SKIP`].
const JUST_AHEAD: usize = 8;
/// Matched words needed to skip ahead, so two common words don't pull the Script on.
const MIN_MATCHES_SKIP: usize = 3;
/// Matched words needed to go back, so a common phrase doesn't pull the Script back.
const MIN_MATCHES_BACK: usize = 3;
/// Matched words needed anywhere else in the Script.
const MIN_MATCHES_FAR: usize = 4;
/// Misses in a row before the whole Script is searched.
const MISSES_BEFORE_SEARCH: u32 = 2;

const MATCH: f32 = 2.0;
const MISMATCH: f32 = -1.0;
const GAP: f32 = -1.0;
/// Cost of each newer heard word the alignment leaves out at its end.
const TRAILING: f32 = 0.75;
/// What landing away from the current place costs, per word.
#[derive(Debug, Clone, Copy)]
struct Distance {
    behind: f32,
    ahead: f32,
}

/// Near the current place, strongly prefer carrying on to going back.
const NEAR: Distance = Distance {
    behind: 0.3,
    ahead: 0.04,
};
/// Searching the whole Script, only break ties by closeness.
const ANYWHERE: Distance = Distance {
    behind: 0.002,
    ahead: 0.001,
};

/// Follows the presenter through the Script, one recognised phrase at a time.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tracker {
    /// The next word the presenter is expected to say.
    position: usize,
    misses: u32,
}

/// Where an alignment ended and how good it was.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Candidate {
    /// Index of the last matched Script word.
    end: usize,
    matches: usize,
    score: f32,
}

impl Tracker {
    /// The next word the presenter is expected to say.
    pub fn position(&self) -> usize {
        self.position
    }

    /// Starts following from word `index`, for example after the presenter jumped.
    pub fn reset(&mut self, index: usize) {
        self.position = index;
        self.misses = 0;
    }

    /// Takes in what was just heard (normalised words, oldest first) and returns the
    /// index of the Script word the presenter has just said, or `None` when it couldn't
    /// be placed with confidence.
    pub fn hear(&mut self, script: &[String], heard: &[String]) -> Option<usize> {
        let tail = &heard[heard.len().saturating_sub(HEARD_TAIL)..];
        if script.is_empty() || tail.is_empty() {
            return None;
        }
        let found = self.search_near(script, tail).or_else(|| {
            (self.misses + 1 >= MISSES_BEFORE_SEARCH)
                .then(|| self.search_everywhere(script, tail))
                .flatten()
        });
        match found {
            Some(candidate) => {
                self.position = (candidate.end + 1).min(script.len());
                self.misses = 0;
                Some(candidate.end)
            }
            None => {
                self.misses = self.misses.saturating_add(1);
                None
            }
        }
    }

    fn search_near(&self, script: &[String], tail: &[String]) -> Option<Candidate> {
        let from = self.position.saturating_sub(LOOK_BACK);
        let to = (self.position + LOOK_AHEAD).min(script.len());
        if from >= to {
            return None;
        }
        best_alignment(&script[from..to], tail, from, self.position, NEAR).filter(|c| {
            let needed = if c.end + 1 < self.position {
                MIN_MATCHES_BACK
            } else if c.end >= self.position + JUST_AHEAD {
                MIN_MATCHES_SKIP
            } else {
                MIN_MATCHES
            };
            c.matches >= needed
        })
    }

    fn search_everywhere(&self, script: &[String], tail: &[String]) -> Option<Candidate> {
        best_alignment(script, tail, 0, self.position, ANYWHERE)
            .filter(|c| c.matches >= MIN_MATCHES_FAR)
    }
}

/// The best local alignment of `heard` against `window` (which starts at Script word
/// `window_start`), judged from the presenter's current `position` at `cost`.
fn best_alignment(
    window: &[String],
    heard: &[String],
    window_start: usize,
    position: usize,
    cost: Distance,
) -> Option<Candidate> {
    let columns = window.len() + 1;
    // Score and matched-word count of the best alignment ending at each cell.
    let mut score = vec![0.0_f32; (heard.len() + 1) * columns];
    let mut matches = vec![0_usize; (heard.len() + 1) * columns];
    let mut best: Option<Candidate> = None;

    for i in 1..=heard.len() {
        for j in 1..columns {
            let here = i * columns + j;
            let diagonal = (i - 1) * columns + (j - 1);
            let up = (i - 1) * columns + j;
            let left = i * columns + (j - 1);
            let same = sounds_alike(&heard[i - 1], &window[j - 1]);
            let options = [
                (
                    score[diagonal] + if same { MATCH } else { MISMATCH },
                    matches[diagonal] + usize::from(same),
                ),
                (score[up] + GAP, matches[up]),
                (score[left] + GAP, matches[left]),
            ];
            let (value, count) =
                options.into_iter().fold(
                    (0.0, 0),
                    |kept, option| if option.0 > kept.0 { option } else { kept },
                );
            score[here] = value;
            matches[here] = count;

            // Only alignments that end on a matched word say where the presenter is.
            if !same || count == 0 {
                continue;
            }
            let end = window_start + j - 1;
            let trailing = (heard.len() - i) as f32 * TRAILING;
            let distance = if end + 1 >= position {
                (end + 1 - position) as f32 * cost.ahead
            } else {
                (position - end - 1) as f32 * cost.behind
            };
            let candidate = Candidate {
                end,
                matches: count,
                score: value - trailing - distance,
            };
            if best.is_none_or(|b| candidate.score > b.score) {
                best = Some(candidate);
            }
        }
    }
    best.filter(|c| c.score > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::words::words;

    const SCRIPT: &str = "Good morning everyone and thank you for coming. Today I want to talk \
        about how our team shipped the new release, what went well, what went wrong, and \
        what we will do differently next time. Let's start with what went well. The team \
        shipped on time and the customers loved the new design. Thank you for coming.";

    fn script() -> Vec<String> {
        words(SCRIPT)
    }

    fn index_of(script: &[String], phrase: &str, from: usize) -> usize {
        let phrase = words(phrase);
        (from..script.len())
            .find(|&i| script[i..].starts_with(&phrase))
            .expect("phrase is in the script")
    }

    #[test]
    fn follows_the_presenter_reading_in_order() {
        let script = script();
        let mut tracker = Tracker::default();
        assert_eq!(
            tracker.hear(&script, &words("good morning everyone")),
            Some(2)
        );
        assert_eq!(tracker.position(), 3);
        let heard = words("everyone and thank you for coming today I");
        assert_eq!(
            tracker.hear(&script, &heard),
            Some(index_of(&script, "I want", 0))
        );
    }

    #[test]
    fn copes_with_misheard_and_filler_words() {
        let script = script();
        let mut tracker = Tracker::default();
        tracker.reset(index_of(&script, "today", 0));
        let heard = words("um today I wanna talk a bout how are team");
        assert_eq!(
            tracker.hear(&script, &heard),
            Some(index_of(&script, "team shipped", 0))
        );
    }

    #[test]
    fn a_repeated_phrase_matches_the_copy_just_ahead() {
        let script = script();
        let mut tracker = Tracker::default();
        let second = index_of(&script, "what went wrong", 0);
        tracker.reset(second);
        let found = tracker.hear(&script, &words("what went")).unwrap();
        assert_eq!(found, second + 1, "not the earlier 'what went well'");
    }

    #[test]
    fn a_single_word_is_not_enough_to_move() {
        let script = script();
        let mut tracker = Tracker::default();
        assert_eq!(tracker.hear(&script, &words("release")), None);
        assert_eq!(tracker.position(), 0);
    }

    #[test]
    fn unrelated_speech_does_not_move_the_place() {
        let script = script();
        let mut tracker = Tracker::default();
        tracker.reset(10);
        assert_eq!(
            tracker.hear(&script, &words("can everyone hear me okay")),
            None
        );
        assert_eq!(tracker.position(), 10);
    }

    #[test]
    fn going_back_needs_a_stronger_match() {
        let script = script();
        let mut tracker = Tracker::default();
        let here = index_of(&script, "lets start", 0);
        tracker.reset(here);
        assert_eq!(
            tracker.hear(&script, &words("went wrong")),
            None,
            "too weak to go back"
        );
        let again = words("what we will do differently");
        assert_eq!(
            tracker.hear(&script, &again),
            Some(index_of(&script, "differently", 0))
        );
    }

    #[test]
    fn after_a_couple_of_misses_the_whole_script_is_searched() {
        let script = script();
        let mut tracker = Tracker::default();
        tracker.reset(script.len());
        let heard = words("good morning everyone and thank");
        assert_eq!(tracker.hear(&script, &heard), None, "too far back at first");
        assert_eq!(tracker.hear(&script, &heard), Some(4));
        assert_eq!(tracker.position(), 5);
    }

    #[test]
    fn nothing_heard_or_no_script_finds_nothing() {
        let mut tracker = Tracker::default();
        assert_eq!(tracker.hear(&script(), &[]), None);
        assert_eq!(tracker.hear(&[], &words("hello there")), None);
    }

    #[test]
    fn only_the_newest_heard_words_count() {
        let script = script();
        let mut tracker = Tracker::default();
        let target = index_of(&script, "release what", 0);
        tracker.reset(target - 4);
        let mut heard = words("lots of older words that came before and do not matter at all");
        heard.extend(words("shipped the new release"));
        assert_eq!(tracker.hear(&script, &heard), Some(target));
    }
}
