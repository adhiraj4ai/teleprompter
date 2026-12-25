//! Voice follow in the app: switching it on and off, getting a speech model, and steering
//! the Reading with what the listener hears.

use std::path::{Path, PathBuf};

use crate::reading::{Phase, Reading};
use crate::ui::notices::Notices;
use crate::ui::voice::{DownloadView, VoiceView};
use crate::voice::{
    DownloadEvent, ModelDownloads, ScriptWords, SpeechModel, VoiceError, VoiceEvent, VoiceFollow,
    VoiceService,
};

const LISTENING_NOTICE: &str =
    "Voice follow is listening. Press Play and read aloud: the Script keeps up with you.";
const DOWNLOADING_NOTICE: &str = "Downloading the speech model";

/// A model being downloaded.
struct Fetching {
    model: SpeechModel,
    done: u64,
    total: Option<u64>,
    /// Turn Voice follow on once it arrives.
    then_on: bool,
}

/// Owns the listener and follows the presenter's place in the Script.
pub struct VoiceControl {
    service: Box<dyn VoiceService>,
    downloads: Box<dyn ModelDownloads>,
    follow: VoiceFollow,
    model: Option<PathBuf>,
    fetching: Option<Fetching>,
    /// The presenter turned Voice follow on.
    on: bool,
    /// The listener reported it's ready.
    listening: bool,
    /// The target this control last gave the Reading. A different one means the
    /// presenter moved the Script themselves.
    steered_to: Option<f32>,
    /// How many words are shown as said. It catches up with the words the listener has
    /// placed a little at a time, so the grey and the scroll move word by word, not in
    /// the lumps recognition arrives in.
    shown: f32,
}

/// How fast the shown place catches up, in words a second, however little it has to.
const CATCH_UP_MIN: f32 = 4.0;
/// Extra catch-up speed for each word still to cover, so a long jump doesn't crawl.
const CATCH_UP_PER_WORD: f32 = 5.0;

