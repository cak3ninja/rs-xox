mod playback;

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

    pub fn play(&mut self, beat: Beat) -> anyhow::Result<()> {
        let active = Arc::new(AtomicU32::new(0));
        let mut playback = Playback::new(
            beat,
            self.config.sample_rate,
            self.config.channels,
            &mut self.rand,
            active.clone(),
        );

        let stream = self.device.clone().build_output_stream(
            self.config,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| playback.process(data),
            |err| eprintln!("stream error: {err}"),
            None,
        )?;

        Self::render_visual(active);

        stream.play()?;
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

pub struct Beat {
    pub bpm: u16,
    pub kick: Vec<u8>,
    pub snare: Vec<u8>,
    pub hh: Vec<u8>,
    pub tom: Vec<u8>,
    pub crash: Vec<u8>,
}

impl Beat {
    pub fn steps_in_bar(&self) -> usize {
        self.kick.len()
    }
}
