//! A parcel, its rules and its history.

use std::collections::BTreeSet;

use prism_city::city::City;
use prism_city::city::insight::Frontage;
use prism_city::uses::ByUse;
use prism_city::zones::ZoneKind;
use prism_city::zoning_rules::{
    Envelope, Rule, frontage_length, provided_parking, required_parking_by_use,
};
use prism_domain::buildings::{Building, Use};
use prism_domain::cadastre::geometry::polygon_area;
use prism_domain::cadastre::types::{Parcel, ParcelLineageEvent, ParcelLineageKind};

use crate::numbers::{fixed, plain};
use crate::panels::escape;

/// Worse buildings are a reason to build again.
const GOOD_CONDITION: f64 = 70.0;

fn row(label: &str, value: impl AsRef<str>) -> String {
    let (label, value) = (escape(label), escape(value.as_ref()));
    format!("<dt>{label}</dt><dd>{value}</dd>")
}

fn dollars(value: f64) -> String {
    format!("${}", fixed(value, 2))
}

fn spaces(count: f64) -> String {
    format!("{} spaces", plain(count))
}

fn use_name(kind: Use) -> &'static str {
    match kind {
        Use::Civic => "civic",
        Use::HeavyIndustrial => "heavy-industrial",
        Use::Hospitality => "hospitality",
        Use::LightIndustrial => "light-industrial",
        Use::Logistics => "logistics",
        Use::Office => "office",
        Use::Residential => "residential",
        Use::Retail => "retail",
    }
}

fn rule_name(rule: Rule) -> &'static str {
    match rule {
        Rule::MinimumArea => "minimum-area",
        Rule::MinimumFrontage => "minimum-frontage",
        Rule::DisconnectedEnvelope => "disconnected-envelope",
        Rule::FrontSetback => "front-setback",
        Rule::RearSetback => "rear-setback",
        Rule::SideSetback => "side-setback",
        Rule::Coverage => "coverage",
        Rule::Parking => "parking",
        Rule::Far => "far",
        Rule::Height => "height",
    }
}

