use crate::oscillators::phase::Phase;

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
