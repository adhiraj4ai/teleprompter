//! The speech models Voice follow can use, and getting them onto this computer.
//!
//! The presenter picks a model by name and the app downloads it, so there is no separate
//! "find a file, then import it" step. Downloads go through [`ModelDownloads`], so the
//! app can be tested without a network.

use std::path::{Path, PathBuf};

/// The English Whisper models on offer, smallest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeechModel {
    Tiny,
    Base,
    Small,
}

impl SpeechModel {
    pub const ALL: [Self; 3] = [Self::Tiny, Self::Base, Self::Small];

    /// What a presenter gets without choosing: the balance of speed and accuracy.
    pub const DEFAULT: Self = Self::Base;

    pub fn label(self) -> &'static str {
        match self {
            Self::Tiny => "Fast",
            Self::Base => "Balanced",
            Self::Small => "Accurate",
        }
    }

    pub fn file_name(self) -> &'static str {
        match self {
            Self::Tiny => "ggml-tiny.en.bin",
            Self::Base => "ggml-base.en.bin",
            Self::Small => "ggml-small.en.bin",
        }
    }

    pub fn megabytes(self) -> u32 {
        match self {
            Self::Tiny => 75,
            Self::Base => 142,
            Self::Small => 466,
        }
    }

    /// "Balanced · 142 MB", as the model is listed.
    pub fn description(self) -> String {
        format!("{} · {} MB", self.label(), self.megabytes())
    }

    pub fn url(self) -> String {
        format!(
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/{}",
            self.file_name()
        )
    }

    /// The model whose file `path` is, if it's one of ours.
    pub fn from_path(path: &Path) -> Option<Self> {
        let name = path.file_name()?.to_str()?;
        Self::ALL.into_iter().find(|m| m.file_name() == name)
    }
}

/// Something a download reports.
#[derive(Debug, Clone, PartialEq)]
pub enum DownloadEvent {
    /// `done` bytes so far, out of `total` when the server said.
    Progress {
        model: SpeechModel,
        done: u64,
        total: Option<u64>,
    },
    /// The model is on disk at the path.
    Done(SpeechModel, PathBuf),
    Failed(SpeechModel, String),
}

/// Fetches speech models in the background.
pub trait ModelDownloads {
    /// Whether this build can download at all.
    fn available(&self) -> bool;
    /// Where `model` lives on this computer, downloaded or not.
    fn file(&self, model: SpeechModel) -> Option<PathBuf>;
    /// Starts downloading `model`. A download already running is dropped for it.
    fn start(&mut self, model: SpeechModel);
    /// Drops the download in progress, if any.
    fn cancel(&mut self);
    /// Takes the events reported since the last call.
    fn poll(&mut self) -> Vec<DownloadEvent>;
}

/// For builds that can't download, and for tests.
#[derive(Debug, Default)]
pub struct NoDownloads;

impl ModelDownloads for NoDownloads {
    fn available(&self) -> bool {
        false
    }
    fn file(&self, _model: SpeechModel) -> Option<PathBuf> {
        None
    }
    fn start(&mut self, _model: SpeechModel) {}
    fn cancel(&mut self) {}
    fn poll(&mut self) -> Vec<DownloadEvent> {
        Vec::new()
    }
}

/// The per-user folder the downloaded models are kept in.
pub fn models_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from("", "", "Lectern").map(|dirs| dirs.data_dir().join("models"))
}

/// Where a remembered model file really is. A path saved before the app moved folders
/// (it was called Teleprompter) points at a file that's gone, but the same model is
/// usually in `dir` now.
pub fn relocated(path: &Path, dir: Option<&Path>) -> PathBuf {
    if path.exists() {
        return path.to_owned();
    }
    match (SpeechModel::from_path(path), dir) {
        (Some(model), Some(dir)) if dir.join(model.file_name()).is_file() => {
            dir.join(model.file_name())
        }
        _ => path.to_owned(),
    }
}

#[cfg(feature = "voice")]
pub use network::BackgroundDownloads;

#[cfg(feature = "voice")]
mod network {
    use std::fs::{self, File};
    use std::io::{Read, Write};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
    use std::time::{Duration, Instant};

    use super::{DownloadEvent, ModelDownloads, SpeechModel, models_dir};

    /// How often progress is reported, so the window isn't repainted for every chunk.
    const REPORT_EVERY: Duration = Duration::from_millis(150);

    struct Running {
        stop: Arc<AtomicBool>,
        events: Receiver<DownloadEvent>,
    }

