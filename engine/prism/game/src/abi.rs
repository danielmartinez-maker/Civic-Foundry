//! Raw WebAssembly boundary of what players see. Only this module has unsafe code.
//!
//! Cities and text work as in `prism_city::abi`.

use std::fmt::Display;
use std::{ptr, slice};

use prism_city::city::City;
use prism_city::city::sights::StormTest;
use prism_city::economy::names::Number;
use prism_city::property::mortgages::LoanRefusal;
use prism_domain::compat::city_save::ByZone;
use prism_world::climate::Scenario;

use crate::alerts;
use crate::inspect::{self, controls, editors};
use crate::overlays::{Overlay, View};
use crate::panels;
use crate::panels::housing::Sample;
use crate::panels::lines;
use crate::scene;
use crate::scene::art::{Catalog, Entry, Sheet};
use crate::scene::camera::Point;
use crate::scene::show::{Show, Wish};
use crate::scene::street_life::Walks;
use crate::tools::{self, TOOLS, Tool};

/// Hands over UTF-8 text. Free it with `prism_city_text_free`.
///
/// # Safety
/// `length_out` must be writable.
unsafe fn write_text(text: String, length_out: *mut usize) -> *mut u8 {
    let text = text.into_bytes().into_boxed_slice();
    // SAFETY: the caller guarantees the output.
    unsafe { length_out.write(text.len()) };
    Box::into_raw(text).cast()
}

/// A panel as HTML or text, and its length in bytes. The number of the panel is its
/// position in `PANELS` of `city.mjs`. Returns null if there is none.
///
/// # Safety
/// `city` must be live and unshared, and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_panel(
    city: *mut City,
    panel: u32,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    let text = match panel {
        0 => panels::economy::html(city),
        1 => panels::policy::html(city.policy()),
        2 => panels::transit::operations_html(city.transit()),
        3 => panels::transit::fare_settlement(city),
        4 => panels::housing::html(city),
        5 => panels::people::html(city),
        6 => panels::finance::html(city),
        7 => panels::hud::Hud::of(city).lines(),
        8 => panels::budget::depot_reserve(city),
        9 => panels::budget::cash_audit(city),
        10 => panels::budget::cash_statement(city),
        11 => panels::budget::road_access(city),
        _ => return ptr::null_mut(),
    };
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(text, length_out) }
}

/// What is in a cell as text: the kind, the title and the lines, and its length in bytes.
/// Returns null outside the map.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_inspect_cell(
    city: *mut City,
    cell: usize,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &mut *city };
    if cell >= city.world.terrain().grid.len() {
        return ptr::null_mut();
    }
    let text = inspect::cell(city, cell).text();
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(text, length_out) }
}

/// The parcel in the middle of a cell as HTML, empty if there is none. Returns null outside
/// the map.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_inspect_parcel(
    city: *const City,
    cell: usize,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    if cell >= city.world.terrain().grid.len() {
        return ptr::null_mut();
    }
    let html = inspect::parcel::html(city, cell).unwrap_or_default();
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(html, length_out) }
}

/// As `prism_game_inspect_cell`, for the transit line with a number, or for a vehicle if
/// `is_vehicle` is not 0. Returns null if there is none.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_inspect_transit(
    city: *const City,
    number: f64,
    is_vehicle: u32,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let number = Number(number as u64);
    let inspection = if is_vehicle == 0 {
        inspect::transit::line(city, number)
    } else {
        inspect::transit::vehicle(city, number)
    };
    match inspection {
        // SAFETY: the caller guarantees the output.
        Some(inspection) => unsafe { write_text(inspection.text(), length_out) },
        None => ptr::null_mut(),
    }
}

/// The forms for earthworks, signals and parking at a cell, one per line, or empty where
/// there is none. `draft` is what the player typed about earthworks, in UTF-8 and by line:
/// the operation, the meters and the radius. Returns null outside the map.
///
/// # Safety
/// `city` must be live, `draft` must point to `length` readable bytes and `length_out` be
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_editors(
    city: *const City,
    cell: usize,
    draft: *const u8,
    length: usize,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    // SAFETY: the caller guarantees the bytes.
    let draft = str::from_utf8(unsafe { slice::from_raw_parts(draft, length) });
    if cell >= city.world.terrain().grid.len() {
        return ptr::null_mut();
    }
    let draft = editors::EarthworksDraft::read(draft.unwrap_or_default());
    let forms = [
        editors::earthworks(city, cell, draft),
        editors::signals(city, cell),
        editors::curb(city, cell),
    ];
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(forms.join("\n"), length_out) }
}

