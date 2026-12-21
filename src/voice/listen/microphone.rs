//! The default microphone, through cpal, feeding a [`SampleBuffer`].

use std::sync::{Arc, Mutex, PoisonError};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

use super::{AudioSource, SampleBuffer};
use crate::voice::VoiceError;

/// How much audio is kept: a little more than one recognition window.
const KEEP_SECONDS: f32 = 6.0;

/// What the audio callback shares with the listening thread.
#[derive(Default)]
struct Shared {
    buffer: Option<SampleBuffer>,
    failure: Option<VoiceError>,
}

/// The open default input device. Audio stops when this is dropped.
pub struct Microphone {
    shared: Arc<Mutex<Shared>>,
    /// Kept alive for as long as the microphone is in use.
    _stream: cpal::Stream,
}

impl Microphone {
    /// Opens the system's default microphone and starts recording.
    pub fn open() -> Result<Self, VoiceError> {
        let device = cpal::default_host()
            .default_input_device()
            .ok_or(VoiceError::NoMicrophone)?;
        let config = device
            .default_input_config()
            .map_err(|err| VoiceError::Microphone(err.to_string()))?;
        let shared = Arc::new(Mutex::new(Shared {
            buffer: Some(SampleBuffer::new(KEEP_SECONDS)),
            failure: None,
        }));
        let channels = config.channels();
        let rate = config.sample_rate();
        let stream = match config.sample_format() {
            SampleFormat::F32 => build::<f32>(&device, config.into(), &shared, channels, rate),
            SampleFormat::I16 => build::<i16>(&device, config.into(), &shared, channels, rate),
            SampleFormat::U16 => build::<u16>(&device, config.into(), &shared, channels, rate),
            SampleFormat::I32 => build::<i32>(&device, config.into(), &shared, channels, rate),
            other => Err(VoiceError::Microphone(format!(
                "its sample format ({other}) isn't supported"
            ))),
        }?;
        stream
            .play()
            .map_err(|err| VoiceError::Microphone(err.to_string()))?;
        Ok(Self {
            shared,
            _stream: stream,
        })
    }
}

impl AudioSource for Microphone {
    fn latest(&self, count: usize) -> Result<Vec<f32>, VoiceError> {
        let shared = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(failure) = &shared.failure {
            return Err(failure.clone());
        }
        Ok(shared
            .buffer
            .as_ref()
            .map(|buffer| buffer.latest(count))
            .unwrap_or_default())
    }
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    shared: &Arc<Mutex<Shared>>,
    channels: u16,
    rate: u32,
) -> Result<cpal::Stream, VoiceError>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let on_data = Arc::clone(shared);
    let on_error = Arc::clone(shared);
    let mut converted = Vec::new();
    device
        .build_input_stream(
            config,
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                converted.clear();
                converted.extend(data.iter().map(|s| s.to_sample::<f32>()));
                // Never block the audio thread: skip this block if the lock is busy.
                if let Ok(mut shared) = on_data.try_lock()
                    && let Some(buffer) = shared.buffer.as_mut()
                {
                    buffer.push_interleaved(&converted, channels, rate);
                }
            },
            move |err: cpal::Error| {
                let mut shared = on_error.lock().unwrap_or_else(PoisonError::into_inner);
                shared.failure = Some(VoiceError::Microphone(err.to_string()));
            },
            None,
        )
        .map_err(|err| VoiceError::Microphone(err.to_string()))
}
