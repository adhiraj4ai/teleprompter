//! Finds Cues, such as `[PAUSE]` or `[LOOK UP]`, inside text spans.

use super::model::Span;

const MAX_CUE_LEN: usize = 40;

/// Merges neighbouring spans that share a style, then splits out Cues.
///
/// Code spans are left alone: `[X]` inside code is literal.
pub fn mark_cues(spans: Vec<Span>) -> Vec<Span> {
    merge_same_style(spans)
        .into_iter()
        .flat_map(split_span)
        .collect()
}

fn merge_same_style(spans: Vec<Span>) -> Vec<Span> {
    let mut merged: Vec<Span> = Vec::with_capacity(spans.len());
    for span in spans {
        match merged.last_mut() {
            Some(last) if last.style == span.style => last.text.push_str(&span.text),
            _ => merged.push(span),
        }
    }
    merged
}

fn split_span(span: Span) -> Vec<Span> {
    if span.style.code {
        return vec![span];
    }
    let mut parts = Vec::new();
    let mut rest = span.text.as_str();
    while let Some((before, cue, after)) = find_cue(rest) {
        if !before.is_empty() {
            parts.push(Span::new(before, span.style));
        }
        let mut cue_style = span.style;
        cue_style.cue = true;
        parts.push(Span::new(cue, cue_style));
        rest = after;
    }
    if !rest.is_empty() {
        parts.push(Span::new(rest, span.style));
    }
    parts
}

/// Returns (text before, the cue with brackets, text after) for the first Cue in `text`.
pub(super) fn find_cue(text: &str) -> Option<(&str, &str, &str)> {
    let mut search_from = 0;
    while let Some(open_rel) = text[search_from..].find('[') {
        let open = search_from + open_rel;
        let close_rel = text[open + 1..].find(']')?;
        let close = open + 1 + close_rel;
        if is_cue_body(&text[open + 1..close]) {
            return Some((&text[..open], &text[open..=close], &text[close + 1..]));
        }
        search_from = open + 1;
    }
    None
}

/// A Cue body has at least one capital letter, no lowercase letters, and no brackets or line breaks.
fn is_cue_body(body: &str) -> bool {
    !body.is_empty()
        && body.len() <= MAX_CUE_LEN
        && body.chars().any(char::is_uppercase)
        && !body.chars().any(char::is_lowercase)
        && !body.contains(['[', ']', '\n'])
}

#[cfg(test)]
mod tests {
    use super::super::model::SpanStyle;
    use super::*;

    fn texts(spans: &[Span]) -> Vec<(&str, bool)> {
        spans
            .iter()
            .map(|s| (s.text.as_str(), s.style.cue))
            .collect()
    }

    #[test]
    fn splits_cues_out_of_text() {
        let spans = mark_cues(vec![Span::plain("Hello [PAUSE] world [LOOK UP]")]);
        assert_eq!(
            texts(&spans),
            vec![
                ("Hello ", false),
                ("[PAUSE]", true),
                (" world ", false),
                ("[LOOK UP]", true)
            ]
        );
    }

    #[test]
    fn near_misses_are_not_cues() {
        for text in [
            "[Pause]",
            "[]",
            "[123]",
            "[ ]",
            "[pause]",
            "[UNCLOSED",
            "[A\nB]",
        ] {
            let spans = mark_cues(vec![Span::plain(text)]);
            assert!(spans.iter().all(|s| !s.style.cue), "{text:?}");
        }
    }

    #[test]
    fn digits_and_punctuation_are_allowed_with_a_capital() {
        let spans = mark_cues(vec![Span::plain("[SLIDE 3!]")]);
        assert_eq!(texts(&spans), vec![("[SLIDE 3!]", true)]);
    }

    #[test]
    fn cues_split_across_spans_of_the_same_style_are_found() {
        let spans = mark_cues(vec![
            Span::plain("a ["),
            Span::plain("PAUSE"),
            Span::plain("] b"),
        ]);
        assert_eq!(
            texts(&spans),
            vec![("a ", false), ("[PAUSE]", true), (" b", false)]
        );
    }

    #[test]
    fn cues_keep_the_surrounding_style() {
        let bold = SpanStyle {
            strong: true,
            ..SpanStyle::default()
        };
        let spans = mark_cues(vec![Span::new("[BREATHE]", bold)]);
        assert!(spans[0].style.cue && spans[0].style.strong);
    }

    #[test]
    fn code_is_never_a_cue() {
        let code = SpanStyle {
            code: true,
            ..SpanStyle::default()
        };
        let spans = mark_cues(vec![Span::new("[PAUSE]", code)]);
        assert!(!spans[0].style.cue);
    }

    #[test]
    fn a_bracketed_word_before_a_real_cue_is_skipped() {
        let spans = mark_cues(vec![Span::plain("[note] then [STOP]")]);
        assert_eq!(
            texts(&spans),
            vec![("[note] then ", false), ("[STOP]", true)]
        );
    }
}
