mod engine;
mod filters;
mod oscillators;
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

    let beat = Beat {
        bpm: 120,
        kick: vec![1, 0, 0, 0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0],
        snare: vec![0, 0, 0, 0, 1, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0],
        hh: vec![0, 1, 1, 1, 2, 0, 1, 0, 1, 0, 1, 0, 1, 1, 2, 0],
        tom: vec![0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 2, 2, 3, 3],
        crash: vec![1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0],
    };

    let (device, config) = init_device().expect("failed to init device");
    let mut engine = Engine::new(device, config);
    let _ = engine.play(beat);

    Ok(())
}
