//! The things that a city can have: those of the game, from `content/stock.json`, and those
//! of its mods.

use std::sync::LazyLock;

use prism_domain::buildings::Use;
use prism_domain::mods::{BuildingFile, FORMAT, ModFile};

use crate::building_types::{Definition, Typology};
use crate::zones::ZoneKind;

/// Mods of a city.
pub const MOST_MODS: usize = 8;
const MOST_BUILDINGS: usize = 32;
const LONGEST_ID: usize = 40;
const LONGEST_NAME: usize = 60;
/// Residents or jobs of a building.
const MOST_PEOPLE: u32 = 1_000;
const MOST_STORIES: u32 = 60;

/// Why a mod cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModError {
    /// The text is not a file of a mod. Says why.
    Unreadable(String),
    /// Made for another version of the game.
    Format(u32),
    TooMany,
    /// The city has a mod with this id already.
    Known(String),
    /// Something in the file cannot be.
    Wrong {
        /// The mod or the building.
        id: String,
        field: &'static str,
        /// What is allowed.
        rule: String,
    },
}

#[derive(Debug, Default)]
pub struct Definitions {
    /// By zone, and then by intensity. Mixed ones come after them, and those of mods last.
    buildings: Vec<&'static Definition>,
    mods: Vec<ModFile>,
}

/// Whether a text is a name of something: small letters, digits and underscores.
fn is_id(text: &str) -> bool {
    let is_allowed = |it: char| it.is_ascii_lowercase() || it.is_ascii_digit() || it == '_';
    !text.is_empty() && text.len() <= LONGEST_ID && text.chars().all(is_allowed)
}

fn is_name(text: &str) -> bool {
    let length = text.chars().count();
    (1..=LONGEST_NAME).contains(&length)
        && text.trim() == text
        && !text.chars().any(char::is_control)
}

impl Definitions {
    /// Those of the game alone.
    pub fn stock() -> &'static Self {
        static STOCK: LazyLock<Definitions> = LazyLock::new(|| {
            let file = serde_json::from_str(include_str!("../content/stock.json"));
            let file: ModFile = file.expect("the game's own file can be read");
            Definitions {
                buildings: keep(&file.buildings),
                mods: Vec::new(),
            }
        });
        &STOCK
    }

    /// Those of the game and of mods, in their order.
    pub(crate) fn load(mods: Vec<ModFile>) -> Result<&'static Self, ModError> {
        let mut all = Self::stock();
        for file in mods {
            all = all.with(file)?;
        }
        Ok(all)
    }

    /// The same with one more mod. They stay in memory like those of the game, as buildings
    /// refer to them, so this is only for when players add a mod or open a city.
    pub(crate) fn with(&self, file: ModFile) -> Result<&'static Self, ModError> {
        self.check(&file)?;
        let mut buildings = self.buildings.clone();
        buildings.extend(keep(&file.buildings));
        let mut mods = self.mods.clone();
        mods.push(file);
        Ok(Box::leak(Box::new(Self { buildings, mods })))
    }

    pub fn buildings(&self) -> &[&'static Definition] {
        &self.buildings
    }

    pub fn building(&self, id: &str) -> Option<&'static Definition> {
        self.buildings.iter().copied().find(|it| it.id == id)
    }

    /// How a kind of building stands, by the name that saves have for that.
    pub(crate) fn typology(&self, id: &str) -> Option<&'static Typology> {
        let mut all = self.buildings.iter().map(|it| it.typology);
        all.find(|it| it.id == id)
    }

    pub fn mods(&self) -> &[ModFile] {
        &self.mods
    }

    fn check(&self, file: &ModFile) -> Result<(), ModError> {
        if file.format != FORMAT {
            return Err(ModError::Format(file.format));
        }
        if self.mods.len() >= MOST_MODS {
            return Err(ModError::TooMany);
        }
        if self.mods.iter().any(|it| it.id == file.id) {
            return Err(ModError::Known(file.id.clone()));
        }
        let wrong = |field, rule: &str| ModError::Wrong {
            id: file.id.clone(),
            field,
            rule: rule.to_owned(),
        };
        if !is_id(&file.id) {
            return Err(wrong("id", IDS));
        }
        for (field, text) in [("name", &file.name), ("version", &file.version)] {
            if !is_name(text) {
                return Err(wrong(field, NAMES));
            }
        }
        if file.buildings.len() > MOST_BUILDINGS {
            return Err(wrong("buildings", "at most 32"));
        }
        for (at, building) in file.buildings.iter().enumerate() {
            let is_twice = file.buildings[..at].iter().any(|it| it.id == building.id);
            if is_twice || self.building(&building.id).is_some() {
                return Err(wrong_in(building, "id", "one that nothing else has"));
            }
            // So that no later version of the game or other mod has the same.
            let own = building.id.strip_prefix(&file.id);
            if own.and_then(|it| it.strip_prefix('_')).is_none() {
                let rule = format!("must start with “{}_”", file.id);
                return Err(wrong_in(building, "id", &rule));
            }
            check_building(building)?;
        }
        Ok(())
    }
}

const IDS: &str = "1 to 40 small letters, digits and underscores";
const NAMES: &str = "1 to 60 letters, without spaces at the ends";

