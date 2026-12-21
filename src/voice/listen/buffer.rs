//! The last few seconds of microphone audio, as 16 kHz mono, which is what Whisper takes.

use std::collections::VecDeque;

/// Samples per second kept in a [`SampleBuffer`].
pub const SAMPLE_RATE: u32 = 16_000;

/// A rolling window of mono audio at [`SAMPLE_RATE`], fed with whatever the microphone
/// delivers (any rate, any number of channels).
#[derive(Debug, Clone)]
pub struct SampleBuffer {
    samples: VecDeque<f32>,
    capacity: usize,
    /// Where the next output sample falls, in input samples from the last one consumed.
    phase: f64,
    /// The last input sample, for interpolating across calls.
    previous: f32,
}

impl SampleBuffer {
    /// Keeps the last `seconds` of audio.
    pub fn new(seconds: f32) -> Self {
        let capacity = (seconds.max(0.1) * SAMPLE_RATE as f32) as usize;
        Self {
            samples: VecDeque::with_capacity(capacity),
            capacity,
            phase: 0.0,
            previous: 0.0,
        }
    }

    /// Adds interleaved frames of `channels` channels recorded at `rate` Hz, averaging
    /// the channels and resampling with linear interpolation.
    pub fn push_interleaved(&mut self, data: &[f32], channels: u16, rate: u32) {
        if channels == 0 || rate == 0 {
            return;
        }
        let step = f64::from(rate) / f64::from(SAMPLE_RATE);
        for frame in data.chunks_exact(usize::from(channels)) {
            let current = frame.iter().sum::<f32>() / f32::from(channels);
            // Emit every output sample that falls between `previous` and `current`.
            while self.phase <= 1.0 {
                let t = self.phase as f32;
                self.push(self.previous + (current - self.previous) * t);
                self.phase += step;
            }
            self.phase -= 1.0;
            self.previous = current;
        }
    }

    fn push(&mut self, sample: f32) {
        if self.samples.len() == self.capacity {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    /// The newest `count` samples (fewer if not that many have arrived), oldest first.
    pub fn latest(&self, count: usize) -> Vec<f32> {
        let skip = self.samples.len().saturating_sub(count);
        self.samples.iter().skip(skip).copied().collect()
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_at_48_khz_becomes_mono_at_16_khz() {
        let mut buffer = SampleBuffer::new(1.0);
        // One second of stereo: left 0.2, right 0.4.
        let data: Vec<f32> = (0..48_000).flat_map(|_| [0.2, 0.4]).collect();
        buffer.push_interleaved(&data, 2, 48_000);
        let len = buffer.len() as i64;
        assert!((len - 16_000).abs() <= 1, "{len}");
        let last = *buffer.latest(1).first().unwrap();
        assert!((last - 0.3).abs() < 1e-5);
    }

    #[test]
    fn rates_survive_being_fed_in_small_pieces() {
        let mut buffer = SampleBuffer::new(2.0);
        for _ in 0..100 {
            buffer.push_interleaved(&[0.5; 441], 1, 44_100);
        }
        // 44 100 input samples are one second.
        let len = buffer.len() as i64;
        assert!((len - 16_000).abs() <= 2, "{len}");
    }

    #[test]
    fn only_the_last_seconds_are_kept() {
        let mut buffer = SampleBuffer::new(0.5);
        buffer.push_interleaved(&vec![0.1; 16_000], 1, 16_000);
        assert_eq!(buffer.len(), 8_000);
        assert_eq!(buffer.latest(10).len(), 10);
        assert_eq!(buffer.latest(100_000).len(), 8_000);
    }

    #[test]
    fn nonsense_formats_are_ignored() {
        let mut buffer = SampleBuffer::new(1.0);
        buffer.push_interleaved(&[0.1, 0.2], 0, 16_000);
        buffer.push_interleaved(&[0.1, 0.2], 1, 0);
        assert!(buffer.is_empty());
    }
}
