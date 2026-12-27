use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

use player::{
    output::{Output, OutputError},
    playback::Playback,
    shared::Shared,
};
use synth::rand::Rand;

static SAMPLE_RATE: AtomicU32 = AtomicU32::new(0);
static SEED: AtomicU32 = AtomicU32::new(0);

pub fn configure(sample_rate: u32, seed: u32) {
    SAMPLE_RATE.store(sample_rate, Ordering::Relaxed);
    SEED.store(seed, Ordering::Relaxed);
}

pub struct WebOutput {
    playback: Playback,
    is_playing: bool,
}

impl Output for WebOutput {
    type Error = &'static str;

    fn new(shared: std::sync::Arc<Shared>, _report: fn(OutputError)) -> Result<Self, Self::Error> {
        let sample_rate = SAMPLE_RATE.load(Ordering::Relaxed);
        if sample_rate == 0 {
            return Err("rsxox_web_configure was not called");
        }

        let seed = SEED.load(Ordering::Relaxed);

        let playback = Playback::new(
            shared,
            sample_rate,
            1,
            &mut Rand::new(seed),
            Arc::new(AtomicU32::new(0)),
        );

        Ok(WebOutput {
            playback,
            is_playing: false,
        })
    }

    fn resume(&mut self, _republish: &mut dyn FnMut()) {
        self.is_playing = true;
    }

    fn pause(&mut self) {
        self.is_playing = false;
    }

    fn seed() -> u32 {
        SEED.load(Ordering::Relaxed) ^ 0x9E37_79B9
    }
}

impl WebOutput {
    pub fn render(&mut self, out: &mut [f32]) {
        if self.is_playing {
            self.playback.process(out, 0.0);
        } else {
            out.fill(0.0);
        }
    }
}
