//! The things that a city can have: those of the game, from `content/stock.json`, and those
//! of its mods.

use std::sync::LazyLock;

use prism_domain::buildings::Use;
use prism_domain::economy::{Commodity, FirmKind};
use prism_domain::mods::{
    BuildingFile, FORMAT, FlowFile, GoodFile, ModFile, PolicyFile, StockFile, TradeFile,
};

use crate::areas;
use crate::building_types::{Definition, Typology};
use crate::economy::firms::Trade;
use crate::economy::sectors::Profile;
use crate::economy::stocks::{COMMODITIES, GOODS, Good, Goods};
use crate::zones::ZoneKind;

/// A mod for players who want to make one.
pub const EXAMPLE: &str = include_str!("../content/example-mod.json");

/// Mods of a city.
pub const MOST_MODS: usize = 8;
const MOST_BUILDINGS: usize = 32;
const MOST_TRADES: usize = 16;
const MOST_POLICIES: usize = 16;
const LONGEST_ABOUT: usize = 200;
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
        /// The mod or the thing in it.
        id: String,
        field: &'static str,
        /// What is allowed.
        rule: String,
    },
}

#[derive(Debug, Default, PartialEq)]
pub struct Definitions {
    /// By zone, and then by intensity. Mixed ones come after them, and those of mods last.
    buildings: Vec<&'static Definition>,
    goods: Goods,
    /// The first of each kind is the game's own.
    trades: Vec<&'static Trade>,
    /// Mods cannot add any. Empty in cities with mods, which use those of the game.
    sectors: Vec<Profile>,
    policies: Vec<PolicyFile>,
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
            let file: StockFile = file.expect("the game's own file can be read");
            let mut goods = Goods::default();
            for (commodity, it) in COMMODITIES.into_iter().zip(&file.goods) {
                goods.0[commodity as usize] = Some(good(it));
            }
            let trades = file.trades.iter().map(|it| trade(it, goods, false));
            Definitions {
                buildings: keep(&file.buildings),
                goods,
                trades: trades
                    .collect::<Option<_>>()
                    .expect("the game's trades use its goods"),
                sectors: file.sectors.iter().map(Profile::of_file).collect(),
                policies: file.policies,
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
        let mut goods = self.goods;
        let mut free = Commodity::ALL.into_iter().skip(goods.list().count());
        for it in &file.goods {
            let commodity = free.next().ok_or_else(|| no_room_for_goods(&file.id))?;
            goods.0[commodity as usize] = Some(good(it));
        }
        let mut trades = self.trades.clone();
        for it in &file.trades {
            let rule = "goods of the game, of this mod or of mods that the city has";
            let trade = trade(it, goods, true);
            trades.push(trade.ok_or_else(|| wrong_in(&it.id, "goods", rule))?);
        }
        let mut buildings = self.buildings.clone();
        buildings.extend(keep(&file.buildings));
        let mut policies = self.policies.clone();
        policies.extend_from_slice(&file.policies);
        let mut mods = self.mods.clone();
        mods.push(file);
        Ok(Box::leak(Box::new(Self {
            buildings,
            goods,
            trades,
            sectors: Vec::new(),
            policies,
            mods,
        })))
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

    pub fn goods(&self) -> &Goods {
        &self.goods
    }

    pub fn trades(&self) -> &[&'static Trade] {
        &self.trades
    }

    pub(crate) fn trade(&self, id: &str) -> Option<&'static Trade> {
        self.trades.iter().copied().find(|it| it.id == id)
    }

    pub(crate) fn sectors(&self) -> &[Profile] {
        &self.sectors
    }

    /// Sets of rules for policy areas.
    pub fn policies(&self) -> &[PolicyFile] {
        &self.policies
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
        if file.trades.len() > MOST_TRADES {
            return Err(wrong("trades", "at most 16"));
        }
        if file.policies.len() > MOST_POLICIES {
            return Err(wrong("policies", "at most 16"));
        }
        if self.goods.list().count() + file.goods.len() > GOODS {
            return Err(no_room_for_goods(&file.id));
        }
        let buildings: Vec<_> = file.buildings.iter().map(|it| &*it.id).collect();
        let goods: Vec<_> = file.goods.iter().map(|it| &*it.id).collect();
        let trades: Vec<_> = file.trades.iter().map(|it| &*it.id).collect();
        let policies: Vec<_> = file.policies.iter().map(|it| &*it.id).collect();
        self.check_ids(file, &buildings, |id| self.building(id).is_some())?;
        self.check_ids(file, &goods, |id| self.goods.find(id).is_some())?;
        self.check_ids(file, &trades, |id| self.trade(id).is_some())?;
        self.check_ids(file, &policies, |id| {
            self.policies.iter().any(|it| it.id == id)
        })?;
        file.buildings.iter().try_for_each(check_building)?;
        file.goods.iter().try_for_each(check_good)?;
        file.trades.iter().try_for_each(check_trade)?;
        file.policies.iter().try_for_each(check_policy)
    }

