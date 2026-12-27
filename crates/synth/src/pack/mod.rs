pub mod classic;

use crate::{
    primitives::SampleRate,
    rand::Rand,
    voices::{AnyVoice, Knobs},
};

pub const TRACKS: usize = 8;

pub mod track {
    pub const BD: usize = 0;
    pub const SD: usize = 1;
    pub const MT: usize = 2;
    pub const HT: usize = 3;
    pub const CP: usize = 4;
    pub const RS: usize = 5;
    pub const CH: usize = 6;
    pub const OH: usize = 7;
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pack {
    Classic,
    HipHop,
}

impl Pack {
    pub fn voice(
        self,
        track: usize,
        velocity: u8,
        knobs: Knobs,
        rand: &mut Rand,
        sr: SampleRate,
    ) -> Option<AnyVoice> {
        if velocity == 0 {
            return None;
        }

        match self {
            Pack::Classic => classic::voice(track, velocity, knobs, rand, sr),
            Pack::HipHop => None,
        }
    }
}
