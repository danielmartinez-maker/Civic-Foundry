//! Writes the whole city.

use std::collections::{BTreeMap, HashMap, HashSet};

use prism_domain::compat::city_save::{
    CachedProjection, CachedUtilities, Cells, GAME_VERSION, GarbageProjection, Items, Levels,
    MobilityProjection, Neighborhoods, OldApproach, ParcelZoning, Quality, QueuedSewage,
    SAVE_FORMAT, SaveClock, SaveFile, SavedBudget, SavedCity, SavedDuty, SavedEarthworks,
    SavedFacilities, SavedFieldServices, SavedLevel, SavedPosting, SavedQuality, SavedRoad,
    SavedRoads, SavedTreasury, SavedZonedCell, ServiceCache, ServiceDemand, ServicesProjection,
    StoredWater, TaxProjection, TransitProjection, Transportation,
};
use prism_domain::property::SavedProperty;
use prism_domain::transit::SavedTransit;
use prism_domain::travel::SavedTravel;
use prism_domain::world::types::{
    Biome, ChannelSegment, FloodResult, GeographySnapshot, HydrologySnapshot,
    LegacyTerrainSnapshot, SoilClass, SurfaceWaterClass, TerrainCell, TerrainFieldSnapshot,
    TerrainPhysicalSample, VegetationClass, WatershedRecord, WorldFoundationMode,
    WorldFoundationSnapshot, WorldGenerationConfig,
};
use prism_world::hydrology::Hydrology;
use prism_world::js_number::to_fixed;
use prism_world::terrain::Terrain;
use prism_world::world::World;

use super::{City, Settlement};
use crate::features::Feature;
use crate::lots::lot_id;
use crate::roads::RoadKind;

/// What the city keeps only for its saves.
#[derive(Clone, Debug)]
pub(super) struct Papers {
    pub seed: i64,
    pub rng_state: u32,
    /// How fast the game runs.
    pub speed: f64,
    /// Before the first round, it has no cash, unlike the one that players see.
    pub last_settlement: Settlement,
    pub map: MapOrigin,
}

/// Where the map comes from.
#[derive(Clone, Debug)]
pub(super) struct MapOrigin {
    pub mode: WorldFoundationMode,
    pub seed: i64,
    pub config: WorldGenerationConfig,
    pub scenario_id: Option<String>,
    pub geography: GeographySnapshot,
    /// The ground as it was in cities from before the current maps.
    pub legacy: Option<LegacyTerrainSnapshot>,
    pub last_flood: Option<FloodResult>,
}

impl MapOrigin {
    /// What covered the ground in cities from before the current maps.
    pub fn old_biome(&self, cell: usize) -> Option<Biome> {
        let legacy = self.legacy.as_ref()?;
        legacy.cells.get(cell).map(|it| it.biome)
    }

    pub fn of(saved: &WorldFoundationSnapshot) -> Self {
        Self {
            mode: saved.mode,
            seed: saved.seed,
            config: saved.config.clone(),
            scenario_id: saved.scenario_id.clone(),
            geography: saved.geography.clone(),
            legacy: saved.legacy_compatibility.clone(),
            last_flood: saved.last_flood_result.clone(),
        }
    }
}

impl City {
    /// How high each cell is, from 0 for the lowest to 1 for the highest.
    pub fn heights(&self) -> Vec<f64> {
        if let Some(legacy) = &self.papers.map.legacy {
            return legacy.cells.iter().map(|cell| cell.elevation).collect();
        }
        let meters = &self.world.terrain().elevation;
        let height = relative_heights(meters.iter().copied());
        meters.iter().map(|&meters| height(meters)).collect()
    }

    /// How fast the game runs, as a multiple of the normal speed. 0 while it is paused.
    pub fn speed(&self) -> f64 {
        self.papers.speed
    }

    pub fn set_speed(&mut self, speed: f64) {
        self.papers.speed = speed;
    }

    /// The city as a save.
    pub fn saved(&self) -> SaveFile {
        SaveFile {
            save_format: SAVE_FORMAT,
            saved_with: GAME_VERSION,
            city: self.saved_city(),
        }
    }

    /// What [`City::load`] reads. None if it cannot be written.
    pub fn save_file(&self) -> Option<Vec<u8>> {
        serde_json::to_vec(&self.saved()).ok()
    }

