//! What to do with a building: keep it, renovate it, use it for something else, replace it
//! or join its parcel with others.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, LazyLock};

use prism_domain::buildings::{Building, Use};
use prism_domain::cadastre::graph::CadastralGraph;
use prism_domain::cadastre::id_order::{compare_ids, distinct_ids, id_key};
use prism_domain::error::P2AError;
use prism_world::js_math::{clamp, clamp01, max};
use serde::Serialize;

use crate::building_types::Typology;
use crate::definitions::Definitions;
use crate::ecs::Column;
use crate::property::land::LandMarket;
use crate::renovation::LEAST_RETURN;
use crate::wear::rent_factor;
use crate::zones::Zoning;
use crate::zoning_rules::{District, Envelope};

/// Fees for permits and plans, as a share of what construction costs.
const SOFT_COSTS: f64 = 0.15;
/// Share of what a building would cost new that tearing it down costs.
const DEMOLITION: f64 = 0.08;
const MOST_PARCELS: usize = 4;
/// Shares of the price of land that a sale costs, and holding it until then.
const SALE_COSTS: f64 = 0.02;
const HOLDING_COSTS: f64 = 0.01;
/// How much larger joined parcels can be than the sum of them, in square meters.
const AREA_TOLERANCE_M2: f64 = 0.01;

/// What the market says about the place of a building.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub rent_multiplier: f64,
    pub vacancy_rate: f64,
    pub construction_cost_index: f64,
    pub interest_rate: f64,
}

/// The average rent of the game's buildings that are mostly for a use. `None` if there are
/// none.
pub fn usual_rent(wanted: Use) -> Option<f64> {
    static RENTS: LazyLock<HashMap<Use, f64>> = LazyLock::new(|| {
        let mut totals: HashMap<Use, (f64, f64)> = HashMap::new();
        let kinds = Definitions::stock().buildings().iter();
        for kind in kinds.filter(|kind| !kind.is_mixed()) {
            let (sum, count) = totals.entry(kind.typology.primary_use).or_default();
            *sum += kind.typology.rent_per_m2;
            *count += 1.0;
        }
        let averages = totals.into_iter();
        averages
            .map(|(it, (sum, count))| (it, sum / count))
            .collect()
    });
    RENTS.get(&wanted).copied()
}

/// What a square meter of a building in this condition is worth.
fn value_per_m2(typology: &Typology, place: &Place, condition: f64) -> f64 {
    let vacancy = place.vacancy_rate + (typology.base_vacancy - 0.1);
    let cap_rate = typology.base_cap_rate + typology.risk_weight * 0.015;
    let income = typology.rent_per_m2
        * place.rent_multiplier
        * rent_factor(condition)
        * (1.0 - clamp(vacancy, 0.03, 0.35))
        * (1.0 - typology.operating_expense_ratio);
    max(0.0, income) / clamp(cap_rate, 0.045, 0.11)
}

/// What a building would be worth in this condition, and with this much maintenance to
/// catch up on.
pub fn value(
    building: &Building,
    typology: &Typology,
    place: &Place,
    condition: f64,
    backlog: f64,
) -> f64 {
    let value = value_per_m2(typology, place, condition) * building.gross_floor_area_m2;
    max(0.0, value - backlog)
}

/// Things to do with a building. The first is preferred if two are worth the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Strategy {
    Hold,
    Renovate,
    Convert,
    Redevelop,
    Assemble,
}

/// What a strategy would bring. By default it is not possible.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prospect {
    pub net_value: f64,
    pub expected_return: f64,
    /// From 0 to 1.
    pub risk: f64,
}

