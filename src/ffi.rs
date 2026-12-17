use std::{
    collections::VecDeque,
    panic::{AssertUnwindSafe, catch_unwind},
    ptr,
    sync::{Arc, Mutex, atomic::Ordering},
};

use cpal::traits::StreamTrait;

use crate::{
    device::init_device,
    engine::{
        Engine,
        shared::{Shared, VOICES},
    },
};

const MAX_ERRORS: usize = 32;
static ERRORS: Mutex<VecDeque<(ErrorKind, String)>> = Mutex::new(VecDeque::new());

#[repr(u8)]
#[derive(Clone, Copy)]
pub enum ErrorKind {
    None = 0,
    Engine = 1,
    Stream = 2,
    Panic = 3,
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_take_error(buf: *mut u8, cap: usize) -> u8 {
    let Some((kind, msg)) = ERRORS.lock().unwrap_or_else(|e| e.into_inner()).pop_front() else {
        return 0;
    };

    if !buf.is_null() && cap > 0 {
        let mut n = msg.len().min(cap - 1);
        while !msg.is_char_boundary(n) {
            n -= 1
        }
        unsafe {
            ptr::copy_nonoverlapping(msg.as_ptr(), buf, n);
            *buf.add(n) = 0;
        }
    }

    kind as u8
}

pub fn push_error(kind: ErrorKind, msg: String) {
    let mut errors = ERRORS.lock().unwrap_or_else(|e| e.into_inner());

    if errors.len() == MAX_ERRORS {
        errors.pop_front();
    }

    errors.push_back((kind, msg));
}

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
            if let Err(err) = self.rebuild_stream() {
                push_error(ErrorKind::Stream, format!("rebuild failed: {err:#}"));
            }
        }

        if let Err(err) = self.stream.play() {
            push_error(ErrorKind::Stream, format!("play failed: {err}"));

            match self.rebuild_stream() {
                Ok(()) => {
                    let _ = self.stream.play();
                }
                Err(err) => push_error(ErrorKind::Stream, format!("rebuild failed: {err:#}")),
            }
        }
    }

    fn pause(&mut self) {
        self.shared.flush.store(true, Ordering::Relaxed);
        let _ = self.stream.pause();
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_api_version() -> u32 {
    6
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_engine_new() -> *mut RsxoxEngine {
    install_panic_hook();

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
        Ok(Err(err)) => {
            push_error(ErrorKind::Engine, format!("{err:#}"));
            ptr::null_mut()
        }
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

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_set_solo(engine: *mut RsxoxEngine, voice: u8, enabled: u8) {
    if usize::from(voice) >= VOICES {
        return;
    }

    let enabled = enabled != 0;

    try_with_engine_mut(engine, |e| {
        if enabled {
            e.shared.solo.fetch_or(1 << voice, Ordering::Relaxed);
        } else {
            e.shared.solo.fetch_and(!(1 << voice), Ordering::Relaxed);
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_set_mute(engine: *mut RsxoxEngine, voice: u8, enabled: u8) {
    if usize::from(voice) >= VOICES {
        return;
    }

    let enabled = enabled != 0;

    try_with_engine_mut(engine, |e| {
        if enabled {
            e.shared.mute.fetch_or(1 << voice, Ordering::Relaxed);
        } else {
            e.shared.mute.fetch_and(!(1 << voice), Ordering::Relaxed);
        }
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

fn install_panic_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();

    ONCE.call_once(|| {
        let default = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let msg = panic_message(info.payload());
            let at = info
                .location()
                .map(|l| format!(" at {}:{}", l.file(), l.line()))
                .unwrap_or_default();
            push_error(ErrorKind::Panic, format!("{msg}{at}"));
            default(info)
        }));
    });
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}
