pub mod render;
#[cfg(target_arch = "wasm32")]
pub mod web;

use std::{
    collections::VecDeque,
    panic::{AssertUnwindSafe, catch_unwind},
    ptr, slice,
    sync::{Arc, Mutex, atomic::Ordering},
};

use synth::{
    pack::{TRACKS, classic::sweep_hz},
    rand::Rand,
};

use player::{
    STEPS,
    chain::{self, Library, MAX_REPEATS, NO_ROW, unpack_position},
    output::{Output, OutputError},
    shared::Shared,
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
    LowLatencyDenied = 4,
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

#[cfg(not(target_arch = "wasm32"))]
type Out = cpal_output::output::CpalOutput;

#[cfg(target_arch = "wasm32")]
type Out = web_output::WebOutput;

pub struct RsxoxEngine {
    shared: Arc<Shared>,
    /// Patterns and rows as the app sent them; the UI thread's side of the chain.
    library: Library,
    output: Out,
    rand: Rand,
}

fn publish(shared: &Shared, library: &Library) {
    chain::publish(&shared.exchange, library.build());
}

impl RsxoxEngine {
    fn ensure_playing(&mut self) {
        let (shared, library) = (&self.shared, &self.library);
        self.output.resume(&mut || publish(shared, library));
    }

    fn start_from(&mut self, row_id: u32) {
        self.shared.start_row.store(row_id, Ordering::Relaxed);
        self.shared.restart.store(true, Ordering::Release);
        self.shared.running.store(true, Ordering::Release);
        self.ensure_playing();
    }

    fn pause(&mut self) {
        self.shared.flush.store(true, Ordering::Relaxed);
        self.output.pause();
    }

    fn rand(&mut self) -> u32 {
        self.rand.next_u32()
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_api_version() -> u32 {
    10
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_engine_new() -> *mut RsxoxEngine {
    install_panic_hook();

    let created = catch_unwind(|| {
        let shared = Arc::new(Shared::new());
        Out::new(shared.clone(), report).map(|output| RsxoxEngine {
            shared,
            library: Library::default(),
            rand: Rand::new(Out::seed()),
            output,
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
    try_with_mut(engine, |e| e.start_from(NO_ROW));
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_stop(engine: *mut RsxoxEngine) {
    try_with_mut(engine, |e| {
        if e.shared.live.load(Ordering::Acquire) {
            e.ensure_playing();
        } else {
            e.pause();
        }

        e.shared.running.store(false, Ordering::Relaxed);
        e.shared.position.store(0, Ordering::Relaxed);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_set_bpm(engine: *mut RsxoxEngine, bpm: u16) {
    if 40 > bpm || bpm > 240 {
        return;
    }

    try_with_mut(engine, |e| e.shared.bpm.store(bpm, Ordering::Relaxed));
}

/// Sets the shuffle in percent, 50..=75; anything else is ignored. The even 16th of each
/// pair takes `percent` % of the pair, the odd one the rest. Since API 10.
#[unsafe(no_mangle)]
pub extern "C" fn rsxox_set_swing(engine: *mut RsxoxEngine, percent: u8) {
    if 50 > percent || percent > 75 {
        return;
    }

    try_with_mut(engine, |e| e.shared.swing.store(percent, Ordering::Relaxed));
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_set_param(engine: *mut RsxoxEngine, voice: u8, param: u8, value: f32) {
    if !value.is_finite() {
        return;
    }

    try_with_mut(engine, |e| {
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
    try_with_mut(engine, |e| {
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

    try_with_mut(engine, |e| {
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
    try_with_mut(engine, |e| {
        e.shared.metronome.store(enabled != 0, Ordering::Release)
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_set_recording(engine: *mut RsxoxEngine, enabled: u8) {
    try_with_mut(engine, |e| {
        e.shared.recording.store(enabled != 0, Ordering::Release)
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_set_solo(engine: *mut RsxoxEngine, voice: u8, enabled: u8) {
    if usize::from(voice) >= TRACKS {
        return;
    }

    let enabled = enabled != 0;

    try_with_mut(engine, |e| {
        if enabled {
            e.shared.solo.fetch_or(1 << voice, Ordering::Relaxed);
        } else {
            e.shared.solo.fetch_and(!(1 << voice), Ordering::Relaxed);
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_set_mute(engine: *mut RsxoxEngine, voice: u8, enabled: u8) {
    if usize::from(voice) >= TRACKS {
        return;
    }

    let enabled = enabled != 0;

    try_with_mut(engine, |e| {
        if enabled {
            e.shared.mute.fetch_or(1 << voice, Ordering::Relaxed);
        } else {
            e.shared.mute.fetch_and(!(1 << voice), Ordering::Relaxed);
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_set_pattern(
    engine: *mut RsxoxEngine,
    pattern_id: u32,
    velocities: *const u8,
) {
    if velocities.is_null() {
        return;
    }
    let velocities: [u8; TRACKS * STEPS] =
        unsafe { slice::from_raw_parts(velocities, TRACKS * STEPS) }
            .try_into()
            .unwrap();

    try_with_mut(engine, |e| {
        if e.library.set_pattern(pattern_id, &velocities) {
            publish(&e.shared, &e.library);
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_set_pattern_step(
    engine: *mut RsxoxEngine,
    pattern_id: u32,
    voice: u8,
    step: u8,
    velocity: u8,
) {
    try_with_mut(engine, |e| {
        e.library
            .set_step(pattern_id, usize::from(voice), usize::from(step), velocity)
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_remove_pattern(engine: *mut RsxoxEngine, pattern_id: u32) {
    // No new chain: the app removes a pattern only once no row uses it.
    try_with_mut(engine, |e| e.library.remove_pattern(pattern_id));
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_set_chain(
    engine: *mut RsxoxEngine,
    row_ids: *const u32,
    pattern_ids: *const u32,
    repeats: *const u8,
    len: usize,
) {
    if len == 0 || row_ids.is_null() || pattern_ids.is_null() || repeats.is_null() {
        return;
    }
    let (row_ids, pattern_ids, repeats) = unsafe {
        (
            slice::from_raw_parts(row_ids, len),
            slice::from_raw_parts(pattern_ids, len),
            slice::from_raw_parts(repeats, len),
        )
    };
    let rows = (0..len)
        .map(|i| (row_ids[i], pattern_ids[i], repeats[i].clamp(1, MAX_REPEATS)))
        .collect();

    try_with_mut(engine, |e| {
        e.library.set_rows(rows);
        publish(&e.shared, &e.library);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_play_from(engine: *mut RsxoxEngine, row_id: u32) {
    try_with_mut(engine, |e| e.start_from(row_id));
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_position(
    engine: *const RsxoxEngine,
    step: *mut u8,
    row_id: *mut u32,
    repeat: *mut u8,
) -> u8 {
    let packed = try_with(engine, |e| e.shared.position.load(Ordering::Relaxed)).unwrap_or(0);
    let Some((s, r, n)) = unpack_position(packed) else {
        return 0;
    };
    unsafe {
        if let Some(p) = step.as_mut() {
            *p = s;
        }
        if let Some(p) = row_id.as_mut() {
            *p = r;
        }
        if let Some(p) = repeat.as_mut() {
            *p = n;
        }
    }
    1
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_take_recorded(engine: *mut RsxoxEngine, pattern_id: u32, voice: u8) -> u16 {
    try_with_mut(engine, |e| {
        e.library.take_recorded(pattern_id, usize::from(voice))
    })
    .unwrap_or(0)
}

/// The note `voice` plays with TONE at `tone` (0..1): the frequency its pitch sweep
/// settles on, in Hz; 0 for a voice without a pitch (CP, CH, OH) or past the last
/// track. `engine` is not read yet; it is there so the answer can follow the loaded
/// pack once packs can be swapped.
// TODO: test the export: 0 for the noisy voices and an unknown voice, the sweep's end
// for the pitched ones.
#[unsafe(no_mangle)]
pub extern "C" fn rsxox_tone_hz(_engine: *const RsxoxEngine, voice: u8, tone: f32) -> f32 {
    sweep_hz(voice as usize, tone).map_or_default(|s| s.1)
}

fn try_with<T, R>(x: *const T, f: impl FnOnce(&T) -> R) -> Option<R> {
    let e = unsafe { x.as_ref() }?;
    catch_unwind(AssertUnwindSafe(|| f(e))).ok()
}

fn try_with_mut<T, R>(x: *mut T, f: impl FnOnce(&mut T) -> R) -> Option<R> {
    let e = unsafe { x.as_mut() }?;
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

fn report(err: OutputError) {
    match err {
        OutputError::Stream(msg) => push_error(ErrorKind::Stream, msg),
        OutputError::LowLatencyDenied(msg) => push_error(ErrorKind::LowLatencyDenied, msg),
    }
}
