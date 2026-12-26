use crate::{
    filters::one_pole::OnePole,
    primitives::{SampleRate, Signal},
};

pub struct LowPassFilter {
    core: OnePole,
}

impl LowPassFilter {
    pub fn new(fc: f32, sr: SampleRate) -> Self {
        Self {
            core: OnePole::new(fc, sr),
        }
    }

    pub fn process(&mut self, input: f32) -> f32 {
        self.core.step(input)
    }
}

pub struct Lp<S> {
    input: S,
    filter: LowPassFilter,
}

impl<S: Signal> Lp<S> {
    pub fn new(input: S, fc: f32, sr: f32) -> Self {
        Self {
            input,
            filter: LowPassFilter::new(fc, sr),
        }
    }
}

impl<S: Signal> Signal for Lp<S> {
    fn next(&mut self) -> f32 {
        let x = self.input.next();
        self.filter.process(x)
    }

    fn is_done(&self) -> bool {
        self.input.is_done()
    }
}
