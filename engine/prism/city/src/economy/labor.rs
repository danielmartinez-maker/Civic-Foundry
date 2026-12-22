//! Who works where, from `LaborMarketSystem.ts`. People take jobs that need their
//! skills or less, near home first.

use std::collections::BTreeMap;

use prism_domain::economy::{Employment, SavedUnemployment};
use prism_domain::js_math::MAX_SAFE_INTEGER;
use serde::Serialize;

use crate::economy::firms::Firm;
use crate::economy::names::Number;
use crate::economy::sectors::{Occupations, SKILLS};

/// Nobody goes further to work, in cells.
const LONGEST_COMMUTE: u64 = 40;
/// Skills in a city where nobody has a home.
const USUAL_SKILLS: [f64; SKILLS] = [0.35, 0.45, 0.2];
/// Longer unemployment counts as this long, in ticks.
const LONGEST_UNEMPLOYMENT: u64 = 1200;

/// Residents of a building.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pool {
    /// Column and row. `None` is near everything.
    pub at: Option<(usize, usize)>,
    /// By income, which stands for their skills.
    pub residents: [f64; SKILLS],
}

/// Workers or jobs by skill.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct BySkill {
    pub low: u64,
    pub mid: u64,
    pub high: u64,
}

impl From<[u64; SKILLS]> for BySkill {
    fn from([low, mid, high]: [u64; SKILLS]) -> Self {
        Self { low, mid, high }
    }
}

/// How a firm did on the labor market.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hiring {
    pub jobs: BySkill,
    pub filled: BySkill,
    pub overqualified: u64,
    pub average_commute_cells: f64,
}

/// How the whole market did.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaborReport {
    pub tick: u64,
    /// By the skills of the workers.
    pub supply: BySkill,
    /// By the skills that jobs need.
    pub jobs: BySkill,
    /// By the skills of the workers.
    pub employed: BySkill,
    /// By the skills that jobs need.
    pub filled: BySkill,
    /// Jobs that nobody without work could do.
    pub skill_shortage_vacancies: BySkill,
    /// Jobs too far from those who could do them.
    pub out_of_reach_vacancies: u64,
    pub overqualified: u64,
    pub average_commute_cells: f64,
    pub by_occupation: Occupations,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clearing {
    pub report: LaborReport,
    pub employment: Employment,
    pub firms: BTreeMap<Number, Hiring>,
    /// Workers without work, by skill.
    pub idle: [u64; SKILLS],
}

/// Everyone who could work.
#[derive(Clone, Copy, Debug)]
pub struct Workforce {
    pub all: u64,
    /// Those who work for the city.
    pub civic: u64,
    /// Share that can get to work at all.
    pub availability: f64,
}

/// Half of all residents.
pub fn workforce(population: f64) -> u64 {
    (population * 0.5).floor() as u64
}

/// A firm that looks for workers.
struct Search<'a> {
    firm: &'a Firm,
    jobs: [u64; SKILLS],
    filled: [u64; SKILLS],
    overqualified: u64,
    commute: u64,
    /// Pools by position, and how far they are. Nearest first.
    near: Vec<(usize, u64)>,
}

impl Search<'_> {
    fn hire(&mut self, job: usize, worker: usize, workers: &mut [[u64; SKILLS]]) {
        for &(pool, distance) in &self.near {
            let open = self.jobs[job] - self.filled[job];
            if open == 0 {
                return;
            }
            let idle = &mut workers[pool][worker];
            let taken = open.min(*idle);
            *idle -= taken;
            self.filled[job] += taken;
            self.commute += taken * distance;
            if worker != job {
                self.overqualified += taken;
            }
        }
    }
}

