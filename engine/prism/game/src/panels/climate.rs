//! What warming or a storm would do to a place, from `Hud.ts`.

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
