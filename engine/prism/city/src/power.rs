//! Power, and the water that plants could supply on paper, from
//! `UtilitySystem.evaluate`. What water really arrives is in `water`.

use serde::Serialize;

use prism_domain::compat::city_save::SupplyTotals;
use prism_domain::js_math::{round, total};

use crate::batteries;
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
    /// With what its battery can add.
    pub capacity: f64,
    /// Sent to other groups of roads.
    pub backup: f64,
    /// How much of what it could give is needed, from 0 to 1.
    pub load: f64,
    /// What its battery can give now.
    pub battery: f64,
    /// What its battery gives.
    pub drawn: f64,
    /// What its battery takes in of the power that nobody needs.
    pub charged: f64,
    /// What wind and sun give there and nobody needs, before batteries.
    pub surplus: f64,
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
                power.clean[group] += row.capacity - row.battery;
                power.batteries[group] += row.battery;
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
    for (station, row) in &mut stations {
        if let Some(&group) = groups.beside(station.cell).first() {
            power.use_station(group, row, station.source.is_clean());
        }
    }
    charge(&mut stations, groups, power.capacity.len());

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
            let gives = matches!(status, StationStatus::Online | StationStatus::Deferred);
            let battery = station
                .battery
                .filter(|_| gives)
                .map_or(0.0, batteries::output);
            let row = Station {
                facility_id: station.id.clone(),
                status,
                next_tick: start.map(|start| match since {
                    None => start,
                    Some(since) => start + (since / MAINTENANCE_CYCLE + 1) * MAINTENANCE_CYCLE,
                }),
                capacity: if gives {
                    skies.output(station.source) + battery
                } else {
                    0.0
                },
                backup: 0.0,
                load: 0.0,
                battery,
                drawn: 0.0,
                charged: 0.0,
                surplus: 0.0,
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

/// Lets the batteries of each group of roads take in what wind and sun give there and
/// nobody needs. Batteries that can take more get more.
fn charge(stations: &mut [(&Utility, Station)], groups: &RoadGroups, count: usize) {
    let mut surplus = vec![0.0; count];
    let mut room = vec![0.0; count];
    let room_of = |station: &Utility, row: &Station| {
        let is_on = matches!(row.status, StationStatus::Online | StationStatus::Deferred);
        let battery = station.battery.filter(|_| is_on);
        battery.map_or(0.0, batteries::input)
    };
    let home = |station: &Utility| groups.beside(station.cell).first().copied();
    for (station, row) in stations.iter() {
        if let Some(group) = home(station) {
            surplus[group] += row.surplus;
            room[group] += room_of(station, row);
        }
    }
    for (station, row) in stations {
        if let Some(group) = home(station).filter(|&it| room[it] > 0.0) {
            let share = f64::min(1.0, surplus[group] / room[group]);
            row.charged = room_of(station, row) * share;
        }
    }
}

/// What is supplied and needed in each group of roads.
struct Network {
    capacity: Vec<f64>,
    /// The part of it from wind and sun.
    clean: Vec<f64>,
    /// The part of it that batteries can give.
    batteries: Vec<f64>,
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
            batteries: zeros.clone(),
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

    /// Finds out how much a station gives. Wind and sun go first, then batteries, and all
    /// of a kind give the same share. What it sends to others comes on top.
    fn use_station(&self, group: usize, station: &mut Station, is_clean: bool) {
        if station.capacity == 0.0 {
            return;
        }
        let share = |demand: f64, supply: f64| {
            if demand <= 0.0 || supply <= 0.0 {
                0.0
            } else {
                f64::min(1.0, demand / supply)
            }
        };
        let (demand, clean) = (self.demand[group], self.clean[group]);
        let stored = self.batteries[group];
        if !is_clean {
            let gas = self.capacity[group] - clean - stored;
            let own = share(demand - clean - stored, gas);
            station.load = f64::min(1.0, own + station.backup / station.capacity);
            return;
        }
        let fresh = station.capacity - station.battery;
        let from_fresh = f64::min(fresh, fresh * share(demand, clean) + station.backup);
        let from_battery = station.battery * share(demand - clean, stored);
        let sent = f64::max(
            0.0,
            fresh * share(demand, clean) + station.backup - from_fresh,
        );
        station.drawn = f64::min(station.battery, from_battery + sent);
        station.surplus = fresh - from_fresh;
        station.load = f64::min(1.0, (from_fresh + station.drawn) / station.capacity);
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
