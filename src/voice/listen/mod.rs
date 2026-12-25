//! Listening: microphone audio in, recognised words out, on a background thread.
//!
//! The parts that decide anything ([`SampleBuffer`], [`SpeechGate`], [`Listener`] and the
//! worker loop) are plain Rust over two small traits, so they are tested without a
//! microphone or a model. The microphone (cpal) and the recogniser (whisper.cpp) come
//! with the `voice` feature.

mod buffer;
mod gate;
mod listener;
#[cfg(feature = "voice")]
mod microphone;
#[cfg(feature = "voice")]
mod whisper;
mod worker;

pub use buffer::{SAMPLE_RATE, SampleBuffer};
pub use gate::SpeechGate;
pub use listener::{Listener, Transcriber};
pub use worker::{AudioSource, BackgroundVoice, Engine};

use super::VoiceService;

/// The listener this build offers: whisper.cpp on the microphone with the `voice`
/// feature, otherwise one that explains Voice follow isn't available.
pub fn voice_service(repaint: impl Fn() + Send + Sync + 'static) -> Box<dyn VoiceService> {
    #[cfg(feature = "voice")]
    {
        Box::new(BackgroundVoice::new(whisper::WhisperEngine, repaint))
    }
    #[cfg(not(feature = "voice"))]
    {
        let _ = repaint;
        Box::new(super::NoVoice)
    }
}

/// Downloads speech models in this build, or says it can't without the `voice` feature.
pub fn model_downloads(
    repaint: impl Fn() + Send + Sync + 'static,
) -> Box<dyn super::ModelDownloads> {
    #[cfg(feature = "voice")]
    {
        Box::new(super::models::BackgroundDownloads::new(repaint))
    }
    #[cfg(not(feature = "voice"))]
    {
        let _ = repaint;
        Box::new(super::NoDownloads)
    }
}
