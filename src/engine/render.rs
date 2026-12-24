use std::sync::{Arc, atomic::Ordering};

use crate::engine::{chain::Chain, playback::Playback, shared::Shared};

const TAIL_LIMIT_SECS: usize = 5;
const FADE_MS: usize = 20;

pub struct Render {
    playback: Playback,
    bpm: u64,
    finished: bool,
    tail: usize,
    tail_limit: usize,
    fade: usize,
    fade_step: f32,
}

impl Render {
    pub fn new(shared: Shared, chain: Chain, sample_rate: u32, seed: u32) -> Self {
        debug_assert!(sample_rate > 0);

        let bpm = u64::from(shared.bpm.load(Ordering::Relaxed));
        let playback = Playback::for_render(Arc::new(shared), Arc::new(chain), sample_rate, seed);

        let tail_limit = TAIL_LIMIT_SECS * sample_rate as usize;
        let fade = FADE_MS * sample_rate as usize / 1000;

        debug_assert!(fade > 0);

        let fade_step = 1.0 / fade as f32;

        Self {
            playback,
            bpm,
            finished: false,
            tail: 0,
            tail_limit,
            fade,
            fade_step,
        }
    }

    pub fn next(&mut self, out: &mut [f32]) -> usize {
        for (written, slot) in out.iter_mut().enumerate() {
            if !self.finished && self.playback.at_chain_end() {
                self.finished = true;
            }

            if self.finished && (!self.playback.has_voices() || self.tail == self.tail_limit) {
                return written;
            }

            let mut sample = self.playback.frame(!self.finished, self.bpm);
            if self.finished {
                let left = self.tail_limit - self.tail - 1;
                if left < self.fade {
                    sample *= left as f32 * self.fade_step;
                }

                self.tail += 1;
            }

            *slot = sample;
        }

        out.len()
    }
}
