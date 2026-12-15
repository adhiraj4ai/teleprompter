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

    #[error("\"{}\" is not valid UTF-8 text.", path.display())]
    InvalidEncoding { path: PathBuf },
}
