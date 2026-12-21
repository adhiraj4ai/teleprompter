//! Voice follow: the Script scrolls with the presenter's voice.
//!
//! The pure part (no egui, no audio) lives here: turning text into comparable words
//! ([`words`]), the Script's words with their scroll offsets ([`ScriptWords`]), and
//! finding the presenter's place from what was heard ([`Tracker`], [`VoiceFollow`]).
//! Listening and recognising speech sit behind [`VoiceService`], so the app can be
//! tested without a microphone.

mod follow;
pub mod listen;
pub mod models;
mod script_words;
mod service;
mod tracker;
pub mod words;

pub use follow::VoiceFollow;
pub use models::{DownloadEvent, ModelDownloads, NoDownloads, SpeechModel};
pub use script_words::{ScriptWord, ScriptWords};
pub use service::{NoVoice, VoiceError, VoiceEvent, VoiceService};
pub use tracker::Tracker;
