pub mod chain;
mod playback;
pub mod render;
pub mod shared;

use std::fmt::Write as _;

use std::sync::atomic::Ordering;
use std::{
    io::Write as _,
    sync::{Arc, atomic::AtomicU32},
    time::Duration,
};

use cpal::traits::StreamTrait;
use cpal::{Device, StreamConfig, traits::DeviceTrait};
use rand::random;

use crate::engine::playback::Playback;
use crate::engine::shared::Shared;
use crate::ffi::{ErrorKind, push_error};
use crate::voices::Kind;

use crate::rand::Rand;

pub struct Engine {
    device: Device,
    config: StreamConfig,
    rand: Rand,
}

impl Engine {
    pub fn new(device: Device, config: StreamConfig) -> Self {
        Self {
            device,
            config,
            rand: Rand::new(random::<u32>() | 1),
        }
    }

    pub fn build(&mut self, shared: Arc<Shared>) -> anyhow::Result<(cpal::Stream, Arc<AtomicU32>)> {
        let failed = shared.clone();

        let active = Arc::new(AtomicU32::new(0));
        let mut playback = Playback::new(
            shared,
            self.config.sample_rate,
            self.config.channels,
            &mut self.rand,
            active.clone(),
        );

        let stream = self.device.clone().build_output_stream(
            self.config,
            move |data: &mut [f32], info: &cpal::OutputCallbackInfo| {
                let ts = info.timestamp();
                let latency = ts.playback.duration_since(ts.callback).as_secs_f32();
                playback.process(data, latency)
            },
            move |err| match err.kind() {
                cpal::ErrorKind::RealtimeDenied => {
                    push_error(ErrorKind::LowLatencyDenied, err.to_string())
                }
                cpal::ErrorKind::Xrun => {}
                _ => {
                    push_error(ErrorKind::Stream, format!("stream error: {err}"));
                    failed.stream_failed.store(true, Ordering::Release);
                }
            },
            None,
        )?;

        Ok((stream, active))
    }

    pub fn start(&mut self, shared: Arc<Shared>) -> anyhow::Result<(cpal::Stream, Arc<AtomicU32>)> {
        let (stream, active) = self.build(shared)?;
        stream.play()?;

        Ok((stream, active))
    }

    pub fn play(&mut self, shared: Arc<Shared>) -> anyhow::Result<()> {
        let (_stream, active) = self.start(shared)?;
        Self::render_visual(active);
        std::io::stdin().read_line(&mut String::new())?;

        Ok(())
    }

    fn render_visual(active: Arc<AtomicU32>) {
        std::thread::spawn(move || {
            loop {
                let mask = active.load(Ordering::Relaxed);
                let mut line = String::new();
                for k in Kind::ALL.into_iter() {
                    let padded = format!("{:<7}", k.name());
                    if mask & k.bit() != 0 {
                        write!(line, "\x1b[1;32m{padded}\x1b[0m").unwrap();
                    } else {
                        write!(line, "\x1b[2m{padded}\x1b[0m").unwrap();
                    }
                }

                print!("\r{line}\x1b[K");
                std::io::stdout().flush().ok();
                std::thread::sleep(Duration::from_millis(33));
            }
        });
    }
}

const NUM_TRACKS: usize = 8;
pub const TRACK_BD: usize = 0;
pub const TRACK_SD: usize = 1;
pub const TRACK_LT: usize = 2;
pub const TRACK_HT: usize = 3;
pub const TRACK_CP: usize = 4;
pub const TRACK_RS: usize = 5;
pub const TRACK_CH: usize = 6;
pub const TRACK_OH: usize = 7;

pub struct Beat<const S: usize> {
    pub bpm: u16,
    pub patterns: [[u8; S]; NUM_TRACKS],
}

impl<const S: usize> Beat<S> {
    pub fn steps_in_bar(&self) -> usize {
        S
    }
}
