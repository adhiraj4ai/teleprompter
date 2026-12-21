//! Voice follow in the app: switching it on and off, and steering the Reading with what
//! the listener hears.

use std::path::{Path, PathBuf};

use crate::reading::{Phase, Reading};
use crate::ui::notices::Notices;
use crate::ui::voice::VoiceView;
use crate::voice::{ScriptWords, VoiceError, VoiceEvent, VoiceFollow, VoiceService};

const LISTENING_NOTICE: &str =
    "Voice follow is listening. Press Play and read aloud: the Script keeps up with you.";

/// Owns the listener and follows the presenter's place in the Script.
pub struct VoiceControl {
    service: Box<dyn VoiceService>,
    follow: VoiceFollow,
    model: Option<PathBuf>,
    /// The presenter turned Voice follow on.
    on: bool,
    /// The listener reported it's ready.
    listening: bool,
    /// The target this control last gave the Reading. A different one means the
    /// presenter moved the Script themselves.
    steered_to: Option<f32>,
}

impl VoiceControl {
    pub fn new(service: Box<dyn VoiceService>, model: Option<PathBuf>) -> Self {
        Self {
            service,
            follow: VoiceFollow::default(),
            model,
            on: false,
            listening: false,
            steered_to: None,
        }
    }

    pub fn model(&self) -> Option<&Path> {
        self.model.as_deref()
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    pub fn view(&self) -> VoiceView<'_> {
        VoiceView {
            available: self.service.available(),
            on: self.on,
            listening: self.listening,
            model: self.model.as_deref(),
        }
    }

    /// Uses the model at `path` from now on, restarting the listener if it's on.
    pub fn set_model(&mut self, path: PathBuf, reading: &mut Reading, notices: &mut Notices) {
        self.model = Some(path);
        if self.on {
            self.turn_off(reading);
            self.turn_on(reading, notices);
        }
    }

    /// Turns Voice follow on or off. Turning it on without a model, or when listening
    /// can't start, leaves it off and says why. Returns true when a model is needed.
    pub fn set_on(&mut self, on: bool, reading: &mut Reading, notices: &mut Notices) -> bool {
        if on == self.on {
            return false;
        }
        if !on {
            self.turn_off(reading);
            notices.dismiss_matching(LISTENING_NOTICE);
            return false;
        }
        if self.service.available() && self.model.is_none() {
            return true;
        }
        self.turn_on(reading, notices);
        false
    }

    fn turn_on(&mut self, reading: &mut Reading, notices: &mut Notices) {
        let started = match self.model.as_deref() {
            Some(model) => self.service.start(model),
            None => Err(VoiceError::NoModel),
        };
        match started {
            Ok(()) => {
                self.on = true;
                self.listening = false;
                reading.set_voice_follow(true);
                // Unknown, so the first frame finds the place on the Reading line.
                self.steered_to = None;
            }
            Err(err) => notices.error(err.to_string()),
        }
    }

    fn turn_off(&mut self, reading: &mut Reading) {
        self.service.stop();
        self.on = false;
        self.listening = false;
        self.steered_to = None;
        reading.set_voice_follow(false);
    }

    /// Once a frame: takes in the layout's words, notices manual moves, and steers the
    /// Reading to what the presenter just said.
    pub fn frame(
        &mut self,
        reading: &mut Reading,
        words: Option<ScriptWords>,
        end_offset: f32,
        notices: &mut Notices,
    ) {
        if !self.on {
            return;
        }
        let relaid = words.is_some_and(|words| self.follow.set_words(words));
        if relaid || reading.voice_target() != self.steered_to {
            // The Script changed or the presenter moved it: carry on from the Reading line.
            self.follow.anchor(reading.offset());
            self.steered_to = reading.voice_target();
        }
        for event in self.service.poll() {
            self.event(event, reading, end_offset, notices);
        }
        if self.on {
            self.service.set_hint(&self.follow.hint());
        }
    }

