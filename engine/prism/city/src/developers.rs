//! Developers, who compete for places to build.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

use prism_domain::buildings::ProjectTerms;
use prism_domain::cadastre::id_order::{compare_ids, id_key};
use prism_domain::compat::city_save::{
    ByZone, SavedCommitment, SavedDeveloper, SavedDevelopmentMarket,
};
use prism_domain::js_math::is_safe_integer;
use prism_world::drainage::Grid;
use prism_world::js_math::{clamp, clamp01};
use serde::Serialize;

use crate::building_types::Definition;
use crate::buildings::Buildings;
use crate::lots::{lot_cell, lot_id};
use crate::projects::{Project, TICKS_PER_YEAR};

/// How long a new building takes to fill, in which its developer cannot use the money.
const TICKS_TO_FILL: u64 = 100;
pub const MAX_LEVERAGE: f64 = 0.75;
/// Share of its money that a developer gets back for a building that is torn down.
const RECOVERY_AFTER_DEMOLITION: f64 = 0.5;
const COMMITTED_TOLERANCE: f64 = 1e-6;

/// Developers with impossible numbers, or money in buildings that do not exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidDevelopers;

/// Something to build, and where.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opportunity {
    /// Where the building goes.
    #[serde(skip)]
    pub cell: usize,
    /// The name of the parcel, or of the lot if there is a building on it.
    #[serde(rename = "lotId")]
    pub place: String,
    /// On a parcel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub candidate_id: Option<String>,
    #[serde(flatten)]
    pub project: Project,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bid {
    /// Position of the opportunity and of the developer.
    pub(crate) opportunity: usize,
    developer: usize,
    pub expected_return: f64,
    /// Above the least that the developer accepts.
    pub expected_return_margin: f64,
    pub required_equity: f64,
    pub financing_cost: f64,
    pub total_development_cost: f64,
    pub preference_bonus: f64,
    pub capital_efficiency_bonus: f64,
    pub residual_value_bonus: f64,
    /// The highest wins.
    pub rank_score: f64,
    pub residual_land_value: f64,
}

/// A place that a developer has won. It can only be built on with permits and loans.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Award {
    pub award_id: String,
    #[serde(rename = "lotId")]
    pub place: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub physical_candidate_id: Option<String>,
    #[serde(skip)]
    pub cell: usize,
    #[serde(skip)]
    pub definition: &'static Definition,
    pub developer_id: String,
    pub completion_tick: u64,
    pub release_tick: u64,
    #[serde(flatten)]
    pub bid: Bid,
}

impl Award {
    pub fn terms(&self) -> ProjectTerms {
        ProjectTerms {
            developer_id: Some(self.developer_id.clone()),
            project_cost: Some(self.bid.total_development_cost),
            required_equity: Some(self.bid.required_equity),
            award_score: Some(self.bid.rank_score),
        }
    }
}

/// What a developer has put into a building.
#[derive(Clone, Debug, PartialEq)]
struct Commitment {
    award_id: String,
    /// See `Opportunity::place`. A save has the name of the lot instead.
    place: String,
    definition: &'static Definition,
    developer: usize,
    equity: f64,
    award_tick: u64,
    completion_tick: u64,
    release_tick: u64,
    expected_return: f64,
}

/// A building that a developer has money in.
#[derive(Clone, Copy, Debug)]
pub struct Stake<'a> {
    pub cell: usize,
    pub definition: &'static Definition,
    pub developer_id: &'a str,
    pub award_tick: u64,
    /// When the developer has the money back.
    pub release_tick: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Developers {
    /// In order of their identifiers.
    list: Vec<SavedDeveloper>,
    /// By the cell of the building.
    commitments: BTreeMap<usize, Commitment>,
}

