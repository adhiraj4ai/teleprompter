use std::path::Path;

use super::ScriptError;

/// How a Script's text is interpreted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptFormat {
    /// `.txt`: plain text, never markdown-parsed.
    PlainText,
    /// `.md` / `.markdown`: CommonMark with GitHub extensions.
    Markdown,
}

impl ScriptFormat {
    /// Picks the format from a file's extension (case-insensitive).
    pub fn from_path(path: &Path) -> Result<Self, ScriptError> {
        let extension = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase);
        match extension.as_deref() {
            Some("txt") => Ok(Self::PlainText),
            Some("md" | "markdown") => Ok(Self::Markdown),
            _ => Err(ScriptError::UnsupportedExtension {
                path: path.to_path_buf(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn txt_is_plain_text() {
        assert_eq!(
            ScriptFormat::from_path(Path::new("talk.txt")).unwrap(),
            ScriptFormat::PlainText
        );
    }

    #[test]
    fn md_and_markdown_are_markdown_in_any_case() {
        for name in ["talk.md", "talk.MD", "talk.markdown"] {
            assert_eq!(
                ScriptFormat::from_path(Path::new(name)).unwrap(),
                ScriptFormat::Markdown,
                "{name}"
            );
        }
    }

    #[test]
    fn other_extensions_are_rejected() {
        for name in ["talk.pdf", "talk", "talk.md.bak"] {
            assert!(matches!(
                ScriptFormat::from_path(Path::new(name)),
                Err(ScriptError::UnsupportedExtension { .. })
            ));
        }
    }
}
