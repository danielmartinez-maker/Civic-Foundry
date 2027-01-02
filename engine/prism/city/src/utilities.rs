//! Power stations, water plants and landfills. `power`, `water` and `sewage` calculate what
//! they supply.

use crate::Invalid;
use std::collections::{BTreeMap, BTreeSet};

use prism_domain::compat::city_save::{SavedLevel, SavedUtilities, SavedUtility, SavedUtilityKind};
use prism_domain::js_math::MAX_SAFE_INTEGER;
use prism_world::drainage::Grid;

use crate::batteries;
use crate::breakdowns::Health;
use crate::building_types::Definition;
use crate::economy::names::Place;
use crate::numbers::{Numbers, UtilityNumbers};
use crate::renewables::Source;
use crate::services::ServiceType;
use crate::zones::ZoneKind;

/// Of one power station, in units of `Definition::power_demand`.
pub const POWER_CAPACITY: f64 = 180.0;
/// Of one water plant in a pass, for both supply and treatment.
pub const WATER_CAPACITY: u64 = 150;
pub const WATER_STORAGE: u64 = 150;
pub const SEWAGE_QUEUE: u64 = 150;

/// Codes are shared with `scripts/prism/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[repr(u8)]
pub enum UtilityKind {
    Power = 1,
    Water = 2,
    Landfill = 3,
}

impl UtilityKind {
    pub fn from_code(code: u32) -> Option<Self> {
        match code {
            1 => Some(Self::Power),
            2 => Some(Self::Water),
            3 => Some(Self::Landfill),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Power => "power",
            Self::Water => "water",
            Self::Landfill => "landfill",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Power => "power station",
            Self::Water => "water plant",
            Self::Landfill => "landfill",
        }
    }

    /// Whether it wears down and breaks down.
    pub fn can_break(self) -> bool {
        self != Self::Landfill
    }

    fn numbers(self) -> &'static UtilityNumbers {
        &Numbers::get().utilities[self as usize - 1]
    }

    pub fn construction_cost(self) -> f64 {
        self.numbers().construction_cost
    }

    pub fn operating_cost(self) -> f64 {
        self.numbers().operating_cost
    }
}

impl From<SavedUtilityKind> for UtilityKind {
    fn from(saved: SavedUtilityKind) -> Self {
        match saved {
            SavedUtilityKind::Power => Self::Power,
            SavedUtilityKind::Water => Self::Water,
            SavedUtilityKind::Landfill => Self::Landfill,
        }
    }
}

