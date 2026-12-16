//! How long a Script is: the words the presenter will speak.

use super::model::{Block, Span};

/// Counts for a Script, as shown in the Script editor.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ScriptStats {
    /// Spoken words: body text, list items, quotes and table cells. Headings, code,
    /// image alt text and Cues are left out, as they aren't read aloud.
    pub words: usize,
    /// How many Cues, such as `[PAUSE]`.
    pub cues: usize,
}

pub fn stats(blocks: &[Block]) -> ScriptStats {
    let mut total = ScriptStats::default();
    for block in blocks {
        add_block(&mut total, block);
    }
    total
}

fn add_block(total: &mut ScriptStats, block: &Block) {
    match block {
        Block::Paragraph(spans) | Block::ListItem { spans, .. } => add_spans(total, spans),
        Block::Quote(inner) => inner.iter().for_each(|b| add_block(total, b)),
        Block::Table { header, rows } => {
            for cell in header.iter().chain(rows.iter().flatten()) {
                add_spans(total, cell);
            }
        }
        Block::Heading { spans, .. } => {
            total.cues += spans.iter().filter(|s| s.style.cue).count();
        }
        Block::Code(_) | Block::Image { .. } | Block::Rule => {}
    }
}

/// Spans are joined first, so a word split across styles ("**bold**ly") counts once.
fn add_spans(total: &mut ScriptStats, spans: &[Span]) {
    let mut text = String::new();
    for span in spans {
        if span.style.cue {
            total.cues += 1;
            text.push(' ');
        } else {
            text.push_str(&span.text);
        }
    }
    total.words += text
        .split_whitespace()
        .filter(|word| word.chars().any(char::is_alphanumeric))
        .count();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::{ScriptFormat, parse};

    fn of(markdown: &str) -> ScriptStats {
        stats(&parse(markdown, ScriptFormat::Markdown, None))
    }

    #[test]
    fn counts_spoken_words_and_cues() {
        let counted = of(
            "# Title words\n\nHello **there**, everyone. [PAUSE]\n\n- one item\n- *two* items\n",
        );
        assert_eq!(counted.words, 7);
        assert_eq!(counted.cues, 1);
    }

    #[test]
    fn punctuation_code_and_styled_word_parts_are_handled() {
        assert_eq!(of("**bold**ly said — really.\n").words, 3);
        assert_eq!(of("```\nnot spoken here\n```\n").words, 0);
        assert_eq!(of("> quoted words\n").words, 2);
    }

    #[test]
    fn an_empty_script_has_nothing() {
        assert_eq!(of(""), ScriptStats::default());
    }
}