fn keep(files: &[BuildingFile]) -> Vec<&'static Definition> {
    let kinds = files.iter().map(Definition::of_file);
    kinds.map(|it| &*Box::leak(Box::new(it))).collect()
}

fn wrong_in(building: &BuildingFile, field: &'static str, rule: &str) -> ModError {
    ModError::Wrong {
        id: building.id.clone(),
        field,
        rule: rule.to_owned(),
    }
}

fn check_building(it: &BuildingFile) -> Result<(), ModError> {
    let wrong = |field, rule: &str| Err(wrong_in(it, field, rule));
    if !is_id(&it.id) {
        return wrong("id", IDS);
    }
    if !is_name(&it.name) {
        return wrong("name", NAMES);
    }
    let zone = ZoneKind::from(it.zone);
    let homes_are_possible = match zone {
        ZoneKind::Residential => it.resident_capacity > 0,
        ZoneKind::Commercial => true,
        ZoneKind::Industrial => it.resident_capacity == 0,
    };
    if !homes_are_possible || it.resident_capacity > MOST_PEOPLE {
        let rule = "1 to 1000 in a residential zone, 0 in an industrial one";
        return wrong("residentCapacity", rule);
    }
    if (it.job_capacity == 0) != (zone == ZoneKind::Residential) || it.job_capacity > MOST_PEOPLE {
        return wrong(
            "jobCapacity",
            "0 in a residential zone, 1 to 1000 elsewhere",
        );
    }
    let is_mixed = it.resident_capacity > 0 && it.job_capacity > 0;
    let is_allowed = |kind: Use| match (zone, kind) {
        (ZoneKind::Residential, _) => kind == Use::Residential,
        (ZoneKind::Commercial, Use::Residential) => is_mixed,
        (ZoneKind::Commercial, _) => {
            matches!(kind, Use::Retail | Use::Office | Use::Hospitality)
        }
        (ZoneKind::Industrial, _) => {
            matches!(
                kind,
                Use::LightIndustrial | Use::HeavyIndustrial | Use::Logistics
            )
        }
    };
    let has_twice = |at: usize| it.uses[..at].iter().any(|one| one.kind == it.uses[at].kind);
    let shares: f64 = it.uses.iter().map(|one| one.share).sum();
    let are_uses_right = (0..it.uses.len()).all(|at| {
        let one = it.uses[at];
        is_allowed(one.kind) && one.share > 0.0 && !has_twice(at)
    });
    let has_homes = it.uses.iter().any(|one| one.kind == Use::Residential);
    // Not a number is wrong, too.
    let is_whole = (shares - 1.0).abs() < 1e-6;
    if !are_uses_right || !is_whole || has_homes != (it.resident_capacity > 0) {
        return wrong(
            "uses",
            "each use of the zone once, with shares that add up to 1",
        );
    }
    if is_mixed && it.uses.len() < 2 {
        return wrong("uses", "homes and something else");
    }
    let stories = it.stories;
    if stories.least < 1
        || stories.least > stories.usual
        || stories.usual > stories.most
        || stories.most > MOST_STORIES
    {
        return wrong(
            "stories",
            "least, usual and most from 1 to 60, in that order",
        );
    }
    if !(1..=2_000).contains(&it.construction_ticks) {
        return wrong("constructionTicks", "1 to 2000");
    }
    let numbers = [
        (
            "baseConstructionCost",
            it.base_construction_cost,
            1_000.0,
            1e8,
        ),
        ("softCostRatio", it.soft_cost_ratio, 0.0, 1.0),
        ("complexityFactor", it.complexity_factor, 0.5, 3.0),
        ("baseRent", it.base_rent, 0.0, 1e5),
        (
            "operatingExpenseRatio",
            it.operating_expense_ratio,
            0.0,
            0.9,
        ),
        ("baseVacancy", it.base_vacancy, 0.0, 0.9),
        ("baseCapRate", it.base_cap_rate, 0.01, 0.5),
        ("riskWeight", it.risk_weight, 0.0, 1.0),
        ("taxBase", it.tax_base, 0.0, 1e6),
        ("powerDemand", it.power_demand, 0.0, 1e4),
        ("waterDemand", it.water_demand, 0.0, 1e4),
        ("garbageGeneration", it.garbage_generation, 0.0, 1e4),
        ("minimumAccess", it.minimum_access, 0.0, 1.0),
        ("minimumUtilityRatio", it.minimum_utility_ratio, 0.0, 1.0),
        (
            "minimumServiceQuality",
            it.minimum_service_quality,
            0.0,
            1.0,
        ),
        ("efficiencyRatio", it.efficiency_ratio, 0.3, 1.0),
        ("conversionSuitability", it.conversion_suitability, 0.0, 1.0),
    ];
    for (field, number, least, most) in numbers {
        if !(least..=most).contains(&number) {
            return wrong(field, &format!("{least} to {most}"));
        }
    }
    Ok(())
}

/// Reads the file of a mod. What is in it is checked when a city gets it.
pub fn read(bytes: &[u8]) -> Result<ModFile, ModError> {
    serde_json::from_slice(bytes).map_err(|it| ModError::Unreadable(it.to_string()))
}
