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

/// Indices of the top-level blocks that start a Section.
pub fn section_starts(blocks: &[Block]) -> Vec<usize> {
    blocks
        .iter()
        .enumerate()
        .filter(|(_, block)| block.is_section_start())
        .map(|(index, _)| index)
        .collect()
}