impl Default for Prospect {
    fn default() -> Self {
        Self {
            net_value: 0.0,
            expected_return: 0.0,
            risk: 1.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Alternative {
    pub strategy: Strategy,
    pub net_value: f64,
    pub expected_return: f64,
    pub risk_score: f64,
    pub risk_adjusted_return: f64,
    pub eligible: bool,
}

/// What would be best for a building, and what else there is.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BestUse {
    pub building_id: String,
    pub parcel_ids: Vec<String>,
    pub building_condition: f64,
    /// None if nothing brings any money.
    pub best_strategy: Option<Strategy>,
    pub best_value: f64,
    pub hold_value: f64,
    pub redevelopment_premium: f64,
    pub alternatives: Vec<Alternative>,
}

impl BestUse {
    /// Compares keeping a building with `prospects`, each at most once.
    pub fn of(building: &Building, hold_value: f64, prospects: &[(Strategy, Prospect)]) -> Self {
        let others = prospects.iter().map(|&(strategy, prospect)| {
            let risk_adjusted_return = prospect.expected_return * (1.0 - prospect.risk);
            Alternative {
                strategy,
                net_value: prospect.net_value,
                expected_return: prospect.expected_return,
                risk_score: prospect.risk,
                risk_adjusted_return,
                eligible: prospect.net_value > 0.0 && risk_adjusted_return >= LEAST_RETURN,
            }
        });
        let hold = Alternative {
            strategy: Strategy::Hold,
            net_value: hold_value,
            expected_return: 0.0,
            risk_score: 0.0,
            risk_adjusted_return: 0.0,
            eligible: hold_value > 0.0,
        };
        let mut alternatives: Vec<_> = std::iter::once(hold).chain(others).collect();
        alternatives.sort_by_key(|it| it.strategy);
        let eligible = alternatives.iter().filter(|it| it.eligible);
        let best = eligible.min_by(|a, b| {
            let by_value = b.net_value.partial_cmp(&a.net_value);
            let by_value = by_value.unwrap_or(Ordering::Equal);
            by_value.then(a.strategy.cmp(&b.strategy))
        });
        let mut redevelopment = alternatives.iter();
        let redevelopment = redevelopment.find(|it| it.strategy == Strategy::Redevelop);
        let mut parcel_ids = building.parcel_ids.clone();
        parcel_ids.sort_by_cached_key(|id| id_key(id));
        Self {
            building_id: building.id.clone(),
            parcel_ids,
            building_condition: building.lifecycle.condition,
            best_strategy: best.map(|it| it.strategy),
            best_value: best.map_or(0.0, |it| it.net_value),
            hold_value,
            redevelopment_premium: redevelopment.map_or(0.0, |it| it.net_value) - hold_value,
            alternatives,
        }
    }
}

/// Parcels that are worth more together.
#[derive(Clone, Debug, PartialEq)]
pub struct Assembly {
    /// How many parcels join the first.
    pub added: usize,
    /// How much more they are worth than all it costs to join them.
    pub net_uplift: f64,
    pub expected_return: f64,
}

/// What was found out about joining parcels. It only depends on the survey, so it counts until
/// there is another one.
#[derive(Clone, Debug, Default)]
pub struct Rooms {
    survey: Option<Arc<CadastralGraph>>,
    /// Each block alone. Only parcels of the same block can be joined, and to try that in
    /// the whole city takes seconds.
    blocks: HashMap<String, Arc<CadastralGraph>>,
    /// The most floor area for parcels, alone or joined.
    room: HashMap<Vec<String>, f64>,
}

impl Rooms {
    /// Forgets everything if this is another survey.
    pub fn follow(&mut self, survey: &Arc<CadastralGraph>) {
        // As it is kept here, no other survey can be in its place in memory.
        if !self
            .survey
            .as_ref()
            .is_some_and(|it| Arc::ptr_eq(it, survey))
        {
            *self = Self {
                survey: Some(Arc::clone(survey)),
                ..Self::default()
            };
        }
    }
}

impl Rooms {
    /// Whether there is nothing to learn from this.
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty() && self.room.is_empty()
    }

    /// Takes over what somebody found out about the same survey.
    pub fn learn(&mut self, found: Self) {
        self.blocks.extend(found.blocks);
        self.room.extend(found.room);
    }
}

/// What parcels could be joined on. It must not change while anybody looks.
pub struct Ground<'a> {
    parcels: &'a CadastralGraph,
    land: &'a LandMarket,
    /// What tearing down the buildings of each parcel costs, by position.
    demolitions: HashMap<&'a str, Vec<(usize, f64)>>,
    /// What was known before, of the same parcels.
    known: &'a Rooms,
}

