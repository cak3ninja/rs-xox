use crate::primitives::SampleRate;

pub struct Limiter {
    env: f32,
    release: f32,
    threshold: f32,
}

impl Limiter {
    pub fn new(sample_rate: SampleRate) -> Self {
        let release_secs = 0.08;

        Self {
            env: 0.0,
            release: (-1.0 / (release_secs * sample_rate)).exp(),
            threshold: 0.9,
        }
    }

    pub fn process(&mut self, x: f32) -> f32 {
        let a = x.abs();

        self.env = if a > self.env {
            a
        } else {
            a + (self.env - a) * self.release
        };

        let g = if self.env > self.threshold {
            self.threshold / self.env
        } else {
            1.0
        };

        x * g
    }
}
