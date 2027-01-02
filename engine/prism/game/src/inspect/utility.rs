//! Power stations, water plants and old landfills.

use prism_city::batteries::FLOW;
use prism_city::breakdowns::SAFE_CONDITION;
use prism_city::city::City;
use prism_city::power::StationStatus;
use prism_city::storms;
use prism_city::utilities::{SEWAGE_QUEUE, Utility, UtilityKind, WATER_STORAGE};
use prism_city::water::SourceKind;

use super::{Inspection, source};
use crate::numbers::{fixed, plain};
use crate::panels::drought;
use crate::panels::rows::{capitalized, percent};

pub fn facility(city: &City, utility: &Utility) -> Inspection {
    let mut lines = vec![
        format!("ID: {}", utility.id),
        "Operating cost is included in recurring city expenses.".to_owned(),
    ];
    lines.extend(health(city, utility));
    lines.extend(exposure(city, utility));
    match utility.kind {
        UtilityKind::Power => {
            lines.extend(source::weather(city, utility.source));
            let last = city.station(&utility.id).map(|it| it.1);
            lines.extend(source::battery(city, utility.cell, last));
            lines.extend(station(city, utility));
        }
        UtilityKind::Water => lines.extend(plant(city, &utility.id, utility.cell)),
        UtilityKind::Landfill => {}
    }
    Inspection {
        kind: "utility",
        title: match utility.kind {
            UtilityKind::Power => source::title(utility.source).to_owned(),
            kind => format!("{} facility", capitalized(kind.name())),
        },
        lines,
    }
}

fn health(city: &City, utility: &Utility) -> Option<String> {
    let care = city.utility_care(utility.cell)?;
    let condition = fixed(care.health.condition, 1);
    let state = match care.health.repaired_tick {
        Some(_) if city.is_flooded(utility.cell) => {
            "It stopped under water. Crews begin once the water is gone.".to_owned()
        }
        Some(ready) => format!("Broken down. The crew is done at tick {ready}."),
        None if care.health.condition < SAFE_CONDITION => {
            "It can break down, and more often the more it is worn.".to_owned()
        }
        None if care.health.condition < 100.0 => "Only a storm can break it.".to_owned(),
        None => "It is too sound to break down.".to_owned(),
    };
    Some(format!("Condition: {condition}%. {state}"))
}

/// What a storm could do to it. `None` if it is broken or as good as new.
fn exposure(city: &City, utility: &Utility) -> Option<String> {
    let health = city.utility_care(utility.cell)?.health;
    let risk = storms::risk(health.condition);
    let is_exposed = !health.is_broken() && risk > 0.0;
    is_exposed.then(|| {
        format!(
            "The worst storm breaks it with a chance of {}.",
            percent(risk)
        )
    })
}

fn station(city: &City, utility: &Utility) -> Vec<String> {
    let Some((tick, station)) = city.station(&utility.id) else {
        return vec![
            "Power maintenance status: pending next utility pass.".to_owned(),
            "Alternate feeder supply: pending next utility pass".to_owned(),
        ];
    };
    let status = match station.status {
        StationStatus::Online => "Online",
        StationStatus::Offline => "Offline for planned maintenance",
        StationStatus::Deferred => "Maintenance deferred to protect feeder coverage",
        StationStatus::Disconnected => "No connected feeder",
        StationStatus::PrimaryIsolated => "Primary feeder isolated; no usable alternate feeder",
        StationStatus::Broken => "Broken down",
    };
    let mut lines = vec![format!(
        "{status}: {} effective of {} rated power units at tick {tick}.",
        plain(station.capacity),
        plain(utility.source.rating() + utility.battery.map_or(0.0, |_| FLOW))
    )];
    if let Some(next) = station.next_tick {
        lines.push(format!(
            "Next planned maintenance opportunity: tick {next}."
        ));
    }
    let export = if utility.is_primary_isolated {
        "Additional alternate feeder exports"
    } else {
        "Alternate feeder supply"
    };
    lines.push(format!(
        "{export}: {} power units in the last utility pass",
        fixed(station.backup, 2)
    ));
    lines
}

