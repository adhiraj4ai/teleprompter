//! Speech recognition on this computer with whisper.cpp.

use std::path::Path;

use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState,
};

use super::microphone::Microphone;
use super::{Engine, Transcriber};
use crate::voice::VoiceError;

/// Opens the default microphone and a Whisper model.
#[derive(Debug, Default, Clone, Copy)]
pub struct WhisperEngine;

impl Engine for WhisperEngine {
    type Audio = Microphone;
    type Transcriber = WhisperTranscriber;

    fn open(&self, model: &Path) -> Result<(Microphone, WhisperTranscriber), VoiceError> {
        // Load the model first: a bad model shouldn't switch the microphone on.
        let transcriber = WhisperTranscriber::load(model)?;
        Ok((Microphone::open()?, transcriber))
    }
}

/// A loaded Whisper model, ready to recognise short pieces of audio.
pub struct WhisperTranscriber {
    state: WhisperState,
    threads: i32,
}

impl WhisperTranscriber {
    pub fn load(model: &Path) -> Result<Self, VoiceError> {
        let failed = |reason: String| VoiceError::Model {
            path: model.to_owned(),
            reason,
        };
        if !model.is_file() {
            return Err(failed("the file isn't there".into()));
        }
        let path = model
            .to_str()
            .ok_or_else(|| failed("its path isn't valid text".into()))?;
        let context = WhisperContext::new_with_params(path, WhisperContextParameters::default())
            .map_err(|err| failed(err.to_string()))?;
        let state = context
            .create_state()
            .map_err(|err| failed(err.to_string()))?;
        let threads =
            std::thread::available_parallelism().map_or(2, |n| n.get().clamp(1, 4)) as i32;
        Ok(Self { state, threads })
    }
}

/// Whisper's encoder positions for `samples` of 16 kHz audio (50 a second), with a
/// margin so the end of a word isn't cut, and never more than a full 30 second window.
fn audio_context(samples: usize) -> i32 {
    const POSITIONS_PER_SECOND: usize = 50;
    const MARGIN: usize = 50;
    const FULL: usize = 1500;
    let positions = samples * POSITIONS_PER_SECOND / 16_000 + MARGIN;
    positions.min(FULL) as i32
}

impl Transcriber for WhisperTranscriber {
    fn transcribe(&mut self, audio: &[f32], hint: &str) -> Result<String, VoiceError> {
        // Greedy decoding with no carried-over context: fast, and each window stands alone.
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_n_threads(self.threads);
        params.set_language(Some("en"));
        params.set_no_context(true);
        // The model would otherwise look at 30 seconds of audio, nearly all of it padding.
        // Looking at only as much as there is makes recognition about three times faster.
        params.set_audio_ctx(audio_context(audio.len()));
        params.set_single_segment(true);
        params.set_no_timestamps(true);
        params.set_suppress_blank(true);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        if !hint.is_empty() {
            // Priming with the Script's own words helps with names and jargon.
            params.set_initial_prompt(hint);
        }
        self.state
            .full(params, audio)
            .map_err(|err| VoiceError::Recognition(err.to_string()))?;
        let mut text = String::new();
        for segment in self.state.as_iter() {
            let piece = segment
                .to_str_lossy()
                .map_err(|err| VoiceError::Recognition(err.to_string()))?;
            text.push_str(&piece);
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_audio_context_follows_the_length_of_the_audio() {
        // Four seconds: 200 positions and a second of margin.
        assert_eq!(audio_context(64_000), 250);
        assert_eq!(audio_context(0), 50);
        assert_eq!(audio_context(16_000 * 60), 1500);
    }
}
