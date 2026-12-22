//! Raw WebAssembly boundary of a city. Only this module has unsafe code.
//!
//! Buffers and worlds work as in `prism_world::abi`.

use std::{ptr, slice};

use prism_world::world::World;

use crate::city::City;
use crate::roads::{RoadKind, RoadRefusal};

/// Not a kind of road.
const UNKNOWN_KIND: i32 = -1;

/// Reads a save as UTF-8 JSON. Returns 0 and writes a city to `city_out`, or a
/// `CityError` code.
///
/// # Safety
/// `save` must point to `length` readable bytes and `city_out` be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_load(
    save: *const u8,
    length: usize,
    city_out: *mut *mut City,
) -> i32 {
    // SAFETY: the caller guarantees the bytes.
    match City::load(unsafe { slice::from_raw_parts(save, length) }) {
        Ok(city) => {
            // SAFETY: the caller guarantees the output.
            unsafe { city_out.write(Box::into_raw(Box::new(city))) };
            0
        }
        Err(error) => error as i32,
    }
}

/// The city's world, for the `prism_world_*` calls. The city still owns it, so
/// never pass it to `prism_world_free`.
///
/// # Safety
/// `city` must be live. The result is valid until the city is freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_world(city: *mut City) -> *mut World {
    // SAFETY: the caller guarantees the handle is live.
    unsafe { &raw mut (*city).world }
}

/// The simulation tick, exact because loading rejects larger ones.
///
/// # Safety
/// `city` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_tick(city: *const City) -> f64 {
    // SAFETY: the caller guarantees the handle is live.
    unsafe { &*city }.tick as f64
}

/// # Safety
/// `city` must be live. Neither it nor its world may be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_free(city: *mut City) {
    // SAFETY: the caller hands over a live handle.
    drop(unsafe { Box::from_raw(city) });
}

/// The road at each cell, row by row, as `RoadKind` codes or 0 for none. Needs
/// one element per cell of the city's world.
///
/// # Safety
/// `city` must be live and `out` large enough.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_roads(city: *const City, out: *mut u8) {
    // SAFETY: the caller guarantees the handle is live.
    let cells = unsafe { &*city }.roads.cells();
    // SAFETY: the caller guarantees the length.
    let out = unsafe { slice::from_raw_parts_mut(out, cells.len()) };
    for (slot, road) in out.iter_mut().zip(cells) {
        *slot = road.map_or(0, |kind| kind as u8);
    }
}

/// Number of changes to the roads, exact because loading rejects larger ones.
///
/// # Safety
/// `city` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_road_revision(city: *const City) -> f64 {
    // SAFETY: the caller guarantees the handle is live.
    unsafe { &*city }.roads.revision() as f64
}

/// Builds a road along `cells` pairs of coordinates. Returns 0, or why not: 1 to
/// 5 in the order of `RoadRefusal`. Writes the cost, which is 0 unless the road
/// was built or only money was missing.
///
/// # Safety
/// `city` must be live and unshared, `path` hold `2 * cells` elements, and
/// `cost_out` be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_build_road(
    city: *mut City,
    path: *const f64,
    cells: usize,
    kind: u32,
    cost_out: *mut f64,
) -> i32 {
    let Some(kind) = RoadKind::from_code(kind) else {
        return UNKNOWN_KIND;
    };
    // SAFETY: the caller guarantees the length. A pair has the layout of `[f64; 2]`.
    let path: Vec<_> = unsafe { slice::from_raw_parts(path.cast::<[f64; 2]>(), cells) }
        .iter()
        .map(|&[x, y]| (x, y))
        .collect();
    // SAFETY: the caller guarantees the handle is live and unshared.
    let (code, cost) = match unsafe { &mut *city }.build_road(&path, kind) {
        Ok(cost) => (0, cost),
        Err(RoadRefusal::EmptyPath) => (1, 0.0),
        Err(RoadRefusal::RepeatedCell) => (2, 0.0),
        Err(RoadRefusal::Unbuildable) => (3, 0.0),
        Err(RoadRefusal::AlreadyThere) => (4, 0.0),
        Err(RoadRefusal::InsufficientFunds { cost }) => (5, cost),
    };
    // SAFETY: the caller guarantees the output.
    unsafe { cost_out.write(cost) };
    code
}

/// Removes the road at these coordinates. Returns its `RoadKind` code, or 0 if
/// there was none.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_remove_road(city: *mut City, x: f64, y: f64) -> i32 {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    city.world
        .terrain()
        .grid
        .cell_at(x, y)
        .and_then(|cell| city.roads.remove(cell))
        .map_or(0, |kind| kind as i32)
}

/// Takes in money. Returns 0, or -1 if the amount is not a number that is zero
/// or more.
///
/// # Safety
/// `city` must be live and unshared, and `reason` point to `length` readable
/// bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_credit(
    city: *mut City,
    amount: f64,
    reason: *const u8,
    length: usize,
) -> i32 {
    if !amount.is_finite() || amount < 0.0 {
        return -1;
    }
    // SAFETY: the caller guarantees the bytes.
    let reason = String::from_utf8_lossy(unsafe { slice::from_raw_parts(reason, length) });
    // SAFETY: the caller guarantees the handle is live and unshared.
    unsafe { &mut *city }
        .treasury
        .credit(amount, reason.into_owned());
    0
}

/// # Safety
/// `city` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_balance(city: *const City) -> f64 {
    // SAFETY: the caller guarantees the handle is live.
    unsafe { &*city }.treasury.balance()
}

/// Number of payments so far.
///
/// # Safety
/// `city` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_posting_count(city: *const City) -> usize {
    // SAFETY: the caller guarantees the handle is live.
    unsafe { &*city }.treasury.postings().len()
}

/// Writes a payment's amount, the balance after it, and the length of its reason
/// in bytes. Returns the UTF-8 reason, or null if there is no such payment.
///
/// # Safety
/// `city` must be live, and `out` hold three elements. The reason is valid until
/// the city changes or is freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_posting(
    city: *const City,
    index: usize,
    out: *mut f64,
) -> *const u8 {
    // SAFETY: the caller guarantees the handle is live.
    let Some(posting) = unsafe { &*city }.treasury.postings().get(index) else {
        return ptr::null();
    };
    // SAFETY: the caller guarantees the length.
    unsafe {
        out.cast::<[f64; 3]>().write([
            posting.amount,
            posting.balance_after,
            posting.reason.len() as f64,
        ]);
    }
    posting.reason.as_ptr()
}
