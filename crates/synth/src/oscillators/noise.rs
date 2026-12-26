use crate::{primitives::Signal, rand::Rand};

pub struct WhiteNoiseGen {
    rand: Rand,
}

impl WhiteNoiseGen {
    pub fn new(seed: u32) -> Self {
        Self {
            rand: Rand::new(seed),
        }
    }

    pub fn next(&mut self) -> f32 {
        self.rand.next_bipolar()
    }
}

impl Signal for WhiteNoiseGen {
    fn next(&mut self) -> f32 {
        WhiteNoiseGen::next(self)
    }
}
