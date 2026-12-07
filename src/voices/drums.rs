use std::ops::{Deref, DerefMut};

use crate::{
    filters::{
        envelope::ExpDecay,
        hp::{HighPassFilter, HpCascade},
    },
    oscillators::{noise::WhiteNoiseGen, sine::SineOsc, square::SquareOsc},
    rand::Rand,
    voices::Voice,
};

struct DrumParams {
    start_freq: f32,
    end_freq: f32,
    tau_pitch: f32,
    tau_amp: f32,
    gain: f32,
}

pub struct Drum {
    osc: SineOsc,

    freq: ExpDecay,
    amp: ExpDecay,

    gain: f32,
}

impl Drum {
    fn new(params: DrumParams, sample_rate: f32) -> Self {
        Self {
            osc: SineOsc::new(0.0, sample_rate),
            freq: ExpDecay::new_range(
                params.start_freq,
                params.end_freq,
                params.tau_pitch,
                sample_rate,
            ),
            amp: ExpDecay::new_const(1.0, params.tau_amp, sample_rate),
            gain: params.gain,
        }
    }

    pub fn new_kick(sample_rate: f32) -> Self {
        Self::new(
            DrumParams {
                start_freq: 150.0,
                end_freq: 45.0,
                tau_pitch: 0.03,
                tau_amp: 0.25,
                gain: 1.0,
            },
            sample_rate,
        )
    }

    pub fn new_tom_low(sample_rate: f32) -> Self {
        Self::new(
            DrumParams {
                start_freq: 120.0,
                end_freq: 80.0,
                tau_pitch: 0.06,
                tau_amp: 0.3,
                gain: 0.5,
            },
            sample_rate,
        )
    }

    pub fn new_tom_mid(sample_rate: f32) -> Self {
        Self::new(
            DrumParams {
                start_freq: 180.0,
                end_freq: 120.0,
                tau_pitch: 0.05,
                tau_amp: 0.25,
                gain: 0.5,
            },
            sample_rate,
        )
    }

    pub fn new_tom_hi(sample_rate: f32) -> Self {
        Self::new(
            DrumParams {
                start_freq: 260.0,
                end_freq: 180.0,
                tau_pitch: 0.04,
                tau_amp: 0.2,
                gain: 0.5,
            },
            sample_rate,
        )
    }
}

pub struct Kick(Drum);

