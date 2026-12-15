//! The Script: the text the presenter reads, loaded from a `.txt` or `.md` file.

mod cue;
mod document;
mod error;
mod format;
mod markdown;
mod model;
mod parse;

pub use document::ScriptDocument;
pub use error::ScriptError;
pub use format::ScriptFormat;
pub use model::{Block, Cell, ImageSource, ListMarker, Span, SpanStyle, section_starts};
pub use parse::parse;
