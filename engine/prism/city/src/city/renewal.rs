//! How buildings age and are renovated, and what land is worth.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use prism_domain::buildings::{Building, BuildingStatus, LotBuildingStatus, ProjectPhase, Use};
use prism_domain::cadastre::geometry::{point_in_ring, polygon_area};
use prism_domain::cadastre::types::WorldPoint;
use prism_domain::error::P2AError;
use prism_domain::js_math::round;
use prism_world::js_math::{clamp, max, min};
use serde::{Serialize, Serializer};

use super::City;
use super::abandonment::{DARK, is_abandoned, is_hopeless, price_left};
use super::libraries::Leisure;
use super::local::Around;
use super::surroundings::Surroundings;
use crate::best_use::{
    Assembler, Assembly, BestUse, Ground, Place, Prospect, Strategy, share, usual_rent, value,
};
use crate::budget::interest_rate;
use crate::building_types::Typology;
use crate::economy::names;
use crate::evictions::NEGLECT;
use crate::heritage::CITY_PART;
use crate::land_prices::{Influence, LandPart, LandPrices};
use crate::lots::{CELL_METERS, Lot, lot_id};
use crate::projects::{Project, usual_land_value};
use crate::redevelopment::Redevelopment;
use crate::renovation::{self, GUT, LIGHT, MAJOR, Quote};
use crate::wear::{self, Care};
use crate::zones::{ZoneKind, Zoning};
use crate::zoning_rules::{District, frontage_meters, provided_parking, required_parking};

/// Added to the risk of a renovation if the building is for something else after it.
const NEW_USE_RISK: f64 = 0.1;

/// What the owner of a building does with it.
struct Plan {
    report: BestUse,
    change: Option<Change>,
    /// Whether they give it up now.
    is_given_up: bool,
    /// Whether it would pay to join parcels.
    can_join: bool,
}

/// What happened to buildings and land. Not saved.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenewalReport {
    pub last_renovation_tick: Option<u64>,
    pub last_lifecycle_tick: Option<u64>,
    pub last_market_tick: Option<u64>,
    /// These three are about the last time only.
    pub aged_buildings: usize,
    pub holdings_revalued: usize,
    pub assembly_candidates: usize,
    pub renovations_started: usize,
    /// How often owners gave up a building, and how often somebody took one over.
    pub given_up: usize,
    pub taken_over: usize,
    pub conversions_started: usize,
    pub renovations_completed: usize,
    pub holdings_registered: usize,
    pub holdings_released: usize,
    /// For each building that is in use.
    #[serde(serialize_with = "as_list")]
    pub highest_best_use: Arc<Vec<BestUse>>,
}

fn as_list<S: Serializer>(uses: &Arc<Vec<BestUse>>, to: S) -> Result<S::Ok, S::Error> {
    uses.as_slice().serialize(to)
}

/// Who is in a standing building.
#[derive(Clone, Copy, Debug)]
struct Tenancy {
    /// From 0 to 1.
    occupancy: f64,
    /// The part of it for which owners get nothing: people who do not pay, and what a limit
    /// takes off the rents.
    unpaid: f64,
    is_empty: bool,
    /// Whether nobody lives there or no firm is open. One may still want to open there.
    is_unused: bool,
    is_protected: bool,
    /// The lot of the building in the market. None if it is not there.
    lot: Option<Lot>,
}

/// What does not change while the uses of land are compared.
struct LandUse {
    prices: LandPrices,
    person_accessibility: f64,
    leisure: Leisure,
    interest_rate: f64,
    /// The first lot on each parcel.
    lots: HashMap<String, Lot>,
}

/// A way to change a building, and what that would bring.
#[derive(Clone, Copy)]
struct Change {
    quote: Quote,
    destination: Option<Use>,
    prospect: Prospect,
}

