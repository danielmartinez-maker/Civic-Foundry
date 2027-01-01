//! Businesses and how they fare.

use prism_domain::economy::{
    Commodity, Financials, FirmKind, FirmStatus, FirmZone, Sector, Trouble,
};
use prism_domain::mods::{FlowFile, TradeFile};
use prism_world::js_math::clamp01;

use crate::building_types::{Definition, Intensity};
use crate::definitions::Definitions;
use crate::economy::accounts::Account;
use crate::economy::clusters::PULL;
use crate::economy::names::FirmNumber;
use crate::economy::orders::Supplier;
use crate::economy::sectors::{Profile, SKILLS};
use crate::economy::stocks::{ByGood, GOODS, Goods, Stocks};
use crate::zones::ZoneKind;

pub const FIRST_HEALTH: f64 = 0.6;
const DISTRESS_HEALTH: f64 = 0.28;
const CLOSING_HEALTH: f64 = 0.08;
const RECOVERY_HEALTH: f64 = 0.45;
const HEALTH_PER_MARGIN: f64 = 0.012;
const LOSSES_TO_DISTRESS: u64 = 2;
const LOSSES_TO_CLOSE: u64 = 4;
const RECOVERIES_TO_OPERATE: u64 = 2;
/// Chances of success that are enough to open.
pub const OPENING_SCORE: f64 = 0.35;
/// How long a building stays empty after its business failed.
const TICKS_TO_RELET: u64 = 500;
const TAX_RATE_THAT_DETERS: f64 = 0.25;

const SMALLEST_SCALE: f64 = 0.5;
const LARGEST_SCALE: f64 = 2.0;

const RETAIL_JOBS_PER_RESIDENT: f64 = 0.06;
const OFFICE_JOBS_PER_RESIDENT: f64 = 0.1;
const INDUSTRIAL_JOBS_PER_WORKER: f64 = 0.5;
/// Jobs that even an empty city needs in shops, and in factories.
const FIRST_JOBS: f64 = 8.0;
/// The gap in a market that does not exist yet.
const UNKNOWN_GAP: f64 = 0.3;
const RETAILERS_PER_WHOLESALER: usize = 2;
const MARKET_GAP_WEIGHT: f64 = 0.5;
const LABOR_FIT_WEIGHT: f64 = 0.5;

/// Goods that are used or made in a cycle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flow {
    pub commodity: Commodity,
    pub units: f64,
}

/// A line of business.
#[derive(Debug, PartialEq)]
pub struct Trade {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: FirmKind,
    /// Whether it comes from a mod.
    pub is_extra: bool,
    /// The goods that it can deal in.
    pub goods: Goods,
    pub jobs: u32,
    pub productivity: f64,
    pub storage: f64,
    pub target_stock: ByGood,
    pub consumes: Flow,
    /// Shops only sell.
    pub produces: Option<Flow>,
    /// What customers pay in a cycle for the work of each job, besides goods.
    pub fees: f64,
}

impl Trade {
    /// The usual one for firms of a kind.
    pub fn of(kind: FirmKind) -> &'static Self {
        let mut all = Definitions::stock().trades().iter();
        all.find(|it| it.kind == kind)
            .expect("every kind has a trade")
    }

    /// `None` if it mentions goods that there are not.
    pub(crate) fn of_file(file: &TradeFile, goods: Goods, is_extra: bool) -> Option<Self> {
        let flow = |it: &FlowFile| {
            Some(Flow {
                commodity: goods.find(&it.good)?,
                units: it.units,
            })
        };
        let mut target_stock = [0.0; GOODS];
        for (id, units) in &file.stock {
            target_stock[goods.find(id)? as usize] = *units;
        }
        let nothing = Flow {
            commodity: Commodity::ConsumerGoods,
            units: 0.0,
        };
        Some(Self {
            id: file.id.clone().leak(),
            name: file.name.clone().leak(),
            kind: file.kind,
            is_extra,
            goods,
            jobs: file.jobs,
            productivity: file.productivity,
            storage: file.storage,
            target_stock,
            consumes: file.uses.as_ref().map_or(Some(nothing), flow)?,
            produces: match &file.makes {
                Some(it) => Some(flow(it)?),
                None => None,
            },
            fees: file.fees,
        })
    }

    pub fn deals_in(&self, commodity: Commodity) -> bool {
        self.consumes.commodity == commodity
            || self.produces.is_some_and(|it| it.commodity == commodity)
            || self.target_stock[commodity as usize] > 0.0
    }

    /// What it sells: what it makes, or what a shop has on its shelves.
    pub fn sells(&self) -> Commodity {
        self.produces.unwrap_or(self.consumes).commodity
    }

    /// The fewest and most jobs that such a firm can have.
    pub fn job_range(&self) -> (u32, u32) {
        let scaled = |scale| prism_domain::js_math::round(f64::from(self.jobs) * scale) as u32;
        (scaled(SMALLEST_SCALE).max(1), scaled(LARGEST_SCALE))
    }
}

