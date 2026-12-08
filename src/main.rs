use rs_synth::{
    device::init_device,
    engine::{Beat, Engine},
};

fn main() -> anyhow::Result<()> {
    println!("Let's dance! 🪩");

    let beat: Beat<16> = Beat {
        bpm: 120,
        patterns: [
            [1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 1, 0], // kick
            [0, 0, 0, 0, 0, 2, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0], // snare
            [0, 2, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], // hihat
            [0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 3, 0, 0, 0], // tom
            [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], // crash
            [0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0], // ride
        ],
    };

    let (device, config) = init_device().expect("failed to init device");
    let mut engine = Engine::new(device, config);
    let _ = engine.play(beat);

    Ok(())
}
