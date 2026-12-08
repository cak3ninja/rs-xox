use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicI32},
};

use rs_synth::{
    device::init_device,
    engine::{Engine, shared::Shared},
};

fn main() -> anyhow::Result<()> {
    println!("Let's dance! 🪩");

    let shared = Shared {
        bpm: 120.into(),
        pattern: [
            [0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0].map(|i| i.into()), // kick
            [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].map(|i| i.into()), // snare
            [1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0].map(|i| i.into()), // low tom
            [0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0].map(|i| i.into()), // hi tom
            [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].map(|i| i.into()), // clap
            [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].map(|i| i.into()), // snare rim
            [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].map(|i| i.into()), // hat closed
            [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0].map(|i| i.into()), // hat opened
        ],
        current_step: AtomicI32::new(-1),
        restart: AtomicBool::new(false),
        stream_failed: AtomicBool::new(false),
    };

    let (device, config) = init_device().expect("failed to init device");
    let mut engine = Engine::new(device, config);
    let _ = engine.play(Arc::new(shared));

    Ok(())
}
