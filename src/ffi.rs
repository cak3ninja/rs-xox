use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    ptr,
    sync::{Arc, atomic::Ordering},
};

use crate::{
    device::init_device,
    engine::{Engine, shared::Shared},
};

pub struct RsxoxEngine {
    engine: Engine,
    stream: Option<cpal::Stream>,
    shared: Arc<Shared>,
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
            shared: Arc::new(Shared::new()),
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
    try_with_engine_mut(engine, |e| {
        if e.stream.is_none() {
            e.stream = e
                .engine
                .start(e.shared.clone())
                .ok()
                .map(|(stream, _)| stream);
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_stop(engine: *mut RsxoxEngine) {
    try_with_engine_mut(engine, |e| {
        e.stream = None;
        e.shared.current_step.store(-1, Ordering::Relaxed);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_set_bpm(engine: *mut RsxoxEngine, bpm: u16) {
    if 40 > bpm || bpm > 240 {
        return;
    }

    try_with_engine_mut(engine, |e| e.shared.bpm.store(bpm, Ordering::Relaxed));
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_set_step(engine: *mut RsxoxEngine, voice: u8, step: u8, velocity: u8) {
    try_with_engine_mut(engine, |e| {
        let cell = e
            .shared
            .pattern
            .get(usize::from(voice))?
            .get(usize::from(step))?;

        cell.store(velocity, Ordering::Relaxed);

        Some(())
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_current_step(engine: *const RsxoxEngine) -> i32 {
    try_with_engine(engine, |e| e.shared.current_step.load(Ordering::Relaxed)).unwrap_or(-1)
}

fn try_with_engine_mut<R>(
    engine: *mut RsxoxEngine,
    f: impl FnOnce(&mut RsxoxEngine) -> R,
) -> Option<R> {
    let e = unsafe { engine.as_mut() }?;
    catch_unwind(AssertUnwindSafe(|| f(e))).ok()
}

fn try_with_engine<R>(engine: *const RsxoxEngine, f: impl FnOnce(&RsxoxEngine) -> R) -> Option<R> {
    let e = unsafe { engine.as_ref() }?;
    catch_unwind(AssertUnwindSafe(|| f(e))).ok()
}
