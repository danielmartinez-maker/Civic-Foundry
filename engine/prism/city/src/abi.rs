//! Raw WebAssembly boundary of a city. Only this module has unsafe code.
//!
//! Buffers and worlds work as in `prism_world::abi`.

use std::collections::BTreeMap;
use std::{ptr, slice};

use prism_domain::cadastre::resurvey::SurveyRefusal;
use prism_domain::compat::city_save::{
    ByZone, SavedDevelopmentMarket, SavedPolicy, SavedPurpose, SavedQueued, SavedSignalTiming,
};
use prism_domain::economy::{SavedAccounts, SavedEconomy, SavedUnemployment};
use prism_domain::households::{SavedHouseholds, SavedHousing, SavedLifeCycle};
use prism_domain::js_math::is_safe_integer;
use prism_domain::obstructions::{SavedObstructions, SavedWear};
use prism_domain::parking::CurbRule;
use prism_domain::transit::{DepotKind, StopKind, TransitMode};
use prism_domain::travel::SavedTravel;
use prism_domain::world::raster::TerrainRaster;
use prism_world::terrain_generator::Preset;
use prism_world::world::World;
use serde::{Deserialize, Serialize};

use crate::building_types::{DEFINITIONS, TYPOLOGIES};
use crate::city::streets::{JunctionMarker, ResurfaceRefusal};
use crate::city::{
    Auction, BuildRoadRefusal, City, CityInput, ClearRefusal, Cleared, Conditions,
    IsolationRefusal, PlaceDepotRefusal, PlaceRefusal, PlaceUtilityRefusal, RenewalRefusal,
    RoundInput, ServiceInput, ServiceReview,
};
use crate::congestion::{Congestion, TrafficReport};
use crate::economy::labor::LaborReport;
use crate::economy::names::Number;
use crate::economy::{EconomyReport, FirmReport};
use crate::households::PeopleSummary;
use crate::junctions::{ControlRefusal, Queued, controllable};
use crate::land_prices::{LandPrices, LotConditions, LotPrices};
use crate::network::Network;
use crate::obstructions::{CrashMarker, Detour, WorkSite, WorksRefusal};
use crate::parking::CurbRefusal;
use crate::pavement::Resurfacing;
use crate::redevelopment::Redevelopment;
use crate::residents::{Affordability, HousingReport, Moves};
use crate::roads::{RoadKind, RoadRefusal};
use crate::service_reports::ClosingRefusal;
use crate::services::{DEPARTMENTS, Department, ServiceKind};
use crate::signals::{Control, SignalTiming};
use crate::traffic::Trip;
use crate::transit::StopsRefusal;
use crate::travel::TravelReport;
use crate::upkeep::{Asset, Operation, RenewalQuote};
use crate::utilities::UtilityKind;
use crate::zones::ZoneKind;
use crate::zoning_rules::DISTRICTS;

/// Not a kind of road, zone, utility or service.
const UNKNOWN_KIND: i32 = -1;
const PROTECTED_PARCEL: i32 = 7;
const SURVEY_FAILED: i32 = 8;
const NO_ROUTE: i32 = -1;

fn hand_out(city: Option<City>) -> *mut City {
    city.map_or(ptr::null_mut(), |city| Box::into_raw(Box::new(city)))
}

/// The city that players start with, or the one with people in it. Returns null if that
/// fails.
#[unsafe(no_mangle)]
pub extern "C" fn prism_city_scenario(is_living: bool) -> *mut City {
    let city = if is_living {
        City::living()
    } else {
        City::starter()
    };
    hand_out(city.ok())
}

/// An empty city on a map. `preset` is as for `prism_world_generate`. Returns null if there
/// can be no such map.
#[unsafe(no_mangle)]
pub extern "C" fn prism_city_found(
    seed: u32,
    width: usize,
    height: usize,
    preset: u32,
    funds: f64,
) -> *mut City {
    let world = Preset::from_code(preset)
        .and_then(|preset| World::generate(seed, width, height, 30.0, preset).ok());
    hand_out(world.and_then(|world| City::found(&world, funds).ok()))
}

/// An empty city on a player's own map, from UTF-8 JSON. Returns null if the map is not
/// valid.
///
/// # Safety
/// `text` must point to `length` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_import(text: *const u8, length: usize) -> *mut City {
    // SAFETY: the caller guarantees the bytes.
    let raster = TerrainRaster::parse(unsafe { slice::from_raw_parts(text, length) });
    hand_out(raster.ok().and_then(|it| City::found_on_import(&it).ok()))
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

/// The zone of each cell, row by row, as `ZoneKind` codes or 0 for none. Needs
/// one element per cell of the city's world.
///
/// # Safety
/// `city` must be live and `out` large enough.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_zones(city: *const City, out: *mut u8) {
    // SAFETY: the caller guarantees the handle is live.
    let cells = unsafe { &*city }.zones().cells();
    // SAFETY: the caller guarantees the length.
    let out = unsafe { slice::from_raw_parts_mut(out, cells.len()) };
    for (slot, zone) in out.iter_mut().zip(cells) {
        *slot = zone.map_or(0, |kind| kind as u8);
    }
}

/// Hands over a value as UTF-8 JSON.
///
/// # Safety
/// `length_out` must be writable.
unsafe fn write_text(value: &impl Serialize, length_out: *mut usize) -> *mut u8 {
    let text = serde_json::to_vec(value)
        .expect("only plain data is handed over")
        .into_boxed_slice();
    // SAFETY: the caller guarantees the output.
    unsafe { length_out.write(text.len()) };
    Box::into_raw(text).cast()
}

/// The parcels as UTF-8 JSON, as in a save's `urbanFabric`. Writes the length
/// in bytes. Free the text with `prism_city_text_free`.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_parcels(city: *const City, length_out: *mut usize) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let parcels = unsafe { &*city }.parcels().snapshot();
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&parcels, length_out) }
}

/// Lots, buildings on lots, and buildings on parcels as text like
/// `prism_city_parcels`. Lots are lists of a cell, a zone and the cell of a road.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_buildings(
    city: *const City,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let lots: Vec<_> = city
        .lots()
        .into_iter()
        .map(|lot| (lot.cell, lot.zone, lot.road))
        .collect();
    let buildings = city.buildings();
    let on_lots = buildings.saved_on_lots(city.world.terrain().grid.width);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&(lots, on_lots, buildings.standing()), length_out) }
}

/// What could be built on a parcel under a district, both given by position, as
/// text like `prism_city_parcels`: a `zoning_rules::Envelope` and a list of
/// `massing::Candidate`. Null if there is no such parcel or district, or its
/// outline is invalid.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_building_options(
    city: *const City,
    parcel: usize,
    district: usize,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let options = DISTRICTS
        .get(district)
        .and_then(|district| city.building_options(parcel, district));
    match options {
        // SAFETY: the caller guarantees the output.
        Some(Ok(options)) => unsafe { write_text(&options, length_out) },
        _ => ptr::null_mut(),
    }
}

/// The kinds of buildings, `building_types::Definition` and `Typology`, as text
/// like `prism_city_parcels`.
///
/// # Safety
/// `length_out` must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_building_types(length_out: *mut usize) -> *mut u8 {
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&(&DEFINITIONS, &TYPOLOGIES), length_out) }
}

/// # Safety
/// `text` and `length` must come from one call of this module, and be freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_text_free(text: *mut u8, length: usize) {
    // SAFETY: the caller hands back a boxed slice of this length.
    drop(unsafe { Box::from_raw(ptr::slice_from_raw_parts_mut(text, length)) });
}

/// # Safety
/// `cells` must hold `2 * count` readable elements.
unsafe fn read_cells(cells: *const f64, count: usize) -> Vec<(f64, f64)> {
    // SAFETY: the caller guarantees the length. A pair has the layout of `[f64; 2]`.
    unsafe { slice::from_raw_parts(cells.cast::<[f64; 2]>(), count) }
        .iter()
        .map(|&[x, y]| (x, y))
        .collect()
}

