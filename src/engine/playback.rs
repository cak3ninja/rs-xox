use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

use crate::{
    engine::{Beat, TRACK_CRASH, TRACK_HIHAT, TRACK_KICK, TRACK_RIDE, TRACK_SNARE, TRACK_TOM},
    rand::Rand,
    voices::{AnyVoice, drums::*},
};

pub struct Playback<const S: usize> {
    voices: Vec<AnyVoice>,
    beat: Beat<S>,

    rand: Rand,
    clock: u64,
    step: usize,

    sample_rate: f32,
    sample_per_step: u64,
    channels: usize,

    active: Arc<AtomicU32>,
}

impl<const S: usize> Playback<S> {
    pub fn new(
        beat: Beat<S>,
        sample_rate: u32,
        channels: u16,
        rand: &mut Rand,
        active: Arc<AtomicU32>,
    ) -> Self {
        let steps_in_bar = beat.steps_in_bar();

        let sample_per_bar = (60 * 4 / beat.bpm as u32 * sample_rate) as u64;
        let sample_per_step = sample_per_bar / steps_in_bar as u64;

        Self {
            voices: Vec::with_capacity(160),
            beat,
            rand: Rand::new(rand.next_u32()),
            clock: 0,
            step: 0,
            sample_rate: sample_rate as f32,
            sample_per_step,
            channels: channels as usize,
            active,
        }
    }

    pub fn process(&mut self, data: &mut [f32]) {
        for frame in data.chunks_mut(self.channels) {
            if self.clock % self.sample_per_step == 0 {
                self.trigger_voices(self.step);
                self.advance_step();
            }
            self.clock += 1;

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
        self.trigger_kick(self.beat.patterns[TRACK_KICK][step]);
        self.trigger_snare(self.beat.patterns[TRACK_SNARE][step]);
        self.trigger_hihat(self.beat.patterns[TRACK_HIHAT][step]);
        self.trigger_tom(self.beat.patterns[TRACK_TOM][step]);
        self.trigger_crash(self.beat.patterns[TRACK_CRASH][step]);
        self.trigger_ride(self.beat.patterns[TRACK_RIDE][step]);
    }

    fn trigger_kick(&mut self, state: u8) {
        if state != 1 {
            return;
        }

        self.voices
            .push(AnyVoice::Kick(Kick::new(self.sample_rate)));
    }

    fn trigger_snare(&mut self, state: u8) {
        if 1 > state || state > 2 {
            return;
        }

        let voice = match state {
            1 => AnyVoice::Snare(Snare::new(&mut self.rand, self.sample_rate)),
            2 => AnyVoice::SnareRimshot(SnareRimshot::new(&mut self.rand, self.sample_rate)),
            _ => unreachable!(),
        };

        self.voices.push(voice);
    }

    fn trigger_tom(&mut self, state: u8) {
        if 1 > state || state > 3 {
            return;
        }

        let voice = match state {
            1 => AnyVoice::Tom(Drum::new_tom_hi(self.sample_rate)),
            2 => AnyVoice::Tom(Drum::new_tom_mid(self.sample_rate)),
            3 => AnyVoice::Tom(Drum::new_tom_low(self.sample_rate)),
            _ => unreachable!(),
        };

        self.voices.push(voice);
    }

    fn trigger_hihat(&mut self, state: u8) {
        if 1 > state || state > 2 {
            return;
        }

        let is_open = state == 2;

        self.voices.push(AnyVoice::HiHat(HiHat::new(
            is_open,
            &mut self.rand,
            self.sample_rate,
        )));
    }

    fn trigger_crash(&mut self, state: u8) {
        if state != 1 {
            return;
        }

        self.voices.push(AnyVoice::Crash(Crash::new(
            &mut self.rand,
            self.sample_rate,
        )));
    }

    fn trigger_ride(&mut self, state: u8) {
        if state != 1 {
            return;
        }

        self.voices
            .push(AnyVoice::Ride(Ride::new(&mut self.rand, self.sample_rate)));
    }

    fn advance_step(&mut self) {
        self.step = (self.step + 1) % self.beat.steps_in_bar();
    }

    fn report_voices(&self) {
        let mut mask = 0u32;
        for v in self.voices.iter() {
            mask |= v.kind().bit();
        }
        self.active.store(mask, Ordering::Relaxed);
    }
}
