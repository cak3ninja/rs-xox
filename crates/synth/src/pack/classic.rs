use crate::{
    pack::track,
    primitives::{Freq, SampleRate},
    rand::Rand,
    voices::{AnyVoice, Knobs, drums::*},
};

/// Semitones in an octave.
const SEMITONES_PER_OCTAVE: f32 = 12.0;

/// The pitch of each voice that has one: where its sweep starts and settles, in Hz, with TONE
/// at its middle, and how many semitones TONE takes it either way. The settling frequency is
/// what the ear hears as the drum's note. RS has no sweep: it keeps its lower partial in both.
mod pitches {
    use crate::primitives::Freq;

    pub struct Pitch {
        pub sweep: (Freq, Freq),
        /// Tone range in semitones
        pub range: f32,
    }

    // Below 30 Hz a phone plays nothing, so the kick goes down a fifth and up as far.
    pub const BD: Pitch = Pitch {
        sweep: (150.0, 45.0),
        range: 7.0,
    };
    pub const SD: Pitch = Pitch {
        sweep: (185.0, 150.0),
        range: 5.0,
    };
    // The toms settle 7 semitones apart: 3 either way keeps the low one under the high one.
    #[allow(dead_code)]
    pub const LT: Pitch = Pitch {
        sweep: (120.0, 80.0),
        range: 3.0,
    };
    pub const MT: Pitch = Pitch {
        sweep: (180.0, 120.0),
        range: 3.0,
    };
    pub const HT: Pitch = Pitch {
        sweep: (260.0, 180.0),
        range: 3.0,
    };
    pub const RS: Pitch = Pitch {
        sweep: (455.0, 455.0),
        range: 5.0,
    };

    /// The rimshot's upper partial, in Hz with TONE at its middle; it moves with the lower one.
    pub const RS_UPPER: Freq = 1667.0;
}

/// How much TONE at `tone` (0..1) scales the frequencies of the voice on `track`: 1 at the
/// middle, the voice's semitones down at 0 and up at 1. None for a voice without a pitch.
fn tone_scale(track: usize, tone: f32) -> Option<f32> {
    pitch(track).map(|p| {
        let from_middle = 2.0 * tone.clamp(0.0, 1.0) - 1.0; // -1 at the left end, 0 in the middle, +1 at the right end
        2f32.powf(p.range * from_middle / SEMITONES_PER_OCTAVE)
    })
}

fn pitch(track: usize) -> Option<&'static pitches::Pitch> {
    Some(match track {
        track::BD => &pitches::BD,
        track::SD => &pitches::SD,
        track::MT => &pitches::MT,
        track::HT => &pitches::HT,
        track::RS => &pitches::RS,
        _ => return None,
    })
}

/// The pitch sweep of the voice on `track` with the TONE knob at `tone` (0..1), in Hz: where it
/// starts and where it settles. The voices are built from it, so it is the pitch they
/// play; None for a voice without a pitch (CP, CH, OH).
// TODO: test it: every pitched voice gives its middle sweep at TONE 0.5, the pitch
// rises with TONE, the noisy voices give None, and the rendered tail sits at `.1`.
pub fn sweep_hz(track: usize, tone: f32) -> Option<(Freq, Freq)> {
    let sweep = pitch(track)?.sweep;
    let scale = tone_scale(track, tone)?;
    Some((sweep.0 * scale, sweep.1 * scale))
}

pub fn voice(
    track: usize,
    velocity: u8,
    knobs: Knobs,
    rand: &mut Rand,
    sr: SampleRate,
) -> Option<AnyVoice> {
    Some(match track {
        track::BD => trigger_bd(velocity, knobs, sr),
        track::SD => trigger_sd(velocity, rand, knobs, sr),
        track::MT => trigger_mt(velocity, knobs, sr),
        track::HT => trigger_ht(velocity, knobs, sr),
        track::CP => trigger_cp(velocity, rand, knobs, sr),
        track::RS => trigger_rs(velocity, rand, knobs, sr),
        track::CH => trigger_ch(velocity, rand, knobs, sr),
        track::OH => trigger_oh(velocity, rand, knobs, sr),
        _ => return None,
    })
}