pub fn zone_of(kind: FirmKind) -> FirmZone {
    match kind {
        FirmKind::RetailLocal | FirmKind::WholesaleLogistics | FirmKind::Office => {
            FirmZone::Commercial
        }
        FirmKind::LightManufacturing | FirmKind::AssemblyManufacturing => FirmZone::Industrial,
    }
}

pub fn is_manufacturer(kind: FirmKind) -> bool {
    zone_of(kind) == FirmZone::Industrial
}

/// What is known about a building in use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Premises {
    pub zone: ZoneKind,
    pub completion_tick: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Firm {
    pub number: FirmNumber,
    /// Where its building is.
    pub cell: usize,
    pub kind: FirmKind,
    pub(crate) trade: &'static Trade,
    pub status: FirmStatus,
    pub job_capacity: u32,
    pub filled_jobs: u32,
    pub vacancies: u32,
    pub productivity: f64,
    /// From 0 to 1.
    pub health: f64,
    pub loss_cycles: u64,
    pub recovery_cycles: u64,
    pub formation_tick: u64,
    pub closure_tick: Option<u64>,
    pub margin: f64,
    pub trouble: Option<Trouble>,
    pub stocks: Stocks,
    pub(super) equipment_shifts: Option<u8>,
    /// Since the last settlement.
    pub financials: Option<Financials>,
    /// Those that are open have one.
    pub account: Option<Account>,
    /// Who sold it goods last. Not saved.
    pub supplier: Option<Supplier>,
}

impl Firm {
    /// A founder who waits for a chance to open.
    pub fn forming(number: FirmNumber, cell: usize, kind: FirmKind, tick: u64) -> Self {
        Self::forming_in(number, cell, Trade::of(kind), tick)
    }

    /// The same in a certain line of business.
    pub fn forming_in(number: FirmNumber, cell: usize, trade: &'static Trade, tick: u64) -> Self {
        Self {
            number,
            cell,
            kind: trade.kind,
            trade,
            status: FirmStatus::Forming,
            job_capacity: trade.jobs,
            filled_jobs: 0,
            vacancies: 0,
            productivity: trade.productivity,
            health: FIRST_HEALTH,
            loss_cycles: 0,
            recovery_cycles: 0,
            formation_tick: tick,
            closure_tick: None,
            margin: 0.0,
            trouble: None,
            stocks: Stocks::default(),
            equipment_shifts: None,
            financials: None,
            account: None,
            supplier: None,
        }
    }

    /// Lets a founder open.
    pub fn open(&mut self, sector: Sector) {
        self.status = FirmStatus::Operating;
        self.vacancies = self.job_capacity;
        self.stocks.prepare(self.trade());
        self.financials = Some(Financials::default());
        self.account = Some(Account::open(sector, self.job_capacity));
    }

    pub fn is_open(&self) -> bool {
        matches!(self.status, FirmStatus::Operating | FirmStatus::Distressed)
    }

    pub fn is_closed(&self) -> bool {
        self.status == FirmStatus::Closed
    }

