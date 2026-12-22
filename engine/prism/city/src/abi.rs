//! Raw WebAssembly boundary of a city. Only this module has unsafe code.
//!
//! Buffers and worlds work as in `prism_world::abi`.

use std::{ptr, slice};

use prism_world::world::World;

use crate::city::City;
use crate::network::Network;
use crate::roads::{RoadKind, RoadRefusal};

/// Not a kind of road.
const UNKNOWN_KIND: i32 = -1;
const NO_ROUTE: i32 = -1;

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
    let cells = unsafe { &*city }.roads().cells();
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
    unsafe { &*city }.roads().revision() as f64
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
        .and_then(|cell| city.remove_road(cell))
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

/// The cells of the junctions (part 0), the ends of the carriageways (1), or the
/// two carriageways, `TurnKind` and permissions of the turns (2).
fn network_part(network: &Network, part: u32) -> Vec<u32> {
    let numbers = |values: &[usize]| values.iter().map(|&value| value as u32).collect::<Vec<_>>();
    match part {
        0 => network
            .junctions()
            .iter()
            .map(|junction| junction.cell as u32)
            .collect(),
        1 => network
            .carriageways()
            .iter()
            .flat_map(|way| numbers(&[way.from, way.to]))
            .collect(),
        2 => network
            .turns()
            .iter()
            .flat_map(|turn| {
                [
                    turn.from as u32,
                    turn.to as u32,
                    turn.kind as u32,
                    turn.permissions(),
                ]
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Number of elements in a part of the street network, which
/// `prism_city_network` then writes.
///
/// # Safety
/// `city` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_network_len(city: *const City, part: u32) -> usize {
    // SAFETY: the caller guarantees the handle is live.
    network_part(unsafe { &*city }.network(), part).len()
}

/// # Safety
/// `city` must be live and `out` hold `prism_city_network_len` elements.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_network(city: *const City, part: u32, out: *mut u32) {
    // SAFETY: the caller guarantees the handle is live.
    let values = network_part(unsafe { &*city }.network(), part);
    // SAFETY: the caller guarantees the length.
    unsafe { slice::from_raw_parts_mut(out, values.len()) }.copy_from_slice(&values);
}

/// Bans private cars from a left turn, or lets them back. Returns 0, or -1 if
/// there is no such left turn.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_set_turn_ban(
    city: *mut City,
    turn: usize,
    banned: bool,
) -> i32 {
    // SAFETY: the caller guarantees the handle is live and unshared.
    if unsafe { &mut *city }.set_turn_ban(turn, banned) {
        0
    } else {
        -1
    }
}

/// Finds a route between two junctions. Turns count if `traffic` is not 0; it
/// holds the kinds of traffic as bits. `costs` has one element per carriageway,
/// or is null for empty roads. Returns the number of carriageways on the route
/// or -1, and writes them and the cost.
///
/// # Safety
/// `city` must be live, `route_out` hold one element per carriageway, and
/// `cost_out` be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_route(
    city: *const City,
    start: usize,
    end: usize,
    traffic: u32,
    costs: *const f64,
    route_out: *mut u32,
    cost_out: *mut f64,
) -> i32 {
    // SAFETY: the caller guarantees the handle is live.
    let network = unsafe { &*city }.network();
    let count = network.junctions().len();
    if start >= count || end >= count {
        return NO_ROUTE;
    }
    let ways = network.carriageways().len();
    let costs = (!costs.is_null())
        // SAFETY: the caller guarantees the length.
        .then(|| unsafe { slice::from_raw_parts(costs, ways) });
    let route = match (traffic, costs) {
        (0, None) => network.quickest_route(start, end),
        (0, Some(costs)) => network.cheapest_route(start, end, |way| costs[way]),
        (_, None) => network
            .cheapest_route_with_turns(start, end, traffic, |way| network.traversal_ticks(way)),
        (_, Some(costs)) => {
            network.cheapest_route_with_turns(start, end, traffic, |way| costs[way])
        }
    };
    let Some(route) = route else {
        return NO_ROUTE;
    };
    // SAFETY: the caller guarantees the lengths. No route uses a carriageway twice.
    unsafe {
        let out = slice::from_raw_parts_mut(route_out, ways);
        for (slot, way) in out.iter_mut().zip(&route.carriageways) {
            *slot = *way as u32;
        }
        cost_out.write(route.cost);
    }
    route.carriageways.len() as i32
}
