use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU16};

pub const VOICES: usize = 8;
pub const STEPS: usize = 16;

pub struct Shared {
    pub bpm: AtomicU16,
    pub pattern: [[AtomicU8; STEPS]; VOICES],
    pub current_step: AtomicI32,
    pub restart: AtomicBool,
    pub stream_failed: AtomicBool,
}

impl Shared {
    pub fn new() -> Self {
        Self {
            bpm: AtomicU16::new(120),
            pattern: std::array::from_fn(|_| std::array::from_fn(|_| AtomicU8::new(0))),
            current_step: AtomicI32::new(-1),
            restart: AtomicBool::new(false),
            stream_failed: AtomicBool::new(false),
        }
    }
}
