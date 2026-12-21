//! Deciding whether there's speech worth recognising, so silence isn't sent to the
//! recogniser (Whisper tends to invent words for silence).

use super::SAMPLE_RATE;

/// Treats audio as speech when its most recent part is loud enough.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeechGate {
    /// Root-mean-square level that counts as speech, on a 0–1 scale.
    pub threshold: f32,
    /// How much of the newest audio is measured, in seconds.
    pub recent_seconds: f32,
}

impl Default for SpeechGate {
    fn default() -> Self {
        Self {
            threshold: 0.01,
            recent_seconds: 0.8,
        }
    }
}

impl SpeechGate {
    /// Whether the newest part of `audio` (16 kHz mono) sounds like someone speaking.
    pub fn is_speech(&self, audio: &[f32]) -> bool {
        let recent = (self.recent_seconds * SAMPLE_RATE as f32) as usize;
        let tail = &audio[audio.len().saturating_sub(recent)..];
        if tail.is_empty() {
            return false;
        }
        let power = tail.iter().map(|s| s * s).sum::<f32>() / tail.len() as f32;
        power.sqrt() >= self.threshold
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(amplitude: f32, samples: usize) -> Vec<f32> {
        (0..samples)
            .map(|i| amplitude * (i as f32 * 0.05).sin())
            .collect()
    }

    #[test]
    fn talking_passes_and_silence_does_not() {
        let gate = SpeechGate::default();
        assert!(gate.is_speech(&tone(0.2, 16_000)));
        assert!(!gate.is_speech(&tone(0.002, 16_000)));
        assert!(!gate.is_speech(&[]));
    }

    #[test]
    fn only_the_newest_audio_counts() {
        let gate = SpeechGate::default();
        let mut audio = tone(0.3, 32_000);
        audio.extend(vec![0.0; 16_000]);
        assert!(!gate.is_speech(&audio), "speech ended a second ago");
    }
}
