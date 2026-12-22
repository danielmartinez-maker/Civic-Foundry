//! Raw WebAssembly boundary. The only module in this crate with unsafe code.
//!
//! The host reserves buffers, writes inputs, makes a call and reads outputs.
//! Buffers are allocated as `f64` words so that every element type used here is
//! aligned. World and terrain handles are owned by the host until released.

use std::{ptr, slice};

use crate::city::City;
use crate::flood::{self, FloodInput, FloodResult, Storm};
use crate::geography::Kind;
use crate::geometry::Point;
use crate::terrain::Terrain;
use crate::terrain_generator::Preset;
use crate::world::{World, WorldError};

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
        return flood::FloodError::Dimensions as i32;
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
    // SAFETY: the caller guarantees both outputs.
    unsafe { finish_flood(flood::run(storm, input), depth_out, totals_out) }
}

/// # Safety
/// As the outputs of `prism_flood_run`.
unsafe fn finish_flood(
    result: Result<FloodResult, flood::FloodError>,
    depth_out: *mut f64,
    totals_out: *mut f64,
) -> i32 {
    let result = match result {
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
        slice::from_raw_parts_mut(depth_out, result.depth_meters.len())
            .copy_from_slice(&result.depth_meters);
        slice::from_raw_parts_mut(totals_out, TOTALS_LEN).copy_from_slice(&totals);
    }
    0
}

/// Blank ground to fill through `prism_terrain_column`, or null if the size is
/// invalid. Pass it to `prism_world_build`, which takes ownership.
#[unsafe(no_mangle)]
pub extern "C" fn prism_terrain_new(
    width: usize,
    height: usize,
    meters_per_cell: f64,
) -> *mut Terrain {
    Terrain::blank(width, height, meters_per_cell)
        .map_or(ptr::null_mut(), |terrain| Box::into_raw(Box::new(terrain)))
}

/// The start of a column, or null for an unknown one.
///
/// # Safety
/// `terrain` must be live, from `prism_terrain_new`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_terrain_column(terrain: *mut Terrain, column: u32) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let terrain = unsafe { &mut *terrain };
    match column {
        0 => terrain.elevation.as_mut_ptr().cast(),
        1 => terrain.slope.as_mut_ptr().cast(),
        2 => terrain.aspect.as_mut_ptr().cast(),
        3 => terrain.soil.as_mut_ptr(),
        4 => terrain.soil_depth.as_mut_ptr().cast(),
        5 => terrain.bearing_capacity.as_mut_ptr().cast(),
        6 => terrain.bedrock_depth.as_mut_ptr().cast(),
        7 => terrain.groundwater_depth.as_mut_ptr().cast(),
        8 => terrain.vegetation.as_mut_ptr(),
        9 => terrain.contamination.as_mut_ptr().cast(),
        10 => terrain.preparation.as_mut_ptr().cast(),
        11 => terrain.surface_water.as_mut_ptr(),
        12 => terrain.buildable.as_mut_ptr(),
        _ => ptr::null_mut(),
    }
}

/// Returns 0 and writes a world to `world_out`, or a `WorldError` code.
///
/// # Safety
/// `terrain` must be live, from `prism_terrain_new`, and is always released.
/// `world_out` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_world_build(
    terrain: *mut Terrain,
    world_out: *mut *mut World,
) -> i32 {
    // SAFETY: the caller hands over a live handle and a writable output.
    unsafe { finish_world(World::from_terrain(*Box::from_raw(terrain)), world_out) }
}

/// Returns 0 and writes a world to `world_out`, or a `WorldError` code.
///
/// # Safety
/// `world_out` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_world_generate(
    seed: u32,
    width: usize,
    height: usize,
    meters_per_cell: f64,
    preset: u32,
    world_out: *mut *mut World,
) -> i32 {
    let world = Preset::from_code(preset)
        .ok_or(WorldError::Preset)
        .and_then(|preset| World::generate(seed, width, height, meters_per_cell, preset));
    // SAFETY: the caller guarantees the output.
    unsafe { finish_world(world, world_out) }
}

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
pub unsafe extern "C" fn prism_city_world(city: *const City) -> *const World {
    // SAFETY: the caller guarantees the handle is live.
    unsafe { &raw const (*city).world }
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

/// Width of a world in cells.
///
/// # Safety
/// `world` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_world_width(world: *const World) -> usize {
    // SAFETY: the caller guarantees the handle is live.
    unsafe { &*world }.terrain().grid.width
}

/// Height of a world in cells.
///
/// # Safety
/// `world` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_world_height(world: *const World) -> usize {
    // SAFETY: the caller guarantees the handle is live.
    unsafe { &*world }.terrain().grid.height
}

/// Side of a cell in meters.
///
/// # Safety
/// `world` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_world_meters_per_cell(world: *const World) -> f64 {
    // SAFETY: the caller guarantees the handle is live.
    unsafe { &*world }.terrain().meters_per_cell
}

/// # Safety
/// `world_out` must be writable.
unsafe fn finish_world(world: Result<World, WorldError>, world_out: *mut *mut World) -> i32 {
    match world {
        Ok(world) => {
            // SAFETY: the caller guarantees the output.
            unsafe { world_out.write(Box::into_raw(Box::new(world))) };
            0
        }
        Err(error) => error as i32,
    }
}

