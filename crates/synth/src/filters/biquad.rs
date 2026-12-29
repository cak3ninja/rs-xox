//! A biquad: a two-pole, two-zero filter, the building block of most resonant filters.
//!
//! Only the band-pass is built here, the one Web Audio's `BiquadFilterNode` calls
//! `"bandpass"` (Audio EQ Cookbook, constant 0 dB peak gain): the old web demo's snare
//! rattle is white noise through it at 2200 Hz, Q 1.

use std::f32::consts::PI;

use crate::primitives::{Freq, SampleRate, Signal};

/// A band-pass filter: passes `fc` unchanged and cuts more the further a frequency is from it.
///
/// Each output sample is a mix of the last three inputs (weights `b`) and the last two outputs
/// (weights `a`, the feedback that makes it ring at `fc`):
///
/// ```text
/// y[n] = b0·x[n] + b1·x[n-1] + b2·x[n-2] - a1·y[n-1] - a2·y[n-2]
/// ```
///
/// It runs in transposed direct form II, which keeps that memory in two numbers (`z`) and stays
/// accurate in `f32`. The state starts at rest, so a filter made for a hit rings only with it.
pub struct Biquad {
    /// Feedback weights `(a1, a2)`, divided by `a0`. `a1` sets the frequency it rings at,
    /// `a2` how quickly the ringing dies out.
    a: (f32, f32),
    /// Input weights `(b0, b1, b2)`, divided by `a0`. For the band-pass `(α, 0, -α)`: the
    /// difference between a sample and the one two before, which is 0 for DC and for Nyquist.
    b: (f32, f32, f32),
    /// The memory: what the next sample and the one after it get from the past.
    z: (f32, f32),
}

impl Biquad {
    /// A band-pass at `fc` Hz with quality `q`, for `sr` samples per second.
    ///
    /// `q` sets the width: about 0.7–2 is a broad band of noise (1 is the web snare's), 5 and
    /// up rings like a pitch. The gain is exactly 1 (0 dB) at `fc`. Below it the response
    /// follows the analog `1 / sqrt(1 + q²·(f/fc - fc/f)²)`; above it, it falls a little faster,
    /// as every digital biquad does near Nyquist (at `fc` 2200 Hz, Q 1: 0.256 two octaves down,
    /// 0.229 two octaves up).
    pub fn new(fc: Freq, q: f32, sr: SampleRate) -> Self {
        // The centre in radians per sample, and the bandwidth in the terms of the formulas.
        let w0 = 2.0 * PI * fc / sr;
        let alpha = w0.sin() / (2.0 * q);

        // The formulas give y[n] the weight a0: dividing by it leaves y[n] alone, and the peak at 1.
        let a0 = 1.0 + alpha;
        let a = ((-2.0 * w0.cos()) / a0, (1.0 - alpha) / a0);
        let b = (alpha / a0, 0.0, -alpha / a0);

        Self {
            a,
            b,
            z: (0.0, 0.0),
        }
    }

    /// Filters one sample.
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b.0 * x + self.z.0;
        self.z.0 = self.b.1 * x - self.a.0 * y + self.z.1;
        self.z.1 = self.b.2 * x - self.a.1 * y;

        y
    }
}

/// The signal `S` through a band-pass [`Biquad`]; see [`Biquad::new`] for `fc` and `q`.
pub struct Bp<S> {
    input: S,
    filter: Biquad,
}

impl<S: Signal> Bp<S> {
    pub fn new(input: S, fc: Freq, q: f32, sr: SampleRate) -> Self {
        Self {
            input,
            filter: Biquad::new(fc, q, sr),
        }
    }
}

impl<S: Signal> Signal for Bp<S> {
    fn next(&mut self) -> f32 {
        self.filter.process(self.input.next())
    }

    fn is_done(&self) -> bool {
        self.input.is_done()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 48_000.0;

    /// The peak the filter gives a sine of `f` Hz once it has settled (after 0.1 s).
    fn gain(fc: f32, q: f32, f: f32) -> f32 {
        let mut filter = Biquad::new(fc, q, SR);
        let settle = (SR * 0.1) as usize;
        let mut peak = 0.0f32;
        for n in 0..2 * settle {
            let x = (2.0 * PI * f * n as f32 / SR).sin();
            let y = filter.process(x);
            if n >= settle {
                peak = peak.max(y.abs());
            }
        }
        peak
    }

    fn assert_near(got: f32, want: f32) {
        assert!((got - want).abs() <= want * 0.02, "got {got}, want {want}");
    }

    #[test]
    fn passes_the_centre_unchanged() {
        assert_near(gain(2200.0, 1.0, 2200.0), 1.0);
    }

    #[test]
    fn cuts_two_octaves_below() {
        assert_near(gain(2200.0, 1.0, 550.0), 0.256);
    }

    #[test]
    fn cuts_two_octaves_above() {
        assert_near(gain(2200.0, 1.0, 8800.0), 0.229);
    }

    #[test]
    fn a_higher_q_is_narrower() {
        assert!(gain(2200.0, 4.0, 1100.0) < gain(2200.0, 1.0, 1100.0));
    }
}