impl Change {
    /// The one that brings more. The first counts if both bring the same.
    fn better(best: Option<Self>, other: Self) -> Option<Self> {
        let is_better = best.is_none_or(|best| other.prospect.net_value > best.prospect.net_value);
        Some(if is_better { other } else { best? })
    }
}

/// Why land is worth what it is: `usual`, times `market`, times one and all `parts`, times
/// `sales`. Very high and very low values are cut off.
#[derive(Clone, Debug, PartialEq)]
pub struct LandWorth {
    pub zone: ZoneKind,
    /// What so much land for this use costs in an average city.
    pub usual: f64,
    /// How much the city wants such land, as a factor.
    pub market: f64,
    pub parts: [(LandPart, f64); 5],
    /// What makes up the neighborhood, besides services and access, and how much of it
    /// there is.
    pub influences: [(Influence, f64); 7],
    /// How many times as much as usual people paid for homes nearby.
    pub sales: f64,
    /// Without buildings.
    pub value: f64,
}

impl City {
    pub fn renewal(&self) -> &RenewalReport {
        &self.renewal
    }

    /// Goes on with renovations.
    pub fn advance_renovations(&mut self, tick: u64) {
        self.tick = tick;
        let standing = self.buildings.standing().iter().enumerate();
        let renovated = standing.filter(|(_, it)| it.status == BuildingStatus::Renovation);
        let renovated: Vec<_> = renovated.map(|(at, _)| at).collect();
        for at in renovated {
            if renovation::advance(self.buildings.edit(at), tick as f64) {
                self.renewal.renovations_completed += 1;
            }
        }
        self.renewal.last_renovation_tick = Some(tick);
    }

    /// Lets buildings age. Those who use them pay for what they need.
    pub fn age_buildings(&mut self, tick: u64) -> Result<(), P2AError> {
        self.tick = tick;
        self.settle_buildings();
        let tenancies = self.tenancies()?;
        let around = self.around();
        let surroundings = self.surroundings();
        let has_money = self.can_rebuild();
        let mut aged = 0;
        for (position, tenancy) in tenancies.into_iter().enumerate() {
            let building = &self.buildings.standing()[position];
            let can_age = matches!(
                building.status,
                BuildingStatus::Occupied | BuildingStatus::Vacant | BuildingStatus::Abandoned
            );
            let Some(typology) = self.typology_of(building) else {
                continue;
            };
            if !can_age || building.gross_floor_area_m2 <= 0.0 {
                continue;
            }
            let paying = tenancy.occupancy - tenancy.unpaid;
            let paid = if is_abandoned(building) {
                0.0
            } else {
                clamp(0.4 + 0.6 * paying, 0.0, 1.0)
            };
            let cost = wear::maintenance_cost(building, typology);
            let help = if tenancy.is_protected && has_money {
                cost * CITY_PART
            } else {
                0.0
            };
            self.heritage.owe(help);
            let care = Care {
                maintenance: cost * paid + help,
                occupancy: tenancy.occupancy,
                environmental_stress: self.environmental_stress(building, &surroundings),
                service_stress: self.service_stress(building, &around),
            };
            let lifecycle = wear::age(building, typology, &care);
            self.buildings.edit(position).lifecycle = lifecycle;
            aged += 1;
        }
        self.renewal.aged_buildings = aged;
        self.renewal.last_lifecycle_tick = Some(tick);
        Ok(())
    }

    /// The first half of a year of the land market: land gets owners and values.
    pub fn appraise_land(&mut self, tick: u64, person_accessibility: f64) -> Result<(), P2AError> {
        self.tick = tick;
        self.settle_buildings();
        self.price_homes(person_accessibility);
        let tenancies = self.tenancies()?;
        let land_use = self.land_use(person_accessibility)?;
        self.value_land(&tenancies, &land_use);
        Ok(())
    }

