use std::slice;

use crate::ffi::{RsxoxEngine, try_with_mut};

#[repr(C, align(16))]
struct Scratch([u8; 4096]);

static mut SCRATCH: Scratch = Scratch([0; 4096]);

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_web_configure(sample_rate: u32, seed: u32) {
    web_output::configure(sample_rate, seed);
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_process(engine: *mut RsxoxEngine, out: *mut f32, frames: usize) {
    if out.is_null() {
        return;
    }

    try_with_mut(engine, |e| {
        let out = unsafe { slice::from_raw_parts_mut(out, frames) };
        e.output.render(out);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn rsxox_scratch() -> *mut u8 {
    (&raw mut SCRATCH).cast::<u8>()
}
