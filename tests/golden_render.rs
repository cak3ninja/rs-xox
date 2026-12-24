use std::{
    env,
    fs::{self, File, create_dir_all},
    io::{self, BufWriter, Write},
    path::Path,
    sync::atomic::Ordering,
};

use rs_synth::engine::{
    chain::Library,
    render::Render,
    shared::{STEPS, Shared, VOICES},
};

const SR: u32 = 48_000;
const SEED: u32 = 0x5EED_0001;
const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/golden_render.f32"
);

#[test]
fn golden() -> io::Result<()> {
    let beat = render();

    let generate = env::var("GOLDEN_BLESS").is_ok_and(|v| v == "1");
    let golden_path = Path::new(FIXTURE);

    if generate {
        if let Some(parent) = golden_path.parent() {
            create_dir_all(parent)?;
        }

        save(&beat, golden_path)?;
    } else {
        let golden = load(golden_path)?;

        assert_eq!(golden.len(), beat.len(), "length changed");
        if let Some(i) = beat
            .iter()
            .zip(&golden)
            .position(|(a, b)| a.to_bits() != b.to_bits())
        {
            let max = beat
                .iter()
                .zip(&golden)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f32::max);

            panic!(
                "first difference at sample {i} ({:.3} s), max diff {max:e}",
                i as f32 / SR as f32
            );
        }
    }

    Ok(())
}

fn render() -> Vec<f32> {
    let shared = Shared::new();
    shared.bpm.store(60, Ordering::Relaxed);
    shared.metronome.store(true, Ordering::Relaxed);
    for (voice, knobs) in shared.knobs.iter().enumerate() {
        let v = voice as f32;
        knobs[0].set(0.35 + 0.05 * v);
        knobs[1].set(0.75 - 0.06 * v);
        knobs[2].set(0.30 + 0.07 * v);
    }

    let mut library = Library::default();
    library.set_pattern(1, &pattern(|v, s| vel_in_bar(v, s, 0)));
    library.set_pattern(2, &pattern(|v, s| vel_in_bar(v, s, 4)));
    library.set_rows(vec![(10, 1, 2), (11, 2, 1)]);

    let mut r = Render::new(shared, library.snapshot(), SR, SEED);
    let (mut out, mut buf) = (Vec::new(), [0.0f32; 512]);

    loop {
        let n = r.next(&mut buf);
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n]);
    }

    out
}

fn pattern(f: impl Fn(usize, usize) -> u8) -> [u8; STEPS * VOICES] {
    std::array::from_fn(|i| {
        let voice = i / STEPS;
        let step = i % STEPS;
        f(voice, step)
    })
}

fn vel_in_bar(v: usize, s: usize, first: usize) -> u8 {
    let Some(voice) = v.checked_sub(first).filter(|&k| k < 4) else {
        return 0;
    };

    if s / 4 != voice {
        return 0;
    }

    match s % 4 {
        0 => 127,
        1 => 90,
        2 => 40,
        _ => 0,
    }
}

fn save(samples: &[f32], path: impl AsRef<Path>) -> io::Result<()> {
    let mut file = BufWriter::new(File::create(path)?);

    for sample in samples.iter() {
        file.write_all(&sample.to_le_bytes())?;
    }

    file.flush()
}

fn load(path: impl AsRef<Path>) -> io::Result<Vec<f32>> {
    let bytes = fs::read(path)?;
    let (chunks, remainder) = bytes.as_chunks::<4>();

    if !remainder.is_empty() {
        return Err(io::ErrorKind::InvalidData.into());
    }

    Ok(chunks.iter().copied().map(f32::from_le_bytes).collect())
}
