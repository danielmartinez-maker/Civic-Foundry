//! Loans for construction, and the crews that build.

use crate::Invalid;
use std::collections::{BTreeMap, HashMap, HashSet};

use prism_domain::cadastre::id_order::id_key;
use prism_domain::js_math::{MAX_SAFE_INTEGER, round};
use prism_domain::math::pow;
use prism_domain::property::{SavedConstructionFinance, SavedFinancing, Terms};
use prism_world::js_math::clamp01;
use serde::Serialize;

use super::ledger::Ledger;
use super::{are_counts, cents, whole};
use crate::developers::{Award, Developers};
use crate::homes::level_payment;
use crate::projects::{Project, TICKS_PER_YEAR};

/// Someone who lends for construction.
struct Lender {
    id: &'static str,
    /// Share of the costs.
    largest_loan: f64,
    /// Yearly income as a multiple of what has to be paid back.
    least_income: f64,
    /// Interest on top of the usual rate.
    spread: f64,
    /// All loans together.
    most_lent: f64,
}

/// The cheapest first.
const LENDERS: [Lender; 3] = [
    Lender {
        id: "lender:pension_fund",
        largest_loan: 0.75,
        least_income: 1.2,
        spread: 0.018,
        most_lent: 8_000_000.0,
    },
    Lender {
        id: "lender:regional_bank",
        largest_loan: 0.75,
        least_income: 1.25,
        spread: 0.022,
        most_lent: 4_000_000.0,
    },
    Lender {
        id: "lender:community_bank",
        largest_loan: 0.65,
        least_income: 1.3,
        spread: 0.03,
        most_lent: 1_500_000.0,
    },
];

struct Contractor {
    id: &'static str,
    crews: i64,
    markup: f64,
}

/// The cheapest first.
const CONTRACTORS: [Contractor; 3] = [
    Contractor {
        id: "contractor:metro_construction",
        crews: 6,
        markup: 0.06,
    },
    Contractor {
        id: "contractor:heavy_works",
        crews: 8,
        markup: 0.07,
    },
    Contractor {
        id: "contractor:corner_builders",
        crews: 4,
        markup: 0.08,
    },
];

pub const ALL_CREWS: i64 = 18;
/// Largest crew booking made by an individual project.
pub const MOST_CREWS: i64 = 8;
/// What a crew builds, in whole currency.
const CREW_VALUE: f64 = 100_000.0;
/// When more than this share of the crews is busy, building gets slower and costs more.
pub const BUSY: f64 = 0.6;
const LARGEST_ESCALATION: f64 = 0.3;
const LONGEST_DELAY: f64 = 0.5;

const PERMIT_FEE: f64 = 0.015;
/// Developers borrow bit by bit, so on average they owe half.
const AVERAGE_LOAN: f64 = 0.5;
const MONTHS: f64 = 300.0;
const TICKS_TO_FILL: f64 = 100.0;
/// See `Terms::debt_service_coverage`.
const LARGEST_COVERAGE: f64 = 999.0;

/// Why a project gets no loan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Refusal {
    NoContractor,
    NoLender,
    NoEquity,
}

/// What a developer wants a loan for.
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    pub tick: i64,
    pub award: &'a Award,
    pub project: &'a Project,
    pub interest_rate: f64,
    /// Share of the costs that the developer wants to borrow.
    pub leverage: f64,
    /// What the developer has left, in whole currency.
    pub capital: f64,
}

/// A loan and a contractor for a project.
#[derive(Clone, Debug, PartialEq)]
struct Financing {
    building_id: String,
    developer_id: String,
    /// In `LENDERS`.
    lender: usize,
    /// In `CONTRACTORS`.
    contractor: usize,
    crews: i64,
    start_tick: i64,
    completion_tick: i64,
    escalation: f64,
    terms: Terms,
    posted: Posted,
}

impl Financing {
    fn holds_crews(&self, tick: i64) -> bool {
        self.completion_tick > tick
    }
}

/// Who pays for a building and who builds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FinancedProject<'a> {
    pub lender: &'static str,
    pub contractor: &'static str,
    pub crews: i64,
    pub completion_tick: i64,
    /// How much more it costs because builders are busy, as a share.
    pub escalation: f64,
    pub terms: &'a Terms,
}

/// What a developer has borrowed so far, and the interest on it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Posted {
    cash: i64,
    interest: i64,
}

impl Posted {
    fn sum(self) -> i64 {
        self.cash + self.interest
    }