    fn saved_city(&self) -> SavedCity {
        let grid = &self.world.terrain().grid;
        let width = grid.width;
        let world = self.saved_world();
        let terrain = world.legacy_compatibility.clone();
        let terrain = terrain.unwrap_or_else(|| legacy_terrain(&world.terrain));
        let utilities = self.utilities.saved(grid);
        let mut intersections = self.junctions.saved_by_street(&self.network);
        let field_services = self.services_without_lost_calls(&mut intersections);
        let services = self.services.saved(grid);
        let standing = self.buildings.standing().iter();
        let names: HashSet<_> = standing.map(|it| it.id.as_str()).collect();
        let SavedTransit {
            network: lines,
            passengers,
            vehicles,
            operations,
            fleet,
        } = self.saved_transit();
        let SavedTravel {
            trip_generation,
            choices,
            crossings,
        } = self.saved_travel();
        let SavedProperty {
            land,
            ledger,
            home_market,
            mortgages,
            construction,
            permits,
            displacements,
            has_construction_debts: _,
        } = self.property.saved();
        SavedCity {
            seed: self.papers.seed,
            rng_state: self.papers.rng_state,
            terrain: Some(terrain),
            economy: SavedBudget {
                last_settlement: self.papers.last_settlement,
            },
            clock: SaveClock {
                tick: self.tick,
                speed: self.papers.speed,
            },
            taxes: TaxProjection {
                rates: *self.taxes.rates(),
            },
            garbage: GarbageProjection {
                backlog: self.old_waste.saved(width),
            },
            cached: self.saved_conditions(),
            development_policy: Some(*self.policy.state()),
            development_market: Some(self.developers.saved(width)),
            residents: Some(self.households.saved(self.residents.totals())),
            population: None,
            housing_state: None,
            households: None,
            household_life_cycle: None,
            world,
            urban_fabric: self.parcels.snapshot(),
            terrain_sculpting: Some(SavedEarthworks {
                revision: self.world.terrain_revision(),
                buildable_permissions: self.world.permissions().iter().map(|&it| it != 0).collect(),
            }),
            treasury: SavedTreasury {
                balance: self.treasury.balance(),
                transactions: self.saved_postings(),
                road_appropriation: self.treasury.saved_road_appropriation(),
            },
            roads: self.saved_roads(),
            private_car_left_turn_bans: Some(self.network.bans()),
            traffic: self.traffic.saved(&self.network),
            intersections: Some(intersections),
            pavement_wear: Some(self.saved_wear()),
            transportation_3r: Some(Transportation {
                intersections: self.junctions.saved(&self.network),
                dynamic_routing: self.routing.saved(),
                incidents: self.saved_obstructions(),
                parking: self.saved_parking(),
                tolls: self.tolls.saved(width),
            }),
            zoning: self.saved_zones(),
            buildings: Items {
                items: self.buildings.saved_on_lots(width),
            },
            building_identity: self.buildings.saved_identity(),
            utilities: SavedFacilities {
                facilities: utilities.facilities,
                next_id: utilities.next_id,
            },
            parks: self.parks.saved(width),
            hotels: self.hotels.saved(width),
            bonds: self.bonds.saved(),
            elections: self.elections.saved(),
            charter_adopted: self.elections.charter_adopted(),
            campaign: self.elections.campaign(),
            opponent: self.elections.opponent(),
            council_leader: self.elections.leader(self.tick),
            council_bond_vote: self.elections.saved_council_bond_vote(self.tick),
            referendums: self.elections.referendums().saved(),
            water_charges: self.water_charges.saved(),
            sewage_charges: self.sewage_charges.saved(),
            carbon: self.carbon.saved(),
            cooling_centers: self.cooling_centers.saved(),
            difficulty: self.difficulty,
            next_difficulty: self.next_difficulty,
            water_reuse: self.water_reuse,
            is_saving_water: self.is_saving_water,
            has_factory_filters: self.has_factory_filters,
            minimum_wage: self.minimum_wage,
            storm_crews: self.storm_crews.saved(),
            flood_barriers: self.flood_barriers.saved(),
            flood_insurance: self.flood_insurance.saved(|id| names.contains(id)),
            evictions: self.evictions.saved(),
            wealth: self.wealth_years.saved(),
            mobility: self.mobility.saved(),
            reconstruction: self.reconstruction.saved(
                |id| names.contains(id),
                |cell| self.buildings.on_lots().contains_key(cell),
            ),
            profit_tax: self.profit_tax.saved(),
            oversight: self.oversight.saved(),
            inspections: self.inspections.saved(|id| names.contains(id)),
            rent_assistance: self.rent_assistance.saved(),
            rent_limit: self.rent_limit.saved(),
            rent_covenants: self.rent_limit.saved_covenants(),
            heritage: self.heritage.saved(self.world.terrain().grid.width),
            rescue: self.rescue.saved(),
            press: self.press.saved(),
            public_homes: self.public_homes.saved(self.world.terrain().grid.width),
            flu: self.flu.saved(self.world.terrain().grid.width),
            reputations: self.saved_reputations(),
            pensions: self.pensions.saved(),
            specialties: self.specialties.saved(),
            appeals: self.appeals.saved(),
            leaving: self.leaving.saved(self.tick),
            counselors: self.features.counselors.saved(),
            hearings: self.features.hearings.saved(),
            research: self.research.saved(),
            culture: self.culture.saved(),
            utility_board: self.utility_board.saved(),
            social_tariff: self.social_tariff,
            opening_hours: self.opening_hours,
            renewal_budget: self.renewal_budget.saved(),
            reserve_fund: self.reserve_fund.saved(),
            air: self.air.saved(),
            soil: self.soil.saved(self.world.terrain().grid),
            street_trees: self.features.street_trees.saved(),
            promise: self.promise,
            family_doctors: self.features.family_doctors.saved(),
            internet: self.features.internet.saved(),
            taxis: self.features.taxis.saved(),
            ground_cleaning: self.features.ground_cleaning.saved(),
            research_licences: self.features.research_licences.saved(),
            service_tunnels: self.features.service_tunnels.saved(),
            woods: self.features.woods.saved(),
            fields: self.features.fields.saved(),
            debt_advice: self.features.debt_advice.saved(),
            debt_rule: self.features.debt_rule.saved(),
            image_campaign: self.features.image_campaign.saved(),
            apprentice_wages: self.features.apprentice_wages.saved(),
            wage_tax: self.features.wage_tax.saved(),
            loan_guarantees: self.features.loan_guarantees.saved(),
            fire_aid: self.features.fire_aid.saved(),
            car_tax: self.features.car_tax.saved(),
            city_radio: self.features.city_radio.saved(),
            park_programs: self.features.park_programs.saved(),
            warnings: self.features.warnings.saved(),
            electric_cars: self.features.electric_cars.saved(),
            community: self.features.community.saved(),
            step_free: self.features.step_free.saved(),
            groundwater: self.features.groundwater.saved(),
            deadlines: self.features.deadlines.saved(),
            family_allowance: self.family_allowance.saved(),
            advertising: self.advertising.saved(),
            nearness: self.nearness.saved(),
            reached: self.travel.reached().saved(),
            credit_history: self.credit_history.saved(),
            winter_market: self.winter_market,
            park_lights: self.park_lights,
            chronicle: self.chronicle.saved(),
            reversals: self.reversals.saved(&self.rules_of_now()),
            emission_tax: self.emission_tax.saved(),
            subsidies: self.subsidies.saved(),
            attendance: self.school_attendance.saved(),
            justice: self.justice.saved(),
            long_illness: (self.long_illness).saved(self.world.terrain().grid.width),
            goals: self.goals.saved(),
            grants: self.grants.saved(),
            petitions: self.petitions.saved(),
            protests: self.protests.saved(),
            casualties: self.casualties.as_ref().map(|it| {
                let known = self.field_services.emergencies();
                it.saved(|name| known.get(name).is_some())
            }),
            festivals: self.festivals.saved(self.world.terrain().grid.width),
            stadium: {
                let width = self.world.terrain().grid.width;
                self.stadium().map(|it| it.saved(width))
            },
            training: self.training.saved(self.world.terrain().grid.width),
            libraries: self.libraries.saved(self.world.terrain().grid.width),
            heating: self.heating.saved(self.world.terrain().grid),
            shelters: self.shelters.saved(self.world.terrain().grid.width),
            areas: self.areas.saved(),
            mods: self.definitions.mods().to_vec(),
            funerals: self.funerals.saved(self.world.terrain().grid.width),
            school_runs: self.known_school_runs().map(|runs| {
                let width = self.world.terrain().grid.width;
                crate::school_runs::saved(&runs, width)
            }),
            home_prices: Some(self.market.saved(self.world.terrain().grid.width, |cell| {
                let building = self.buildings.on_lots().get(&cell);
                building.is_some_and(|it| it.definition.has_homes())
            })),
            utility_condition: Some(utilities.condition).filter(|it| !it.is_empty()),
            water_supply: utilities.stored_water.map(|levels| {
                let level = |SavedLevel { facility_id, units }| StoredWater {
                    facility_id,
                    storage_units: units,
                };
                Levels {
                    facilities: levels.into_iter().map(level).collect(),
                }
            }),
            wastewater: utilities.queued_sewage.map(|levels| {
                let level = |SavedLevel { facility_id, units }| QueuedSewage {
                    facility_id,
                    pending_units: units,
                };
                Levels {
                    facilities: levels.into_iter().map(level).collect(),
                }
            }),
            isolated_alternate_power_plant_ids: Some(utilities.isolated_plants),
            services: ServicesProjection {
                facilities: services.facilities,
                funding: services.funding,
                fiscal_payment_ratio: services.fiscal_payment_ratio,
                next_facility_id: services.next_id,
                jobs: field_services.jobs,
                next_job_id: field_services.next_job_id,
                vehicles: field_services.vehicles,
                incidents: field_services.incidents,
                incident_outcomes: field_services.incident_outcomes,
                incident_rng_state: field_services.incident_rng_state,
                next_incident_id: field_services.next_incident_id,
                waste: field_services.waste,
            },
            service_cached: self.saved_service_review(),
            civic_institutions: services.upkeep,
            civic_resident_staff: services.resident_staff,
            economy_domain: self.economy.saved(&self.network),
            firm_accounts: Some(self.economy.saved_accounts()),
            unemployment_duration: None,
            trip_generation,
            crossings,
            transit: TransitProjection {
                network: lines,
                mobility: MobilityProjection {
                    passengers,
                    vehicles,
                    operations,
                    choices,
                },
            },
            transit_fleet: fleet,
            zoning_v2: ParcelZoning {
                parcel_assignments: self.parcel_rules.values().cloned().collect(),
            },
            buildings_v2: self.buildings.standing().iter().cloned().collect(),
            property_market: land,
            real_estate: ledger,
            property_markets: home_market,
            mortgages,
            development_finance: construction,
            planning: permits,
            redevelopment_safeguards: displacements,
        }
    }

