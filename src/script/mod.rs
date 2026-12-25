//! The Script: the text the presenter reads, loaded from a `.txt` or `.md` file.

pub mod autosave;
mod cue;
mod document;
pub mod edit;
mod encoding;
mod error;
mod format;
mod highlight;
mod markdown;
mod model;
mod parse;
mod stats;
pub mod watch;

pub use document::ScriptDocument;
pub use encoding::TextEncoding;
pub use error::ScriptError;
pub use format::ScriptFormat;
pub use highlight::{SourceRun, SourceStyle, highlight_markdown};
pub use model::{
    Block, Cell, ImageSource, ListMarker, SectionTopic, Span, SpanStyle, section_starts,
    section_title, section_topics,
};
pub use parse::parse;
pub use stats::{ScriptStats, stats};