    /// The other half: buildings are renovated or converted if nothing else would be better.
    pub fn run_land_market(
        &mut self,
        tick: u64,
        person_accessibility: f64,
    ) -> Result<(), P2AError> {
        self.tick = tick;
        self.settle_buildings();
        let tenancies = self.tenancies()?;
        let land_use = self.land_use(person_accessibility)?;

        let mut replacements = HashMap::new();
        for (cell, _, project) in self.redevelopment_for(&land_use).projects {
            replacements.insert(cell, project);
        }
        // Only parcels of one block can be joined, so each block is a part of the work.
        let standing = self.buildings.standing();
        let mut blocks: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (position, building) in standing.iter().enumerate() {
            let parcel = building.parcel_ids.first();
            let parcel = parcel.and_then(|id| self.parcels.get_parcel(id));
            let block = parcel.map_or("", |parcel| parcel.block_id.as_str());
            blocks.entry(block).or_default().push(position);
        }
        let blocks: Vec<_> = blocks.into_values().collect();
        let mut rooms = std::mem::take(&mut self.rooms);
        Arc::make_mut(&mut rooms).follow(&self.parcels);
        let ground = Ground::new(
            &rooms,
            &self.parcels,
            &self.property.land,
            standing,
            self.definitions,
        );
        let parts = self.cores.map(
            blocks.len(),
            || (),
            |(), at| {
                let mut assembler = Assembler::new(&ground);
                let plans = blocks[at].iter().map(|&position| {
                    let tenancy = &tenancies[position];
                    let plan = self.plan_for(
                        &standing[position],
                        tenancy,
                        &land_use,
                        tenancy.lot.and_then(|lot| replacements.get(&lot.cell)),
                        &mut assembler,
                    );
                    Ok(plan?.map(|plan| (position, plan)))
                });
                let plans: Result<Vec<_>, P2AError> = plans.collect();
                (plans, assembler.into_found())
            },
        );
        drop(ground);
        let mut plans = Vec::with_capacity(standing.len());
        for (part, found) in parts {
            if !found.is_empty() {
                Arc::make_mut(&mut rooms).learn(found);
            }
            plans.extend(part?.into_iter().flatten());
        }
        self.rooms = rooms;
        plans.sort_unstable_by_key(|it| it.0);

        let mut reports = Vec::with_capacity(plans.len());
        let mut changes = Vec::new();
        let mut given_up = Vec::new();
        let mut assemblies = 0;
        for (position, plan) in plans {
            assemblies += usize::from(plan.can_join);
            if plan.is_given_up {
                given_up.push(position);
            }
            changes.extend(plan.change.map(|change| (position, change)));
            reports.push(plan.report);
        }

        self.renewal.given_up += given_up.len();
        for position in given_up {
            self.buildings.edit(position).status = BuildingStatus::Abandoned;
        }
        for (position, change) in changes {
            let building = self.buildings.edit(position);
            self.renewal.taken_over += usize::from(is_abandoned(building));
            change
                .quote
                .start(building, tick as f64, change.destination);
            if change.destination.is_some() {
                self.renewal.conversions_started += 1;
            } else {
                self.renewal.renovations_started += 1;
            }
        }
        self.renewal.assembly_candidates = assemblies;
        self.renewal.highest_best_use = Arc::new(reports);
        self.renewal.last_market_tick = Some(tick);
        Ok(())
    }

