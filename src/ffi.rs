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

    fn ensure_playing(&mut self) {
        if self.shared.stream_failed.load(Ordering::Acquire) {
            let _ = self.rebuild_stream();
        }

        if self.stream.play().is_err() && self.rebuild_stream().is_ok() {
            let _ = self.stream.play();
        }
    }

    fn pause(&mut self) {
        self.shared.flush.store(true, Ordering::Relaxed);
        let _ = self.stream.pause();
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_api_version() -> u32 {
    4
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
        e.shared.restart.store(true, Ordering::Release);
        e.shared.running.store(true, Ordering::Release);
        e.ensure_playing();
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_stop(engine: *mut RsxoxEngine) {
    try_with_engine_mut(engine, |e| {
        if e.shared.live.load(Ordering::Acquire) {
            e.ensure_playing();
        } else {
            e.pause();
        }

        e.shared.running.store(false, Ordering::Relaxed);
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

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_trigger(engine: *mut RsxoxEngine, voice: u8, velocity: u8) {
    try_with_engine_mut(engine, |e| {
        e.shared
            .pending
            .get(usize::from(voice))?
            .store(velocity, Ordering::Relaxed);

        Some(())
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_set_live(engine: *mut RsxoxEngine, enabled: u8) {
    let enabled = enabled != 0;

    try_with_engine_mut(engine, |e| {
        e.shared.live.store(enabled, Ordering::Release);

        if enabled {
            e.ensure_playing();
        } else if !e.shared.running.load(Ordering::Relaxed) {
            e.pause();
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_set_metronome(engine: *mut RsxoxEngine, enabled: u8) {
    try_with_engine_mut(engine, |e| {
        e.shared.metronome.store(enabled != 0, Ordering::Release)
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_set_recording(engine: *mut RsxoxEngine, enabled: u8) {
    try_with_engine_mut(engine, |e| {
        e.shared.recording.store(enabled != 0, Ordering::Release)
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_take_recorded(engine: *mut RsxoxEngine, voice: u8) -> u16 {
    try_with_engine_mut(engine, |e| {
        e.shared
            .recorded
            .get(usize::from(voice))
            .map_or(0, |v| v.swap(0, Ordering::Acquire))
    })
    .unwrap_or(0u16)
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