/// Reshapes the ground around a cell and pays for it. `draft` is as in `prism_game_editors`.
/// Returns why not as text, or an empty one.
///
/// # Safety
/// `city` must be live and unshared, `draft` must point to `length` readable bytes and
/// `length_out` be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_sculpt(
    city: *mut City,
    x: usize,
    y: usize,
    draft: *const u8,
    length: usize,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    // SAFETY: the caller guarantees the bytes.
    let draft = str::from_utf8(unsafe { slice::from_raw_parts(draft, length) });
    let draft = editors::EarthworksDraft::read(draft.unwrap_or_default());
    let refusal = match draft.at(x, y) {
        None => "invalid earthworks",
        Some(work) => city
            .sculpt(work)
            .err()
            .map_or("", editors::earthworks_refusal),
    };
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(refusal.to_owned(), length_out) }
}

/// How each district is served as text, six lines each.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_districts(
    city: *const City,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let reports = unsafe { &*city }.district_reports();
    let lines: Vec<_> = reports.iter().flat_map(inspect::district::lines).collect();
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(lines.join("\n"), length_out) }
}

/// What a journey between two stops would take now, as text. `is_gentle` is not 0 for people
/// who cannot use steep ways.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_stop_journey(
    city: *const City,
    from: f64,
    to: f64,
    is_gentle: u32,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let stops = [from, to].map(|stop| Number(stop as u64));
    let lines = inspect::journey::between_stops(city, stops, is_gentle != 0);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(lines.join("\n"), length_out) }
}

/// What a journey between two parcels would take now, as text. Their names are in UTF-8 with
/// a line break between them. Returns null if they are not.
///
/// # Safety
/// `city` must be live, `parcels` must point to `length` readable bytes and `length_out` be
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_parcel_journey(
    city: *const City,
    parcels: *const u8,
    length: usize,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    // SAFETY: the caller guarantees the bytes.
    let parcels = str::from_utf8(unsafe { slice::from_raw_parts(parcels, length) });
    let Some((from, to)) = parcels.ok().and_then(|it| it.split_once('\n')) else {
        return ptr::null_mut();
    };
    let lines = inspect::journey::between_parcels(city, [from, to]);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(lines.join("\n"), length_out) }
}

/// Where people can change to another mode from a stop, as text. Returns null if there is no
/// such stop.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_transfers(
    city: *const City,
    stop: f64,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let stop = Number(stop as u64);
    if !city.transit().stops().contains_key(&stop) {
        return ptr::null_mut();
    }
    let lines = panels::transit::transfers(city, stop);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(lines.join("\n"), length_out) }
}

/// A place some years from now, as text. `scenario` is as in `Scenario::from_code`. Returns
/// null if the years are not whole or too many, or if the scenario is unknown.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_warming(
    city: *const City,
    x: f64,
    y: f64,
    years: f64,
    scenario: u32,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let scenario = Scenario::from_code(scenario);
    match scenario.and_then(|it| panels::climate::warming(city, x, y, years, it)) {
        // SAFETY: the caller guarantees the output.
        Some(lines) => unsafe { write_text(lines.join("\n"), length_out) },
        None => ptr::null_mut(),
    }
}

/// What a storm would do to a place, as text.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_storm(
    city: *const City,
    x: f64,
    y: f64,
    rainfall_mm: f64,
    hours: f64,
    sealed_percent: f64,
    length_out: *mut usize,
) -> *mut u8 {
    let test = StormTest {
        rainfall_mm,
        hours,
        sealed_percent,
    };
    // SAFETY: the caller guarantees the handle is live.
    let lines = panels::climate::storm(unsafe { &*city }, x, y, test);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(lines.join("\n"), length_out) }
}

/// What the map shows on top of the city, as `Overlay::text`. The view is as in
/// `View::from_code`. Returns null if there is no such view.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_overlay(
    city: *const City,
    view: u32,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let Some(view) = View::from_code(view) else {
        return ptr::null_mut();
    };
    let text = Overlay::of(city, view).text(city.world.terrain().grid.width);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(text, length_out) }
}

