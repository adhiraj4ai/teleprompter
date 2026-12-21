//! One round of listening: check for speech, recognise it, and return its words.

use super::SpeechGate;
use crate::voice::VoiceError;
use crate::voice::words::words;

/// Turns 16 kHz mono audio into text.
pub trait Transcriber {
    /// Recognises `audio`. `hint` holds words the speaker is likely saying.
    fn transcribe(&mut self, audio: &[f32], hint: &str) -> Result<String, VoiceError>;
}

/// Recognises speech with a [`Transcriber`], skipping silence.
pub struct Listener<T> {
    transcriber: T,
    gate: SpeechGate,
}

impl<T: Transcriber> Listener<T> {
    pub fn new(transcriber: T, gate: SpeechGate) -> Self {
        Self { transcriber, gate }
    }

    /// The spoken words in `audio`, `None` when there's no speech to recognise.
    pub fn listen(&mut self, audio: &[f32], hint: &str) -> Result<Option<Vec<String>>, VoiceError> {
        if !self.gate.is_speech(audio) {
            return Ok(None);
        }
        let text = self.transcriber.transcribe(audio, hint)?;
        let heard = words(&without_annotations(&text));
        Ok((!heard.is_empty()).then_some(heard))
    }
}

/// Drops what recognisers write about sounds rather than words: "(music)", "*laughs*",
/// "[BLANK_AUDIO]". Square brackets are already skipped as Cues by [`words`].
fn without_annotations(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut depth = 0_u32;
    let mut in_stars = false;
    for ch in text.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            '*' => in_stars = !in_stars,
            _ if depth == 0 && !in_stars => kept.push(ch),
            _ => {}
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixed(Result<String, VoiceError>, usize);

    impl Transcriber for Fixed {
        fn transcribe(&mut self, _audio: &[f32], _hint: &str) -> Result<String, VoiceError> {
            self.1 += 1;
            self.0.clone()
        }
    }

    fn loud() -> Vec<f32> {
        (0..16_000).map(|i| 0.3 * (i as f32 * 0.05).sin()).collect()
    }

    #[test]
    fn speech_comes_back_as_words() {
        let mut listener =
            Listener::new(Fixed(Ok(" Hello, world!".into()), 0), SpeechGate::default());
        assert_eq!(
            listener.listen(&loud(), "").unwrap(),
            Some(vec!["hello".to_owned(), "world".to_owned()])
        );
    }

    #[test]
    fn silence_is_never_sent_to_the_recogniser() {
        let mut listener = Listener::new(Fixed(Ok("Thank you.".into()), 0), SpeechGate::default());
        assert_eq!(listener.listen(&vec![0.0; 16_000], "").unwrap(), None);
        assert_eq!(listener.transcriber.1, 0);
    }

    #[test]
    fn sound_annotations_are_not_words() {
        let text = "[BLANK_AUDIO] (music) *laughs* okay";
        let mut listener = Listener::new(Fixed(Ok(text.into()), 0), SpeechGate::default());
        assert_eq!(
            listener.listen(&loud(), "").unwrap(),
            Some(vec!["okay".to_owned()])
        );
        let mut empty = Listener::new(Fixed(Ok("(silence)".into()), 0), SpeechGate::default());
        assert_eq!(empty.listen(&loud(), "").unwrap(), None);
    }

    #[test]
    fn recogniser_errors_are_passed_on() {
        let failure = VoiceError::Recognition("out of memory".into());
        let mut listener = Listener::new(Fixed(Err(failure.clone()), 0), SpeechGate::default());
        assert_eq!(listener.listen(&loud(), ""), Err(failure));
    }
}
