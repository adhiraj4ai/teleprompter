//! Runs a [`Listener`] on a background thread and reports through [`VoiceService`].

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use super::{Listener, SAMPLE_RATE, SpeechGate, Transcriber};
use crate::voice::{VoiceError, VoiceEvent, VoiceService};

/// How often the newest audio is recognised.
const STEP: Duration = Duration::from_millis(300);
/// How much of the newest audio each round recognises. Long enough for a phrase, short
/// enough to recognise quickly.
const WINDOW_SECONDS: f32 = 4.0;

/// Recent audio from a microphone.
pub trait AudioSource {
    /// The newest `count` samples at 16 kHz mono, or why the microphone stopped.
    fn latest(&self, count: usize) -> Result<Vec<f32>, VoiceError>;
}

/// Opens the microphone and loads the recogniser, on the listening thread (audio streams
/// may not be movable between threads).
pub trait Engine: Send + 'static {
    type Audio: AudioSource;
    type Transcriber: Transcriber;
    fn open(&self, model: &Path) -> Result<(Self::Audio, Self::Transcriber), VoiceError>;
}

/// A running listening thread.
struct Worker {
    stop: Arc<AtomicBool>,
    events: Receiver<VoiceEvent>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        // The thread notices within one step and closes the microphone. It isn't joined,
        // so the window never waits on a recognition in progress.
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// A [`VoiceService`] that listens on its own thread with any [`Engine`].
pub struct BackgroundVoice<E> {
    engine: Arc<E>,
    repaint: Arc<dyn Fn() + Send + Sync>,
    hint: Arc<Mutex<String>>,
    worker: Option<Worker>,
    step: Duration,
}

impl<E: Engine + Sync> BackgroundVoice<E> {
    /// `repaint` wakes the window when there's something to collect.
    pub fn new(engine: E, repaint: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            engine: Arc::new(engine),
            repaint: Arc::new(repaint),
            hint: Arc::default(),
            worker: None,
            step: STEP,
        }
    }

    /// Listens more often than usual, for tests.
    pub fn with_step(mut self, step: Duration) -> Self {
        self.step = step;
        self
    }
}

impl<E: Engine + Sync> VoiceService for BackgroundVoice<E> {
    fn available(&self) -> bool {
        true
    }

    fn start(&mut self, model: &Path) -> Result<(), VoiceError> {
        self.stop();
        let stop = Arc::new(AtomicBool::new(false));
        let (sender, events) = mpsc::channel();
        let job = Job {
            engine: Arc::clone(&self.engine),
            model: model.to_owned(),
            stop: Arc::clone(&stop),
            hint: Arc::clone(&self.hint),
            events: sender,
            repaint: Arc::clone(&self.repaint),
            step: self.step,
        };
        thread::Builder::new()
            .name("voice-follow".into())
            .spawn(move || job.run())
            .map_err(|err| VoiceError::Recognition(format!("could not start listening ({err})")))?;
        self.worker = Some(Worker { stop, events });
        Ok(())
    }

    fn stop(&mut self) {
        self.worker = None;
    }

    fn is_running(&self) -> bool {
        self.worker.is_some()
    }

    fn set_hint(&mut self, hint: &str) {
        let mut shared = self.hint.lock().unwrap_or_else(PoisonError::into_inner);
        if *shared != hint {
            hint.clone_into(&mut shared);
        }
    }

    fn poll(&mut self) -> Vec<VoiceEvent> {
        let Some(worker) = &self.worker else {
            return Vec::new();
        };
        let mut events = Vec::new();
        let mut ended = false;
        loop {
            match worker.events.try_recv() {
                Ok(event) => {
                    ended |= matches!(event, VoiceEvent::Stopped(_));
                    events.push(event);
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if !ended {
                        events.push(VoiceEvent::Stopped(VoiceError::Recognition(
                            "the listener ended unexpectedly".into(),
                        )));
                    }
                    ended = true;
                    break;
                }
            }
        }
        if ended {
            self.worker = None;
        }
        events
    }
}