    /// What the owner of a building does with it, if anybody can do anything. `replacement` is
    /// what developers would build instead.
    fn plan_for(
        &self,
        building: &Building,
        tenancy: &Tenancy,
        land_use: &LandUse,
        replacement: Option<&Project>,
        assembler: &mut Assembler,
    ) -> Result<Option<Plan>, P2AError> {
        let is_idle = building
            .project
            .as_ref()
            .is_none_or(|project| project.phase == ProjectPhase::None);
        let is_given_up = is_abandoned(building);
        if building.status != BuildingStatus::Occupied && !is_given_up || !is_idle {
            return Ok(None);
        }
        let Some(typology) = self.typology_of(building) else {
            return Ok(None);
        };
        let Some(place) = self.place_of(building, tenancy, land_use) else {
            return Ok(None);
        };
        let state = &building.lifecycle;
        let (condition, backlog) = (state.condition, state.maintenance_backlog);
        let worth = value(building, typology, &place, condition, backlog);
        let price = if is_given_up {
            worth * price_left(building)
        } else {
            worth
        };
        // Nobody wants a building in the dark, however many look for one.
        let is_supplied = |cell| self.supplies_at(cell, &land_use.leisure.around) >= DARK;
        let is_wanted = self.are_wanted(typology) && self.cell_of(building).is_none_or(is_supplied);
        let is_public = tenancy
            .lot
            .is_some_and(|it| self.public_homes.is_at(it.cell));
        let is_kept = !tenancy.is_unused || is_public || tenancy.is_protected;
        // The owner does not pay for work any more if nobody came for years.
        let is_lost = !is_wanted && (is_given_up || !is_kept && is_hopeless(building));
        let is_empty = tenancy.is_empty || is_given_up;
        let renovation =
            best_renovation(building, typology, &place, price, is_empty).filter(|_| !is_lost);
        let conversion = if tenancy.is_empty && !is_public && !tenancy.is_protected {
            self.best_conversion(building, typology, &place, worth)?
        } else {
            None
        };
        let assembly = match building.parcel_ids.as_slice() {
            [parcel] => assembler.best(parcel, typology, &place)?,
            _ => None,
        };
        let prospect = |change: &Option<Change>| change.map_or_default(|it| it.prospect);
        let mut prospects = vec![
            (Strategy::Renovate, prospect(&renovation)),
            (Strategy::Convert, prospect(&conversion)),
            (Strategy::Redevelop, replacing(replacement)),
        ];
        if let Some(assembly) = &assembly {
            let prospect = joining(assembly, worth, typology);
            prospects.push((Strategy::Assemble, prospect));
        }
        let report = BestUse::of(building, price, &prospects);
        let change = match report.best_strategy {
            Some(Strategy::Renovate) => renovation,
            Some(Strategy::Convert) => conversion,
            // Developers replace buildings, and nobody joins parcels yet.
            _ => None,
        };
        Ok(Some(Plan {
            can_join: assembly.is_some(),
            is_given_up: is_lost && !is_given_up && change.is_none(),
            change,
            report,
        }))
    }

    /// Gives built land an owner, and says what all land with an owner is worth.
    fn value_land(&mut self, tenancies: &[Tenancy], land_use: &LandUse) {
        let mut improvements: HashMap<&str, f64> = HashMap::new();
        let standing = self.buildings.standing();
        for (building, tenancy) in standing.iter().zip(tenancies) {
            let Some(worth) = self.worth_of(building, tenancy, land_use) else {
                continue;
            };
            let part = worth / building.parcel_ids.len() as f64;
            for parcel in &building.parcel_ids {
                *improvements.entry(parcel).or_default() += part;
            }
        }
        let mut land = self.property.land.clone();
        let width = self.world.terrain().grid.width;
        let public = self.public_homes.list();
        let public = public.filter_map(|cell| self.buildings.standing_at(cell, width));
        let public: HashSet<_> = public.map(|building| building.id.as_str()).collect();
        let private = standing
            .iter()
            .filter(|it| !public.contains(it.id.as_str()));
        for parcel in private.flat_map(|building| &building.parcel_ids) {
            if land.register(parcel) {
                self.renewal.holdings_registered += 1;
            }
        }
        self.renewal.holdings_released += land.release_empty(&self.buildings);
        self.renewal.holdings_revalued = land.revalue(|parcel| {
            let improvement = improvements.get(parcel).copied().unwrap_or(0.0);
            let worth = self.land_value(parcel, land_use) + improvement;
            Some(round(worth * 100.0) / 100.0)
        });
        self.property.land = land;
    }