    /// When a building is finished.
    fn full(terms: &Terms) -> Self {
        let loan = i64::max(0, cents(terms.loan));
        let interest = i64::min(loan, i64::max(0, cents(terms.interest_carry)));
        Self {
            cash: loan - interest,
            interest,
        }
    }

    /// Interest grows faster and faster, because more and more is borrowed.
    fn at(terms: &Terms, start_tick: i64, tick: i64) -> Self {
        let passed = (tick - start_tick) as f64;
        let share = if terms.schedule_ticks > 0.0 {
            clamp01(passed / terms.schedule_ticks)
        } else {
            f64::from(u8::from(passed >= 0.0))
        };
        let full = Self::full(terms);
        Self {
            cash: whole(full.cash as f64 * share),
            interest: whole(full.interest as f64 * share * share),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConstructionLoans {
    /// By award.
    projects: BTreeMap<String, Financing>,
    admitted: i64,
    completed: i64,
    cancelled: i64,
    deferred_for_contractors: i64,
    refused_financing: i64,
    refused_equity: i64,
}

impl ConstructionLoans {
    pub fn load(saved: SavedConstructionFinance) -> Result<Self, Invalid> {
        let counts = [
            saved.admitted,
            saved.completed,
            saved.cancelled,
            saved.deferred_for_contractors,
            saved.refused_financing,
            saved.refused_equity,
        ];
        let count = saved.projects.len();
        let projects = saved.projects.into_iter();
        let projects: BTreeMap<_, _> = projects
            .map(load_financing)
            .collect::<Option<_>>()
            .ok_or(Invalid("property"))?;
        let loans = Self {
            projects,
            admitted: saved.admitted,
            completed: saved.completed,
            cancelled: saved.cancelled,
            deferred_for_contractors: saved.deferred_for_contractors,
            refused_financing: saved.refused_financing,
            refused_equity: saved.refused_equity,
        };
        let is_valid = are_counts(counts)
            && loans.projects.len() == count
            && saved.completed + saved.cancelled + count as i64 <= saved.admitted
            && loans.is_within_limits();
        is_valid.then_some(loans).ok_or(Invalid("property"))
    }

    fn is_within_limits(&self) -> bool {
        let projects = || self.projects.values();
        let has_crews = projects().all(|project| {
            let used = projects().filter(|it| {
                it.contractor == project.contractor
                    && it.start_tick <= project.start_tick
                    && project.start_tick < it.completion_tick
            });
            used.map(|it| it.crews).sum::<i64>() <= CONTRACTORS[project.contractor].crews
        });
        has_crews
            && LENDERS
                .iter()
                .enumerate()
                .all(|(at, lender)| self.lent_by(at) <= lender.most_lent + 1e-6)
    }

    pub fn saved(&self) -> SavedConstructionFinance {
        let mut projects: Vec<_> = self.projects.iter().collect();
        projects.sort_by_cached_key(|(id, _)| id_key(id));
        let projects = projects.into_iter().map(|(id, project)| SavedFinancing {
            award_id: id.clone(),
            building_id: project.building_id.clone(),
            developer_id: project.developer_id.clone(),
            lender_id: LENDERS[project.lender].id.into(),
            contractor_id: CONTRACTORS[project.contractor].id.into(),
            crews: project.crews,
            start_tick: project.start_tick,
            completion_tick: project.completion_tick,
            escalation: project.escalation,
            terms: project.terms,
            posted_draw_cents: project.posted.cash,
            posted_interest_cents: project.posted.interest,
        });
        SavedConstructionFinance {
            projects: projects.collect(),
            admitted: self.admitted,
            completed: self.completed,
            cancelled: self.cancelled,
            deferred_for_contractors: self.deferred_for_contractors,
            refused_financing: self.refused_financing,
            refused_equity: self.refused_equity,
        }
    }

    pub fn project(&self, award: &str) -> Option<FinancedProject<'_>> {
        let project = self.projects.get(award)?;
        Some(FinancedProject {
            lender: LENDERS[project.lender].id,
            contractor: CONTRACTORS[project.contractor].id,
            crews: project.crews,
            completion_tick: project.completion_tick,
            escalation: project.escalation,
            terms: &project.terms,
        })
    }

    /// The projects with a loan, by award.
    pub fn awards(&self) -> impl Iterator<Item = &str> {
        self.projects.keys().map(String::as_str)
    }

    /// Whether every loan matches a developer's project and the ledger, as in all saves
    /// since loans are in the ledger.
    pub fn matches(&self, developers: &Developers, ledger: &Ledger, last_posting: i64) -> bool {
        let schedules = developers.schedules();
        let mut owed: HashMap<&str, i64> = HashMap::new();
        for (id, project) in &self.projects {
            let Some(&(developer, start, end)) = schedules.get(id.as_str()) else {
                return false;
            };
            let terms = &project.terms;
            let is_match = developer == project.developer_id
                && start as i64 == project.start_tick
                && terms.delay_ticks >= 0.0
                && terms.delay_ticks.fract() == 0.0
                && end as f64 + terms.delay_ticks == project.completion_tick as f64
                && terms.schedule_ticks == (project.completion_tick - project.start_tick) as f64
                && project.posted == Posted::at(terms, project.start_tick, last_posting);
            if !is_match {
                return false;
            }
            *owed.entry(developer).or_default() += project.posted.sum();
        }
        ledger
            .construction_debts()
            .all(|(id, debt)| debt == owed.remove(id).unwrap_or(0))
            && owed.values().all(|&amount| amount == 0)
    }

    /// What each lender has lent, in the order of their names.
    pub fn lending(&self) -> [Usage<f64>; 3] {
        [2, 0, 1].map(|at| Usage {
            id: LENDERS[at].id,
            used: self.lent_by(at),
            most: LENDERS[at].most_lent,
        })
    }

    /// The crews of each contractor, in the order of their names.
    pub fn crews(&self, tick: i64) -> [Usage<i64>; 3] {
        [2, 1, 0].map(|at| Usage {
            id: CONTRACTORS[at].id,
            used: self.busy(at, tick),
            most: CONTRACTORS[at].crews,
        })
    }

    /// Availability and scheduled releases from the same reservations that admission checks.
    /// This is a frozen-book projection; it does not book crews or forecast new awards.
    pub fn crew_calendar(&self, tick: i64) -> CrewCalendar {
        let mut ends: [BTreeMap<i64, i64>; 3] = std::array::from_fn(|_| BTreeMap::new());
        for project in self.projects.values().filter(|it| it.holds_crews(tick)) {
            *ends[project.contractor]
                .entry(project.completion_tick)
                .or_default() += project.crews;
        }
        let contractors = std::array::from_fn(|at| {
            let contractor = &CONTRACTORS[at];
            let releases = ends[at]
                .iter()
                .map(|(&tick, &crews)| CrewRelease { tick, crews })
                .collect();
            CrewSchedule {
                id: contractor.id,
                capacity: contractor.crews,
                free: contractor.crews - ends[at].values().sum::<i64>(),
                releases,
            }
        });
        CrewCalendar { tick, contractors }
    }

    fn lent_by(&self, lender: usize) -> f64 {
        let loans = self.projects.values().filter(|it| it.lender == lender);
        loans.fold(0.0, |sum, project| sum + project.terms.loan)
    }

    /// Crews of a contractor that are building.
    fn busy(&self, contractor: usize, tick: i64) -> i64 {
        let projects = self.projects.values();
        projects
            .filter(|it| it.contractor == contractor && it.holds_crews(tick))
            .map(|it| it.crews)
            .sum()
    }

    /// Finds a contractor and a lender for a project. Returns their terms.
    pub fn finance(&mut self, request: &Request) -> Result<Terms, Refusal> {
        let award = request.award;
        let tick = request.tick;
        let busy = [0, 1, 2].map(|contractor| self.busy(contractor, tick));
        let crews = crew_demand(request.project);
        let used = (busy.iter().sum::<i64>() + crews) as f64 / ALL_CREWS as f64;
        let escalation = escalation(used);
        let delay = LONGEST_DELAY * pressure(used);

        let mut contractors = CONTRACTORS.iter().zip(busy);
        let contractor = contractors.position(|(it, busy)| it.crews - busy >= crews);
        let Some(contractor) = contractor else {
            self.deferred_for_contractors += 1;
            return Err(Refusal::NoContractor);
        };
        let hard_cost = request.project.hard_construction_cost
            * (1.0 + CONTRACTORS[contractor].markup)
            * (1.0 + escalation);
        let mut is_short = false;
        for (at, lender) in LENDERS.iter().enumerate() {
            let is_too_much =
                |terms: &Terms| terms.equity - award.bid.required_equity > request.capital;
            let usual = f64::min(request.leverage, lender.largest_loan);
            let mut terms = terms(request, hard_cost, delay, lender, usual);
            if is_too_much(&terms) {
                terms = self::terms(request, hard_cost, delay, lender, lender.largest_loan);
            }
            if terms.debt_service_coverage < lender.least_income
                || self.lent_by(at) + terms.loan > lender.most_lent
            {
                continue;
            }
            if is_too_much(&terms) {
                is_short = true;
                continue;
            }
            let financing = Financing {
                building_id: format!("building:{}", award.place),
                developer_id: award.developer_id.clone(),
                lender: at,
                contractor,
                crews,
                start_tick: tick,
                completion_tick: tick + terms.schedule_ticks as i64,
                escalation,
                terms,
                posted: Posted::default(),
            };
            self.projects.insert(award.award_id.clone(), financing);
            self.admitted += 1;
            return Ok(terms);
        }
        if is_short {
            self.refused_equity += 1;
            Err(Refusal::NoEquity)
        } else {
            self.refused_financing += 1;
            Err(Refusal::NoLender)
        }
    }

    /// Lends developers what they need until a tick, if they still have money in a project.
    pub fn post(&mut self, awards: &HashSet<&str>, tick: i64, ledger: &mut Ledger) {
        let projects = self.projects.iter_mut();
        for (_, project) in projects.filter(|(id, _)| awards.contains(id.as_str())) {
            let due = Posted::at(&project.terms, project.start_tick, tick);
            let cash = i64::max(0, due.cash - project.posted.cash);
            let interest = i64::max(0, due.interest - project.posted.interest);
            ledger.lend_for_construction(&project.developer_id, cash, interest);
            project.posted.cash += cash;
            project.posted.interest += interest;
        }
    }

    /// Ends the project of an award, and pays its loan back.
    pub fn settle(&mut self, award: &str, tick: i64, was_unfinished: bool, ledger: &mut Ledger) {
        if let Some(project) = self.projects.remove(award) {
            ledger.repay_construction(&project.developer_id, project.posted.sum());
            if !was_unfinished && tick >= project.completion_tick {
                self.completed += 1;
            } else {
                self.cancelled += 1;
            }
        }
    }

    /// Ends projects that no developer has money in.
    pub fn settle_others(&mut self, awards: &HashSet<&str>, tick: i64, ledger: &mut Ledger) {
        let over = self.awards().filter(|id| !awards.contains(id));
        let over: Vec<_> = over.map(String::from).collect();
        for award in over {
            self.settle(&award, tick, false, ledger);
        }
    }
}

/// How much of what a lender or a contractor has is in use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Usage<T> {
    pub id: &'static str,
    pub used: T,
    pub most: T,
}

/// Crews that become available together when existing appointments end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrewRelease {
    pub tick: i64,
    pub crews: i64,
}