/// The parcel in the middle of a cell. `None` if there is none.
pub fn html(city: &City, cell: usize) -> Option<String> {
    let parcel = city.parcel_at(cell)?;
    let district = city.district_of(parcel);
    let envelope = district.and_then(|it| Envelope::of(parcel, city.parcels(), it).ok());
    let envelope = envelope.as_ref();
    let buildings = city.standing_on(&parcel.id);
    let frontage = envelope.map_or_else(
        || frontage_length(parcel, city.parcels()),
        |it| it.frontage_meters,
    );
    let district = district.map_or(parcel.zoning_district_id.as_str(), |it| it.id);
    let of_envelope = |text: fn(&Envelope) -> String| envelope.map_or("n/a".to_owned(), text);

    let mut rows = vec![
        row("Area", format!("{} m²", fixed(parcel.area_m2, 1))),
        row("Frontage", format!("{} m", fixed(frontage, 1))),
        row("Road frontage status", frontage_status(city, parcel)),
        row("District", district),
        row("Allowed FAR", of_envelope(|it| fixed(it.allowed_far, 2))),
        row(
            "Effective FAR",
            of_envelope(|it| fixed(it.effective_far, 2)),
        ),
        row(
            "Height",
            of_envelope(|it| format!("{} m", fixed(it.max_height_meters, 1))),
        ),
        row(
            "Coverage",
            of_envelope(|it| format!("{}%", fixed(it.effective_coverage_ratio * 100.0, 0))),
        ),
    ];
    if let Some(envelope) = envelope {
        rows.extend(largest_parking(envelope));
        rows.extend(parking(&buildings, envelope));
    }
    rows.extend(built(&buildings));
    rows.extend(ownership(city, parcel, &buildings));
    let near = city.nearness();
    let share = |share: Option<f64>| {
        share.map_or("not known yet".to_owned(), |it| {
            format!("{}% of the city's", fixed(it * 100.0, 0))
        })
    };
    rows.push(row("Jobs nearby", share(near.jobs(cell))));
    rows.push(row("People nearby", share(near.people(cell))));
    if let Some((zone, way)) = city.way_at(cell) {
        let what = if zone == ZoneKind::Residential {
            "Journeys from here"
        } else {
            "Journeys to here"
        };
        rows.push(row(
            what,
            format!("{}% as good as can be", fixed(way * 100.0, 0)),
        ));
        let goods = fixed(city.way_for_goods(cell) * 100.0, 0);
        rows.push(row(
            "Way out of the city",
            format!("{goods}% as short as can be"),
        ));
    }
    let around = city.surroundings();
    let paid = format!(
        "{}% of the usual price",
        fixed(around.sales(cell) * 100.0, 0)
    );
    rows.push(row("Homes sold nearby", paid));
    if around.blight(cell) > 0.0 {
        let blight = format!("{}% of the worst", fixed(around.blight(cell) * 100.0, 0));
        rows.push(row("Abandoned neighbors", blight));
    }
    let drivers = drivers(&buildings, envelope);
    let rules = envelope.map_or(&[][..], |it| &it.limiting_rules);
    let rules: Vec<_> = rules.iter().map(|&rule| rule_name(rule)).collect();
    let or_none = |parts: String| {
        if parts.is_empty() {
            "none".to_owned()
        } else {
            parts
        }
    };
    rows.extend([
        row("Redevelopment pressure", "not evaluated"),
        row("Positive drivers", or_none(drivers.join("; "))),
        row("Constraints", or_none(rules.join(", "))),
        row("Lineage", history(city, &parcel.id)),
    ]);
    Some(format!(
        r#"<section class="parcel-inspector"><h3>Parcel {}</h3><dl>{}</dl></section>"#,
        escape(&parcel.id),
        rows.concat()
    ))
}

fn frontage_status(city: &City, parcel: &Parcel) -> String {
    let frontages = city.frontages(parcel);
    if frontages.is_empty() {
        return "No recorded road frontage; this does not rule out other access. Review the parcel boundary and access easements.".to_owned();
    }
    let mut parts = Vec::new();
    for (frontage, before, after) in [
        (Frontage::Street, "Referenced road present", ""),
        (
            Frontage::Gone,
            "Referenced road missing",
            "; inspect or restore the road",
        ),
        (
            Frontage::Unknown,
            "Road reference unrecognized",
            "; inspect cadastral data",
        ),
    ] {
        let count = frontages.iter().filter(|&&it| it == frontage).count();
        if count > 0 {
            parts.push(format!("{before}: {count} frontage edge(s){after}"));
        }
    }
    parts.push("Based on current road cells and recorded frontage; this does not establish route connectivity or legal access.".to_owned());
    parts.join(". ")
}

fn largest_parking(envelope: &Envelope) -> [String; 4] {
    let required = envelope.required_parking_spaces;
    let provided = envelope.provided_parking_spaces_at_max_footprint;
    // Without open ground, only the street is left.
    let street = provided_parking(0.0, 0.0, envelope.frontage_meters);
    [
        row("Parking required (max envelope)", spaces(required)),
        row("Parking provided (max footprint)", spaces(provided)),
        row("Parking provided (curb frontage)", spaces(street)),
        row(
            "Parking shortfall (max envelope)",
            spaces(f64::max(0.0, required - provided)),
        ),
    ]
}

