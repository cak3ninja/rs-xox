use crate::{
    primitives::Signal,
    voices::drums::{Clap, Crash, Drum, HiHat, Kick, Ride, Snare, SnareRimshot},
};

pub mod drums;

pub trait Voice: Send {
    fn next_step(&mut self) -> Option<f32>;
}

pub struct SignalVoice<S>(S);

impl<S: Signal + Send> Voice for SignalVoice<S> {
    fn next_step(&mut self) -> Option<f32> {
        if self.0.is_done() {
            None
        } else {
            Some(self.0.next())
        }
    }
}

#[derive(Clone, Copy)]
pub enum Kind {
    Kick,
    Snare,
    Rim,
    Tom,
    HiHat,
    Crash,
    Ride,
    Clap,
}

impl Kind {
    pub const ALL: [Kind; 8] = [
        Kind::Kick,
        Kind::Snare,
        Kind::Rim,
        Kind::Tom,
        Kind::HiHat,
        Kind::Crash,
        Kind::Ride,
        Kind::Clap,
    ];

    pub fn bit(self) -> u32 {
        1 << self as u32
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Kick => "kick",
            Kind::Snare => "snare",
            Kind::Rim => "rim",
            Kind::Tom => "tom",
            Kind::HiHat => "hihat",
            Kind::Crash => "crash",
            Kind::Ride => "ride",
            Kind::Clap => "clap",
        }
    }
}

pub enum AnyVoice {
    Kick(Kick),
    Tom(Drum),
    Snare(Snare),
    SnareRimshot(SnareRimshot),
    HiHat(HiHat),
    Crash(Crash),
    Ride(Ride),
    Clap(Clap),
}

impl AnyVoice {
    pub fn next_step(&mut self) -> Option<f32> {
        match self {
            Self::Kick(kick) => kick.next_step(),
            Self::Tom(kick) => kick.next_step(),
            Self::Snare(snare) => snare.next_step(),
            Self::SnareRimshot(snare) => snare.next_step(),
            Self::HiHat(hh) => hh.next_step(),
            Self::Crash(crash) => crash.next_step(),
            Self::Ride(ride) => ride.next_step(),
            Self::Clap(clap) => clap.next_step(),
        }
    }

    pub fn kind(&self) -> Kind {
        match self {
            AnyVoice::Kick(_) => Kind::Kick,
            AnyVoice::Tom(_) => Kind::Tom,
            AnyVoice::Snare(_) => Kind::Snare,
            AnyVoice::SnareRimshot(_) => Kind::Rim,
            AnyVoice::HiHat(_) => Kind::HiHat,
            AnyVoice::Crash(_) => Kind::Crash,
            AnyVoice::Ride(_) => Kind::Ride,
            AnyVoice::Clap(_) => Kind::Clap,
        }
    }
}
