//! Power, and the water that plants could supply on paper, from
//! `UtilitySystem.evaluate`. What water really arrives is in `water`.

use serde::Serialize;

use prism_domain::compat::city_save::SupplyTotals;
use prism_domain::js_math::{round, total};

use crate::batteries;
use crate::lines::{Feed, Lines, Load, carry};
use crate::renewables::Skies;
use crate::road_groups::{RoadGroups, largest};
use crate::roads::Roads;
use crate::utilities::{Consumer, User, Utilities, Utility, UtilityKind, WATER_CAPACITY};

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
    pub lines: PowerLines,
}

/// What the lines along the streets did in one pass.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct PowerLines {
    /// How full they are, from 0 to 1, by cell. Only where something flows.
    pub used: Vec<(usize, f64)>,
    /// What gets lost on the way.
    pub lost: f64,
    /// Cells of buildings that get less because a line on the way is full, in order.
    pub cut: Vec<usize>,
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
    /// The primary switch leaves no usable feeder of this station.
    PrimaryIsolated,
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

impl Station {
    /// What it sends to others of wind and sun, of its battery, and of gas.
    fn sent(&self, is_clean: bool) -> [f64; 3] {
        if !is_clean {
            return [0.0, 0.0, self.backup];
        }
        let fresh = f64::min(self.backup, self.capacity - self.battery);
        [fresh, self.backup - fresh, 0.0]
    }
}

/// `consumers` are row by row, because the order of adding up matters.
pub fn rate(
    utilities: &Utilities,
    (roads, groups): (&Roads, &RoadGroups),
    consumers: &[Consumer],
    tick: u64,
    skies: Skies,
) -> Rating {
    let mut stations = maintain(&utilities.of_kind(UtilityKind::Power), groups, tick, skies);
    let mut power = Network::new(groups);
    let mut water = Network::new(groups);
    for (station, row) in &stations {
        if let Some(&group) = active_feeders(station, groups).first() {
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
            let rank = consumer.user.rank();
            (
                power.connect(&beside, consumer.power_demand, rank),
                water.connect(&beside, consumer.water_demand as f64, 0),
            )
        })
        .collect();
    share_spare_power(&mut stations, groups, &mut power);
    // Backup was allocated from the component's surplus. Reserve the exporting
    // capacity before splitting the remaining home load among its generators.
    // Otherwise two generators can share home demand, overfill one with exports,
    // and silently lose the overflow when its utilization is clamped to 100%.
    for (station, row) in &stations {
        if let Some(&group) = active_feeders(station, groups).first() {
            let is_clean = station.source.is_clean();
            for (all, sent) in power.exported[group].iter_mut().zip(row.sent(is_clean)) {
                *all += sent;
            }
        }
    }
    let loads: Vec<_> = consumers
        .iter()
        .zip(&links)
        .map(|(consumer, links)| {
            let rank = consumer.user.rank();
            Load {
                cell: consumer.cell,
                group: links.0,
                units: consumer.power_demand * power.ratio(links.0, rank),
                rank,
            }
        })
        .collect();
    let carried = carry(
        Lines::power((roads, groups)),
        &feeds(&stations, groups),
        &loads,
    );
    power.deliver(&loads, &carried.shares, &carried.lost);

    for (station, row) in &mut stations {
        if let Some(&group) = active_feeders(station, groups).first() {
            power.use_station(group, row, station.source.is_clean());
        }
    }
    charge(&mut stations, groups, power.capacity.len());

    let mut served = [0.0, 0.0];
    let buildings = consumers
        .iter()
        .zip(links)
        .zip(&carried.shares)
        .map(|((consumer, links), share)| {
            let rank = consumer.user.rank();
            let left = links.0.map_or(0.0, |group| power.after_losses[group][rank]);
            let rating = BuildingRating {
                cell: consumer.cell,
                power: power.ratio(links.0, rank) * share * left,
                water: water.ratio(links.1, 0),
            };
            served[0] += consumer.power_demand * rating.power;
            served[1] += consumer.water_demand as f64 * rating.water;
            rating
        })
        .collect();
    Rating {
        power: power.totals(served[0]),
        water: water.totals(served[1]),
        lines: PowerLines {
            used: carried.used,
            lost: total(carried.lost.iter().copied()),
            cut: loads
                .iter()
                .zip(&carried.shares)
                .filter(|(load, share)| load.units > 0.0 && **share < 1.0)
                .map(|(load, _)| load.cell)
                .collect(),
        },
        buildings,
        stations: stations.into_iter().map(|(_, row)| row).collect(),
    }
}

