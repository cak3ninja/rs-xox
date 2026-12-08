use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

use crate::{
    engine::{
        shared::{KNOBS, Knob, STEPS, VOICES},
        *,
    },
    rand::Rand,
    voices::{AnyVoice, Knobs, drums::*},
};

pub struct Playback {
    voices: Vec<AnyVoice>,
    shared: Arc<Shared>,

    rand: Rand,
    step: usize,

    sample_rate: f32,
    samples_to_next_step: u64,
    channels: usize,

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
            rand: Rand::new(rand.next_u32()),
            step: 0,
            sample_rate: sample_rate as f32,
            samples_to_next_step: 0u64,
            channels: channels as usize,
            active,
        }
    }

    pub fn process(&mut self, data: &mut [f32]) {
        if self.shared.restart.swap(false, Ordering::Acquire) {
            self.step = 0;
            self.samples_to_next_step = 0;
            self.voices.clear();
        }

        for frame in data.chunks_mut(self.channels) {
            if self.samples_to_next_step == 0 {
                self.trigger_voices(self.step);
                self.shared
                    .current_step
                    .store(self.step as i32, Ordering::Relaxed);
                self.step = (self.step + 1) % STEPS;
                let bpm = self.shared.bpm.load(Ordering::Relaxed) as u64;
                self.samples_to_next_step = self.sample_rate as u64 * 60 / (bpm * 4);
            }
            self.samples_to_next_step -= 1;

            let mix = self.mix();
            for out in frame.iter_mut() {
                *out = mix;
            }
        }

        self.report_voices();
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

        mix
    }

    fn trigger_voices(&mut self, step: usize) {
        let v: [u8; VOICES] =
            std::array::from_fn(|track| self.shared.pattern[track][step].load(Ordering::Relaxed));

        self.trigger_bd(v[TRACK_BD]);
        self.trigger_sd(v[TRACK_SD]);
        self.trigger_lt(v[TRACK_LT]);
        self.trigger_ht(v[TRACK_HT]);
        self.trigger_cp(v[TRACK_CP]);
        self.trigger_rs(v[TRACK_RS]);
        self.trigger_ch(v[TRACK_CH]);
        self.trigger_oh(v[TRACK_OH]);
    }

    fn trigger_bd(&mut self, velocity: u8) {
        if velocity == 0 {
            return;
        }

        self.voices.push(AnyVoice::Kick(Kick::new(
            self.shared.knobs(TRACK_BD),
            self.sample_rate,
        )));
    }

    fn trigger_sd(&mut self, velocity: u8) {
        if velocity == 0 {
            return;
        }

        self.voices.push(AnyVoice::Snare(Snare::new(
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
            self.shared.knobs(TRACK_LT),
            self.sample_rate,
        )));
    }

    fn trigger_ht(&mut self, velocity: u8) {
        if velocity == 0 {
            return;
        }

        self.voices.push(AnyVoice::Tom(Drum::new_tom_hi(
            self.shared.knobs(TRACK_HT),
            self.sample_rate,
        )));
    }

    fn trigger_cp(&mut self, velocity: u8) {
        if velocity == 0 {
            return;
        }

        self.voices.push(AnyVoice::Clap(Clap::new(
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
            self.shared.knobs(TRACK_OH),
            true,
            &mut self.rand,
            self.sample_rate,
        )));
    }

    fn trigger_cr(&mut self, velocity: u8) {
        if velocity == 0 {
            return;
        }

        self.voices.push(AnyVoice::Crash(Crash::new(
            &mut self.rand,
            self.sample_rate,
        )));
    }

    fn trigger_rd(&mut self, velocity: u8) {
        if velocity == 0 {
            return;
        }

        self.voices
            .push(AnyVoice::Ride(Ride::new(&mut self.rand, self.sample_rate)));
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
