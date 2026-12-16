use std::path::{Path, PathBuf};

use super::encoding::{self, TextEncoding};
use super::{Block, ScriptError, ScriptFormat, parse};

/// A Script being read and edited: its text, where it lives, and its parsed blocks.
#[derive(Debug, Clone)]
pub struct ScriptDocument {
    path: Option<PathBuf>,
    format: ScriptFormat,
    encoding: TextEncoding,
    text: String,
    saved_text: String,
    blocks: Vec<Block>,
}

impl ScriptDocument {
    /// An empty, unsaved Script. It saves as markdown.
    pub fn new_untitled() -> Self {
        Self::build(
            None,
            ScriptFormat::Markdown,
            TextEncoding::Utf8,
            String::new(),
        )
    }

    /// Reads and decodes a Script file.
    pub fn load(path: &Path) -> Result<Self, ScriptError> {
        let (format, bytes) = read(path)?;
        let (text, encoding) =
            encoding::decode(&bytes).map_err(|_| ScriptError::InvalidEncoding {
                path: path.to_path_buf(),
            })?;
        Ok(Self::build(
            Some(path.to_path_buf()),
            format,
            encoding,
            text,
        ))
    }

    /// Reads a Script whose bytes aren't valid text, replacing what can't be read.
    /// It will be saved as UTF-8.
    pub fn load_lossy(path: &Path) -> Result<Self, ScriptError> {
        let (format, bytes) = read(path)?;
        let text = encoding::decode_lossy(&bytes);
        Ok(Self::build(
            Some(path.to_path_buf()),
            format,
            TextEncoding::Utf8,
            text,
        ))
    }