/// Everything the listening thread needs.
struct Job<E> {
    engine: Arc<E>,
    model: PathBuf,
    stop: Arc<AtomicBool>,
    hint: Arc<Mutex<String>>,
    events: Sender<VoiceEvent>,
    repaint: Arc<dyn Fn() + Send + Sync>,
    step: Duration,
}

impl<E: Engine> Job<E> {
    fn run(self) {
        if let Err(err) = self.listen() {
            self.report(VoiceEvent::Stopped(err));
        }
    }

    /// Listens until asked to stop. Returns why it had to stop otherwise.
    fn listen(&self) -> Result<(), VoiceError> {
        let (audio, transcriber) = self.engine.open(&self.model)?;
        let mut listener = Listener::new(transcriber, SpeechGate::default());
        if !self.report(VoiceEvent::Listening) {
            return Ok(());
        }
        let window = (WINDOW_SECONDS * SAMPLE_RATE as f32) as usize;
        while !self.stop.load(Ordering::Relaxed) {
            thread::sleep(self.step);
            let samples = audio.latest(window)?;
            let hint = self
                .hint
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            if let Some(heard) = listener.listen(&samples, &hint)?
                && !self.report(VoiceEvent::Heard(heard))
            {
                return Ok(());
            }
        }
        Ok(())
    }

    /// Sends `event` and wakes the window. False when nobody is listening any more.
    fn report(&self, event: VoiceEvent) -> bool {
        if self.stop.load(Ordering::Relaxed) || self.events.send(event).is_err() {
            return false;
        }
        (self.repaint)();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    struct Loud;

    impl AudioSource for Loud {
        fn latest(&self, count: usize) -> Result<Vec<f32>, VoiceError> {
            Ok((0..count).map(|i| 0.3 * (i as f32 * 0.05).sin()).collect())
        }
    }

    struct Echo;

    impl Transcriber for Echo {
        fn transcribe(&mut self, _audio: &[f32], hint: &str) -> Result<String, VoiceError> {
            Ok(format!("heard {hint}"))
        }
    }

    struct FakeEngine {
        fail: Option<VoiceError>,
    }

    impl Engine for FakeEngine {
        type Audio = Loud;
        type Transcriber = Echo;

        fn open(&self, _model: &Path) -> Result<(Loud, Echo), VoiceError> {
            match &self.fail {
                Some(err) => Err(err.clone()),
                None => Ok((Loud, Echo)),
            }
        }
    }

    /// Polls until `done` says the events so far are enough, or two seconds pass.
    fn collect(
        voice: &mut BackgroundVoice<FakeEngine>,
        done: impl Fn(&[VoiceEvent]) -> bool,
    ) -> Vec<VoiceEvent> {
        let started = Instant::now();
        let mut events = Vec::new();
        while !done(&events) && started.elapsed() < Duration::from_secs(2) {
            events.extend(voice.poll());
            thread::sleep(Duration::from_millis(5));
        }
        events
    }

    #[test]
    fn heard_words_arrive_with_the_hint_passed_through() {
        let mut voice = BackgroundVoice::new(FakeEngine { fail: None }, || {})
            .with_step(Duration::from_millis(5));
        voice.set_hint("good morning");
        voice.start(Path::new("model.bin")).unwrap();
        assert!(voice.is_running());
        let events = collect(&mut voice, |e| {
            e.iter().any(|e| matches!(e, VoiceEvent::Heard(_)))
        });
        assert_eq!(events.first(), Some(&VoiceEvent::Listening));
        let heard = ["heard", "good", "morning"].map(String::from).to_vec();
        assert!(events.contains(&VoiceEvent::Heard(heard)), "{events:?}");
        voice.stop();
        assert!(!voice.is_running());
        assert!(voice.poll().is_empty());
    }

    #[test]
    fn a_model_that_fails_to_load_stops_with_its_error() {
        let err = VoiceError::NoMicrophone;
        let mut voice = BackgroundVoice::new(
            FakeEngine {
                fail: Some(err.clone()),
            },
            || {},
        );
        voice.start(Path::new("model.bin")).unwrap();
        let events = collect(&mut voice, |e| !e.is_empty());
        assert_eq!(events, vec![VoiceEvent::Stopped(err)]);
        assert!(!voice.is_running());
    }
}