impl Kick {
    pub fn new(sample_rate: f32) -> Self {
        Self(Drum::new_kick(sample_rate))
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

impl Voice for Drum {
    fn next_step(&mut self) -> Option<f32> {
        let amp = self.amp.next();
        let freq = self.freq.next();

        if amp < 1e-4 {
            return None;
        }

        Some(self.osc.next(freq) * amp * self.gain)
    }
}

pub struct Snare {
    osc: SineOsc,
    freq: ExpDecay,

    noise: WhiteNoiseGen,
    hp: HighPassFilter,

    tone_env: ExpDecay,
    noise_env: ExpDecay,

    tone_gain: f32,
    noise_gain: f32,
}

impl Snare {
    pub fn new(rand: &mut Rand, sample_rate: f32) -> Self {
        Self {
            osc: SineOsc::new(0.0, sample_rate),
            freq: ExpDecay::new_range(185.0, 150.0, 0.3, sample_rate),
            tone_env: ExpDecay::new_const(1.0, 0.04, sample_rate),
            noise_env: ExpDecay::new_const(1.0, 0.08, sample_rate),
            noise: WhiteNoiseGen::new(rand.next_u32()),
            hp: HighPassFilter::new(1000.0, sample_rate),
            tone_gain: 0.7,
            noise_gain: 0.4,
        }
    }
}

impl Voice for Snare {
    fn next_step(&mut self) -> Option<f32> {
        let amp_tone = self.tone_env.next();
        let amp_noise = self.noise_env.next();

        if amp_tone < 1e-4 && amp_noise < 1e-4 {
            return None;
        }

        let t = self.osc.next(self.freq.next());
        let n = self.noise.next();
        let n = self.hp.process(n);

        Some(t * amp_tone * self.tone_gain + n * amp_noise * self.noise_gain)
    }
}

pub struct SnareRimshot {
    osc: [SineOsc; 2],
    tone_freq: [f32; 2],
    tone_amp: ExpDecay,
    noise: WhiteNoiseGen,
    noise_amp: ExpDecay,
    hp_mix: HighPassFilter,
    hp_noise: HighPassFilter,
    drive: f32,
    gain: f32,
}

impl SnareRimshot {
    pub fn new(rand: &mut Rand, sample_rate: f32) -> Self {
        Self {
            osc: [
                SineOsc::new(0.0, sample_rate),
                SineOsc::new(0.0, sample_rate),
            ],
            tone_freq: [455.0, 1667.0],
            tone_amp: ExpDecay::new_const(1.0, 0.01, sample_rate),
            noise: WhiteNoiseGen::new(rand.next_u32()),
            noise_amp: ExpDecay::new_const(1.0, 0.003, sample_rate),
            hp_noise: HighPassFilter::new(2000.00, sample_rate),
            hp_mix: HighPassFilter::new(300.0, sample_rate),
            drive: 3.0,
            gain: 0.5,
        }
    }
}

impl Voice for SnareRimshot {
    fn next_step(&mut self) -> Option<f32> {
        let amp_tone = self.tone_amp.next();
        let amp_noise = self.noise_amp.next();

        if amp_tone < 1e-4 && amp_noise < 1e-4 {
            return None;
        }

        let t = self
            .osc
            .iter_mut()
            .enumerate()
            .map(|(i, osc)| osc.next(self.tone_freq[i]))
            .sum::<f32>()
            * amp_tone;
        let n = self.hp_noise.process(self.noise.next() * amp_noise);
        let out = self.hp_mix.process(t + n);

        Some((out * self.drive).tanh() * self.gain)
    }
}

const HI_HAT_FREQS: [f32; 6] = [205.0, 304.0, 370.0, 523.0, 540.0, 800.0];

struct MetalBank {
    squares: [(SquareOsc, f32); 6],
}

impl MetalBank {
    fn new(pitch: f32, rand: &mut Rand, sample_rate: f32) -> Self {
        Self {
            squares: std::array::from_fn(|i| {
                (
                    SquareOsc::new(rand.next_unit(), sample_rate),
                    HI_HAT_FREQS[i] * pitch,
                )
            }),
        }
    }

    fn next(&mut self) -> f32 {
        self.squares
            .iter_mut()
            .map(|(s, f)| s.next(*f))
            .sum::<f32>()
            / 6.0
    }
}

pub struct HiHat {
    mb: MetalBank,
    noise: WhiteNoiseGen,
    hp: HpCascade<2>,
    amp: ExpDecay,
    square_gain: f32,
    noise_gain: f32,
}

impl HiHat {
    pub fn new(is_open: bool, rand: &mut Rand, sample_rate: f32) -> Self {
        let amp_tau_sec = if is_open { 0.15 } else { 0.02 };
        Self {
            mb: MetalBank::new(1.0, rand, sample_rate),
            noise: WhiteNoiseGen::new(rand.next_u32()),
            hp: HpCascade::new(7000.0, sample_rate),
            amp: ExpDecay::new_const(1.0, amp_tau_sec, sample_rate),
            square_gain: 0.3,
            noise_gain: 0.4,
        }
    }
}

impl Voice for HiHat {
    fn next_step(&mut self) -> Option<f32> {
        let amp = self.amp.next();

        if amp < 1e-4 {
            return None;
        }

        let n = self.noise.next() * self.noise_gain;
        let s = self.mb.next() * self.square_gain;
        let mix = self.hp.process(n + s);

        Some(mix * amp)
    }
}

pub struct Crash {
    mb: MetalBank,
    amp_fast: ExpDecay,
    amp_slow: ExpDecay,
    noise: WhiteNoiseGen,
    hp: HpCascade<2>,
    gain_tone: f32,
    gain_noise: f32,
    gain_mix: f32,
}

impl Crash {
    pub fn new(rand: &mut Rand, sample_rate: f32) -> Self {
        Self {
            mb: MetalBank::new(1.3, rand, sample_rate),
            amp_fast: ExpDecay::new_const(0.6, 0.06, sample_rate),
            amp_slow: ExpDecay::new_const(0.4, 0.9, sample_rate),
            hp: HpCascade::new(4000.0, sample_rate),
            noise: WhiteNoiseGen::new(rand.next_u32()),
            gain_tone: 0.5,
            gain_noise: 0.5,
            gain_mix: 0.35,
        }
    }
}

impl Voice for Crash {
    fn next_step(&mut self) -> Option<f32> {
        let amp = self.amp_fast.next() + self.amp_slow.next();

        if amp < 1e-3 {
            return None;
        }

        let t = self.mb.next() * self.gain_tone;
        let n = self.noise.next() * self.gain_noise;
        let mix = self.hp.process(t + n);

        Some(mix * amp * self.gain_mix)
    }
}

struct RideBellSine {
    sine: SineOsc,
    freq: f32,
    amp: ExpDecay,
}

impl RideBellSine {
    fn new(freq: f32, start_amp: f32, tau_sec: f32, sr: f32) -> Self {
        Self {
            sine: SineOsc::new(0.0, sr),
            freq,
            amp: ExpDecay::new_const(start_amp, tau_sec, sr),
        }
    }
}

pub struct Ride {
    bell: [RideBellSine; 3],
    bell_gain: f32,

    wash_osc: MetalBank,
    wash_noise: WhiteNoiseGen,
    wash_hp: HpCascade<2>,
    wash_amp_fast: ExpDecay,
    wash_amp_slow: ExpDecay,
    wash_noise_gain: f32,
    wash_gain: f32,

    mix_gain: f32,
}

impl Ride {
    pub fn new(rand: &mut Rand, sr: f32) -> Self {
        Self {
            bell: [
                RideBellSine::new(3000.0, 1.0, 0.25, sr),
                RideBellSine::new(4300.0, 0.6, 0.18, sr),
                RideBellSine::new(5800.0, 0.4, 0.12, sr),
            ],
            bell_gain: 0.2,

            wash_osc: MetalBank::new(1.2, rand, sr),
            wash_noise: WhiteNoiseGen::new(rand.next_u32()),
            wash_hp: HpCascade::new(5000.0, sr),
            wash_amp_fast: ExpDecay::new_const(0.3, 0.03, sr),
            wash_amp_slow: ExpDecay::new_const(0.3, 0.5, sr),
            wash_noise_gain: 0.2,
            wash_gain: 0.5,

            mix_gain: 0.3,
        }
    }
}

impl Voice for Ride {
    fn next_step(&mut self) -> Option<f32> {
        let mut bell_alive = false;
        let bell_mix = self
            .bell
            .iter_mut()
            .map(|b| {
                let amp = b.amp.next();
                if amp < 1e-3 {
                    0.0
                } else {
                    bell_alive = true;
                    b.sine.next(b.freq) * amp
                }
            })
            .sum::<f32>();

        let wash_amp = self.wash_amp_fast.next() + self.wash_amp_slow.next();

        if !bell_alive && wash_amp < 1e-3 {
            return None;
        }

        let bell_mix = (bell_mix * 1.5).tanh();
        let wash_mix = self
            .wash_hp
            .process(self.wash_osc.next() + self.wash_noise.next() * self.wash_noise_gain);

        Some((bell_mix * self.bell_gain + wash_mix * wash_amp * self.wash_gain) * self.mix_gain)
    }
}