impl Developers {
    pub fn load(
        saved: SavedDevelopmentMarket,
        grid: &Grid,
        buildings: &Buildings,
    ) -> Result<Self, InvalidDevelopers> {
        let mut list = saved.developers;
        list.sort_by_cached_key(|developer| id_key(&developer.id));
        let mut ids = HashSet::new();
        let are_valid = |it: &SavedDeveloper| is_valid(it) && ids.insert(it.id.clone());
        if !list.iter().all(are_valid) {
            return Err(InvalidDevelopers);
        }
        let mut committed = vec![0.0; list.len()];
        let mut awards = HashSet::new();
        let mut commitments = BTreeMap::new();
        for commitment in saved.commitments {
            let position = |id: &str| list.iter().position(|developer| developer.id == id);
            let developer = position(&commitment.developer_id).ok_or(InvalidDevelopers)?;
            committed[developer] += commitment.equity;
            let is_new = awards.insert(commitment.award_id.clone());
            let (cell, commitment) = load_commitment(commitment, developer, grid, buildings)
                .filter(|_| is_new)
                .ok_or(InvalidDevelopers)?;
            if commitments.insert(cell, commitment).is_some() {
                return Err(InvalidDevelopers);
            }
        }
        let mut sums = list.iter().zip(committed);
        let adds_up = sums.all(|(developer, committed)| {
            (committed - developer.committed_capital).abs() <= COMMITTED_TOLERANCE
        });
        adds_up
            .then_some(Self { list, commitments })
            .ok_or(InvalidDevelopers)
    }

    pub fn saved(&self, map_width: usize) -> SavedDevelopmentMarket {
        let commitments = self.by_release().into_iter().map(|cell| {
            let commitment = &self.commitments[&cell];
            let lot_id = lot_id(cell, map_width);
            SavedCommitment {
                award_id: commitment.award_id.clone(),
                building_id: format!("building:{lot_id}"),
                lot_id,
                definition_id: commitment.definition.id.into(),
                developer_id: self.list[commitment.developer].id.clone(),
                equity: commitment.equity,
                award_tick: commitment.award_tick,
                completion_tick: commitment.completion_tick,
                release_tick: commitment.release_tick,
                expected_return: commitment.expected_return,
            }
        });
        SavedDevelopmentMarket {
            commitments: commitments.collect(),
            developers: self.list.clone(),
        }
    }

    /// Who has money in a place, and for which building.
    pub fn stake_in(&self, place: &str) -> Option<(&str, &'static Definition)> {
        let mut commitments = self.commitments.values();
        let commitment = commitments.find(|it| it.place == place)?;
        let developer = &self.list[commitment.developer];
        Some((&developer.id, commitment.definition))
    }

    pub fn bidder(&self, bid: &Bid) -> &str {
        &self.list[bid.developer].id
    }

    /// Whether a developer still has money in the building at a cell.
    pub fn has_stake(&self, cell: usize) -> bool {
        self.commitments.contains_key(&cell)
    }

    /// The award for the building in a cell, until its developer has the money back.
    pub fn award_at(&self, cell: usize) -> Option<&str> {
        let commitment = self.commitments.get(&cell)?;
        Some(&commitment.award_id)
    }

    pub fn is_developer(&self, id: &str) -> bool {
        self.list.iter().any(|developer| developer.id == id)
    }

    /// The developer who won an award.
    pub fn winner(&self, award: &Award) -> &SavedDeveloper {
        &self.list[award.bid.developer]
    }

    /// The awards that developers still have money in.
    pub fn awards(&self) -> HashSet<&str> {
        let commitments = self.commitments.values();
        commitments.map(|it| it.award_id.as_str()).collect()
    }

    /// By award, who builds, when it was awarded and when it should be finished.
    pub fn schedules(&self) -> HashMap<&str, (&str, u64, u64)> {
        let commitments = self.commitments.values();
        let schedules = commitments.map(|it| {
            let developer = self.list[it.developer].id.as_str();
            let schedule = (developer, it.award_tick, it.completion_tick);
            (it.award_id.as_str(), schedule)
        });
        schedules.collect()
    }