    /// What a building is worth without its land. `None` if nobody knows.
    fn worth_of(&self, building: &Building, tenancy: &Tenancy, land_use: &LandUse) -> Option<f64> {
        let typology = self.typology_of(building)?;
        let place = self.place_of(building, tenancy, land_use)?;
        let is_built =
            building.status != BuildingStatus::Construction && building.gross_floor_area_m2 > 0.0;
        if !is_built {
            return Some(0.0);
        }
        let state = &building.lifecycle;
        let backlog = state.maintenance_backlog;
        Some(value(building, typology, &place, state.condition, backlog))
    }

    /// What the finished building in a cell is worth now without its land. If a building
    /// stands on several cells, each has the same part of it.
    pub(super) fn worth_at(&self, cell: usize) -> Option<f64> {
        let on_standing = self.lots_of_standing().ok()?;
        let (&position, cells) = on_standing.iter().find(|it| it.1.contains(&cell))?;
        let building = &self.buildings.standing()[position];
        let tenancies = self.tenancies().ok()?;
        let land_use = self.land_use(self.person_accessibility()).ok()?;
        let worth = self.worth_of(building, &tenancies[position], &land_use)?;
        Some(worth / cells.len() as f64)
    }

    /// Takes land off the market that nobody built on or sold.
    pub(super) fn release_land(&mut self) {
        let released = self.property.land.release_empty(&self.buildings);
        self.renewal.holdings_released += released;
    }

    /// What a parcel would be worth without buildings.
    fn land_value(&self, parcel: &str, land_use: &LandUse) -> f64 {
        self.land_worth(parcel, land_use).map_or(0.0, |it| it.value)
    }

    /// Why the land of a parcel is worth what it is. `None` where nobody can build.
    pub fn explain_land(&self, parcel: &str) -> Option<LandWorth> {
        let land_use = self.land_use(self.person_accessibility()).ok()?;
        self.land_worth(parcel, &land_use)
    }

    fn land_worth(&self, parcel: &str, land_use: &LandUse) -> Option<LandWorth> {
        let parcel = self.parcels.get_parcel(parcel)?;
        let zone = Zoning::of_parcels(&parcel.zoning_district_id)?.kind();
        let lot = land_use.lots.get(&parcel.id)?;
        let conditions = self.lot_conditions(lot, land_use.person_accessibility, &land_use.leisure);
        let multiplier = land_use
            .prices
            .at(lot.zone, &conditions)
            .land_value_multiplier;
        let usual = usual_land_value(zone);
        let cell_area = CELL_METERS * CELL_METERS;
        Some(LandWorth {
            zone,
            usual: usual * parcel.area_m2 / cell_area,
            market: land_use.prices.in_zone(lot.zone).land_value_index,
            parts: conditions.parts_of_land_value(lot.zone),
            influences: self.influences(lot, &land_use.leisure),
            sales: conditions.paid_nearby,
            value: usual * clamp(multiplier, 0.4, 2.0) * parcel.area_m2 / cell_area,
        })
    }

    fn land_use(&self, person_accessibility: f64) -> Result<LandUse, P2AError> {
        let width = self.world.terrain().grid.width;
        let parcels = self.parcels.list_parcels().iter().enumerate();
        let first_lots = parcels.filter_map(|(position, parcel)| {
            let lots = self.plots.lots_of(position).iter();
            let first = lots.min_by_key(|lot| lot_id(lot.cell, width))?;
            Some((parcel.id.clone(), *first))
        });
        Ok(LandUse {
            prices: self.land_prices(person_accessibility),
            person_accessibility,
            leisure: self.leisure(),
            interest_rate: clamp(interest_rate(&self.conditions.settlement), 0.0, 1.0),
            lots: first_lots.collect(),
        })
    }

