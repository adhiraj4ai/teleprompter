use super::ScriptFormat;

/// One renderable unit of a Script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Paragraph(String),
}

/// Parses Script text into blocks.
pub fn parse(text: &str, _format: ScriptFormat) -> Vec<Block> {
    plain_paragraphs(text)
}

/// Splits text into paragraphs on blank lines. Lines inside a paragraph keep their breaks.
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
        blocks.push(Block::Paragraph(lines.join("\n")));
        lines.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paragraphs(text: &str) -> Vec<Block> {
        parse(text, ScriptFormat::PlainText)
    }

    #[test]
    fn blank_lines_separate_paragraphs() {
        assert_eq!(
            paragraphs("One.\n\nTwo.\n\n\nThree."),
            vec![
                Block::Paragraph("One.".into()),
                Block::Paragraph("Two.".into()),
                Block::Paragraph("Three.".into()),
            ]
        );
    }

    #[test]
    fn single_newlines_stay_inside_a_paragraph() {
        assert_eq!(
            paragraphs("line one\nline two"),
            vec![Block::Paragraph("line one\nline two".into())]
        );
    }

    #[test]
    fn whitespace_only_lines_count_as_blank_and_crlf_is_handled() {
        assert_eq!(
            paragraphs("A\r\n   \r\nB\r\n"),
            vec![Block::Paragraph("A".into()), Block::Paragraph("B".into())]
        );
    }

    #[test]
    fn empty_text_has_no_blocks() {
        assert!(paragraphs("").is_empty());
        assert!(paragraphs("\n \n").is_empty());
    }
}