    /// Who has what in which building, by award.
    pub fn stakes(&self) -> HashMap<&str, Stake<'_>> {
        let stakes = self.commitments.iter().map(|(&cell, it)| {
            let stake = Stake {
                cell,
                definition: it.definition,
                award_tick: it.award_tick,
                release_tick: it.release_tick,
                developer_id: &self.list[it.developer].id,
            };
            (it.award_id.as_str(), stake)
        });
        stakes.collect()
    }

    /// The cells of buildings, first those whose money comes back first.
    fn by_release(&self) -> Vec<usize> {
        let mut cells: Vec<_> = self.commitments.iter().collect();
        cells.sort_by_cached_key(|(_, it)| (it.release_tick, id_key(&it.place)));
        cells.into_iter().map(|(&cell, _)| cell).collect()
    }

    fn can_start_more(&self, developer: usize) -> bool {
        let projects = self.commitments.values();
        let active = projects.filter(|it| it.developer == developer).count();
        (active as f64) < self.list[developer].max_concurrent_projects
    }

    /// Lets developers bid for feasible opportunities, and gives each place to the best
    /// one who can still afford it. The winners put their own money in.
    pub fn compete(
        &mut self,
        tick: u64,
        opportunities: &[Opportunity],
        interest_rate: f64,
    ) -> (Vec<Bid>, Vec<Award>) {
        let mut bids = Vec::new();
        for (position, opportunity) in opportunities.iter().enumerate() {
            if !opportunity.project.feasible {
                continue;
            }
            for (developer, terms) in self.list.iter().enumerate() {
                if self.can_start_more(developer) {
                    let bid = bid(terms, &opportunity.project, interest_rate);
                    bids.extend(bid.map(|bid| Bid {
                        opportunity: position,
                        developer,
                        ..bid
                    }));
                }
            }
        }
        bids.sort_by(|a, b| compare(a, b, opportunities));

        let mut awards = Vec::new();
        for bid in &bids {
            let opportunity = &opportunities[bid.opportunity];
            let (place, project) = (&opportunity.place, &opportunity.project);
            if self.has_stake(opportunity.cell) || !self.can_start_more(bid.developer) {
                continue;
            }
            let developer = &mut self.list[bid.developer];
            if bid.required_equity > developer.available_capital {
                continue;
            }
            developer.available_capital -= bid.required_equity;
            developer.committed_capital += bid.required_equity;
            let completion_tick = tick + u64::from(project.construction_ticks);
            let kind = project.definition;
            let award = Award {
                award_id: format!("development:{tick}:{place}:{}:{}", kind.id, developer.id),
                place: place.clone(),
                physical_candidate_id: opportunity.candidate_id.clone(),
                cell: opportunity.cell,
                definition: kind,
                developer_id: developer.id.clone(),
                completion_tick,
                release_tick: completion_tick + TICKS_TO_FILL,
                bid: bid.clone(),
            };
            self.commitments.insert(
                opportunity.cell,
                Commitment {
                    award_id: award.award_id.clone(),
                    place: place.clone(),
                    definition: kind,
                    developer: bid.developer,
                    equity: bid.required_equity,
                    award_tick: tick,
                    completion_tick,
                    release_tick: award.release_tick,
                    expected_return: bid.expected_return,
                },
            );
            awards.push(award);
        }
        (bids, awards)
    }

    /// Gives an award up, and all of its money back.
    pub fn give_up(&mut self, award: &Award) {
        self.withdraw(award.cell, 1.0);
    }

    /// Ends the project of a building that is torn down. Returns its award.
    pub fn abandon(&mut self, cell: usize) -> Option<String> {
        self.withdraw(cell, RECOVERY_AFTER_DEMOLITION)
    }

    fn withdraw(&mut self, cell: usize, share: f64) -> Option<String> {
        let commitment = self.commitments.remove(&cell)?;
        self.pay_back(&commitment, share);
        Some(commitment.award_id)
    }

    fn pay_back(&mut self, commitment: &Commitment, share: f64) {
        let developer = &mut self.list[commitment.developer];
        developer.available_capital += commitment.equity * share;
        developer.committed_capital =
            f64::max(0.0, developer.committed_capital - commitment.equity);
    }

    /// Ties up the money of a project for longer.
    pub fn delay(&mut self, cell: usize, release_tick: u64) {
        if let Some(commitment) = self.commitments.get_mut(&cell) {
            commitment.release_tick = commitment.release_tick.max(release_tick);
        }
    }

    /// Lets developers have the money and profit from buildings that have filled up.
    /// Returns their awards.
    pub fn collect(&mut self, tick: u64) -> Vec<String> {
        let mut awards = Vec::new();
        let mut all = self.commitments.values();
        if all.all(|it| it.release_tick > tick) {
            return awards;
        }
        for cell in self.by_release() {
            if self.commitments[&cell].release_tick > tick {
                break;
            }
            if let Some(commitment) = self.commitments.remove(&cell) {
                let profit = clamp(commitment.expected_return, -0.25, 0.35);
                self.pay_back(&commitment, 1.0 + profit);
                awards.push(commitment.award_id);
            }
        }
        awards
    }
}

