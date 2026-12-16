use std::path::Path;

use super::ScriptFormat;
use super::cue::mark_cues;
use super::markdown::parse_markdown;
use super::model::{Block, Span};

/// Parses Script text into blocks. `base_dir` resolves relative image paths in markdown.
pub fn parse(text: &str, format: ScriptFormat, base_dir: Option<&Path>) -> Vec<Block> {
    match format {
        ScriptFormat::PlainText => plain_paragraphs(text),
        ScriptFormat::Markdown => parse_markdown(text, base_dir),
    }
}

/// Splits plain text into paragraphs on blank lines. Lines inside a paragraph keep their breaks.
fn plain_paragraphs(text: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    for line in text.lines() {
        if line.trim().is_empty() {
            flush(&mut current, &mut blocks);
        } else {
            current.push(line.trim_end());
        }
    }
    flush(&mut current, &mut blocks);
    blocks
}

fn flush(lines: &mut Vec<&str>, blocks: &mut Vec<Block>) {
    if !lines.is_empty() {
        blocks.push(Block::Paragraph(mark_cues(vec![Span::plain(
            lines.join("\n"),
        )])));
        lines.clear();
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::super::model::{ImageSource, ListMarker, SpanStyle};
    use super::*;

    fn plain(text: &str) -> Vec<Block> {
        parse(text, ScriptFormat::PlainText, None)
    }

    fn md(text: &str) -> Vec<Block> {
        parse(text, ScriptFormat::Markdown, Some(Path::new("/talks")))
    }

    fn para(text: &str) -> Block {
        Block::Paragraph(vec![Span::plain(text)])
    }

    fn styled(text: &str, style: SpanStyle) -> Span {
        Span::new(text, style)
    }

    // --- plain text ---

    #[test]
    fn blank_lines_separate_paragraphs() {
        assert_eq!(
            plain("One.\n\nTwo.\n\n\nThree."),
            vec![para("One."), para("Two."), para("Three.")]
        );
    }

    #[test]
    fn single_newlines_stay_inside_a_paragraph() {
        assert_eq!(
            plain("line one\nline two"),
            vec![para("line one\nline two")]
        );
    }

    #[test]
    fn whitespace_only_lines_count_as_blank_and_crlf_is_handled() {
        assert_eq!(plain("A\r\n   \r\nB\r\n"), vec![para("A"), para("B")]);
    }

    #[test]
    fn empty_text_has_no_blocks() {
        assert!(plain("").is_empty());
        assert!(plain("\n \n").is_empty());
    }

    #[test]
    fn txt_is_never_markdown_parsed() {
        assert_eq!(
            plain("# Not a heading\n*not italic*"),
            vec![para("# Not a heading\n*not italic*")]
        );
    }

    #[test]
    fn txt_still_gets_cues() {
        let cue = SpanStyle {
            cue: true,
            ..SpanStyle::default()
        };
        assert_eq!(
            plain("Breathe [PAUSE] now"),
            vec![Block::Paragraph(vec![
                Span::plain("Breathe "),
                styled("[PAUSE]", cue),
                Span::plain(" now")
            ])]
        );
    }

    // --- markdown ---

    #[test]
    fn headings_keep_their_level() {
        assert_eq!(
            md("# Intro\n\n### Detail"),
            vec![
                Block::Heading {
                    level: 1,
                    spans: vec![Span::plain("Intro")]
                },
                Block::Heading {
                    level: 3,
                    spans: vec![Span::plain("Detail")]
                },
            ]
        );
    }

    #[test]
    fn inline_styles_are_kept() {
        let strong = SpanStyle {
            strong: true,
            ..SpanStyle::default()
        };
        let emphasis = SpanStyle {
            emphasis: true,
            ..SpanStyle::default()
        };
        let strike = SpanStyle {
            strikethrough: true,
            ..SpanStyle::default()
        };
        let code = SpanStyle {
            code: true,
            ..SpanStyle::default()
        };
        let link = SpanStyle {
            link: true,
            ..SpanStyle::default()
        };
        assert_eq!(
            md("**bold** *it* ~~gone~~ `x` [site](https://example.com)"),
            vec![Block::Paragraph(vec![
                styled("bold", strong),
                Span::plain(" "),
                styled("it", emphasis),
                Span::plain(" "),
                styled("gone", strike),
                Span::plain(" "),
                styled("x", code),
                Span::plain(" "),
                styled("site", link),
            ])]
        );
    }

    #[test]
    fn soft_breaks_become_spaces_and_hard_breaks_newlines() {
        assert_eq!(md("one\ntwo  \nthree"), vec![para("one two\nthree")]);
    }

    #[test]
    fn lists_have_markers_and_depth() {
        assert_eq!(
            md("- a\n  - b\n1. c\n2. d\n- [x] done\n- [ ] todo"),
            vec![
                Block::ListItem {
                    depth: 0,
                    marker: ListMarker::Bullet,
                    spans: vec![Span::plain("a")]
                },
                Block::ListItem {
                    depth: 1,
                    marker: ListMarker::Bullet,
                    spans: vec![Span::plain("b")]
                },
                Block::ListItem {
                    depth: 0,
                    marker: ListMarker::Ordered(1),
                    spans: vec![Span::plain("c")]
                },
                Block::ListItem {
                    depth: 0,
                    marker: ListMarker::Ordered(2),
                    spans: vec![Span::plain("d")]
                },
                Block::ListItem {
                    depth: 0,
                    marker: ListMarker::Task { checked: true },
                    spans: vec![Span::plain("done")]
                },
                Block::ListItem {
                    depth: 0,
                    marker: ListMarker::Task { checked: false },
                    spans: vec![Span::plain("todo")]
                },
            ]
        );
    }

    #[test]
    fn a_paragraph_after_a_list_is_not_a_list_item() {
        assert_eq!(
            md("- a\n\nAfter."),
            vec![
                Block::ListItem {
                    depth: 0,
                    marker: ListMarker::Bullet,
                    spans: vec![Span::plain("a")]
                },
                para("After."),
            ]
        );
    }

    #[test]
    fn quotes_nest_their_blocks() {
        assert_eq!(
            md("> quoted\n\nafter"),
            vec![Block::Quote(vec![para("quoted")]), para("after")]
        );
    }

    #[test]
    fn code_blocks_are_kept_verbatim() {
        assert_eq!(
            md("```\nlet x = [PAUSE];\n```"),
            vec![Block::Code("let x = [PAUSE];".into())]
        );
    }

    #[test]
    fn tables_have_header_and_rows() {
        assert_eq!(
            md("| A | B |\n|---|---|\n| 1 | 2 |"),
            vec![Block::Table {
                header: vec![vec![Span::plain("A")], vec![Span::plain("B")]],
                rows: vec![vec![vec![Span::plain("1")], vec![Span::plain("2")]]],
            }]
        );
    }

    #[test]
    fn a_standalone_image_is_resolved_against_the_script_folder() {
        assert_eq!(
            md("![Chart](img/chart.png)"),
            vec![Block::Image {
                source: ImageSource::File(PathBuf::from("/talks/img/chart.png")),
                alt: "Chart".into()
            }]
        );
    }

    #[test]
    fn remote_images_are_never_fetched() {
        assert_eq!(
            md("![Logo](https://example.com/logo.png)"),
            vec![Block::Image {
                source: ImageSource::Remote("https://example.com/logo.png".into()),
                alt: "Logo".into()
            }]
        );
    }

    #[test]
    fn an_image_inside_text_becomes_its_alt_text() {
        assert_eq!(
            md("See ![the chart](c.png) here"),
            vec![para("See the chart here")]
        );
    }

    #[test]
    fn rules_are_blocks() {
        assert_eq!(md("a\n\n---\n\nb"), vec![para("a"), Block::Rule, para("b")]);
    }

    #[test]
    fn cues_work_in_markdown() {
        let blocks = md("Say hi [SMILE]");
        let Block::Paragraph(spans) = &blocks[0] else {
            panic!("expected a paragraph, got {blocks:?}");
        };
        assert!(spans.iter().any(|s| s.text == "[SMILE]" && s.style.cue));
    }
}