/// What buildings would pay with the tax rates in `rates`, for homes, shops and industry, or
/// pay now if it is null, as HTML. Returns null if a rate is invalid.
///
/// # Safety
/// `city` must be live, `rates` must be null or point to three readable numbers and
/// `length_out` be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_taxes(
    city: *const City,
    rates: *const f64,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    // SAFETY: the caller guarantees the numbers.
    let rates = unsafe { rates.cast::<[f64; 3]>().as_ref() };
    let draft = rates.map(|&[residential, commercial, industrial]| ByZone {
        residential,
        commercial,
        industrial,
    });
    match panels::budget::taxes(city, draft) {
        // SAFETY: the caller guarantees the output.
        Some(html) => unsafe { write_text(html, length_out) },
        None => ptr::null_mut(),
    }
}

/// What developers offered for the place in a cell, as HTML. `parcel` is the name in UTF-8
/// of the parcel that the player looks at, or empty.
///
/// # Safety
/// `city` must be live, `parcel` must point to `length` readable bytes and `length_out` be
/// writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_auction(
    city: *const City,
    cell: usize,
    parcel: *const u8,
    length: usize,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    // SAFETY: the caller guarantees the bytes.
    let parcel = str::from_utf8(unsafe { slice::from_raw_parts(parcel, length) });
    let parcel = parcel.ok().filter(|name| !name.is_empty());
    let html = inspect::property::auction(city, cell, parcel);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(html, length_out) }
}

/// A page of the loans of those who own homes in a cell, as HTML. Empty if there are none.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_loans(
    city: *const City,
    cell: usize,
    page: usize,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let html = inspect::property::loans(unsafe { &*city }, cell, page);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(html, length_out) }
}

/// Replaces the loan at a position on such a page with what is offered now. Returns why not
/// as text, or an empty one.
///
/// # Safety
/// `city` must be live and unshared and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_replace_loan(
    city: *mut City,
    cell: usize,
    page: usize,
    position: usize,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    let offers = city.loan_offers_at(cell, page).offers;
    let done = match offers.get(position) {
        Some(offer) => city.accept_loan(cell, offer),
        None => Err(LoanRefusal::Loan),
    };
    let refusal = done.err().map_or("", inspect::property::loan_refusal);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(refusal.to_owned(), length_out) }
}

/// All trouble that players should know about, one per line: the name, a tab and the text.
/// The last line has the tick of the last bad crash after `crash_tick`, a tab and what to say
/// of it, or nothing.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_alerts(
    city: *const City,
    crash_tick: f64,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let mut text = String::new();
    for alert in alerts::alerts(city) {
        text += &format!("{}\t{}\n", alert.name, alert.text);
    }
    if let Some((tick, crash)) = alerts::crash_after(city, crash_tick as u64) {
        text += &format!("{tick}\t{crash}");
    }
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(text, length_out) }
}

/// Uses a tool, by its position in `tools::TOOLS`, from one cell to another, or on the last
/// one. Returns what to tell the player, after a `+` if it worked or a `-` if not. Null if
/// there is no such tool or cell.
///
/// # Safety
/// `city` must be live and unshared, and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_use_tool(
    city: *mut City,
    tool: usize,
    from: usize,
    to: usize,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    let count = city.world.terrain().grid.len();
    let Some(spec) = TOOLS.get(tool).filter(|_| from < count && to < count) else {
        return ptr::null_mut();
    };
    let text = answer(tools::drag(city, spec, [from, to]));
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(text, length_out) }
}

fn answer(result: Result<String, impl Display>) -> String {
    match result {
        Ok(text) => format!("+{text}"),
        Err(text) => format!("-{text}"),
    }
}

/// How many cells between two corners a zone would go on, by the position of its tool, and
/// how many others there are, with a space between. Null if that is not a tool for zones.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_zone_area(
    city: *const City,
    tool: usize,
    from: usize,
    to: usize,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let Some(Tool::Zone(kind)) = TOOLS.get(tool).map(|spec| spec.tool) else {
        return ptr::null_mut();
    };
    let (cells, others) = tools::zone_area(city, kind, [from, to]);
    let text = format!("{} {others}", cells.len());
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(text, length_out) }
}

/// What the page shows of a line, which need not exist: its status, the lines and vehicles to
/// choose from, and then the parts of `lines::Form`, one per line.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_line_form(
    city: *const City,
    line: f64,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let line = Some(Number(line as u64));
    let parts = [
        lines::status(city, line),
        lines::choices(city),
        lines::vehicles(city),
        lines::Form::of(city, line).lines(),
    ];
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(parts.join("\n"), length_out) }
}

