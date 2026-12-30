//! Who works where. People keep their jobs as long as they can. Others take jobs that need
//! their skills or less, near home first, and those who looked longest are hired first.

use std::collections::{BTreeMap, HashMap};

use prism_domain::economy::Employment;
use serde::Serialize;

use crate::economy::firms::Firm;
use crate::economy::names::FirmNumber;
use crate::economy::sectors::{Occupation, Occupations, SKILLS};
use crate::people::{Education, Job};

/// Nobody goes further to work, in cells.
const LONGEST_COMMUTE: u64 = 40;

/// Somebody who works or looks for work.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worker {
    /// Column and row of their home. Those who have none are near everything.
    pub home: Option<Place>,
    pub skill: Education,
    /// From 0 to 1. They get to work if a larger share of all can.
    pub reach: f64,
    pub job: Option<Job>,
    /// The tick when they began this job, or to look for one.
    pub since: u64,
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
    pub firms: BTreeMap<FirmNumber, Hiring>,
    /// Workers without work, by skill.
    pub idle: [u64; SKILLS],
    /// What everyone does now, in the order of the workers.
    pub jobs: Vec<Option<Job>>,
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

/// Column and row.
type Place = (usize, usize);

/// A firm that looks for workers.
#[derive(Clone)]
struct Search {
    number: FirmNumber,
    health: f64,
    occupation: Occupation,
    jobs: [u64; SKILLS],
    filled: [u64; SKILLS],
    overqualified: u64,
    commute: u64,
    place: Option<Place>,
}

impl Search {
    fn new(firm: &Firm, places: u32, place: Option<Place>) -> Self {
        let profile = firm.profile();
        let split = apportion(u64::from(places), &profile.skills);
        Self {
            number: firm.number,
            health: firm.health,
            occupation: profile.occupation(),
            jobs: [split[0], split[1], split[2]],
            filled: [0; SKILLS],
            overqualified: 0,
            commute: 0,
            place,
        }
    }
}

/// Everyone who works or looks for work. It lets the market be cleared for other firms
/// without looking at everyone again.
pub struct Workers {
    list: Vec<Worker>,
    /// What each can do, with what they learned at a college.
    skills: Vec<usize>,
    /// Whether each gets to work today.
    present: Vec<bool>,
    /// Where in the list everyone is. Who began a job, or to look for one, first is first.
    by_time: Vec<u32>,
    /// Where people live, and which of these homes each has.
    homes: Vec<Option<Place>>,
    home_of: Vec<u32>,
    /// How many of those who get to work learned at a college.
    graduates: u64,
}

impl Workers {
    /// `availability` is the share that can get to work today. `graduates` is how many of
    /// all learned a trade, and how many have a degree.
    pub fn new(list: Vec<Worker>, availability: f64, graduates: [f64; 2]) -> Self {
        let present: Vec<_> = list.iter().map(|it| it.reach < availability).collect();
        let mut skills: Vec<_> = list.iter().map(|it| it.skill as usize).collect();
        let graduates = promote(&mut skills, graduates);
        let graduates = graduates.into_iter().filter(|&at| present[at]).count() as u64;
        let mut by_time: Vec<_> = (0..list.len() as u32).collect();
        by_time.sort_by_key(|&at| list[at as usize].since);
        let mut known = HashMap::new();
        let mut homes = Vec::new();
        let home_of = list.iter().map(|worker| {
            *known.entry(worker.home).or_insert_with(|| {
                homes.push(worker.home);
                homes.len() as u32 - 1
            })
        });
        Self {
            home_of: home_of.collect(),
            homes,
            skills,
            present,
            by_time,
            graduates,
            list,
        }
    }

    /// Those who work or look for work.
    fn count(&self) -> u64 {
        self.list.len() as u64
    }
}

/// Counts graduates among those with the next higher skill: first who has a degree, so that
/// nobody has both. Always the first ones, so that they stay the same. Returns who they are.
fn promote(skills: &mut [usize], graduates: [f64; 2]) -> Vec<usize> {
    let mut promoted = Vec::new();
    for skill in [1, 0] {
        let before = promoted.len();
        let able = (0..skills.len()).filter(|&at| skills[at] == skill);
        promoted.extend(able.take(graduates[skill].floor() as usize));
        for &at in &promoted[before..] {
            skills[at] += 1;
        }
    }
    promoted
}