    pub fn trade(&self) -> &'static Trade {
        self.trade
    }

    pub fn sector(&self) -> Sector {
        let known = self.account.as_ref().map(|account| account.sector);
        known.unwrap_or_else(|| usual_sector(self.number, self.kind))
    }

    pub fn profile(&self) -> &'static Profile {
        Profile::of(self.sector())
    }

    pub fn close(&mut self, tick: u64, trouble: Trouble) {
        self.status = FirmStatus::Closed;
        self.closure_tick = Some(tick);
        self.equipment_shifts = None;
        self.filled_jobs = 0;
        self.vacancies = 0;
        self.trouble = Some(trouble);
    }

    /// Notes costs or income since the last settlement.
    pub fn book(&mut self) -> &mut Financials {
        self.financials.get_or_insert_default()
    }

    /// When and why it failed, if it did, and until when nobody else moves in.
    pub fn failure(&self, tick: u64) -> Option<Failure> {
        let closed = self.closure_tick.filter(|&closed| closed <= tick)?;
        let reason = match self.trouble? {
            Trouble::Losses => FailureReason::Losses,
            Trouble::Insolvent => FailureReason::Insolvent,
            Trouble::Removed
            | Trouble::InputCost
            | Trouble::WageCost
            | Trouble::UtilityCost
            | Trouble::TaxBurden
            | Trouble::LogisticsCost
            | Trouble::ShortagePenalty => return None,
        };
        self.is_closed().then_some(Failure {
            reason,
            tick: closed,
            relet_tick: closed + TICKS_TO_RELET,
        })
    }

    /// Whether this is the building the firm moved into, and not a newer one.
    pub fn was_in(&self, premises: &Premises) -> bool {
        let is_same_zone = match zone_of(self.kind) {
            FirmZone::Commercial => premises.zone == ZoneKind::Commercial,
            FirmZone::Industrial => premises.zone == ZoneKind::Industrial,
        };
        is_same_zone && premises.completion_tick <= self.formation_tick
    }

    /// Judges the time since the last settlement. The firm may have to close.
    pub fn judge(&mut self, values: &Financials, tick: u64) {
        let margin = values.operating_margin;
        let margin = if margin.is_finite() { margin } else { 0.0 };
        let is_losing = margin < 0.0;
        self.margin = margin;
        self.health = clamp01(self.health + margin * HEALTH_PER_MARGIN);
        self.loss_cycles = if is_losing { self.loss_cycles + 1 } else { 0 };
        let is_recovering = !is_losing && self.health >= RECOVERY_HEALTH;
        self.recovery_cycles = if is_recovering {
            self.recovery_cycles + 1
        } else {
            0
        };
        if self.loss_cycles >= LOSSES_TO_CLOSE && self.health <= CLOSING_HEALTH {
            self.close(tick, Trouble::Losses);
        } else if self.status == FirmStatus::Distressed
            && self.recovery_cycles >= RECOVERIES_TO_OPERATE
        {
            self.status = FirmStatus::Operating;
            self.trouble = None;
        } else if self.health <= DISTRESS_HEALTH || self.loss_cycles >= LOSSES_TO_DISTRESS {
            self.status = FirmStatus::Distressed;
            self.trouble = Some(largest_cost(values));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FailureReason {
    Losses,
    Insolvent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Failure {
    pub reason: FailureReason,
    pub tick: u64,
    pub relet_tick: u64,
}

/// The first of the largest, in the order of their names.
fn largest_cost(values: &Financials) -> Trouble {
    let costs = [
        (Trouble::InputCost, values.input_cost),
        (Trouble::LogisticsCost, values.logistics_cost),
        (Trouble::ShortagePenalty, values.shortage_penalty),
        (Trouble::TaxBurden, values.tax_cost + values.emission_cost),
        (
            Trouble::UtilityCost,
            values.utility_cost + values.water_cost + values.sewage_cost,
        ),
        (Trouble::WageCost, values.wage_cost),
    ];
    let larger = |best: (Trouble, f64), cost: (Trouble, f64)| {
        if cost.1 > best.1 { cost } else { best }
    };
    costs.into_iter().reduce(larger).expect("there are costs").0
}

/// FNV-1a, starting from some other number too.
fn hash(text: &str, start: u32) -> u32 {
    text.bytes().fold(start, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(16_777_619)
    })
}

const HASH_START: u32 = 2_166_136_261;

/// The kinds of firms that a building suits.
pub fn kinds_in(building: &Definition) -> &'static [FirmKind] {
    use FirmKind::{
        AssemblyManufacturing, LightManufacturing, Office, RetailLocal, WholesaleLogistics,
    };
    match (building.zone, building.intensity) {
        _ if building.is_mixed() => &[RetailLocal, Office],
        (ZoneKind::Commercial, Intensity::Low) => &[RetailLocal, WholesaleLogistics],
        (ZoneKind::Commercial, Intensity::Medium) => &[RetailLocal, WholesaleLogistics, Office],
        (ZoneKind::Commercial, Intensity::High) => &[Office],
        _ => &[LightManufacturing, AssemblyManufacturing],
    }
}

/// The kind of firm that starts in a building. Large ones for shops are offices, and some of
/// the others have one, too. Below homes there are no warehouses.
pub fn kind_for(building_id: &str, building: &Definition, seed: u32) -> FirmKind {
    let choices = kinds_in(building);
    choices[hash(building_id, HASH_START ^ seed) as usize % choices.len()]
}

/// The line of business of a firm of this kind that starts in a building.
pub(crate) fn trade_for(
    building_id: &str,
    kind: FirmKind,
    definitions: &Definitions,
    seed: u32,
) -> &'static Trade {
    let all = definitions.trades().iter().copied();
    let choices: Vec<_> = all.filter(|it| it.kind == kind).collect();
    // The lowest bits decide the kind already, so each kind would always get the same trade.
    let hash = hash(building_id, HASH_START ^ seed) >> 16;
    choices[hash as usize % choices.len()]
}