/// Looks for parcels to join.
pub struct Assembler<'a> {
    ground: &'a Ground<'a>,
    neighbors: HashMap<String, Vec<String>>,
    /// What was not known before.
    found: Rooms,
}

impl<'a> Ground<'a> {
    pub fn new(
        known: &'a Rooms,
        parcels: &'a CadastralGraph,
        land: &'a LandMarket,
        standing: &'a Column<Building>,
        definitions: &Definitions,
    ) -> Self {
        let mut demolitions: HashMap<_, Vec<_>> = HashMap::new();
        for (position, building) in standing.iter().enumerate() {
            let typology = definitions.typology(&building.typology_id);
            let new = typology.map_or(0.0, |it| building.gross_floor_area_m2 * it.cost_per_m2);
            for parcel in &building.parcel_ids {
                let costs = demolitions.entry(parcel.as_str()).or_default();
                costs.push((position, new * DEMOLITION));
            }
        }
        Self {
            parcels,
            land,
            demolitions,
            known,
        }
    }
}

impl<'a> Assembler<'a> {
    pub fn new(ground: &'a Ground<'a>) -> Self {
        Self {
            ground,
            neighbors: HashMap::new(),
            found: Rooms::default(),
        }
    }

    /// For `Rooms::learn`.
    pub fn into_found(self) -> Rooms {
        self.found
    }

    /// A block alone. Only for one that was asked for before.
    fn block(&self, id: &str) -> &CadastralGraph {
        let known = &self.ground.known.blocks;
        known.get(id).unwrap_or_else(|| &self.found.blocks[id])
    }

    /// The best parcels to join with a parcel, for buildings of a kind.
    pub fn best(
        &mut self,
        seed: &str,
        typology: &Typology,
        place: &Place,
    ) -> Result<Option<Assembly>, P2AError> {
        let cost_per_m2 = typology.cost_per_m2 * place.construction_cost_index * (1.0 + SOFT_COSTS);
        let margin = max(0.0, value_per_m2(typology, place, 100.0) - cost_per_m2);
        let expected_return = if cost_per_m2 > 0.0 {
            margin / cost_per_m2
        } else {
            0.0
        };
        let (parcels, land) = (self.ground.parcels, self.ground.land);
        let (Some(parcel), Some(owner)) = (parcels.get_parcel(seed), land.owner_of(seed)) else {
            return Ok(None);
        };
        let Some(zoning) = Zoning::of_parcels(&parcel.zoning_district_id) else {
            return Ok(None);
        };
        if expected_return < LEAST_RETURN {
            return Ok(None);
        }
        let district = District::of(zoning);

        let is_known = |rooms: &Rooms| rooms.blocks.contains_key(&parcel.block_id);
        if !is_known(self.ground.known) && !is_known(&self.found) {
            let block = parcels.block(&parcel.block_id)?;
            self.found
                .blocks
                .insert(parcel.block_id.clone(), block.into());
        }
        let mut best: Option<(f64, Vec<String>)> = None;
        for ids in self.connected(&parcel.block_id, seed) {
            let mut alone = Vec::with_capacity(ids.len());
            for id in &ids {
                alone.push(
                    self.room_on(&parcel.block_id, std::slice::from_ref(id), district)? * margin,
                );
            }
            let apart = alone.iter().fold(0.0, |sum, value| sum + value);
            let (mut premiums, mut sales, mut holding) = (0.0, 0.0, 0.0);
            for (id, alone) in ids.iter().zip(&alone) {
                if id == seed || land.owner_of(id) == Some(owner) {
                    continue;
                }
                let price = land.value_of(id).unwrap_or(0.0);
                premiums += max(0.0, price - alone);
                sales += price * SALE_COSTS;
                holding += price * HOLDING_COSTS;
            }
            let costs = premiums + sales + holding + self.demolition(seed, &ids);
            // Joining parcels takes long to try, so first see if it could be worth it.
            let areas = ids.iter().filter_map(|id| parcels.get_parcel(id));
            let area = areas.fold(AREA_TOLERANCE_M2, |sum, parcel| sum + parcel.area_m2);
            let stories = f64::from(district.max_stories);
            let most = area * district.max_far.min(district.max_coverage_ratio * stories);
            if most * margin * (1.0 + 1e-9) - apart <= costs {
                continue;
            }
            let gain = self.room_on(&parcel.block_id, &ids, district)? * margin - apart;
            if gain <= costs {
                continue;
            }
            let uplift = gain - costs;
            let is_better = best.as_ref().is_none_or(|(other, others)| {
                let by_value = other.partial_cmp(&uplift).unwrap_or(Ordering::Equal);
                by_value
                    .then_with(|| ids.len().cmp(&others.len()))
                    .then_with(|| compare_ids(&ids.join("|"), &others.join("|")))
                    .is_lt()
            });
            if is_better {
                best = Some((uplift, ids));
            }
        }
        Ok(best.map(|(net_uplift, ids)| Assembly {
            added: ids.len() - 1,
            net_uplift,
            expected_return,
        }))
    }