    pub(super) fn building_name(&self, cell: usize) -> String {
        format!("building:{}", lot_id(cell, self.world.terrain().grid.width))
    }

    /// What was measured for buildings that are still there, by their names.
    fn by_building<T: Copy, S: From<T>>(&self, values: &HashMap<usize, T>) -> BTreeMap<String, S> {
        let on_lots = self.buildings.on_lots();
        let values = values.iter();
        values
            .filter(|(cell, _)| on_lots.contains_key(cell))
            .map(|(&cell, &value)| (self.building_name(cell), value.into()))
            .collect()
    }

    fn saved_conditions(&self) -> CachedProjection {
        let supplied = self.supply.buildings.iter();
        CachedProjection {
            employment: *self.economy.employment(),
            utilities: CachedUtilities {
                power: self.supply.power,
                water: self.supply.water,
                per_building: supplied
                    .map(|(&cell, &supplied)| (self.building_name(cell), supplied))
                    .collect(),
            },
            garbage: self.conditions.waste,
            demand: self.conditions.demand,
            tax_revenue: self.conditions.revenue,
            economy: self.conditions.settlement,
        }
    }

    fn saved_service_review(&self) -> ServiceCache {
        let quality: BTreeMap<String, Quality> = self.by_building(&self.quality);
        let quality = quality.into_iter().map(|(building_id, quality)| {
            let name = building_id.clone();
            let quality = SavedQuality {
                building_id,
                quality,
            };
            (name, quality)
        });
        ServiceCache {
            demand: ServiceDemand {
                eligible_students: self.schooling.pupils,
                per_building: self.by_building(&self.needs),
            },
            access_by_building: self.by_building(&self.access),
            neighborhood: Neighborhoods {
                per_building: quality.collect(),
                average: self.conditions.service_quality,
            },
            education: self.schooling,
            last_generated_waste: self.generated_waste,
        }
    }