/// Jobs that a city lacks in shops, warehouses and offices, and in factories, as shares of
/// what it needs. Below zero if there are too many.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JobGaps {
    pub commercial: f64,
    pub industrial: f64,
}

/// Counts firms that look for a chance to open, too, as their buildings are there already.
pub fn job_gaps<'a>(firms: impl Iterator<Item = &'a Firm>, population: f64) -> JobGaps {
    let (mut commercial, mut industrial) = (0, 0);
    for firm in firms.filter(|firm| !firm.is_closed()) {
        *match zone_of(firm.kind) {
            FirmZone::Commercial => &mut commercial,
            FirmZone::Industrial => &mut industrial,
        } += firm.job_capacity;
    }
    let retail = RETAIL_JOBS_PER_RESIDENT * population;
    let warehouses = retail / RETAILERS_PER_WHOLESALER as f64;
    let shops = retail + warehouses + OFFICE_JOBS_PER_RESIDENT * population;
    let factories = population * 0.5 * INDUSTRIAL_JOBS_PER_WORKER;
    let gap = |needed: f64, there: u32| {
        // A new city needs its first shops and factories before anyone comes.
        let needed = f64::max(needed, FIRST_JOBS);
        ((needed - f64::from(there)) / needed).clamp(-1.0, 1.0)
    };
    JobGaps {
        commercial: gap(shops, commercial),
        industrial: gap(factories, industrial),
    }
}

/// The sector of a firm that has not chosen any.
pub fn usual_sector(number: FirmNumber, kind: FirmKind) -> Sector {
    let choices: Vec<_> = Profile::open_to(kind).collect();
    let hash = hash(&number.to_string(), HASH_START);
    choices[hash as usize % choices.len()].sector
}

