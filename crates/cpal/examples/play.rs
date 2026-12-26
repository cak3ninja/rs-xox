use std::sync::{Arc, atomic::Ordering};

use player::{
    STEPS,
    chain::{self, Library},
    shared::Shared,
};
use rs_synth_cpal::{device::init_device, engine::Engine};
use synth::pack::TRACKS;

fn main() -> anyhow::Result<()> {
    println!("Let's dance! 🪩");

    let tracks: [[u8; STEPS]; TRACKS] = [
        [0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0], // kick
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], // snare
        [1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0], // low tom
        [0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0], // hi tom
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], // clap
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], // snare rim
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], // hat closed
        [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], // hat opened
    ];
    let velocities: [u8; TRACKS * STEPS] = std::array::from_fn(|i| tracks[i / STEPS][i % STEPS]);

    let shared = Shared::new();
    let mut library = Library::default();
    library.set_pattern(1, &velocities);
    library.set_rows(vec![(1, 1, 1)]);
    chain::publish(&shared.exchange, library.build());
    shared.running.store(true, Ordering::Release);

    let (device, config) = init_device().expect("failed to init device");
    let mut engine = Engine::new(device, config);
    let _ = engine.play(Arc::new(shared), |err| println!("error: {err}"));

    Ok(())
}