fn survey_code(refusal: &SurveyRefusal) -> i32 {
    match refusal {
        SurveyRefusal::ProtectedParcel => PROTECTED_PARCEL,
        SurveyRefusal::Invalid(_) => SURVEY_FAILED,
    }
}

/// Builds a road along `cells` pairs of coordinates. Returns 0, or why not: 1 to
/// 5 in the order of `RoadRefusal`, 6 if something is in the way, 7 if a
/// protected parcel would change, 8 if the parcels cannot be made. Writes the
/// cost, which is 0 unless the road was built or only money was missing.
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
    // SAFETY: the caller guarantees the length.
    let path = unsafe { read_cells(path, cells) };
    // SAFETY: the caller guarantees the handle is live and unshared.
    let (code, cost) = match unsafe { &mut *city }.build_road(&path, kind) {
        Ok(cost) => (0, cost),
        Err(BuildRoadRefusal::Road(refusal)) => match refusal {
            RoadRefusal::EmptyPath => (1, 0.0),
            RoadRefusal::RepeatedCell => (2, 0.0),
            RoadRefusal::Unbuildable => (3, 0.0),
            RoadRefusal::AlreadyThere => (4, 0.0),
            RoadRefusal::InsufficientFunds { cost } => (5, cost),
        },
        Err(BuildRoadRefusal::Occupied) => (6, 0.0),
        Err(BuildRoadRefusal::Survey(refusal)) => (survey_code(&refusal), 0.0),
    };
    // SAFETY: the caller guarantees the output.
    unsafe { cost_out.write(cost) };
    code
}

/// Zones `count` pairs of coordinates where that is possible. Returns 0 and
/// writes how many were, or 7 or 8 as for a road, or -1 for an unknown zone.
///
/// # Safety
/// `city` must be live and unshared, `cells` hold `2 * count` elements, and
/// `painted_out` be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_paint_zone(
    city: *mut City,
    cells: *const f64,
    count: usize,
    kind: u32,
    painted_out: *mut f64,
) -> i32 {
    let Some(kind) = ZoneKind::from_code(kind) else {
        return UNKNOWN_KIND;
    };
    // SAFETY: the caller guarantees the length.
    let cells = unsafe { read_cells(cells, count) };
    // SAFETY: the caller guarantees the handle is live and unshared.
    match unsafe { &mut *city }.paint_zone(&cells, kind) {
        Ok(painted) => {
            // SAFETY: the caller guarantees the output.
            unsafe { painted_out.write(painted as f64) };
            0
        }
        Err(refusal) => survey_code(&refusal),
    }
}

/// Bulldozes what is at these coordinates. Returns 1 for a road, 2 for a zone,
/// 3 for a building, 0 if there was nothing, -2 if something needs the
/// road, or -7 or -8 for reasons 7 or 8 of building a road.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_clear(city: *mut City, x: f64, y: f64) -> i32 {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    clearing(city, x, y, City::clear)
}

/// Bulldozes what is at these coordinates, as `prism_city_clear`. Those who lose their
/// home look for another at once.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_tear_down(city: *mut City, x: f64, y: f64) -> i32 {
    // SAFETY: the caller guarantees the handle is live and unshared.
    clearing(unsafe { &mut *city }, x, y, City::tear_down)
}

fn clearing(
    city: &mut City,
    x: f64,
    y: f64,
    clear: impl Fn(&mut City, usize) -> Result<Cleared, ClearRefusal>,
) -> i32 {
    let Some(cell) = city.world.terrain().grid.cell_at(x, y) else {
        return 0;
    };
    match clear(city, cell) {
        Ok(Cleared::Road(_)) => 1,
        Ok(Cleared::Zone(_)) => 2,
        Ok(Cleared::Building(_)) => 3,
        Err(ClearRefusal::Nothing) => 0,
        Err(ClearRefusal::RequiredFrontage) => -2,
        Err(ClearRefusal::Survey(refusal)) => -survey_code(&refusal),
    }
}

/// Builds a utility, as a `UtilityKind` code. Returns 0, -1 for an unknown kind,
/// or why not, from 1 in the order of `PlaceUtilityRefusal`.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_place_utility(
    city: *mut City,
    kind: u32,
    x: f64,
    y: f64,
) -> i32 {
    let Some(kind) = UtilityKind::from_code(kind) else {
        return UNKNOWN_KIND;
    };
    // SAFETY: the caller guarantees the handle is live and unshared.
    match unsafe { &mut *city }.place_utility(kind, x, y) {
        Ok(()) => 0,
        Err(PlaceUtilityRefusal::Zoned) => 1,
        Err(PlaceUtilityRefusal::Occupied) => 2,
        Err(PlaceUtilityRefusal::NoNamesLeft) => 3,
        Err(PlaceUtilityRefusal::Unbuildable) => 4,
        Err(PlaceUtilityRefusal::OnRoad) => 5,
        Err(PlaceUtilityRefusal::Taken) => 6,
        Err(PlaceUtilityRefusal::NoRoadBeside) => 7,
        Err(PlaceUtilityRefusal::InsufficientFunds) => 8,
    }
}

/// Decides whether the power station at these coordinates keeps its spare power.
/// Returns 0, 1 if there is none, or 2 if it could not send any elsewhere.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_isolate_station(
    city: *mut City,
    x: f64,
    y: f64,
    isolated: bool,
) -> i32 {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    let result = match city.world.terrain().grid.cell_at(x, y) {
        Some(cell) => city.isolate_station(cell, isolated),
        None => Err(IsolationRefusal::NoStation),
    };
    match result {
        Ok(()) => 0,
        Err(IsolationRefusal::NoStation) => 1,
        Err(IsolationRefusal::NothingToIsolate) => 2,
    }
}

/// Runs the utilities at a tick, and hands over a `city::UtilityPass` as text
/// like `prism_city_parcels`. Null unless the tick is whole and not negative.
///
/// # Safety
/// `city` must be live and unshared, and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_run_utilities(
    city: *mut City,
    tick: f64,
    length_out: *mut usize,
) -> *mut u8 {
    if !is_safe_integer(tick) || tick < 0.0 {
        return ptr::null_mut();
    }
    // SAFETY: the caller guarantees the handle is live and unshared.
    let pass = unsafe { &mut *city }.run_utilities(tick as u64);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&pass, length_out) }
}

/// The utilities, their levels and their isolation, a `SavedUtilities`, as text
/// like `prism_city_parcels`.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_utilities(
    city: *const City,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let saved = city.utilities().saved(&city.world.terrain().grid);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&saved, length_out) }
}

/// The whole city as a save that the game can load, a `SaveFile`, as text like
/// `prism_city_parcels`.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_save(city: *const City, length_out: *mut usize) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let save = unsafe { &*city }.saved();
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&save, length_out) }
}

/// Opens a service facility, as a `ServiceKind` code. Returns 0, -1 for an
/// unknown kind, or why not, from 1 in the order of `PlaceRefusal`.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_place_service(
    city: *mut City,
    kind: u32,
    x: f64,
    y: f64,
) -> i32 {
    let Some(kind) = ServiceKind::from_code(kind) else {
        return UNKNOWN_KIND;
    };
    // SAFETY: the caller guarantees the handle is live and unshared.
    match unsafe { &mut *city }.place_service(kind, x, y) {
        Ok(()) => 0,
        Err(refusal) => place_code(refusal),
    }
}

fn place_code(refusal: PlaceRefusal) -> i32 {
    match refusal {
        PlaceRefusal::NoNamesLeft => 1,
        PlaceRefusal::Unbuildable => 2,
        PlaceRefusal::OnRoad => 3,
        PlaceRefusal::Occupied => 4,
        PlaceRefusal::NoRoadBeside => 5,
        PlaceRefusal::InsufficientFunds => 6,
    }
}