    impl Drop for Running {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
        }
    }

    /// Downloads a model on its own thread, to a `.part` file that is renamed once whole.
    pub struct BackgroundDownloads {
        dir: Option<PathBuf>,
        repaint: Arc<dyn Fn() + Send + Sync>,
        running: Option<Running>,
    }

    impl BackgroundDownloads {
        /// `repaint` wakes the window when there's progress to show.
        pub fn new(repaint: impl Fn() + Send + Sync + 'static) -> Self {
            Self {
                dir: models_dir(),
                repaint: Arc::new(repaint),
                running: None,
            }
        }
    }

    impl ModelDownloads for BackgroundDownloads {
        fn available(&self) -> bool {
            self.dir.is_some()
        }

        fn file(&self, model: SpeechModel) -> Option<PathBuf> {
            self.dir.as_ref().map(|dir| dir.join(model.file_name()))
        }

        fn start(&mut self, model: SpeechModel) {
            let Some(dest) = self.file(model) else {
                return;
            };
            let (sender, events) = mpsc::channel();
            let stop = Arc::new(AtomicBool::new(false));
            self.running = Some(Running {
                stop: stop.clone(),
                events,
            });
            let repaint = self.repaint.clone();
            std::thread::spawn(move || {
                let send = |event| {
                    // The receiver is gone when the download was cancelled.
                    let _ = sender.send(event);
                    repaint();
                };
                match fetch(model, &dest, &stop, &sender, &*repaint) {
                    Ok(true) => send(DownloadEvent::Done(model, dest)),
                    Ok(false) => {}
                    Err(reason) => send(DownloadEvent::Failed(model, reason)),
                }
            });
        }

        fn cancel(&mut self) {
            self.running = None;
        }

        fn poll(&mut self) -> Vec<DownloadEvent> {
            let Some(running) = &self.running else {
                return Vec::new();
            };
            let mut events = Vec::new();
            loop {
                match running.events.try_recv() {
                    Ok(event) => events.push(event),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.running = None;
                        break;
                    }
                }
            }
            if events
                .iter()
                .any(|e| matches!(e, DownloadEvent::Done(..) | DownloadEvent::Failed(..)))
            {
                self.running = None;
            }
            events
        }
    }

    /// Downloads `model` to `dest`. `Ok(false)` means it was cancelled.
    fn fetch(
        model: SpeechModel,
        dest: &Path,
        stop: &AtomicBool,
        events: &Sender<DownloadEvent>,
        repaint: &(dyn Fn() + Send + Sync),
    ) -> Result<bool, String> {
        let dir = dest.parent().ok_or("there's nowhere to keep it")?;
        fs::create_dir_all(dir)
            .map_err(|err| format!("the folder {} can't be made: {err}", dir.display()))?;
        // ureq is built without a TLS provider, so hand it ring explicitly. rustls calls
        // this provider outdated for lacking post-quantum key exchange, which a public
        // model file doesn't need.
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let tls = ureq::tls::TlsConfig::builder()
            .provider(ureq::tls::TlsProvider::Rustls)
            .unversioned_rustls_crypto_provider(Arc::new(provider))
            .build();
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .tls_config(tls)
            .timeout_connect(Some(Duration::from_secs(15)))
            .build()
            .into();
        let response = agent
            .get(model.url())
            .call()
            .map_err(|err| format!("the download didn't start: {err}"))?;
        let total = response.body().content_length();
        let mut body = response.into_body().into_reader();
        let partial = dest.with_extension("bin.part");
        let result = copy(model, &mut body, &partial, total, stop, events, repaint);
        match result {
            Ok(true) => {
                fs::rename(&partial, dest)
                    .map_err(|err| format!("the file can't be put in place: {err}"))?;
                Ok(true)
            }
            other => {
                let _ = fs::remove_file(&partial);
                other
            }
        }
    }

    fn copy(
        model: SpeechModel,
        body: &mut dyn Read,
        partial: &Path,
        total: Option<u64>,
        stop: &AtomicBool,
        events: &Sender<DownloadEvent>,
        repaint: &(dyn Fn() + Send + Sync),
    ) -> Result<bool, String> {
        let mut file =
            File::create(partial).map_err(|err| format!("the file can't be written: {err}"))?;
        let mut buffer = vec![0u8; 64 * 1024];
        let mut done = 0u64;
        let mut reported = Instant::now() - REPORT_EVERY;
        loop {
            if stop.load(Ordering::Relaxed) {
                return Ok(false);
            }
            let read = body
                .read(&mut buffer)
                .map_err(|err| format!("the connection was lost: {err}"))?;
            if read == 0 {
                break;
            }
            file.write_all(&buffer[..read])
                .map_err(|err| format!("the file can't be written: {err}"))?;
            done += read as u64;
            if reported.elapsed() >= REPORT_EVERY {
                reported = Instant::now();
                if events
                    .send(DownloadEvent::Progress { model, done, total })
                    .is_err()
                {
                    return Ok(false);
                }
                repaint();
            }
        }
        file.flush()
            .map_err(|err| format!("the file can't be written: {err}"))?;
        match total {
            Some(total) if total != done => Err(format!("only {done} of {total} bytes arrived")),
            _ => Ok(true),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_model_saved_under_the_old_folder_is_found_in_the_new_one() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("ggml-base.en.bin"), "x").unwrap();
        let old = Path::new("/gone/Teleprompter/models/ggml-base.en.bin");
        assert_eq!(
            relocated(old, Some(dir.path())),
            dir.path().join("ggml-base.en.bin")
        );
        // Not ours, or not there: left alone.
        let other = Path::new("/gone/custom.bin");
        assert_eq!(relocated(other, Some(dir.path())), other);
        assert_eq!(relocated(old, None), old);
        let empty = tempfile::tempdir().unwrap();
        assert_eq!(relocated(old, Some(empty.path())), old);
    }

    use super::*;

    #[test]
    fn a_model_file_is_recognised_by_its_name() {
        for model in SpeechModel::ALL {
            let path = Path::new("/anywhere").join(model.file_name());
            assert_eq!(SpeechModel::from_path(&path), Some(model));
        }
        assert_eq!(SpeechModel::from_path(Path::new("/m/custom.bin")), None);
    }

    #[test]
    fn models_come_from_the_whisper_cpp_repository() {
        let url = SpeechModel::Base.url();
        assert!(url.starts_with("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/"));
        assert!(url.ends_with("ggml-base.en.bin"));
        assert_eq!(SpeechModel::Base.description(), "Balanced · 142 MB");
    }
}
