//! [`Store`] backed by two files in a folder.

use std::ffi::OsString;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::dto::{SettingsFile, StateFile};
use super::{Loaded, Store, StoreError};
use crate::settings::{AppState, Settings};

const SETTINGS_FILE: &str = "settings.toml";
/// An untitled Script kept safe between launches.
const RECOVERY_FILE: &str = "untitled-recovery.md";
const STATE_FILE: &str = "state.json";

/// Keeps `settings.toml` and `state.json` in one folder.
pub struct FileStore {
    dir: PathBuf,
}

/// How one file is turned into text and back.
struct Codec<D> {
    /// Names the file in messages to the presenter.
    what: &'static str,
    decode: fn(&str) -> Result<D, String>,
    encode: fn(&D) -> Result<String, String>,
}

const SETTINGS_CODEC: Codec<SettingsFile> = Codec {
    what: "settings",
    decode: |text| toml::from_str(text).map_err(|e| e.to_string()),
    encode: |file| toml::to_string_pretty(file).map_err(|e| e.to_string()),
};

const STATE_CODEC: Codec<StateFile> = Codec {
    what: "list of recent Scripts",
    decode: |text| serde_json::from_str(text).map_err(|e| e.to_string()),
    encode: |file| serde_json::to_string_pretty(file).map_err(|e| e.to_string()),
};

/// The app's name before it was Lectern. Settings and downloaded models made under it
/// are moved across on first launch, so a rename doesn't lose them.
const LEGACY_NAME: &str = "Teleprompter";

/// Moves the folders the app kept under its old name to where they live now. A folder
/// that's already in its new place, or can't be moved, is left alone.
pub fn migrate_legacy_folders() {
    let (Some(old), Some(new)) = (
        directories::ProjectDirs::from("", "", LEGACY_NAME),
        directories::ProjectDirs::from("", "", "Lectern"),
    ) else {
        return;
    };
    for (from, to) in [
        (old.config_dir(), new.config_dir()),
        (old.data_dir(), new.data_dir()),
    ] {
        move_folder(from, to);
    }
}

/// Renames `from` to `to` when `from` exists and `to` doesn't. True when it moved.
fn move_folder(from: &Path, to: &Path) -> bool {
    if from == to || !from.is_dir() || to.exists() {
        return false;
    }
    if let Some(parent) = to.parent()
        && std::fs::create_dir_all(parent).is_err()
    {
        return false;
    }
    std::fs::rename(from, to).is_ok()
}

impl FileStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// The OS's per-user config folder for this app, if the OS has one.
    pub fn in_config_dir() -> Option<Self> {
        directories::ProjectDirs::from("", "", "Lectern").map(|dirs| Self::new(dirs.config_dir()))
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn load<D: DeserializeOwned + Default>(&self, name: &str, codec: &Codec<D>) -> Loaded<D> {
        let path = self.dir.join(name);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) if err.kind() == ErrorKind::NotFound => return Loaded::ok(D::default()),
            Err(err) => {
                return Loaded {
                    value: D::default(),
                    notice: Some(format!(
                        "Could not read your {} ({err}), so defaults are in use for now.",
                        codec.what
                    )),
                };
            }
        };
        match (codec.decode)(&text) {
            Ok(value) => Loaded::ok(value),
            Err(reason) => Loaded {
                value: D::default(),
                notice: Some(set_aside(&path, codec.what, &reason)),
            },
        }
    }

    fn save<D: Serialize>(&self, name: &str, codec: &Codec<D>, file: &D) -> Result<(), StoreError> {
        let path = self.dir.join(name);
        let text = (codec.encode)(file).map_err(|message| StoreError::Encode {
            path: path.clone(),
            message,
        })?;
        write_atomically(&path, &text).map_err(|source| StoreError::Write { path, source })
    }
}

impl Store for FileStore {
    fn load_settings(&self) -> Loaded<Settings> {
        let loaded = self.load(SETTINGS_FILE, &SETTINGS_CODEC);
        Loaded {
            value: loaded.value.into(),
            notice: loaded.notice,
        }
    }

    fn save_settings(&self, settings: &Settings) -> Result<(), StoreError> {
        self.save(
            SETTINGS_FILE,
            &SETTINGS_CODEC,
            &SettingsFile::from(settings),
        )
    }

