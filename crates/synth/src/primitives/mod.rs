use crate::{
    filters::{
        biquad::Bp,
        envelope::ExpDecay,
        hp::{Hp, HpStages},
        lp::Lp,
        saturation::Sat,
    },
    oscillators::{noise::WhiteNoiseGen, sine::Sine, square::Square},
    rand::Rand,
    time::Delayed,
};

pub type Freq = f32;
pub type Gain = f32;
pub type SampleRate = f32;

type TwoPhaseDecay = Add<ExpDecay, ExpDecay>;

pub type WithGain<S> = Mul<S, Gain>;
pub type Decaying<S> = Mul<S, ExpDecay>;
pub type DecayingTwoPhase<S> = Mul<S, TwoPhaseDecay>;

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

pub struct Sum<S, const N: usize>(pub [S; N]);

impl<S: Signal, const N: usize> Signal for Sum<S, N> {
    fn next(&mut self) -> f32 {
        self.0.iter_mut().map(|s| s.next()).sum()
    }

    fn is_done(&self) -> bool {
        self.0.iter().all(|s| s.is_done())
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

    fn lp(self, fc: f32, sr: f32) -> Lp<Self> {
        Lp::new(self, fc, sr)
    }

    /// Through a band-pass at `fc` Hz with quality `q` (see [`Biquad::new`](crate::filters::biquad::Biquad::new)).
    fn bp(self, fc: Freq, q: f32, sr: SampleRate) -> Bp<Self> {
        Bp::new(self, fc, q, sr)
    }

    fn hp_stages<const N: usize>(self, fc: f32, sr: f32) -> HpStages<Self, N> {
        HpStages::new(self, fc, sr)
    }

    fn sat(self, drive: f32) -> Sat<Self> {
        Sat::new(self, drive)
    }

    fn delayed(self, delay_sec: f32, sr: f32) -> Delayed<Self> {
        Delayed::new(self, delay_sec, sr)
    }
}

impl<S: Signal> SignalExt for S {}

pub fn sine<F: Signal>(freq: F, sr: f32) -> Sine<F> {
    Sine::new(freq, sr)
}

pub fn square<F: Signal>(freq: F, rand: &mut Rand, sr: f32) -> Square<F> {
    Square::new(freq, rand, sr)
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