/// Fills the jobs of open firms, healthy ones first. `pools` must be in the order of
/// their names, and `place` gives the column and row of a firm.
pub fn clear<'a>(
    firms: impl Iterator<Item = &'a Firm>,
    pools: &[Pool],
    place: impl Fn(&Firm) -> Option<(usize, usize)>,
    workforce: Workforce,
    tick: u64,
) -> Clearing {
    let mut firms: Vec<_> = firms.filter(|firm| firm.is_open()).collect();
    firms.sort_by(|a, b| b.health.total_cmp(&a.health));
    let jobs: u64 = firms.iter().map(|firm| u64::from(firm.job_capacity)).sum();
    let willing = (workforce.all as f64 * workforce.availability).floor() as u64;
    let available = willing.min(workforce.all - workforce.civic);

    let pools: Vec<_> = pools
        .iter()
        .filter(|pool| pool.residents.iter().fold(0.0, |sum, it| sum + it) > 0.0)
        .copied()
        .collect();
    let pools = if pools.is_empty() {
        vec![Pool {
            at: None,
            residents: USUAL_SKILLS,
        }]
    } else {
        pools
    };
    let shares: Vec<_> = pools.iter().flat_map(|pool| pool.residents).collect();
    let workers = apportion(available, &shares);
    let (mut workers, _) = {
        let (pools, rest) = workers.as_chunks::<SKILLS>();
        (pools.to_vec(), rest)
    };
    let supply = by_skill(&workers);

    let mut searches: Vec<_> = firms
        .into_iter()
        .map(|firm| {
            let split = apportion(u64::from(firm.job_capacity), &firm.profile().skills);
            let place = place(firm);
            let distance = |pool: &Pool| match (place, pool.at) {
                (Some(a), Some(b)) => (a.0.abs_diff(b.0) + a.1.abs_diff(b.1)) as u64,
                _ => 0,
            };
            let mut near: Vec<_> = pools.iter().map(distance).enumerate().collect();
            near.retain(|&(_, distance)| distance <= LONGEST_COMMUTE);
            near.sort_by_key(|&(_, distance)| distance);
            Search {
                firm,
                jobs: [split[0], split[1], split[2]],
                filled: [0; SKILLS],
                overqualified: 0,
                commute: 0,
                near,
            }
        })
        .collect();
    for search in &mut searches {
        for skill in 0..SKILLS {
            search.hire(skill, skill, &mut workers);
        }
    }
    for search in &mut searches {
        for skill in 0..SKILLS {
            for better in skill + 1..SKILLS {
                search.hire(skill, better, &mut workers);
            }
        }
    }

    let idle = by_skill(&workers);
    let mut missing = [0; SKILLS];
    let mut out_of_reach = 0;
    let mut by_occupation = Occupations::default();
    let mut hirings = BTreeMap::new();
    for search in &searches {
        let hired: u64 = search.filled.iter().sum();
        by_occupation.add(search.firm.profile().occupation(), hired);
        for skill in 0..SKILLS {
            let open = search.jobs[skill] - search.filled[skill];
            if idle[skill..].iter().any(|&idle| idle > 0) {
                out_of_reach += open;
            } else {
                missing[skill] += open;
            }
        }
        hirings.insert(
            search.firm.number,
            Hiring {
                jobs: search.jobs.into(),
                filled: search.filled.into(),
                overqualified: search.overqualified,
                average_commute_cells: average(search.commute, hired),
            },
        );
    }
    let sum =
        |of: fn(&Search) -> [u64; SKILLS]| by_skill(&searches.iter().map(of).collect::<Vec<_>>());
    let filled = sum(|search| search.filled);
    let hired: u64 = filled.iter().sum();
    let total_jobs = jobs + workforce.civic;
    let employed = hired + workforce.civic;
    let unemployed = workforce.all - employed;
    Clearing {
        report: LaborReport {
            tick,
            supply: supply.into(),
            jobs: sum(|search| search.jobs).into(),
            employed: [0, 1, 2].map(|skill| supply[skill] - idle[skill]).into(),
            filled: filled.into(),
            skill_shortage_vacancies: missing.into(),
            out_of_reach_vacancies: out_of_reach,
            overqualified: searches.iter().map(|search| search.overqualified).sum(),
            average_commute_cells: average(
                searches.iter().map(|search| search.commute).sum(),
                hired,
            ),
            by_occupation,
        },
        employment: Employment {
            workforce: workforce.all,
            total_jobs,
            employed,
            unemployed,
            vacancies: total_jobs - employed,
            unemployment_rate: average(unemployed, workforce.all),
        },
        firms: hirings,
        idle,
    }
}

fn average(sum: u64, count: u64) -> f64 {
    if count == 0 {
        0.0
    } else {
        sum as f64 / count as f64
    }
}

fn by_skill(counts: &[[u64; SKILLS]]) -> [u64; SKILLS] {
    [0, 1, 2].map(|skill| counts.iter().map(|count| count[skill]).sum())
}

/// Splits a number by weights into whole parts. Those that lose most by rounding down
/// get what is left.
fn apportion(total: u64, weights: &[f64]) -> Vec<u64> {
    let sum = weights.iter().fold(0.0, |sum, weight| sum + weight);
    if total == 0 || sum <= 0.0 {
        return vec![0; weights.len()];
    }
    let exact = weights.iter().map(|weight| weight / sum * total as f64);
    let exact: Vec<_> = exact.collect();
    let mut parts: Vec<_> = exact.iter().map(|exact| exact.floor() as u64).collect();
    let left = total.saturating_sub(parts.iter().sum());
    let lost = |at: &usize| exact[*at] - exact[*at].floor();
    let mut order: Vec<_> = (0..parts.len()).collect();
    order.sort_by(|a, b| lost(b).total_cmp(&lost(a)));
    for at in order.into_iter().take(left as usize) {
        parts[at] += 1;
    }
    parts
}

/// How long people have been without work.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Unemployment {
    last_tick: Option<u64>,
    /// Ticks, and for how many people. The longest is first.
    cohorts: Vec<(u64, u64)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidUnemployment;

