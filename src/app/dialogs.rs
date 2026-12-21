//! File dialogs behind a trait, so app logic can be tested without a desktop.

use std::path::PathBuf;

pub trait FileDialogs {
    /// Asks for a Script to open. `None` means the presenter cancelled.
    fn pick_script(&self) -> Option<PathBuf>;
    /// Asks where to save, suggesting `default_name`. `None` means cancelled.
    fn pick_save_path(&self, default_name: &str) -> Option<PathBuf>;
    /// Asks for a Whisper speech model file. `None` means cancelled.
    fn pick_voice_model(&self) -> Option<PathBuf>;
}

/// Native dialogs from the OS.
pub struct NativeDialogs;

const EXTENSIONS: [&str; 3] = ["md", "txt", "markdown"];

impl FileDialogs for NativeDialogs {
    fn pick_script(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("Script", &EXTENSIONS)
            .pick_file()
    }

    fn pick_save_path(&self, default_name: &str) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .add_filter("Markdown", &["md"])
            .add_filter("Plain text", &["txt"])
            .set_file_name(default_name)
            .save_file()
    }

    fn pick_voice_model(&self) -> Option<PathBuf> {
        rfd::FileDialog::new()
            .set_title("Choose a Whisper speech model")
            .add_filter("Whisper model", &["bin"])
            .pick_file()
    }
}