fn is_valid(developer: &SavedDeveloper) -> bool {
    let is_amount = |value: f64| value.is_finite() && value >= 0.0;
    let ByZone {
        residential,
        commercial,
        industrial,
    } = developer.preferences;
    let projects = developer.max_concurrent_projects;
    !developer.id.is_empty()
        && is_amount(developer.available_capital)
        && is_amount(developer.committed_capital)
        && is_amount(developer.hurdle_rate)
        && developer.hurdle_rate > 0.0
        && (0.0..1.0).contains(&developer.max_leverage)
        && is_amount(developer.financing_spread)
        && (0.0..=1.0).contains(&developer.risk_tolerance)
        && projects >= 1.0
        && projects.fract() == 0.0
        && is_amount(developer.minimum_project_cost)
        && [residential, commercial, industrial]
            .iter()
            .all(|bonus| bonus.is_finite())
}

fn load_commitment(
    saved: SavedCommitment,
    developer: usize,
    grid: &Grid,
    buildings: &Buildings,
) -> Option<(usize, Commitment)> {
    let cell = lot_cell(&saved.lot_id, grid)?;
    let building = buildings.on_lots().get(&cell)?;
    let builder = building.terms.developer_id.as_ref();
    let is_valid = saved.building_id.strip_prefix("building:") == Some(&saved.lot_id)
        && saved.definition_id == building.definition.id
        && builder.is_none_or(|id| id.is_empty() || *id == saved.developer_id)
        && !saved.award_id.is_empty()
        && saved.equity.is_finite()
        && saved.equity >= 0.0
        && saved.expected_return.is_finite()
        && saved.award_tick <= saved.completion_tick
        && saved.completion_tick <= saved.release_tick
        && is_safe_integer(saved.release_tick as f64);
    is_valid.then_some((
        cell,
        Commitment {
            award_id: saved.award_id,
            place: saved.lot_id,
            definition: building.definition,
            developer,
            equity: saved.equity,
            award_tick: saved.award_tick,
            completion_tick: saved.completion_tick,
            release_tick: saved.release_tick,
            expected_return: saved.expected_return,
        },
    ))
}

