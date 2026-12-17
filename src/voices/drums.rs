use std::ops::{Deref, DerefMut};

use crate::{
    filters::{
        envelope::ExpDecay,
        hp::{Hp, HpStages},
        lp::Lp,
        saturation::Sat,
    },
    oscillators::{noise::WhiteNoiseGen, sine::Sine, square::Square},
    primitives::*,
    rand::Rand,
    time::Delayed,
    voices::{Knobs, SignalVoice},
};

struct DrumParams {
    start_freq: f32,
    end_freq: f32,
    tau_pitch: f32,
    tau_amp: f32,
    gain: f32,
}

type DrumSignal = WithGain<Sat<Mul<Sine<ExpDecay>, ExpDecay>>>;
pub type Drum = SignalVoice<DrumSignal>;

impl Drum {
    fn new(velocity: u8, params: DrumParams, sr: f32) -> Self {
        let tone = sine(
            env_range(params.start_freq, params.end_freq, params.tau_pitch, sr),
            sr,
        );
        Self(
            tone.mul(env(1.0, params.tau_amp, sr))
                .sat(1.5)
                .mul(params.gain * velocity.to_gain()),
        )
    }

    pub fn new_kick(velocity: u8, knobs: Knobs, sample_rate: f32) -> Self {
        let tone_knob = Knobs::scale(knobs.tone);

        Self::new(
            velocity,
            DrumParams {
                start_freq: 150.0 * tone_knob,
                end_freq: 45.0 * tone_knob,
                tau_pitch: 0.03,
                tau_amp: 0.25 * Knobs::scale(knobs.shape),
                gain: 1.0 * Knobs::level(knobs.level),
            },
            sample_rate,
        )
    }

    #[allow(dead_code)]
    pub fn new_tom_low(velocity: u8, knobs: Knobs, sample_rate: f32) -> Self {
        let tone_knob = Knobs::scale(knobs.tone);

        Self::new(
            velocity,
            DrumParams {
                start_freq: 120.0 * tone_knob,
                end_freq: 80.0 * tone_knob,
                tau_pitch: 0.06,
                tau_amp: 0.3 * Knobs::scale(knobs.shape),
                gain: 1.0 * Knobs::level(knobs.level),
            },
            sample_rate,
        )
    }

    pub fn new_tom_mid(velocity: u8, knobs: Knobs, sample_rate: f32) -> Self {
        let tone_knob = Knobs::scale(knobs.tone);

        Self::new(
            velocity,
            DrumParams {
                start_freq: 180.0 * tone_knob,
                end_freq: 120.0 * tone_knob,
                tau_pitch: 0.05,
                tau_amp: 0.25 * Knobs::scale(knobs.shape),
                gain: 0.65 * Knobs::level(knobs.level),
            },
            sample_rate,
        )
    }

    pub fn new_tom_hi(velocity: u8, knobs: Knobs, sample_rate: f32) -> Self {
        let tone_knob = Knobs::scale(knobs.tone);

        Self::new(
            velocity,
            DrumParams {
                start_freq: 260.0 * tone_knob,
                end_freq: 180.0 * tone_knob,
                tau_pitch: 0.04,
                tau_amp: 0.2 * Knobs::scale(knobs.shape),
                gain: 0.5 * Knobs::level(knobs.level),
            },
            sample_rate,
        )
    }
}

pub struct Kick(Drum);

impl Kick {
    pub fn new(velocity: u8, knobs: Knobs, sample_rate: f32) -> Self {
        Self(Drum::new_kick(velocity, knobs, sample_rate))
    }
}