impl VoiceControl {
    pub fn new(
        service: Box<dyn VoiceService>,
        downloads: Box<dyn ModelDownloads>,
        model: Option<PathBuf>,
    ) -> Self {
        Self {
            service,
            downloads,
            follow: VoiceFollow::default(),
            model,
            fetching: None,
            on: false,
            listening: false,
            steered_to: None,
            shown: 0.0,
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
            on: self.on || self.fetching.as_ref().is_some_and(|f| f.then_on),
            listening: self.listening,
            model: self.model.as_deref(),
            selected: self.model.as_deref().and_then(SpeechModel::from_path),
            spoken: if self.on && self.listening {
                self.shown.floor() as usize
            } else {
                0
            },
            download: self.fetching.as_ref().map(|f| DownloadView {
                model: f.model,
                fraction: f
                    .total
                    .filter(|total| *total > 0)
                    .map(|total| (f.done as f32 / total as f32).clamp(0.0, 1.0)),
            }),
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

    /// Uses `model`, downloading it first if it isn't on this computer yet.
    pub fn select(&mut self, model: SpeechModel, reading: &mut Reading, notices: &mut Notices) {
        match self.downloads.file(model) {
            Some(file) if file.is_file() => self.set_model(file, reading, notices),
            _ => self.fetch(model, self.on, notices),
        }
    }

    /// Stops a download in progress.
    pub fn cancel_download(&mut self, notices: &mut Notices) {
        if self.fetching.take().is_some() {
            self.downloads.cancel();
            notices.dismiss_matching(DOWNLOADING_NOTICE);
        }
    }

    /// Turns Voice follow on or off. Turning it on without a model downloads the default
    /// one and starts listening when it arrives. When listening can't start it stays off
    /// and says why.
    pub fn set_on(&mut self, on: bool, reading: &mut Reading, notices: &mut Notices) {
        if !on {
            // A download carries on, so the model is ready next time.
            if let Some(fetching) = &mut self.fetching {
                fetching.then_on = false;
            }
            if self.on {
                self.turn_off(reading);
                notices.dismiss_matching(LISTENING_NOTICE);
            }
            return;
        }
        if self.on {
            return;
        }
        if let Some(fetching) = &mut self.fetching {
            fetching.then_on = true;
            return;
        }
        if !self.service.available() {
            return self.turn_on(reading, notices);
        }
        match self.model.as_deref() {
            Some(model) if model.is_file() => self.turn_on(reading, notices),
            // One of ours that has gone missing: get it again.
            Some(model) => match SpeechModel::from_path(model) {
                Some(known) => self.fetch(known, true, notices),
                None => self.turn_on(reading, notices),
            },
            None => self.fetch(SpeechModel::DEFAULT, true, notices),
        }
    }

    fn fetch(&mut self, model: SpeechModel, then_on: bool, notices: &mut Notices) {
        if !self.downloads.available() {
            notices.error(
                "This build can't download speech models. Choose a Whisper model file under \
                 Settings › Reading.",
            );
            return;
        }
        self.downloads.start(model);
        self.fetching = Some(Fetching {
            model,
            done: 0,
            total: None,
            then_on,
        });
        notices.dismiss_matching(DOWNLOADING_NOTICE);
        notices.info(format!(
            "{DOWNLOADING_NOTICE} ({} MB). {}",
            model.megabytes(),
            if then_on {
                "Voice follow starts when it's ready."
            } else {
                "Progress is shown in Settings › Reading."
            }
        ));
    }

    fn download_event(
        &mut self,
        event: DownloadEvent,
        reading: &mut Reading,
        notices: &mut Notices,
    ) {
        match event {
            DownloadEvent::Progress { done, total, .. } => {
                if let Some(fetching) = &mut self.fetching {
                    fetching.done = done;
                    fetching.total = total;
                }
            }
            DownloadEvent::Done(model, path) => {
                let then_on = self.fetching.take().is_some_and(|f| f.then_on);
                notices.dismiss_matching(DOWNLOADING_NOTICE);
                notices.info(format!(
                    "The {} speech model is ready.",
                    model.label().to_lowercase()
                ));
                self.set_model(path, reading, notices);
                if then_on && !self.on {
                    self.turn_on(reading, notices);
                }
            }
            DownloadEvent::Failed(model, reason) => {
                self.fetching = None;
                notices.dismiss_matching(DOWNLOADING_NOTICE);
                notices.error(format!(
                    "The {} speech model couldn't be downloaded: {reason}. Check your connection \
                     and try again.",
                    model.label().to_lowercase()
                ));
            }
        }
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
        notices: &mut Notices,
    ) {
        for event in self.downloads.poll() {
            self.download_event(event, reading, notices);
        }
        if !self.on {
            return;
        }
        let relaid = words.is_some_and(|words| self.follow.set_words(words));
        if relaid || reading.voice_target() != self.steered_to {
            // The Script changed or the presenter moved it: carry on from the Reading line.
            self.follow.anchor(reading.offset());
            self.shown = self.follow.spoken() as f32;
            self.steered_to = reading.voice_target();
        }
        for event in self.service.poll() {
            self.event(event, reading, notices);
        }
        if self.on {
            self.service.set_hint(&self.follow.hint());
        }
    }

    /// Once a frame, after [`Self::frame`]: moves the shown place towards the one the
    /// listener found, and scrolls the Script to it. True while there's more to move.
    pub fn advance(&mut self, dt: f32, reading: &mut Reading, end_offset: f32) -> bool {
        if !self.on || !self.listening {
            self.shown = 0.0;
            return false;
        }
        let target = self.follow.spoken() as f32;
        if target < self.shown {
            // Back to an earlier line: no point walking there.
            self.shown = target;
        } else {
            let gap = target - self.shown;
            let speed = CATCH_UP_MIN + CATCH_UP_PER_WORD * gap;
            self.shown = (self.shown + speed * dt).min(target);
        }
        if reading.phase() == Phase::Playing
            && let Some(offset) = self.follow.offset_at(self.shown)
        {
            reading.set_voice_target(offset, end_offset);
            self.steered_to = reading.voice_target();
        }
        self.shown < target
    }

    fn event(&mut self, event: VoiceEvent, reading: &mut Reading, notices: &mut Notices) {
        match event {
            VoiceEvent::Listening => {
                self.listening = true;
                self.shown = self.follow.spoken() as f32;
                notices.info(LISTENING_NOTICE);
            }
            VoiceEvent::Heard(heard) => {
                // While paused the Script stays put, so what's said then is left out.
                if reading.phase() != Phase::Playing {
                    return;
                }
                // The place moves on; `advance` carries the shown place and the Script to it.
                self.follow.hear(&heard);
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

    /// What a [`FakeDownloads`] was asked, and what it will report.
    #[derive(Default)]
    struct Fetches {
        started: Vec<SpeechModel>,
        cancelled: usize,
        pending: Vec<DownloadEvent>,
        offline: bool,
    }

    struct FakeDownloads(Rc<RefCell<Fetches>>, PathBuf);

    impl ModelDownloads for FakeDownloads {
        fn available(&self) -> bool {
            !self.0.borrow().offline
        }
        fn file(&self, model: SpeechModel) -> Option<PathBuf> {
            Some(self.1.join(model.file_name()))
        }
        fn start(&mut self, model: SpeechModel) {
            self.0.borrow_mut().started.push(model);
        }
        fn cancel(&mut self) {
            self.0.borrow_mut().cancelled += 1;
        }
        fn poll(&mut self) -> Vec<DownloadEvent> {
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
        let (control, script, _, reading, notices) = setup_with_downloads(model);
        (control, script, reading, notices)
    }

    fn setup_with_downloads(
        model: Option<&str>,
    ) -> (
        VoiceControl,
        Rc<RefCell<Script>>,
        Rc<RefCell<Fetches>>,
        Reading,
        Notices,
    ) {
        let script = Rc::new(RefCell::new(Script::default()));
        let fetches = Rc::new(RefCell::new(Fetches::default()));
        let control = VoiceControl::new(
            Box::new(FakeVoice(script.clone())),
            Box::new(FakeDownloads(
                fetches.clone(),
                std::env::temp_dir().join("tp-no-such-models"),
            )),
            model.map(PathBuf::from),
        );
        let reading = Reading::new(SpeedLevel::DEFAULT, false);
        (control, script, fetches, reading, Notices::default())
    }

    /// On, listening and playing, with the layout's words taken in.
    fn following() -> (VoiceControl, Rc<RefCell<Script>>, Reading, Notices) {
        let (mut control, script, mut reading, mut notices) = setup(Some("/m/base.bin"));
        control.set_on(true, &mut reading, &mut notices);
        script.borrow_mut().pending.push(VoiceEvent::Listening);
        reading.play();
        control.frame(&mut reading, Some(words()), &mut notices);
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

    fn arrives(fetches: &Rc<RefCell<Fetches>>, model: SpeechModel) -> PathBuf {
        let path = std::env::temp_dir()
            .join("tp-no-such-models")
            .join(model.file_name());
        fetches
            .borrow_mut()
            .pending
            .push(DownloadEvent::Done(model, path.clone()));
        path
    }

    #[test]
    fn turning_on_without_a_model_downloads_the_default_and_then_listens() {
        let (mut control, script, fetches, mut reading, mut notices) = setup_with_downloads(None);
        control.set_on(true, &mut reading, &mut notices);
        assert_eq!(fetches.borrow().started, [SpeechModel::DEFAULT]);
        assert!(!control.is_on(), "not listening until the model is here");
        assert!(control.view().on, "but the switch shows it's wanted");
        assert!(control.view().download.is_some());
        assert!(script.borrow().started.is_empty());

        fetches.borrow_mut().pending.push(DownloadEvent::Progress {
            model: SpeechModel::DEFAULT,
            done: 50,
            total: Some(100),
        });
        control.frame(&mut reading, None, &mut notices);
        assert_eq!(control.view().download.and_then(|d| d.fraction), Some(0.5));

        let path = arrives(&fetches, SpeechModel::DEFAULT);
        control.frame(&mut reading, None, &mut notices);
        assert!(control.is_on());
        assert_eq!(control.view().download, None);
        assert_eq!(control.model(), Some(path.as_path()));
        assert_eq!(script.borrow().started, [path]);
    }

    #[test]
    fn a_failed_download_leaves_voice_follow_off_with_a_notice() {
        let (mut control, _, fetches, mut reading, mut notices) = setup_with_downloads(None);
        control.set_on(true, &mut reading, &mut notices);
        fetches.borrow_mut().pending.push(DownloadEvent::Failed(
            SpeechModel::DEFAULT,
            "the connection was lost".into(),
        ));
        control.frame(&mut reading, None, &mut notices);
        assert!(!control.is_on());
        assert!(!control.view().on);
        assert_eq!(control.model(), None);
        let last = notices.items().last().expect("a notice").text.clone();
        assert!(last.contains("couldn't be downloaded"), "{last}");
        assert!(last.contains("the connection was lost"), "{last}");
    }

    #[test]
    fn turning_off_during_a_download_keeps_it_but_does_not_start_listening() {
        let (mut control, script, fetches, mut reading, mut notices) = setup_with_downloads(None);
        control.set_on(true, &mut reading, &mut notices);
        control.set_on(false, &mut reading, &mut notices);
        assert!(!control.view().on);
        arrives(&fetches, SpeechModel::DEFAULT);
        control.frame(&mut reading, None, &mut notices);
        assert!(!control.is_on());
        assert!(control.model().is_some(), "ready for next time");
        assert!(script.borrow().started.is_empty());
    }

    #[test]
    fn cancelling_a_download_stops_it() {
        let (mut control, _, fetches, mut reading, mut notices) = setup_with_downloads(None);
        control.set_on(true, &mut reading, &mut notices);
        control.cancel_download(&mut notices);
        assert_eq!(fetches.borrow().cancelled, 1);
        assert_eq!(control.view().download, None);
        assert!(!control.view().on);
    }

    #[test]
    fn choosing_a_model_that_is_not_here_downloads_it_and_switches_to_it() {
        let (mut control, script, fetches, mut reading, mut notices) =
            setup_with_downloads(Some("/m/custom.bin"));
        control.set_on(true, &mut reading, &mut notices);
        assert_eq!(script.borrow().started, [PathBuf::from("/m/custom.bin")]);
        control.select(SpeechModel::Small, &mut reading, &mut notices);
        assert_eq!(fetches.borrow().started, [SpeechModel::Small]);
        assert!(
            control.is_on(),
            "keeps listening with the old model meanwhile"
        );
        let path = arrives(&fetches, SpeechModel::Small);
        control.frame(&mut reading, None, &mut notices);
        assert_eq!(control.view().selected, Some(SpeechModel::Small));
        assert_eq!(script.borrow().started.last(), Some(&path));
        assert!(control.is_on());
    }

    #[test]
    fn choosing_a_model_already_on_disk_uses_it_without_downloading() {
        let dir = tempfile::tempdir().expect("temp dir");
        let script = Rc::new(RefCell::new(Script::default()));
        let fetches = Rc::new(RefCell::new(Fetches::default()));
        let mut control = VoiceControl::new(
            Box::new(FakeVoice(script)),
            Box::new(FakeDownloads(fetches.clone(), dir.path().to_owned())),
            None,
        );
        let file = dir.path().join(SpeechModel::Tiny.file_name());
        std::fs::write(&file, b"model").expect("write");
        let mut reading = Reading::new(SpeedLevel::DEFAULT, false);
        let mut notices = Notices::default();
        control.select(SpeechModel::Tiny, &mut reading, &mut notices);
        assert!(fetches.borrow().started.is_empty());
        assert_eq!(control.model(), Some(file.as_path()));
    }

    #[test]
    fn a_downloaded_model_that_went_missing_is_downloaded_again() {
        let (mut control, _, fetches, mut reading, mut notices) =
            setup_with_downloads(Some("/gone/ggml-base.en.bin"));
        control.set_on(true, &mut reading, &mut notices);
        assert_eq!(fetches.borrow().started, [SpeechModel::Base]);
    }

    #[test]
    fn without_a_network_the_presenter_is_pointed_to_choosing_a_file() {
        let (mut control, _, fetches, mut reading, mut notices) = setup_with_downloads(None);
        fetches.borrow_mut().offline = true;
        control.set_on(true, &mut reading, &mut notices);
        assert!(fetches.borrow().started.is_empty());
        assert!(!control.view().on);
        assert!(
            notices
                .items()
                .last()
                .expect("notice")
                .text
                .contains("Choose a Whisper model file")
        );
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
        control.frame(&mut reading, Some(words()), &mut notices);
        control.advance(10.0, &mut reading, END);
        // Three of the line's six words said: halfway to the next line.
        assert_eq!(reading.voice_target(), Some(150.0));
        assert!(script.borrow().hint.contains("stars"));
    }

    #[test]
    fn the_place_and_the_grey_catch_up_word_by_word() {
        let (mut control, script, mut reading, mut notices) = following();
        let shown = |control: &VoiceControl| control.view().spoken;
        assert_eq!(shown(&control), 0);
        script
            .borrow_mut()
            .pending
            .push(heard("good evening and welcome tonight we look"));
        control.frame(&mut reading, Some(words()), &mut notices);
        // Seven words arrive at once, but are shown a few at a time.
        assert!(control.advance(0.1, &mut reading, END));
        let first = shown(&control);
        assert!((0..7).contains(&first), "{first}");
        let mut last = first;
        for _ in 0..40 {
            if !control.advance(0.05, &mut reading, END) {
                break;
            }
            assert!(shown(&control) >= last);
            last = shown(&control);
        }
        assert_eq!(shown(&control), 7);
        assert!(!control.advance(0.05, &mut reading, END));
    }

    #[test]
    fn going_back_does_not_walk_there() {
        let (mut control, script, mut reading, mut notices) = following();
        script.borrow_mut().pending.push(heard("tonight we look"));
        control.frame(&mut reading, Some(words()), &mut notices);
        control.advance(10.0, &mut reading, END);
        assert_eq!(control.view().spoken, 7);
        reading.seek(0.0, END);
        control.frame(&mut reading, Some(words()), &mut notices);
        assert_eq!(control.view().spoken, 0);
    }

    #[test]
    fn nothing_is_followed_while_paused() {
        let (mut control, script, mut reading, mut notices) = following();
        reading.pause();
        script.borrow_mut().pending.push(heard("tonight we look"));
        control.frame(&mut reading, Some(words()), &mut notices);
        control.advance(10.0, &mut reading, END);
        assert_eq!(reading.voice_target(), Some(0.0));
    }

    #[test]
    fn a_manual_jump_carries_on_from_the_new_place() {
        let (mut control, script, mut reading, mut notices) = following();
        reading.seek(200.0, END);
        control.frame(&mut reading, Some(words()), &mut notices);
        assert!(
            script.borrow().hint.contains("planets"),
            "{}",
            script.borrow().hint
        );
        script.borrow_mut().pending.push(heard("the planets that"));
        control.frame(&mut reading, Some(words()), &mut notices);
        control.advance(10.0, &mut reading, END);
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
        control.frame(&mut reading, Some(words()), &mut notices);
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