fn plant(city: &City, name: &str, cell: usize) -> Vec<String> {
    let plant = city.plant(name).expect("it was found on the map");
    let mut lines = vec![format!(
        "Storage: {} / {WATER_STORAGE} units",
        plant.stored_water
    )];
    if city.groundwater().site_rated() {
        lines.push(format!(
            "Deep well site rating enabled; modeled depth: {} m.",
            fixed(city.world.terrain().groundwater_depth[cell], 2)
        ));
    }
    if let Some((tick, water)) = plant.water {
        lines.extend([
            format!(
                "Production: {} units/pass · Delivered: {} · Spilled: {}",
                water.production_units, water.delivered_units, water.spilled_units
            ),
            format!(
                "Zone demand: {} units · Zone delivered: {} units",
                water.zone_demand_units, water.zone_delivered_units
            ),
            format!(
                "Backup water supplied: {} units (tick {tick})",
                water.alternate_delivered_units
            ),
        ]);
        lines.push(drought::source(city, water.intake.map(|it| it.kind)));
        lines.extend(source(
            city,
            name,
            tick,
            water.connected,
            water.intake_units(),
        ));
        if water.well_units > 0 || city.groundwater().site_rated() && city.groundwater().has_wells()
        {
            lines.push(format!("Deep wells: {} units/pass", water.well_units));
        }
    } else {
        lines.push("Water flows: pending next pass".to_owned());
    }
    lines.push(format!(
        "Wastewater pending: {} / {SEWAGE_QUEUE} units",
        plant.queued_sewage
    ));
    if let Some(sewage) = plant.sewage {
        let treated = sewage.treated_units;
        let reclaimed = sewage.reclaimed_units;
        let discharged = treated - reclaimed;
        lines.push(format!(
            "Wastewater collected: {} units · Treated: {treated} units · Discharged: {discharged} units",
            sewage.collected_units
        ));
        if reclaimed > 0 || city.reuses_water() {
            lines.push(format!(
                "Advanced treatment: {reclaimed} units returned to this tank in the last pass."
            ));
        }
        lines.push(format!(
            "Zone wastewater inflow: {} units · Zone treated: {} units",
            sewage.zone_inflow_units, sewage.zone_treated_units
        ));
    }
    lines
}

/// The lake or river that a plant shares with others.
fn source(city: &City, name: &str, tick: u64, connected: bool, produced: u64) -> Vec<String> {
    let Some(share) = city.source_share(name) else {
        return vec![format!(
            "No mapped shared intake in the last water pass (tick {tick})."
        )];
    };
    let kind = match share.kind {
        SourceKind::Lake => "lake",
        SourceKind::River => "river",
        SourceKind::Channel => "channel",
    };
    let all = format!(
        "Mapped {kind} intake at tick {tick}: {} / {} units used · {} connected {} · {} unused",
        share.used_units,
        share.yield_units,
        share.pumps,
        if share.pumps == 1 { "pump" } else { "pumps" },
        share.yield_units - share.used_units
    );
    let own = if connected {
        format!(
            "This pump produced {produced} units · {} available at its turn · lift limit {}{}{}",
            share.available_units,
            share.pump_limit_units,
            if share.is_short() {
                " · Source budget limited production"
            } else {
                ""
            },
            if share.is_high() {
                " · Lift reduced rated capacity"
            } else {
                ""
            }
        )
    } else {
        "This pump was disconnected in that pass and used none of the source budget.".to_owned()
    };
    let mut lines = vec![all, own];
    if share.reserved_units > 0 {
        lines.push(format!(
            "Drought reserve at tick {tick}: {} source units withheld once, outside the available cap.",
            share.reserved_units
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alerts::alerts;
    use crate::inspect::controls::utility_care;
    use prism_domain::utility_condition::SavedUtilityCondition;

    fn with(condition: f64, repaired_tick: Option<u64>) -> (City, Utility) {
        let mut save = City::living().ok().unwrap().saved();
        let first = save.city.utilities.facilities[0].id.clone();
        save.city.utility_condition = Some(vec![SavedUtilityCondition {
            facility_id: first,
            condition,
            repaired_tick,
        }]);
        let city = City::load(serde_json::to_string(&save).unwrap().as_bytes()).unwrap();
        let utility = city.utilities().list()[0].clone();
        (city, utility)
    }

    #[test]
    fn players_read_how_worn_a_station_is_and_what_an_overhaul_costs() {
        let (city, station) = with(62.5, None);
        let lines = facility(&city, &station).lines;
        let told = "Condition: 62.5%. It can break down, and more often the more it is worn.";
        assert!(lines.contains(&told.to_owned()), "{lines:?}");
        let html = utility_care(&city, station.cell);
        assert!(html.contains("Overhaul for $5,400</button>"), "{html}");
        assert!(!alerts(&city).iter().any(|it| it.name == "power-breakdown"));

        let (city, station) = with(99.0, None);
        let html = utility_care(&city, station.cell);
        assert!(!html.contains("<button"), "{html}");
        let landfill = &city.utilities().list()[2];
        assert_eq!(utility_care(&city, landfill.cell), "");
    }

    #[test]
    fn players_hear_of_breakdowns_and_can_hire_a_crew() {
        let city = City::living().ok().unwrap();
        let ready = city.tick.next_multiple_of(10) + 100;
        let (mut city, station) = with(40.0, Some(ready));
        let alerts = alerts(&city);
        let alert = alerts.iter().find(|it| it.name == "power-breakdown");
        assert!(
            alert
                .unwrap()
                .text
                .starts_with("1 power station broken down.")
        );
        let html = utility_care(&city, station.cell);
        assert!(html.contains("Hire a crew for $2,250</button>"), "{html}");

        city.rush_repair(station.cell).unwrap();
        let html = utility_care(&city, station.cell);
        assert!(!html.contains("<button"), "{html}");
        let statement = crate::panels::budget::cash_statement(&city);
        let renewals = "Maintenance and renewals</dt><dd>In $0.00 · Out $2,250.00";
        assert!(statement.contains(renewals), "{statement}");
    }
}
