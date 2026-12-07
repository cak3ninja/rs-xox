use crate::{oscillators::phase::Phase, primitives::Signal, rand::Rand};

pub struct SquareOsc {
    phase: Phase,
}

impl SquareOsc {
    pub fn new(phase: f32, sample_rate: f32) -> Self {
        Self {
            phase: Phase::new(phase, sample_rate),
        }
    }

    pub fn next(&mut self, freq: f32) -> f32 {
        if self.phase.advance(freq) < 0.5 {
            1.0
        } else {
            -1.0
        }
    }
}

pub struct Square<F> {
    osc: SquareOsc,
    freq: F,
}

impl<F> Square<F> {
    pub fn new(freq: F, rand: &mut Rand, sr: f32) -> Self {
        Self {
            osc: SquareOsc::new(rand.next_unit(), sr),
            freq,
        }
    }
}

impl<F: Signal> Signal for Square<F> {
    fn next(&mut self) -> f32 {
        let f = self.freq.next();
        self.osc.next(f)
    }
}