    /// What tearing down the buildings on other parcels than the first costs.
    fn demolition(&self, seed: &str, ids: &[String]) -> f64 {
        let others = ids.iter().filter(|&id| id != seed);
        let costs = others.filter_map(|id| self.ground.demolitions.get(id.as_str()));
        let mut costs: Vec<_> = costs.flatten().collect();
        costs.sort_by_key(|(position, _)| *position);
        costs.dedup_by_key(|(position, _)| *position);
        costs.into_iter().fold(0.0, |sum, (_, cost)| sum + cost)
    }

    /// All groups of parcels beside each other with this one, in the same block and zone,
    /// that have owners.
    fn connected(&mut self, block: &str, seed: &str) -> BTreeSet<Vec<String>> {
        let mut found = BTreeSet::new();
        let mut open = vec![vec![seed.to_owned()]];
        while let Some(ids) = open.pop() {
            for id in &ids {
                for neighbor in self.neighbors_of(block, id) {
                    if ids.contains(neighbor) {
                        continue;
                    }
                    let joined = distinct_ids(ids.iter().chain([neighbor]));
                    if !found.contains(&joined) {
                        if joined.len() < MOST_PARCELS {
                            open.push(joined.clone());
                        }
                        found.insert(joined);
                    }
                }
            }
        }
        found
    }

    fn neighbors_of(&mut self, block: &str, id: &str) -> &[String] {
        let Self {
            ground,
            neighbors,
            found,
        } = self;
        neighbors.entry(id.to_owned()).or_insert_with(|| {
            let land = ground.land;
            let known = &ground.known.blocks;
            let parcels = known.get(block).unwrap_or_else(|| &found.blocks[block]);
            let here = parcels.get_parcel(id);
            let mut others = parcels.adjacent_parcel_ids(id);
            others.retain(|other| {
                land.owner_of(other).is_some()
                    && here
                        .zip(parcels.get_parcel(other))
                        .is_some_and(|(here, other)| {
                            here.zoning_district_id == other.zoning_district_id
                        })
            });
            others
        })
    }

    /// The most floor area that fits on parcels if they are joined. None fits if they
    /// cannot be.
    fn room_on(
        &mut self,
        block: &str,
        ids: &[String],
        district: &'static District,
    ) -> Result<f64, P2AError> {
        let known = self.ground.known.room.get(ids);
        if let Some(&room) = known.or_else(|| self.found.room.get(ids)) {
            return Ok(room);
        }
        let room = if let [id] = ids {
            most_floor_area(self.ground.parcels, id, district)?
        } else {
            let mut joined = CadastralGraph::clone(self.block(block));
            let result = joined.assemble_parcels(ids);
            match result.resulting_parcel_ids.first() {
                Some(id) => most_floor_area(&joined, id, district)?,
                None => 0.0,
            }
        };
        self.found.room.insert(ids.to_vec(), room);
        Ok(room)
    }
}

fn most_floor_area(
    parcels: &CadastralGraph,
    id: &str,
    district: &'static District,
) -> Result<f64, P2AError> {
    let parcel = parcels.get_parcel(id).expect("the parcel is there");
    Ok(Envelope::of(parcel, parcels, district)?.max_gross_floor_area_m2)
}

