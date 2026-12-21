//! The boundary between the app and whatever listens to the presenter.

use std::path::{Path, PathBuf};

/// Why Voice follow can't listen, or stopped listening.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VoiceError {
    #[error("Voice follow isn't part of this build of Teleprompter.")]
    Unavailable,
    #[error(
        "Voice follow needs a speech model. Choose a Whisper model file (.bin) under \
         Settings › Reading."
    )]
    NoModel,
    #[error("The speech model {} could not be loaded: {reason}", path.display())]
    Model { path: PathBuf, reason: String },
    #[error("No microphone was found. Connect one, then turn Voice follow on again.")]
    NoMicrophone,
    #[error("The microphone could not be used: {0}")]
    Microphone(String),
    #[error("Speech recognition stopped: {0}")]
    Recognition(String),
}

/// Something the listener reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceEvent {
    /// The model is loaded and the microphone is on.
    Listening,
    /// Recently spoken words, normalised, oldest first.
    Heard(Vec<String>),
    /// Listening ended because of `VoiceError`. Start again to retry.
    Stopped(VoiceError),
}

/// Listens to the presenter and reports what they said.
pub trait VoiceService {
    /// Whether this build can listen at all.
    fn available(&self) -> bool;
    /// Starts listening with the speech model at `model`. Loading happens in the
    /// background: [`VoiceEvent::Listening`] or [`VoiceEvent::Stopped`] follows.
    fn start(&mut self, model: &Path) -> Result<(), VoiceError>;
    /// Stops listening and turns the microphone off.
    fn stop(&mut self);
    fn is_running(&self) -> bool;
    /// What the presenter is about to say, to help the recogniser with the Script's words.
    fn set_hint(&mut self, hint: &str);
    /// Takes the events reported since the last call.
    fn poll(&mut self) -> Vec<VoiceEvent>;
}

/// For builds without Voice follow, and for tests.
#[derive(Debug, Default)]
pub struct NoVoice;

impl VoiceService for NoVoice {
    fn available(&self) -> bool {
        false
    }

    fn start(&mut self, _model: &Path) -> Result<(), VoiceError> {
        Err(VoiceError::Unavailable)
    }

    fn stop(&mut self) {}

    fn is_running(&self) -> bool {
        false
    }

    fn set_hint(&mut self, _hint: &str) {}

    fn poll(&mut self) -> Vec<VoiceEvent> {
        Vec::new()
    }
}
