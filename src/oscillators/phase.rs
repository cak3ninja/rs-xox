pub struct Phase {
    value: f32,
    sample_rate: f32,
}

impl Phase {
    pub fn new(start_value: f32, sample_rate: f32) -> Self {
        Self {
            value: start_value,
            sample_rate,
        }
    }

    pub fn advance(&mut self, freq: f32) -> f32 {
        let cur_value = self.value;

        self.value += freq / self.sample_rate;
        if self.value >= 1.0 {
            self.value = self.value.rem_euclid(1.0);
        }

        cur_value
    }
}
