mod engine;
mod filters;
mod oscillators;
mod primitives;
mod rand;
mod voices;

use cpal::{
    Device, StreamConfig,
    traits::{DeviceTrait, HostTrait},
};

use crate::engine::{Beat, Engine};

fn init_device() -> anyhow::Result<(Device, StreamConfig)> {
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or_else(|| anyhow::anyhow!("no output device"))?;

    let supported = device.default_output_config()?;
    anyhow::ensure!(
        supported.sample_format() == cpal::SampleFormat::F32,
        "device requires {:?}, not f32",
        supported.sample_format()
    );
    let config = supported.into();

    Ok((device, config))
}

fn main() -> anyhow::Result<()> {
    println!("Let's dance! 🪩");

    let beat: Beat<16> = Beat {
        bpm: 120,
        patterns: [
            // [1, 1, 0, 1, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0], // kick
            // [0, 0, 0, 0, 1, 0, 2, 0, 0, 0, 0, 1, 1, 0, 0, 2], // snare
            // [0, 1, 1, 1, 2, 0, 1, 0, 1, 0, 1, 0, 1, 1, 0, 0], // hihat
            // [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0], // tom
            // [1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0], // crash
            [1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 1, 0],
            [0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0],
            [0, 0, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            [0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, 0, 0, 0],
            [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            [1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0], // ride
        ],
    };

    let (device, config) = init_device().expect("failed to init device");
    let mut engine = Engine::new(device, config);
    let _ = engine.play(beat);

    Ok(())
}
