//! Power, and the water that plants could supply on paper, from
//! `UtilitySystem.evaluate`. What water really arrives is in `water`.

use serde::Serialize;

use prism_domain::compat::city_save::SupplyTotals;
use prism_domain::js_math::{round, total};

use crate::renewables::Skies;
use crate::road_groups::{RoadGroups, largest};
use crate::utilities::{Consumer, Utilities, Utility, UtilityKind, WATER_CAPACITY};

/// Each station needs maintenance once in this many ticks.
const MAINTENANCE_CYCLE: u64 = 2_400;
const MAINTENANCE_TICKS: u64 = 10;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Rating {
    pub power: SupplyTotals,
    pub water: SupplyTotals,
    /// Row by row.
    pub buildings: Vec<BuildingRating>,
    /// In order of their names.
    pub stations: Vec<Station>,
}

/// Which part of its demand a building gets.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct BuildingRating {
    pub cell: usize,
    pub power: f64,
    pub water: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StationStatus {
    Online,
    /// Out for maintenance.
    Offline,
    /// Due for maintenance, but nothing can take over.
    Deferred,
    /// Not beside a road.
    Disconnected,
    /// Broken down.
    Broken,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Station {
    pub facility_id: String,
    pub status: StationStatus,
    /// When maintenance is next due, for stations the game named.
    pub next_tick: Option<u64>,
    pub capacity: f64,
    /// Sent to other groups of roads.
    pub backup: f64,
    /// How much of what it could give is needed, from 0 to 1.
    pub load: f64,
}

/// `consumers` are row by row, because the order of adding up matters.
pub fn rate(
    utilities: &Utilities,
    groups: &RoadGroups,
    consumers: &[Consumer],
    tick: u64,
    skies: Skies,
) -> Rating {
    let mut stations = maintain(&utilities.of_kind(UtilityKind::Power), groups, tick, skies);
    let mut power = Network::new(groups);
    let mut water = Network::new(groups);
    for (station, row) in &stations {
        if let Some(&group) = groups.beside(station.cell).first() {
            power.capacity[group] += row.capacity;
            if station.source.is_clean() {
                power.clean[group] += row.capacity;
            }
        }
    }
    for plant in utilities.of_kind(UtilityKind::Water) {
        if let Some(&group) = groups.beside(plant.cell).first() {
            water.capacity[group] += WATER_CAPACITY as f64;
        }
    }

    let links: Vec<_> = consumers
        .iter()
        .map(|consumer| {
            let beside = groups.beside(consumer.cell);
            (
                power.connect(&beside, consumer.power_demand),
                water.connect(&beside, consumer.water_demand as f64),
            )
        })
        .collect();
    share_spare_power(&mut stations, groups, &mut power);
    // Backup was allocated from the component's surplus. Reserve the exporting
    // capacity before splitting the remaining home load among its generators.
    // Otherwise two generators can share home demand, overfill one with exports,
    // and silently lose the overflow when its utilization is clamped to 100%.
    let mut exported = vec![[0.0; 2]; groups.count()];
    for (station, row) in &stations {
        if let Some(&group) = groups.beside(station.cell).first() {
            let source = usize::from(!station.source.is_clean());
            exported[group][source] += row.backup;
        }
    }
    for (station, row) in &mut stations {
        if let Some(&group) = groups.beside(station.cell).first() {
            row.load = power.load(group, row, station.source.is_clean(), exported[group]);
        }
    }

    let mut served = [0.0, 0.0];
    let buildings = consumers
        .iter()
        .zip(links)
        .map(|(consumer, links)| {
            let rating = BuildingRating {
                cell: consumer.cell,
                power: power.ratio(links.0),
                water: water.ratio(links.1),
            };
            served[0] += consumer.power_demand * rating.power;
            served[1] += consumer.water_demand as f64 * rating.water;
            rating
        })
        .collect();
    Rating {
        power: power.totals(served[0]),
        water: water.totals(served[1]),
        buildings,
        stations: stations.into_iter().map(|(_, row)| row).collect(),
    }
}

/// Works out which station is out for maintenance. There is one at most.
fn maintain<'a>(
    stations: &[&'a Utility],
    groups: &RoadGroups,
    tick: u64,
    skies: Skies,
) -> Vec<(&'a Utility, Station)> {
    let placed: Vec<_> = stations
        .iter()
        .map(|station| (*station, groups.beside(station.cell)))
        .collect();
    let mut is_one_out = false;
    placed
        .iter()
        .map(|(station, beside)| {
            let start = station.number().map(|number| {
                let turn = (number - 1) % (MAINTENANCE_CYCLE / MAINTENANCE_TICKS);
                MAINTENANCE_CYCLE + turn * MAINTENANCE_TICKS
            });
            let since = start.and_then(|start| tick.checked_sub(start));
            let is_due = since.is_some_and(|since| since % MAINTENANCE_CYCLE < MAINTENANCE_TICKS);
            let can_replace = |(other, others): &(&Utility, Vec<usize>)| {
                other.id != station.id
                    && !other.health.is_broken()
                    && others.first() == beside.first()
                    && (station.is_isolated
                        || beside.len() == 1
                        || !other.is_isolated && beside.iter().all(|group| others.contains(group)))
            };
            let status = if beside.is_empty() {
                StationStatus::Disconnected
            } else if station.health.is_broken() {
                StationStatus::Broken
            } else if is_due && !is_one_out && placed.iter().any(can_replace) {
                is_one_out = true;
                StationStatus::Offline
            } else if is_due {
                StationStatus::Deferred
            } else {
                StationStatus::Online
            };
            let row = Station {
                facility_id: station.id.clone(),
                status,
                next_tick: start.map(|start| match since {
                    None => start,
                    Some(since) => start + (since / MAINTENANCE_CYCLE + 1) * MAINTENANCE_CYCLE,
                }),
                capacity: match status {
                    StationStatus::Online | StationStatus::Deferred => skies.output(station.source),
                    StationStatus::Offline
                    | StationStatus::Disconnected
                    | StationStatus::Broken => 0.0,
                },
                backup: 0.0,
                load: 0.0,
            };
            (*station, row)
        })
        .collect()
}

/// Lets stations between groups of roads send spare power from their first group
/// to the others. That group's own buildings go first, and what arrives is not
/// passed on.
fn share_spare_power(
    stations: &mut [(&Utility, Station)],
    groups: &RoadGroups,
    power: &mut Network,
) {
    // In hundredths, which are whole.
    let hundredths = |value: f64| f64::max(0.0, round(value * 100.0));
    let balances = || power.capacity.iter().zip(&power.demand);
    let mut spare: Vec<_> = balances()
        .map(|(has, needs)| hundredths(has - needs))
        .collect();
    let mut short: Vec<_> = balances()
        .map(|(has, needs)| hundredths(needs - has))
        .collect();
    for (station, row) in stations {
        let beside = groups.beside(station.cell);
        let Some((&home, others)) = beside.split_first() else {
            continue;
        };
        if row.capacity == 0.0 || station.is_isolated {
            continue;
        }
        let mut sent = 0.0;
        for &group in others {
            let units = spare[home]
                .min(short[group])
                .min(row.capacity * 100.0 - sent);
            spare[home] -= units;
            short[group] -= units;
            power.backup[group] += units;
            sent += units;
        }
        row.backup = sent / 100.0;
    }
}

/// What is supplied and needed in each group of roads.
struct Network {
    capacity: Vec<f64>,
    /// The part of it from wind and sun.
    clean: Vec<f64>,
    demand: Vec<f64>,
    /// Hundredths from elsewhere.
    backup: Vec<f64>,
    /// Also of buildings away from roads.
    total_demand: f64,
}

impl Network {
    fn new(groups: &RoadGroups) -> Self {
        let zeros = vec![0.0; groups.count()];
        Self {
            capacity: zeros.clone(),
            clean: zeros.clone(),
            demand: zeros.clone(),
            backup: zeros,
            total_demand: 0.0,
        }
    }

    /// Joins a building to the group beside it that has the most.
    fn connect(&mut self, beside: &[usize], demand: f64) -> Option<usize> {
        self.total_demand += demand;
        let group = largest(beside, &self.capacity)?;
        self.demand[group] += demand;
        Some(group)
    }

    /// Wind and sun supply home demand first from capacity not reserved for
    /// backup. Equal kinds share their available home capacity proportionally.
    fn load(&self, group: usize, station: &Station, is_clean: bool, exported: [f64; 2]) -> f64 {
        if station.capacity == 0.0 {
            return 0.0;
        }
        let demand = self.demand[group];
        let clean = f64::max(0.0, self.clean[group] - exported[0]);
        let gas = f64::max(0.0, self.capacity[group] - self.clean[group] - exported[1]);
        let ratio = |needed: f64, available: f64| {
            if available == 0.0 {
                0.0
            } else {
                (needed / available).clamp(0.0, 1.0)
            }
        };
        let own = if is_clean {
            ratio(demand, clean)
        } else {
            ratio(demand - clean, gas)
        };
        // Keep the previous arithmetic on networks without an intertie to preserve
        // exact deterministic dispatch. Capacity and backup are nonnegative.
        if exported == [0.0; 2] {
            return own;
        }
        let available = f64::max(0.0, station.capacity - station.backup);
        ((own * available + station.backup) / station.capacity).clamp(0.0, 1.0)
    }

    fn ratio(&self, group: Option<usize>) -> f64 {
        match group {
            None => 0.0,
            Some(group) if self.demand[group] == 0.0 => 1.0,
            Some(group) => {
                let supply = self.capacity[group] + self.backup[group] / 100.0;
                f64::min(1.0, supply / self.demand[group])
            }
        }
    }

    fn totals(&self, served: f64) -> SupplyTotals {
        let demand = self.total_demand;
        SupplyTotals {
            production: total(self.capacity.iter().copied()),
            demand,
            served,
            unserved: f64::max(0.0, demand - served),
            service_ratio: if demand == 0.0 { 1.0 } else { served / demand },
        }
    }
}

#[cfg(test)]
mod dec26_audit_power {
    use super::*;
    use crate::{
        building_types::DEFINITIONS,
        renewables::Source,
        roads::{RoadKind, Roads},
    };
    use prism_domain::compat::city_save::SavedUtilities;
    use prism_world::drainage::Grid;
    #[test]
    fn each_station_meters_home_and_exported_power() {
        let width = 64;
        let grid = Grid { width, height: 5 };
        let roads = Roads::from_cells(
            (0..width * 5)
                .map(|at| matches!(at / width, 1 | 3).then_some(RoadKind::Local))
                .collect(),
        );
        let groups = RoadGroups::build(&roads, grid);
        let mut utilities = Utilities::load(
            SavedUtilities {
                facilities: vec![],
                next_id: 1,
                isolated_plants: vec![],
                stored_water: None,
                queued_sewage: None,
                condition: vec![],
            },
            &grid,
            1,
        )
        .unwrap();
        utilities.add(UtilityKind::Power, 2 * width);
        utilities.add(UtilityKind::Power, width - 1);
        let skies = Skies::at(7, 10);
        for sources in [
            [Source::Gas, Source::Gas],
            [Source::Wind, Source::Wind],
            [Source::Gas, Source::Wind],
            [Source::Wind, Source::Gas],
        ] {
            for (station, source) in utilities
                .of_kind_mut(UtilityKind::Power)
                .into_iter()
                .zip(sources)
            {
                station.source = source;
            }
            let cap = sources.iter().map(|&s| skies.output(s)).sum::<f64>() / 2.0;
            let load = |cell| Consumer {
                cell,
                definition: &DEFINITIONS[0],
                power_demand: cap / 30.0,
                water_demand: 1,
            };
            let consumers: Vec<_> = (1..51)
                .chain(4 * width + 1..4 * width + 11)
                .map(load)
                .collect();
            let rated = rate(&utilities, &groups, &consumers, 10, skies);
            let made: f64 = rated.stations.iter().map(|s| s.load * s.capacity).sum();
            assert!(rated.stations[0].backup > 0.0);
            assert!(
                rated
                    .stations
                    .iter()
                    .all(|station| (0.0..=1.0).contains(&station.load))
            );
            for station in &rated.stations {
                assert!(station.capacity * station.load + 1e-9 >= station.backup);
            }
            assert!((rated.power.served - made).abs() < 0.01);
        }
    }
}