/// One contractor's independent crew pool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrewSchedule {
    pub id: &'static str,
    pub capacity: i64,
    pub free: i64,
    pub releases: Vec<CrewRelease>,
}

impl CrewSchedule {
    fn first_fit(&self, crews: i64, now: i64) -> Option<i64> {
        if crews <= self.free {
            return Some(now);
        }
        if crews > self.capacity {
            return None;
        }
        let mut free = self.free;
        self.releases.iter().find_map(|release| {
            free += release.crews;
            (free >= crews).then_some(release.tick)
        })
    }
}

/// First time one contractor can supply the whole booking, from today's known commitments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrewFit {
    pub contractor: &'static str,
    pub tick: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrewCalendar {
    pub tick: i64,
    /// The same preference order used by construction finance.
    pub contractors: [CrewSchedule; 3],
}

impl CrewCalendar {
    pub fn free_crews(&self) -> i64 {
        self.contractors.iter().map(|it| it.free).sum()
    }

    pub fn largest_available(&self) -> i64 {
        self.contractors.iter().map(|it| it.free).max().unwrap_or(0)
    }

    /// Each job uses one contractor. Equal dates prefer the first contractor the book checks.
    pub fn first_fit(&self, crews: i64) -> Option<CrewFit> {
        if !(1..=MOST_CREWS).contains(&crews) {
            return None;
        }
        self.contractors
            .iter()
            .filter_map(|it| {
                Some(CrewFit {
                    contractor: it.id,
                    tick: it.first_fit(crews, self.tick)?,
                })
            })
            .min_by_key(|it| it.tick)
    }