/// What a developer would offer, if anything.
fn bid(developer: &SavedDeveloper, project: &Project, interest_rate: f64) -> Option<Bid> {
    let costs = project.pre_finance_development_cost;
    if costs < developer.minimum_project_cost || project.risk_score > developer.risk_tolerance {
        return None;
    }
    let debt = costs * f64::min(developer.max_leverage, MAX_LEVERAGE);
    let required_equity = costs - debt;
    if required_equity > developer.available_capital {
        return None;
    }
    let years = f64::from(project.construction_ticks) / TICKS_PER_YEAR;
    let financing_cost = debt * (interest_rate + developer.financing_spread) * years;
    let total = costs + financing_cost;
    let expected_return = (project.stabilized_value - total) / total;
    if expected_return < developer.hurdle_rate {
        return None;
    }
    let margin = expected_return - developer.hurdle_rate;
    let preference = project.definition.zone.pick(&developer.preferences);
    let used_capital = required_equity / f64::max(1.0, developer.available_capital);
    let efficiency = clamp01(1.0 - used_capital) * 0.025;
    let land = project.residual_land_value / f64::max(1.0, project.land_value);
    let land = clamp(land, -1.0, 2.0) * 0.01;
    Some(Bid {
        opportunity: 0,
        developer: 0,
        expected_return,
        expected_return_margin: margin,
        required_equity,
        financing_cost,
        total_development_cost: total,
        preference_bonus: preference,
        capital_efficiency_bonus: efficiency,
        residual_value_bonus: land,
        rank_score: margin + preference + efficiency + land,
        residual_land_value: project.residual_land_value,
    })
}

/// The best first.
fn compare(a: &Bid, b: &Bid, opportunities: &[Opportunity]) -> Ordering {
    let by = |a: f64, b: f64| a.partial_cmp(&b).unwrap_or(Ordering::Equal);
    by(b.rank_score, a.rank_score)
        .then(by(b.expected_return_margin, a.expected_return_margin))
        .then(by(b.residual_land_value, a.residual_land_value))
        .then(by(a.required_equity, b.required_equity))
        .then_with(|| {
            let (a, b) = (&opportunities[a.opportunity], &opportunities[b.opportunity]);
            let candidate = |it: &Opportunity| it.candidate_id.clone().unwrap_or_default();
            compare_ids(&a.place, &b.place)
                .then_with(|| compare_ids(a.project.definition.id, b.project.definition.id))
                .then_with(|| compare_ids(&candidate(a), &candidate(b)))
        })
        .then(a.developer.cmp(&b.developer))
}

impl Default for Developers {
    fn default() -> Self {
        let new = |id: &str, capital, hurdle_rate, leverage, spread, risk, projects, least| {
            SavedDeveloper {
                id: id.into(),
                available_capital: capital,
                committed_capital: 0.0,
                hurdle_rate,
                max_leverage: leverage,
                financing_spread: spread,
                risk_tolerance: risk,
                max_concurrent_projects: projects,
                minimum_project_cost: least,
                preferences: ByZone::default(),
            }
        };
        let likes = |residential, commercial, industrial| ByZone {
            residential,
            commercial,
            industrial,
        };
        let list = vec![
            SavedDeveloper {
                preferences: likes(-0.05, 0.0, 0.06),
                ..new(
                    "industrial_specialist",
                    260_000.0,
                    0.105,
                    0.65,
                    0.025,
                    0.8,
                    3.0,
                    0.0,
                )
            },
            SavedDeveloper {
                preferences: likes(0.02, 0.03, 0.03),
                ..new(
                    "institutional_developer",
                    600_000.0,
                    0.09,
                    0.75,
                    0.018,
                    0.85,
                    4.0,
                    100_000.0,
                )
            },
            SavedDeveloper {
                preferences: likes(0.05, 0.0, -0.05),
                ..new("local_builder", 120_000.0, 0.1, 0.55, 0.035, 0.55, 2.0, 0.0)
            },
            SavedDeveloper {
                preferences: likes(0.025, 0.04, -0.02),
                ..new(
                    "urban_developer",
                    300_000.0,
                    0.11,
                    0.65,
                    0.03,
                    0.7,
                    3.0,
                    0.0,
                )
            },
        ];
        Self {
            list,
            commitments: BTreeMap::new(),
        }
    }
}
