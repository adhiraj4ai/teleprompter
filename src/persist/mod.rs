//! Loading and saving settings and remembered state.
//!
//! The app talks to a [`Store`]; [`FileStore`] keeps `settings.toml` and `state.json` in the
//! OS config folder. Loading never fails: a missing file gives defaults silently, and an
//! unreadable one gives defaults plus a notice for the presenter.

mod dto;
mod file;

use std::path::PathBuf;

pub use file::{FileStore, migrate_legacy_folders};

use crate::settings::{AppState, Settings};

/// A loaded value, and a message for the presenter if something went wrong on the way.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded<T> {
    pub value: T,
    pub notice: Option<String>,
}

impl<T> Loaded<T> {
    pub fn ok(value: T) -> Self {
        Self {
            value,
            notice: None,
        }
    }
}

/// Why a save failed.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("Could not save \"{}\": {source}", path.display())]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("Could not save \"{}\": {message}", path.display())]
    Encode { path: PathBuf, message: String },
}

/// Where settings and remembered state are kept.
pub trait Store {
    fn load_settings(&self) -> Loaded<Settings>;
    fn save_settings(&self, settings: &Settings) -> Result<(), StoreError>;
    fn load_state(&self) -> Loaded<AppState>;
    fn save_state(&self, state: &AppState) -> Result<(), StoreError>;

    /// An untitled Script kept safe between launches, if there is one.
    fn load_recovery(&self) -> Option<String> {
        None
    }

    /// Keeps an untitled Script's text safe until it's saved somewhere.
    fn save_recovery(&self, _text: &str) -> Result<(), StoreError> {
        Ok(())
    }

    /// Forgets the kept untitled Script.
    fn clear_recovery(&self) {}
}

/// Used when the OS has no config folder: defaults every launch, nothing written.
pub struct NullStore;

impl Store for NullStore {
    fn load_settings(&self) -> Loaded<Settings> {
        Loaded::ok(Settings::default())
    }

    fn save_settings(&self, _settings: &Settings) -> Result<(), StoreError> {
        Ok(())
    }

    fn load_state(&self) -> Loaded<AppState> {
        Loaded::ok(AppState::default())
    }

    fn save_state(&self, _state: &AppState) -> Result<(), StoreError> {
        Ok(())
    }
}