    fn saved_postings(&self) -> Vec<SavedPosting> {
        let postings = self.treasury.postings().iter();
        postings
            .map(|posting| SavedPosting {
                amount: posting.amount,
                reason: posting.reason.clone(),
                balance_after: posting.balance_after,
            })
            .collect()
    }

    fn saved_roads(&self) -> SavedRoads {
        SavedRoads {
            revision: self.roads.revision(),
            cells: self
                .taken(self.roads.cells())
                .map(|(x, y, kind): (_, _, RoadKind)| SavedRoad {
                    x,
                    y,
                    kind: kind.into(),
                })
                .collect(),
        }
    }

    fn saved_zones(&self) -> Cells<SavedZonedCell> {
        let zoned = self.taken(self.zones.cells());
        Cells {
            cells: zoned
                .map(|(x, y, zone)| SavedZonedCell {
                    x,
                    y,
                    zone: zone.kind().into(),
                    is_dense: zone.is_dense(),
                })
                .collect(),
        }
    }

    /// The cells that have something, with their column and row.
    fn taken<T: Copy>(&self, cells: &[Option<T>]) -> impl Iterator<Item = (f64, f64, T)> {
        let width = self.world.terrain().grid.width;
        let cells = cells.iter().enumerate();
        cells.filter_map(move |(cell, &kind)| {
            Some(((cell % width) as f64, (cell / width) as f64, kind?))
        })
    }