/// Builds a stop: 0 on the street, or 1 for a metro station. Returns 0, -1 for an
/// unknown kind, or why not, from 1 in the order of `PlaceRefusal`.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_place_stop(city: *mut City, kind: u32, x: f64, y: f64) -> i32 {
    let kind = match kind {
        0 => StopKind::SurfaceStop,
        1 => StopKind::MetroStation,
        _ => return UNKNOWN_KIND,
    };
    // SAFETY: the caller guarantees the handle is live and unshared.
    match unsafe { &mut *city }.place_stop(kind, x, y) {
        Ok(()) => 0,
        Err(refusal) => place_code(refusal),
    }
}

/// Builds a depot: 0 for buses, or 1 for trains. Returns as `prism_city_place_stop`,
/// or 7 on a zone, or 8 if too little money would be left for other things.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_place_depot(city: *mut City, kind: u32, x: f64, y: f64) -> i32 {
    let kind = match kind {
        0 => DepotKind::BusDepot,
        1 => DepotKind::RailYard,
        _ => return UNKNOWN_KIND,
    };
    // SAFETY: the caller guarantees the handle is live and unshared.
    match unsafe { &mut *city }.place_depot(kind, x, y) {
        Ok(()) => 0,
        Err(PlaceDepotRefusal::Place(refusal)) => place_code(refusal),
        Err(PlaceDepotRefusal::Zoned) => 7,
        Err(PlaceDepotRefusal::NoReserve) => 8,
    }
}

/// Makes a line: 0 for buses, 1 for BRT, 2 for trams or 3 for the metro. Returns its
/// number, or 0 if there is none left or the mode is unknown. The name is UTF-8.
///
/// # Safety
/// `city` must be live and unshared, and `name` point to `length` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_create_line(
    city: *mut City,
    mode: u32,
    name: *const u8,
    length: usize,
) -> f64 {
    let mode = match mode {
        0 => TransitMode::Bus,
        1 => TransitMode::Brt,
        2 => TransitMode::Tram,
        3 => TransitMode::Metro,
        _ => return 0.0,
    };
    // SAFETY: the caller guarantees the bytes.
    let name = String::from_utf8_lossy(unsafe { slice::from_raw_parts(name, length) });
    // SAFETY: the caller guarantees the handle is live and unshared.
    let line = unsafe { &mut *city }.transit_mut().create_line(mode, &name);
    line.map_or(0.0, |line| line.0 as f64)
}

/// Sends a line by some stops, all given by their numbers. Returns 0, or why not,
/// from 1 in the order of `StopsRefusal`.
///
/// # Safety
/// `city` must be live and unshared, and `stops` point to `count` readable numbers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_set_line_stops(
    city: *mut City,
    line: f64,
    stops: *const f64,
    count: usize,
) -> i32 {
    // SAFETY: the caller guarantees the numbers.
    let stops = unsafe { slice::from_raw_parts(stops, count) };
    let stops: Vec<_> = stops.iter().map(|&stop| Number(stop as u64)).collect();
    // SAFETY: the caller guarantees the handle is live and unshared.
    match unsafe { &mut *city }.set_line_stops(Number(line as u64), &stops) {
        Ok(()) => 0,
        Err(StopsRefusal::NoLine) => 1,
        Err(StopsRefusal::TooFew) => 2,
        Err(StopsRefusal::Twice) => 3,
        Err(StopsRefusal::NoStop) => 4,
        Err(StopsRefusal::WrongKind) => 5,
    }
}

/// Changes a line: 0 for the ticks between departures, 1 for the fare, 2 for the most
/// vehicles, or 3 to start or stop it. Returns the value it has then, or NaN if there
/// is no such line or setting.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_set_line(
    city: *mut City,
    line: f64,
    setting: u32,
    value: f64,
) -> f64 {
    let line = Number(line as u64);
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    let tick = city.tick;
    let transit = city.transit_mut();
    let set = match setting {
        0 => transit.set_headway(line, value).map(|ticks| ticks as f64),
        1 => transit.set_fare(line, value),
        2 => transit
            .set_fleet_limit(line, value)
            .map(|count| count as f64),
        3 => transit
            .set_enabled(line, value != 0.0, tick)
            .map(|is_enabled| f64::from(u8::from(is_enabled))),
        _ => None,
    };
    set.unwrap_or(f64::NAN)
}

/// Lets people wait for a line, as a `SavedCohort` in JSON. Returns whether they and
/// what they refer to are valid.
///
/// # Safety
/// `city` must be live and unshared, and `cohort` point to `length` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_queue_passengers(
    city: *mut City,
    cohort: *const u8,
    length: usize,
) -> bool {
    // SAFETY: the caller guarantees the bytes.
    let cohort = serde_json::from_slice(unsafe { slice::from_raw_parts(cohort, length) });
    // SAFETY: the caller guarantees the handle is live and unshared.
    cohort.is_ok_and(|cohort| unsafe { &mut *city }.queue_passengers(cohort))
}

/// Moves the clock to a tick, then runs all lines. Returns whether the tick is valid.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_step_transit(city: *mut City, tick: f64) -> bool {
    if !is_safe_integer(tick) || tick < 0.0 {
        return false;
    }
    // SAFETY: the caller guarantees the handle is live and unshared.
    unsafe { &mut *city }.step_transit(tick as u64);
    true
}

/// A `SavedTransit`, as text like `prism_city_parcels`.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_transit(city: *const City, length_out: *mut usize) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let transit = unsafe { &*city }.saved_transit();
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&transit, length_out) }
}

/// Moves the clock to a tick, then lets cars park and leave. Returns whether the tick
/// is valid.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_advance_parking(city: *mut City, tick: f64) -> bool {
    if !is_safe_integer(tick) || tick < 0.0 {
        return false;
    }
    // SAFETY: the caller guarantees the handle is live and unshared.
    unsafe { &mut *city }.advance_parking(tick as u64);
    true
}

/// Multiplies what all parking costs. Returns whether the rate is valid.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_set_meter_rate(city: *mut City, rate: f64) -> bool {
    // SAFETY: the caller guarantees the handle is live and unshared.
    unsafe { &mut *city }.set_meter_rate(rate).is_ok()
}

/// Sets the rule for the kerb along the road at these coordinates, or that of the
/// buildings for `null`. The rule is JSON text. Returns 0, or why not: 1 if there is no
/// road, 2 along arterials, or 3 for an unknown rule.
///
/// # Safety
/// `city` must be live and unshared, and `rule` point to `length` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_set_curb_rule(
    city: *mut City,
    x: f64,
    y: f64,
    rule: *const u8,
    length: usize,
) -> i32 {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    // SAFETY: the caller guarantees the bytes.
    let rule =
        serde_json::from_slice::<Option<CurbRule>>(unsafe { slice::from_raw_parts(rule, length) });
    let cell = city.world.terrain().grid.cell_at(x, y);
    let cell = cell.filter(|&cell| city.roads().cells()[cell].is_some());
    let (Some(cell), Ok(rule)) = (cell, &rule) else {
        return if cell.is_none() { 1 } else { 3 };
    };
    match city.set_curb_rule(cell, *rule) {
        Ok(()) => 0,
        Err(CurbRefusal::NoRoad) => 1,
        Err(CurbRefusal::Arterial) => 2,
    }
}

/// Writes what a driver finds at the building on a cell: the free places, the price and
/// the ticks to find one. Returns false if parking there has no limits.
///
/// # Safety
/// `city` must be live, `cell` on the map, and `supply` point to 3 writable numbers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_parking_supply(
    city: *const City,
    cell: usize,
    supply: *mut f64,
) -> bool {
    // SAFETY: the caller guarantees the handle is live.
    let Some(found) = unsafe { &*city }.parking_supply(cell) else {
        return false;
    };
    // SAFETY: the caller guarantees the output.
    let supply = unsafe { slice::from_raw_parts_mut(supply, 3) };
    supply.copy_from_slice(&[found.available as f64, found.price, found.search_ticks]);
    true
}