fn distance(from: Option<Place>, to: Option<Place>) -> u64 {
    match (from, to) {
        (Some(a), Some(b)) => (a.0.abs_diff(b.0) + a.1.abs_diff(b.1)) as u64,
        _ => 0,
    }
}

/// Homes and how far they are.
type Nearest = Vec<(u32, u64)>;

/// Where firms find people without work. Firms only ever hire them, so homes where nobody
/// looked for work at first never matter.
#[derive(Default)]
struct Near {
    /// Homes with somebody of each skill who looks for work, and where they are.
    homes: [Vec<(u32, Option<Place>)>; SKILLS],
    /// Those from which people come to work at a place, and how far they are. Nearest first.
    known: [HashMap<Option<Place>, Nearest>; SKILLS],
    /// Homes by how far they are, only while they are put in order.
    rings: Vec<Vec<u32>>,
}

impl Near {
    fn new(idle: &Idle, places: &[Option<Place>]) -> Self {
        let of = |skill: usize| {
            let homes = (0..).zip(idle.homes.iter().zip(places));
            let homes = homes.filter(|(_, (idle, _))| idle[skill] > 0);
            homes.map(|(at, (_, &place))| (at, place)).collect()
        };
        Self {
            homes: [0, 1, 2].map(of),
            ..Self::default()
        }
    }

    fn to(&mut self, place: Option<Place>, skill: usize) -> &[(u32, u64)] {
        let (homes, rings) = (&self.homes[skill], &mut self.rings);
        self.known[skill].entry(place).or_insert_with(|| {
            rings.resize_with(LONGEST_COMMUTE as usize + 1, Vec::new);
            for &(at, home) in homes {
                if let Some(ring) = rings.get_mut(distance(place, home) as usize) {
                    ring.push(at);
                }
            }
            let rings = (0..).zip(rings);
            rings
                .flat_map(|(distance, ring)| ring.drain(..).map(move |at| (at, distance)))
                .collect()
        })
    }
}

/// How many are still without work.
#[derive(Clone)]
struct Idle {
    /// Of each home, by skill.
    homes: Vec<[u32; SKILLS]>,
    all: [u64; SKILLS],
}

impl Search {
    /// Finds somebody a job for their skill, or else one that needs the most of the others.
    fn job_for(&self, skill: usize) -> Option<usize> {
        let mut jobs = (0..=skill).rev();
        jobs.find(|&job| self.filled[job] < self.jobs[job])
    }

    fn take(&mut self, job: usize, worker: usize, count: u64, distance: u64) {
        self.filled[job] += count;
        self.commute += count * distance;
        if worker != job {
            self.overqualified += count;
        }
    }

    /// Hires people with one skill for jobs that need another. `hired` gets the number of
    /// the firm, the home, the skill and how many come from there.
    fn hire(
        &mut self,
        job: usize,
        worker: usize,
        idle: &mut Idle,
        near: &mut Near,
        hired: &mut impl FnMut(FirmNumber, usize, usize, u32),
    ) {
        if self.filled[job] == self.jobs[job] || idle.all[worker] == 0 {
            return;
        }
        for &(home, distance) in near.to(self.place, worker) {
            let here = &mut idle.homes[home as usize][worker];
            if *here == 0 {
                continue;
            }
            let open = self.jobs[job] - self.filled[job];
            let taken = open.min(u64::from(*here));
            *here -= taken as u32;
            idle.all[worker] -= taken;
            self.take(job, worker, taken, distance);
            hired(self.number, home as usize, worker, taken as u32);
            if taken == open || idle.all[worker] == 0 {
                return;
            }
        }
    }

    /// Hires those with just the skills that jobs need.
    fn hire_skilled(
        &mut self,
        idle: &mut Idle,
        near: &mut Near,
        hired: &mut impl FnMut(FirmNumber, usize, usize, u32),
    ) {
        for skill in 0..SKILLS {
            self.hire(skill, skill, idle, near, hired);
        }
    }