impl From<UtilityKind> for SavedUtilityKind {
    fn from(kind: UtilityKind) -> Self {
        match kind {
            UtilityKind::Power => Self::Power,
            UtilityKind::Water => Self::Water,
            UtilityKind::Landfill => Self::Landfill,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Utility {
    pub id: String,
    pub kind: UtilityKind,
    pub cell: usize,
    /// Of power stations.
    pub source: Source,
    /// What the battery of a wind park or solar park has stored. `None` without one.
    pub battery: Option<f64>,
    /// Whether a power station keeps its spare power from other groups of roads.
    pub is_isolated: bool,
    /// Whether the physical first power feeder is manually isolated.
    pub is_primary_isolated: bool,
    /// Only water plants use the levels.
    pub stored_water: u64,
    pub queued_sewage: u64,
    /// Of power stations and water plants.
    pub health: Health,
}

impl Utility {
    fn new(id: String, kind: UtilityKind, cell: usize) -> Self {
        Self {
            id,
            kind,
            cell,
            source: Source::Gas,
            battery: None,
            is_isolated: false,
            is_primary_isolated: false,
            stored_water: WATER_STORAGE,
            queued_sewage: 0,
            health: Health::default(),
        }
    }

    pub fn operating_cost(&self) -> f64 {
        match self.kind {
            UtilityKind::Power if self.battery.is_some() => {
                self.source.operating_cost() + batteries::OPERATING_COST
            }
            UtilityKind::Power => self.source.operating_cost(),
            kind @ UtilityKind::Water | kind @ UtilityKind::Landfill => kind.operating_cost(),
        }
    }

    /// The number in a name the game gave.
    pub fn number(&self) -> Option<u64> {
        number_in(&self.id)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Utilities {
    /// In the order they were built.
    list: Vec<Utility>,
    /// For the name of the next one.
    next_number: u64,
}

impl Utilities {
    /// `tick` is when they were saved.
    pub fn load(saved: SavedUtilities, grid: &Grid, tick: u64) -> Result<Self, Invalid> {
        let next_number = saved.next_id;
        if next_number < 1 || next_number > MAX_SAFE_INTEGER as u64 {
            return Err(Invalid("utilities"));
        }
        let mut ids = BTreeSet::new();
        let mut list = Vec::with_capacity(saved.facilities.len());
        for facility in saved.facilities {
            let SavedUtility {
                id,
                kind,
                x,
                y,
                source,
                battery,
            } = facility;
            let cell = grid.cell_at(x, y).ok_or(Invalid("utilities"))?;
            let is_reused = is_numbered(&id) && number_in(&id).is_none_or(|own| own >= next_number);
            if is_reused || !ids.insert(id.clone()) {
                return Err(Invalid("utilities"));
            }
            // Only one way to write each city.
            let is_plain = source.is_none_or(|it| Source::from(it) == Source::Gas);
            if source.is_some() && (is_plain || kind != SavedUtilityKind::Power) {
                return Err(Invalid("utilities"));
            }
            let source = source.map_or(Source::Gas, Source::from);
            let is_possible = |stored| source.is_clean() && batteries::is_possible(stored);
            if !battery.is_none_or(is_possible) {
                return Err(Invalid("utilities"));
            }
            list.push(Utility {
                source,
                battery,
                ..Utility::new(id, kind.into(), cell)
            });
        }

        let mut utilities = Self { list, next_number };
        let isolated: BTreeSet<_> = saved.isolated_plants.iter().collect();
        let mut found = 0;
        for plant in utilities.of_kind_mut(UtilityKind::Power) {
            plant.is_isolated = isolated.contains(&plant.id);
            found += usize::from(plant.is_isolated);
        }
        if found != saved.isolated_plants.len() {
            return Err(Invalid("utilities"));
        }
        utilities.load_levels(saved.stored_water, WATER_STORAGE, |plant| {
            &mut plant.stored_water
        })?;
        utilities.load_levels(saved.queued_sewage, SEWAGE_QUEUE, |plant| {
            &mut plant.queued_sewage
        })?;
        let count = saved.condition.len();
        let mut worn: BTreeMap<_, _> = saved
            .condition
            .iter()
            .map(|it| (it.facility_id.as_str(), it))
            .collect();
        if worn.len() != count {
            return Err(Invalid("utilities"));
        }
        for utility in utilities.breakable_mut() {
            if let Some(saved) = worn.remove(utility.id.as_str()) {
                utility.health = Health::load(saved, tick)?;
            }
        }
        if !worn.is_empty() {
            return Err(Invalid("utilities"));
        }
        Ok(utilities)
    }

    /// Validate and hydrate the optional format-2 primary switch list.
    pub(crate) fn load_primary_isolations(&mut self, names: Vec<String>) -> Result<(), Invalid> {
        let requested: BTreeSet<_> = names.iter().collect();
        let mut found = 0;
        for plant in self.of_kind_mut(UtilityKind::Power) {
            plant.is_primary_isolated = requested.contains(&plant.id);
            found += usize::from(plant.is_primary_isolated);
        }
        if found != names.len() {
            return Err(Invalid("utilities"));
        }
        Ok(())
    }

    /// Stable power station IDs from the same owner; absent when none are isolated.
    pub(crate) fn saved_primary_isolations(&self) -> Option<Vec<String>> {
        let names: Vec<_> = self
            .of_kind(UtilityKind::Power)
            .into_iter()
            .filter(|plant| plant.is_primary_isolated)
            .map(|plant| plant.id.clone())
            .collect();
        (!names.is_empty()).then_some(names)
    }

    /// Every water plant must have one. Saves from before a level existed have
    /// none at all.
    fn load_levels(
        &mut self,
        saved: Option<Vec<SavedLevel>>,
        most: u64,
        field: fn(&mut Utility) -> &mut u64,
    ) -> Result<(), Invalid> {
        let Some(saved) = saved else { return Ok(()) };
        let count = saved.len();
        let mut levels: BTreeMap<_, _> = saved
            .into_iter()
            .map(|level| (level.facility_id, level.units))
            .collect();
        if levels.len() != count {
            return Err(Invalid("utilities"));
        }
        for plant in self.of_kind_mut(UtilityKind::Water) {
            let units = levels.remove(&plant.id).ok_or(Invalid("utilities"))?;
            if units > most {
                return Err(Invalid("utilities"));
            }
            *field(plant) = units;
        }
        if levels.is_empty() {
            Ok(())
        } else {
            Err(Invalid("utilities"))
        }
    }

    /// The parts of a save that come from here.
    pub fn saved(&self, grid: &Grid) -> SavedUtilities {
        let levels = |field: fn(&Utility) -> u64| {
            let plants = self.of_kind(UtilityKind::Water).into_iter();
            Some(
                plants
                    .map(|plant| SavedLevel {
                        facility_id: plant.id.clone(),
                        units: field(plant),
                    })
                    .collect(),
            )
        };
        SavedUtilities {
            facilities: self
                .list
                .iter()
                .map(|utility| SavedUtility {
                    id: utility.id.clone(),
                    kind: utility.kind.into(),
                    x: (utility.cell % grid.width) as f64,
                    y: (utility.cell / grid.width) as f64,
                    source: utility.source.is_clean().then(|| utility.source.into()),
                    battery: utility.battery,
                })
                .collect(),
            next_id: self.next_number,
            isolated_plants: self
                .of_kind(UtilityKind::Power)
                .into_iter()
                .filter(|plant| plant.is_isolated)
                .map(|plant| plant.id.clone())
                .collect(),
            stored_water: levels(|plant| plant.stored_water),
            queued_sewage: levels(|plant| plant.queued_sewage),
            condition: {
                let mut all: Vec<_> = self.list.iter().collect();
                all.sort_by(|a, b| a.id.cmp(&b.id));
                let all = all.into_iter();
                all.filter_map(|it| it.health.saved(&it.id)).collect()
            },
        }
    }

    pub fn operating_cost(&self) -> f64 {
        let costs = self.list.iter().map(Utility::operating_cost);
        costs.fold(0.0, |sum, cost| sum + cost)
    }

    pub fn list(&self) -> &[Utility] {
        &self.list
    }

    pub fn is_at(&self, cell: usize) -> bool {
        self.list.iter().any(|utility| utility.cell == cell)
    }

    pub fn has_names_left(&self) -> bool {
        self.next_number < MAX_SAFE_INTEGER as u64
    }

    /// The caller has checked that it can stand there and has paid for it.
    pub fn add(&mut self, kind: UtilityKind, cell: usize) {
        let id = format!("utility:{}", self.next_number);
        self.next_number += 1;
        self.list.push(Utility::new(id, kind, cell));
    }

    /// Power stations and water plants, in the order they were built.
    pub fn breakable_mut(&mut self) -> impl Iterator<Item = &mut Utility> {
        self.list.iter_mut().filter(|it| it.kind.can_break())
    }

    pub fn breakable_at(&mut self, cell: usize) -> Option<&mut Utility> {
        self.breakable_mut().find(|it| it.cell == cell)
    }

    pub fn power_station_at(&mut self, cell: usize) -> Option<&mut Utility> {
        self.list
            .iter_mut()
            .find(|utility| utility.kind == UtilityKind::Power && utility.cell == cell)
    }

    /// In order of their names.
    pub fn of_kind(&self, kind: UtilityKind) -> Vec<&Utility> {
        let mut found: Vec<_> = self.list.iter().filter(|u| u.kind == kind).collect();
        found.sort_by(|a, b| a.id.cmp(&b.id));
        found
    }

    /// In order of their names.
    pub fn of_kind_mut(&mut self, kind: UtilityKind) -> Vec<&mut Utility> {
        let mut found: Vec<_> = self.list.iter_mut().filter(|u| u.kind == kind).collect();
        found.sort_by(|a, b| a.id.cmp(&b.id));
        found
    }
}

/// Whether a name looks like `utility:12`.
fn is_numbered(id: &str) -> bool {
    id.strip_prefix("utility:").is_some_and(|digits| {
        !digits.is_empty()
            && !digits.starts_with('0')
            && digits.bytes().all(|digit| digit.is_ascii_digit())
    })
}

fn number_in(id: &str) -> Option<u64> {
    is_numbered(id)
        .then(|| id["utility:".len()..].parse().ok())
        .flatten()
}

/// A building in use, and what it needs in a pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Consumer {
    pub cell: usize,
    pub user: User,
    /// With cooling, and without heating.
    pub power_demand: f64,
    /// In units of power that heaters need for it.
    pub heat_demand: f64,
    /// Less if everyone has to save water.
    pub water_demand: u64,
}

/// What uses power and water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum User {
    Building(&'static Definition),
    Service(&'static ServiceType),
}

impl User {
    /// How many kinds of users there are, by how long they keep power when it is short.
    pub const RANKS: usize = 4;

    /// What it needs whatever the weather.
    pub fn power_demand(self) -> f64 {
        match self {
            Self::Service(service) => service.power_demand,
            Self::Building(definition) => definition.power_demand,
        }
    }

    /// Services come before homes, homes before shops, and shops before factories. Homes above
    /// shops are homes.
    pub fn rank(self) -> usize {
        match self {
            Self::Service(_) => 0,
            Self::Building(definition) if definition.has_homes() => 1,
            Self::Building(definition) => match definition.zone {
                ZoneKind::Residential => 1,
                ZoneKind::Commercial => 2,
                ZoneKind::Industrial => 3,
            },
        }
    }
}

/// Puts row-by-row consumers in the order of the buildings' names.
pub fn by_name(consumers: &[Consumer], map_width: usize) -> Vec<Consumer> {
    let mut sorted = consumers.to_vec();
    sorted.sort_by_key(|consumer| Place::of(consumer.cell, map_width));
    sorted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_names_the_game_gave_have_numbers() {
        assert_eq!(number_in("utility:12"), Some(12));
        for id in ["utility:", "utility:012", "utility:1a", "plant:1", "12"] {
            assert_eq!(number_in(id), None, "{id}");
        }
        let too_large = "utility:99999999999999999999999";
        assert!(is_numbered(too_large) && number_in(too_large).is_none());
    }
}