/// Lets a line go on to another stop, or takes the stop out if `is_kept` is 0. Returns why
/// not, or nothing.
///
/// # Safety
/// `city` must be live and unshared, and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_line_stop(
    city: *mut City,
    line: f64,
    stop: f64,
    is_kept: u32,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live and unshared.
    let city = unsafe { &mut *city };
    let [line, stop] = [line, stop].map(|number| Number(number as u64));
    let change = if is_kept == 0 {
        lines::remove
    } else {
        lines::append
    };
    let refusal = change(city, line, stop).err();
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(refusal.unwrap_or_default(), length_out) }
}

/// Changes all settings of a line. Returns why not, or nothing.
///
/// # Safety
/// `city` must be live and unshared, and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_set_line(
    city: *mut City,
    line: f64,
    headway: f64,
    fare: f64,
    fleet: f64,
    is_enabled: u32,
    length_out: *mut usize,
) -> *mut u8 {
    let settings = lines::Settings {
        headway,
        fare,
        fleet,
        is_enabled: is_enabled != 0,
    };
    // SAFETY: the caller guarantees the handle is live and unshared.
    let refusal = lines::apply(unsafe { &mut *city }, Number(line as u64), settings).err();
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(refusal.unwrap_or_default(), length_out) }
}

/// What players can change about a cell, as HTML. The number of the control is its position
/// in `CONTROLS` of `city.mjs`. Empty if it does not apply, and null if there is none.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_control(
    city: *const City,
    cell: usize,
    control: u32,
    length_out: *mut usize,
) -> *mut u8 {
    let control = match control {
        0 => controls::renewals,
        1 => controls::landfill,
        2 => controls::resurfacing,
        3 => controls::road_works,
        4 => controls::left_turns,
        5 => controls::feeder,
        6 => controls::stop_journey,
        7 => controls::parcel_journey,
        _ => return ptr::null_mut(),
    };
    // SAFETY: the caller guarantees the handle is live.
    let html = control(unsafe { &*city }, cell);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(html, length_out) }
}

/// How a district is served and what to renew there, or in all if `is_citywide` is not 0, as
/// HTML. `shown` is the position of the district, or -1 for that of the cell.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_district_page(
    city: *const City,
    cell: usize,
    shown: isize,
    is_citywide: u32,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    let shown = usize::try_from(shown).ok();
    let html = controls::districts(city, cell, shown, is_citywide != 0);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(html, length_out) }
}

/// What closing the street between two cells would mean, as text.
///
/// # Safety
/// `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_closure(
    city: *const City,
    from: usize,
    to: usize,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let text = controls::closure(unsafe { &*city }, [from, to]);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(text, length_out) }
}

/// Remembers who has a home now. Free it with `prism_game_housing_free`.
///
/// # Safety
/// `city` must be live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_housing(city: *const City) -> *mut Sample {
    // SAFETY: the caller guarantees the handle is live.
    let city = unsafe { &*city };
    Box::into_raw(Box::new(Sample::of(city)))
}

/// What changed for homes since then, as HTML and its length in bytes.
///
/// # Safety
/// `before` and `city` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_housing_changes(
    before: *const Sample,
    city: *const City,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees both handles are live.
    let (before, city) = unsafe { (&*before, &*city) };
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(before.changes_html(&Sample::of(city)), length_out) }
}

/// # Safety
/// `sample` must come from `prism_game_housing` and must not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_housing_free(sample: *mut Sample) {
    // SAFETY: the caller guarantees the handle is live and gives it up.
    drop(unsafe { Box::from_raw(sample) });
}

/// Moves the camera, by the number of the action: 0 moves the map, 1 zooms by a factor
/// around a point, 2 turns the map around one, 3 goes to a cell and 4 loads a sheet.
///
/// # Safety
/// `show` must be live and unshared.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_look(show: *mut Show, action: u32, a: f64, b: f64, c: f64) {
    // SAFETY: the caller guarantees the handle is live and that nobody shares it.
    let show = unsafe { &mut *show };
    match action {
        0 => show.camera.move_by(Point::new(a, b)),
        1 => show.camera.zoom_by(c, Point::new(a, b)),
        2 => show.rotate(c > 0.0, Point::new(a, b)),
        4 => {
            if let Some(&sheet) = Sheet::ALL.get(a as usize) {
                show.add_sheet(sheet);
            }
        }
        _ => {}
    }
}