    fn build(
        path: Option<PathBuf>,
        format: ScriptFormat,
        encoding: TextEncoding,
        text: String,
    ) -> Self {
        let blocks = parse_for(path.as_deref(), &text, format);
        Self {
            path,
            format,
            encoding,
            saved_text: text.clone(),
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

    pub fn encoding(&self) -> TextEncoding {
        self.encoding
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// True when the text differs from what was last loaded or saved.
    pub fn is_dirty(&self) -> bool {
        self.text != self.saved_text
    }

    /// Replaces the text after an edit and re-parses it.
    pub fn set_text(&mut self, text: String) {
        if text == self.text {
            return;
        }
        self.blocks = parse_for(self.path.as_deref(), &text, self.format);
        self.text = text;
    }

    /// Writes the Script back to its own file.
    pub fn save(&mut self) -> Result<(), ScriptError> {
        let path = self.path.clone().ok_or(ScriptError::NoPath)?;
        self.write_to(&path)
    }

    /// Writes the Script to a new file, which becomes its home. The extension sets the format.
    pub fn save_as(&mut self, path: &Path) -> Result<(), ScriptError> {
        let format = ScriptFormat::from_path(path)?;
        self.write_to(path)?;
        self.path = Some(path.to_path_buf());
        self.format = format;
        self.blocks = parse_for(self.path.as_deref(), &self.text, self.format);
        Ok(())
    }

    fn write_to(&mut self, path: &Path) -> Result<(), ScriptError> {
        write_atomically(path, &encoding::encode(&self.text, self.encoding)).map_err(|source| {
            ScriptError::Write {
                path: path.to_path_buf(),
                source,
            }
        })?;
        self.saved_text = self.text.clone();
        Ok(())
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

fn read(path: &Path) -> Result<(ScriptFormat, Vec<u8>), ScriptError> {
    let format = ScriptFormat::from_path(path)?;
    let bytes = std::fs::read(path).map_err(|source| ScriptError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    Ok((format, bytes))
}

fn parse_for(path: Option<&Path>, text: &str, format: ScriptFormat) -> Vec<Block> {
    parse(text, format, path.and_then(Path::parent))
}

/// Writes `bytes` to a temporary file beside `path`, then puts it in place, so a crash
/// or full disk mid-save never leaves half a Script. Keeps the old file's permissions.
fn write_atomically(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut temp_name = path.as_os_str().to_owned();
    temp_name.push(".teleprompter-tmp");
    let temp = PathBuf::from(temp_name);
    std::fs::write(&temp, bytes)?;
    if let Ok(meta) = std::fs::metadata(path) {
        let _ = std::fs::set_permissions(&temp, meta.permissions());
    }
    std::fs::rename(&temp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&temp);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &tempfile::TempDir, name: &str, bytes: &[u8]) -> PathBuf {
        let path = dir.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn loads_a_txt_file_into_paragraphs() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(&dir, "talk.txt", b"Hello.\n\nWorld.");

        let doc = ScriptDocument::load(&path).unwrap();

        assert_eq!(doc.format(), ScriptFormat::PlainText);
        assert_eq!(doc.blocks().len(), 2);
        assert_eq!(doc.display_name(), "talk.txt");
        assert!(!doc.is_dirty());
    }

    #[test]
    fn missing_file_is_a_read_error_naming_the_path() {
        let err = ScriptDocument::load(Path::new("/definitely/not/here.txt")).unwrap_err();
        assert!(matches!(err, ScriptError::Read { .. }));
        assert!(err.to_string().contains("here.txt"));
    }

    #[test]
    fn invalid_bytes_are_rejected_but_can_be_opened_lossily() {
        let dir = tempfile::tempdir().unwrap();
        let path = write(&dir, "bad.txt", &[b'a', 0xFF, b'b']);

        assert!(matches!(
            ScriptDocument::load(&path),
            Err(ScriptError::InvalidEncoding { .. })
        ));
        let doc = ScriptDocument::load_lossy(&path).unwrap();
        assert_eq!(doc.text(), "a\u{FFFD}b");
        assert_eq!(doc.encoding(), TextEncoding::Utf8);
    }

    #[test]
    fn editing_reparses_and_marks_dirty_until_undone() {
        let mut doc = ScriptDocument::new_untitled();
        doc.set_text("# Hi".into());
        assert!(doc.is_dirty());
        assert!(matches!(doc.blocks()[0], Block::Heading { .. }));

        doc.set_text(String::new());
        assert!(!doc.is_dirty());
    }

    #[test]
    fn save_writes_back_in_the_original_encoding() {
        let dir = tempfile::tempdir().unwrap();
        let original = encoding::encode("Hello", TextEncoding::Utf16Le);
        let path = write(&dir, "talk.txt", &original);
        let mut doc = ScriptDocument::load(&path).unwrap();

        doc.set_text("Hello again".into());
        doc.save().unwrap();

        assert!(!doc.is_dirty());
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(
            bytes,
            encoding::encode("Hello again", TextEncoding::Utf16Le)
        );
    }

    #[test]
    fn untitled_script_needs_save_as() {
        let mut doc = ScriptDocument::new_untitled();
        assert!(matches!(doc.save(), Err(ScriptError::NoPath)));
        assert_eq!(doc.display_name(), "Untitled");
        assert_eq!(doc.format(), ScriptFormat::Markdown);
    }

    #[test]
    fn save_as_moves_the_script_and_takes_the_new_format() {
        let dir = tempfile::tempdir().unwrap();
        let mut doc = ScriptDocument::new_untitled();
        doc.set_text("# Not a heading in txt".into());
        let path = dir.path().join("talk.txt");

        doc.save_as(&path).unwrap();

        assert_eq!(doc.path(), Some(path.as_path()));
        assert_eq!(doc.format(), ScriptFormat::PlainText);
        assert!(matches!(doc.blocks()[0], Block::Paragraph(_)));
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "# Not a heading in txt"
        );
    }

    #[test]
    fn save_as_rejects_unsupported_extensions_without_writing() {
        let dir = tempfile::tempdir().unwrap();
        let mut doc = ScriptDocument::new_untitled();
        let path = dir.path().join("talk.pdf");
        assert!(matches!(
            doc.save_as(&path),
            Err(ScriptError::UnsupportedExtension { .. })
        ));
        assert!(!path.exists());
    }

    #[test]
    fn a_failed_save_keeps_the_script_dirty() {
        let mut doc = ScriptDocument::new_untitled();
        doc.set_text("text".into());
        let err = doc.save_as(Path::new("/no/such/dir/talk.md")).unwrap_err();
        assert!(matches!(err, ScriptError::Write { .. }));
        assert!(doc.is_dirty());
        assert_eq!(doc.path(), None);
    }
}
