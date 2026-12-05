use std::f32::consts::TAU;

use crate::oscillators::phase::Phase;

pub struct SineOsc {
    phase: Phase,
}

impl SineOsc {
    pub fn new(phase: f32, sample_rate: f32) -> Self {
        Self {
            phase: Phase::new(phase, sample_rate),
        }
    }

    pub fn next(&mut self, freq: f32) -> f32 {
        (TAU * self.phase.advance(freq)).sin()
    }
}
