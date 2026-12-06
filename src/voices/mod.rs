use crate::voices::drums::{Drum, HiHat, Snare, SnareRimshot};

pub mod drums;

pub trait Voice: Send {
    fn next_step(&mut self) -> Option<f32>;
}

pub enum AnyVoice {
    Drum(Drum),
    Snare(Snare),
    SnareRimshot(SnareRimshot),
    HiHat(HiHat),
}

impl AnyVoice {
    pub fn next_step(&mut self) -> Option<f32> {
        match self {
            Self::Drum(kick) => kick.next_step(),
            Self::Snare(snare) => snare.next_step(),
            Self::SnareRimshot(snare) => snare.next_step(),
            Self::HiHat(hh) => hh.next_step(),
        }
    }
}
