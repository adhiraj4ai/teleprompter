//! How the Script editor colours Markdown as it's typed: the text split into runs, each
//! with the style of what it is (heading, bold, list marker, Cue, markup to dim...).

use std::ops::Range;

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag};

use super::cue::find_cue;

/// The look of one run of Script source text in the editor.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SourceStyle {
    /// 1 to 6 inside a heading, 0 elsewhere.
    pub heading: u8,
    pub strong: bool,
    pub emphasis: bool,
    pub strikethrough: bool,
    pub code: bool,
    pub link: bool,
    pub quote: bool,
    pub cue: bool,
    /// A list item's bullet or number.
    pub list_marker: bool,
    /// Markup characters such as `**`, `#` or `>`, shown dimmed.
    pub syntax: bool,
}

/// One run of the source with one style. Runs cover the whole text, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRun {
    pub range: Range<usize>,
    pub style: SourceStyle,
}

/// Splits Markdown source into styled runs that together cover all of `text`.
pub fn highlight_markdown(text: &str) -> Vec<SourceRun> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut styles = vec![SourceStyle::default(); text.len()];
    let mut content = vec![false; text.len()];
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_GFM;

    for (event, range) in Parser::new_ext(text, options).into_offset_iter() {
        match event {
            Event::Start(tag) => apply_tag(text, &tag, range, &mut styles),
            Event::Text(_) | Event::Html(_) | Event::InlineHtml(_) => mark(&mut content, range),
            Event::Code(_) => {
                // The backticks are markup; what's between them is code.
                let inner = trim_ticks(text, range.clone());
                mark(&mut content, inner.clone());
                for style in &mut styles[inner] {
                    style.code = true;
                }
                for style in &mut styles[range] {
                    style.code = true;
                }
            }
            Event::SoftBreak | Event::HardBreak | Event::Rule => mark(&mut content, range),
            Event::TaskListMarker(_) => {
                for style in &mut styles[range] {
                    style.list_marker = true;
                }
            }
            _ => {}
        }
    }

    for (index, byte) in text.bytes().enumerate() {
        if !content[index] && !byte.is_ascii_whitespace() && !styles[index].list_marker {
            styles[index].syntax = true;
        }
    }
    mark_cues(text, &content, &mut styles);
    runs(text, &styles)
}

fn apply_tag(text: &str, tag: &Tag<'_>, range: Range<usize>, styles: &mut [SourceStyle]) {
    let set = |styles: &mut [SourceStyle], f: &dyn Fn(&mut SourceStyle)| {
        styles[range.clone()].iter_mut().for_each(f);
    };
    match tag {
        Tag::Heading { level, .. } => {
            let level = heading_number(*level);
            set(styles, &|s| s.heading = level);
        }
        Tag::Strong => set(styles, &|s| s.strong = true),
        Tag::Emphasis => set(styles, &|s| s.emphasis = true),
        Tag::Strikethrough => set(styles, &|s| s.strikethrough = true),
        Tag::Link { .. } => set(styles, &|s| s.link = true),
        Tag::BlockQuote(_) => set(styles, &|s| s.quote = true),
        Tag::CodeBlock(_) => set(styles, &|s| s.code = true),
        Tag::Item => {
            // The marker runs from the item's start to the first space: "-", "*", "12.".
            let item = &text[range.clone()];
            let marker = item.find(char::is_whitespace).unwrap_or(item.len());
            for style in &mut styles[range.start..range.start + marker] {
                style.list_marker = true;
            }
        }
        _ => {}
    }
}

