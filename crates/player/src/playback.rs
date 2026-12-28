use std::{
    array,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
};

use crate::{
    STEPS,
    chain::{Chain, NO_ROW, Playhead, Step, pack_position},
    shared::Shared,
    swing::{nearest_step, step_samples, step_start},
};
use synth::{
    filters::limiter::Limiter,
    pack::{Pack, TRACKS},
    rand::Rand,
    voices::{AnyVoice, Knobs, metronome::*},
};

pub struct Playback {
    voices: Vec<AnyVoice>,
    shared: Arc<Shared>,
    playhead: Playhead,

    rand: Rand,

    sample_rate: f32,
    samples_to_next_step: u64,
    channels: usize,
    skip: u16,

    limiter: Limiter,
    mix_gain: f32,

    active: Arc<AtomicU32>,
}

impl Playback {
    pub fn new(
        shared: Arc<Shared>,
        sample_rate: u32,
        channels: u16,
        rand: &mut Rand,
        active: Arc<AtomicU32>,
    ) -> Self {
        Self {
            voices: Vec::with_capacity(160),
            shared,
            playhead: Playhead::new(),
            rand: Rand::new(rand.next_u32()),
            sample_rate: sample_rate as f32,
            samples_to_next_step: 0,
            channels: channels as usize,
            active,
            skip: 0,
            limiter: Limiter::new(sample_rate as f32),
            mix_gain: 0.7,
        }
    }

    pub fn for_render(shared: Arc<Shared>, chain: Arc<Chain>, sample_rate: u32, seed: u32) -> Self {
        Self {
            playhead: Playhead::with_chain(chain),
            ..Self::new(
                shared,
                sample_rate,
                1,
                &mut Rand::new(seed),
                Arc::new(AtomicU32::new(0)),
            )
        }
    }

    pub fn has_voices(&self) -> bool {
        !self.voices.is_empty()
    }

    pub fn process(&mut self, data: &mut [f32], latency: f32) {
        let mut running = self.shared.running.load(Ordering::Acquire);

        // A new chain, if the UI thread sent one; never waits for the lock.
        let received = self.playhead.receive(&self.shared.exchange, running);

        // Play / play_from. The row it names may be in a chain not picked up yet: if the lock
        // was busy, hold the start (and the steps) until the next buffer.
        if received && self.shared.restart.swap(false, Ordering::Relaxed) {
            let row = self.shared.start_row.swap(NO_ROW, Ordering::Relaxed);
            self.playhead.start(row);
            self.samples_to_next_step = 0;
            self.skip = 0;
        } else if !received && self.shared.restart.load(Ordering::Relaxed) {
            running = false;
        }

        if !running {
            self.samples_to_next_step = 0;
            self.skip = 0;
            self.shared.position.store(0, Ordering::Relaxed);
        }

        if self.shared.flush.swap(false, Ordering::Relaxed) {
            self.voices.clear();
        }

        let pending: [u8; TRACKS] =
            array::from_fn(|track| self.shared.pending[track].swap(0, Ordering::Relaxed));
        self.trigger_tracks(pending);

        let bpm = self.shared.bpm.load(Ordering::Relaxed) as u64;

        let recording = self.shared.recording.load(Ordering::Acquire);
        if recording && running {
            self.record(pending, bpm, latency);
        }

        for frame in data.chunks_mut(self.channels) {
            let mix = self.frame(running, bpm);
            for out in frame.iter_mut() {
                *out = mix;
            }
        }

        self.report_voices();
    }

