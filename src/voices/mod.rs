use crate::{
    engine::shared::Knob,
    primitives::Signal,
    voices::{
        drums::{Clap, Crash, Drum, HiHat, Kick, Ride, Snare, SnareRimshot},
        metronome::Metronome,
    },
};

pub mod drums;
pub mod metronome;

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
    Metronome,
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
            Kind::Metronome => "metronome",
        }
    }
}

#[allow(dead_code)]
pub enum AnyVoice {
    Kick(Kick),
    Tom(Drum),
    Snare(Snare),
    SnareRimshot(SnareRimshot),
    HiHat(HiHat),
    Crash(Crash),
    Ride(Ride),
    Clap(Clap),
    Metronome(Metronome),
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
            Self::Metronome(metronome) => metronome.next_step(),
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
            AnyVoice::Metronome(_) => Kind::Metronome,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Knobs {
    pub level: f32,
    pub tone: f32,
    pub shape: f32,
}

impl Knobs {
    pub fn new(level: f32, tone: f32, shape: f32) -> Self {
        Self { level, tone, shape }
    }

    pub fn scale(v: f32) -> f32 {
        Self::scale_by(v, 2.0)
    }

    pub fn scale_by(v: f32, range: f32) -> f32 {
        range.powf((v - 0.5) * 2.0)
    }

    pub fn level(v: f32) -> f32 {
        (v / 0.8).powi(2)
    }
}

impl From<&[Knob; 3]> for Knobs {
    fn from(value: &[Knob; 3]) -> Self {
        Self::new(value[0].get(), value[1].get(), value[2].get())
    }
}
