mod filters;
mod oscillators;
mod rand;
mod voices;

use ::rand::random;
use cpal::{
    Device, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

use crate::{
    rand::Rand,
    voices::{
        AnyVoice,
        drums::{Crash, Drum, HiHat, Snare, SnareRimshot},
    },
};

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

fn play(bpm: f32, beat: Beat) -> anyhow::Result<()> {
    let (device, config) = init_device()?;

    let channels = config.channels as usize;
    let sample_rate = config.sample_rate as f32;

    let steps_in_bar = beat.kick.len();

    let sample_per_bar = (60.0 * 4.0 / bpm * sample_rate) as u64;
    let sample_per_step = sample_per_bar / steps_in_bar as u64;

    let mut voices: Vec<AnyVoice> = Vec::with_capacity(2);

    let mut clock: u64 = 0;
    let mut cur_step = 0;

    let mut rand = Rand::new(random::<u32>() | 1);

    let stream = device.build_output_stream(
        config,
        move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
            for frame in data.chunks_mut(channels) {
                if clock % sample_per_step == 0 {
                    if let Some(v) = beat.kick.get(cur_step)
                        && *v != 0
                    {
                        let drum = match *v {
                            1 => Drum::new_kick(sample_rate),
                            2 => Drum::new_tom_hi(sample_rate),
                            3 => Drum::new_tom_mid(sample_rate),
                            _ => Drum::new_tom_low(sample_rate),
                        };
                        voices.push(AnyVoice::Drum(drum));
                    }

                    if let Some(v) = beat.snare.get(cur_step)
                        && *v != 0
                    {
                        let voice = if *v == 1 {
                            AnyVoice::Snare(Snare::new(&mut rand, sample_rate))
                        } else {
                            AnyVoice::SnareRimshot(SnareRimshot::new(&mut rand, sample_rate))
                        };
                        voices.push(voice);
                    }

                    if let Some(v) = beat.hh.get(cur_step)
                        && *v != 0
                    {
                        let is_open = *v == 2;
                        voices.push(AnyVoice::HiHat(HiHat::new(is_open, &mut rand, sample_rate)));
                    }

                    if let Some(v) = beat.crash.get(cur_step)
                        && *v == 1
                    {
                        voices.push(AnyVoice::Crash(Crash::new(&mut rand, sample_rate)));
                    }

                    cur_step = (cur_step + 1) % steps_in_bar;
                }
                clock += 1;

                let mut mix = 0.0;

                voices.retain_mut(|v| {
                    let val = v.next_step();
                    match val {
                        Some(val) => {
                            mix += val;
                            true
                        }
                        None => false,
                    }
                });

                for out in frame.iter_mut() {
                    *out = mix;
                }
            }
        },
        |err| eprintln!("stream error: {err}"),
        None,
    )?;

    stream.play()?;
    std::io::stdin().read_line(&mut String::new())?;

    Ok(())
}

struct Beat {
    kick: Vec<u8>,
    snare: Vec<u8>,
    hh: Vec<u8>,
    crash: Vec<u8>,
}

fn main() {
    println!("Let's dance! 🪩");

    let beat = Beat {
        kick: vec![1, 0, 0, 0, 0, 1, 0, 0, 1, 2, 2, 2, 3, 3, 4, 4],
        snare: vec![0, 0, 0, 0, 1, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0],
        hh: vec![0, 1, 1, 1, 2, 0, 1, 0, 1, 0, 1, 0, 1, 1, 2, 0],
        crash: vec![1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0],
    };

    let _ = play(100.0, beat);
}