    pub fn is_fragmented_for(&self, crews: i64) -> bool {
        (1..=MOST_CREWS).contains(&crews)
            && self.free_crews() >= crews
            && self.largest_available() < crews
    }
}

/// How short crews are, from 0 to 1, when this share of them is busy.
fn pressure(used: f64) -> f64 {
    clamp01((used - BUSY) / (1.0 - BUSY))
}

/// How much more building costs when this share of the crews is busy.
pub fn escalation(used: f64) -> f64 {
    LARGEST_ESCALATION * pressure(used) * pressure(used)
}

pub(crate) fn crew_demand(project: &Project) -> i64 {
    (project.hard_construction_cost / CREW_VALUE)
        .ceil()
        .clamp(1.0, MOST_CREWS as f64) as i64
}

/// `delay` is the share of the usual time that construction takes longer. `leverage` is
/// the share of the costs to borrow.
fn terms(request: &Request, hard_cost: f64, delay: f64, lender: &Lender, leverage: f64) -> Terms {
    let project = request.project;
    let usual_ticks = f64::from(project.construction_ticks);
    let delay_ticks = round(usual_ticks * delay);
    let schedule_ticks = usual_ticks + delay_ticks;
    let fees = hard_cost * PERMIT_FEE;
    let rate = request.interest_rate + lender.spread;
    let before_interest =
        project.land_value + hard_cost + project.site_preparation_cost + project.soft_costs + fees;
    // The loan also pays for its own interest.
    let interest = rate * (schedule_ticks / TICKS_PER_YEAR) * AVERAGE_LOAN;
    let total_cost = before_interest / f64::max(1e-9, 1.0 - leverage * interest);
    let loan = total_cost * leverage;
    let equity = total_cost - loan;
    let yearly_payment = level_payment(loan, rate, MONTHS) * 12.0;
    let income = project.net_operating_income;
    let coverage = if yearly_payment > 0.0 {
        income / yearly_payment
    } else {
        f64::INFINITY
    };
    let value = project.stabilized_value;
    let equity_multiple = if equity > 0.0 {
        f64::max(0.0, value - loan) / equity
    } else {
        0.0
    };
    let years = (schedule_ticks + TICKS_TO_FILL) / TICKS_PER_YEAR;
    let irr = if equity_multiple > 0.0 {
        pow(equity_multiple, 1.0 / f64::max(1e-9, years)) - 1.0
    } else {
        -1.0
    };
    Terms {
        land_acquisition: project.land_value,
        // The bid already counts what replaced homes cost.
        demolition: 0.0,
        hard_cost,
        site_preparation: project.site_preparation_cost,
        soft_cost: project.soft_costs,
        fees,
        interest_carry: loan * interest,
        total_cost,
        schedule_ticks,
        delay_ticks,
        lease_up_ticks: TICKS_TO_FILL,
        net_operating_income: income,
        cap_rate: project.cap_rate,
        value,
        loan,
        equity,
        rate,
        debt_service_coverage: f64::min(coverage, LARGEST_COVERAGE),
        irr,
        equity_multiple,
    }
}