/// What a founder knows about the city.
#[derive(Clone, Copy, Debug)]
pub struct Climate {
    pub utility_ratio: f64,
    /// Share of the workforce with work.
    pub employment: f64,
    pub accessibility: f64,
    pub local_demand: f64,
    pub tax_rate: f64,
    /// How much the tax on profits deters, from 0 to 1.
    pub profit_tax: f64,
    /// How much money from the city draws founders of such a firm, from 0 to 1.
    pub subsidy: f64,
    /// How good the cluster is that the firm would join, or how well the city knows its
    /// trade, from 0 to 1.
    pub cluster: f64,
    /// How much firms trust the mayor, from -1 to 1.
    pub trust: f64,
}

/// How likely a firm is to do well, from 0 to 1.
pub fn opening_score(climate: &Climate, opportunity: f64) -> f64 {
    let tax = clamp01(climate.tax_rate / TAX_RATE_THAT_DETERS);
    clamp01(
        0.25 * clamp01(climate.utility_ratio)
            + 0.2 * clamp01(climate.employment)
            + 0.2 * clamp01(climate.accessibility)
            + 0.2 * clamp01(climate.local_demand)
            + 0.15 * clamp01(opportunity)
            - 0.15 * tax
            - 0.1 * climate.profit_tax
            + 0.1 * climate.subsidy
            + 0.1 * climate.cluster
            + 0.1 * climate.trust,
    )
}

/// The sector whose jobs the people without work fit best, and how good the chance is.
/// `idle` counts those people by skill. `cluster` says how good the cluster of a sector is
/// there, from 0 to 1, which counts, too.
#[cfg(test)]
pub fn opportunity(
    firm: &Firm,
    open: &OpenJobs,
    idle: &[u64; SKILLS],
    population: f64,
    cluster: impl Fn(Sector) -> f64,
) -> (Sector, f64) {
    let known = sure_opportunity(firm, open, &[*idle; 2], population, cluster);
    let (sector, [chance, _]) = known.expect("how many there are is known");
    (sector, chance)
}

/// The sector whose jobs the people without work fit best, and how good the chance is at least
/// and at most. `idle` counts those people by skill, at least and at most. `None` if it can be
/// one or another sector. `cluster` says how good the cluster of a sector is there, from 0 to 1,
/// which counts, too.
pub fn sure_opportunity(
    firm: &Firm,
    open: &OpenJobs,
    idle: &[[u64; SKILLS]; 2],
    population: f64,
    cluster: impl Fn(Sector) -> f64,
) -> Option<(Sector, [f64; 2])> {
    // More people than there are jobs make no difference.
    let most_jobs = u64::from(firm.job_capacity.max(1));
    let [least, most] = idle
        .map(|idle| [0, 1, 2].map(|skill: usize| idle[skill..].iter().sum::<u64>().min(most_jobs)));
    let choices: Vec<_> = Profile::open_to(firm.kind)
        .map(|it| (it, PULL * cluster(it.sector)))
        .collect();
    let best = |qualified: &[u64; SKILLS]| {
        let mut best = (None, 0.0, -1.0);
        for &(profile, pull) in &choices {
            let fit = labor_fit(profile, firm.job_capacity, qualified);
            let score = fit + pull;
            if score > best.2 + 1e-12 {
                best = (Some(profile.sector), fit, score);
            }
        }
        (best.0.expect("a fit is never negative"), best.1)
    };
    let (sector, low) = best(&least);
    let (other, high) = best(&most);
    if other != sector {
        return None;
    }
    let mut range = [low, high];
    if choices.len() > 1 && least != most {
        // Who can do a job that needs more can do all others, too.
        for low in least[0]..=most[0] {
            for mid in least[1]..=most[1].min(low) {
                for high in least[2]..=most[2].min(mid) {
                    let (other, fit) = best(&[low, mid, high]);
                    if other != sector {
                        return None;
                    }
                    range = [range[0].min(fit), range[1].max(fit)];
                }
            }
        }
    }
    let gap = market_gap(firm.kind, open, population);
    let chance = |fit| clamp01(MARKET_GAP_WEIGHT * gap + LABOR_FIT_WEIGHT * f64::max(0.0, fit));
    Some((sector, range.map(chance)))
}

