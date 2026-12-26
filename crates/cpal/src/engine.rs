use std::fmt::Write as _;

use std::sync::atomic::Ordering;
use std::{
    io::Write as _,
    sync::{Arc, atomic::AtomicU32},
    time::Duration,
};

use cpal::traits::StreamTrait;
use cpal::{Device, StreamConfig, traits::DeviceTrait};
use player::playback::Playback;
use player::shared::Shared;
use rand::random;

use synth::voices::Kind;

use synth::rand::Rand;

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

    pub fn build(
        &mut self,
        shared: Arc<Shared>,
        on_error: impl FnMut(cpal::Error) + Send + 'static,
    ) -> anyhow::Result<(cpal::Stream, Arc<AtomicU32>)> {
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
            on_error,
            None,
        )?;

        Ok((stream, active))
    }

    pub fn start(
        &mut self,
        shared: Arc<Shared>,
        on_error: impl FnMut(cpal::Error) + Send + 'static,
    ) -> anyhow::Result<(cpal::Stream, Arc<AtomicU32>)> {
        let (stream, active) = self.build(shared, on_error)?;
        stream.play()?;

        Ok((stream, active))
    }

    pub fn play(
        &mut self,
        shared: Arc<Shared>,
        on_error: impl FnMut(cpal::Error) + Send + 'static,
    ) -> anyhow::Result<()> {
        let (_stream, active) = self.start(shared, on_error)?;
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