    pub fn frame(&mut self, running: bool, bpm: u64) -> f32 {
        if running {
            if self.samples_to_next_step == 0 {
                // On the bar line this moves to the next repeat or row.
                let step = self.playhead.next_step();
                self.trigger_voices(step);
                if self.shared.metronome.load(Ordering::Relaxed) && step % 4 == 0 {
                    self.voices.push(AnyVoice::Metronome(Metronome::new(
                        step == 0,
                        &mut self.rand,
                        self.sample_rate,
                    )));
                }

                self.shared.position.store(
                    pack_position((step as Step, self.playhead.row_id(), self.playhead.repeat())),
                    Ordering::Relaxed,
                );

                let straight = self.sample_rate as u64 * 60 / (bpm * 4);
                let swing = self.shared.swing.load(Ordering::Relaxed);
                self.samples_to_next_step = step_samples(step as usize, straight, swing);
            }

            self.samples_to_next_step -= 1;
        }

        self.mix()
    }

    pub fn at_chain_end(&self) -> bool {
        self.samples_to_next_step == 0 && self.playhead.at_chain_end()
    }

    /// Puts live hits on the nearest step of the pattern heard then. A hit rounded onto step 0
    /// of the next bar goes into the next bar's pattern; anything else into this bar's (a hit
    /// from before the bar line, possible only with a latency over half a step, wraps onto
    /// its last steps).
    fn record(&mut self, pending: [u8; TRACKS], bpm: u64, latency: f32) {
        let step_len = (self.sample_rate as u64 * 60 / (bpm * 4)) as f32;
        let left = self.samples_to_next_step as f32 / step_len;
        let late = latency * self.sample_rate / step_len;
        let played = self.playhead.played() as i32;

        // In straight steps: the next step starts at step_start(played), `left` of the swung
        // step before it is still to go.
        let s = self.shared.swing.load(Ordering::Relaxed) as f32 / 100.0;
        let t = step_start(played, s) - left - late;
        let pos = nearest_step(t, s);
        let q = pos.rem_euclid(STEPS as i32) as usize;

        for (track, &velocity) in pending.iter().enumerate() {
            if velocity == 0 {
                continue;
            }

            let pattern = if pos >= STEPS as i32 {
                self.playhead.next_bar()
            } else {
                self.playhead.current_bar()
            };
            if let Some(pattern) = pattern {
                pattern.record(track, q);
            }

            // The step about to be triggered: the hit was just played live, don't play it twice.
            if pos == played {
                self.skip |= 1 << track;
            }
        }
    }

    fn mix(&mut self) -> f32 {
        let mut mix = 0.0;

        self.voices.retain_mut(|v| {
            let val = v.next_step();
            match val {
                Some(val) => {
                    mix += val;
                    true
                }
                None => false,
            }
        });

        self.limiter.process(mix * self.mix_gain)
    }

    fn trigger_voices(&mut self, step: usize) {
        let mute = self.shared.mute.load(Ordering::Relaxed);
        let solo = self.shared.solo.load(Ordering::Relaxed);
        let silent = self.skip | mute | if solo != 0 { !solo } else { 0 };

        let v: [u8; TRACKS] = std::array::from_fn(|track| {
            if silent & (1 << track) != 0 {
                0
            } else {
                self.playhead
                    .current_bar()
                    .map_or(0, |pattern| pattern.velocity(track, step))
            }
        });
        self.skip = 0;

        self.trigger_tracks(v);
    }

    fn trigger_tracks(&mut self, tracks: [u8; TRACKS]) {
        for (track, &velocity) in tracks.iter().enumerate() {
            self.trigger(track, velocity);
        }
    }

    fn trigger(&mut self, track: usize, velocity: u8) {
        let knobs = self.shared.knobs(track);
        if let Some(v) =
            Pack::Classic.voice(track, velocity, knobs, &mut self.rand, self.sample_rate)
        {
            self.voices.push(v);
        }
    }

    fn report_voices(&self) {
        let mut mask = 0u32;
        for v in self.voices.iter() {
            mask |= v.kind().bit();
        }
        self.active.store(mask, Ordering::Relaxed);
    }
}

impl Shared {
    fn knobs(&self, track: usize) -> Knobs {
        let k = &self.knobs[track];
        Knobs::new(k[0].get(), k[1].get(), k[2].get())
    }
}
