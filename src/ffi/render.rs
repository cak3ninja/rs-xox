use std::{ptr::null_mut, slice};

use crate::{
    engine::render::Render,
    ffi::{RsxoxEngine, try_with_mut},
};

pub struct RsxoxRender(Render);

const SAMPLE_RATE_MIN: u32 = 22_050;
const SAMPLE_RATE_MAX: u32 = 192_000;

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_render_begin(
    engine: *mut RsxoxEngine,
    sample_rate: u32,
) -> *mut RsxoxRender {
    if !(SAMPLE_RATE_MIN..=SAMPLE_RATE_MAX).contains(&sample_rate) {
        return null_mut();
    }

    try_with_mut(engine, |e| {
        let shared = e.shared.snapshot();
        let chain = e.library.snapshot();

        if chain.rows.is_empty() {
            return None;
        }

        Some(RsxoxRender(Render::new(
            shared,
            chain,
            sample_rate,
            rand::random(),
        )))
    })
    .flatten()
    .map_or(null_mut(), |r| Box::into_raw(Box::new(r)))
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_render_next(
    render: *mut RsxoxRender,
    out: *mut f32,
    frames: usize,
) -> usize {
    if out.is_null() || frames == 0 {
        return 0;
    }

    try_with_mut(render, |r| {
        let out = unsafe { slice::from_raw_parts_mut(out, frames) };
        r.0.next(out)
    })
    .unwrap_or(0)
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_render_free(render: *mut RsxoxRender) {
    if !render.is_null() {
        drop(unsafe { Box::from_raw(render) });
    }
}