/// Keeps a place at the building on a cell for the car of a trip, which is UTF-8.
/// Returns whether there is one.
///
/// # Safety
/// `city` must be live and unshared, `cell` on the map, and `trip` point to `length`
/// readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_reserve_parking(
    city: *mut City,
    cell: usize,
    trip: *const u8,
    length: usize,
) -> bool {
    // SAFETY: the caller guarantees the bytes.
    let trip = String::from_utf8_lossy(unsafe { slice::from_raw_parts(trip, length) });
    // SAFETY: the caller guarantees the handle is live and unshared.
    unsafe { &mut *city }.reserve_parking(cell, &trip)
}

/// A `SavedParking`, as text like `prism_city_parcels`.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_parking(city: *const City, length_out: *mut usize) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let parking = unsafe { &*city }.saved_parking();
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&parking, length_out) }
}

/// Moves the clock to a tick, then lets cars park and leave, wears streets down, lets
/// crashes happen, and works out how long streets take now. Returns whether the tick is
/// valid.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_prepare_streets(city: *mut City, tick: f64) -> bool {
    if !is_safe_integer(tick) || tick < 0.0 {
        return false;
    }
    // SAFETY: the caller guarantees the handle is live and unshared.
    unsafe { &mut *city }.prepare_streets(tick as u64);
    true
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StreetsView {
    incidents: SavedObstructions,
    pavement_wear: Vec<SavedWear>,
    /// How long each carriageway takes, in ticks, or null if it is closed.
    costs: Vec<f64>,
    junctions: Vec<JunctionMarker>,
    crashes: Vec<CrashMarker>,
    next_road_works_end: Option<u64>,
}

/// The state of the streets, as text like `prism_city_parcels`.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_streets(city: *const City, length_out: *mut usize) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let view = StreetsView {
        incidents: city.saved_obstructions(),
        pavement_wear: city.saved_wear(),
        costs: city.street_costs().to_vec(),
        junctions: city.junction_markers(),
        crashes: city.crash_markers(),
        next_road_works_end: city.next_works_end(),
    };
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&view, length_out) }
}

#[derive(Serialize)]
struct StreetsAt {
    pavement: Option<Resurfacing>,
    works: Vec<WorksAt>,
}

#[derive(Serialize)]
struct WorksAt {
    #[serde(flatten)]
    site: WorkSite,
    /// The ways around that street, there and back.
    detours: Option<[Detour; 2]>,
}

/// What can be done to the streets at a cell, as text like `prism_city_parcels`, or null
/// if the cell is off the map.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_streets_at(
    city: *const City,
    x: f64,
    y: f64,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let grid = &city.world.terrain().grid;
    let Some(cell) = grid.cell_at(x, y) else {
        return ptr::null_mut();
    };
    let sites = city.work_sites(cell).into_iter();
    let view = StreetsAt {
        pavement: city.resurfacing(cell),
        works: sites
            .map(|site| WorksAt {
                detours: city.detours([cell, site.x + site.y * grid.width]),
                site,
            })
            .collect(),
    };
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&view, length_out) }
}

/// Makes the streets at a cell as new. Returns 0 and writes the cost, or 1 if there are
/// none, 2 if they are not worn, or 3 if the money is not there for the cost.
///
/// # Safety
/// `city` must be live and unshared, and `cost_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_resurface(
    city: *mut City,
    x: f64,
    y: f64,
    cost_out: *mut u32,
) -> i32 {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    let cell = city.world.terrain().grid.cell_at(x, y);
    let result = cell.map_or(Err(ResurfaceRefusal::NoStreets), |cell| {
        city.resurface(cell)
    });
    let (code, cost) = match result {
        Ok(cost) => (0, cost),
        Err(ResurfaceRefusal::NoStreets) => (1, 0),
        Err(ResurfaceRefusal::NotWorn) => (2, 0),
        Err(ResurfaceRefusal::InsufficientFunds { cost }) => (3, cost),
    };
    // SAFETY: the caller guarantees the output.
    unsafe { cost_out.write(cost) };
    code
}

/// Starts road works between two cells for some ticks, or stops them if `duration` is not
/// a number. Returns 0, or why not, as in `WorksRefusal`.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_set_road_works(
    city: *mut City,
    x: f64,
    y: f64,
    to_x: f64,
    to_y: f64,
    duration: f64,
) -> i32 {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    let grid = &city.world.terrain().grid;
    let cells = [grid.cell_at(x, y), grid.cell_at(to_x, to_y)];
    let [Some(from), Some(to)] = cells else {
        return WorksRefusal::NoStreet as i32;
    };
    let duration = (!duration.is_nan()).then_some(duration);
    match city.set_road_works([from, to], duration) {
        Ok(()) => 0,
        Err(refusal) => refusal as i32,
    }
}

/// Moves the clock to a tick, then runs transit and sends people on trips. Returns whether
/// the tick is valid.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_step_travel(city: *mut City, tick: f64) -> bool {
    if !is_safe_integer(tick) || tick < 0.0 {
        return false;
    }
    // SAFETY: the caller guarantees the handle is live and unshared.
    unsafe { &mut *city }.step_travel(tick as u64);
    true
}

#[derive(Serialize)]
struct TravelView<'a> {
    saved: SavedTravel,
    report: &'a TravelReport,
    journeys: Vec<JourneyView<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JourneyView<'a> {
    trip: u64,
    /// The cells of the buildings.
    origin: usize,
    destination: usize,
    purpose: SavedPurpose,
    departed: u64,
    is_cycling: bool,
    weight: f64,
    cells: &'a [usize],
}

/// How people travel, as a `TravelView`, as text like `prism_city_parcels`.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_travel(city: *const City, length_out: *mut usize) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let journeys = city.street_journeys().iter().map(|journey| JourneyView {
        trip: journey.trip,
        origin: journey.origin,
        destination: journey.destination,
        purpose: journey.purpose.into(),
        departed: journey.departed,
        is_cycling: journey.is_cycling,
        weight: journey.weight,
        cells: &journey.cells,
    });
    let view = TravelView {
        saved: city.saved_travel(),
        report: city.travel_report(),
        journeys: journeys.collect(),
    };
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&view, length_out) }
}

/// Writes what transit cost and earned since this was last asked.
///
/// # Safety
/// `city` must be live and unshared, and `out` have room for two numbers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_settle_transit(city: *mut City, out: *mut f64) {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let amounts = unsafe { &mut *city }.settle_transit();
    // SAFETY: the caller guarantees the room.
    unsafe { out.cast::<[f64; 2]>().write(amounts) };
}

/// Sets the budget of a department, as a `Department` code, in percent. Returns
/// it within the limits, or NaN for an unknown department.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_set_funding(
    city: *mut City,
    department: u32,
    percent: f64,
) -> f64 {
    let Some(department) = Department::from_code(department) else {
        return f64::NAN;
    };
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    city.set_funding(department, percent)
}

/// Sets the share of the services' running costs that the city could pay.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_set_payment_ratio(city: *mut City, ratio: f64) {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    city.set_payment_ratio(ratio);
}

/// Runs the services at a tick. Returns 1 if there was a shift, 0 if not, or -1
/// unless all numbers are whole and not negative.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_run_services(
    city: *mut City,
    tick: f64,
    unemployed: f64,
    residents: f64,
) -> i32 {
    let numbers = [tick, unemployed, residents];
    if !numbers.iter().all(|&n| is_safe_integer(n) && n >= 0.0) {
        return -1;
    }
    let [tick, unemployed, residents] = numbers.map(|number| number as u64);
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    i32::from(city.run_services(tick, unemployed, residents))
}