/// # Safety
/// `world` must be live and must not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_world_free(world: *mut World) {
    // SAFETY: the caller hands over a live handle.
    drop(unsafe { Box::from_raw(world) });
}

/// The start of a read-only column, or null for an unknown one.
///
/// # Safety
/// `world` must be live. The column is valid until the world is freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_world_column(world: *const World, column: u32) -> *const u8 {
    // SAFETY: the caller guarantees the handle is live.
    let world = unsafe { &*world };
    let (terrain, hydrology) = (world.terrain(), world.hydrology());
    match column {
        0 => terrain.elevation.as_ptr().cast(),
        1 => terrain.slope.as_ptr().cast(),
        2 => terrain.aspect.as_ptr().cast(),
        3 => terrain.soil.as_ptr(),
        4 => terrain.soil_depth.as_ptr().cast(),
        5 => terrain.bearing_capacity.as_ptr().cast(),
        6 => terrain.bedrock_depth.as_ptr().cast(),
        7 => terrain.groundwater_depth.as_ptr().cast(),
        8 => terrain.vegetation.as_ptr(),
        9 => terrain.contamination.as_ptr().cast(),
        10 => terrain.preparation.as_ptr().cast(),
        11 => terrain.surface_water.as_ptr(),
        12 => terrain.buildable.as_ptr(),
        13 => hydrology.conditioned_elevation.as_ptr().cast(),
        14 => hydrology.receiver.as_ptr().cast(),
        15 => hydrology.accumulation.as_ptr().cast(),
        16 => hydrology.watershed.as_ptr().cast(),
        17 => hydrology.susceptibility.as_ptr().cast(),
        18 => hydrology.channel_capacity.as_ptr().cast(),
        19 => hydrology.watersheds.outlet.as_ptr().cast(),
        20 => hydrology.watersheds.members.as_ptr().cast(),
        21 => hydrology.watersheds.primary_channel.as_ptr().cast(),
        _ => world.generated().map_or(ptr::null(), |generated| {
            let geography = &generated.geography;
            match column {
                22 => geography.kind.as_ptr().cast(),
                23 => geography.parent.as_ptr().cast(),
                24 => geography.ordinal.as_ptr().cast(),
                25 => geography.point_starts.as_ptr().cast(),
                26 => geography.points.as_ptr().cast(),
                _ => ptr::null(),
            }
        }),
    }
}

/// Districts and other areas held, or zero if this world was not generated.
///
/// # Safety
/// `world` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_world_area_count(world: *const World) -> usize {
    // SAFETY: the caller guarantees the handle is live.
    unsafe { &*world }
        .generated()
        .map_or(0, |generated| generated.geography.len())
}

/// The narrowest area at a point, or -1. `kind` is a `Kind` code, or -1 for any.
///
/// # Safety
/// `world` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_world_area_at(
    world: *const World,
    x: f64,
    y: f64,
    kind: i32,
) -> i32 {
    let kind = match kind {
        -1 => None,
        0 => Some(Kind::Region),
        1 => Some(Kind::Municipality),
        2 => Some(Kind::District),
        3 => Some(Kind::Neighborhood),
        4 => Some(Kind::Block),
        _ => return -1,
    };
    // SAFETY: the caller guarantees the handle is live.
    unsafe { &*world }
        .generated()
        .and_then(|generated| generated.geography.area_at(Point { x, y }, kind))
        .map_or(-1, |area| area as i32)
}

/// # Safety
/// `world` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_world_watershed_count(world: *const World) -> usize {
    // SAFETY: the caller guarantees the handle is live.
    unsafe { &*world }.hydrology().watersheds.outlet.len()
}

/// State of a generation stream after use: topography, soils, groundwater,
/// vegetation, boundaries. Zero, which is never a real state, if there is none.
///
/// # Safety
/// `world` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_world_stream_state(world: *const World, stream: u32) -> u32 {
    // SAFETY: the caller guarantees the handle is live.
    let Some(generated) = (unsafe { &*world }).generated() else {
        return 0;
    };
    let streams = &generated.streams;
    match stream {
        0 => streams.topography.state(),
        1 => streams.soils.state(),
        2 => streams.groundwater.state(),
        3 => streams.vegetation.state(),
        4 => streams.boundaries.state(),
        _ => 0,
    }
}

/// Runs a storm on a held world. Returns as `prism_flood_run` does.
///
/// # Safety
/// `world` must be live. `impervious` must be null or have one value per cell.
/// Outputs are as for `prism_flood_run`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_world_flood(
    world: *const World,
    rainfall_mm: f64,
    duration_hours: f64,
    saturation_factor: f64,
    impervious: *const f64,
    depth_out: *mut f64,
    totals_out: *mut f64,
) -> i32 {
    // SAFETY: the caller guarantees the handle is live.
    let world = unsafe { &*world };
    let count = world.terrain().grid.len();
    // SAFETY: the caller guarantees the length when it is not null.
    let impervious =
        (!impervious.is_null()).then(|| unsafe { slice::from_raw_parts(impervious, count) });
    let storm = Storm {
        rainfall_mm,
        duration_hours,
        saturation_factor,
    };
    // SAFETY: the caller guarantees both outputs.
    unsafe { finish_flood(world.flood(storm, impervious), depth_out, totals_out) }
}