    fn redevelopment_for(&self, land_use: &LandUse) -> Redevelopment {
        let affordability =
            self.residents
                .affordability(&self.cores, &self.households, &self.market);
        let access = land_use.person_accessibility;
        self.redevelopment_at(&land_use.prices, &affordability, access, &land_use.leisure)
    }

    fn place_of(
        &self,
        building: &Building,
        tenancy: &Tenancy,
        land_use: &LandUse,
    ) -> Option<Place> {
        let known = tenancy.lot;
        let lot = known.or_else(|| {
            let parcel = building.parcel_ids.first()?;
            land_use.lots.get(parcel).copied()
        })?;
        let conditions =
            self.lot_conditions(&lot, land_use.person_accessibility, &land_use.leisure);
        let prices = land_use.prices.at(lot.zone, &conditions);
        Some(Place {
            rent_multiplier: prices.market_rent_multiplier,
            vacancy_rate: prices.market_vacancy_rate,
            construction_cost_index: conditions.construction_cost_index,
            interest_rate: land_use.interest_rate,
        })
    }

    /// The best other use for an empty building.
    fn best_conversion(
        &self,
        building: &Building,
        typology: &Typology,
        place: &Place,
        now: f64,
    ) -> Result<Option<Change>, P2AError> {
        let id = building.parcel_ids.first();
        let Some(parcel) = id.and_then(|id| self.parcels.get_parcel(id)) else {
            return Ok(None);
        };
        let Some(zoning) = Zoning::of_parcels(&parcel.zoning_district_id) else {
            return Ok(None);
        };
        let rent = typology.rent_per_m2;
        let suitability = typology.conversion_suitability;
        if rent <= 0.0 || suitability <= 0.0 {
            return Ok(None);
        }
        // What else could be built here does not matter, and takes long to find out.
        let district = District::of(zoning);
        let frontage = frontage_meters(parcel, &self.parcels)?;
        let footprint = polygon_area(&building.footprint)?;
        let parking = provided_parking(parcel.area_m2, footprint, frontage);
        let condition = GUT.condition_of(building);
        let backlog = GUT.backlog_of(building, typology);
        let renovated = value(building, typology, place, condition, backlog);
        let mut best = None;
        for &destination in district.permitted_uses {
            let uses = building.floors.iter().flat_map(|floor| &floor.uses);
            let is_known = uses.into_iter().any(|part| part.kind == destination)
                || building.entitlement.approved_uses.contains(&destination);
            let Some(new_rent) = usual_rent(destination).filter(|_| !is_known) else {
                continue;
            };
            let after = renovated * max(0.0, 1.0 + suitability * (new_rent / rent - 1.0));
            let area = building.gross_floor_area_m2;
            let needed = required_parking(area, &[destination], &district.parking_per_100_m2);
            let quote = GUT.quote(building, typology, now, after, place.interest_rate);
            let Some(quote) = quote.filter(|_| parking >= needed) else {
                continue;
            };
            let other = Change {
                quote,
                destination: Some(destination),
                prospect: Prospect {
                    net_value: max(0.0, after - quote.investment),
                    expected_return: share(quote.expected_return),
                    risk: share(GUT.risk + NEW_USE_RISK + typology.risk_weight * 0.2),
                },
            };
            best = Change::better(best, other);
        }
        Ok(best)
    }

