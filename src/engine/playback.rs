use std::{
    array,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
};

use crate::{
    engine::{
        chain::{Chain, NO_ROW, Playhead, Step, pack_position},
        shared::{STEPS, VOICES},
        *,
    },
    filters::limiter::Limiter,
    rand::Rand,
    voices::{AnyVoice, Knobs, drums::*, metronome::*},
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

    pub fn for_render(shared: Arc<Shared>, chain: Arc<Chain>, sample_rate: u32) -> Self {
        Self {
            playhead: Playhead::with_chain(chain),
            ..Self::new(
                shared,
                sample_rate,
                1,
                &mut Rand::new(rand::random::<u32>()),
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

        let pending: [u8; VOICES] =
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

                self.samples_to_next_step = self.sample_rate as u64 * 60 / (bpm * 4);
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
    fn record(&mut self, pending: [u8; VOICES], bpm: u64, latency: f32) {
        let step_len = (self.sample_rate as u64 * 60 / (bpm * 4)) as f32;
        let left = self.samples_to_next_step as f32 / step_len;
        let late = latency * self.sample_rate / step_len;
        let played = self.playhead.played() as i32;
        let pos = (played as f32 - left - late).round() as i32;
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

        let v: [u8; VOICES] = std::array::from_fn(|track| {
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

    fn trigger_tracks(&mut self, tracks: [u8; VOICES]) {
        for (track, &velocity) in tracks.iter().enumerate() {
            self.trigger(track, velocity);
        }
    }

    fn trigger(&mut self, track: usize, velocity: u8) {
        match track {
            TRACK_BD => self.trigger_bd(velocity),
            TRACK_SD => self.trigger_sd(velocity),
            TRACK_LT => self.trigger_lt(velocity),
            TRACK_HT => self.trigger_ht(velocity),
            TRACK_CP => self.trigger_cp(velocity),
            TRACK_RS => self.trigger_rs(velocity),
            TRACK_CH => self.trigger_ch(velocity),
            TRACK_OH => self.trigger_oh(velocity),
            _ => {}
        }
    }

    fn trigger_bd(&mut self, velocity: u8) {
        if velocity == 0 {
            return;
        }

        self.voices.push(AnyVoice::Kick(Kick::new(
            velocity,
            self.shared.knobs(TRACK_BD),
            self.sample_rate,
        )));
    }

    fn trigger_sd(&mut self, velocity: u8) {
        if velocity == 0 {
            return;
        }

        self.voices.push(AnyVoice::Snare(Snare::new(
            velocity,
            self.shared.knobs(TRACK_SD),
            &mut self.rand,
            self.sample_rate,
        )));
    }

    fn trigger_lt(&mut self, velocity: u8) {
        if velocity == 0 {
            return;
        }

        self.voices.push(AnyVoice::Tom(Drum::new_tom_mid(
            velocity,
            self.shared.knobs(TRACK_LT),
            self.sample_rate,
        )));
    }

    fn trigger_ht(&mut self, velocity: u8) {
        if velocity == 0 {
            return;
        }

        self.voices.push(AnyVoice::Tom(Drum::new_tom_hi(
            velocity,
            self.shared.knobs(TRACK_HT),
            self.sample_rate,
        )));
    }

    fn trigger_cp(&mut self, velocity: u8) {
        if velocity == 0 {
            return;
        }

        self.voices.push(AnyVoice::Clap(Clap::new(
            velocity,
            self.shared.knobs(TRACK_CP),
            &mut self.rand,
            self.sample_rate,
        )));
    }

    fn trigger_rs(&mut self, velocity: u8) {
        if velocity == 0 {
            return;
        }

        self.voices.push(AnyVoice::SnareRimshot(SnareRimshot::new(
            velocity,
            self.shared.knobs(TRACK_RS),
            &mut self.rand,
            self.sample_rate,
        )));
    }

    fn trigger_ch(&mut self, velocity: u8) {
        if velocity == 0 {
            return;
        }

        self.voices.push(AnyVoice::HiHat(HiHat::new(
            velocity,
            self.shared.knobs(TRACK_CH),
            false,
            &mut self.rand,
            self.sample_rate,
        )));
    }

    fn trigger_oh(&mut self, velocity: u8) {
        if velocity == 0 {
            return;
        }

        self.voices.push(AnyVoice::HiHat(HiHat::new(
            velocity,
            self.shared.knobs(TRACK_OH),
            true,
            &mut self.rand,
            self.sample_rate,
        )));
    }

    #[allow(dead_code)]
    fn trigger_cr(&mut self, velocity: u8) {
        if velocity == 0 {
            return;
        }

        self.voices.push(AnyVoice::Crash(Crash::new(
            velocity,
            &mut self.rand,
            self.sample_rate,
        )));
    }

    #[allow(dead_code)]
    fn trigger_rd(&mut self, velocity: u8) {
        if velocity == 0 {
            return;
        }

        self.voices.push(AnyVoice::Ride(Ride::new(
            velocity,
            &mut self.rand,
            self.sample_rate,
        )));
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
        Knobs::from(&self.knobs[track])
    }
}
