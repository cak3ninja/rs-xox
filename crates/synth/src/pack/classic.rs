use crate::{
    pack::track,
    primitives::{Freq, SampleRate},
    rand::Rand,
    voices::{AnyVoice, Knobs, drums::*},
};

/// Where each voice's pitch sweep starts and settles, in Hz, with TONE at its middle.
/// The second value is what the ear hears as the drum's note; RS has no sweep and
/// keeps its lower partial in both.
mod sweeps {
    use crate::primitives::Freq;

    pub const BD: (Freq, Freq) = (150.0, 45.0);
    pub const SD: (Freq, Freq) = (185.0, 150.0);
    #[allow(dead_code)]
    pub const LT: (Freq, Freq) = (120.0, 80.0);
    pub const MT: (Freq, Freq) = (180.0, 120.0);
    pub const HT: (Freq, Freq) = (260.0, 180.0);
    pub const RS: (Freq, Freq) = (455.0, 455.0);
}

/// The pitch sweep of the voice on `track` with the TONE knob at `tone` (0..1), in Hz: where it
/// starts and where it settles. The voices are built from it, so it is the pitch they
/// play; None for a voice without a pitch (CP, CH, OH).
// TODO: test it: every pitched voice gives its middle sweep at TONE 0.5, the pitch
// rises with TONE, the noisy voices give None, and the rendered tail sits at `.1`.
pub fn sweep_hz(track: usize, tone: f32) -> Option<(Freq, Freq)> {
    let sweep = match track {
        track::BD => sweeps::BD,
        track::SD => sweeps::SD,
        track::MT => sweeps::MT,
        track::HT => sweeps::HT,
        track::RS => sweeps::RS,
        _ => return None,
    };
    let scale = Knobs::scale(tone);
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
    let tone_hz = sweep_hz(track::RS, knobs.tone).unwrap_or_default().1;
    AnyVoice::SnareRimshot(SnareRimshot::new(tone_hz, velocity, knobs, rand, sr))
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
