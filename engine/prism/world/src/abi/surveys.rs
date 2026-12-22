//! Climate and surveys of a cell.
//!
//! Each call writes its answer as numbers, in field order, and returns 0. It
//! returns `NOWHERE` for a cell that is not on the map. Lists of codes are sets
//! of bits. Outputs need `prism_survey_len` elements.

use std::slice;

use crate::climate::{LocalHeat, Scenario};
use crate::green::{Barrier, GreenCorridor, MAX_SAMPLE};
use crate::survey::PavingReading;
use crate::world::World;

/// Five counts, a length and four numbers per reconnection.
const SURVEY_LEN: usize = 6 + 4 * MAX_SAMPLE;
const NOWHERE: i32 = -1;
/// The question makes no sense, or the held data cannot answer it.
const NO_ANSWER: i32 = -2;

#[unsafe(no_mangle)]
pub extern "C" fn prism_survey_len() -> usize {
    SURVEY_LEN
}

/// # Safety
/// `out` needs `SURVEY_LEN` elements.
unsafe fn answer(out: *mut f64, values: impl IntoIterator<Item = f64>) -> i32 {
    // SAFETY: the caller guarantees the length.
    let out = unsafe { slice::from_raw_parts_mut(out, SURVEY_LEN) };
    for (slot, value) in out.iter_mut().zip(values) {
        *slot = value;
    }
    0
}

/// One flag per cell, or null for none.
///
/// # Safety
/// `flags` must be null or have one element per cell of the world.
unsafe fn cells<'a>(world: &World, flags: *const u8) -> &'a [u8] {
    if flags.is_null() {
        return &[];
    }
    // SAFETY: the caller guarantees the length.
    unsafe { slice::from_raw_parts(flags, world.terrain().grid.len()) }
}

fn is_set(flags: &[u8], cell: usize) -> bool {
    flags.get(cell).is_some_and(|flag| *flag != 0)
}

fn bits(codes: impl IntoIterator<Item = u8>) -> f64 {
    f64::from(codes.into_iter().fold(0_u32, |set, code| set | 1 << code))
}

/// Season and reference temperature.
///
/// # Safety
/// `world` must be live. See the module for `out`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_world_weather(
    world: *const World,
    tick: f64,
    wetness: f64,
    out: *mut f64,
) -> i32 {
    // SAFETY: the caller guarantees the handle is live.
    let Some(weather) = unsafe { &*world }.climate().weather(tick, wetness) else {
        return NO_ANSWER;
    };
    let values = [
        f64::from(weather.season as u8),
        weather.reference_temperature,
    ];
    // SAFETY: the caller guarantees the output.
    unsafe { answer(out, values) }
}

/// Target tick, warming, and the reference and air temperatures with it. The
/// inputs are the temperatures expected at the target tick without it.
///
/// # Safety
/// See the module for `out`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_climate_outlook(
    scenario: u32,
    anchor_tick: f64,
    years: f64,
    reference_temperature: f64,
    air_temperature: f64,
    out: *mut f64,
) -> i32 {
    let Some(outlook) =
        Scenario::from_code(scenario).and_then(|scenario| scenario.outlook(anchor_tick, years))
    else {
        return NO_ANSWER;
    };
    let values = [
        outlook.target_tick,
        outlook.warming,
        outlook.warm(reference_temperature),
        outlook.warm(air_temperature),
    ];
    // SAFETY: the caller guarantees the output.
    unsafe { answer(out, values) }
}

/// Cover offset, developed fraction and air temperature.
///
/// # Safety
/// `world` must be live. See `cells` for `developed` and the module for `out`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_world_heat(
    world: *const World,
    x: f64,
    y: f64,
    reference_temperature: f64,
    developed: *const u8,
    out: *mut f64,
) -> i32 {
    // SAFETY: the caller guarantees the handle is live.
    let world = unsafe { &*world };
    let Some(cell) = world.terrain().grid.cell_at(x, y) else {
        return NOWHERE;
    };
    // SAFETY: the caller guarantees the length.
    let developed = unsafe { cells(world, developed) };
    let LocalHeat {
        cover_offset,
        developed_fraction,
        air_temperature,
    } = world.heat_at(cell, reference_temperature, |near| is_set(developed, near));
    // SAFETY: the caller guarantees the output.
    unsafe { answer(out, [cover_offset, developed_fraction, air_temperature]) }
}