    fn load_state(&self) -> Loaded<AppState> {
        let loaded = self.load(STATE_FILE, &STATE_CODEC);
        Loaded {
            value: loaded.value.into(),
            notice: loaded.notice,
        }
    }

    fn save_state(&self, state: &AppState) -> Result<(), StoreError> {
        self.save(STATE_FILE, &STATE_CODEC, &StateFile::from(state))
    }

    fn load_recovery(&self) -> Option<String> {
        std::fs::read_to_string(self.dir.join(RECOVERY_FILE))
            .ok()
            .filter(|text| !text.trim().is_empty())
    }

    fn save_recovery(&self, text: &str) -> Result<(), StoreError> {
        let path = self.dir.join(RECOVERY_FILE);
        write_atomically(&path, text).map_err(|source| StoreError::Write { path, source })
    }

    fn clear_recovery(&self) {
        let _ = std::fs::remove_file(self.dir.join(RECOVERY_FILE));
    }
}

/// Renames a corrupt file to `<name>.bad` so the next save doesn't overwrite it,
/// and returns the notice that explains what happened.
fn set_aside(path: &Path, what: &str, reason: &str) -> String {
    let bad = with_suffix(path, ".bad");
    let kept = match std::fs::rename(path, &bad) {
        Ok(()) => format!("The old file was kept as \"{}\".", bad.display()),
        Err(err) => format!("It could not be moved aside ({err}) and will be replaced."),
    };
    // Parser messages can span several lines with a source excerpt; the first says enough.
    let reason = reason.lines().next().unwrap_or_default().trim();
    format!("Your {what} could not be read ({reason}), so defaults are in use. {kept}")
}