fn trigger_bd(velocity: u8, knobs: Knobs, sr: SampleRate) -> AnyVoice {
    let sweep = sweep_hz(track::BD, knobs.tone).unwrap_or_default();
    AnyVoice::Kick(Kick::new(sweep, velocity, knobs, sr))
}

fn trigger_sd(velocity: u8, rand: &mut Rand, knobs: Knobs, sr: SampleRate) -> AnyVoice {
    let sweep = sweep_hz(track::SD, knobs.tone).unwrap_or_default();
    AnyVoice::Snare(Snare::new(sweep, velocity, knobs, rand, sr))
}

fn trigger_mt(velocity: u8, knobs: Knobs, sr: SampleRate) -> AnyVoice {
    let sweep = sweep_hz(track::MT, knobs.tone).unwrap_or_default();
    AnyVoice::Tom(Drum::new_tom_mid(sweep, velocity, knobs, sr))
}

fn trigger_ht(velocity: u8, knobs: Knobs, sr: SampleRate) -> AnyVoice {
    let sweep = sweep_hz(track::HT, knobs.tone).unwrap_or_default();
    AnyVoice::Tom(Drum::new_tom_hi(sweep, velocity, knobs, sr))
}

fn trigger_cp(velocity: u8, rand: &mut Rand, knobs: Knobs, sr: SampleRate) -> AnyVoice {
    AnyVoice::Clap(Clap::new(velocity, knobs, rand, sr))
}

fn trigger_rs(velocity: u8, rand: &mut Rand, knobs: Knobs, sr: SampleRate) -> AnyVoice {
    let lower = sweep_hz(track::RS, knobs.tone).unwrap_or_default().1;
    let upper = pitches::RS_UPPER * tone_scale(track::RS, knobs.tone).unwrap_or(1.0);
    AnyVoice::SnareRimshot(SnareRimshot::new((lower, upper), velocity, knobs, rand, sr))
}

fn trigger_ch(velocity: u8, rand: &mut Rand, knobs: Knobs, sr: SampleRate) -> AnyVoice {
    AnyVoice::HiHat(HiHat::new(velocity, knobs, false, rand, sr))
}

fn trigger_oh(velocity: u8, rand: &mut Rand, knobs: Knobs, sr: SampleRate) -> AnyVoice {
    AnyVoice::HiHat(HiHat::new(velocity, knobs, true, rand, sr))
}

#[allow(dead_code)]
fn trigger_cr(velocity: u8, rand: &mut Rand, sr: SampleRate) -> AnyVoice {
    AnyVoice::Crash(Crash::new(velocity, rand, sr))
}

#[allow(dead_code)]
fn trigger_rd(velocity: u8, rand: &mut Rand, sr: SampleRate) -> AnyVoice {
    AnyVoice::Ride(Ride::new(velocity, rand, sr))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_low_tom_stays_under_the_high_one() {
        let low_at_top = sweep_hz(track::MT, 1.0).unwrap().1;
        let high_at_bottom = sweep_hz(track::HT, 0.0).unwrap().1;
        assert!(
            low_at_top < high_at_bottom,
            "{low_at_top} >= {high_at_bottom}"
        );
    }

    #[test]
    fn tone_takes_a_voice_its_semitones_either_way() {
        let semitones = |hz: f32, middle: f32| 12.0 * (hz / middle).log2();
        let middle = sweep_hz(track::BD, 0.5).unwrap().1;
        assert!((middle - 45.0).abs() < 1e-3);
        assert!((semitones(sweep_hz(track::BD, 1.0).unwrap().1, middle) - 7.0).abs() < 1e-3);
        assert!((semitones(sweep_hz(track::BD, 0.0).unwrap().1, middle) + 7.0).abs() < 1e-3);
    }
}
