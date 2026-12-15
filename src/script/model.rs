//! The parsed shape of a Script: blocks of styled text spans.

use std::path::PathBuf;

/// How a run of text is styled.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SpanStyle {
    pub strong: bool,
    pub emphasis: bool,
    pub strikethrough: bool,
    pub code: bool,
    pub link: bool,
    /// A Cue such as `[PAUSE]`: shown to the presenter, not spoken.
    pub cue: bool,
}

/// A run of text with one style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub style: SpanStyle,
}

impl Span {
    pub fn new(text: impl Into<String>, style: SpanStyle) -> Self {
        Self {
            text: text.into(),
            style,
        }
    }

    pub fn plain(text: impl Into<String>) -> Self {
        Self::new(text, SpanStyle::default())
    }
}

/// What sits in front of a list item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListMarker {
    Bullet,
    Ordered(u64),
    Task {
        checked: bool,
    },
    /// More text in an item after a nested list. No marker is drawn.
    Continuation,
}

/// Where an image comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageSource {
    /// A local file, already resolved against the Script's folder.
    File(PathBuf),
    /// A web address. It is never fetched, so its alt text is shown instead.
    Remote(String),
}

pub type Cell = Vec<Span>;

/// One renderable unit of a Script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// Starts a Section.
    Heading {
        level: u8,
        spans: Vec<Span>,
    },
    Paragraph(Vec<Span>),
    ListItem {
        depth: u8,
        marker: ListMarker,
        spans: Vec<Span>,
    },
    Quote(Vec<Block>),
    Code(String),
    Table {
        header: Vec<Cell>,
        rows: Vec<Vec<Cell>>,
    },
    Image {
        source: ImageSource,
        alt: String,
    },
    Rule,
}

impl Block {
    pub fn is_section_start(&self) -> bool {
        matches!(self, Block::Heading { .. })
    }
}

/// The heading text of Section `index` (counted from 0), if there is one.
pub fn section_title(blocks: &[Block], index: usize) -> Option<String> {
    let block = blocks.iter().filter(|b| b.is_section_start()).nth(index)?;
    match block {
        Block::Heading { spans, .. } => Some(spans.iter().map(|s| s.text.as_str()).collect()),
        _ => None,
    }
}

/// Indices of the top-level blocks that start a Section.
pub fn section_starts(blocks: &[Block]) -> Vec<usize> {
    blocks
        .iter()
        .enumerate()
        .filter(|(_, block)| block.is_section_start())
        .map(|(index, _)| index)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heading(text: &str) -> Block {
        Block::Heading {
            level: 2,
            spans: vec![Span::new(text, SpanStyle::default())],
        }
    }

    #[test]
    fn section_title_reads_the_nth_heading() {
        let blocks = vec![
            Block::Paragraph(vec![Span::new("Intro", SpanStyle::default())]),
            heading("Demo"),
            Block::Rule,
            heading("Q&A"),
        ];
        assert_eq!(section_title(&blocks, 0).as_deref(), Some("Demo"));
        assert_eq!(section_title(&blocks, 1).as_deref(), Some("Q&A"));
        assert_eq!(section_title(&blocks, 2), None);
    }
}