    /// Services without calls for buildings that are gone, as the game would drop them
    /// in the next tick. Vehicles that were on their way start over.
    fn services_without_lost_calls(
        &self,
        waiting: &mut BTreeMap<String, Vec<OldApproach>>,
    ) -> SavedFieldServices {
        let mut saved = self.saved_field_services();
        let on_lots = self.buildings.on_lots();
        let names: HashSet<_> = on_lots
            .keys()
            .map(|&cell| self.building_name(cell))
            .collect();
        let lost = saved
            .jobs
            .extract_if(.., |call| !names.contains(&call.target_building_id));
        let lost: HashSet<_> = lost.map(|call| call.id).collect();

        let mut stopped = HashSet::new();
        for vehicle in &mut saved.vehicles {
            let call = vehicle.current_job_id.take_if(|call| lost.contains(call));
            if call.is_none() {
                continue;
            }
            stopped.insert(vehicle.id.clone());
            vehicle.edge_ids.clear();
            vehicle.return_edge_ids.clear();
            vehicle.current_edge_index = 0;
            vehicle.edge_progress_ticks = 0.0;
            vehicle.current_speed = 0.0;
            vehicle.state = SavedDuty::Idle;
            vehicle.accumulated_delay_ticks = 0;
            vehicle.current_node_id = vehicle.home_node_id.clone();
            vehicle.destination_node_id = None;
            vehicle.queued_node_id = None;
            vehicle.service_remaining_ticks = 0;
        }
        for approaches in waiting.values_mut() {
            for approach in &mut *approaches {
                let entries = &mut approach.entries;
                entries.retain(|entry| !stopped.contains(&entry.vehicle_id));
            }
            approaches.retain(|approach| !approach.entries.is_empty());
        }
        waiting.retain(|_, approaches| !approaches.is_empty());

        let is_known = |building: &String| names.contains(building);
        saved.incidents.retain(|emergency| {
            is_known(&emergency.target_building_id) && !lost.contains(&emergency.service_job_id)
        });
        let waste = &mut saved.waste;
        waste.buildings.retain(|it| is_known(&it.building_id));
        let cargo = waste
            .job_cargo
            .extract_if(.., |(call, _)| lost.contains(call));
        let recovered = cargo.fold(0.0, |sum, (_, cargo)| sum + f64::max(0.0, cargo));
        waste.processing_queue += recovered;
        waste
            .job_assignments
            .retain(|(building, call)| is_known(building) && !lost.contains(call));
        saved
    }

    fn saved_world(&self) -> WorldFoundationSnapshot {
        saved_world(&self.world, self.papers.map.clone())
    }
}

pub(super) fn saved_world(world: &World, origin: MapOrigin) -> WorldFoundationSnapshot {
    let MapOrigin {
        mode,
        seed,
        config,
        scenario_id,
        geography,
        legacy,
        last_flood,
    } = origin;
    WorldFoundationSnapshot {
        mode,
        seed,
        config,
        scenario_id,
        terrain: saved_terrain(world.terrain()),
        hydrology: saved_hydrology(world.hydrology(), world.terrain()),
        geography,
        legacy_compatibility: legacy,
        last_flood_result: last_flood,
    }
}

