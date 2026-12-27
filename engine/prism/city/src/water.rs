//! Water supply. Water is counted in whole units, and none appears or gets lost.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use prism_world::hydrology::Hydrology;
use prism_world::js_math::round;
use prism_world::terrain::SurfaceWater;
use prism_world::world::World;
use serde::Serialize;

use crate::droughts::yield_left;
use crate::road_groups::{RoadGroups, largest};
use crate::utilities::{Consumer, Utilities, UtilityKind, WATER_CAPACITY, WATER_STORAGE, by_name};

/// How far a plant can reach for water, in cells.
const REACH: usize = 4;
/// Pumps work in full up to this height and not at all from the next.
const RATED_LIFT_METERS: f64 = 8.0;
const SHUTOFF_LIFT_METERS: f64 = 48.0;
const YIELD_PER_ROOT_CATCHMENT_CELL: f64 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
    Lake,
    River,
    /// May run dry.
    Channel,
}

/// Where a plant takes its water from.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Intake {
    pub kind: SourceKind,
    pub cell: usize,
    pub lift_meters: f64,
    pub source_yield_units: u64,
    pub pump_limit_units: u64,
}

/// Finds intakes. Drainage must not change while it is in use.
pub struct Sources<'a> {
    world: &'a World,
    /// From 0 for a usual year to 1 for the worst drought.
    dryness: f64,
    /// What deep wells add to each plant, in units.
    wells: u64,
    has_channel: Vec<bool>,
}

impl<'a> Sources<'a> {
    pub fn of(world: &'a World, dryness: f64) -> Self {
        Self {
            world,
            dryness,
            wells: 0,
            has_channel: channel_cells(world.hydrology()),
        }
    }

    /// The same, with so many units from deep wells at each plant.
    #[must_use]
    pub fn with_wells(self, wells: u64) -> Self {
        Self { wells, ..self }
    }

    /// The best intake near a cell. Lakes and rivers come before channels, then
    /// the largest yield, then the nearest, then the first row by row.
    pub fn best_near(&self, cell: usize) -> Option<Intake> {
        if !self.world.is_generated() {
            return None;
        }
        let grid = self.world.terrain().grid;
        let (x, y) = (cell % grid.width, cell / grid.width);
        let mut best = None;
        for row in y.saturating_sub(REACH)..=(y + REACH).min(grid.height - 1) {
            for column in x.saturating_sub(REACH)..=(x + REACH).min(grid.width - 1) {
                let distance = row.abs_diff(y) + column.abs_diff(x);
                if distance == 0 || distance > REACH {
                    continue;
                }
                let Some(intake) = self.intake(cell, row * grid.width + column) else {
                    continue;
                };
                let is_permanent = intake.kind != SourceKind::Channel;
                let units = intake.pump_limit_units.min(intake.source_yield_units);
                let rank = (is_permanent, units, REACH - distance);
                if best.is_none_or(|(_, best_rank)| rank > best_rank) {
                    best = Some((intake, rank));
                }
            }
        }
        best.map(|(intake, _)| intake)
    }

    fn intake(&self, plant: usize, source: usize) -> Option<Intake> {
        const LAKE: u8 = SurfaceWater::Lake as u8;
        const RIVER: u8 = SurfaceWater::River as u8;
        const COAST: u8 = SurfaceWater::Coast as u8;
        let terrain = self.world.terrain();
        let kind = match terrain.surface_water[source] {
            COAST => return None,
            LAKE => SourceKind::Lake,
            RIVER => SourceKind::River,
            _ if self.has_channel[source] => SourceKind::Channel,
            _ => return None,
        };
        let rated = WATER_CAPACITY as f64;
        let lift_meters = f64::max(0.0, terrain.elevation[plant] - terrain.elevation[source]);
        let strength =
            (SHUTOFF_LIFT_METERS - lift_meters) / (SHUTOFF_LIFT_METERS - RATED_LIFT_METERS);
        let catchment = f64::max(0.0, self.world.hydrology().accumulation[source]);
        let yielded = (YIELD_PER_ROOT_CATCHMENT_CELL * catchment.sqrt()).floor();
        Some(Intake {
            kind,
            cell: source,
            lift_meters,
            source_yield_units: round(yielded.min(rated) * yield_left(Some(kind), self.dryness))
                as u64,
            pump_limit_units: (rated * strength.clamp(0.0, 1.0)).floor() as u64,
        })
    }
}

