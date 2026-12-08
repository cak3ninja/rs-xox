use std::ptr;

use crate::{
    device::init_device,
    engine::{Beat, Engine},
};

pub struct RsxoxEngine {
    engine: Engine,
    stream: Option<cpal::Stream>,
}

fn demo_beat() -> Beat<16> {
    Beat {
        bpm: 120,
        patterns: [
            [1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 1, 0], // kick
            [0, 0, 0, 0, 0, 2, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0], // snare
            [0, 2, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], // hihat
            [0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 3, 0, 0, 0], // tom
            [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], // crash
            [0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0], // ride
        ],
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_api_version() -> u32 {
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_engine_new() -> *mut RsxoxEngine {
    match init_device() {
        Ok((device, config)) => Box::into_raw(Box::new(RsxoxEngine {
            engine: Engine::new(device, config),
            stream: None,
        })),
        Err(_) => ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_engine_free(engine: *mut RsxoxEngine) {
    if !engine.is_null() {
        drop(unsafe { Box::from_raw(engine) });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_play(engine: *mut RsxoxEngine) {
    let Some(e) = (unsafe { engine.as_mut() }) else {
        return;
    };
    if e.stream.is_none() {
        e.stream = e.engine.start(demo_beat()).ok().map(|(stream, _)| stream);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_stop(engine: *mut RsxoxEngine) {
    if let Some(e) = unsafe { engine.as_mut() } {
        e.stream = None;
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_set_bpm(_engine: *mut RsxoxEngine, _bpm: u16) {}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_set_step(_engine: *mut RsxoxEngine, _voice: u8, _step: u8, _velocity: u8) {}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_current_step(_engine: *const RsxoxEngine) -> i32 {
    -1
}