fn load_financing(saved: SavedFinancing) -> Option<(String, Financing)> {
    let lender = LENDERS.iter().position(|it| it.id == saved.lender_id)?;
    let contractor = CONTRACTORS
        .iter()
        .position(|it| it.id == saved.contractor_id)?;
    let terms = saved.terms;
    let posted = Posted {
        cash: saved.posted_draw_cents,
        interest: saved.posted_interest_cents,
    };
    let full = Posted::full(&terms);
    let ticks = [saved.start_tick, saved.completion_tick];
    let is_valid = !saved.award_id.is_empty()
        && !saved.developer_id.is_empty()
        && (1..=CONTRACTORS[contractor].crews).contains(&saved.crews)
        && ticks.is_sorted()
        && are_counts(ticks)
        && (0.0..=LARGEST_ESCALATION).contains(&saved.escalation)
        && (0.0..=terms.total_cost).contains(&terms.loan)
        && (0.0..=terms.loan).contains(&terms.interest_carry)
        && terms.loan * 100.0 <= MAX_SAFE_INTEGER
        && (0..=full.cash).contains(&posted.cash)
        && (0..=full.interest).contains(&posted.interest);
    is_valid.then_some((
        saved.award_id,
        Financing {
            building_id: saved.building_id,
            developer_id: saved.developer_id,
            lender,
            contractor,
            crews: saved.crews,
            start_tick: saved.start_tick,
            completion_tick: saved.completion_tick,
            escalation: saved.escalation,
            terms,
            posted,
        },
    ))
}