    /// Who is in each standing building, in the same order.
    fn tenancies(&self) -> Result<Vec<Tenancy>, P2AError> {
        let on_standing = self.lots_of_standing()?;
        let width = self.world.terrain().grid.width;
        let mut residents: HashMap<usize, f64> = HashMap::new();
        for (home, amount) in self.households.housed() {
            *residents.entry(home.address.cell).or_default() += amount;
        }
        let firms = self.economy.firms().filter(|firm| !firm.is_closed());
        let mut workers = HashMap::new();
        for firm in firms {
            workers.entry(firm.cell).or_insert(firm.filled_jobs);
        }
        let open: HashSet<_> = self
            .economy
            .firms()
            .filter(|firm| firm.is_open())
            .map(|firm| firm.cell)
            .collect();
        let ratio = |part: f64, whole: f64| {
            if whole > 0.0 {
                share(part / whole)
            } else {
                0.0
            }
        };
        let far_behind = self.far_behind();
        let held_upkeep = self.held_upkeep();
        let jobs = self.economy.employment();
        let usual_residents = ratio(self.population(), self.homes_room());
        let usual_workers = ratio(jobs.employed as f64, jobs.total_jobs as f64);

        let standing = self.buildings.standing().iter().enumerate();
        let tenancies = standing.map(|(position, building)| {
            let typology = self.typology_of(building);
            let is_home = typology.is_some_and(|it| it.primary_use == Use::Residential);
            let Some(cells) = on_standing.get(&position) else {
                return Tenancy {
                    occupancy: if is_home {
                        usual_residents
                    } else {
                        usual_workers
                    },
                    unpaid: 0.0,
                    is_empty: false,
                    is_unused: false,
                    is_protected: false,
                    lot: None,
                };
            };
            let mut cells = cells.clone();
            cells.sort_unstable_by_key(|&cell| names::Place::of(cell, width));
            let (mut room, mut taken, mut unpaid, mut is_empty) = (0.0, 0.0, 0.0, true);
            for cell in &cells {
                let building = &self.buildings.on_lots()[cell];
                if building.status != LotBuildingStatus::Occupied {
                    continue;
                }
                if is_home {
                    room += f64::from(building.definition.resident_capacity);
                    let here = residents.get(cell).copied().unwrap_or(0.0);
                    taken += here;
                    unpaid += far_behind.get(cell).copied().unwrap_or(0.0) * NEGLECT;
                    unpaid += held_upkeep.get(cell).copied().unwrap_or(0.0);
                    is_empty &= here <= 0.0;
                } else {
                    room += f64::from(building.definition.job_capacity);
                    let here = workers.get(cell);
                    taken += here.copied().map_or(0.0, f64::from);
                    is_empty &= here.is_none();
                }
            }
            Tenancy {
                is_unused: room > 0.0
                    && if is_home {
                        is_empty
                    } else {
                        !cells.iter().any(|it| open.contains(it))
                    },
                occupancy: ratio(taken, room),
                unpaid: ratio(unpaid, room),
                is_empty,
                is_protected: cells.iter().any(|&it| self.heritage.at(it).is_some()),
                lot: cells
                    .iter()
                    .find_map(|&cell| self.plots.lot_at(cell).copied()),
            }
        });
        Ok(tenancies.collect())
    }

    /// The share of each standing building that tenants pay for, by its position.
    pub(super) fn earning_shares(&self) -> Result<Vec<f64>, P2AError> {
        let tenancies = self.tenancies()?.into_iter();
        Ok(tenancies.map(|it| it.occupancy - it.unpaid).collect())
    }

    /// The cells of the buildings on lots that stand as each building, by its position.
    fn lots_of_standing(&self) -> Result<BTreeMap<usize, Vec<usize>>, P2AError> {
        let width = self.world.terrain().grid.width;
        let standing = self.buildings.standing();
        let near = self.buildings.near_cells(width);
        let mut on_parcel: HashMap<&str, Vec<usize>> = HashMap::new();
        for (position, building) in standing.iter().enumerate() {
            for parcel in &building.parcel_ids {
                on_parcel.entry(parcel).or_default().push(position);
            }
        }
        let mut found: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (&cell, building) in self.buildings.on_lots() {
            let kind = building.definition.typology.id;
            let middle = WorldPoint {
                x: ((cell % width) as f64 + 0.5) * CELL_METERS,
                y: ((cell / width) as f64 + 0.5) * CELL_METERS,
            };
            let mut same = None;
            for &position in near.get(&cell).into_iter().flatten() {
                let other = &standing[position];
                if other.typology_id == kind && point_in_ring(middle, &other.footprint)? {
                    same = Some(position);
                    break;
                }
            }
            if same.is_none() {
                let parcels = self.plots.at(cell).iter();
                let others = parcels.filter_map(|&position| {
                    let parcel = &self.parcels.list_parcels()[position];
                    on_parcel.get(parcel.id.as_str())
                });
                let mut others = others.flatten().copied().collect::<Vec<_>>();
                others.retain(|&position| standing[position].typology_id == kind);
                same = others.into_iter().min();
            }
            if let Some(position) = same {
                found.entry(position).or_default().push(cell);
            }
        }
        Ok(found)
    }

