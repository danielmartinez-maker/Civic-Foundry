//! Who works where. People take jobs that need their skills or less, near home first.

use std::collections::{BTreeMap, HashMap};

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
    /// The share of all who could work that learned at a college, from 0 to 1.
    pub graduates: f64,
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

/// The share of residents who work or look for work.
pub const WORKING: f64 = 0.5;

/// How many of a population those are.
pub fn workforce(population: f64) -> u64 {
    (population * WORKING).floor() as u64
}

/// A firm that looks for workers.
struct Search<'a> {
    firm: &'a Firm,
    jobs: [u64; SKILLS],
    filled: [u64; SKILLS],
    overqualified: u64,
    commute: u64,
    place: Option<Place>,
}

/// Column and row.
type Place = (usize, usize);

/// Everyone who looks for work, by where they live. It lets the market be cleared for other
/// firms without looking for the way to work again.
pub struct Workers {
    /// None is near everything.
    homes: Vec<Option<Place>>,
    /// Of each home, by skill.
    counts: Vec<[u64; SKILLS]>,
    /// How many of them learned at a college.
    graduates: u64,
    /// The homes from which people come to work at a place, and how far they are. Nearest
    /// first.
    near: HashMap<Option<Place>, Vec<(usize, u64)>>,
}

impl Workers {
    /// `pools` must be in the order of their names. `graduates` is how many of the whole
    /// workforce learned a trade, and how many have a degree.
    pub fn new(pools: &[Pool], workforce: Workforce, graduates: [f64; 2]) -> Self {
        let willing = (workforce.all as f64 * workforce.availability).floor() as u64;
        let available = willing.min(workforce.all - workforce.civic);
        let is_inhabited = |pool: &&Pool| pool.residents.iter().fold(0.0, |sum, it| sum + it) > 0.0;
        let mut pools: Vec<_> = pools.iter().filter(is_inhabited).copied().collect();
        if pools.is_empty() {
            pools.push(Pool {
                at: None,
                residents: USUAL_SKILLS,
            });
        }
        let shares: Vec<_> = pools.iter().flat_map(|pool| pool.residents).collect();
        let counts = apportion(available, &shares);
        let mut counts = counts.as_chunks::<SKILLS>().0.to_vec();
        let graduates = graduates.map(|it| it * average(available, workforce.all));
        Self {
            homes: pools.iter().map(|pool| pool.at).collect(),
            graduates: promote(&mut counts, graduates),
            counts,
            near: HashMap::new(),
        }
    }
}

/// Counts graduates among those with the next higher skill: first who has a degree, so that
/// nobody has both. Returns how many there are.
fn promote(counts: &mut [[u64; SKILLS]], graduates: [f64; 2]) -> u64 {
    let mut promoted = 0;
    for skill in [1, 0] {
        let able: Vec<_> = counts.iter().map(|it| it[skill] as f64).collect();
        let all: u64 = counts.iter().map(|it| it[skill]).sum();
        let count = (graduates[skill].floor() as u64).min(all);
        for (home, count) in counts.iter_mut().zip(apportion(count, &able)) {
            home[skill] -= count;
            home[skill + 1] += count;
        }
        promoted += count;
    }
    promoted
}

fn near(homes: &[Option<Place>], place: Option<Place>) -> Vec<(usize, u64)> {
    let distance = |home: &Option<Place>| match (place, *home) {
        (Some(a), Some(b)) => (a.0.abs_diff(b.0) + a.1.abs_diff(b.1)) as u64,
        _ => 0,
    };
    let mut near: Vec<_> = homes.iter().map(distance).enumerate().collect();
    near.retain(|&(_, distance)| distance <= LONGEST_COMMUTE);
    near.sort_by_key(|&(_, distance)| distance);
    near
}

/// Those who are still without work.
struct Idle {
    /// Of each home, by skill.
    counts: Vec<[u64; SKILLS]>,
    all: [u64; SKILLS],
}

impl Search<'_> {
    fn hire(&mut self, job: usize, worker: usize, idle: &mut Idle, workers: &mut Workers) {
        let mut open = self.jobs[job] - self.filled[job];
        if open == 0 || idle.all[worker] == 0 {
            return;
        }
        let Workers {
            homes, near: known, ..
        } = workers;
        let near = known
            .entry(self.place)
            .or_insert_with(|| near(homes, self.place));
        for &(home, distance) in &*near {
            let here = &mut idle.counts[home][worker];
            let taken = open.min(*here);
            *here -= taken;
            idle.all[worker] -= taken;
            open -= taken;
            self.filled[job] += taken;
            self.commute += taken * distance;
            if worker != job {
                self.overqualified += taken;
            }
            if open == 0 {
                return;
            }
        }
    }
}