/// Writes through a temporary file and a rename, so a crash never leaves half a file.
fn write_atomically(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temp = with_suffix(path, ".tmp");
    std::fs::write(&temp, text)?;
    std::fs::rename(&temp, path)
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name: OsString = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Placement, Point, Rgb};

    #[test]
    fn a_folder_from_the_old_name_moves_to_the_new_one() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("Teleprompter");
        let new = dir.path().join("Lectern");
        std::fs::create_dir_all(old.join("models")).unwrap();
        std::fs::write(old.join("settings.toml"), "x").unwrap();
        assert!(move_folder(&old, &new));
        assert!(!old.exists());
        assert_eq!(
            std::fs::read_to_string(new.join("settings.toml")).unwrap(),
            "x"
        );
        assert!(new.join("models").is_dir());
    }

    #[test]
    fn a_folder_already_in_place_is_never_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("Teleprompter");
        let new = dir.path().join("Lectern");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(new.join("settings.toml"), "kept").unwrap();
        assert!(!move_folder(&old, &new));
        assert!(old.is_dir());
        assert_eq!(
            std::fs::read_to_string(new.join("settings.toml")).unwrap(),
            "kept"
        );
        // Nothing to move at all.
        assert!(!move_folder(
            &dir.path().join("missing"),
            &dir.path().join("elsewhere")
        ));
    }

    fn store() -> (tempfile::TempDir, FileStore) {
        let dir = tempfile::tempdir().unwrap();
        let store = FileStore::new(dir.path().join("Lectern"));
        (dir, store)
    }

    fn custom_settings() -> Settings {
        let mut settings = Settings::default();
        settings.appearance.text_color = Rgb(255, 230, 0);
        settings.appearance.background_color = Rgb(10, 20, 30);
        settings.appearance.set_transparency(0.75);
        settings.appearance.always_on_top = false;
        settings.appearance.mirror = true;
        settings.appearance.placement = Placement::Custom(Point { x: 120.0, y: 64.0 });
        settings.speed = crate::reading::SpeedLevel::new(9);
        settings.countdown = false;
        settings.mouse.wheel = crate::settings::WheelAction::ScrollAndKeepPlaying;
        settings.mouse.click = crate::settings::ClickAction::Nothing;
        settings
    }

    #[test]
    fn missing_files_load_defaults_without_a_notice() {
        let (_dir, store) = store();
        assert_eq!(store.load_settings(), Loaded::ok(Settings::default()));
        assert_eq!(store.load_state(), Loaded::ok(AppState::default()));
    }

    #[test]
    fn settings_round_trip_and_the_folder_is_created() {
        let (_dir, store) = store();
        let settings = custom_settings();

        store.save_settings(&settings).unwrap();

        assert!(store.dir().join(SETTINGS_FILE).is_file());
        assert_eq!(store.load_settings(), Loaded::ok(settings));
    }

    #[test]
    fn click_through_is_not_written() {
        let (_dir, store) = store();
        let mut settings = Settings::default();
        settings.appearance.click_through = true;

        store.save_settings(&settings).unwrap();

        let text = std::fs::read_to_string(store.dir().join(SETTINGS_FILE)).unwrap();
        assert!(
            !text
                .lines()
                .any(|line| line.trim_start().starts_with("click_through")),
            "{text}"
        );
        assert!(!store.load_settings().value.appearance.click_through);
    }

    #[test]
    fn state_round_trips() {
        let (_dir, store) = store();
        let mut state = AppState::default();
        state.opened(Path::new("/talks/a.md"));
        state.opened(Path::new("/talks/b.txt"));
        state.set_section(Path::new("/talks/a.md"), Some(3));
        state.share_tip_seen = true;

        store.save_state(&state).unwrap();

        assert_eq!(store.load_state(), Loaded::ok(state));
    }

    #[test]
    fn a_corrupt_settings_file_is_set_aside_with_a_notice() {
        let (_dir, store) = store();
        std::fs::create_dir_all(store.dir()).unwrap();
        let path = store.dir().join(SETTINGS_FILE);
        std::fs::write(&path, "prompter = [not toml").unwrap();

        let loaded = store.load_settings();

        assert_eq!(loaded.value, Settings::default());
        let notice = loaded.notice.expect("a notice");
        assert!(notice.contains("settings.toml.bad"), "{notice}");
        assert!(!notice.contains('\n'), "one line: {notice}");
        assert!(!path.exists());
        assert_eq!(
            std::fs::read_to_string(store.dir().join("settings.toml.bad")).unwrap(),
            "prompter = [not toml"
        );
    }

    #[test]
    fn a_corrupt_state_file_is_set_aside_with_a_notice() {
        let (_dir, store) = store();
        std::fs::create_dir_all(store.dir()).unwrap();
        std::fs::write(store.dir().join(STATE_FILE), "{\"recent\": 5}").unwrap();

        let loaded = store.load_state();

        assert_eq!(loaded.value, AppState::default());
        assert!(loaded.notice.is_some());
        assert!(store.dir().join("state.json.bad").is_file());
    }

    #[test]
    fn a_bad_colour_counts_as_corrupt() {
        let (_dir, store) = store();
        std::fs::create_dir_all(store.dir()).unwrap();
        std::fs::write(
            store.dir().join(SETTINGS_FILE),
            "[prompter]\ntext_color = \"yellow\"\n",
        )
        .unwrap();

        let loaded = store.load_settings();

        assert!(loaded.notice.is_some());
        assert_eq!(loaded.value, Settings::default());
    }

    #[test]
    fn saving_over_an_existing_file_leaves_no_temp_file() {
        let (_dir, store) = store();
        store.save_settings(&Settings::default()).unwrap();
        store.save_settings(&custom_settings()).unwrap();

        let names: Vec<_> = std::fs::read_dir(store.dir())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, [SETTINGS_FILE]);
    }

    #[test]
    fn a_save_that_cannot_write_reports_the_path() {
        let dir = tempfile::tempdir().unwrap();
        // A file where the folder should be.
        let blocker = dir.path().join("Lectern");
        std::fs::write(&blocker, "").unwrap();
        let store = FileStore::new(&blocker);

        let err = store.save_settings(&Settings::default()).unwrap_err();

        assert!(matches!(err, StoreError::Write { .. }));
        assert!(err.to_string().contains("settings.toml"), "{err}");
    }

    #[test]
    fn an_untitled_script_is_kept_and_forgotten() {
        let (_dir, store) = store();
        assert_eq!(store.load_recovery(), None);
        store.save_recovery("Draft talk.").unwrap();
        assert_eq!(store.load_recovery().as_deref(), Some("Draft talk."));
        store.clear_recovery();
        assert_eq!(store.load_recovery(), None);
    }
}