    /// Hires those who could do more, once all firms had a chance to hire them for that.
    fn hire_overqualified(
        &mut self,
        idle: &mut Idle,
        near: &mut Near,
        hired: &mut impl FnMut(FirmNumber, usize, usize, u32),
    ) {
        for skill in 0..SKILLS {
            for better in skill + 1..SKILLS {
                self.hire(skill, better, idle, near, hired);
            }
        }
    }
}

/// The market when everyone who can has kept their job, before anyone is hired.
struct Market {
    /// Healthy firms first.
    searches: Vec<Search>,
    idle: Idle,
    /// In the order of the workers.
    jobs: Vec<Option<Job>>,
    /// How many work for the city.
    civic: u64,
}

impl Market {
    /// The city has `civic` jobs. `place` gives the column and row of a firm, and `places`
    /// how many it wants to hire.
    fn new<'a>(
        firms: impl Iterator<Item = &'a Firm>,
        workers: &Workers,
        civic: u64,
        place: impl Fn(&Firm) -> Option<Place>,
        places: impl Fn(&Firm) -> u32,
    ) -> Self {
        let firms = firms.filter(|firm| firm.is_open());
        let searches = firms.map(|firm| Search::new(firm, places(firm), place(firm)));
        let mut searches: Vec<_> = searches.collect();
        searches.sort_by(|a, b| b.health.total_cmp(&a.health));
        let by_number: HashMap<_, _> = searches
            .iter()
            .enumerate()
            .map(|(at, search)| (search.number.get(), at))
            .collect();

        let mut jobs = vec![None; workers.list.len()];
        let mut civic_left = civic;
        // Everyone who can keeps their job. Who came last goes first.
        for &at in &workers.by_time {
            let at = at as usize;
            let worker = &workers.list[at];
            match worker.job {
                // The city finds something to do for those who cannot come.
                Some(Job::City) if civic_left > 0 => {
                    civic_left -= 1;
                    jobs[at] = worker.job;
                }
                Some(Job::Firm(number)) if workers.present[at] => {
                    let Some(&search) = by_number.get(&number) else {
                        continue;
                    };
                    let search = &mut searches[search];
                    let way = distance(worker.home, search.place);
                    let skill = workers.skills[at];
                    if let Some(job) = search.job_for(skill).filter(|_| way <= LONGEST_COMMUTE) {
                        search.take(job, skill, 1, way);
                        jobs[at] = worker.job;
                    }
                }
                _ => {}
            }
        }
        for &at in &workers.by_time {
            if civic_left == 0 {
                break;
            }
            let job = &mut jobs[at as usize];
            if job.is_none() {
                *job = Some(Job::City);
                civic_left -= 1;
            }
        }

        let mut idle = Idle {
            homes: vec![[0; SKILLS]; workers.homes.len()],
            all: [0; SKILLS],
        };
        for (at, job) in jobs.iter().enumerate() {
            if job.is_none() && workers.present[at] {
                let (home, skill) = (workers.home_of[at], workers.skills[at]);
                idle.homes[home as usize][skill] += 1;
                idle.all[skill] += 1;
            }
        }
        Self {
            searches,
            idle,
            jobs,
            civic: civic - civic_left,
        }
    }

    /// Before firms hire as many as they have places for. See `clear`.
    fn open<'a>(
        firms: impl Iterator<Item = &'a Firm>,
        workers: &Workers,
        civic: u64,
        place: impl Fn(&Firm) -> Option<Place>,
    ) -> Self {
        Self::new(firms, workers, civic, place, |firm| firm.job_capacity)
    }

    /// Fills all jobs that can be filled. Who looked longest is hired first.
    fn hire(&mut self, workers: &Workers) {
        let near = &mut Near::new(&self.idle, &workers.homes);
        // Of each home, by skill. Who looked longest is last.
        let mut waiting = vec![<[Vec<u32>; SKILLS]>::default(); workers.homes.len()];
        for &at in workers.by_time.iter().rev() {
            let worker = at as usize;
            if self.jobs[worker].is_none() && workers.present[worker] {
                let (home, skill) = (workers.home_of[worker], workers.skills[worker]);
                waiting[home as usize][skill].push(at);
            }
        }
        let jobs = &mut self.jobs;
        let mut hired = |firm: FirmNumber, home: usize, skill: usize, count: u32| {
            let waiting = &mut waiting[home][skill];
            for at in waiting.drain(waiting.len() - count as usize..) {
                jobs[at as usize] = Some(Job::Firm(firm.get()));
            }
        };
        for search in &mut self.searches {
            search.hire_skilled(&mut self.idle, near, &mut hired);
        }
        for search in &mut self.searches {
            search.hire_overqualified(&mut self.idle, near, &mut hired);
        }
    }
}