/// For the buildings that are there.
fn parking(buildings: &[&Building], envelope: &Envelope) -> Vec<String> {
    if buildings.is_empty() {
        return Vec::new();
    }
    let mut area_by_use = ByUse::default();
    let mut footprint = 0.0;
    for building in buildings {
        footprint += polygon_area(&building.footprint).expect("footprints were measured before");
        let usable = building.usable_floor_area_m2;
        let scale = if usable > 0.0 {
            building.gross_floor_area_m2 / usable
        } else {
            0.0
        };
        for part in building.floors.iter().flat_map(|floor| &floor.uses) {
            let area = area_by_use.get(part.kind) + part.floor_area_m2 * scale;
            area_by_use.set(part.kind, area);
        }
    }
    let required = required_parking_by_use(&area_by_use, &envelope.parking_per_100_m2);
    let provided = provided_parking(envelope.parcel_area_m2, footprint, envelope.frontage_meters);
    vec![
        row("Parking required (existing buildings)", spaces(required)),
        row("Parking provided (existing footprint)", spaces(provided)),
        row(
            "Parking shortfall (existing buildings)",
            spaces(f64::max(0.0, required - provided)),
        ),
    ]
}

fn far_of(buildings: &[&Building]) -> f64 {
    buildings.iter().fold(0.0, |sum, it| sum + it.far)
}

/// `None` without buildings.
fn average(buildings: &[&Building], of: fn(&Building) -> f64) -> Option<f64> {
    let sum = buildings.iter().fold(0.0, |sum, it| sum + of(it));
    (!buildings.is_empty()).then(|| sum / buildings.len() as f64)
}

fn built(buildings: &[&Building]) -> [String; 4] {
    let floors = buildings.iter().flat_map(|it| &it.floors);
    let uses = floors.flat_map(|it| &it.uses).map(|it| it.kind);
    let uses: BTreeSet<_> = uses.collect();
    let uses: Vec<_> = uses.into_iter().map(use_name).collect();
    let uses = if buildings.is_empty() {
        "none".to_owned()
    } else {
        uses.join(", ")
    };
    let condition = average(buildings, |it| it.lifecycle.condition);
    let age = average(buildings, |it| it.lifecycle.effective_age);
    [
        row("Building uses", uses),
        row("Realized FAR", fixed(far_of(buildings), 2)),
        row(
            "Condition",
            condition.map_or("vacant".to_owned(), |it| format!("{}/100", fixed(it, 0))),
        ),
        row(
            "Effective age",
            age.map_or("n/a".to_owned(), |it| fixed(it, 1)),
        ),
    ]
}

fn ownership(city: &City, parcel: &Parcel, buildings: &[&Building]) -> [String; 3] {
    let land = city.land();
    let building = buildings.first();
    let owner = land.owner_of(&parcel.id);
    let owner = owner.or_else(|| building?.owner_id.as_deref());
    let deal = land.last_deal(&parcel.id);
    let ground = deal.map(|it| it.land_value);
    let ground = ground.or_else(|| land.value_of(&parcel.id));
    let improvement = deal.map(|it| it.improvement_value);
    let improvement = improvement.or_else(|| building.map(|it| it.project_cost));
    let value = |value: Option<f64>| value.map_or("n/a".to_owned(), dollars);
    [
        row("Owner", owner.unwrap_or("unassigned")),
        row("Land value", value(ground)),
        row("Improvement value", value(improvement)),
    ]
}

/// What speaks for building something new.
fn drivers(buildings: &[&Building], envelope: Option<&Envelope>) -> Vec<String> {
    let mut drivers = Vec::new();
    if buildings.is_empty() {
        drivers.push("vacant parcel".to_owned());
    }
    let unused = envelope.map(|it| it.effective_far - far_of(buildings));
    if let Some(unused) = unused.filter(|&unused| unused > 0.05) {
        drivers.push(format!("{} unused FAR", fixed(unused, 2)));
    }
    let condition = average(buildings, |it| it.lifecycle.condition);
    if condition.is_some_and(|it| it < GOOD_CONDITION) {
        drivers.push("physical condition".to_owned());
    }
    drivers
}

