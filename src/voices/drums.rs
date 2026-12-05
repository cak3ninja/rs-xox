use crate::{
    filters::{envelope::ExpDecay, hp::HighPassFilter},
    oscillators::{noise::WhiteNoiseGen, sine::SineOsc, square::SquareOsc},
    rand::Rand,
    voices::Voice,
};

pub struct Kick {
    osc: SineOsc,

    freq: ExpDecay,
    amp: ExpDecay,
}

impl Kick {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            osc: SineOsc::new(0.0, sample_rate),
            freq: ExpDecay::new_range(150.0, 45.0, 0.03, sample_rate),
            amp: ExpDecay::new_const(1.0, 0.25, sample_rate),
        }
    }
}

impl Voice for Kick {
    fn next_step(&mut self) -> Option<f32> {
        let amp = self.amp.next();
        let freq = self.freq.next();

        if amp < 1e-4 {
            return None;
        }

        Some(self.osc.next(freq) * amp)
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

const HI_HAT_FREQS: [f32; 6] = [205.0, 304.0, 370.0, 523.0, 540.0, 800.0];

pub struct HiHat {
    squares: [(SquareOsc, f32); 6],
    noise: WhiteNoiseGen,
    hp: [HighPassFilter; 2],
    amp: ExpDecay,
    square_gain: f32,
    noise_gain: f32,
}

impl HiHat {
    pub fn new(is_open: bool, rand: &mut Rand, sample_rate: f32) -> Self {
        let amp_tau_sec = if is_open { 0.15 } else { 0.02 };
        Self {
            squares: std::array::from_fn(|i| {
                (
                    SquareOsc::new(rand.next_unit(), sample_rate),
                    HI_HAT_FREQS[i],
                )
            }),
            noise: WhiteNoiseGen::new(rand.next_u32()),
            hp: [
                HighPassFilter::new(7000.0, sample_rate),
                HighPassFilter::new(7000.0, sample_rate),
            ],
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
        let s = self
            .squares
            .iter_mut()
            .map(|(s, f)| s.next(*f))
            .sum::<f32>()
            * self.square_gain;

        let mut mix = n + s;
        for hp in self.hp.iter_mut() {
            mix = hp.process(mix);
        }

        Some(mix * amp)
    }
}
