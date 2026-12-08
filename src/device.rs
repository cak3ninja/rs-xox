use cpal::{
    Device, StreamConfig,
    traits::{DeviceTrait, HostTrait},
};

pub fn init_device() -> anyhow::Result<(Device, StreamConfig)> {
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
