//! Waste that waits at buildings and is on its way. `waste_sites` has what is at landfills
//! and recycling centers.

use std::collections::{BTreeSet, HashMap, HashSet};

use prism_domain::cadastre::id_order::id_key;
use prism_domain::compat::city_save::{SavedBuildingWaste, SavedCallStatus, SavedCollection};

use crate::calls::{Call, CallKind, Calls};
use crate::ecs::Lookup;
use crate::field_services::{InvalidFieldServices, Places};
use crate::records::Name;
use crate::service_demand::Site;
use crate::services::{Department, Services};

/// Trucks come for this much.
const WORTH_A_PICKUP: f64 = 6.0;
const TRUCK_LOAD: f64 = 20.0;
/// Without a pickup for this long, one has been missed.
const LONGEST_WAIT: u64 = 100;
/// It is most urgent to collect this much.
const URGENT: f64 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct BuildingWaste {
    amount: f64,
    /// Added at a time.
    rate: f64,
    last_pickup: u64,
    missed: u64,
    /// Rises with every building. Sums are taken in this order, which can change
    /// their last digit.
    number: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Collection {
    /// By cell.
    buildings: Lookup<usize, BuildingWaste>,
    next_number: u64,
    /// The calls for buildings, by cell.
    calls: Lookup<usize, Name<Call>>,
    /// What trucks carry, by call.
    cargo: HashMap<Name<Call>, f64>,
    /// Waste that belongs to no facility.
    queue: f64,
    /// Counts since the city began.
    processed: f64,
}

impl Collection {
    pub(crate) fn load(
        saved: SavedCollection,
        places: &Places,
    ) -> Result<Self, InvalidFieldServices> {
        let building = |name: &str| places.building(name).ok_or(InvalidFieldServices);
        let is_amount = |amount: f64| amount.is_finite() && amount >= 0.0;
        if !is_amount(saved.processing_queue) || !is_amount(saved.processed_total) {
            return Err(InvalidFieldServices);
        }
        let mut collection = Self {
            buildings: Lookup::default(),
            next_number: 0,
            calls: Lookup::default(),
            cargo: HashMap::new(),
            queue: saved.processing_queue,
            processed: saved.processed_total,
        };
        for waste in saved.buildings {
            let state = BuildingWaste {
                amount: waste.current_collectible_waste,
                rate: waste.waste_generation_rate,
                last_pickup: waste.last_collection_tick,
                missed: waste.missed_collection_count,
                number: 0,
            };
            let cell = building(&waste.building_id)?;
            if !is_amount(state.amount) || collection.buildings.contains_key(&cell) {
                return Err(InvalidFieldServices);
            }
            collection.add(cell, state);
        }
        for (call, amount) in saved.job_cargo {
            if collection.cargo.insert(Name::new(&call), amount).is_some() {
                return Err(InvalidFieldServices);
            }
        }
        for (name, call) in saved.job_assignments {
            if collection
                .calls
                .insert(building(&name)?, Name::new(&call))
                .is_some()
            {
                return Err(InvalidFieldServices);
            }
        }
        Ok(collection)
    }

    pub(crate) fn saved(&self, places: &Places) -> SavedCollection {
        let buildings = self.buildings.iter().map(|(&cell, waste)| {
            let saved = SavedBuildingWaste {
                building_id: places.building_name(cell),
                current_collectible_waste: waste.amount,
                waste_generation_rate: waste.rate,
                last_collection_tick: waste.last_pickup,
                missed_collection_count: waste.missed,
            };
            (saved.building_id.clone(), saved)
        });
        let cargo = self.cargo.iter().map(|(call, &load)| (call.text(), load));
        let calls = self.calls.iter();
        let calls = calls.map(|(&cell, call)| (places.building_name(cell), call.text()));
        SavedCollection {
            buildings: by_name(buildings).into_iter().map(|(_, b)| b).collect(),
            processing_queue: self.queue,
            processed_total: self.processed,
            job_cargo: by_name(cargo),
            job_assignments: by_name(calls),
        }
    }

    /// The names of all calls it knows of.
    pub(crate) fn known_calls(&self) -> impl Iterator<Item = &Name<Call>> {
        self.calls.values().chain(self.cargo.keys())
    }

    pub(crate) fn buildings(&self) -> impl Iterator<Item = usize> {
        self.buildings.keys().chain(self.calls.keys()).copied()
    }

    fn add(&mut self, cell: usize, waste: BuildingWaste) {
        let number = self.next_number;
        self.next_number += 1;
        self.buildings
            .insert(cell, BuildingWaste { number, ..waste });
    }

    /// Takes in new buildings and forgets those that are not in use any more.
    pub(crate) fn sync(&mut self, sites: &[Site], tick: u64) {
        for site in sites {
            let rate = site.definition.garbage_generation;
            if let Some(waste) = self.buildings.get_mut(&site.cell) {
                waste.rate = rate;
            } else {
                let waste = BuildingWaste {
                    amount: 0.0,
                    rate,
                    last_pickup: tick,
                    missed: 0,
                    number: 0,
                };
                self.add(site.cell, waste);
            }
        }
        if self.buildings.count() > sites.len() {
            let used: BTreeSet<_> = sites.iter().map(|site| site.cell).collect();
            self.buildings.retain(|cell, _| used.contains(cell));
            self.calls.retain(|cell, _| used.contains(cell));
        }
    }

    /// Adds waste at all sites, which `sync` has seen, and returns how much.
    pub(crate) fn generate(&mut self, sites: &[Site], tick: u64) -> f64 {
        let mut generated = 0.0;
        for site in sites {
            let Some(waste) = self.buildings.get_mut(&site.cell) else {
                continue;
            };
            waste.amount += waste.rate;
            generated += waste.rate;
            let is_late = tick.saturating_sub(waste.last_pickup) >= LONGEST_WAIT;
            if waste.amount >= WORTH_A_PICKUP && is_late && !self.calls.contains_key(&site.cell) {
                waste.missed += 1;
            }
        }
        generated
    }

    /// Calls trucks to the sites that are worth it.
    pub(crate) fn call_trucks(&mut self, sites: &[Site], calls: &mut Calls, tick: u64) {
        for site in sites {
            let amount = self.at(site.cell);
            if amount < WORTH_A_PICKUP || self.calls.contains_key(&site.cell) {
                continue;
            }
            let severity = (amount / URGENT).clamp(0.1, 1.0);
            let call = calls.add(CallKind::Garbage, site.cell, tick, severity, None);
            self.calls.insert(site.cell, call);
        }
    }

    /// Loads and unloads trucks, then lets facilities work through their waste.
    pub(crate) fn advance(&mut self, calls: &Calls, services: &mut Services, tick: u64) {
        // Most calls still wait, and to put their names in order takes long.
        let needs_work = |call: &Call| {
            let has_news = matches!(
                call.status,
                SavedCallStatus::Completed | SavedCallStatus::Servicing | SavedCallStatus::Failed
            );
            call.kind == CallKind::Garbage && has_news
        };
        let news = calls.unordered().filter(|call| needs_work(call));
        let news: HashSet<_> = news.map(|call| Name::new(&call.name)).collect();
        let known = self.known_calls().filter(|_| !news.is_empty());
        let known: BTreeSet<_> = known.filter(|name| news.contains(name)).cloned().collect();
        for name in known {
            let Some(call) = calls.named(&name) else {
                continue;
            };
            if call.kind != CallKind::Garbage {
                continue;
            }
            if call.status == SavedCallStatus::Completed
                && let Some(load) = self.cargo.remove(&name)
            {
                let facility = call.response.facility;
                if !facility.is_some_and(|at| services.deliver_waste(at, load)) {
                    self.queue += load;
                }
                self.calls.remove(&call.building);
            }
            let Some(waste) = self.buildings.get_mut(&call.building) else {
                continue;
            };
            if call.status == SavedCallStatus::Servicing && !self.cargo.contains_key(&name) {
                let load = f64::min(TRUCK_LOAD, waste.amount);
                waste.amount -= load;
                waste.last_pickup = tick;
                waste.missed = 0;
                self.cargo.insert(name, load);
            }
            if call.status == SavedCallStatus::Failed {
                self.calls.remove(&call.building);
            }
        }
        self.processed += services.process_waste();
        self.process_queue(services);
    }

    fn process_queue(&mut self, services: &Services) {
        if self.queue <= 0.0 {
            return;
        }
        let facilities = services.of(Department::Garbage).into_iter();
        let capacity = facilities.fold(0.0, |sum, at| {
            let service = &services.list()[at];
            let efficiency = service.definition.processing_efficiency;
            sum + service.operation().effective_capacity * efficiency
        });
        let processed = f64::min(self.queue, capacity);
        self.queue -= processed;
        self.processed += processed;
    }

    /// Forgets a building. What trucks carry from it belongs to nobody now.
    pub(crate) fn forget_building(&mut self, building: usize, calls: &[String]) {
        self.buildings.remove(&building);
        let calls: Vec<_> = calls.iter().map(|call| Name::new(call)).collect();
        for call in &calls {
            if let Some(load) = self.cargo.remove(call) {
                self.queue += load;
            }
        }
        self.calls
            .retain(|&cell, call| cell != building && !calls.contains(call));
    }

    /// What waits at a building.
    pub fn at(&self, cell: usize) -> f64 {
        self.buildings.get(&cell).map_or(0.0, |waste| waste.amount)
    }

    /// What waits at all buildings and facilities, or belongs to nobody.
    pub fn backlog(&self, services: &Services) -> f64 {
        let mut buildings: Vec<_> = self.buildings.values().collect();
        buildings.sort_unstable_by_key(|waste| waste.number);
        let waiting = buildings.iter().fold(0.0, |sum, waste| sum + waste.amount);
        waiting + self.queue + services.waste().queued()
    }

    /// Counts since the city began.
    pub fn processed(&self) -> f64 {
        self.processed
    }
}

fn by_name<T>(entries: impl Iterator<Item = (String, T)>) -> Vec<(String, T)> {
    let mut entries: Vec<_> = entries.collect();
    entries.sort_by_cached_key(|(name, _)| id_key(name));
    entries
}