/// Share of the jobs in a sector that people without work could fill. `qualified` counts those
/// who can do jobs that need each skill.
fn labor_fit(profile: &Profile, jobs: u32, qualified: &[u64; SKILLS]) -> f64 {
    let fits = (0..SKILLS).map(|skill| {
        let share = profile.skills[skill];
        let needed = f64::max(1.0, f64::from(jobs) * share);
        share * f64::min(1.0, qualified[skill] as f64 / needed)
    });
    fits.fold(0.0, |sum, fit| sum + fit)
}

/// What the open firms of a city offer together.
#[derive(Clone, Copy, Debug, Default)]
pub struct OpenJobs {
    retail: u32,
    office: u32,
    manufacturing: u32,
    retailers: usize,
    wholesalers: u32,
}

impl OpenJobs {
    pub fn of<'a>(firms: impl Iterator<Item = &'a Firm>) -> Self {
        let mut sums = Self::default();
        for firm in firms {
            sums.add(firm);
        }
        sums
    }

    /// Counts a firm if it is open.
    pub fn add(&mut self, firm: &Firm) {
        if firm.is_open() {
            self.count(firm);
        }
    }

    /// Counts a firm as if it was open.
    pub fn count(&mut self, firm: &Firm) {
        match firm.kind {
            FirmKind::RetailLocal => {
                self.retail += firm.job_capacity;
                self.retailers += 1;
            }
            FirmKind::Office => self.office += firm.job_capacity,
            FirmKind::WholesaleLogistics => self.wholesalers += 1,
            FirmKind::LightManufacturing | FirmKind::AssemblyManufacturing => {
                self.manufacturing += firm.job_capacity;
            }
        }
    }
}