    /// Things of one kind in a mod have names of their own.
    fn check_ids(
        &self,
        file: &ModFile,
        ids: &[&str],
        is_known: impl Fn(&str) -> bool,
    ) -> Result<(), ModError> {
        for (at, id) in ids.iter().enumerate() {
            if ids[..at].contains(id) || is_known(id) {
                return Err(wrong_in(id, "id", "one that nothing else has"));
            }
            // So that no later version of the game or other mod has the same.
            let own = id.strip_prefix(&*file.id);
            if own.and_then(|it| it.strip_prefix('_')).is_none() {
                let rule = format!("must start with “{}_”", file.id);
                return Err(wrong_in(id, "id", &rule));
            }
            if !is_id(id) {
                return Err(wrong_in(id, "id", IDS));
            }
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

fn good(file: &GoodFile) -> Good {
    Good {
        id: file.id.clone().leak(),
        name: file.name.clone().leak(),
        price: file.price,
    }
}

fn trade(file: &TradeFile, goods: Goods, is_extra: bool) -> Option<&'static Trade> {
    Some(Box::leak(Box::new(Trade::of_file(file, goods, is_extra)?)))
}

fn no_room_for_goods(id: &str) -> ModError {
    wrong_in(id, "goods", "at most 4 in all mods of a city")
}

fn wrong_in(id: &str, field: &'static str, rule: &str) -> ModError {
    ModError::Wrong {
        id: id.to_owned(),
        field,
        rule: rule.to_owned(),
    }
}

fn check_building(it: &BuildingFile) -> Result<(), ModError> {
    let wrong = |field, rule: &str| Err(wrong_in(&it.id, field, rule));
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

fn check_good(it: &GoodFile) -> Result<(), ModError> {
    if !is_name(&it.name) {
        return Err(wrong_in(&it.id, "name", NAMES));
    }
    if !(1.0..=1_000.0).contains(&it.price) {
        return Err(wrong_in(&it.id, "price", "1 to 1000"));
    }
    Ok(())
}

fn check_trade(it: &TradeFile) -> Result<(), ModError> {
    let wrong = |field, rule: &str| Err(wrong_in(&it.id, field, rule));
    if !is_name(&it.name) {
        return wrong("name", NAMES);
    }
    if !(1..=200).contains(&it.jobs) {
        return wrong("jobs", "1 to 200");
    }
    if !(0.1..=5.0).contains(&it.productivity) {
        return wrong("productivity", "0.1 to 5");
    }
    if !(1.0..=1_000.0).contains(&it.storage) {
        return wrong("storage", "1 to 1000");
    }
    let (uses, makes) = match it.kind {
        FirmKind::RetailLocal => (true, false),
        FirmKind::Office => (false, false),
        FirmKind::WholesaleLogistics
        | FirmKind::LightManufacturing
        | FirmKind::AssemblyManufacturing => (true, true),
    };
    let is_right = |flow: &Option<FlowFile>, is_needed: bool| match flow {
        Some(it) => is_needed && (0.1..=100.0).contains(&it.units),
        None => !is_needed,
    };
    let rule = "a good and 0.1 to 100 units, but nothing for offices";
    if !is_right(&it.uses, uses) {
        return wrong("uses", rule);
    }
    if !is_right(&it.makes, makes) {
        return wrong("makes", "the same, but nothing for shops and offices");
    }
    let good = |flow: &Option<FlowFile>| flow.as_ref().map(|it| it.good.clone());
    if uses && good(&it.uses) == good(&it.makes) {
        return wrong("makes", "another good than it uses");
    }
    if !it.stock.values().all(|it| (0.0..=1_000.0).contains(it)) {
        return wrong("stock", "0 to 1000 units");
    }
    // Without this, it would never order anything.
    let has_input = |id: String| it.stock.get(&id).is_some_and(|&units| units > 0.0);
    if !good(&it.uses).is_none_or(has_input) {
        return wrong("stock", "some of what it uses");
    }
    let fees = if it.kind == FirmKind::Office {
        0.1..=100.0
    } else {
        0.0..=100.0
    };
    if !fees.contains(&it.fees) {
        return wrong("fees", "0 to 100, and at least 0.1 for offices");
    }
    Ok(())
}

fn check_policy(it: &PolicyFile) -> Result<(), ModError> {
    if !is_name(&it.name) {
        return Err(wrong_in(&it.id, "name", NAMES));
    }
    let length = it.about.chars().count();
    if !(1..=LONGEST_ABOUT).contains(&length) || it.about.chars().any(char::is_control) {
        return Err(wrong_in(&it.id, "about", "1 to 200 letters"));
    }
    if areas::check(it.rules).is_err() {
        let rule = "taxes and funding of -50, -25, 0, 25 or 50";
        return Err(wrong_in(&it.id, "rules", rule));
    }
    Ok(())
}

/// Reads the file of a mod. What is in it is checked when a city gets it.
pub fn read(bytes: &[u8]) -> Result<ModFile, ModError> {
    serde_json::from_slice(bytes).map_err(|it| ModError::Unreadable(it.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(change: impl Fn(&mut serde_json::Value)) -> Result<(), ModError> {
        let mut file = serde_json::from_str(EXAMPLE).unwrap();
        change(&mut file);
        let file = read(file.to_string().as_bytes())?;
        Definitions::stock().with(file).map(|_| ())
    }

    #[test]
    fn the_games_own_buildings_keep_the_rules_for_mods() {
        let kinds = Definitions::stock();
        assert_eq!(kinds.buildings().len(), 11);
        let file = serde_json::from_str(include_str!("../content/stock.json"));
        let file: StockFile = file.unwrap();
        assert_eq!(file.format, FORMAT);
        assert_eq!(file.buildings.iter().try_for_each(check_building), Ok(()));
        assert_eq!(file.goods.iter().try_for_each(check_good), Ok(()));
        assert_eq!(file.trades.iter().try_for_each(check_trade), Ok(()));
        assert_eq!(file.policies.iter().try_for_each(check_policy), Ok(()));
        assert_eq!(kinds.goods().list().count(), COMMODITIES.len());
    }

    #[test]
    fn invalid_definition_file_is_refused_with_named_error() {
        assert_eq!(with(|_| ()), Ok(()));
        let refused = |field: &str, value: serde_json::Value| {
            let result = with(|it| it["buildings"][0][field] = value.clone());
            match result {
                Err(ModError::Wrong { id, field, .. }) => (id, field),
                other => panic!("{field}: {other:?}"),
            }
        };
        let wrong = [
            ("jobCapacity", 5.into()),
            ("uses", serde_json::json!([])),
            ("uses", serde_json::json!([{ "use": "retail", "share": 1 }])),
            (
                "uses",
                serde_json::json!([{ "use": "residential", "share": 0.5 }]),
            ),
            (
                "stories",
                serde_json::json!({ "least": 3, "usual": 2, "most": 4 }),
            ),
            ("constructionTicks", 0.into()),
            ("baseCapRate", 0.into()),
            ("powerDemand", (-1).into()),
            ("name", "".into()),
        ];
        for (field, value) in wrong {
            let known = ("garden_city_terrace".to_owned(), field);
            assert_eq!(refused(field, value), known);
        }
        for id in ["terrace", "residential_cottage", "garden_city_Terrace"] {
            assert_eq!(refused("id", id.into()), (id.to_owned(), "id"));
        }
        let format = with(|it| it["format"] = 2.into());
        assert_eq!(format, Err(ModError::Format(2)));
        let text = with(|it| it["buildings"][0]["colour"] = 1.into());
        let Err(ModError::Unreadable(text)) = text else {
            panic!("{text:?}")
        };
        assert!(text.contains("colour"), "{text}");
    }

    #[test]
    fn goods_trades_and_policies_that_cannot_be_are_refused() {
        let wrong = [
            ("goods", 0, "price", 0.into(), "price"),
            ("goods", 0, "id", "consumer_goods".into(), "id"),
            ("trades", 0, "jobs", 0.into(), "jobs"),
            ("trades", 0, "uses", serde_json::Value::Null, "uses"),
            ("trades", 0, "stock", serde_json::json!({}), "stock"),
            (
                "trades",
                0,
                "makes",
                serde_json::json!({ "good": "gold", "units": 1 }),
                "goods",
            ),
            (
                "trades",
                1,
                "makes",
                serde_json::json!({ "good": "consumer_goods", "units": 1 }),
                "makes",
            ),
            (
                "policies",
                0,
                "rules",
                serde_json::json!({ "taxes": 7 }),
                "rules",
            ),
            ("policies", 0, "about", "".into(), "about"),
        ];
        for (list, at, key, value, known) in wrong {
            match with(|it| it[list][at][key] = value.clone()) {
                Err(ModError::Wrong { field, .. }) => assert_eq!(field, known, "{list} {key}"),
                other => panic!("{list} {key}: {other:?}"),
            }
        }
    }

    #[test]
    fn mods_come_one_after_another() {
        let mods = |count: usize| {
            let mods = (0..count).map(|at| {
                let mut file = read(EXAMPLE.as_bytes()).unwrap();
                file.id = format!("mod{at}");
                file.buildings[0].id = format!("mod{at}_home");
                file.goods.truncate(usize::from(at < 4));
                file.goods
                    .iter_mut()
                    .for_each(|it| it.id = format!("mod{at}_good"));
                file.trades.clear();
                file.policies.clear();
                file
            });
            Definitions::load(mods.collect())
        };
        let all = mods(MOST_MODS).unwrap();
        assert_eq!(all.buildings().len(), 11 + MOST_MODS);
        assert!(all.building("mod7_home").is_some());
        assert_eq!(all.goods().find("mod3_good"), Some(Commodity::Extra4));
        assert_eq!(mods(MOST_MODS + 1).err(), Some(ModError::TooMany));
    }
}
