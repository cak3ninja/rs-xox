use std::f32::consts::TAU;

pub struct HighPassFilter {
    lp: f32,
    a: f32,
}

impl HighPassFilter {
    pub fn new(f_c: f32, sample_rate: f32) -> Self {
        Self {
            lp: 0.0,
            a: 1.0 - (-TAU * f_c / sample_rate).exp(),
        }
    }

    pub fn process(&mut self, input: f32) -> f32 {
        self.lp = self.lp + self.a * (input - self.lp);

        input - self.lp
    }
}