/// Fills the jobs of open firms, healthy ones first. `place` gives the column and row of a
/// firm. Returns the firms with whom they hired, and who is left.
fn hire<'a>(
    firms: impl Iterator<Item = &'a Firm>,
    workers: &mut Workers,
    place: impl Fn(&Firm) -> Option<Place>,
) -> (Vec<Search<'a>>, Idle) {
    let mut firms: Vec<_> = firms.filter(|firm| firm.is_open()).collect();
    firms.sort_by(|a, b| b.health.total_cmp(&a.health));
    let mut idle = Idle {
        counts: workers.counts.clone(),
        all: by_skill(&workers.counts),
    };
    let searches = firms.into_iter().map(|firm| {
        let split = apportion(u64::from(firm.job_capacity), &firm.profile().skills);
        Search {
            firm,
            jobs: [split[0], split[1], split[2]],
            filled: [0; SKILLS],
            overqualified: 0,
            commute: 0,
            place: place(firm),
        }
    });
    let mut searches: Vec<_> = searches.collect();
    for search in &mut searches {
        for skill in 0..SKILLS {
            search.hire(skill, skill, &mut idle, workers);
        }
    }
    for search in &mut searches {
        for skill in 0..SKILLS {
            for better in skill + 1..SKILLS {
                search.hire(skill, better, &mut idle, workers);
            }
        }
    }
    (searches, idle)
}

/// How many would find no work, by skill. See `clear`.
pub fn idle<'a>(
    firms: impl Iterator<Item = &'a Firm>,
    workers: &mut Workers,
    place: impl Fn(&Firm) -> Option<Place>,
) -> [u64; SKILLS] {
    hire(firms, workers, place).1.all
}

/// Fills all jobs that can be filled, and reports on it. `place` gives the column and row of
/// a firm.
pub fn clear<'a>(
    firms: impl Iterator<Item = &'a Firm>,
    workers: &mut Workers,
    place: impl Fn(&Firm) -> Option<Place>,
    workforce: Workforce,
    tick: u64,
) -> Clearing {
    let supply = by_skill(&workers.counts);
    let graduates = average(workers.graduates, supply.iter().sum());
    let (searches, Idle { all: idle, .. }) = hire(firms, workers, place);
    let jobs = searches
        .iter()
        .map(|search| u64::from(search.firm.job_capacity));
    let jobs: u64 = jobs.sum();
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
        graduates,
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

    fn market(
        firms: &[Firm],
        pools: &[Pool],
        place: impl Fn(&Firm) -> Option<Place>,
        people: u64,
    ) -> Clearing {
        let everyone = Workforce {
            all: people,
            civic: 0,
            availability: 1.0,
        };
        let mut workers = Workers::new(pools, everyone, [0.0; 2]);
        let clearing = clear(firms.iter(), &mut workers, &place, everyone, 9);
        assert_eq!(idle(firms.iter(), &mut workers, &place), clearing.idle);
        // Nothing is left over from one time to the next.
        assert_eq!(
            clear(firms.iter(), &mut workers, &place, everyone, 9),
            clearing
        );
        clearing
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
        let clearing = market(&firms, &pools, |_| Some((0, 0)), 8);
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
        let clearing = market(&firms, &pools, |_| Some((0, 0)), 9);
        assert_eq!(clearing.report.out_of_reach_vacancies, 8);
        assert_eq!(clearing.idle, [0, 0, 9]);
        // Nobody knows where the firm is, so everyone gets there.
        let clearing = market(&firms, &pools, |_| None, 9);
        assert_eq!(clearing.employment.employed, 8);
    }

    #[test]
    fn graduates_count_among_the_more_skilled() {
        let everyone = Workforce {
            all: 20,
            civic: 0,
            availability: 0.5,
        };
        let pools = [pool(0, [6.0, 0.0, 0.0]), pool(1, [2.0, 2.0, 0.0])];
        let of = |graduates| {
            let workers = Workers::new(&pools, everyone, graduates);
            (by_skill(&workers.counts), workers.graduates)
        };
        assert_eq!(of([0.0, 0.0]), ([8, 2, 0], 0));
        // Half of them can get to work.
        assert_eq!(of([8.0, 0.0]), ([4, 6, 0], 4));
        assert_eq!(of([0.0, 2.0]), ([8, 1, 1], 1));
        assert_eq!(of([99.0, 99.0]), ([0, 8, 2], 10), "nobody learns twice");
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
