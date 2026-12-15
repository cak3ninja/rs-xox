use crate::{
    filters::{envelope::ExpDecay, hp::Hp, lp::Lp},
    oscillators::{noise::WhiteNoiseGen, sine::Sine},
    primitives::{Add, Mul, SampleRate, SignalExt, WithGain, env, noise, sine},
    rand::Rand,
    voices::SignalVoice,
};

type TonePrimary = Mul<Sine<Add<f32, ExpDecay>>, ExpDecay>;
type ToneOvertone = Mul<Sine<f32>, ExpDecay>;
type Tone = Add<TonePrimary, ToneOvertone>;
type Click = Mul<Lp<Hp<WhiteNoiseGen>>, ExpDecay>;
type Clicky = WithGain<Add<Tone, Click>>;

pub type Metronome = SignalVoice<Clicky>;

impl Metronome {
    pub fn new(accent: bool, rand: &mut Rand, sr: SampleRate) -> Self {
        let (f, gain, tau): (f32, f32, f32) = if accent {
            (1800.0, 0.9, 0.02)
        } else {
            (1200.0, 0.6, 0.015)
        };

        let primary: TonePrimary = sine(f.add(env(0.15 * f, 0.003, sr)), sr).mul(env(1.0, tau, sr));
        let overtone: ToneOvertone = sine(f * 2.4, sr).mul(env(0.3, 0.008, sr));
        let tone = primary.add(overtone);

        let click = noise(rand)
            .hp(2000.0, sr)
            .lp(6000.0, sr)
            .mul(env(0.4, 0.0015, sr));

        Self(tone.add(click).mul(gain))
    }
}