/// The counts, the number of reconnections, then the cell, barrier, patches and
/// restored cells of each. `barriers` holds `Barrier` codes, or 0 for none.
///
/// # Safety
/// `world` must be live. See `cells` for `barriers` and the module for `out`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_world_green_corridor(
    world: *const World,
    x: f64,
    y: f64,
    barriers: *const u8,
    out: *mut f64,
) -> i32 {
    // SAFETY: the caller guarantees the handle is live.
    let world = unsafe { &*world };
    let Some(cell) = world.terrain().grid.cell_at(x, y) else {
        return NOWHERE;
    };
    // SAFETY: the caller guarantees the length.
    let barriers = unsafe { cells(world, barriers) };
    let GreenCorridor {
        sampled_cells,
        green_cells,
        patches,
        largest_patch,
        selected_patch,
        reconnections,
    } = world.green_corridor_at(cell, |near| match barriers.get(near) {
        Some(1) => Some(Barrier::Road),
        Some(2) => Some(Barrier::Building),
        _ => None,
    });
    let counts = [
        sampled_cells,
        green_cells,
        patches,
        largest_patch,
        selected_patch,
        reconnections.len(),
    ];
    let points = reconnections.iter().flat_map(|point| {
        [
            point.cell,
            point.barrier as usize,
            point.patches_joined,
            point.restored_cells,
        ]
    });
    // SAFETY: the caller guarantees the output.
    unsafe {
        answer(
            out,
            counts.into_iter().chain(points).map(|count| count as f64),
        )
    }
}

/// Volume, dry cut depth, dry cut volume and `DigLimit` bits.
///
/// # Safety
/// `world` must be live. See the module for `out`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_world_ground_survey(
    world: *const World,
    x: f64,
    y: f64,
    out: *mut f64,
) -> i32 {
    // SAFETY: the caller guarantees the handle is live.
    let world = unsafe { &*world };
    let Some(cell) = world.terrain().grid.cell_at(x, y) else {
        return NOWHERE;
    };
    let Some(survey) = world.ground_survey(cell) else {
        return NO_ANSWER;
    };
    let values = [
        survey.volume_m3,
        survey.dry_cut_depth,
        survey.dry_cut_volume_m3,
        bits(survey.limits.into_iter().map(|limit| limit as u8)),
    ];
    // SAFETY: the caller guarantees the output.
    unsafe { answer(out, values) }
}

/// Watershed, next cell or -1, outlet, `OutletKind`, both areas, both lengths
/// and the number of channels.
///
/// # Safety
/// `world` must be live. See the module for `out`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_world_watershed_survey(
    world: *const World,
    x: f64,
    y: f64,
    out: *mut f64,
) -> i32 {
    // SAFETY: the caller guarantees the handle is live.
    let world = unsafe { &*world };
    let Some(cell) = world.terrain().grid.cell_at(x, y) else {
        return NOWHERE;
    };
    let Some(survey) = world.watershed_survey(cell) else {
        return NO_ANSWER;
    };
    let values = [
        survey.watershed as f64,
        survey.next.map_or(-1.0, |next| next as f64),
        survey.outlet as f64,
        f64::from(survey.outlet_kind as u8),
        survey.contributing_area_m2,
        survey.basin_area_m2,
        survey.downstream_meters,
        survey.channel_meters,
        survey.channels as f64,
    ];
    // SAFETY: the caller guarantees the output.
    unsafe { answer(out, values) }
}

/// Preparation multiplier, `Rejection` bits and `Constraint` bits.
///
/// # Safety
/// `world` must be live. See the module for `out`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_world_suitability(
    world: *const World,
    x: f64,
    y: f64,
    out: *mut f64,
) -> i32 {
    // SAFETY: the caller guarantees the handle is live.
    let world = unsafe { &*world };
    let Some(cell) = world.terrain().grid.cell_at(x, y) else {
        return NOWHERE;
    };
    let advice = world.suitability(cell);
    let values = [
        advice.preparation_multiplier,
        bits(advice.rejections.into_iter().map(|code| code as u8)),
        bits(advice.constraints.into_iter().map(|code| code as u8)),
    ];
    // SAFETY: the caller guarantees the output.
    unsafe { answer(out, values) }
}

/// Rainfall, then the readings now and as proposed. Returns a `PreviewError`
/// code if there are none.
///
/// # Safety
/// `world` must be live. See `cells` for `sealed` and the module for `out`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_world_preview_paving(
    world: *const World,
    x: f64,
    y: f64,
    rainfall_mm: f64,
    duration_hours: f64,
    proposed_percent: f64,
    sealed: *const u8,
    out: *mut f64,
) -> i32 {
    // SAFETY: the caller guarantees the handle is live.
    let world = unsafe { &*world };
    let Some(cell) = world.terrain().grid.cell_at(x, y) else {
        return NOWHERE;
    };
    // SAFETY: the caller guarantees the length.
    let sealed = unsafe { cells(world, sealed) };
    let preview = world.preview_paving(
        cell,
        rainfall_mm,
        duration_hours,
        proposed_percent,
        |other| is_set(sealed, other),
    );
    let preview = match preview {
        Ok(preview) => preview,
        Err(error) => return error as i32,
    };
    let values = std::iter::once(preview.rainfall_m3)
        .chain(reading(preview.current))
        .chain(reading(preview.proposed));
    // SAFETY: the caller guarantees the output.
    unsafe { answer(out, values) }
}

fn reading(reading: PavingReading) -> [f64; 7] {
    [
        reading.impervious_percent,
        reading.depth_meters,
        reading.infiltration_m3,
        reading.runoff_m3,
        reading.overbank_m3,
        reading.retained_m3,
        reading.exported_m3,
    ]
}