/// Brings waste to the facility at these coordinates. Returns whether it took it.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_deliver_waste(
    city: *mut City,
    x: f64,
    y: f64,
    amount: f64,
) -> bool {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    service_at(city, x, y).is_some_and(|at| city.services_mut().deliver_waste(at, amount))
}

/// Works through waste for one tick, and returns how much is gone for good.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_process_waste(city: *mut City) -> f64 {
    // SAFETY: the caller guarantees the handle is live and unshared.
    unsafe { &mut *city }.services_mut().process_waste()
}

/// Brings a patient to the facility at these coordinates, at the city's tick.
/// Returns whether it took them.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_admit_patient(
    city: *mut City,
    x: f64,
    y: f64,
    severity: f64,
) -> bool {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    let tick = city.tick;
    !severity.is_nan()
        && service_at(city, x, y).is_some_and(|at| {
            let services = city.services_mut();
            services.admit_from_ambulance(at, tick, severity)
        })
}

/// Renews a building or fleet for the quote that is given as JSON text. Returns
/// the cost, or below 0 why not, from -1 in the order of `RenewalRefusal`, and -5
/// if the text is not a quote.
///
/// # Safety
/// `city` must be live and unshared, and `quote` point to `length` readable
/// bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_renew_service(
    city: *mut City,
    quote: *const u8,
    length: usize,
) -> f64 {
    // SAFETY: the caller guarantees the bytes.
    let quote = unsafe { slice::from_raw_parts(quote, length) };
    let Ok(quote) = serde_json::from_slice(quote) else {
        return -5.0;
    };
    // SAFETY: the caller guarantees the handle is live and unshared.
    match unsafe { &mut *city }.renew_service(&quote) {
        Ok(cost) => cost,
        Err(RenewalRefusal::Unavailable) => -1.0,
        Err(RenewalRefusal::NotNeeded) => -2.0,
        Err(RenewalRefusal::QuoteChanged) => -3.0,
        Err(RenewalRefusal::InsufficientFunds) => -4.0,
    }
}

/// Closes the landfill with this name. Returns 0, or a `ClosingRefusal` counted from
/// 1, or -1 if the name is not text.
///
/// # Safety
/// `city` must be live and unshared, and `name` point to `length` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_close_landfill(
    city: *mut City,
    name: *const u8,
    length: usize,
) -> i32 {
    // SAFETY: the caller guarantees the bytes.
    let name = unsafe { slice::from_raw_parts(name, length) };
    let Ok(name) = std::str::from_utf8(name) else {
        return -1;
    };
    // SAFETY: the caller guarantees the handle is live and unshared.
    match unsafe { &mut *city }.close_landfill(name) {
        Ok(()) => 0,
        Err(ClosingRefusal::Unavailable) => 1,
        Err(ClosingRefusal::HoldsWaste) => 2,
        Err(ClosingRefusal::TruckIsOut) => 3,
        Err(ClosingRefusal::NamedByCall) => 4,
        Err(ClosingRefusal::NoReplacement) => 5,
    }
}

/// The `Renewals` of the district with this name, or of the whole city if the name is
/// empty, as text like `prism_city_parcels`. Null if the name is not text.
///
/// # Safety
/// `city` must be live, `district` point to `length` readable bytes, and
/// `length_out` be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_renewals(
    city: *const City,
    district: *const u8,
    length: usize,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the bytes.
    let district = unsafe { slice::from_raw_parts(district, length) };
    let Ok(district) = std::str::from_utf8(district) else {
        return ptr::null_mut();
    };
    let district = Some(district).filter(|name| !name.is_empty());
    // SAFETY: the caller guarantees the handle is live.
    let renewals = unsafe { &*city }.renewals(district);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&renewals, length_out) }
}

/// A list of `DistrictReport`, as text like `prism_city_parcels`.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_district_reports(
    city: *const City,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let reports = unsafe { &*city }.district_reports();
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&reports, length_out) }
}

/// The services as saved, a `SavedServices`, as text like `prism_city_parcels`.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_services(city: *const City, length_out: *mut usize) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let saved = city.services().saved(&city.world.terrain().grid);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&saved, length_out) }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ServiceReport<'a> {
    facilities: Vec<FacilityReport<'a>>,
    /// In the order of `DEPARTMENTS`.
    departments: Vec<DepartmentReport>,
    queued_waste: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FacilityReport<'a> {
    id: &'a str,
    #[serde(flatten)]
    operation: Operation,
    beds: u64,
    occupied_beds: u64,
    waiting_patients: u64,
    building_renewal: Option<RenewalQuote>,
    fleet_renewal: Option<RenewalQuote>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DepartmentReport {
    effectiveness: f64,
    operating_cost: f64,
}

/// How well the services work, as text like `prism_city_parcels`. Facilities are
/// in the order they were built.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_service_report(
    city: *const City,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let services = unsafe { &*city }.services();
    let facility = |at: usize| {
        let service = &services.list()[at];
        let (occupied_beds, waiting_patients) = services.patients().at(at);
        FacilityReport {
            id: &service.id,
            operation: service.operation(),
            beds: services.beds(at),
            occupied_beds,
            waiting_patients,
            building_renewal: service.renewal(Asset::Building),
            fleet_renewal: service.renewal(Asset::Fleet),
        }
    };
    let report = ServiceReport {
        facilities: (0..services.list().len()).map(facility).collect(),
        departments: DEPARTMENTS
            .iter()
            .map(|&department| DepartmentReport {
                effectiveness: services.effectiveness(department),
                operating_cost: services.operating_cost(department),
            })
            .collect(),
        queued_waste: services.waste().queued(),
    };
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&report, length_out) }
}

fn service_at(city: &City, x: f64, y: f64) -> Option<usize> {
    let cell = city.world.terrain().grid.cell_at(x, y)?;
    city.services().at(cell)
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

/// Gives a junction at these coordinates stops (0) or signals (1). Returns 0, or
/// a `ControlRefusal` from 1, or -1 if the control is unknown.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_set_junction_control(
    city: *mut City,
    x: f64,
    y: f64,
    control: u32,
) -> i32 {
    let control = match control {
        0 => Control::Stop,
        1 => Control::Signal,
        _ => return UNKNOWN_KIND,
    };
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    control_code(match city.world.terrain().grid.cell_at(x, y) {
        Some(cell) => city.set_junction_control(cell, control),
        None => Err(ControlRefusal::NoJunction),
    })
}

/// Times the signals of the junction at these coordinates by a
/// `SavedSignalTiming`, given as JSON text, or as usual for `null`. Returns 0, or
/// a `ControlRefusal` from 1, or 3 if the timing is invalid.
///
/// # Safety
/// `city` must be live and unshared, and `timing` point to `length` readable
/// bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_set_signal_timing(
    city: *mut City,
    x: f64,
    y: f64,
    timing: *const u8,
    length: usize,
) -> i32 {
    // SAFETY: the caller guarantees the bytes.
    let timing = unsafe { slice::from_raw_parts(timing, length) };
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    let cell = match city.world.terrain().grid.cell_at(x, y) {
        Some(cell) => controllable(city.network(), cell).map(|()| cell),
        None => Err(ControlRefusal::NoJunction),
    };
    let cell = match cell {
        Ok(cell) => cell,
        refused => return control_code(refused.map(|_| ())),
    };
    let timing = serde_json::from_slice::<Option<SavedSignalTiming>>(timing)
        .ok()
        .and_then(|timing| timing.map(SignalTiming::try_from).transpose().ok());
    match timing {
        Some(timing) => control_code(city.set_signal_timing(cell, timing)),
        None => 3,
    }
}

