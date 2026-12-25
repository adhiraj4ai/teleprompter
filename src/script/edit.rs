//! Formatting for the Script editor's buttons: small, reversible Markdown edits.
//!
//! Selections are ranges of `char`s, as the text editor counts them.

use std::ops::Range;

/// Text after an edit, and what should be selected in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edited {
    pub text: String,
    pub selection: Range<usize>,
}

/// Something a formatting button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// Makes the line a heading of this level, or plain again if it already is one.
    Heading(usize),
    Bold,
    Italic,
    /// Puts a bullet on each selected line, or takes them off.
    Bullets,
    /// Drops a `[PAUSE]` Cue in.
    Pause,
}

pub fn apply(text: &str, selection: Range<usize>, format: Format) -> Edited {
    let chars: Vec<char> = text.chars().collect();
    let end = selection.end.min(chars.len());
    let selection = selection.start.min(end)..end;
    match format {
        Format::Heading(level) => per_line(&chars, selection, true, |line| {
            let hashes = line.chars().take_while(|c| *c == '#').count();
            let marked = hashes > 0 && line[hashes..].starts_with(' ');
            let body = if marked { &line[hashes + 1..] } else { line };
            if marked && hashes == level {
                body.to_owned()
            } else {
                format!("{} {body}", "#".repeat(level))
            }
        }),
        Format::Bullets => {
            let lines = line_span(&chars, &selection);
            let block: String = chars[lines].iter().collect();
            let all = block
                .split('\n')
                .filter(|l| !l.is_empty())
                .all(|l| l.starts_with("- "));
            let remove = all && !block.is_empty();
            per_line(&chars, selection, false, |line| {
                if remove {
                    line.strip_prefix("- ").unwrap_or(line).to_owned()
                } else if line.starts_with("- ") {
                    line.to_owned()
                } else {
                    format!("- {line}")
                }
            })
        }
        Format::Bold => wrap(&chars, selection, "**"),
        Format::Italic => wrap(&chars, selection, "_"),
        Format::Pause => {
            let before = selection.end.checked_sub(1).map(|i| chars[i]);
            let after = chars.get(selection.end);
            let mut cue = String::from("[PAUSE]");
            if before.is_some_and(|c| !c.is_whitespace()) {
                cue.insert(0, ' ');
            }
            if after.is_some_and(|c| !c.is_whitespace()) {
                cue.push(' ');
            }
            // After the selection, never over it.
            let at = selection.end;
            let cursor = at + cue.chars().count();
            Edited {
                text: splice(&chars, at..at, &cue),
                selection: cursor..cursor,
            }
        }
    }
}

fn splice(chars: &[char], range: Range<usize>, with: &str) -> String {
    let mut text: String = chars[..range.start].iter().collect();
    text.push_str(with);
    text.extend(&chars[range.end..]);
    text
}

/// The whole lines `selection` touches, without the last one's line break.
fn line_span(chars: &[char], selection: &Range<usize>) -> Range<usize> {
    let start = chars[..selection.start]
        .iter()
        .rposition(|c| *c == '\n')
        .map_or(0, |i| i + 1);
    let end = chars[selection.end..]
        .iter()
        .position(|c| *c == '\n')
        .map_or(chars.len(), |i| selection.end + i);
    start..end
}

/// Rewrites the lines `selection` touches (only the first, if `first_only`). A bare cursor
/// stays at the same place in its text; a selection becomes the rewritten lines.
fn per_line(
    chars: &[char],
    selection: Range<usize>,
    first_only: bool,
    change: impl Fn(&str) -> String,
) -> Edited {
    let touched = if first_only {
        selection.start..selection.start
    } else {
        selection.clone()
    };
    let span = line_span(chars, &touched);
    let block: String = chars[span.clone()].iter().collect();
    let changed = block.split('\n').map(change).collect::<Vec<_>>().join("\n");
    let length = changed.chars().count();
    let selection = if selection.is_empty() || first_only {
        // Distance from the line's end doesn't change: the marks go at its start.
        let from_end = span.end.saturating_sub(selection.start);
        let at = span.start + length.saturating_sub(from_end);
        at..at
    } else {
        span.start..span.start + length
    };
    Edited {
        text: splice(chars, span, &changed),
        selection,
    }
}

/// Puts `mark` on both sides of the selection, or takes it off if it's there already.
fn wrap(chars: &[char], selection: Range<usize>, mark: &str) -> Edited {
    let n = mark.chars().count();
    let is_mark = |at: usize| {
        chars
            .get(at..at + n)
            .is_some_and(|c| c.iter().copied().eq(mark.chars()))
    };
    let (start, end) = (selection.start, selection.end);
    if start >= n && is_mark(start - n) && is_mark(end) {
        let inner: String = chars[start..end].iter().collect();
        return Edited {
            text: splice(chars, start - n..end + n, &inner),
            selection: start - n..end - n,
        };
    }
    let inner: String = chars[start..end].iter().collect();
    Edited {
        text: splice(chars, start..end, &format!("{mark}{inner}{mark}")),
        selection: start + n..end + n,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edited(text: &str, selection: Range<usize>) -> Edited {
        Edited {
            text: text.into(),
            selection,
        }
    }

    #[test]
    fn a_heading_goes_on_changes_level_and_comes_off() {
        let on = apply("one\nütwo", 6..6, Format::Heading(2));
        assert_eq!(on, edited("one\n## ütwo", 9..9));
        let other = apply(&on.text, on.selection, Format::Heading(1));
        assert_eq!(other, edited("one\n# ütwo", 8..8));
        let off = apply(&other.text, other.selection, Format::Heading(1));
        assert_eq!(off, edited("one\nütwo", 6..6));
    }

    #[test]
    fn a_cursor_inside_the_marks_stays_on_its_line() {
        let off = apply("a\n## b", 3..3, Format::Heading(2));
        assert_eq!(off, edited("a\nb", 2..2));
    }

    #[test]
    fn bold_wraps_the_selection_and_unwraps_it_again() {
        let on = apply("say it now", 4..6, Format::Bold);
        assert_eq!(on, edited("say **it** now", 6..8));
        assert_eq!(
            apply(&on.text, on.selection, Format::Bold),
            edited("say it now", 4..6)
        );
        // With nothing selected, typing carries on between the marks.
        assert_eq!(apply("", 0..0, Format::Italic), edited("__", 1..1));
    }

    #[test]
    fn bullets_cover_every_selected_line() {
        let on = apply("a\nb\nc", 0..3, Format::Bullets);
        assert_eq!(on, edited("- a\n- b\nc", 0..7));
        assert_eq!(
            apply(&on.text, on.selection, Format::Bullets),
            edited("a\nb\nc", 0..3)
        );
    }

    #[test]
    fn a_pause_keeps_clear_of_the_words_around_it() {
        assert_eq!(
            apply("one two", 3..3, Format::Pause),
            edited("one [PAUSE] two", 11..11)
        );
        assert_eq!(
            apply("one", 0..0, Format::Pause),
            edited("[PAUSE] one", 8..8)
        );
        // A selection is kept, and a stale one can't reach past the end.
        assert_eq!(
            apply("one", 0..99, Format::Pause),
            edited("one [PAUSE]", 11..11)
        );
    }
}
