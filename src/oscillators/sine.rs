use std::f32::consts::TAU;

use crate::{oscillators::phase::Phase, primitives::Signal};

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

pub struct Sine<F> {
    osc: SineOsc,
    freq: F,
}

impl<F> Sine<F> {
    pub fn new(freq: F, sr: f32) -> Self {
        Self {
            osc: SineOsc::new(1.0, sr),
            freq,
        }
    }
}

impl<F: Signal> Signal for Sine<F> {
    fn next(&mut self) -> f32 {
        let f = self.freq.next();
        self.osc.next(f)
    }
}
