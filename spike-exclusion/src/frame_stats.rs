//! Rolling frame-time statistics, used to judge scroll smoothness objectively.

use std::collections::VecDeque;

const WINDOW: usize = 240;
/// A frame counts as a hitch when it takes this many times the median frame time.
const HITCH_FACTOR: f32 = 1.5;

#[derive(Default)]
pub struct FrameStats {
    frame_times: VecDeque<f32>,
    total_hitches: u64,
}

impl FrameStats {
    pub fn record(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        if let Some(median) = self.median()
            && dt > median * HITCH_FACTOR
        {
            self.total_hitches += 1;
        }
        if self.frame_times.len() == WINDOW {
            self.frame_times.pop_front();
        }
        self.frame_times.push_back(dt);
    }

    pub fn summary(&self) -> String {
        match self.median() {
            Some(median) => {
                let worst = self.frame_times.iter().copied().fold(0.0_f32, f32::max);
                format!(
                    "Prompter: {:.0} fps (median), worst frame {:.1} ms, hitches so far: {}",
                    1.0 / median,
                    worst * 1000.0,
                    self.total_hitches
                )
            }
            None => "Prompter: measuring…".to_owned(),
        }
    }

    fn median(&self) -> Option<f32> {
        if self.frame_times.len() < 10 {
            return None;
        }
        let mut sorted: Vec<f32> = self.frame_times.iter().copied().collect();
        sorted.sort_by(f32::total_cmp);
        Some(sorted[sorted.len() / 2])
    }
}