fn saved_terrain(terrain: &Terrain) -> TerrainFieldSnapshot {
    const SOILS: [SoilClass; 8] = [
        SoilClass::Rock,
        SoilClass::Gravel,
        SoilClass::Sand,
        SoilClass::Loam,
        SoilClass::Clay,
        SoilClass::Alluvium,
        SoilClass::Peat,
        SoilClass::FillDisturbed,
    ];
    const PLANTS: [VegetationClass; 5] = [
        VegetationClass::None,
        VegetationClass::Grass,
        VegetationClass::Forest,
        VegetationClass::Scrub,
        VegetationClass::Wetland,
    ];
    const WATERS: [SurfaceWaterClass; 4] = [
        SurfaceWaterClass::None,
        SurfaceWaterClass::Lake,
        SurfaceWaterClass::River,
        SurfaceWaterClass::Coast,
    ];
    let sample = |cell: usize| TerrainPhysicalSample {
        elevation_meters: terrain.elevation[cell],
        slope: terrain.slope[cell],
        aspect_radians: terrain.aspect[cell],
        soil_class: SOILS[usize::from(terrain.soil[cell])],
        soil_depth_meters: terrain.soil_depth[cell],
        bearing_capacity_kpa: terrain.bearing_capacity[cell],
        bedrock_depth_meters: terrain.bedrock_depth[cell],
        groundwater_depth_meters: terrain.groundwater_depth[cell],
        vegetation_class: PLANTS[usize::from(terrain.vegetation[cell])],
        contamination_index: terrain.contamination[cell],
        land_preparation_multiplier: terrain.preparation[cell],
        surface_water: WATERS[usize::from(terrain.surface_water[cell])],
        buildable: terrain.buildable[cell] != 0,
    };
    TerrainFieldSnapshot {
        width: terrain.grid.width as u32,
        height: terrain.grid.height as u32,
        meters_per_cell: terrain.meters_per_cell,
        samples: (0..terrain.grid.len()).map(sample).collect(),
    }
}

/// The names are those that the game gives.
fn saved_hydrology(hydrology: &Hydrology, terrain: &Terrain) -> HydrologySnapshot {
    let channel_name = |cell: usize| format!("channel:{cell:06}");
    let Hydrology {
        receiver,
        accumulation,
        watersheds,
        ..
    } = hydrology;
    let capacities = hydrology.channel_capacity.iter().enumerate();
    let channels = capacities.filter(|(_, capacity)| !capacity.is_nan());
    HydrologySnapshot {
        width: terrain.grid.width as u32,
        height: terrain.grid.height as u32,
        conditioned_elevation_meters: hydrology.conditioned_elevation.clone(),
        // Below zero, water leaves the map.
        receiver: receiver.iter().map(|&to| u32::try_from(to).ok()).collect(),
        watersheds: (0..watersheds.outlet.len())
            .map(|position| WatershedRecord {
                id: watershed_name(position),
                outlet_index: watersheds.outlet[position],
                member_count: watersheds.members[position],
                upstream_area_cells: accumulation[watersheds.outlet[position] as usize] as u32,
                primary_channel_id: usize::try_from(watersheds.primary_channel[position])
                    .ok()
                    .map(channel_name),
            })
            .collect(),
        channels: channels
            .map(|(cell, &capacity)| ChannelSegment {
                id: channel_name(cell),
                from_index: cell as u32,
                to_index: receiver[cell] as u32,
                accumulation: accumulation[cell],
                capacity_volume_m3: capacity,
            })
            .collect(),
        flow_accumulation: accumulation.clone(),
        watershed_ids: hydrology
            .watershed
            .iter()
            .map(|&position| watershed_name(position as usize))
            .collect(),
        flood_susceptibility: hydrology.susceptibility.clone(),
    }
}

pub fn watershed_name(position: usize) -> String {
    format!("watershed:{position:04}")
}

/// How high places are, from 0 for the lowest to 1 for the highest.
fn relative_heights(meters: impl Iterator<Item = f64> + Clone) -> impl Fn(f64) -> f64 {
    let lowest = meters.clone().fold(f64::INFINITY, f64::min);
    let highest = meters.fold(f64::NEG_INFINITY, f64::max);
    let range = f64::max(1e-9, highest - lowest);
    move |meters| to_fixed((meters - lowest) / range, 6)
}

