//! The Script: the text the presenter reads, loaded from a `.txt` or `.md` file.

mod document;
mod error;
mod format;
mod parse;

pub use document::ScriptDocument;
pub use error::ScriptError;
pub use format::ScriptFormat;
pub use parse::{Block, parse};
