use std::{
    array,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
};

use crate::{
    engine::{
        shared::{STEPS, VOICES},
        *,
    },
    rand::Rand,
    voices::{AnyVoice, Knobs, drums::*, metronome::*},
};

pub struct Playback {
    voices: Vec<AnyVoice>,
    shared: Arc<Shared>,

    rand: Rand,
    step: usize,

    sample_rate: f32,
    samples_to_next_step: u64,
    channels: usize,
    skip: u16,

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
            skip: 0,
        }
    }

    pub fn process(&mut self, data: &mut [f32], latency: f32) {
        let running = self.shared.running.load(Ordering::Acquire);
        let restart = self.shared.restart.swap(false, Ordering::Relaxed);

        if !running || restart {
            self.step = 0;
            self.samples_to_next_step = 0;
            self.skip = 0;
        }

        if !running {
            self.shared.current_step.store(-1, Ordering::Relaxed);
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
            let step_len = (self.sample_rate as u64 * 60 / (bpm * 4)) as f32;
            let left = self.samples_to_next_step as f32 / step_len;
            let late = latency * self.sample_rate / step_len;
            let pos = self.step as f32 - left - late;
            let q = (pos.round() as i32).rem_euclid(STEPS as i32) as usize;

            for (track, &velocity) in pending.iter().enumerate() {
                if velocity == 0 {
                    continue;
                }

                self.shared.recorded[track].fetch_or(1 << q, Ordering::Relaxed);

                if q == self.step {
                    self.skip |= 1 << track;
                }
            }
        }

        for frame in data.chunks_mut(self.channels) {
            if running {
                if self.samples_to_next_step == 0 {
                    self.trigger_voices(self.step);
                    if self.shared.metronome.load(Ordering::Relaxed) && self.step % 4 == 0 {
                        self.voices.push(AnyVoice::Metronome(Metronome::new(
                            self.step == 0,
                            &mut self.rand,
                            self.sample_rate,
                        )));
                    }

                    self.shared
                        .current_step
                        .store(self.step as i32, Ordering::Relaxed);
                    self.step = (self.step + 1) % STEPS;

                    self.samples_to_next_step = self.sample_rate as u64 * 60 / (bpm * 4);
                }
                self.samples_to_next_step -= 1;
            }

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
        let mute = self.shared.mute.load(Ordering::Relaxed);
        let solo = self.shared.solo.load(Ordering::Relaxed);
        let silent = self.skip | mute | if solo != 0 { !solo } else { 0 };

        let v: [u8; VOICES] = std::array::from_fn(|track| {
            if silent & (1 << track) != 0 {
                0
            } else {
                self.shared.pattern[track][step].load(Ordering::Relaxed)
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