fn history(city: &City, parcel: &str) -> String {
    let has = |ids: &[String]| ids.iter().any(|id| id == parcel);
    let event = |event: &ParcelLineageEvent| {
        let (sources, results) = (&event.source_parcel_ids, &event.resulting_parcel_ids);
        let kind = match event.kind {
            ParcelLineageKind::Split => "split",
            ParcelLineageKind::Assembly => "assembly",
            ParcelLineageKind::BoundaryAdjustment => "boundary-adjustment",
            ParcelLineageKind::RightOfWay => "right-of-way",
            ParcelLineageKind::Easement => "easement",
        };
        if has(results) {
            Some(format!("{kind} from {}", sources.join(", ")))
        } else {
            has(sources).then(|| format!("{kind} to {}", results.join(", ")))
        }
    };
    let events: Vec<_> = city
        .parcels()
        .list_lineage()
        .iter()
        .filter_map(event)
        .collect();
    if events.is_empty() {
        "original parcel".to_owned()
    } else {
        events.join("; ")
    }
}

/// A planning estimate when the player opens the disclosure. No title or map changes.
pub fn subdivision(city: &City, cell: usize) -> String {
    use prism_city::city::subdivision::Unsurveyed;
    let result = match city.subdivision_at(cell) {
        Err(reason) => {
            let text = match reason {
                Unsurveyed::NoParcel => "No parcel at this location.",
                Unsurveyed::Built => {
                    "A standing building occupies this parcel. The survey covers vacant lots only."
                }
                Unsurveyed::Occupied => "An existing use occupies part of this parcel.",
                Unsurveyed::Title => {
                    "This parcel has a recorded owner. Title division needs separate review."
                }
                Unsurveyed::Rules => {
                    "This parcel has individual zoning rules. Review them separately."
                }
                Unsurveyed::Easement => {
                    "This parcel has an easement. Its rights cannot be divided by this survey."
                }
                Unsurveyed::Shape => {
                    "Only rectangular parcels aligned to the map can be surveyed this way."
                }
                Unsurveyed::Extent => {
                    "This site is outside the map or exceeds the survey limit of 1,024 occupied-cell checks."
                }
                Unsurveyed::District => "No district lot-size and frontage minimums are available.",
                Unsurveyed::NoStreet => {
                    "No verified street frontage. No proposed lot can be credited with a street edge."
                }
            };
            format!("<p>{text}</p>")
        }
        Ok(s) => {
            let status = if s.meets_minimums() {
                "Meets the area and street-frontage minimums"
            } else {
                "Below the district minimum for area or live frontage"
            };
            let vertical = s.cut[0].x == s.cut[1].x;
            let (direction, a, b) = if vertical {
                ("north–south", "West lot", "East lot")
            } else {
                ("east–west", "North lot", "South lot")
            };
            let point = |p: prism_domain::cadastre::types::WorldPoint| {
                format!("({}, {})", fixed(p.x, 2), fixed(p.y, 2))
            };
            let lot = |i: usize| {
                format!(
                    "{} m² · {} m live street frontage",
                    fixed(s.areas[i], 1),
                    fixed(s.frontages[i], 1)
                )
            };
            format!(
                "<p>{status}.</p><dl>{}{}{}{}{}</dl>",
                row(
                    "District minimums",
                    format!(
                        "{}: {} m² and {} m street frontage per lot",
                        s.district,
                        fixed(s.min_area, 1),
                        fixed(s.min_frontage, 1)
                    )
                ),
                row(
                    "Proposed boundary",
                    format!(
                        "{direction}, {} to {} m (cadastral coordinates)",
                        point(s.cut[0]),
                        point(s.cut[1])
                    )
                ),
                row(a, lot(0)),
                row(b, lot(1)),
                row("Surveyed at", format!("Tick {}", s.tick))
            )
        }
    };
    format!(
        r#"<details data-testid="subdivision-survey"><summary>Subdivision survey</summary>{result}<p>Planning estimate only. Compares two centerline cuts; it does not issue permits, check building envelopes, or change parcel boundaries or ownership.</p></details>"#
    )
}