    fn event(
        &mut self,
        event: VoiceEvent,
        reading: &mut Reading,
        end_offset: f32,
        notices: &mut Notices,
    ) {
        match event {
            VoiceEvent::Listening => {
                self.listening = true;
                notices.info(LISTENING_NOTICE);
            }
            VoiceEvent::Heard(heard) => {
                // While paused the Script stays put, so what's said then is left out.
                if reading.phase() != Phase::Playing {
                    return;
                }
                if let Some(target) = self.follow.hear(&heard) {
                    reading.set_voice_target(target, end_offset);
                    self.steered_to = reading.voice_target();
                }
            }
            VoiceEvent::Stopped(err) => {
                self.turn_off(reading);
                notices.dismiss_matching(LISTENING_NOTICE);
                notices.error(format!("Voice follow turned off. {err}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading::SpeedLevel;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// What a [`FakeVoice`] was asked, and what it will report.
    #[derive(Default)]
    struct Script {
        started: Vec<PathBuf>,
        stopped: usize,
        hint: String,
        pending: Vec<VoiceEvent>,
        refuse: Option<VoiceError>,
    }

    struct FakeVoice(Rc<RefCell<Script>>);

    impl VoiceService for FakeVoice {
        fn available(&self) -> bool {
            true
        }
        fn start(&mut self, model: &Path) -> Result<(), VoiceError> {
            let mut script = self.0.borrow_mut();
            if let Some(err) = script.refuse.clone() {
                return Err(err);
            }
            script.started.push(model.to_owned());
            Ok(())
        }
        fn stop(&mut self) {
            self.0.borrow_mut().stopped += 1;
        }
        fn is_running(&self) -> bool {
            !self.0.borrow().started.is_empty()
        }
        fn set_hint(&mut self, hint: &str) {
            self.0.borrow_mut().hint = hint.to_owned();
        }
        fn poll(&mut self) -> Vec<VoiceEvent> {
            std::mem::take(&mut self.0.borrow_mut().pending)
        }
    }

    const END: f32 = 1_000.0;

    fn words() -> ScriptWords {
        let mut words = ScriptWords::default();
        words.push_text("Good evening and welcome", |_| 0.0);
        words.push_text("tonight we look at the stars", |_| 100.0);
        words.push_text("and the planets that move", |_| 200.0);
        words
    }

    fn heard(text: &str) -> VoiceEvent {
        VoiceEvent::Heard(crate::voice::words::words(text))
    }

    fn setup(model: Option<&str>) -> (VoiceControl, Rc<RefCell<Script>>, Reading, Notices) {
        let script = Rc::new(RefCell::new(Script::default()));
        let control = VoiceControl::new(
            Box::new(FakeVoice(script.clone())),
            model.map(PathBuf::from),
        );
        let reading = Reading::new(SpeedLevel::DEFAULT, false);
        (control, script, reading, Notices::default())
    }

    /// On, listening and playing, with the layout's words taken in.
    fn following() -> (VoiceControl, Rc<RefCell<Script>>, Reading, Notices) {
        let (mut control, script, mut reading, mut notices) = setup(Some("/m/base.bin"));
        assert!(!control.set_on(true, &mut reading, &mut notices));
        script.borrow_mut().pending.push(VoiceEvent::Listening);
        reading.play();
        control.frame(&mut reading, Some(words()), END, &mut notices);
        (control, script, reading, notices)
    }

    #[test]
    fn turning_on_starts_the_listener_with_the_model() {
        let (control, script, reading, _) = following();
        assert!(control.is_on());
        assert!(control.view().listening);
        assert_eq!(script.borrow().started, [PathBuf::from("/m/base.bin")]);
        assert!(reading.voice_target().is_some());
        assert!(script.borrow().hint.starts_with("good evening"));
    }

    #[test]
    fn turning_on_without_a_model_asks_for_one() {
        let (mut control, script, mut reading, mut notices) = setup(None);
        assert!(control.set_on(true, &mut reading, &mut notices));
        assert!(!control.is_on());
        assert!(script.borrow().started.is_empty());
        control.set_model(PathBuf::from("/m/tiny.bin"), &mut reading, &mut notices);
        assert!(!control.set_on(true, &mut reading, &mut notices));
        assert_eq!(script.borrow().started, [PathBuf::from("/m/tiny.bin")]);
    }

    #[test]
    fn a_listener_that_cannot_start_leaves_voice_follow_off_with_a_notice() {
        let (mut control, script, mut reading, mut notices) = setup(Some("/m/base.bin"));
        script.borrow_mut().refuse = Some(VoiceError::NoMicrophone);
        control.set_on(true, &mut reading, &mut notices);
        assert!(!control.is_on());
        assert_eq!(reading.voice_target(), None);
        assert!(!notices.items().is_empty());
    }

    #[test]
    fn what_is_heard_steers_the_reading() {
        let (mut control, script, mut reading, mut notices) = following();
        script.borrow_mut().pending.push(heard("tonight we look"));
        control.frame(&mut reading, Some(words()), END, &mut notices);
        assert_eq!(reading.voice_target(), Some(100.0));
        assert!(script.borrow().hint.contains("stars"));
    }

    #[test]
    fn nothing_is_followed_while_paused() {
        let (mut control, script, mut reading, mut notices) = following();
        reading.pause();
        script.borrow_mut().pending.push(heard("tonight we look"));
        control.frame(&mut reading, Some(words()), END, &mut notices);
        assert_eq!(reading.voice_target(), Some(0.0));
    }

    #[test]
    fn a_manual_jump_carries_on_from_the_new_place() {
        let (mut control, script, mut reading, mut notices) = following();
        reading.seek(200.0, END);
        control.frame(&mut reading, Some(words()), END, &mut notices);
        assert!(
            script.borrow().hint.contains("planets"),
            "{}",
            script.borrow().hint
        );
        script.borrow_mut().pending.push(heard("the planets that"));
        control.frame(&mut reading, Some(words()), END, &mut notices);
        assert_eq!(reading.voice_target(), Some(200.0));
    }

    #[test]
    fn a_listener_that_stops_turns_voice_follow_off() {
        let (mut control, script, mut reading, mut notices) = following();
        script
            .borrow_mut()
            .pending
            .push(VoiceEvent::Stopped(VoiceError::Microphone(
                "unplugged".into(),
            )));
        control.frame(&mut reading, Some(words()), END, &mut notices);
        assert!(!control.is_on());
        assert_eq!(reading.voice_target(), None);
        assert_eq!(script.borrow().stopped, 1);
    }

    #[test]
    fn turning_off_stops_listening_and_goes_back_to_the_speed() {
        let (mut control, script, mut reading, mut notices) = following();
        control.set_on(false, &mut reading, &mut notices);
        assert!(!control.is_on());
        assert_eq!(script.borrow().stopped, 1);
        assert_eq!(reading.voice_target(), None);
    }
}