/// Tells how many people have no work while one firm after another opens, without looking at
/// everyone again.
pub struct Openings {
    near: Near,
    /// Before anyone is hired.
    before: Market,
    /// The first of the firms, after they hired those with just the right skills.
    after: Vec<Search>,
    idle: Idle,
}

impl Openings {
    /// See `clear`.
    pub fn new<'a>(
        firms: impl Iterator<Item = &'a Firm>,
        workers: &Workers,
        civic: u64,
        place: impl Fn(&Firm) -> Option<Place>,
    ) -> Self {
        let before = Market::open(firms, workers, civic, place);
        Self {
            near: Near::new(&before.idle, &workers.homes),
            after: Vec::new(),
            idle: before.idle.clone(),
            before,
        }
    }

    /// Lets another firm look for workers, as if it had always been there.
    pub fn add(&mut self, firm: &Firm, place: Option<Place>) {
        let search = Search::new(firm, firm.job_capacity, place);
        let is_before = |it: &Search| {
            let order = search.health.total_cmp(&it.health);
            order.then(it.number.cmp(&search.number)).is_lt()
        };
        let at = self.before.searches.partition_point(is_before);
        self.before.searches.insert(at, search);
        // Firms after it may get others now.
        if at < self.after.len() {
            self.after.clear();
            self.idle.clone_from(&self.before.idle);
        }
    }

    /// How many would find no work, by skill.
    pub fn idle(&mut self) -> [u64; SKILLS] {
        let near = &mut self.near;
        let hired = &mut |_, _, _, _| {};
        for search in &self.before.searches[self.after.len()..] {
            let mut search = search.clone();
            search.hire_skilled(&mut self.idle, near, hired);
            self.after.push(search);
        }
        let mut idle = self.idle.clone();
        for search in self.after.iter().filter(|it| it.filled != it.jobs) {
            if idle.all[1..] == [0; SKILLS - 1] {
                break;
            }
            search.clone().hire_overqualified(&mut idle, near, hired);
        }
        idle.all
    }
}

/// Finds people for the jobs that firms and the city filled already, when nobody knows who
/// has them.
pub(crate) fn fill<'a>(
    firms: impl Iterator<Item = &'a Firm>,
    list: Vec<Worker>,
    civic: u64,
    place: impl Fn(&Firm) -> Option<Place>,
) -> Vec<Option<Job>> {
    let workers = Workers::new(list, f64::INFINITY, [0.0; 2]);
    let mut market = Market::new(firms, &workers, civic, place, |firm| firm.filled_jobs);
    market.hire(&workers);
    market.jobs
}