/// Available road groups for this station alone; physical topology never changes.
/// The existing alternate switch still governs exports when the primary is connected.
fn active_feeders(station: &Utility, groups: &RoadGroups) -> Vec<usize> {
    let mut beside = groups.beside(station.cell);
    if station.is_primary_isolated {
        if station.is_isolated {
            beside.clear();
        } else if !beside.is_empty() {
            beside.remove(0);
        }
    }
    beside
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
        .map(|station| (*station, active_feeders(station, groups)))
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
            let status = if beside.is_empty() && station.is_primary_isolated {
                StationStatus::PrimaryIsolated
            } else if beside.is_empty() {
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
        let beside = active_feeders(station, groups);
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

/// Where stations put power into the lines: at home what they do not send away.
fn feeds(stations: &[(&Utility, Station)], groups: &RoadGroups) -> Vec<Feed> {
    let mut feeds = Vec::new();
    for (station, row) in stations {
        let beside = active_feeders(station, groups);
        let Some((&home, others)) = beside.split_first() else {
            continue;
        };
        let cell = station.cell;
        feeds.push(Feed {
            cell,
            group: home,
            units: row.capacity - row.backup,
        });
        feeds.extend(others.iter().map(|&group| Feed {
            cell,
            group,
            units: row.backup,
        }));
    }
    feeds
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
    let home = |station: &Utility| active_feeders(station, groups).first().copied();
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
    /// The part of the demand from buildings of each rank.
    by_rank: Vec<[f64; User::RANKS]>,
    /// What stations have to give for their own group, with what lines lose.
    drawn: Vec<f64>,
    /// The share that is left of what arrives, by rank, where stations cannot make up for
    /// losses. Those who come last lose it first.
    after_losses: Vec<[f64; User::RANKS]>,
    /// The parts of wind and sun, batteries and gas that go elsewhere.
    exported: Vec<[f64; 3]>,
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
            by_rank: vec![[0.0; User::RANKS]; groups.count()],
            drawn: zeros.clone(),
            after_losses: vec![[1.0; User::RANKS]; groups.count()],
            backup: zeros,
            exported: vec![[0.0; 3]; groups.count()],
            total_demand: 0.0,
        }
    }

    /// Joins a building to the group beside it that has the most.
    fn connect(&mut self, beside: &[usize], demand: f64, rank: usize) -> Option<usize> {
        self.total_demand += demand;
        let group = largest(beside, &self.capacity)?;
        self.demand[group] += demand;
        self.by_rank[group][rank] += demand;
        Some(group)
    }

    /// Finds out what stations have to give so that the shares of all loads arrive, and
    /// how much less does where they do not have as much.
    fn deliver(&mut self, loads: &[Load], shares: &[f64], lost: &[f64]) {
        let mut arrives = vec![[0.0; User::RANKS]; self.demand.len()];
        for (load, share) in loads.iter().zip(shares) {
            if let Some(group) = load.group {
                arrives[group][load.rank] += load.units * share;
            }
        }
        for (group, by_rank) in arrives.into_iter().enumerate() {
            let backup = self.backup[group] / 100.0;
            let sent: f64 = self.exported[group].iter().sum();
            let supply = self.capacity[group] - sent + backup;
            let needed = by_rank.iter().sum::<f64>() + lost[group];
            let mut missing = f64::max(0.0, needed - supply);
            for (rank, arrives) in by_rank.into_iter().enumerate().rev() {
                if arrives > 0.0 {
                    let gone = missing.min(arrives);
                    self.after_losses[group][rank] = 1.0 - gone / arrives;
                    missing -= gone;
                }
            }
            self.drawn[group] = f64::max(0.0, needed.min(supply) - backup);
        }
    }

    /// Finds out how much a station gives. Wind and sun go first, then batteries, then gas,
    /// from what is not reserved for others. All of a kind give the same share of that.
    fn use_station(&self, group: usize, station: &mut Station, is_clean: bool) {
        if station.capacity == 0.0 {
            return;
        }
        let share = |needed: f64, available: f64| {
            if available <= 0.0 {
                0.0
            } else {
                (needed / available).clamp(0.0, 1.0)
            }
        };
        let left = |all: f64, sent: f64| f64::max(0.0, all - sent);
        // Without exports, the arithmetic is the same as it always was.
        let give = |own: f64, all: f64, sent: f64| {
            if sent == 0.0 {
                own * all
            } else {
                own * left(all, sent) + sent
            }
        };
        let exported = self.exported[group];
        let demand = self.drawn[group];
        let clean = left(self.clean[group], exported[0]);
        let stored = left(self.batteries[group], exported[1]);
        let sent = station.sent(is_clean);
        if !is_clean {
            let gas = self.capacity[group] - self.clean[group] - self.batteries[group];
            let own = share(demand - clean - stored, left(gas, exported[2]));
            station.load = if sent[2] == 0.0 {
                own
            } else {
                (give(own, station.capacity, sent[2]) / station.capacity).clamp(0.0, 1.0)
            };
            return;
        }
        let fresh = station.capacity - station.battery;
        let own = share(demand, clean);
        let from_fresh = give(own, fresh, sent[0]);
        station.drawn = give(share(demand - clean, stored), station.battery, sent[1]);
        station.surplus = left(fresh, from_fresh);
        station.load = if station.battery == 0.0 && sent[0] == 0.0 {
            own
        } else {
            ((from_fresh + station.drawn) / station.capacity).clamp(0.0, 1.0)
        };
    }

    /// Which part of its demand a building gets before lines are full. Those with a lower
    /// rank go first.
    fn ratio(&self, group: Option<usize>, rank: usize) -> f64 {
        match group {
            None => 0.0,
            Some(group) if self.demand[group] == 0.0 => 1.0,
            Some(group) => {
                let supply = self.capacity[group] + self.backup[group] / 100.0;
                let demands = &self.by_rank[group];
                let left = supply - demands[..rank].iter().sum::<f64>();
                if demands[rank] == 0.0 {
                    f64::from(u8::from(left > 0.0))
                } else {
                    (left / demands[rank]).clamp(0.0, 1.0)
                }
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
    use crate::zones::ZoneKind;
    use crate::{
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
        let sources = [
            [Source::Gas, Source::Gas],
            [Source::Wind, Source::Wind],
            [Source::Gas, Source::Wind],
            [Source::Wind, Source::Gas],
        ];
        let stored = [None, Some(30.0), Some(batteries::SIZE)];
        for (sources, stored) in sources
            .iter()
            .flat_map(|&it| stored.map(|stored| (it, stored)))
        {
            for (station, source) in utilities
                .of_kind_mut(UtilityKind::Power)
                .into_iter()
                .zip(sources)
            {
                station.source = source;
                station.battery = stored.filter(|_| source.is_clean());
            }
            let cap = sources.iter().map(|&s| skies.output(s)).sum::<f64>() / 2.0;
            let load = |cell| Consumer {
                cell,
                user: User::Building(crate::definitions::Definitions::stock().buildings()[0]),
                power_demand: cap / 30.0,
                heat_demand: 0.0,
                water_demand: 1,
            };
            let consumers: Vec<_> = (1..51)
                .chain(4 * width + 1..4 * width + 11)
                .map(load)
                .collect();
            let rated = rate(&utilities, (&roads, &groups), &consumers, 10, skies);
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
            assert!((rated.power.served + rated.lines.lost - made).abs() < 0.01);
            for station in &rated.stations {
                let fresh = station.capacity * station.load - station.drawn;
                assert!((0.0..=station.battery).contains(&station.drawn));
                let is_stored = station.surplus == 0.0 || station.drawn == 0.0;
                assert!(is_stored, "a battery gives while wind is lost");
                let made = station.capacity - station.battery;
                assert!(station.surplus == 0.0 || (fresh + station.surplus - made).abs() < 1e-9);
            }
        }
    }

    /// One street of a kind with a station at its west end, and a building of each of
    /// these kinds and demands along it.
    fn street(kind: RoadKind, stations: usize, buildings: &[(ZoneKind, f64)]) -> Rating {
        let users = buildings
            .iter()
            .map(|&(zone, power)| (of_zone(zone), power));
        street_of(kind, stations, &users.collect::<Vec<_>>())
    }

    fn of_zone(zone: ZoneKind) -> User {
        User::Building(
            crate::definitions::Definitions::stock()
                .buildings()
                .iter()
                .find(|it| it.zone == zone)
                .unwrap(),
        )
    }

    fn street_of(kind: RoadKind, stations: usize, users: &[(User, f64)]) -> Rating {
        let width = 64;
        let grid = Grid { width, height: 5 };
        let cells = (0..width * 5).map(|at| (at / width == 2).then_some(kind));
        let roads = Roads::from_cells(cells.collect());
        let groups = RoadGroups::build(&roads, grid);
        let saved = SavedUtilities {
            facilities: vec![],
            next_id: 1,
            isolated_plants: vec![],
            stored_water: None,
            queued_sewage: None,
            condition: vec![],
        };
        let mut utilities = Utilities::load(saved, &grid, 1).unwrap();
        for at in 0..stations {
            utilities.add(UtilityKind::Power, 3 * width + at);
        }
        let consumers: Vec<_> = users
            .iter()
            .enumerate()
            .map(|(at, &(user, power_demand))| Consumer {
                cell: width + 5 + at,
                user,
                power_demand,
                heat_demand: 0.0,
                water_demand: 1,
            })
            .collect();
        let skies = Skies::at(7, 10);
        rate(&utilities, (&roads, &groups), &consumers, 10, skies)
    }

    #[test]
    fn homes_keep_power_when_factories_have_to_do_without() {
        let (factory, home) = ((ZoneKind::Industrial, 90.0), (ZoneKind::Residential, 90.0));
        // One station of 180, for three times 90.
        let short = [factory, factory, home];
        let rated = street(RoadKind::Local, 1, &short);
        let power: Vec<_> = rated.buildings.iter().map(|it| it.power).collect();
        assert!(power[2] > 0.99, "{power:?}");
        assert!(power[0] < 0.51 && power[0] == power[1], "{power:?}");
        assert!(rated.lines.cut.is_empty(), "no line is full");
        let served = rated.power.served + rated.lines.lost;
        assert!((served - 180.0).abs() < 0.05, "{served}");
    }

    #[test]
    fn a_wider_street_ends_a_blackout_behind_a_full_line() {
        let homes = [(ZoneKind::Residential, 60.0); 10];
        let rated = street(RoadKind::Local, 5, &homes);
        assert!(rated.power.production > rated.power.demand);
        assert!(rated.power.served <= 360.0);
        assert!(!rated.lines.cut.is_empty());
        for building in &rated.buildings {
            let is_cut = rated.lines.cut.contains(&building.cell);
            assert_eq!(is_cut, building.power < 1.0);
        }
        let rated = street(RoadKind::Collector, 5, &homes);
        assert!((rated.power.service_ratio - 1.0).abs() < 1e-9);
        assert!(rated.lines.cut.is_empty() && rated.lines.lost > 0.0);
    }

    #[test]
    fn a_hospital_keeps_power_when_homes_have_to_do_without() {
        let home = (ZoneKind::Residential, 100.0);
        let mut rated = street(RoadKind::Local, 1, &[home, home]);
        assert!(rated.buildings.iter().all(|it| it.power < 0.95));
        let hospital = User::Service(crate::services::ServiceKind::Hospital.definition());
        let home = (of_zone(ZoneKind::Residential), 100.0);
        rated = street_of(RoadKind::Local, 1, &[home, home, (hospital, 60.0)]);
        assert_eq!(rated.buildings[2].power, 1.0);
        assert!(rated.buildings[0].power < 0.61);
    }
    #[test]
    fn primary_feeder_switch_interrupts_only_the_physical_home_and_reconnects() {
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
        utilities.add(UtilityKind::Power, 2 * width + 2);
        let user = of_zone(ZoneKind::Residential);
        let consumers = [2, 4 * width + 2].map(|cell| Consumer {
            cell,
            user,
            power_demand: 20.0,
            heat_demand: 0.0,
            water_demand: 0,
        });
        let run = |utilities: &Utilities| {
            rate(
                utilities,
                (&roads, &groups),
                &consumers,
                10,
                Skies::at(7, 10),
            )
        };
        let healthy = run(&utilities);
        assert!(healthy.buildings.iter().all(|it| it.power > 0.99));
        assert!(healthy.stations[0].backup > 0.0);
        let station = utilities.power_station_at(2 * width + 2).unwrap();
        station.is_primary_isolated = true;
        let cut = run(&utilities);
        assert_eq!(cut.buildings[0].power, 0.0);
        assert!(cut.buildings[1].power > 0.99);
        assert_eq!(cut.stations[0].capacity, healthy.stations[0].capacity);
        assert_eq!(cut.stations[0].backup, 0.0);
        assert!(
            (cut.power.served + cut.lines.lost - cut.stations[0].load * cut.stations[0].capacity)
                .abs()
                < 0.01
        );
        utilities
            .power_station_at(2 * width + 2)
            .unwrap()
            .is_isolated = true;
        let isolated = run(&utilities);
        assert_eq!(isolated.stations[0].status, StationStatus::PrimaryIsolated);
        assert_eq!(isolated.stations[0].capacity, 0.0);
        assert_eq!(isolated.power.served, 0.0);
        utilities
            .power_station_at(2 * width + 2)
            .unwrap()
            .is_primary_isolated = false;
        let primary_only = run(&utilities);
        assert!(primary_only.buildings[0].power > 0.99);
        assert_eq!(primary_only.buildings[1].power, 0.0);
        utilities
            .power_station_at(2 * width + 2)
            .unwrap()
            .is_isolated = false;
        let restored = run(&utilities);
        assert_eq!(restored.buildings, healthy.buildings);
        assert_eq!(restored.stations, healthy.stations);
    }

    #[test]
    fn primary_feeder_choice_persists_reconnects_and_refuses_bad_ids() {
        let mut city = crate::city::City::living().ok().unwrap();
        let first = city.utilities().of_kind(UtilityKind::Power)[0];
        let (id, cell) = (first.id.clone(), first.cell);
        let save = |city: &crate::city::City| serde_json::to_value(city.saved()).unwrap();
        assert!(save(&city).get("isolatedPrimaryPowerPlantIds").is_none());
        assert!(!city.primary_feeder(cell).unwrap().0);
        city.isolate_primary_station(cell, true).unwrap();
        assert!(city.primary_feeder(cell).unwrap().0);
        assert_eq!(
            save(&city)["isolatedPrimaryPowerPlantIds"],
            serde_json::json!([id])
        );
        let mut loaded = crate::city::City::load(&city.save_file().unwrap()).unwrap();
        assert!(loaded.primary_feeder(cell).unwrap().0);
        assert_eq!(save(&loaded), save(&city));
        for _ in 0..60 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert_eq!(save(&loaded), save(&city));
        let mut wrong = save(&city);
        wrong["isolatedPrimaryPowerPlantIds"] = serde_json::json!([id, id]);
        assert!(crate::city::City::load(wrong.to_string().as_bytes()).is_err());
        wrong["isolatedPrimaryPowerPlantIds"] = serde_json::json!(["not-a-station"]);
        assert!(crate::city::City::load(wrong.to_string().as_bytes()).is_err());
        city.isolate_primary_station(cell, false).unwrap();
        assert!(!city.primary_feeder(cell).unwrap().0);
        assert!(save(&city).get("isolatedPrimaryPowerPlantIds").is_none());
    }
}