fn heading_number(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

fn mark(flags: &mut [bool], range: Range<usize>) {
    flags[range].iter_mut().for_each(|f| *f = true);
}

fn trim_ticks(text: &str, range: Range<usize>) -> Range<usize> {
    let slice = &text[range.clone()];
    let start = range.start + (slice.len() - slice.trim_start_matches('`').len());
    let end = range.end - (slice.len() - slice.trim_end_matches('`').len());
    if start <= end { start..end } else { range }
}

/// Cues such as `[PAUSE]` in ordinary text (not code) get their own colour.
fn mark_cues(text: &str, content: &[bool], styles: &mut [SourceStyle]) {
    let mut start = 0;
    while start < text.len() {
        // Walk each stretch of content bytes that share "code or not".
        let code = styles[start].code;
        let mut end = start;
        while end < text.len() && content[end] == content[start] && styles[end].code == code {
            end += 1;
        }
        if content[start] && !code && text.is_char_boundary(start) && text.is_char_boundary(end) {
            let mut rest = &text[start..end];
            let mut offset = start;
            while let Some((before, cue, after)) = find_cue(rest) {
                let cue_start = offset + before.len();
                for style in &mut styles[cue_start..cue_start + cue.len()] {
                    style.cue = true;
                    style.syntax = false;
                }
                offset = cue_start + cue.len();
                rest = after;
            }
        }
        start = end;
    }
}

fn runs(text: &str, styles: &[SourceStyle]) -> Vec<SourceRun> {
    let mut runs: Vec<SourceRun> = Vec::new();
    for (index, _) in text.char_indices() {
        let style = styles[index];
        match runs.last_mut() {
            Some(last) if last.style == style => {}
            _ => runs.push(SourceRun {
                range: index..index,
                style,
            }),
        }
    }
    for index in 0..runs.len() {
        runs[index].range.end = runs
            .get(index + 1)
            .map_or(text.len(), |next| next.range.start);
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn styled<'a>(text: &'a str, runs: &[SourceRun]) -> Vec<(&'a str, SourceStyle)> {
        runs.iter()
            .map(|r| (&text[r.range.clone()], r.style))
            .collect()
    }

    fn style_of(text: &str, part: &str) -> SourceStyle {
        let at = text.find(part).expect("part is in the text");
        let runs = highlight_markdown(text);
        runs.iter()
            .find(|r| r.range.contains(&at))
            .map(|r| r.style)
            .expect("a run covers it")
    }

    fn covers_everything(text: &str) {
        let runs = highlight_markdown(text);
        let mut at = 0;
        for run in &runs {
            assert_eq!(run.range.start, at, "{text:?}: {runs:?}");
            assert!(run.range.end > run.range.start);
            at = run.range.end;
        }
        assert_eq!(at, text.len());
    }

    #[test]
    fn an_empty_script_has_no_runs() {
        assert!(highlight_markdown("").is_empty());
    }

    #[test]
    fn headings_carry_their_level_and_the_hashes_are_dimmed() {
        let text = "## Opening\n\nHello";
        let hashes = style_of(text, "##");
        assert_eq!(hashes.heading, 2);
        assert!(hashes.syntax);
        let title = style_of(text, "Opening");
        assert_eq!(title.heading, 2);
        assert!(!title.syntax);
        assert_eq!(style_of(text, "Hello"), SourceStyle::default());
    }

    #[test]
    fn bold_and_italic_text_is_styled_and_its_stars_dimmed() {
        let text = "Say **this** and *that*.";
        let bold = style_of(text, "this");
        assert!(bold.strong && !bold.syntax);
        assert!(style_of(text, "**").syntax);
        let italic = style_of(text, "that");
        assert!(italic.emphasis && !italic.strong);
    }

    #[test]
    fn nested_emphasis_keeps_both_styles() {
        let text = "**bold _both_ bold**";
        let both = style_of(text, "both");
        assert!(both.strong && both.emphasis);
    }

    #[test]
    fn inline_code_dims_its_backticks_and_ignores_cues() {
        let text = "Run `[PAUSE]` now";
        let inside = style_of(text, "PAUSE");
        assert!(inside.code && !inside.cue && !inside.syntax);
        assert!(style_of(text, "`").syntax);
    }

    #[test]
    fn cues_are_marked_in_ordinary_text() {
        let text = "Thanks. [PAUSE] Next.";
        let cue = style_of(text, "[PAUSE]");
        assert!(cue.cue && !cue.syntax);
        assert!(!style_of(text, "Next").cue);
    }

    #[test]
    fn list_markers_and_quotes_are_marked() {
        let text = "- first\n- second\n\n> quoted";
        assert!(style_of(text, "-").list_marker);
        assert!(!style_of(text, "first").list_marker);
        let quoted = style_of(text, "quoted");
        assert!(quoted.quote && !quoted.syntax);
        assert!(style_of(text, ">").syntax);
    }

    #[test]
    fn unclosed_markup_stays_plain_text() {
        let text = "This **never closes";
        assert!(!style_of(text, "never").strong);
        covers_everything(text);
    }

    #[test]
    fn runs_cover_every_byte_even_with_unicode() {
        for text in [
            "# Café ☕\n\n**naïve** — *résumé* [PAUSE] 日本語",
            "- [ ] task\n- [x] done\n\n```\ncode\n```\n",
            "| a | b |\n|---|---|\n| 1 | 2 |\n",
            "trailing newline\n\n\n",
            "[a link](https://example.com) and ![img](x.png)",
        ] {
            covers_everything(text);
        }
        let text = "**naïve**";
        let runs = highlight_markdown(text);
        assert_eq!(
            styled(text, &runs)
                .iter()
                .map(|(t, _)| *t)
                .collect::<Vec<_>>(),
            ["**", "naïve", "**"]
        );
    }
}
