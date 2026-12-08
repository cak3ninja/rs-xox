use std::f32::consts::TAU;

pub(crate) struct OnePole {
    lp: f32,
    a: f32,
}

impl OnePole {
    pub(crate) fn new(fc: f32, sr: f32) -> Self {
        Self {
            lp: 0.0,
            a: 1.0 - (-TAU * fc / sr).exp(),
        }
    }

    pub(crate) fn step(&mut self, x: f32) -> f32 {
        self.lp += self.a * (x - self.lp);
        self.lp
    }
}