/// Everything that is drawn next, as text and its length in bytes. The numbers of `wish` are
/// separated by spaces: the overlay, the position of the parcel to show, the selected cell
/// (each -1 for none), the speed, the share of the tick that passed, the time, whether
/// movement is unwanted, the width and height of the screen, the count of edits, and then
/// the cells that a tool goes over.
///
/// # Safety
/// `show` must be live and unshared, `city` live, `wish` must point to `length` readable
/// bytes and `length_out` be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_frame(
    show: *mut Show,
    city: *const City,
    wish: *const u8,
    length: usize,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees both handles are live and that nobody shares the first.
    let (show, city) = unsafe { (&mut *show, &*city) };
    // SAFETY: the caller guarantees the bytes.
    let wish = unsafe { slice::from_raw_parts(wish, length) };
    let wish = str::from_utf8(wish).ok();
    let numbers = wish.and_then(|it| it.split(' ').map(|it| it.parse().ok()).collect());
    let Some(numbers) = numbers else {
        return ptr::null_mut();
    };
    let numbers: Vec<f64> = numbers;
    let [
        overlay,
        parcel,
        selected,
        speed,
        tick_share,
        now_ms,
        still,
        width,
        height,
        edits,
        path @ ..,
    ] = numbers.as_slice()
    else {
        return ptr::null_mut();
    };
    let columns = city.world.terrain().grid.width;
    let cell = |cell: f64| (cell as usize % columns, cell as usize / columns);
    let position = |at: f64| (at >= 0.0).then_some(at as usize);
    let path: Vec<_> = path.iter().map(|&it| cell(it)).collect();
    let parcel = position(*parcel).and_then(|at| city.parcels().list_parcels().get(at));
    let wish = Wish {
        overlay: position(*overlay).and_then(|code| View::from_code(code as u32)),
        parcel: parcel.map(|it| it.id.as_str()),
        selected: position(*selected).map(|_| cell(*selected)),
        path: &path,
        speed: *speed,
        tick_share: *tick_share,
        now_ms: *now_ms,
        is_still: *still != 0.0,
        screen: Point::new(*width, *height),
        edits: *edits as u64,
    };
    let is_new = show.update(city, &wish);
    let text = scene::frame_text(show, is_new);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(text, length_out) }
}

/// For a map that was just opened. To be given back to `prism_game_show_free`.
#[unsafe(no_mangle)]
pub extern "C" fn prism_game_show() -> *mut Show {
    Box::into_raw(Box::new(Show::default()))
}

/// # Safety
/// `show` must come from `prism_game_show` and must not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_show_free(show: *mut Show) {
    // SAFETY: the caller guarantees the handle is live and gives it up.
    drop(unsafe { Box::from_raw(show) });
}

/// The pictures and the people on the map, as `prism_game_scene` needs them.
pub struct Sights {
    art: Catalog,
    walks: Walks,
}

/// For a map that was just opened. To be given back to `prism_game_sights_free`.
#[unsafe(no_mangle)]
pub extern "C" fn prism_game_sights() -> *mut Sights {
    let (art, walks) = (Catalog::new(), Walks::default());
    Box::into_raw(Box::new(Sights { art, walks }))
}

/// All that is on the map, as text and its length in bytes, on a map turned by some quarters
/// and some milliseconds after it was opened.
///
/// # Safety
/// `sights` must be live and unshared, `city` live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_scene(
    sights: *mut Sights,
    city: *const City,
    turn: usize,
    ms: f64,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees both handles are live and that nobody shares the first.
    let (sights, city) = unsafe { (&mut *sights, &*city) };
    let text = scene::text(city, &sights.art, &mut sights.walks, turn % 4, ms);
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(text, length_out) }
}

/// All pictures, one per line: the name, the sheet, and where it is on it.
///
/// # Safety
/// `sights` must be live and `length_out` writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_pictures(
    sights: *const Sights,
    length_out: *mut usize,
) -> *mut u8 {
    // SAFETY: the caller guarantees the handle is live.
    let sights = unsafe { &*sights };
    let entries = sights.art.entries().iter().map(|Entry { name, picture }| {
        let (x, y) = picture.corner();
        format!("{name}\t{}\t{x}\t{y}", picture.sheet.name())
    });
    let text = entries.collect::<Vec<_>>().join("\n");
    // SAFETY: the caller guarantees the output.
    unsafe { write_text(text, length_out) }
}

/// # Safety
/// `sights` must come from `prism_game_sights` and must not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn prism_game_sights_free(sights: *mut Sights) {
    // SAFETY: the caller guarantees the handle is live and gives it up.
    drop(unsafe { Box::from_raw(sights) });
}
