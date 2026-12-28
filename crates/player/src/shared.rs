use std::{
    array,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU8, AtomicU16, AtomicU32, AtomicU64, Ordering},
    },
};

use synth::pack::TRACKS;

use crate::{
    KNOBS,
    chain::{Exchange, NO_ROW},
};

pub struct Shared {
    pub bpm: AtomicU16,

    pub knobs: [[Knob; KNOBS]; TRACKS],

    pub pending: [AtomicU8; TRACKS],

    pub running: AtomicBool,
    pub live: AtomicBool,
    pub metronome: AtomicBool,
    pub recording: AtomicBool,

    pub restart: AtomicBool,
    /// The row the next restart starts from; NO_ROW: the first row.
    pub start_row: AtomicU32,
    pub flush: AtomicBool,

    pub solo: AtomicU16,
    pub mute: AtomicU16,

    /// New chains for the audio thread, old ones back (see engine::chain).
    pub exchange: Mutex<Exchange>,
    /// Packed playhead, 0 while stopped (see chain::pack_position).
    pub position: AtomicU64,

    /// Shuffle in percent, 50..=75 (see swing.rs); 50 plays straight.
    pub swing: AtomicU8,
}

impl Shared {
    pub fn new() -> Self {
        Self {
            bpm: AtomicU16::new(120),
            restart: AtomicBool::new(false),
            start_row: AtomicU32::new(NO_ROW),
            knobs: std::array::from_fn(|_| std::array::from_fn(|_| Knob::new(0.5))),
            pending: array::from_fn(|_| AtomicU8::new(0)),
            running: AtomicBool::new(false),
            live: AtomicBool::new(false),
            flush: AtomicBool::new(false),
            metronome: AtomicBool::new(false),
            recording: AtomicBool::new(false),
            solo: AtomicU16::new(0),
            mute: AtomicU16::new(0),
            exchange: Mutex::new(Exchange::default()),
            position: AtomicU64::new(0),
            swing: AtomicU8::new(50),
        }
    }

    pub fn snapshot(&self) -> Self {
        Self {
            bpm: AtomicU16::new(self.bpm.load(Ordering::Relaxed)),
            swing: AtomicU8::new(self.swing.load(Ordering::Relaxed)),
            knobs: self
                .knobs
                .each_ref()
                .map(|t| t.each_ref().map(|k| Knob::new(k.get()))),
            solo: AtomicU16::new(self.solo.load(Ordering::Relaxed)),
            mute: AtomicU16::new(self.mute.load(Ordering::Relaxed)),
            ..Self::new()
        }
    }
}

pub struct Knob(AtomicU32);

impl Knob {
    pub fn new(v: f32) -> Self {
        Self(AtomicU32::new(v.to_bits()))
    }

    pub fn set(&self, v: f32) {
        self.0.store(v.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }
}
