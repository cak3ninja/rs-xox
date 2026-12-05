use crate::voices::drums::{HiHat, Kick, Snare};

pub mod drums;

pub trait Voice: Send {
    fn next_step(&mut self) -> Option<f32>;
}

pub enum AnyVoice {
    Kick(Kick),
    Snare(Snare),
    HiHat(HiHat),
}

impl AnyVoice {
    pub fn next_step(&mut self) -> Option<f32> {
        match self {
            Self::Kick(kick) => kick.next_step(),
            Self::Snare(snare) => snare.next_step(),
            Self::HiHat(hh) => hh.next_step(),
        }
    }
}
