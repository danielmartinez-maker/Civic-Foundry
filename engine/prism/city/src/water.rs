//! Water supply. Water is counted in whole units, and none appears or gets lost.

use std::collections::{BTreeMap, BTreeSet};

use prism_world::hydrology::Hydrology;
use prism_world::js_math::round;
use prism_world::terrain::SurfaceWater;
use prism_world::world::World;
use serde::Serialize;

use crate::droughts::yield_left;
use crate::flow::Flow;
use crate::lines::{Feed, LastFlow, Load};
use crate::road_groups::{RoadGroups, largest};
use crate::roads::Roads;
use crate::soil::Soil;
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
    /// Modeled yield withheld in this pass, not a saved water stock.
    #[serde(skip)]
    pub reserved_units: u64,
    pub pump_limit_units: u64,
}

/// Finds intakes. Drainage must not change while it is in use.
pub struct Sources<'a> {
    world: &'a World,
    /// From 0 for a usual year to 1 for the worst drought.
    dryness: f64,
    drought_reserve: bool,
    /// What deep wells add to each plant, in units.
    wells: u64,
    site_rated_wells: bool,
    /// Where sewage soaked into the ground. `None` if that does not count.
    soil: Option<&'a Soil>,
    has_channel: Vec<bool>,
}

impl<'a> Sources<'a> {
    pub fn of(world: &'a World, dryness: f64) -> Self {
        Self {
            world,
            dryness,
            drought_reserve: false,
            wells: 0,
            site_rated_wells: false,
            soil: None,
            has_channel: channel_cells(world.hydrology()),
        }
    }

    /// The same, with so many units from deep wells at each plant.
    #[must_use]
    pub fn with_wells(self, wells: u64) -> Self {
        Self { wells, ..self }
    }

    /// Use the local depth rating for additional deep wells only.
    #[must_use]
    pub fn with_site_rated_wells(self, enabled: bool) -> Self {
        Self {
            site_rated_wells: enabled,
            ..self
        }
    }

    /// Leave one fifth (rounded down) of mapped surface yield unused during droughts.
    #[must_use]
    pub fn with_drought_reserve(self, reserve: bool) -> Self {
        Self {
            drought_reserve: reserve,
            ..self
        }
    }

    /// The same, where dirty ground and water take longer to clean.
    #[must_use]
    pub fn with_soil(self, soil: &'a Soil) -> Self {
        Self {
            soil: Some(soil),
            ..self
        }
    }