fn control_code(result: Result<(), ControlRefusal>) -> i32 {
    match result {
        Ok(()) => 0,
        Err(ControlRefusal::NoJunction) => 1,
        Err(ControlRefusal::TooFewStreets) => 2,
    }
}

/// Lets a vehicle, a `SavedQueued` as JSON text, wait to make a turn. Returns
/// whether the turn and the vehicle are valid.
///
/// # Safety
/// `city` must be live and unshared, and `vehicle` point to `length` readable
/// bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_enqueue_vehicle(
    city: *mut City,
    turn: usize,
    vehicle: *const u8,
    length: usize,
) -> bool {
    // SAFETY: the caller guarantees the bytes.
    let vehicle = unsafe { slice::from_raw_parts(vehicle, length) };
    let vehicle = serde_json::from_slice::<SavedQueued>(vehicle)
        .ok()
        .and_then(|vehicle| Queued::try_from(vehicle).ok());
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    let Some(vehicle) = vehicle.filter(|_| turn < city.network().turns().len()) else {
        return false;
    };
    city.enqueue_vehicle(turn, vehicle);
    true
}

/// Takes a vehicle away from its junction. Its name is UTF-8.
///
/// # Safety
/// `city` must be live and unshared, and `vehicle` point to `length` readable
/// bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_remove_vehicle(
    city: *mut City,
    vehicle: *const u8,
    length: usize,
) {
    // SAFETY: the caller guarantees the bytes.
    let vehicle = unsafe { slice::from_raw_parts(vehicle, length) };
    if let Ok(vehicle) = str::from_utf8(vehicle) {
        // SAFETY: the caller guarantees the handle is live and unshared.
        unsafe { &mut *city }.remove_vehicle(vehicle);
    }
}

/// Lets vehicles through a junction, by position, at a tick. `open_shares` has
/// one element from 0 to 1 per carriageway, or is null if all are open. Returns
/// the names of those that may go, as text like `prism_city_parcels`, or null if
/// there is no such junction or tick.
///
/// # Safety
/// `city` must be live and unshared, and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_step_junction(
    city: *mut City,
    junction: usize,
    tick: f64,
    open_shares: *const f64,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    let network = city.network();
    if junction >= network.junctions().len() || !is_safe_integer(tick) || tick < 0.0 {
        return ptr::null_mut();
    }
    let shares = (!open_shares.is_null())
        // SAFETY: the caller guarantees the length.
        .then(|| unsafe { slice::from_raw_parts(open_shares, network.carriageways().len()) });
    let open_share = |way: usize| shares.map_or(1.0, |shares| shares[way]);
    let released = city.step_junction(junction, tick as u64, open_share);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&released, length_out) }
}

/// What waits at junctions and how they are controlled, a `SavedJunctions`, as
/// text like `prism_city_parcels`.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_junctions(
    city: *const City,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let saved = city.junctions().saved(city.network());
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&saved, length_out) }
}

/// Measures the services with a `ServiceInput` as JSON text, and returns a
/// `ServiceReview` like `prism_city_parcels`, or null if the input is not valid.
///
/// # Safety
/// `city` must be live and unshared, `input` point to `length` readable bytes, and
/// `length_out` be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_review_services(
    city: *mut City,
    input: *const u8,
    length: usize,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    // SAFETY: the caller guarantees the bytes.
    let input = unsafe { slice::from_raw_parts(input, length) };
    let input = serde_json::from_slice(input)
        .ok()
        .filter(|input: &ServiceInput| input.open_calls.len() == city.services().list().len());
    let Some(input) = input else {
        return ptr::null_mut();
    };
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&city.review_services(&input), length_out) }
}

/// How likely each building in use is to burn at a tick: pairs of a cell and a
/// `FireRisk`, as text like `prism_city_parcels`. `unresolved` has the severity
/// of open fires at each cell of the map. Returns null if the tick is not valid.
///
/// # Safety
/// `city` must be live, `unresolved` have one element for each cell, and
/// `length_out` be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_fire_risks(
    city: *const City,
    residents: f64,
    tick: f64,
    unresolved: *const f64,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    if !is_safe_integer(tick) || tick < 0.0 {
        return ptr::null_mut();
    }
    let cells = city.world.terrain().grid.len();
    // SAFETY: the caller guarantees the length.
    let unresolved = unsafe { slice::from_raw_parts(unresolved, cells) };
    let risks = city.fire_risks(residents, tick as u64, |cell| unresolved[cell]);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&risks, length_out) }
}

/// Sets how long each carriageway takes, in ticks. Below zero, it is closed. Returns
/// whether there is one cost for each.
///
/// # Safety
/// `city` must be live and unshared, and `costs` point to `length` numbers.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_set_street_costs(
    city: *mut City,
    costs: *const f64,
    length: usize,
) -> bool {
    // SAFETY: the caller guarantees the length.
    let costs = unsafe { slice::from_raw_parts(costs, length) };
    // SAFETY: the caller guarantees the handle is live and unshared.
    unsafe { &mut *city }.set_street_costs(costs)
}

/// Moves service vehicles on by a tick, with what follows from it. Returns whether the
/// tick is valid.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_step_field_services(city: *mut City, tick: f64) -> bool {
    if !is_safe_integer(tick) || tick < 0.0 {
        return false;
    }
    // SAFETY: the caller guarantees the handle is live and unshared.
    unsafe { &mut *city }.step_field_services(tick as u64);
    true
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ServiceRound {
    generated_waste: f64,
    /// Everything that waits somewhere, and all that was ever processed.
    waste_backlog: f64,
    processed_waste: f64,
    review: ServiceReview,
}

/// What services do every ten ticks, with a `RoundInput` as JSON text. Returns a
/// `ServiceRound` like `prism_city_parcels`, or null if the input or tick is not
/// valid.
///
/// # Safety
/// `city` must be live and unshared, `input` point to `length` readable bytes, and
/// `length_out` be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_run_service_round(
    city: *mut City,
    tick: f64,
    input: *const u8,
    length: usize,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    // SAFETY: the caller guarantees the bytes.
    let input = unsafe { slice::from_raw_parts(input, length) };
    let Ok(input) = serde_json::from_slice::<RoundInput>(input) else {
        return ptr::null_mut();
    };
    if !is_safe_integer(tick) || tick < 0.0 {
        return ptr::null_mut();
    }
    let (generated_waste, review) = city.run_service_round(tick as u64, &input);
    let collection = city.field_services().collection();
    let round = ServiceRound {
        generated_waste,
        waste_backlog: collection.backlog(city.services()),
        processed_waste: collection.processed(),
        review,
    };
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&round, length_out) }
}

/// Calls, service vehicles, emergencies and waste at buildings, a
/// `SavedFieldServices`, as text like `prism_city_parcels`.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_field_services(
    city: *const City,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&city.saved_field_services(), length_out) }
}

/// Lets people come to the city or leave it, by how attractive it is, from 0 to 1.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_grow(city: *mut City, attractiveness: f64) {
    // SAFETY: the caller guarantees the handle is live and unshared.
    unsafe { &mut *city }.grow(attractiveness);
}

/// Sets what homes cost, from a `HousingMarket` as JSON text. Returns whether it is
/// valid.
///
/// # Safety
/// `city` must be live and unshared, and `market` point to `length` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_quote_homes(
    city: *mut City,
    market: *const u8,
    length: usize,
) -> bool {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    // SAFETY: the caller guarantees the bytes.
    let market = unsafe { slice::from_raw_parts(market, length) };
    serde_json::from_slice(market).is_ok_and(|market| city.quote_homes(&market).is_ok())
}

/// Finds homes for the population. `moves` is 0 if nobody has to move when everyone is
/// counted, 1 for forced moves only and 2 for all moves.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_settle_residents(city: *mut City, moves: u32) {
    let moves = match moves {
        0 => Moves::IfNeeded,
        1 => Moves::Forced,
        _ => Moves::Free,
    };
    // SAFETY: the caller guarantees the handle is live and unshared.
    unsafe { &mut *city }.settle_residents(moves);
}

