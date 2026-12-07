use std::f32::consts::TAU;

use crate::primitives::Signal;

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

pub struct HpCascade<const N: usize> {
    stages: [HighPassFilter; N],
}

impl<const N: usize> HpCascade<N> {
    pub fn new(f_c: f32, sample_rate: f32) -> Self {
        Self {
            stages: std::array::from_fn(|_| HighPassFilter::new(f_c, sample_rate)),
        }
    }

    pub fn process(&mut self, input: f32) -> f32 {
        self.stages.iter_mut().fold(input, |acc, f| f.process(acc))
    }
}

pub struct Hp<S> {
    input: S,
    filter: HighPassFilter,
}

impl<S: Signal> Hp<S> {
    pub fn new(input: S, fc: f32, sr: f32) -> Self {
        Self {
            input,
            filter: HighPassFilter::new(fc, sr),
        }
    }
}

impl<S: Signal> Signal for Hp<S> {
    fn next(&mut self) -> f32 {
        let x = self.input.next();
        self.filter.process(x)
    }

    fn is_done(&self) -> bool {
        self.input.is_done()
    }
}

pub struct HpStages<S, const N: usize> {
    input: S,
    filter: HpCascade<N>,
}

impl<S, const N: usize> HpStages<S, N> {
    pub fn new(input: S, fc: f32, sr: f32) -> Self {
        Self {
            input,
            filter: HpCascade::new(fc, sr),
        }
    }
}

impl<S: Signal, const N: usize> Signal for HpStages<S, N> {
    fn next(&mut self) -> f32 {
        let x = self.input.next();
        self.filter.process(x)
    }

    fn is_done(&self) -> bool {
        self.input.is_done()
    }
}