impl Deref for Kick {
    type Target = Drum;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for Kick {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

type SnareToneSignal = Mul<Mul<Sine<ExpDecay>, ExpDecay>, f32>;
type SnareRattleSignal = Mul<Mul<Hp<WhiteNoiseGen>, ExpDecay>, f32>;
type SnareSignal = WithGain<Add<SnareToneSignal, SnareRattleSignal>>;
pub type Snare = SignalVoice<SnareSignal>;

impl Snare {
    pub fn new(velocity: u8, knobs: Knobs, rand: &mut Rand, sr: f32) -> Self {
        let tone_knob = Knobs::scale(knobs.tone);

        let tone = sine(env_range(185.0 * tone_knob, 150.0 * tone_knob, 0.3, sr), sr)
            .mul(env(1.0, 0.04, sr))
            .mul(0.7);
        let rattle = noise(rand)
            .hp(1000.0, sr)
            .mul(env(1.0, 0.08, sr))
            .mul(0.4 * Knobs::scale(knobs.shape));

        Self(
            tone.add(rattle)
                .mul(Knobs::level(knobs.level) * velocity.to_gain()),
        )
    }
}

type SnareRimshotToneSignal = Mul<Add<Sine<Freq>, Sine<Freq>>, ExpDecay>;
type SnareRimshotRattleSignal = Hp<Mul<WhiteNoiseGen, ExpDecay>>;
type SnareRimshotSignal = Mul<Sat<Hp<Add<SnareRimshotToneSignal, SnareRimshotRattleSignal>>>, Gain>;
pub type SnareRimshot = SignalVoice<SnareRimshotSignal>;

impl SnareRimshot {
    pub fn new(velocity: u8, knobs: Knobs, rand: &mut Rand, sr: f32) -> Self {
        let tone_knob = Knobs::scale(knobs.tone);

        let tone: SnareRimshotToneSignal = sine(455.0 * tone_knob, sr)
            .add(sine(1667.0 * tone_knob, sr))
            .mul(env(1.0, 0.01, sr));
        let rattle = noise(rand).mul(env(1.0, 0.003, sr)).hp(2000.0, sr);

        Self(
            tone.add(rattle)
                .hp(300.0, sr)
                .sat(3.0 * Knobs::scale(knobs.shape))
                .mul(0.5 * Knobs::level(knobs.level) * velocity.to_gain()),
        )
    }
}

const METAL_FREQS: [f32; 6] = [205.0, 304.0, 370.0, 523.0, 540.0, 800.0];

type MetalBankSignal = Mul<Sum<Square<Freq>, 6>, Gain>;

impl MetalBankSignal {
    fn new(pitch: f32, rand: &mut Rand, sr: SampleRate) -> Self {
        Sum(METAL_FREQS.map(|f| square(f * pitch, rand, sr))).mul(0.17)
    }
}

fn metal_bank(pitch: f32, rand: &mut Rand, sr: SampleRate) -> MetalBankSignal {
    MetalBankSignal::new(pitch, rand, sr)
}

type HiHatSignal =
    WithGain<Decaying<HpStages<Add<WithGain<MetalBankSignal>, WithGain<WhiteNoiseGen>>, 2>>>;
pub type HiHat = SignalVoice<HiHatSignal>;

impl HiHat {
    pub fn new(velocity: u8, knobs: Knobs, is_open: bool, rand: &mut Rand, sr: f32) -> Self {
        let loudness = Knobs::scale_by(knobs.tone, 1.6);
        let pitch = Knobs::scale_by(knobs.tone, 1.5);
        let cutoff = 7000.0 * Knobs::scale_by(knobs.tone, 1.3);

        let amp_tau_sec = if is_open { 0.15 } else { 0.02 };
        let mb = metal_bank(pitch, rand, sr).mul(0.3);
        let noise = noise(rand).mul(0.4);

        Self(
            mb.add(noise)
                .hp_stages(cutoff, sr)
                .mul(env(1.0, amp_tau_sec * Knobs::scale(knobs.shape), sr))
                .mul(Knobs::level(knobs.level) * loudness * velocity.to_gain()),
        )
    }
}

type CrashTone = WithGain<MetalBankSignal>;
type CrashRattle = WithGain<WhiteNoiseGen>;
type CrashSignal = WithGain<HpStages<DecayingTwoPhase<Add<CrashTone, CrashRattle>>, 2>>;
pub type Crash = SignalVoice<CrashSignal>;

impl Crash {
    #[allow(dead_code)]
    pub fn new(velocity: u8, rand: &mut Rand, sr: SampleRate) -> Self {
        let tone = metal_bank(1.3, rand, sr).mul(0.5);
        let rattle = noise(rand).mul(0.5);
        let mix = tone.add(rattle);

        let amp = env(0.6, 0.06, sr).add(env(0.4, 0.9, sr));

        Self(
            mix.mul(amp)
                .hp_stages(4000.0, sr)
                .mul(0.5 * velocity.to_gain()),
        )
    }
}

type RideBellSignal = WithGain<Sat<Sum<Decaying<Sine<Freq>>, 3>>>;
type RideWashSignal =
    WithGain<DecayingTwoPhase<HpStages<Add<MetalBankSignal, WithGain<WhiteNoiseGen>>, 2>>>;
type RideSignal = WithGain<Add<RideBellSignal, RideWashSignal>>;
pub type Ride = SignalVoice<RideSignal>;

impl Ride {
    #[allow(dead_code)]
    pub fn new(velocity: u8, rand: &mut Rand, sr: SampleRate) -> Self {
        let bell: RideBellSignal = Sum([
            sine(3000.0, sr).mul(env(1.0, 0.25, sr)),
            sine(4300.0, sr).mul(env(0.6, 0.18, sr)),
            sine(5800.0, sr).mul(env(0.4, 0.12, sr)),
        ])
        .sat(1.5)
        .mul(0.2);
        let wash_amp = env(0.3, 0.03, sr).add(env(0.3, 0.5, sr));
        let wash: RideWashSignal = metal_bank(1.2, rand, sr)
            .add(noise(rand).mul(0.2))
            .hp_stages(5000.0, sr)
            .mul(wash_amp)
            .mul(0.5);

        Self(bell.add(wash).mul(0.3 * velocity.to_gain()))
    }
}

type ClapToneSignal = Lp<Hp<WhiteNoiseGen>>;
type ClapAmpSignal = Add<Sum<Delayed<ExpDecay>, 3>, Delayed<ExpDecay>>;
type ClapSignal = WithGain<Mul<ClapToneSignal, ClapAmpSignal>>;
pub type Clap = SignalVoice<ClapSignal>;

impl Clap {
    pub fn new(velocity: u8, knobs: Knobs, rand: &mut Rand, sr: SampleRate) -> Self {
        let d1 = 0.008 + 0.005 * rand.next_unit();
        let d2 = d1 + 0.008 + 0.005 * rand.next_unit();
        let tail_start = d2 + 0.008;

        let tone: ClapToneSignal = noise(rand)
            .hp(900.0, sr)
            .lp(2500.0 * Knobs::scale(knobs.tone), sr);
        let amp: ClapAmpSignal = Sum([
            env(0.8, 0.004, sr).delayed(0.0, sr),
            env(1.0, 0.004, sr).delayed(d1, sr),
            env(0.9, 0.004, sr).delayed(d2, sr),
        ])
        .add(env(0.6, 0.1 * Knobs::scale(knobs.shape), sr).delayed(tail_start, sr));

        Self(
            tone.mul(amp)
                .mul(0.6 * Knobs::level(knobs.level) * velocity.to_gain()),
        )
    }
}

trait ToGain {
    fn to_gain(self) -> f32;
}

impl ToGain for u8 {
    fn to_gain(self) -> f32 {
        f32::from(self.min(127)) / 127.0
    }
}
