//! Raw WebAssembly boundary. The only module in this crate with unsafe code.
//!
//! The host reserves a buffer, writes its inputs, calls `prism_flood_run` and
//! reads the outputs. Buffers are allocated as `f64` words so that every
//! element type used here is aligned.

use std::slice;

use crate::model::{self, FloodInput, Storm};

const TOTALS_LEN: usize = 6;

/// Reserves `words * 8` zeroed bytes. Release them with `prism_free`.
#[unsafe(no_mangle)]
pub extern "C" fn prism_alloc(words: usize) -> *mut f64 {
    Box::into_raw(vec![0.0_f64; words].into_boxed_slice()).cast()
}

/// # Safety
/// `ptr` and `words` must come from one `prism_alloc` call not yet released.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_free(ptr: *mut f64, words: usize) {
    // SAFETY: the caller guarantees this is a live `prism_alloc` buffer.
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, words)) });
}

/// Returns 0 and fills the outputs, or a `FloodError` code and leaves them.
///
/// # Safety
/// Each input must point to `width * height` initialized, aligned elements, or
/// be null for `impervious`. `depth_out` needs `width * height` elements and
/// `totals_out` needs six. Outputs must not overlap anything else.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn prism_flood_run(
    width: usize,
    height: usize,
    meters_per_cell: f64,
    rainfall_mm: f64,
    duration_hours: f64,
    saturation_factor: f64,
    soil: *const u8,
    water: *const u8,
    receiver: *const i32,
    channel_capacity: *const f64,
    impervious: *const f64,
    depth_out: *mut f64,
    totals_out: *mut f64,
) -> i32 {
    let Some(count) = width.checked_mul(height) else {
        return model::FloodError::Dimensions as i32;
    };
    // SAFETY: the caller guarantees the length and alignment of every buffer.
    let input = unsafe {
        FloodInput {
            width,
            height,
            meters_per_cell,
            soil: slice::from_raw_parts(soil, count),
            water: slice::from_raw_parts(water, count),
            receiver: slice::from_raw_parts(receiver, count),
            channel_capacity: slice::from_raw_parts(channel_capacity, count),
            impervious: (!impervious.is_null()).then(|| slice::from_raw_parts(impervious, count)),
        }
    };
    let storm = Storm {
        rainfall_mm,
        duration_hours,
        saturation_factor,
    };
    let result = match model::run(storm, input) {
        Ok(result) => result,
        Err(error) => return error as i32,
    };
    let t = result.totals;
    let totals: [f64; TOTALS_LEN] = [
        t.rainfall,
        t.infiltration,
        t.retained,
        t.overbank,
        t.exported,
        t.balance_error,
    ];
    // SAFETY: the caller guarantees both outputs are large enough and separate.
    unsafe {
        slice::from_raw_parts_mut(depth_out, count).copy_from_slice(&result.depth_meters);
        slice::from_raw_parts_mut(totals_out, TOTALS_LEN).copy_from_slice(&totals);
    }
    0
}
