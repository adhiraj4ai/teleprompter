use std::path::PathBuf;

/// Everything that can go wrong while loading or saving a Script.
#[derive(Debug, thiserror::Error)]
pub enum ScriptError {
    #[error("\"{}\" is not a Script file. Open a .txt or .md file.", path.display())]
    UnsupportedExtension { path: PathBuf },

    #[error("Could not read \"{}\": {source}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("\"{}\" is not UTF-8 or UTF-16 text.", path.display())]
    InvalidEncoding { path: PathBuf },

    #[error("Could not save \"{}\": {source}", path.display())]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("This Script has not been saved yet. Use Save As to choose where.")]
    NoPath,
}