/// Makes households move with the residents.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_follow_residents(city: *mut City) {
    // SAFETY: the caller guarantees the handle is live and unshared.
    unsafe { &mut *city }.follow_residents();
}

/// A month of income and costs for households. Returns whether the tick is valid.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_settle_households(
    city: *mut City,
    tick: f64,
    employment: f64,
) -> bool {
    if !is_safe_integer(tick) || tick < 0.0 {
        return false;
    }
    // SAFETY: the caller guarantees the handle is live and unshared.
    unsafe { &mut *city }.settle_households(tick as u64, employment);
    true
}

/// A month of births, deaths and other events. `schooling` is the share of those who
/// study that can graduate. Returns whether the tick is valid.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_run_life_cycle(
    city: *mut City,
    tick: f64,
    schooling: f64,
) -> bool {
    let is_valid = is_safe_integer(tick) && tick >= 0.0;
    if is_valid {
        // SAFETY: the caller guarantees the handle is live and unshared.
        unsafe { &mut *city }.run_life_cycle(tick as u64, schooling);
    }
    is_valid
}

/// As in a save.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PeopleState {
    population: f64,
    housing_state: SavedHousing,
    households: SavedHouseholds,
    household_life_cycle: SavedLifeCycle,
}

/// Residents, their homes and households, a `PeopleState`, as text like
/// `prism_city_parcels`.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_people(city: *const City, length_out: *mut usize) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let people = PeopleState {
        population: city.population(),
        housing_state: city.residents().saved(),
        households: city.households().saved(),
        household_life_cycle: city.households().saved_life_cycle(),
    };
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&people, length_out) }
}

/// What the game derives from the people in the city.
#[derive(Serialize)]
struct PeopleReport<'a> {
    /// For each building with homes: its cell, what the homes for rent and for sale
    /// hold, their price and what an owner pays in a month.
    homes: Vec<(usize, f64, f64, f64, f64)>,
    housing: &'a HousingReport,
    affordability: Affordability,
    summary: PeopleSummary,
    /// By cell.
    pupils: BTreeMap<usize, f64>,
}

/// A `PeopleReport`, as text like `prism_city_parcels`. `employment` is the share of
/// the workforce with work.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_people_report(
    city: *const City,
    employment: f64,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let homes = city.market().buildings().map(|(rental, owned, purchase)| {
        (
            rental.address.cell,
            rental.capacity,
            owned.capacity,
            purchase.price,
            purchase.monthly_cost,
        )
    });
    let residents = city.residents();
    let report = PeopleReport {
        homes: homes.collect(),
        housing: residents.report(),
        affordability: residents.affordability(city.population(), city.market()),
        summary: city.households().summary(employment),
        pupils: city.households().pupils(),
    };
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&report, length_out) }
}

/// Collects taxes, pays bills and lets people come, leave and move. `input` is a
/// `CityInput` as JSON text. Returns whether both are valid.
///
/// # Safety
/// `city` must be live and unshared, and `input` point to `length` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_run_round(
    city: *mut City,
    tick: f64,
    input: *const u8,
    length: usize,
) -> bool {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    // SAFETY: the caller guarantees the bytes.
    let input = unsafe { slice::from_raw_parts(input, length) };
    let input = serde_json::from_slice::<CityInput>(input);
    let is_tick = is_safe_integer(tick) && tick >= 0.0;
    let Some(input) = input.ok().filter(|it| is_tick && it.is_valid()) else {
        return false;
    };
    city.run_city_round(tick as u64, &input);
    true
}

/// Lets developers compete for places to build, and starts what has a permit and a loan.
/// Returns whether both numbers are valid, and parcels can be measured.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_build(
    city: *mut City,
    tick: f64,
    person_accessibility: f64,
) -> bool {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    is_safe_integer(tick)
        && tick >= 0.0
        && person_accessibility.is_finite()
        && city.build(tick as u64, person_accessibility).is_ok()
}

/// Lets one tick pass. Returns whether that worked. If not, the city must not be used any
/// more.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_step(city: *mut City) -> bool {
    // SAFETY: the caller guarantees the handle is live and unshared.
    unsafe { &mut *city }.step().is_ok()
}

/// Finds homes for those whose building is gone. Returns whether the number is valid.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_rehome(city: *mut City, person_accessibility: f64) -> bool {
    if person_accessibility.is_finite() {
        // SAFETY: the caller guarantees the handle is live and unshared.
        unsafe { &mut *city }.rehome(person_accessibility);
    }
    person_accessibility.is_finite()
}

/// A month of land sales, rents and loans. Returns whether the tick is valid.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_run_property_month(city: *mut City, tick: f64) -> bool {
    if !is_safe_integer(tick) || tick < 0.0 {
        return false;
    }
    // SAFETY: the caller guarantees the handle is live and unshared.
    unsafe { &mut *city }.run_property_month(tick as u64);
    true
}

/// A `SavedProperty`, as text like `prism_city_parcels`.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_property(city: *const City, length_out: *mut usize) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let report = unsafe { &*city }.property().saved();
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&report, length_out) }
}

/// Goes on with renovations. Returns whether the tick is valid.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_advance_renovations(city: *mut City, tick: f64) -> bool {
    if !is_safe_integer(tick) || tick < 0.0 {
        return false;
    }
    // SAFETY: the caller guarantees the handle is live and unshared.
    unsafe { &mut *city }.advance_renovations(tick as u64);
    true
}

/// Lets buildings age. Returns whether the tick is valid, and parcels can be measured.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_age_buildings(city: *mut City, tick: f64) -> bool {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    is_safe_integer(tick) && tick >= 0.0 && city.age_buildings(tick as u64).is_ok()
}

/// A year of the land market. Returns whether both numbers are valid, and parcels can be
/// measured.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_run_land_market(
    city: *mut City,
    tick: f64,
    person_accessibility: f64,
) -> bool {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    is_safe_integer(tick)
        && tick >= 0.0
        && person_accessibility.is_finite()
        && city
            .run_land_market(tick as u64, person_accessibility)
            .is_ok()
}

/// A `RenewalReport`, as text like `prism_city_parcels`.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_renewal(city: *const City, length_out: *mut usize) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live, and the output.
    unsafe { write_text((*city).renewal(), length_out) }
}

/// Opens finished buildings, and pays developers back. Returns whether the tick is
/// valid.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_advance_projects(city: *mut City, tick: f64) -> bool {
    if !is_safe_integer(tick) || tick < 0.0 {
        return false;
    }
    // SAFETY: the caller guarantees the handle is live and unshared.
    unsafe { &mut *city }.advance_projects(tick as u64);
    true
}

/// Makes what stands on parcels match the buildings on lots, at the end of a tick.
///
/// # Safety
/// `city` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_settle_buildings(city: *mut City) {
    // SAFETY: the caller guarantees the handle is live and unshared.
    unsafe { &mut *city }.settle_buildings();
}

/// Who builds, what they compete for, and which homes could make way.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BuildingReport<'a> {
    /// As in a save.
    market: SavedDevelopmentMarket,
    auction: &'a Auction,
    redevelopment: Redevelopment,
}

/// A `BuildingReport`, as text like `prism_city_parcels`.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_projects(
    city: *const City,
    person_accessibility: f64,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let report = BuildingReport {
        market: city.developers().saved(city.world.terrain().grid.width),
        auction: city.auction(),
        redevelopment: city.redevelopment(person_accessibility),
    };
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&report, length_out) }
}

