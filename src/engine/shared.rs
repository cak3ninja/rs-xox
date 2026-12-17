use std::{
    array,
    sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU16, AtomicU32, Ordering},
};

pub const VOICES: usize = 8;
pub const STEPS: usize = 16;
pub const KNOBS: usize = 3;

pub struct Shared {
    pub bpm: AtomicU16,
    pub pattern: [[AtomicU8; STEPS]; VOICES],
    pub current_step: AtomicI32,

    pub stream_failed: AtomicBool,
    pub knobs: [[Knob; KNOBS]; VOICES],

    pub pending: [AtomicU8; VOICES],

    pub running: AtomicBool,
    pub live: AtomicBool,
    pub metronome: AtomicBool,
    pub recording: AtomicBool,
    pub recorded: [AtomicU16; VOICES],

    pub restart: AtomicBool,
    pub flush: AtomicBool,

    pub solo: AtomicU16,
    pub mute: AtomicU16,
}

impl Shared {
    pub fn new() -> Self {
        Self::new_with_pattern(std::array::from_fn(|_| {
            std::array::from_fn(|_| AtomicU8::new(0))
        }))
    }

    pub fn new_with_pattern(pattern: [[AtomicU8; STEPS]; VOICES]) -> Self {
        Self {
            bpm: AtomicU16::new(120),
            pattern,
            current_step: AtomicI32::new(-1),
            restart: AtomicBool::new(false),
            stream_failed: AtomicBool::new(false),
            knobs: std::array::from_fn(|_| std::array::from_fn(|_| Knob::new(0.5))),
            pending: array::from_fn(|_| AtomicU8::new(0)),
            running: AtomicBool::new(false),
            live: AtomicBool::new(false),
            flush: AtomicBool::new(false),
            metronome: AtomicBool::new(false),
            recording: AtomicBool::new(false),
            recorded: array::from_fn(|_| AtomicU16::new(0)),
            solo: AtomicU16::new(0),
            mute: AtomicU16::new(0),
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