impl Unemployment {
    pub fn load(saved: SavedUnemployment, now: u64) -> Result<Self, InvalidUnemployment> {
        let last = saved.last_tick;
        let are_sorted = saved.cohorts.is_sorted_by(|a, b| a.0 > b.0);
        let is_valid = |&(age, count): &(u64, u64)| {
            age <= LONGEST_UNEMPLOYMENT && last.is_some_and(|last| age <= last) && count > 0
        };
        let total: u128 = saved.cohorts.iter().map(|it| u128::from(it.1)).sum();
        if last.is_some_and(|last| last > now)
            || !are_sorted
            || !saved.cohorts.iter().all(is_valid)
            || total > MAX_SAFE_INTEGER as u128
        {
            return Err(InvalidUnemployment);
        }
        Ok(Self {
            last_tick: last,
            cohorts: saved.cohorts,
        })
    }

    pub fn saved(&self) -> SavedUnemployment {
        SavedUnemployment {
            last_tick: self.last_tick,
            cohorts: self.cohorts.clone(),
        }
    }

    /// Notes how many are without work. Those who waited longest find it first.
    pub fn observe(&mut self, tick: u64, unemployed: u64) {
        let passed = self.last_tick.map_or(0, |last| tick - last);
        let before: u64 = self.cohorts.iter().map(|(_, count)| count).sum();
        let mut leaving = before.saturating_sub(unemployed);
        let mut cohorts: Vec<(u64, u64)> = Vec::new();
        for &(age, count) in &self.cohorts {
            let left = leaving.min(count);
            leaving -= left;
            if left == count {
                continue;
            }
            let age = LONGEST_UNEMPLOYMENT.min(age + passed);
            match cohorts.last_mut() {
                Some(last) if last.0 == age => last.1 += count - left,
                _ => cohorts.push((age, count - left)),
            }
        }
        if unemployed > before {
            cohorts.push((0, unemployed - before));
        }
        self.last_tick = Some(tick);
        self.cohorts = cohorts;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_domain::economy::{FirmKind, FirmStatus};

    fn shop(number: u64, health: f64) -> Firm {
        Firm {
            status: FirmStatus::Operating,
            health,
            ..Firm::forming(Number(number), 0, FirmKind::RetailLocal, 0)
        }
    }

    fn everyone(all: u64) -> Workforce {
        Workforce {
            all,
            civic: 0,
            availability: 1.0,
        }
    }

    fn pool(x: usize, residents: [f64; 3]) -> Pool {
        Pool {
            at: Some((x, 0)),
            residents,
        }
    }

    #[test]
    fn healthy_firms_hire_first() {
        let firms = [shop(1, 0.5), shop(2, 0.9)];
        let pools = [pool(3, [1.0, 0.0, 0.0])];
        let clearing = clear(firms.iter(), &pools, |_| Some((0, 0)), everyone(8), 9);
        let [second, first] = [1, 2].map(|number| clearing.firms[&Number(number)]);
        assert!(first.filled.low > 0 && second.filled.low > 0);
        assert_eq!(first.filled.low, first.jobs.low);
        assert_eq!(second.filled.low, 8 - first.jobs.low);
        assert_eq!(first.filled.mid, 0);
        assert_eq!(clearing.report.average_commute_cells, 3.0);
        assert_eq!(clearing.employment.unemployed, 0);
    }

    #[test]
    fn some_jobs_are_too_far() {
        let firms = [shop(1, 0.5)];
        let pools = [pool(41, [0.0, 0.0, 1.0])];
        let clearing = clear(firms.iter(), &pools, |_| Some((0, 0)), everyone(9), 9);
        assert_eq!(clearing.report.out_of_reach_vacancies, 8);
        assert_eq!(clearing.idle, [0, 0, 9]);
        // Nobody knows where the firm is, so everyone gets there.
        let clearing = clear(firms.iter(), &pools, |_| None, everyone(9), 9);
        assert_eq!(clearing.employment.employed, 8);
    }

    #[test]
    fn parts_add_up() {
        assert_eq!(apportion(7, &[0.5, 0.3, 0.2]), [4, 2, 1]);
        assert_eq!(apportion(2, &[1.0, 1.0, 1.0]), [1, 1, 0]);
        assert_eq!(apportion(5, &[0.0, 0.0]), [0, 0]);
    }

    #[test]
    fn those_who_waited_longest_find_work_first() {
        let mut waiting = Unemployment::default();
        waiting.observe(50, 10);
        waiting.observe(100, 13);
        waiting.observe(150, 5);
        assert_eq!(waiting.cohorts, [(100, 2), (50, 3)]);
        waiting.observe(2000, 5);
        assert_eq!(waiting.cohorts, [(1200, 5)]);
        assert_eq!(Unemployment::load(waiting.saved(), 2000), Ok(waiting));
    }
}