/// Fills all jobs that can be filled, of which the city has `civic`, and reports on it.
/// `place` gives the column and row of a firm.
pub fn clear<'a>(
    firms: impl Iterator<Item = &'a Firm>,
    workers: &Workers,
    civic: u64,
    place: impl Fn(&Firm) -> Option<Place>,
    tick: u64,
) -> Clearing {
    let mut market = Market::open(firms, workers, civic, place);
    market.hire(workers);
    let Market {
        searches,
        idle: Idle { all: idle, .. },
        jobs: all_jobs,
        civic,
    } = market;
    let mut supply = [0; SKILLS];
    for (at, job) in all_jobs.iter().enumerate() {
        if workers.present[at] && *job != Some(Job::City) {
            supply[workers.skills[at]] += 1;
        }
    }
    let present = workers.present.iter().filter(|&&it| it).count() as u64;
    let graduates = average(workers.graduates, present);
    let jobs: u64 = searches.iter().flat_map(|search| search.jobs).sum();
    let mut missing = [0; SKILLS];
    let mut out_of_reach = 0;
    let mut by_occupation = Occupations::default();
    let mut hirings = BTreeMap::new();
    for search in &searches {
        let hired: u64 = search.filled.iter().sum();
        by_occupation.add(search.occupation, hired);
        for skill in 0..SKILLS {
            let open = search.jobs[skill] - search.filled[skill];
            if idle[skill..].iter().any(|&idle| idle > 0) {
                out_of_reach += open;
            } else {
                missing[skill] += open;
            }
        }
        hirings.insert(
            search.number,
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
    let total_jobs = jobs + civic;
    let employed = hired + civic;
    let unemployed = workers.count() - employed;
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
            workforce: workers.count(),
            total_jobs,
            employed,
            unemployed,
            vacancies: total_jobs - employed,
            unemployment_rate: average(unemployed, workers.count()),
        },
        firms: hirings,
        idle,
        jobs: all_jobs,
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

#[cfg(test)]
mod tests {
    use super::*;
    use prism_domain::economy::{FirmKind, FirmStatus};

    fn shop(number: u64, health: f64) -> Firm {
        Firm {
            status: FirmStatus::Operating,
            health,
            ..Firm::forming(FirmNumber::new(number), 0, FirmKind::RetailLocal, 0)
        }
    }

    /// Everyone lives in the same row, in these columns.
    fn worker(x: usize, skill: Education) -> Worker {
        Worker {
            home: Some((x, 0)),
            skill,
            reach: 0.5,
            job: None,
            since: 0,
        }
    }

    /// Clears the market. Everyone takes the jobs that they found.
    fn market(
        firms: &[Firm],
        people: &mut [Worker],
        civic: u64,
        place: impl Fn(&Firm) -> Option<Place>,
    ) -> Clearing {
        let workers = Workers::new(people.to_vec(), 1.0, [0.0; 2]);
        let clearing = clear(firms.iter(), &workers, civic, &place, 9);
        let new = || Workers::new(people.to_vec(), 1.0, [0.0; 2]);
        let mut all = Openings::new(firms.iter(), &new(), civic, &place);
        assert_eq!(all.idle(), clearing.idle);
        // Nothing is left over from one time to the next.
        let again = clear(firms.iter(), &workers, civic, &place, 9);
        assert_eq!(again, clearing);
        for (worker, &job) in people.iter_mut().zip(&clearing.jobs) {
            worker.job = job;
        }
        clearing
    }

    #[test]
    fn healthy_firms_hire_first() {
        let firms = [shop(1, 0.5), shop(2, 0.9)];
        let mut people = [worker(3, Education::Basic); 8];
        let clearing = market(&firms, &mut people, 0, |_| Some((0, 0)));
        let [second, first] = [1, 2].map(|number| clearing.firms[&FirmNumber::new(number)]);
        assert!(first.filled.low > 0 && second.filled.low > 0);
        assert_eq!(first.filled.low, first.jobs.low);
        assert_eq!(second.filled.low, 8 - first.jobs.low);
        assert_eq!(first.filled.mid, 0);
        assert_eq!(clearing.report.average_commute_cells, 3.0);
        assert_eq!(clearing.employment.unemployed, 0);
    }

    #[test]
    fn people_keep_their_jobs_when_others_live_nearer() {
        let firms = [shop(1, 0.5)];
        let mut people = vec![worker(30, Education::Tertiary); 8];
        market(&firms, &mut people, 0, |_| Some((0, 0)));
        assert!(people.iter().all(|it| it.job == Some(Job::Firm(1))));
        people.extend([worker(1, Education::Tertiary); 8]);
        let clearing = market(&firms, &mut people, 0, |_| Some((0, 0)));
        assert!(people[..8].iter().all(|it| it.job == Some(Job::Firm(1))));
        assert_eq!(clearing.idle, [0, 0, 8]);
        // Without the firm, everyone looks again.
        market(&[], &mut people, 0, |_| None);
        assert!(people.iter().all(|it| it.job.is_none()));
    }

    #[test]
    fn who_came_last_goes_first_and_who_waited_longest_is_hired_first() {
        let mut people: Vec<_> = (0..12)
            .map(|since| Worker {
                since,
                ..worker(1, Education::Tertiary)
            })
            .collect();
        market(&[shop(1, 0.5)], &mut people, 0, |_| None);
        let at_work = |people: &[Worker]| people.iter().filter(|it| it.job.is_some()).count();
        assert_eq!((at_work(&people[..8]), at_work(&people)), (8, 8));
        let smaller = Firm {
            job_capacity: 3,
            ..shop(1, 0.5)
        };
        market(&[smaller], &mut people, 0, |_| None);
        assert_eq!((at_work(&people[..3]), at_work(&people)), (3, 3));
    }

    #[test]
    fn the_city_hires_as_many_as_it_needs() {
        let mut people = [worker(1, Education::Basic); 5];
        let clearing = market(&[], &mut people, 3, |_| None);
        assert_eq!(clearing.employment.employed, 3);
        assert_eq!(market(&[], &mut people, 9, |_| None).employment.employed, 5);
        assert_eq!(market(&[], &mut people, 1, |_| None).employment.employed, 1);
    }

    #[test]
    fn firms_that_open_one_after_another_hire_as_if_they_had_always_been_there() {
        use Education::{Basic, Secondary, Tertiary};
        let skills = [Tertiary, Basic, Tertiary, Secondary, Basic];
        let people: Vec<_> = (0..60)
            .map(|at| Worker {
                job: (at % 7 == 0).then_some(Job::Firm(1)),
                ..worker(at * 13 % 60, skills[at % 5])
            })
            .collect();
        let place = |firm: &Firm| Some((firm.number.get() as usize * 17 % 60, 0));
        let new = || Workers::new(people.clone(), 1.0, [0.0; 2]);
        // Some come after all others, and some before.
        let firms = [0.5, 0.7, 0.7, 0.7, 0.9, 0.2, 0.7, 0.9, 0.1];
        let firms: Vec<_> = (1..).zip(firms).map(|(at, it)| shop(at, it)).collect();
        let mut openings = Openings::new(firms[..1].iter(), &new(), 2, place);
        for open in 1..=firms.len() {
            let all = clear(firms[..open].iter(), &new(), 2, place, 9);
            assert_eq!(openings.idle(), all.idle, "{open}");
            if let Some(next) = firms.get(open) {
                openings.add(next, place(next));
            }
        }
        assert_eq!(openings.idle()[1..], [0, 0]);
    }

    #[test]
    fn some_jobs_are_too_far() {
        let firms = [shop(1, 0.5)];
        let mut people = [worker(41, Education::Tertiary); 9];
        let clearing = market(&firms, &mut people, 0, |_| Some((0, 0)));
        assert_eq!(clearing.report.out_of_reach_vacancies, 8);
        assert_eq!(clearing.idle, [0, 0, 9]);
        // Nobody knows where the firm is, so everyone gets there.
        let clearing = market(&firms, &mut people, 0, |_| None);
        assert_eq!(clearing.employment.employed, 8);
    }

    #[test]
    fn graduates_count_among_the_more_skilled() {
        use Education::{Basic, Secondary};
        let mut people = vec![worker(0, Basic); 16];
        people.extend([worker(1, Secondary); 4]);
        for person in people.iter_mut().step_by(2) {
            person.reach = 0.0;
        }
        let of = |graduates| {
            let workers = Workers::new(people.clone(), 0.5, graduates);
            let count = |skill| workers.skills.iter().filter(|&&it| it == skill).count();
            ([count(0), count(1), count(2)], workers.graduates)
        };
        assert_eq!(of([0.0, 0.0]), ([16, 4, 0], 0));
        // Half of them can get to work.
        assert_eq!(of([8.0, 0.0]), ([8, 12, 0], 4));
        assert_eq!(of([0.0, 2.0]), ([16, 2, 2], 1));
        assert_eq!(of([99.0, 99.0]), ([0, 16, 4], 10), "nobody learns twice");
    }

    #[test]
    fn parts_add_up() {
        assert_eq!(apportion(7, &[0.5, 0.3, 0.2]), [4, 2, 1]);
        assert_eq!(apportion(2, &[1.0, 1.0, 1.0]), [1, 1, 0]);
        assert_eq!(apportion(5, &[0.0, 0.0]), [0, 0]);
    }
}