/// Cells where a channel starts or ends.
fn channel_cells(hydrology: &Hydrology) -> Vec<bool> {
    let mut has_channel = vec![false; hydrology.receiver.len()];
    for (from, capacity) in hydrology.channel_capacity.iter().enumerate() {
        if !capacity.is_nan() {
            has_channel[from] = true;
            if let Ok(to) = usize::try_from(hydrology.receiver[from]) {
                has_channel[to] = true;
            }
        }
    }
    has_channel
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WaterPass {
    /// In order of their names.
    pub buildings: Vec<BuildingWater>,
    /// In order of their names.
    pub facilities: Vec<PlantWater>,
    pub production_units: u64,
    pub delivered_units: u64,
    pub alternate_delivered_units: u64,
    pub unserved_units: u64,
    pub spilled_units: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildingWater {
    pub cell: usize,
    pub demand_units: u64,
    pub delivered_units: u64,
    /// The part from a group of roads that is not its main one.
    pub alternate_delivered_units: u64,
    pub ratio: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlantWater {
    pub facility_id: String,
    /// Whether it is beside a road.
    pub connected: bool,
    pub intake: Option<Intake>,
    pub production_units: u64,
    /// The part of it from deep wells.
    pub well_units: u64,
    pub delivered_units: u64,
    pub alternate_delivered_units: u64,
    pub spilled_units: u64,
    pub storage_units: u64,
    /// For its whole group of roads.
    pub zone_demand_units: u64,
    pub zone_delivered_units: u64,
}

impl PlantWater {
    /// What it took from its lake or river, or made without one.
    pub fn intake_units(&self) -> u64 {
        self.production_units - self.well_units
    }
}

/// A building beside roads, and its share of the water so far.
struct Customer {
    main: usize,
    others: Vec<usize>,
    demand: u64,
    delivered: u64,
    backup: u64,
}

/// What plants produce and hold and what buildings get in one pass. Storage only
/// changes when the caller commits it.
pub fn plan(
    utilities: &Utilities,
    groups: &RoadGroups,
    sources: &Sources,
    consumers: &[Consumer],
) -> WaterPass {
    let consumers = by_name(consumers, sources.world.terrain().grid.width);
    let plants = utilities.of_kind(UtilityKind::Water);

    let mut production = vec![0; groups.count()];
    let mut available = vec![0; groups.count()];
    // Plants at the same source share what it yields.
    let mut left_at_source = BTreeMap::new();
    let well = round(WATER_CAPACITY as f64 * yield_left(None, sources.dryness)) as u64;
    let mut rows = Vec::with_capacity(plants.len());
    for plant in &plants {
        let group = groups.beside(plant.cell).first().copied();
        let intake = sources.best_near(plant.cell);
        let (mut made, mut wells) = (0, 0);
        if let Some(group) = group {
            if !plant.health.is_broken() {
                wells = sources.wells;
                made = wells
                    + intake.map_or(well, |intake| {
                        let left = left_at_source
                            .entry(intake.cell)
                            .or_insert(intake.source_yield_units);
                        let made = intake.pump_limit_units.min(*left);
                        *left -= made;
                        made
                    });
            }
            production[group] += made;
            available[group] += plant.stored_water + made;
        }
        let row = PlantWater {
            facility_id: plant.id.clone(),
            connected: group.is_some(),
            intake,
            production_units: made,
            well_units: wells,
            storage_units: plant.stored_water,
            ..PlantWater::default()
        };
        rows.push((group, row));
    }

    let mut customers: Vec<_> = consumers
        .iter()
        .map(|consumer| {
            let mut others = groups.beside(consumer.cell);
            let main = largest(&others, &production)?;
            others.retain(|&group| group != main);
            Some(Customer {
                main,
                others,
                demand: consumer.water_demand,
                delivered: 0,
                backup: 0,
            })
        })
        .collect();

    let mut demand = vec![0; groups.count()];
    let mut delivered = vec![0; groups.count()];
    for group in 0..groups.count() {
        let mut own: Vec<_> = customers
            .iter_mut()
            .flatten()
            .filter(|customer| customer.main == group)
            .collect();
        let demands: Vec<_> = own.iter().map(|customer| customer.demand).collect();
        demand[group] = demands.iter().sum();
        delivered[group] = available[group].min(demand[group]);
        available[group] -= delivered[group];
        for (customer, units) in own.iter_mut().zip(apportion(&demands, delivered[group])) {
            customer.delivered = units;
        }
    }
    let mut backup = send_backup(&mut customers, &available);

    let mut to_draw = delivered.clone();
    for (group, row) in &mut rows {
        let Some(group) = *group else { continue };
        let held = row.storage_units + row.production_units;
        let drawn = held.min(to_draw[group]);
        to_draw[group] -= drawn;
        let sent = (held - drawn).min(backup[group]);
        backup[group] -= sent;
        let left = held - drawn - sent;
        row.delivered_units = drawn + sent;
        row.alternate_delivered_units = sent;
        row.storage_units = left.min(WATER_STORAGE);
        row.spilled_units = left - row.storage_units;
        row.zone_demand_units = demand[group];
        row.zone_delivered_units = delivered[group];
    }

    let buildings: Vec<_> = consumers
        .iter()
        .zip(customers)
        .map(|(consumer, customer)| {
            let demand_units = consumer.water_demand;
            let backup = customer.as_ref().map_or(0, |customer| customer.backup);
            let delivered_units = customer.as_ref().map_or(0, |c| c.delivered + c.backup);
            BuildingWater {
                cell: consumer.cell,
                demand_units,
                delivered_units,
                alternate_delivered_units: backup,
                ratio: match customer {
                    None => 0.0,
                    Some(_) if demand_units == 0 => 1.0,
                    Some(_) => delivered_units as f64 / demand_units as f64,
                },
            }
        })
        .collect();
    let facilities: Vec<_> = rows.into_iter().map(|(_, row)| row).collect();
    let delivered_units = buildings.iter().map(|b| b.delivered_units).sum();
    let demand_units: u64 = buildings.iter().map(|b| b.demand_units).sum();
    WaterPass {
        production_units: facilities.iter().map(|row| row.production_units).sum(),
        delivered_units,
        alternate_delivered_units: buildings.iter().map(|b| b.alternate_delivered_units).sum(),
        unserved_units: demand_units - delivered_units,
        spilled_units: facilities.iter().map(|row| row.spilled_units).sum(),
        buildings,
        facilities,
    }
}

/// Splits whole units by demand. What is left after rounding down goes to the
/// largest remainders, and to the first of those that tie. `total` is at most
/// the sum of the demands.
pub fn apportion(demands: &[u64], total: u64) -> Vec<u64> {
    let all = u128::from(demands.iter().sum::<u64>());
    if all == 0 {
        return vec![0; demands.len()];
    }
    let parts = || demands.iter().map(|&d| u128::from(d) * u128::from(total));
    let mut shares: Vec<_> = parts().map(|part| (part / all) as u64).collect();
    let remainders: Vec<_> = parts().map(|part| part % all).collect();
    let mut order: Vec<_> = (0..demands.len()).collect();
    order.sort_by(|&a, &b| remainders[b].cmp(&remainders[a]));
    let left = total - shares.iter().sum::<u64>();
    for &index in order.iter().take(left as usize) {
        shares[index] += 1;
    }
    shares
}

/// Gives buildings beside several groups of roads what others have to spare, as
/// much as possible in all. Returns what each group sends.
fn send_backup(customers: &mut [Option<Customer>], spare: &[u64]) -> Vec<u64> {
    let mut short: Vec<_> = customers
        .iter_mut()
        .flatten()
        .filter_map(|customer| {
            let others = customer.others.iter().copied();
            let donors: Vec<_> = others.filter(|&group| spare[group] > 0).collect();
            let is_short = customer.delivered < customer.demand;
            (is_short && !donors.is_empty()).then_some((customer, donors))
        })
        .collect();
    let mut sent = vec![0; spare.len()];
    if short.is_empty() {
        return sent;
    }

    let mut flow = Flow::default();
    let (source, sink) = (flow.add_node(), flow.add_node());
    let donors: BTreeSet<_> = short
        .iter()
        .flat_map(|(_, donors)| donors)
        .copied()
        .collect();
    let donors: BTreeMap<_, _> = donors
        .into_iter()
        .map(|group| {
            let node = flow.add_node();
            (group, (node, flow.connect(source, node, spare[group])))
        })
        .collect();
    let taken: Vec<_> = short
        .iter()
        .map(|(customer, beside)| {
            let units = customer.demand - customer.delivered;
            let node = flow.add_node();
            let taken = flow.connect(node, sink, units);
            for group in beside {
                flow.connect(donors[group].0, node, units);
            }
            taken
        })
        .collect();
    flow.fill(source, sink);

    for ((customer, _), edge) in short.iter_mut().zip(taken) {
        customer.backup = flow.used(edge);
    }
    for (group, (_, edge)) in donors {
        sent[group] = flow.used(edge);
    }
    sent
}

/// The largest flow through pipes, by Dinic's algorithm. Many ways of sending it
/// can be equally good, so nodes and pipes must be added in the game's order.
#[derive(Default)]
struct Flow {
    /// The pipes at each node, both ways.
    nodes: Vec<Vec<usize>>,
    /// A pipe and the same one backwards are next to each other.
    pipes: Vec<Pipe>,
}

struct Pipe {
    to: usize,
    room: u64,
}

impl Flow {
    fn add_node(&mut self) -> usize {
        self.nodes.push(Vec::new());
        self.nodes.len() - 1
    }

    fn connect(&mut self, from: usize, to: usize, units: u64) -> usize {
        let pipe = self.pipes.len();
        self.pipes.push(Pipe { to, room: units });
        self.pipes.push(Pipe { to: from, room: 0 });
        self.nodes[from].push(pipe);
        self.nodes[to].push(pipe + 1);
        pipe
    }

    /// What goes through a pipe once filled.
    fn used(&self, pipe: usize) -> u64 {
        self.pipes[pipe + 1].room
    }

    fn fill(&mut self, source: usize, sink: usize) {
        loop {
            let levels = self.levels(source);
            if levels[sink].is_none() {
                return;
            }
            let mut next = vec![0; self.nodes.len()];
            while let Some(path) = self.find_path(source, sink, &levels, &mut next) {
                let rooms = path.iter().map(|&pipe| self.pipes[pipe].room);
                let units = rooms.min().unwrap_or(0);
                for pipe in path {
                    self.pipes[pipe].room -= units;
                    self.pipes[pipe ^ 1].room += units;
                }
            }
        }
    }

    /// The fewest pipes with room from the source to each node.
    fn levels(&self, source: usize) -> Vec<Option<usize>> {
        let mut levels = vec![None; self.nodes.len()];
        levels[source] = Some(0);
        let mut waiting = VecDeque::from([(source, 0)]);
        while let Some((node, level)) = waiting.pop_front() {
            for &pipe in &self.nodes[node] {
                let Pipe { to, room } = self.pipes[pipe];
                if room > 0 && levels[to].is_none() {
                    levels[to] = Some(level + 1);
                    waiting.push_back((to, level + 1));
                }
            }
        }
        levels
    }

    /// The pipes of a shortest path with room. `next` remembers which pipes of
    /// each node lead nowhere.
    fn find_path(
        &self,
        source: usize,
        sink: usize,
        levels: &[Option<usize>],
        next: &mut [usize],
    ) -> Option<Vec<usize>> {
        let mut path: Vec<usize> = Vec::new();
        let mut node = source;
        while node != sink {
            if let Some(&pipe) = self.nodes[node].get(next[node]) {
                let Pipe { to, room } = self.pipes[pipe];
                let is_onward = levels[node].is_some_and(|level| levels[to] == Some(level + 1));
                if room > 0 && is_onward {
                    path.push(pipe);
                    node = to;
                    continue;
                }
            } else {
                let last = path.pop()?;
                node = self.pipes[last ^ 1].to;
            }
            next[node] += 1;
        }
        Some(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_left_after_rounding_go_to_the_largest_remainders() {
        assert_eq!(apportion(&[5, 5, 5], 4), [2, 1, 1]);
        assert_eq!(apportion(&[1, 6, 3], 5), [1, 3, 1]);
        assert_eq!(apportion(&[0, 0], 0), [0, 0]);
        assert_eq!(apportion(&[u64::MAX / 2, 1], 1), [1, 0]);
    }

    #[test]
    fn water_already_promised_is_sent_elsewhere_if_that_serves_more() {
        // The first building can use either group, the second only the first.
        let customer = |others: &[usize]| {
            Some(Customer {
                main: 2,
                others: others.to_vec(),
                demand: 10,
                delivered: 0,
                backup: 0,
            })
        };
        let mut customers = [customer(&[0, 1]), customer(&[0])];
        assert_eq!(send_backup(&mut customers, &[10, 10, 0]), [10, 10, 0]);
        assert!(customers.iter().flatten().all(|c| c.backup == 10));
    }
}