/// Demand that nobody serves yet, from 0 to 1.
fn market_gap(kind: FirmKind, open: &OpenJobs, population: f64) -> f64 {
    let gap = |jobs: u32, demand: f64, unknown: f64| {
        if demand <= 0.0 {
            unknown
        } else {
            clamp01(1.0 - f64::from(jobs) / demand)
        }
    };
    match kind {
        FirmKind::RetailLocal => gap(open.retail, population * RETAIL_JOBS_PER_RESIDENT, 0.0),
        FirmKind::Office => gap(open.office, population * OFFICE_JOBS_PER_RESIDENT, 0.0),
        FirmKind::WholesaleLogistics if open.retailers == 0 => UNKNOWN_GAP,
        FirmKind::WholesaleLogistics => {
            let needed = open.retailers.div_ceil(RETAILERS_PER_WHOLESALER);
            clamp01(1.0 - f64::from(open.wholesalers) / needed as f64)
        }
        FirmKind::LightManufacturing | FirmKind::AssemblyManufacturing => {
            let capacity = population * 0.5 * INDUSTRIAL_JOBS_PER_WORKER;
            gap(open.manufacturing, capacity, UNKNOWN_GAP)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shop(status: FirmStatus) -> Firm {
        Firm {
            status,
            ..Firm::forming(FirmNumber::new(1), 5, FirmKind::RetailLocal, 0)
        }
    }

    fn margin(operating_margin: f64) -> Financials {
        Financials {
            operating_margin,
            wage_cost: 2.0,
            ..Financials::default()
        }
    }

    #[test]
    fn a_city_lacks_the_jobs_that_nobody_offers() {
        let shop = |number| {
            Firm::forming(
                FirmNumber::new(number),
                number as usize,
                FirmKind::RetailLocal,
                0,
            )
        };
        let gaps = |shops: u64, people| {
            let firms: Vec<_> = (1..=shops).map(shop).collect();
            job_gaps(firms.iter(), people)
        };
        assert_eq!(gaps(0, 0.0).commercial, 1.0);
        assert_eq!(gaps(0, 1_000.0).industrial, 1.0);
        let (few, many) = (gaps(5, 1_000.0), gaps(100, 1_000.0));
        assert!(few.commercial > 0.5 && few.commercial < 1.0, "{few:?}");
        assert_eq!(many.commercial, -1.0);
        assert_eq!(many.industrial, 1.0);
    }

    #[test]
    fn large_buildings_have_offices() {
        let kinds = |id| {
            let building = crate::definitions::Definitions::stock()
                .building(id)
                .unwrap();
            let names = (0..60).map(|it| format!("building:{it}"));
            let kinds = names.map(|name| kind_for(&name, building, 7));
            kinds.collect::<Vec<_>>()
        };
        assert!(
            kinds("commercial_office")
                .iter()
                .all(|it| *it == FirmKind::Office)
        );
        let some = kinds("commercial_block");
        assert!(some.contains(&FirmKind::Office) && some.contains(&FirmKind::RetailLocal));
        assert!(!kinds("commercial_shop").contains(&FirmKind::Office));
    }

    #[test]
    fn a_sure_choice_does_not_depend_on_how_many_people_there_are() {
        let open = OpenJobs::default();
        let pull = |sector| {
            if sector == Sector::Hospitality {
                0.4
            } else {
                0.1
            }
        };
        let kinds = [
            FirmKind::RetailLocal,
            FirmKind::Office,
            FirmKind::WholesaleLogistics,
            FirmKind::LightManufacturing,
            FirmKind::AssemblyManufacturing,
        ];
        let (mut sure, mut unsure) = (0, 0);
        for at in 0..4_000_u64 {
            let mut firm = shop(FirmStatus::Forming);
            firm.kind = kinds[at as usize % 5];
            firm.job_capacity = 1 + at as u32 % 23;
            let least = [at % 7, at / 7 % 5, at / 35 % 4];
            let more = [at / 3 % 4, at / 11 % 4, at / 17 % 3];
            let most = [0, 1, 2].map(|skill: usize| least[skill] + more[skill]);
            let found = sure_opportunity(&firm, &open, &[least, most], 90.0, pull);
            if more == [0; SKILLS] {
                let exact = opportunity(&firm, &open, &least, 90.0, pull);
                assert_eq!(found, Some((exact.0, [exact.1; 2])));
            }
            let Some((sector, [low, high])) = found else {
                unsure += 1;
                continue;
            };
            sure += 1;
            for step in 0..64 {
                let some = [step % 4, step / 4 % 4, step / 16];
                let idle =
                    [0, 1, 2].map(|skill: usize| most[skill].min(least[skill] + some[skill]));
                let exact = opportunity(&firm, &open, &idle, 90.0, pull);
                assert_eq!(exact.0, sector);
                assert!((low..=high).contains(&exact.1));
            }
        }
        assert!(sure > 500 && unsure > 100, "{sure} {unsure}");
    }

    #[test]
    fn a_firm_that_keeps_losing_money_closes() {
        let mut firm = shop(FirmStatus::Operating);
        let mut states = Vec::new();
        for tick in 1..=4 {
            firm.judge(&margin(-12.0), tick);
            states.push((firm.status, firm.trouble));
        }
        let distressed = (FirmStatus::Distressed, Some(Trouble::WageCost));
        assert_eq!(states[0], (FirmStatus::Operating, None));
        assert_eq!(states[1..3], [distressed, distressed]);
        assert_eq!(states[3], (FirmStatus::Closed, Some(Trouble::Losses)));
        assert_eq!(firm.failure(4).unwrap().relet_tick, 504);
        assert_eq!(firm.failure(3), None);
    }

    #[test]
    fn a_distressed_firm_recovers_after_two_good_cycles() {
        let mut firm = shop(FirmStatus::Distressed);
        firm.judge(&margin(1.0), 1);
        assert_eq!(firm.status, FirmStatus::Distressed);
        firm.judge(&margin(1.0), 2);
        assert_eq!(firm.status, FirmStatus::Operating);
        assert_eq!(firm.trouble, None);
    }

    #[test]
    fn the_first_of_equal_costs_is_to_blame() {
        assert_eq!(largest_cost(&Financials::default()), Trouble::InputCost);
    }

    #[test]
    fn a_shop_has_no_chance_where_nobody_lives() {
        let firm = shop(FirmStatus::Forming);
        let chance = |population, idle| {
            opportunity(&firm, &OpenJobs::default(), &idle, population, |_| 0.0).1
        };
        assert_eq!(chance(0.0, [0; 3]), 0.0);
        assert_eq!(chance(1000.0, [20, 20, 20]), 1.0);
    }

    #[test]
    fn founders_choose_the_trade_of_their_neighbors() {
        let founder = Firm::forming(FirmNumber::new(1), 0, FirmKind::LightManufacturing, 0);
        let choose = |near: Option<Sector>| {
            let cluster = |sector| if Some(sector) == near { 1.0 } else { 0.0 };
            opportunity(
                &founder,
                &OpenJobs::default(),
                &[90, 90, 90],
                1000.0,
                cluster,
            )
            .0
        };
        for profile in Profile::open_to(founder.kind) {
            assert_eq!(choose(Some(profile.sector)), profile.sector);
        }
        assert_eq!(choose(Some(Sector::Retail)), choose(None));
    }

    /// The status after a settlement that changes the health to this.
    fn status_at(health: f64, before: FirmStatus, cycles: [u64; 2]) -> FirmStatus {
        let [loss_cycles, recovery_cycles] = cycles;
        let mut firm = Firm {
            health,
            loss_cycles,
            recovery_cycles,
            ..shop(before)
        };
        let nearly_nothing = if loss_cycles > 0 { -1e-9 } else { 0.0 };
        firm.judge(&margin(nearly_nothing), 1);
        firm.status
    }

    #[test]
    fn health_decides_how_a_firm_goes_on() {
        use FirmStatus::{Closed, Distressed, Operating};
        assert_eq!(status_at(0.281, Operating, [0, 0]), Operating);
        assert_eq!(status_at(0.279, Operating, [0, 0]), Distressed);
        assert_eq!(status_at(0.081, Distressed, [3, 0]), Distressed);
        assert_eq!(status_at(0.079, Distressed, [3, 0]), Closed);
        assert_eq!(status_at(0.449, Distressed, [0, 1]), Distressed);
        assert_eq!(status_at(0.451, Distressed, [0, 1]), Operating);
    }

    #[test]
    fn firms_can_shrink_to_half_and_grow_to_twice_their_size() {
        assert_eq!(Trade::of(FirmKind::RetailLocal).job_range(), (4, 16));
        assert_eq!(Trade::of(FirmKind::LightManufacturing).job_range(), (7, 28));
    }

    #[test]
    fn markets_have_gaps_until_firms_fill_them() {
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} is not {b}");
        let open = |kind| Firm {
            status: FirmStatus::Operating,
            ..Firm::forming(FirmNumber::new(2), 6, kind, 0)
        };
        let firms = [
            open(FirmKind::RetailLocal),
            open(FirmKind::LightManufacturing),
        ];
        let gap = |kind, population| market_gap(kind, &OpenJobs::of(firms.iter()), population);
        // Shops have 0.06 jobs for each resident, and factories 0.25.
        near(gap(FirmKind::RetailLocal, 200.0), 1.0 - 8.0 / 12.0);
        near(
            gap(FirmKind::AssemblyManufacturing, 100.0),
            1.0 - 14.0 / 25.0,
        );
        near(gap(FirmKind::WholesaleLogistics, 100.0), 1.0);
        near(
            market_gap(FirmKind::WholesaleLogistics, &OpenJobs::default(), 100.0),
            0.3,
        );
        near(gap(FirmKind::AssemblyManufacturing, 0.0), 0.3);
    }

    #[test]
    fn the_market_and_the_workforce_count_equally_for_a_founder() {
        let firm = shop(FirmStatus::Forming);
        let chance = |population, idle| {
            opportunity(&firm, &OpenJobs::default(), &idle, population, |_| 0.0).1
        };
        assert!((chance(0.0, [20; 3]) - 0.5).abs() < 1e-9);
        assert!((chance(1000.0, [0; 3]) - 0.5).abs() < 1e-9);
    }
}
