pub fn xorshift(seed: u32) -> u32 {
    let mut x = seed;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;

    x
}

pub struct Rand {
    value: u32,
}

impl Rand {
    pub fn new(seed: u32) -> Self {
        Self {
            value: if seed == 0 { 0x9E37_79B9 } else { seed },
        }
    }

    pub fn next_u32(&mut self) -> u32 {
        self.value = xorshift(self.value);

        self.value
    }

    /// Returns [0, 1)
    pub fn next_unit(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Returns [-1, 1)
    pub fn next_bipolar(&mut self) -> f32 {
        self.next_unit() * 2.0 - 1.0
    }
}
