use std::path::{Path, PathBuf};

use super::{Block, ScriptError, ScriptFormat, parse};

/// A Script as loaded into the app: its text, where it came from, and its parsed blocks.
#[derive(Debug, Clone)]
pub struct ScriptDocument {
    path: Option<PathBuf>,
    format: ScriptFormat,
    text: String,
    blocks: Vec<Block>,
}

impl ScriptDocument {
    /// An empty, unsaved Script.
    pub fn new_untitled() -> Self {
        Self::from_text(None, ScriptFormat::Markdown, String::new())
    }

    /// Reads and decodes a Script file.
    pub fn load(path: &Path) -> Result<Self, ScriptError> {
        let format = ScriptFormat::from_path(path)?;
        let bytes = std::fs::read(path).map_err(|source| ScriptError::Read {
            path: path.to_path_buf(),
            source,
        })?;
        Self::from_bytes(path, format, bytes)
    }

    /// Builds a Script from file bytes already in memory.
    pub fn from_bytes(
        path: &Path,
        format: ScriptFormat,
        bytes: Vec<u8>,
    ) -> Result<Self, ScriptError> {
        let text = String::from_utf8(bytes).map_err(|_| ScriptError::InvalidEncoding {
            path: path.to_path_buf(),
        })?;
        Ok(Self::from_text(Some(path.to_path_buf()), format, text))
    }

    fn from_text(path: Option<PathBuf>, format: ScriptFormat, text: String) -> Self {
        let base_dir = path.as_deref().and_then(Path::parent);
        let blocks = parse(&text, format, base_dir);
        Self {
            path,
            format,
            text,
            blocks,
        }
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn format(&self) -> ScriptFormat {
        self.format
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// A short name for window titles.
    pub fn display_name(&self) -> String {
        self.path
            .as_deref()
            .and_then(Path::file_name)
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Untitled".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_a_txt_file_into_paragraphs() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("talk.txt");
        std::fs::write(&path, "Hello.\n\nWorld.").unwrap();

        let doc = ScriptDocument::load(&path).unwrap();

        assert_eq!(doc.format(), ScriptFormat::PlainText);
        assert_eq!(doc.blocks().len(), 2);
        assert_eq!(doc.display_name(), "talk.txt");
        assert_eq!(doc.path(), Some(path.as_path()));
    }

    #[test]
    fn missing_file_is_a_read_error_naming_the_path() {
        let err = ScriptDocument::load(Path::new("/definitely/not/here.txt")).unwrap_err();
        assert!(matches!(err, ScriptError::Read { .. }));
        assert!(err.to_string().contains("here.txt"));
    }

    #[test]
    fn invalid_utf8_is_rejected() {
        let err = ScriptDocument::from_bytes(
            Path::new("bad.txt"),
            ScriptFormat::PlainText,
            vec![0xff, 0xfe, 0xfd],
        )
        .unwrap_err();
        assert!(matches!(err, ScriptError::InvalidEncoding { .. }));
    }

    #[test]
    fn untitled_script_is_empty_markdown() {
        let doc = ScriptDocument::new_untitled();
        assert_eq!(doc.display_name(), "Untitled");
        assert_eq!(doc.format(), ScriptFormat::Markdown);
        assert!(doc.blocks().is_empty());
    }
}
