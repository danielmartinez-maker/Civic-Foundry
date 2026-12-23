//! Power stations, water plants and old landfills.

use prism_city::city::City;
use prism_city::power::StationStatus;
use prism_city::utilities::{POWER_CAPACITY, SEWAGE_QUEUE, Utility, UtilityKind, WATER_STORAGE};
use prism_city::water::SourceKind;

use super::Inspection;
use crate::numbers::{fixed, plain};
use crate::panels::rows::capitalized;

pub fn facility(city: &City, utility: &Utility) -> Inspection {
    let mut lines = vec![
        format!("ID: {}", utility.id),
        "Operating cost is included in recurring city expenses.".to_owned(),
    ];
    match utility.kind {
        UtilityKind::Power => lines.extend(station(city, &utility.id)),
        UtilityKind::Water => lines.extend(plant(city, &utility.id)),
        UtilityKind::Landfill => {}
    }
    Inspection {
        kind: "utility",
        title: format!("{} facility", capitalized(utility.kind.name())),
        lines,
    }
}

fn station(city: &City, name: &str) -> Vec<String> {
    let Some((tick, station)) = city.station(name) else {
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
    };
    let mut lines = vec![format!(
        "{status}: {} effective of {} rated power units at tick {tick}.",
        plain(station.capacity),
        plain(POWER_CAPACITY)
    )];
    if let Some(next) = station.next_tick {
        lines.push(format!(
            "Next planned maintenance opportunity: tick {next}."
        ));
    }
    lines.push(format!(
        "Alternate feeder supply: {} power units in the last utility pass",
        fixed(station.backup, 2)
    ));
    lines
}

fn plant(city: &City, name: &str) -> Vec<String> {
    let plant = city.plant(name).expect("it was found on the map");
    let mut lines = vec![format!(
        "Storage: {} / {WATER_STORAGE} units",
        plant.stored_water
    )];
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
        lines.extend(source(
            city,
            name,
            tick,
            water.connected,
            water.production_units,
        ));
    } else {
        lines.push("Water flows: pending next pass".to_owned());
    }
    lines.push(format!(
        "Wastewater pending: {} / {SEWAGE_QUEUE} units",
        plant.queued_sewage
    ));
    if let Some(sewage) = plant.sewage {
        let treated = sewage.treated_units;
        lines.push(format!(
            "Wastewater collected: {} units · Treated: {treated} units · Discharged: {treated} units",
            sewage.collected_units
        ));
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
    vec![all, own]
}
