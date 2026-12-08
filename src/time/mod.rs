use crate::primitives::{SampleRate, Signal};

pub struct Delayed<S> {
    input: S,
    remaining_samples: u64,
}

impl<S> Delayed<S> {
    pub fn new(input: S, delay_sec: f32, sr: SampleRate) -> Self {
        let remaining_samples = (delay_sec * sr).round() as u64;
        Self {
            input,
            remaining_samples,
        }
    }
}

impl<S: Signal> Signal for Delayed<S> {
    fn next(&mut self) -> f32 {
        if self.remaining_samples > 0 {
            self.remaining_samples -= 1;
            return 0.0;
        }

        self.input.next()
    }

    fn is_done(&self) -> bool {
        self.remaining_samples == 0 && self.input.is_done()
    }
}
