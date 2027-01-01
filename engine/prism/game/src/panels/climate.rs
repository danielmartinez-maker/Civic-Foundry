//! What warming or a storm would do to a place.

use prism_city::city::City;
use prism_city::city::sights::{StormReading, StormRefusal, StormTest};
use prism_world::climate::Scenario;

use crate::inspect::season_name;
use crate::numbers::{fixed, plain, whole};

const OUTSIDE: &str = "That tile is outside the map. Enter coordinates from the Inspector.";

fn scenario_name(scenario: Scenario) -> &'static str {
    match scenario {
        Scenario::Baseline => "Unforced baseline",
        Scenario::Moderate => "Moderate warming",
        Scenario::High => "High warming",
    }
}

/// A place some years from now with and without warming, by line. `None` if there are not
/// that many years.
pub fn warming(city: &City, x: f64, y: f64, years: f64, scenario: Scenario) -> Option<Vec<String>> {
    let outlook = scenario.outlook(city.tick as f64, years)?;
    let Some(cell) = city.world.terrain().grid.cell_at(x, y) else {
        return Some(vec![OUTSIDE.to_owned()]);
    };
    let heat = city.heat_at(cell, outlook.target_tick as u64);
    let pair = |celsius: f64| {
        let warmed = fixed(outlook.warm(celsius), 1);
        format!("{} → {warmed} °C", fixed(celsius, 1))
    };
    let air = heat.local.air_temperature;
    let cooling = city.cooling_for(cell, air);
    let cooling = cooling.zip(city.cooling_for(cell, outlook.warm(air)));
    Some(vec![
        format!(
            "Tile ({}, {}) at tick {}, {} years from tick {}. {}, {}% surface wetness in both paths.",
            plain(x),
            plain(y),
            plain(outlook.target_tick),
            plain(years),
            city.tick,
            season_name(heat.weather.season),
            whole(heat.wetness * 100.0),
        ),
        format!(
            "Unforced baseline → {} (+{} °C imposed warming).",
            scenario_name(scenario),
            fixed(outlook.warming, 1),
        ),
        format!(
            "Regional air: {}. Local air: {}.",
            pair(heat.weather.reference_temperature),
            pair(air),
        ),
        match cooling {
            Some((now, warmed)) => format!(
                "Modeled cooling demand: {} → {} power units. No grid allocation is run.",
                fixed(now, 2),
                fixed(warmed, 2),
            ),
            None => {
                "No occupied home or business on this tile to estimate cooling demand.".to_owned()
            }
        },
    ])
}

/// The same storm on a place as it is, and with more or less of it sealed, by line.
pub fn storm(city: &City, x: f64, y: f64, test: StormTest) -> Vec<String> {
    let [now, then] = match city.compare_storms(x, y, test) {
        Ok(readings) => readings,
        Err(refusal) => {
            let reason = match refusal {
                StormRefusal::OutsideMap => "That tile is outside the current map.",
                StormRefusal::MapTooLarge => {
                    "This comparison is available on maps up to 20,000 tiles."
                }
                StormRefusal::OpenWater => {
                    "Choose a land tile. Open water cannot be retrofitted in this comparison."
                }
                StormRefusal::Input => "Use whole numbers within the input limits.",
            };
            return vec![reason.to_owned()];
        }
    };
    let pair = |of: fn(&StormReading) -> f64| {
        format!("{} → {} m³", fixed(of(&now), 1), fixed(of(&then), 1))
    };
    vec![
        format!(
            "Tile ({}, {}) at tick {}: {}% → {}% sealed.",
            plain(x),
            plain(y),
            city.tick,
            plain(now.sealed_percent),
            plain(then.sealed_percent),
        ),
        format!(
            "Modeled flood depth at tile: {} → {} m.",
            fixed(now.depth_meters, 3),
            fixed(then.depth_meters, 3),
        ),
        format!(
            "City rainfall: {} m³ in both runs. Infiltration: {}.",
            fixed(now.totals.rainfall, 1),
            pair(|it| it.totals.infiltration),
        ),
        format!(
            "City runoff: {}. Overbank water: {}.",
            pair(|it| it.totals.rainfall - it.totals.infiltration),
            pair(|it| it.totals.overbank),
        ),
        format!(
            "Retained: {}. Exported: {}.",
            pair(|it| it.totals.retained),
            pair(|it| it.totals.exported),
        ),
        "Estimate only. Roads and occupied lots are treated as sealed; all other tiles retain their modeled soil. Re-run after editing the city.".to_owned(),
    ]
}

/// Storage at one inlet and the volume that still reaches the mapped outlet.
pub fn detention(
    city: &City,
    x: f64,
    y: f64,
    test: prism_world::detention::DetentionTest,
) -> Vec<String> {
    use prism_world::detention::DetentionRefusal;
    use prism_world::survey::OutletKind;

    let view = match city.compare_detention(x, y, test) {
        Ok(view) => view,
        Err(reason) => {
            let text = match reason {
                DetentionRefusal::OutsideMap => "That tile is outside the current map.",
                DetentionRefusal::MapTooLarge => {
                    "This comparison is available on maps up to 20,000 tiles."
                }
                DetentionRefusal::OpenWater => "Choose dry land rather than open water.",
                DetentionRefusal::Channel => {
                    "Choose land beside the stream rather than an existing channel."
                }
                DetentionRefusal::Sealed => "Choose a tile away from roads and occupied buildings.",
                DetentionRefusal::Input => "Use whole numbers within the input limits.",
                DetentionRefusal::Drainage => {
                    "The map could not provide a valid stormwater comparison here."
                }
            };
            return vec![text.to_owned()];
        }
    };
    let kind = match view.outlet_kind {
        OutletKind::MapEdge => "map edge",
        OutletKind::Internal => "internal low point",
        OutletKind::Lake => "lake",
        OutletKind::River => "river",
        OutletKind::Coast => "coast",
    };
    let [before, after] = view.totals;
    vec![
        format!("Tile ({}, {}) at tick {}: no basin → proposed basin.", plain(x), plain(y), city.tick),
        format!("Contributing land: {} m². Runoff arriving at inlet: {} m³.",
            whole(view.contributing_area_m2), fixed(view.inflow_m3, 1)),
        format!("Captured: {} m³. Storage unused: {} m³. Runoff bypassing the basin: {} m³.",
            fixed(view.captured_m3, 1), fixed(view.unused_m3, 1), fixed(view.bypass_m3, 1)),
        format!("Outlet ({}, {}), {}: {} → {} m³ reaching it.",
            view.outlet.0, view.outlet.1, kind, fixed(view.outlet_m3[0], 1), fixed(view.outlet_m3[1], 1)),
        format!("Modeled outlet overbank depth: {} → {} m. Citywide overbank water: {} → {} m³.",
            fixed(view.outlet_depth_m[0], 3), fixed(view.outlet_depth_m[1], 3),
            fixed(before.overbank, 1), fixed(after.overbank, 1)),
        "No basin is built. The model assumes an empty basin and counts storm totals, not peak flow, drawdown or site suitability.".to_owned(),
    ]
}
