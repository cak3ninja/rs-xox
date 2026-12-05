use crate::rand::Rand;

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
