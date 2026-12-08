use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    ptr,
    sync::{Arc, atomic::Ordering},
};

use cpal::traits::StreamTrait;

use crate::{
    device::init_device,
    engine::{Engine, shared::Shared},
};

pub struct RsxoxEngine {
    engine: Engine,
    stream: cpal::Stream,
    shared: Arc<Shared>,
}

impl RsxoxEngine {
    fn rebuild_stream(&mut self) -> anyhow::Result<()> {
        let (device, config) = init_device()?;
        self.engine = Engine::new(device, config);
        let (stream, _) = self.engine.build(self.shared.clone())?;
        self.stream = stream;
        self.shared.stream_failed.store(false, Ordering::Release);

        Ok(())
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_api_version() -> u32 {
    2
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_engine_new() -> *mut RsxoxEngine {
    let created = catch_unwind(|| -> anyhow::Result<RsxoxEngine> {
        let (device, config) = init_device()?;
        let shared = Arc::new(Shared::new());
        let mut engine = Engine::new(device, config);
        let (stream, _) = engine.build(shared.clone())?;

        Ok(RsxoxEngine {
            engine,
            stream,
            shared,
        })
    });

    match created {
        Ok(Ok(e)) => Box::into_raw(Box::new(e)),
        _ => ptr::null_mut(),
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
        if e.shared.stream_failed.load(Ordering::Acquire) {
            let _ = e.rebuild_stream();
        }

        e.shared.restart.store(true, Ordering::Release);
        let _ = e.stream.play();
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_stop(engine: *mut RsxoxEngine) {
    try_with_engine_mut(engine, |e| {
        if e.shared.stream_failed.load(Ordering::Acquire) {
            let _ = e.rebuild_stream();
        }

        let _ = e.stream.pause();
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

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_set_param(engine: *mut RsxoxEngine, voice: u8, param: u8, value: f32) {
    if !value.is_finite() {
        return;
    }

    try_with_engine_mut(engine, |e| {
        e.shared
            .knobs
            .get(usize::from(voice))?
            .get(usize::from(param))?
            .set(value);
        Some(())
    });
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