    /// The share of the water from a cell that plants can clean.
    fn clean(&self, cell: usize) -> f64 {
        self.soil.map_or(1.0, |soil| soil.clean(cell))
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
        best.map(|(mut intake, _)| {
            // Preserve the existing source ranking and lift. Reduce the common source
            // budget before it enters the allocator, not each individual pump's share.
            if self.drought_reserve && self.dryness > 0.0 {
                intake.reserved_units = intake.source_yield_units / 5;
                intake.source_yield_units -= intake.reserved_units;
            }
            intake
        })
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
            source_yield_units: round(
                yielded.min(rated) * yield_left(Some(kind), self.dryness) * self.clean(source),
            ) as u64,
            reserved_units: 0,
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
    /// How full the pipes are, from 0 to 1, by cell. Only where something flows.
    #[serde(skip)]
    pub pipes: Vec<(usize, f64)>,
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
    /// Whether it gets less because a pipe on the way is full.
    #[serde(skip)]
    pub is_cut: bool,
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
    is_cut: bool,
}

/// What plants produce and hold and what buildings get in one pass. Storage only
/// changes when the caller commits it.
pub fn plan(
    utilities: &Utilities,
    (roads, groups): (&Roads, &RoadGroups),
    sources: &Sources,
    consumers: &[Consumer],
    last: &mut LastFlow,
) -> WaterPass {
    let consumers = by_name(consumers, sources.world.terrain().grid.width);
    let plants = utilities.of_kind(UtilityKind::Water);

    let mut production = vec![0; groups.count()];
    let mut available = vec![0; groups.count()];
    // Plants at the same source share what it yields.
    let mut left_at_source = BTreeMap::new();
    let well = WATER_CAPACITY as f64 * yield_left(None, sources.dryness);
    let mut rows = Vec::with_capacity(plants.len());
    for plant in &plants {
        let group = groups.beside(plant.cell).first().copied();
        let intake = sources.best_near(plant.cell);
        let (mut made, mut wells) = (0, 0);
        let clean = sources.clean(plant.cell);
        if let Some(group) = group {
            if !plant.health.is_broken() {
                wells = if sources.site_rated_wells {
                    crate::groundwater::rated_site_units(
                        sources.wells,
                        sources.world.terrain().groundwater_depth[plant.cell],
                        clean,
                    )
                } else {
                    round(sources.wells as f64 * clean) as u64
                };
                made = wells
                    + intake.map_or(round(well * clean) as u64, |intake| {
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
                is_cut: false,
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
    let feeds: Vec<_> = plants
        .iter()
        .zip(&rows)
        .filter_map(|(plant, (group, row))| {
            Some(Feed {
                cell: plant.cell,
                group: (*group)?,
                units: (row.storage_units + row.production_units) as f64,
            })
        })
        .collect();
    let loads: Vec<_> = consumers
        .iter()
        .zip(&customers)
        .map(|(consumer, customer)| Load {
            cell: consumer.cell,
            group: customer.as_ref().map(|it| it.main),
            units: customer.as_ref().map_or(0.0, |it| it.delivered as f64),
            rank: 0,
        })
        .collect();
    let carried = last.carry((roads, groups), feeds, &loads);
    for (customer, share) in customers.iter_mut().zip(carried.shares) {
        let Some(customer) = customer else { continue };
        let arrived = round(customer.delivered as f64 * share) as u64;
        let kept = customer.delivered - arrived;
        customer.is_cut = kept > 0;
        customer.delivered = arrived;
        delivered[customer.main] -= kept;
        available[customer.main] += kept;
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
                ratio: match &customer {
                    None => 0.0,
                    Some(_) if demand_units == 0 => 1.0,
                    Some(_) => delivered_units as f64 / demand_units as f64,
                },
                is_cut: customer.as_ref().is_some_and(|it| it.is_cut)
                    && delivered_units < demand_units,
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
        pipes: carried.used,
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

#[cfg(test)]
mod tests {
    use prism_domain::compat::city_save::SavedUtilities;
    use prism_world::drainage::Grid;

    use super::*;
    use crate::roads::RoadKind;
    use crate::utilities::User;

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
                is_cut: false,
            })
        };
        let mut customers = [customer(&[0, 1]), customer(&[0])];
        assert_eq!(send_backup(&mut customers, &[10, 10, 0]), [10, 10, 0]);
        assert!(customers.iter().flatten().all(|c| c.backup == 10));
    }

    /// What `count` buildings get that need 50 units each, along a street with plants at its
    /// west end that have so much in store.
    fn along(
        kind: RoadKind,
        plants: usize,
        count: usize,
    ) -> (WaterPass, crate::sewage::SewagePass) {
        let world = crate::city::City::starter().ok().unwrap().world;
        let grid = world.terrain().grid;
        let Grid { width, height } = grid;
        let row = height / 2;
        let cells = (0..grid.len()).map(|at| (at / width == row).then_some(kind));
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
        for at in 0..plants {
            utilities.add(UtilityKind::Water, (row + 1) * width + at);
        }
        for plant in utilities.of_kind_mut(UtilityKind::Water) {
            plant.stored_water = WATER_STORAGE;
        }
        let consumers: Vec<_> = (0..count)
            .map(|at| Consumer {
                cell: (row - 1) * width + 6 + at,
                user: User::Building(crate::definitions::Definitions::stock().buildings()[0]),
                power_demand: 0.0,
                heat_demand: 0.0,
                water_demand: 50,
            })
            .collect();
        let streets = (&roads, &groups);
        let last = &mut LastFlow::default();
        let sources = Sources::of(&world, 0.0);
        let water = plan(&utilities, streets, &sources, &consumers, last);
        let sewage = crate::sewage::plan(&utilities, streets, &consumers, &water, width, last);
        (water, sewage)
    }

    #[test]
    fn pipes_carry_only_so_much_and_keep_the_rest_in_the_tanks() {
        // Four plants hold twice as much as these need.
        let (water, _) = along(RoadKind::Local, 4, 10);
        assert_eq!(water.delivered_units, 300);
        assert_eq!(water.unserved_units, 200);
        let cut: Vec<_> = water.buildings.iter().filter(|it| it.is_cut).collect();
        assert_eq!(
            cut.iter()
                .map(|it| it.demand_units - it.delivered_units)
                .sum::<u64>(),
            200
        );
        assert!(water.pipes.iter().any(|it| it.1 >= 1.0));
        let held: u64 = water
            .facilities
            .iter()
            .map(|it| it.storage_units + it.spilled_units)
            .sum();
        assert_eq!(held + 300, water.production_units + 4 * WATER_STORAGE);

        let (water, _) = along(RoadKind::Collector, 4, 10);
        assert_eq!(water.delivered_units, 500);
        assert!(
            water
                .buildings
                .iter()
                .all(|it| !it.is_cut && it.ratio == 1.0)
        );
    }

    #[test]
    fn sewage_that_does_not_fit_stays_where_it_is() {
        // Water comes with 4 plants through wide pipes, and sewers are as wide.
        let (water, sewage) = along(RoadKind::Local, 4, 6);
        assert_eq!(water.delivered_units, 300);
        assert_eq!(sewage.inflow_units, 240);
        assert_eq!(sewage.uncollected_units, 0);
        for pass in [
            along(RoadKind::Local, 4, 10).1,
            along(RoadKind::Arterial, 4, 10).1,
            sewage,
        ] {
            let of = |it: fn(&crate::sewage::BuildingSewage) -> u64| -> u64 {
                pass.buildings.iter().map(it).sum()
            };
            assert_eq!(of(|it| it.collected_units), pass.collected_units);
            assert_eq!(of(|it| it.inflow_units), pass.inflow_units);
            assert_eq!(
                pass.uncollected_units,
                pass.inflow_units - pass.collected_units
            );
        }
    }

    #[test]
    fn dirty_ground_makes_less_water() {
        let city = crate::city::City::living().ok().unwrap();
        // One dirty lake is no trouble if there is a clean one nearby.
        let mut soil = Soil::default();
        for cell in 0..city.world.terrain().grid.len() {
            soil.soak(cell, 10_000);
        }
        let groups = RoadGroups::build(city.roads(), city.world.terrain().grid);
        let made = |soil: &Soil| {
            let sources = Sources::of(&city.world, 0.0).with_soil(soil);
            plan(
                city.utilities(),
                (city.roads(), &groups),
                &sources,
                &[],
                &mut LastFlow::default(),
            )
            .production_units
        };
        assert!(made(&soil) < made(&Soil::default()) / 2);
    }
    #[test]
    fn drought_reserve_conserves_each_shared_surface_source() {
        use prism_world::terrain_generator::Preset;
        let mut shared = false;
        for seed in 0..4 {
            let world = World::generate(seed, 48, 36, 30.0, Preset::RiverValley).unwrap();
            let mut city = crate::city::City::found(&world, 5e7).unwrap();
            for y in (3..33).step_by(3) {
                for x in 3..44 {
                    let ends = [
                        (f64::from(x), f64::from(y)),
                        (f64::from(x + 1), f64::from(y)),
                    ];
                    let _ = city.build_road(&ends, RoadKind::Local);
                    let _ = city.place_utility(UtilityKind::Water, f64::from(x), f64::from(y + 1));
                }
            }
            let grid = city.world.terrain().grid;
            let groups = RoadGroups::build(city.roads(), grid);
            let run = |dryness, reserve| {
                let sources = Sources::of(&city.world, dryness)
                    .with_wells(60)
                    .with_drought_reserve(reserve);
                plan(
                    city.utilities(),
                    (city.roads(), &groups),
                    &sources,
                    &[],
                    &mut LastFlow::default(),
                )
            };
            assert_eq!(run(0.0, false), run(0.0, true));
            let normal = run(1.0, false);
            let reserved = run(1.0, true);
            let mut budgets = BTreeMap::<usize, (u64, u64, usize)>::new();
            for (before, after) in normal.facilities.iter().zip(&reserved.facilities) {
                assert_eq!(before.facility_id, after.facility_id);
                assert_eq!(before.well_units, after.well_units);
                let Some(a) = before.intake else {
                    assert_eq!(before, after);
                    continue;
                };
                let b = after.intake.unwrap();
                assert_eq!(a.cell, b.cell);
                assert_eq!(a.pump_limit_units, b.pump_limit_units);
                assert_eq!(
                    b.source_yield_units,
                    a.source_yield_units - a.source_yield_units / 5
                );
                assert_eq!(b.reserved_units, a.source_yield_units / 5);
                let budget = budgets
                    .entry(a.cell)
                    .or_insert((b.source_yield_units, 0, 0));
                budget.1 += after.intake_units();
                budget.2 += usize::from(after.connected);
            }
            for (limit, used, pumps) in budgets.values() {
                assert!(used <= limit);
                shared |= *pumps > 1 && *limit > 0;
            }
            assert!(reserved.production_units <= normal.production_units);
            let retained = reserved
                .facilities
                .iter()
                .map(|p| p.storage_units)
                .sum::<u64>();
            let initial = city
                .utilities()
                .of_kind(UtilityKind::Water)
                .iter()
                .map(|p| p.stored_water)
                .sum::<u64>();
            assert_eq!(
                retained + reserved.delivered_units + reserved.spilled_units,
                initial + reserved.production_units
            );
        }
        assert!(
            shared,
            "fixture must have a genuinely shared nonempty source"
        );
    }
    #[test]
    fn drought_source_reserve_leaves_ordinary_and_deep_wells_unchanged() {
        use prism_domain::world::{raster::TerrainRaster, types::SurfaceWaterClass};
        let terrain = TerrainRaster {
            seed: 42,
            width: 24,
            height: 16,
            meters_per_cell: 30.0,
            elevation: vec![100.0; 24 * 16],
            water: vec![SurfaceWaterClass::None; 24 * 16],
        };
        let world = World::import(&terrain).unwrap();
        let mut city = crate::city::City::found_on_import(&terrain).unwrap();
        let grid = world.terrain().grid;
        let source = Sources::of(&world, 1.0);
        let site = (3..13)
            .flat_map(|y| (3..21).map(move |x| (x, y)))
            .find(|&(x, y)| source.best_near(y * grid.width + x).is_none())
            .expect("flat waterless raster has a site without a mapped intake");
        let (x, y) = (site.0 as f64, site.1 as f64);
        city.build_road(
            &[(x - 1.0, y - 1.0), (x, y - 1.0), (x + 1.0, y - 1.0)],
            RoadKind::Local,
        )
        .unwrap();
        let groups = RoadGroups::build(city.roads(), grid);
        assert!(!groups.beside(site.1 * grid.width + site.0).is_empty());
        city.place_utility(UtilityKind::Water, x, y).unwrap();
        let run = |dryness, reserve, wells| {
            let sources = Sources::of(&world, dryness)
                .with_wells(wells)
                .with_drought_reserve(reserve);
            plan(
                city.utilities(),
                (city.roads(), &groups),
                &sources,
                &[],
                &mut LastFlow::default(),
            )
        };
        for dryness in [0.0, 1.0] {
            for wells in [0, 60] {
                let ordinary = run(dryness, false, wells);
                let protected = run(dryness, true, wells);
                assert_eq!(ordinary.facilities.len(), 1);
                let plant = &ordinary.facilities[0];
                assert!(plant.connected && plant.intake.is_none());
                assert!(plant.intake_units() > 0);
                assert_eq!(plant.well_units, wells);
                assert_eq!(ordinary, protected);
            }
        }
    }
}