    /// How much a building suffers from missing utilities and services, from 0 to 1.
    fn service_stress(&self, building: &Building, around: &Around) -> f64 {
        let Some(cell) = self.cell_of(building) else {
            return 0.0;
        };
        let utilities = self.supplies_at(cell, around);
        let services = self.services_at(cell, ZoneKind::Residential, around);
        share(1.0 - (0.6 * share(utilities) + 0.4 * share(services)))
    }

    /// The cell in the middle of the first parcel of a building.
    pub(super) fn cell_of(&self, building: &Building) -> Option<usize> {
        let parcel = self.parcels.get_parcel(building.parcel_ids.first()?)?;
        let grid = &self.world.terrain().grid;
        let at = |meters: f64, size: usize| {
            clamp((meters / CELL_METERS).floor(), 0.0, size as f64 - 1.0) as usize
        };
        let x = at(parcel.centroid.x, grid.width);
        Some(x + at(parcel.centroid.y, grid.height) * grid.width)
    }

    /// How much a building suffers from its surroundings, from 0 to 1.
    fn environmental_stress(&self, building: &Building, around: &Surroundings) -> f64 {
        let Some(cell) = self.cell_of(building) else {
            return 0.05;
        };
        let risk = share(self.world.hydrology().susceptibility[cell]);
        let flood = self.papers.map.last_flood.as_ref();
        let depth = flood.and_then(|flood| flood.depth_meters.get(cell));
        let depth = depth.copied().unwrap_or(0.0);
        share(0.05 + 0.5 * risk + 0.25 * min(1.0, depth) + 0.2 * around.blight(cell))
    }
}

fn best_renovation(
    building: &Building,
    typology: &Typology,
    place: &Place,
    now: f64,
    is_empty: bool,
) -> Option<Change> {
    let mut best = None;
    for scope in [&LIGHT, &MAJOR, &GUT] {
        let condition = scope.condition_of(building);
        let backlog = scope.backlog_of(building, typology);
        let after = value(building, typology, place, condition, backlog);
        let quote = scope.quote(building, typology, now, after, place.interest_rate);
        let Some(quote) = quote.filter(|_| is_empty || !scope.needs_vacancy) else {
            continue;
        };
        let other = Change {
            quote,
            destination: None,
            prospect: Prospect {
                net_value: max(0.0, after - quote.investment),
                expected_return: share(quote.expected_return),
                risk: share(scope.risk + typology.risk_weight * 0.2),
            },
        };
        best = Change::better(best, other);
    }
    best
}

fn replacing(project: Option<&Project>) -> Prospect {
    let project = project.filter(|it| it.feasible && it.residual_land_value > 0.0);
    project.map_or_default(|project| Prospect {
        net_value: project.residual_land_value,
        expected_return: share(project.return_on_cost),
        risk: share(project.risk_score),
    })
}

fn joining(assembly: &Assembly, worth: f64, typology: &Typology) -> Prospect {
    Prospect {
        net_value: worth + assembly.net_uplift,
        expected_return: share(assembly.expected_return),
        risk: share(0.15 + 0.05 * assembly.added as f64 + typology.risk_weight * 0.2),
    }
}
