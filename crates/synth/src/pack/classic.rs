use crate::{
    pack::track,
    primitives::SampleRate,
    rand::Rand,
    voices::{AnyVoice, Knobs, drums::*},
};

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
        track::LT => trigger_lt(velocity, knobs, sr),
        track::HT => trigger_ht(velocity, knobs, sr),
        track::CP => trigger_cp(velocity, rand, knobs, sr),
        track::RS => trigger_rs(velocity, rand, knobs, sr),
        track::CH => trigger_ch(velocity, rand, knobs, sr),
        track::OH => trigger_oh(velocity, rand, knobs, sr),
        _ => return None,
    })
}

fn trigger_bd(velocity: u8, knobs: Knobs, sr: SampleRate) -> AnyVoice {
    AnyVoice::Kick(Kick::new(velocity, knobs, sr))
}

fn trigger_sd(velocity: u8, rand: &mut Rand, knobs: Knobs, sr: SampleRate) -> AnyVoice {
    AnyVoice::Snare(Snare::new(velocity, knobs, rand, sr))
}

fn trigger_lt(velocity: u8, knobs: Knobs, sr: SampleRate) -> AnyVoice {
    AnyVoice::Tom(Drum::new_tom_mid(velocity, knobs, sr))
}

fn trigger_ht(velocity: u8, knobs: Knobs, sr: SampleRate) -> AnyVoice {
    AnyVoice::Tom(Drum::new_tom_hi(velocity, knobs, sr))
}

fn trigger_cp(velocity: u8, rand: &mut Rand, knobs: Knobs, sr: SampleRate) -> AnyVoice {
    AnyVoice::Clap(Clap::new(velocity, knobs, rand, sr))
}

fn trigger_rs(velocity: u8, rand: &mut Rand, knobs: Knobs, sr: SampleRate) -> AnyVoice {
    AnyVoice::SnareRimshot(SnareRimshot::new(velocity, knobs, rand, sr))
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