fn legacy_terrain(terrain: &TerrainFieldSnapshot) -> LegacyTerrainSnapshot {
    let meters = terrain.samples.iter().map(|sample| sample.elevation_meters);
    let height = relative_heights(meters);
    let cell = |sample: &TerrainPhysicalSample| {
        let water = sample.surface_water != SurfaceWaterClass::None;
        TerrainCell {
            elevation: height(sample.elevation_meters),
            water,
            buildable: sample.buildable,
            biome: if water {
                Biome::Water
            } else if !sample.buildable && sample.soil_class == SoilClass::Rock {
                Biome::Rock
            } else if sample.vegetation_class == VegetationClass::Forest {
                Biome::Forest
            } else {
                Biome::Grass
            },
        }
    };
    LegacyTerrainSnapshot {
        width: terrain.width,
        height: terrain.height,
        cells: terrain.samples.iter().map(cell).collect(),
    }
}

#[cfg(test)]
mod road_appropriation_save_tests {
    use super::*;
    use serde_json::{Value, json};

    #[test]
    fn road_construction_spend_and_cap_edit_replay_at_the_same_tick() {
        let mut city = City::living().ok().unwrap();
        let terrain = city.world.terrain();
        let cell = (0..terrain.grid.len())
            .find(|&cell| {
                terrain.buildable[cell] != 0
                    && city.roads.cells()[cell].is_none()
                    && !city.is_occupied(cell)
            })
            .unwrap();
        let position = (
            (cell % terrain.grid.width) as f64,
            (cell / terrain.grid.width) as f64,
        );

        assert_eq!(city.set_road_appropriation(Some(0)), Ok(()));
        let initial = city.save_file().unwrap();
        assert!(matches!(
            city.build_road(&[position], crate::roads::RoadKind::Local),
            Err(super::super::BuildRoadRefusal::Road(
                crate::roads::RoadRefusal::AppropriationExceeded { .. }
            ))
        ));
        assert_eq!(city.save_file().unwrap(), initial);
        assert_eq!(city.journal().entries().len(), 1);
        assert_eq!(city.set_road_appropriation(Some(25_000)), Ok(()));
        let cost = city
            .build_road(&[position], crate::roads::RoadKind::Local)
            .unwrap();
        let cap = city.road_appropriation().unwrap();
        assert_eq!(cap.spent_cents, (cost * 100.0).round() as u64);
        assert_eq!(city.journal().entries().len(), 3);
        let mut replay = City::load(city.journal().first_save().unwrap())
            .ok()
            .unwrap();
        for entry in city.journal().entries() {
            assert_eq!(replay.tick, entry.tick);
            assert!(replay.redo(&entry.edit));
        }
        assert_eq!(replay.save_file(), city.save_file());
        let loaded = City::load(&city.save_file().unwrap()).ok().unwrap();
        assert_eq!(loaded.road_appropriation(), Some(cap));
    }

    #[test]
    fn saved_cap_survives_and_invalid_fields_are_rejected() {
        let city = City::living().ok().unwrap();
        let mut save: Value = serde_json::from_slice(&city.save_file().unwrap()).unwrap();
        assert!(save["treasury"].get("roadAppropriation").is_none());
        let cap = json!({"limitCents": 50000, "spentCents": 1200, "period": 0});
        save["treasury"]["roadAppropriation"] = cap.clone();
        let load = |save: &Value| City::load(&serde_json::to_vec(save).unwrap());
        let city = load(&save).ok().unwrap();
        let after: Value = serde_json::from_slice(&city.save_file().unwrap()).unwrap();
        assert_eq!(after["treasury"]["roadAppropriation"], cap);

        for invalid in [
            Value::Null,
            json!({"limitCents": 50000, "spentCents": 50001, "period": 0}),
            json!({"limitCents": 10000000001_u64, "spentCents": 0, "period": 0}),
            json!({"limitCents": 50000, "spentCents": 0, "period": 1_000_000}),
            json!({"limitCents": 1.5, "spentCents": 0, "period": 0}),
        ] {
            save["treasury"]["roadAppropriation"] = invalid;
            assert!(load(&save).is_err());
        }
    }
}