/// Returns and risks go from 0 to 1.
pub fn share(value: f64) -> f64 {
    if value.is_finite() {
        clamp01(value)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use prism_world::terrain_generator::Preset;
    use prism_world::world::World;

    use super::*;
    use crate::city::City;
    use crate::roads::RoadKind;
    use crate::zones::{ZoneKind, Zoning};

    /// Trying to join parcels in their block alone must say the same as in the whole city.
    #[test]
    fn parcels_join_in_their_block_as_in_the_city() {
        let world = World::generate(5, 20, 20, 30.0, Preset::Plain)
            .ok()
            .unwrap();
        let mut city = City::found(&world, 1e8).ok().unwrap();
        let line = |at: f64| (0..16).map(move |along| (at, f64::from(along)));
        for (at, kind) in [(1.0, RoadKind::Local), (5.0, RoadKind::Arterial)] {
            let road: Vec<_> = line(at).collect();
            city.build_road(&road, kind).ok().unwrap();
        }
        for at in [0.0, 4.0, 9.0] {
            let road: Vec<_> = line(at).map(|(x, y)| (y, x)).collect();
            for cell in road {
                // Crossings are there already.
                let _ = city.build_road(&[cell], RoadKind::Local);
            }
        }
        for (x, kind) in [(2, ZoneKind::Residential), (6, ZoneKind::Commercial)] {
            let cells = (x..x + 3).flat_map(|x| (1..9).map(move |y| (f64::from(x), f64::from(y))));
            let cells: Vec<_> = cells.collect();
            assert!(
                city.paint_zone(&cells, kind.into())
                    .is_ok_and(|count| count > 0)
            );
        }

        // Only land with an owner can be joined, and it gets one with its first building.
        assert!(city.settle(10.0).is_ok());
        for _ in 0..250 {
            city.step().ok().unwrap();
        }

        let whole = city.parcels();
        let known = Rooms::default();
        let nothing = Column::default();
        let ground = Ground::new(
            &known,
            whole,
            &city.property().land,
            &nothing,
            Definitions::stock(),
        );
        let mut assembler = Assembler::new(&ground);
        let (mut joined, mut refused) = (0, 0);
        for parcel in whole.list_parcels() {
            let zoning = Zoning::of_parcels(&parcel.zoning_district_id).unwrap();
            let district = District::of(zoning);
            let block = whole.block(&parcel.block_id).ok().unwrap();
            assert_eq!(
                block.adjacent_parcel_ids(&parcel.id),
                whole.adjacent_parcel_ids(&parcel.id)
            );
            assembler
                .found
                .blocks
                .insert(parcel.block_id.clone(), block.into());
            for ids in assembler.connected(&parcel.block_id, &parcel.id) {
                let mut city = whole.clone();
                let result = city.assemble_parcels(&ids);
                let expected = result.resulting_parcel_ids.first();
                let expected =
                    expected.map(|id| most_floor_area(&city, id, district).ok().unwrap());
                let room = assembler
                    .room_on(&parcel.block_id, &ids, district)
                    .ok()
                    .unwrap();
                assert_eq!(room, expected.unwrap_or(0.0), "{ids:?}");
                joined += usize::from(expected.is_some());
                refused += usize::from(expected.is_none());
            }
        }
        assert!(
            joined > 5 && refused > 0,
            "{joined} joined, {refused} refused"
        );
    }

    #[test]
    fn what_is_known_of_joined_parcels_counts_until_there_is_another_survey() {
        let survey = |city: &City| Arc::new(city.parcels().clone());
        let mut city = City::living().ok().unwrap();
        let first = survey(&city);
        let mut known = Rooms::default();
        known.follow(&first);
        known.room.insert(vec!["parcel".to_owned()], 1.0);
        known.follow(&first);
        assert_eq!(known.room.len(), 1);
        city.build_road(&[(2.0, 2.0), (2.0, 6.0)], RoadKind::Local)
            .ok()
            .unwrap();
        known.follow(&survey(&city));
        assert!(known.room.is_empty());
    }
}