/// Administrative whole-parcel utility reserve, distinct from other easement types.
pub fn utility_corridor(city: &City, cell: usize) -> String {
    let Some(parcel) = city.parcel_at(cell) else {
        return String::new();
    };
    let (status, control) = if let Some(right) = city.utility_corridor_at(cell) {
        let Some(id) = right.parcel_ids.first() else {
            return String::new();
        };
        (
            format!(
                "Reserved for utilities: parcel {}. No new buildings, roads, rezoning or subdivision until released.",
                escape(id)
            ),
            format!(
                r#"<button type="button" class="action-btn" data-testid="release-utility-corridor" data-parcel="{}">Release municipal corridor</button>{}"#,
                escape(id),
                corridor_relocation(city, cell, id)
            ),
        )
    } else {
        let reason = city.can_reserve_utility_corridor(cell, &parcel.id);
        (
            match reason {
                Ok(()) => "No municipal corridor. This vacant municipal parcel can be reserved."
                    .to_owned(),
                Err(reason) => format!("No municipal corridor. {}", corridor_refusal(reason)),
            },
            if reason.is_ok() {
                format!(
                    r#"<button type="button" class="action-btn" data-testid="reserve-utility-corridor" data-parcel="{}">Reserve utility corridor</button>"#,
                    escape(&parcel.id)
                )
            } else {
                String::new()
            },
        )
    };
    format!(
        r#"<section data-testid="utility-corridor" class="panel-section"><h3 id="utility-corridor-heading" tabindex="-1">Utility corridor</h3><p>{status}</p><p>Reserve the whole existing parcel for future utilities. No pipes, ownership transfer or construction cost. Other easements cannot be removed here.</p>{control}</section>"#
    )
}

/// Show only actual eligible nearby replacement parcels; the city checks the
/// exact selected identity and geometry again when the order is submitted.
fn corridor_relocation(city: &City, cell: usize, source: &str) -> String {
    use prism_city::city::utility_corridors::CORRIDOR_RELOCATION_RADIUS;
    let candidates = city.corridor_relocation_candidates(cell, source);
    if candidates.is_empty() {
        return format!(
            "<p>No eligible replacement municipal parcel within {CORRIDOR_RELOCATION_RADIUS} cells. The existing corridor stays reserved.</p>"
        );
    }
    let width = city.world.terrain().grid.width;
    let options = candidates
        .iter()
        .map(|candidate| {
            let value = escape(&format!("{}:{}", candidate.cell, candidate.parcel));
            let (x, y) = (candidate.cell % width, candidate.cell / width);
            format!(r#"<option value="{value}">Tile ({x}, {y})</option>"#)
        })
        .collect::<String>();
    format!(
        r#"<p>Relocate the legal reserve to an eligible surveyed parcel within {CORRIDOR_RELOCATION_RADIUS} cells before releasing this parcel. No physical utility or plant moves.</p><label class="field-row">Replacement parcel<select data-testid="utility-corridor-relocation-target"><option value="">Choose replacement</option>{options}</select></label><button type="button" class="action-btn" data-testid="relocate-utility-corridor" data-parcel="{}">Relocate municipal corridor</button>"#,
        escape(source)
    )
}

pub fn corridor_refusal(reason: prism_city::city::utility_corridors::Refusal) -> &'static str {
    use prism_city::city::utility_corridors::Refusal;
    match reason {
        Refusal::NoParcel => "Select a surveyed parcel.",
        Refusal::Changed => "The parcel has changed. Review the current survey.",
        Refusal::Owned => "Private titles cannot be reserved here.",
        Refusal::Occupied => "The parcel must be entirely vacant and zoned.",
        Refusal::ExistingRights => "Existing parcel rights must be resolved first.",
        Refusal::NotZoned => "A surveyed parcel with a valid zoning district is required.",
        Refusal::Geometry => "The parcel cannot contain the proposed corridor.",
        Refusal::NoCorridor => "There is no municipal utility corridor to release.",
        Refusal::SameParcel => "Choose a different replacement parcel.",
    }
}
