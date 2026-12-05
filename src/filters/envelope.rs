pub struct ExpDecay {
    value: f32,
    limit: f32,
    k: f32,
}

impl ExpDecay {
    pub fn new_range(start_value: f32, end_value: f32, tau_sec: f32, sample_rate: f32) -> Self {
        Self {
            value: start_value - end_value,
            limit: end_value,
            k: decay_coef(tau_sec, sample_rate),
        }
    }

    pub fn new_const(start_value: f32, tau_sec: f32, sample_rate: f32) -> Self {
        Self::new_range(start_value, 0.0, tau_sec, sample_rate)
    }

    pub fn next(&mut self) -> f32 {
        let cur_value = self.value;
        self.value *= self.k;

        self.limit + cur_value
    }
}

fn decay_coef(tau_sec: f32, sample_rate: f32) -> f32 {
    (-1.0 / (tau_sec * sample_rate)).exp()
}