/// Sets tax rates, from a `ByZone` as JSON text. Returns whether they are valid.
///
/// # Safety
/// `city` must be live and unshared, and `rates` point to `length` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_set_taxes(
    city: *mut City,
    rates: *const u8,
    length: usize,
) -> bool {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    // SAFETY: the caller guarantees the bytes.
    let rates = unsafe { slice::from_raw_parts(rates, length) };
    serde_json::from_slice(rates).is_ok_and(|rates| city.set_taxes(rates).is_ok())
}

/// Sets the rules for builders, from a `SavedPolicy` as JSON text. Returns whether
/// they are valid.
///
/// # Safety
/// `city` must be live and unshared, and `policy` point to `length` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_set_policy(
    city: *mut City,
    policy: *const u8,
    length: usize,
) -> bool {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    // SAFETY: the caller guarantees the bytes.
    let policy = unsafe { slice::from_raw_parts(policy, length) };
    serde_json::from_slice(policy).is_ok_and(|policy| city.set_policy(policy).is_ok())
}

/// Sets the policy, as `prism_city_set_policy`, and lets it change what homes cost.
///
/// # Safety
/// `city` must be live and unshared, and `policy` must be valid for `length` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_change_policy(
    city: *mut City,
    policy: *const u8,
    length: usize,
) -> bool {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    // SAFETY: the caller guarantees the bytes.
    let policy = unsafe { slice::from_raw_parts(policy, length) };
    serde_json::from_slice(policy).is_ok_and(|policy| city.change_policy(policy).is_ok())
}

/// Read-only Budget panel query. Codes follow the explicit values of budget::Grade.
#[unsafe(no_mangle)]
pub extern "C" fn prism_operating_grade(
    due: f64,
    unpaid: f64,
    net: f64,
    cash: f64,
    paid: f64,
    taxes: f64,
    fares: f64,
) -> u8 {
    crate::budget::operating_grade(due, unpaid, net, cash, paid, taxes, fares) as u8
}

/// Operating credit from the last settlement, without recomputing land values.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_operating_credit(
    city: *const City,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let report = crate::budget::operating_credit(&city.conditions().settlement);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&report, length_out) }
}

/// The budget, what the last rounds found out, and what land is worth.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FinanceReport<'a> {
    tax_rates: &'a ByZone,
    policy: &'a SavedPolicy,
    /// Shares of the power and water that buildings need.
    power: f64,
    water: f64,
    #[serde(flatten)]
    conditions: &'a Conditions,
    /// As in a save.
    waiting_waste: Vec<(String, f64)>,
    land_prices: LandPrices,
    /// Each lot by its cell.
    lots: BTreeMap<usize, (LotConditions, LotPrices)>,
}

/// A `FinanceReport`, as text like `prism_city_parcels`.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_finances(
    city: *const City,
    person_accessibility: f64,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let prices = city.land_prices(person_accessibility);
    let lots = city.lots().into_iter().map(|lot| {
        let conditions = city.lot_conditions(&lot, person_accessibility);
        (lot.cell, (conditions, prices.at(lot.zone, &conditions)))
    });
    let report = FinanceReport {
        tax_rates: city.taxes().rates(),
        policy: city.policy().state(),
        power: city.supply().power.service_ratio,
        water: city.supply().water.service_ratio,
        conditions: city.conditions(),
        waiting_waste: city.old_waste().saved(city.world.terrain().grid.width),
        land_prices: prices,
        lots: lots.collect(),
    };
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&report, length_out) }
}

/// Runs businesses, jobs and freight for a tick. `input` is an `EconomyInput` as JSON
/// text. Returns whether both are valid.
///
/// # Safety
/// `city` must be live and unshared, and `input` point to `length` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_run_economy(
    city: *mut City,
    tick: f64,
    input: *const u8,
    length: usize,
) -> bool {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    // SAFETY: the caller guarantees the bytes.
    let input = unsafe { slice::from_raw_parts(input, length) };
    let input = serde_json::from_slice(input);
    let Some(input) = input.ok().filter(|_| is_safe_integer(tick) && tick >= 0.0) else {
        return false;
    };
    city.run_economy(tick as u64, &input);
    true
}

/// As in a save.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EconomyState {
    economy_domain: SavedEconomy,
    firm_accounts: SavedAccounts,
    unemployment_duration: SavedUnemployment,
}

/// Businesses, their accounts and those without work, an `EconomyState`, as text like
/// `prism_city_parcels`.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_economy(city: *const City, length_out: *mut usize) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let economy = city.economy();
    let state = EconomyState {
        economy_domain: economy.saved(city.network()),
        firm_accounts: economy.saved_accounts(),
        unemployment_duration: economy.saved_unemployment(),
    };
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&state, length_out) }
}

/// What the game derives from businesses.
#[derive(Serialize)]
struct BusinessReport<'a> {
    city: EconomyReport,
    labor: Option<&'a LaborReport>,
    firms: Vec<FirmReport>,
}

/// A `BusinessReport`, as text like `prism_city_parcels`.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_economy_report(
    city: *const City,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let economy = city.economy();
    let report = BusinessReport {
        city: economy.report(city.tick),
        labor: economy.labor_report(),
        firms: economy.firm_reports(),
    };
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&report, length_out) }
}

/// A trip to submit, as JSON text.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SubmittedTrip {
    id: String,
    purpose: SavedPurpose,
    traveler_weight: f64,
    origin_building_id: String,
    destination_building_id: String,
    /// Carriageways by position.
    route: Vec<usize>,
}

/// Sends a car on a `SubmittedTrip` at the city's tick. Returns whether the trip
/// is valid.
///
/// # Safety
/// `city` must be live and unshared, and `trip` point to `length` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_submit_trip(
    city: *mut City,
    trip: *const u8,
    length: usize,
) -> bool {
    // SAFETY: the caller guarantees the bytes.
    let trip = unsafe { slice::from_raw_parts(trip, length) };
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    let ways = city.network().carriageways().len();
    let Ok(submitted) = serde_json::from_slice::<SubmittedTrip>(trip) else {
        return false;
    };
    let trip = Trip {
        id: submitted.id,
        purpose: submitted.purpose.into(),
        weight: submitted.traveler_weight,
        origin: submitted.origin_building_id,
        destination: submitted.destination_building_id,
    };
    let is_known = submitted.route.iter().all(|&way| way < ways);
    is_known && city.submit_trip(trip, &submitted.route).is_ok()
}

/// Moves cars on by a tick. `loads` has the travelers in vehicles that the city does not
/// know of, for each carriageway. `crossings` says for each junction whether pedestrians cross. Returns whether
/// the tick is valid.
///
/// # Safety
/// `city` must be live and unshared, and the lengths must be as described.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_step_traffic(
    city: *mut City,
    tick: f64,
    loads: *const f64,
    crossings: *const u8,
) -> bool {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    if !is_safe_integer(tick) || tick < 0.0 {
        return false;
    }
    let ways = city.network().carriageways().len();
    let junctions = city.network().junctions().len();
    // SAFETY: the caller guarantees the length.
    let loads = unsafe { slice::from_raw_parts(loads, ways) };
    // SAFETY: the caller guarantees the length.
    let crossings = unsafe { slice::from_raw_parts(crossings, junctions) };
    let crossings = (0..junctions).filter(|&at| crossings[at] != 0).collect();
    city.step_traffic(tick as u64, loads, &crossings);
    true
}

/// Cars and recent trips, a `SavedTraffic`, as text like `prism_city_parcels`.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_traffic(city: *const City, length_out: *mut usize) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let saved = city.traffic().saved(city.network());
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&saved, length_out) }
}

#[derive(Serialize)]
struct Congested<'a> {
    /// By carriageway.
    streets: &'a [Congestion],
    report: TrafficReport,
}

/// How full the streets are, as text like `prism_city_parcels`.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_city_congestion(
    city: *const City,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let congested = Congested {
        streets: city.traffic().streets(),
        report: city.traffic().report(city.network()),
    };
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(&congested, length_out) }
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
