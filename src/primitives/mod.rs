use crate::{
    filters::{envelope::ExpDecay, hp::Hp},
    oscillators::{noise::WhiteNoiseGen, sine::Sine},
    rand::Rand,
};

pub trait Signal {
    fn next(&mut self) -> f32;
    fn is_done(&self) -> bool {
        false
    }
}

impl Signal for f32 {
    fn next(&mut self) -> f32 {
        *self
    }
}

pub struct Mul<A, B>(A, B);

impl<A: Signal, B: Signal> Signal for Mul<A, B> {
    fn next(&mut self) -> f32 {
        self.0.next() * self.1.next()
    }

    fn is_done(&self) -> bool {
        self.0.is_done() || self.1.is_done()
    }
}

pub struct Add<A, B>(A, B);

impl<A: Signal, B: Signal> Signal for Add<A, B> {
    fn next(&mut self) -> f32 {
        self.0.next() + self.1.next()
    }

    fn is_done(&self) -> bool {
        self.0.is_done() && self.1.is_done()
    }
}

pub trait SignalExt: Signal + Sized {
    fn mul<B: Signal>(self, other: B) -> Mul<Self, B> {
        Mul(self, other)
    }

    fn add<B: Signal>(self, other: B) -> Add<Self, B> {
        Add(self, other)
    }

    fn hp(self, fc: f32, sr: f32) -> Hp<Self> {
        Hp::new(self, fc, sr)
    }
}

impl<S: Signal> SignalExt for S {}

pub fn sine<F: Signal>(freq: F, sr: f32) -> Sine<F> {
    Sine::new(freq, sr)
}

pub fn env(start: f32, tau: f32, sr: f32) -> ExpDecay {
    ExpDecay::new_const(start, tau, sr)
}

pub fn env_range(start: f32, end: f32, tau: f32, sr: f32) -> ExpDecay {
    ExpDecay::new_range(start, end, tau, sr)
}

pub fn noise(rand: &mut Rand) -> WhiteNoiseGen {
    WhiteNoiseGen::new(rand.next_u32())
}
