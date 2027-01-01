//! Who works where. People keep their jobs as long as they can. Others take jobs that need
//! their skills or less: of all who look for work and all jobs that are open, those come together
//! first that are nearest to each other, and firms in good health are ahead by a few streets. Of
//! people from the same home, those who looked longest are hired first. See `matching`.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::mem;
use std::sync::{LazyLock, Mutex, PoisonError};

use prism_domain::economy::Employment;
use prism_world::js_math::clamp01;
use serde::Serialize;

use crate::economy::firms::Firm;
use crate::economy::names::FirmNumber;
use crate::economy::sectors::{Occupation, Occupations, SKILLS};
use crate::ecs::Workers as Cores;
use crate::matching::{match_all, match_from};
use crate::people::{Education, Job};

/// Nobody goes further to work, in cells.
const LONGEST_COMMUTE: u64 = 40;
/// People pass so many cells to work for a firm in perfect health instead of one that is about
/// to close.
const WORTH_OF_HEALTH: f64 = 20.0;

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

/// Why people find no work. Each counts once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WithoutWork {
    /// They could do jobs that are still open, but those are too far away.
    pub too_far: u64,
    /// All jobs that are still open need more skills.
    pub unskilled: u64,
    /// All jobs are taken.
    pub no_jobs: u64,
}

impl WithoutWork {
    /// From those without work and the jobs that are still open, by skill.
    fn of(idle: [u64; SKILLS], open: [u64; SKILLS]) -> Self {
        let mut result = Self::default();
        for (skill, idle) in idle.into_iter().enumerate() {
            // Whoever could do a job within reach would have it.
            let why = if open[..=skill].iter().any(|&it| it > 0) {
                &mut result.too_far
            } else if open.iter().any(|&it| it > 0) {
                &mut result.unskilled
            } else {
                &mut result.no_jobs
            };
            *why += idle;
        }
        result
    }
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
    pub without_work: WithoutWork,
    pub overqualified: u64,
    pub average_commute_cells: f64,
    pub by_occupation: Occupations,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clearing {
    pub report: LaborReport,
    pub employment: Employment,
    pub firms: HashMap<FirmNumber, Hiring>,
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
    /// Which of two firms people choose if both are just as good for them.
    fn order(&self, other: &Self) -> Ordering {
        let by_health = other.health.total_cmp(&self.health);
        by_health.then(self.number.cmp(&other.number))
    }

    fn new(firm: &Firm, places: u32, place: Option<Place>) -> Self {
        let profile = firm.profile();
        let split = apportion(u64::from(places), &profile.skills);
        Self {
            number: firm.number,
            health: firm.health,
            occupation: profile.occupation(),
            jobs: split,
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
        // By row and column, and then those who are nowhere. None yet are `u32::MAX`.
        let known = || list.iter().filter_map(|it| it.home);
        let width = known().map(|it| it.0 + 1).max().unwrap_or(0);
        let height = known().map(|it| it.1 + 1).max().unwrap_or(0);
        let mut known = vec![u32::MAX; width * height + 1];
        let mut homes = Vec::new();
        let home_of = list.iter().map(|worker| {
            let place = worker.home.map(|(column, row)| row * width + column);
            let home = &mut known[place.unwrap_or(width * height)];
            if *home == u32::MAX {
                *home = homes.len() as u32;
                homes.push(worker.home);
            }
            *home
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

/// Cells along the side of a square of the map.
const SQUARE: usize = 8;
/// What an offer is worth is only compared so exactly here, and exactly afterwards.
const ROUGHLY: f32 = 0.01;

/// The least that people of one skill in each home expect of an offer, to find those nearest to
/// a firm who could accept it. An offer is worth less the higher its number is: anybody without
/// work takes all of them, and where nobody has this skill, nobody takes any.
struct Limits {
    /// By row and column.
    cells: Vec<f32>,
    /// The highest number in each square, or more.
    squares: Vec<f32>,
    /// Of those who have no home. They are near everything.
    nowhere: f32,
}

/// Homes on a map. Firms look for people farther and farther out, but no farther than they have
/// to, and pass whole squares where nobody would come.
struct Near {
    width: usize,
    height: usize,
    /// By row and column.
    homes: Vec<u32>,
    places: Vec<Option<Place>>,
    limits: [Limits; SKILLS],
}

impl Near {
    /// `idle` counts people without work by skill and home. A skill that nobody asks for can be
    /// left out.
    fn new(idle: &[Vec<u32>; SKILLS], places: &[Option<Place>]) -> Self {
        let known = || places.iter().copied().flatten();
        let width = known().map(|it| it.0 + 1).max().unwrap_or(0);
        let height = known().map(|it| it.1 + 1).max().unwrap_or(0);
        let mut homes = vec![0; width * height];
        for (home, place) in (0..).zip(places) {
            if let Some((column, row)) = *place {
                homes[row * width + column] = home;
            }
        }
        let squares = width.div_ceil(SQUARE) * height.div_ceil(SQUARE);
        let mut near = Self {
            width,
            height,
            homes,
            places: places.to_vec(),
            limits: [0; SKILLS].map(|_| Limits {
                cells: vec![f32::NEG_INFINITY; width * height],
                squares: vec![f32::NEG_INFINITY; squares],
                nowhere: f32::NEG_INFINITY,
            }),
        };
        for (skill, idle) in idle.iter().enumerate() {
            for (home, _) in idle.iter().enumerate().filter(|it| *it.1 > 0) {
                near.expect(home, skill, f32::INFINITY);
            }
        }
        near
    }

    /// Notes the least that people in a home expect from now on.
    fn expect(&mut self, home: usize, skill: usize, limit: f32) {
        let limits = &mut self.limits[skill];
        match self.places[home] {
            Some((column, row)) => {
                limits.cells[row * self.width + column] = limit;
                let across = self.width.div_ceil(SQUARE);
                let square = &mut limits.squares[row / SQUARE * across + column / SQUARE];
                *square = square.max(limit);
            }
            None => limits.nowhere = limit,
        }
    }

    /// How far the nearest home is where somebody could accept an offer, but at least so far.
    /// Next door it is worth `offer`, and one more for each cell.
    fn find(&mut self, place: Option<Place>, skill: usize, from: u64, offer: f32) -> Option<u64> {
        let limits = &mut self.limits[skill];
        let offer = offer - ROUGHLY;
        let Some((column, row)) = place else {
            return (from == 0).then_some(0);
        };
        if from == 0 && offer <= limits.nowhere {
            return Some(0);
        }
        let from = from as usize;
        let most = LONGEST_COMMUTE as usize;
        let across = self.width.div_ceil(SQUARE);
        let down = self.height.div_ceil(SQUARE);
        let mut best = most + 1;
        for &(columns, rows, least) in AROUND.iter() {
            if least >= best {
                break;
            }
            let square = square_at((column, row), (columns, rows), (across, down));
            let Some((square_column, square_row)) = square else {
                continue;
            };
            let least = (away(square_row, row) + away(square_column, column)).max(from);
            let highest = &mut limits.squares[square_row * across + square_column];
            if least >= best || offer + least as f32 > *highest {
                continue;
            }
            let mut found = f32::NEG_INFINITY;
            let first = square_column * SQUARE;
            let last = (first + SQUARE).min(self.width);
            let first_row = square_row * SQUARE;
            let mut nearest = f32::INFINITY;
            for row_at in first_row..(first_row + SQUARE).min(self.height) {
                let rows = row_at.abs_diff(row) as f32;
                let cells = &limits.cells[row_at * self.width..][first..last];
                // Without branches, as it is done for several cells at a time.
                for (by, &limit) in cells.iter().enumerate() {
                    let columns = (first as i32 + by as i32 - column as i32).abs();
                    let distance = rows + columns as f32;
                    let is_near = (offer + distance <= limit) & (distance >= from as f32);
                    let distance = if is_near { distance } else { f32::INFINITY };
                    nearest = if distance < nearest {
                        distance
                    } else {
                        nearest
                    };
                    found = if limit > found { limit } else { found };
                }
            }
            best = best.min(nearest as usize);
            *highest = found;
        }
        (best <= most).then_some(best as u64)
    }

    /// Finds the homes that are just so many cells from a place, and where somebody could accept
    /// such an offer, in the order of their numbers.
    fn ring(
        &self,
        place: Option<Place>,
        skill: usize,
        distance: u64,
        offer: f32,
        ring: &mut Vec<u32>,
    ) {
        ring.clear();
        let limits = &self.limits[skill];
        let offer = offer + distance as f32 - ROUGHLY;
        let Some((column, row)) = place else {
            let all = (0..).zip(&self.places);
            ring.extend(all.filter_map(|(home, place)| {
                let limit = place.map_or(limits.nowhere, |(column, row)| {
                    limits.cells[row * self.width + column]
                });
                (distance == 0 && offer <= limit).then_some(home)
            }));
            return;
        };
        if distance == 0 && offer <= limits.nowhere {
            let nowhere = (0..).zip(&self.places).find(|(_, place)| place.is_none());
            ring.extend(nowhere.map(|(home, _)| home));
        }
        let distance = distance as usize;
        let mut add = |row: usize, column: usize| {
            let at = row * self.width + column;
            if column < self.width && offer <= limits.cells[at] {
                ring.push(self.homes[at]);
            }
        };
        for row_at in row.saturating_sub(distance)..self.height.min(row + distance + 1) {
            let aside = distance - row_at.abs_diff(row);
            if let Some(left) = column.checked_sub(aside) {
                add(row_at, left);
            }
            if aside > 0 {
                add(row_at, column + aside);
            }
        }
        ring.sort_unstable();
    }
}

/// How far a row or column of squares is from a row or column of cells, at least.
fn away(square: usize, at: usize) -> usize {
    let first = square * SQUARE;
    first.saturating_sub(at) + at.saturating_sub(first + SQUARE - 1)
}

/// Squares around another one, as far as anybody goes to work, by columns and rows. With how far
/// they are from any cell in that one, at least. The nearest first.
static AROUND: LazyLock<Vec<(isize, isize, usize)>> = LazyLock::new(|| {
    let most = LONGEST_COMMUTE as usize;
    let squares = most.div_ceil(SQUARE) as isize;
    let least = |by: isize| match by.unsigned_abs() {
        0 => 0,
        by => (by - 1) * SQUARE + 1,
    };
    let rows = -squares..=squares;
    let all = rows.flat_map(|row| (-squares..=squares).map(move |column| (column, row)));
    let all = all.map(|(column, row)| (column, row, least(column) + least(row)));
    let mut all: Vec<_> = all.filter(|it| it.2 <= most).collect();
    all.sort_by_key(|it| it.2);
    all
});

/// The column and row of a square, if it is on the map.
fn square_at(
    (column, row): Place,
    (columns, rows): (isize, isize),
    (across, down): (usize, usize),
) -> Option<Place> {
    let column = (column / SQUARE).checked_add_signed(columns)?;
    let row = (row / SQUARE).checked_add_signed(rows)?;
    (column < across && row < down).then_some((column, row))
}

/// How many are still without work.
#[derive(Clone, Debug, PartialEq)]
struct Idle {
    /// Of each home, by skill.
    homes: Vec<[u32; SKILLS]>,
    all: [u64; SKILLS],
}

impl Idle {
    /// The same by skill and home.
    fn by_skill(&self) -> [Vec<u32>; SKILLS] {
        [0, 1, 2].map(|skill: usize| self.homes.iter().map(|it| it[skill]).collect())
    }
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

    /// How far people feel that it is, as they prefer firms in good health.
    fn cost(&self, distance: u64) -> f64 {
        distance as f64 + WORTH_OF_HEALTH * (1.0 - clamp01(self.health))
    }
}

/// A firm that still looks for people with one skill.
#[derive(Default)]
struct Looking {
    /// Homes that are all as far away.
    ring: Vec<u32>,
    /// How many of them had nobody left.
    asked: usize,
    /// How far the next ring is, at least.
    next: u64,
}

/// People from one home who start at a firm.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Hired {
    /// The position of the search of the firm.
    search: usize,
    job: usize,
    home: usize,
    worker: usize,
    people: u32,
    distance: u64,
    cost: f64,
}

/// Jobs that need one skill, and people with one skill who do them, in the order in which they
/// come together: first those who have just the right skills, and then those who could do more. The
/// most skilled take the jobs that need most of what they can do.
const ROUNDS: [(usize, usize); 6] = [(0, 0), (1, 1), (2, 2), (1, 2), (0, 1), (0, 2)];

/// The rounds that can go on at the same time, as they are about other jobs and other people.
const AT_ONCE: [&[(usize, usize)]; 3] = [&[(0, 0), (1, 1), (2, 2)], &[(1, 2), (0, 1)], &[(0, 2)]];

/// Jobs that need one skill, and people who have the same or another. See `ROUNDS`.
struct Fair<'a> {
    job: usize,
    worker: usize,
    searches: &'a [Search],
    places: &'a [Option<Place>],
    /// Jobs that nobody has yet, by search and in all.
    open: Vec<u64>,
    all_open: u64,
    /// People without work, by home and in all.
    idle: Vec<u32>,
    all_idle: u64,
    /// Where the jobs are, if people ask for them.
    vacancies: Option<Vacancies>,
    hired: Vec<Hired>,
}

impl<'a> Fair<'a> {
    fn new(
        searches: &'a [Search],
        (job, worker): (usize, usize),
        idle: &Idle,
        places: &'a [Option<Place>],
    ) -> Self {
        let open: Vec<_> = (searches.iter())
            .map(|it| it.jobs[job] - it.filled[job])
            .collect();
        Self {
            job,
            worker,
            searches,
            places,
            all_open: open.iter().sum(),
            open,
            idle: idle.homes.iter().map(|it| it[worker]).collect(),
            all_idle: idle.all[worker],
            vacancies: None,
            hired: Vec::new(),
        }
    }

    /// Chooses who asks for the other side. That does not matter, as both sides agree on which
    /// pairs are better, so the side that is short does: it nearly always gets the first that
    /// it asks for.
    fn prepare(mut self) -> Self {
        if !self.is_over() && self.all_idle <= self.all_open {
            self.vacancies = Some(Vacancies::new(self.searches, &self.open));
        }
        self
    }

    fn is_over(&self) -> bool {
        self.all_open == 0 || self.all_idle == 0
    }

    /// As many from a home as can start at a firm.
    fn hire(&mut self, search: usize, home: usize) {
        let people = self.open[search].min(u64::from(self.idle[home])) as u32;
        if people == 0 {
            return;
        }
        self.open[search] -= u64::from(people);
        self.all_open -= u64::from(people);
        self.idle[home] -= people;
        self.all_idle -= u64::from(people);
        if self.open[search] == 0
            && let Some(vacancies) = &mut self.vacancies
        {
            vacancies.remove(search, self.searches[search].place);
        }
        let distance = distance(self.places[home], self.searches[search].place);
        self.hired.push(Hired {
            search,
            job: self.job,
            home,
            worker: self.worker,
            people,
            distance,
            cost: self.searches[search].cost(distance),
        });
    }

    /// Fills the jobs, those first that are nearest to somebody. `first` has the homes of people
    /// who ask, with the jobs that they ask for first.
    fn fill(mut self, first: Vec<(usize, (f64, usize))>) -> Vec<Hired> {
        if self.is_over() {
            return Vec::new();
        }
        if self.vacancies.is_some() {
            self.people_ask(first)
        } else {
            self.firms_ask()
        }
    }

    /// The best firm for people from a home, and what it costs.
    fn best(&self, home: usize) -> Option<(f64, usize)> {
        if self.idle[home] == 0 || self.is_over() {
            return None;
        }
        let vacancies = self.vacancies.as_ref()?;
        vacancies.best(self.places[home], self.searches, &self.open)
    }

    fn firms_ask(&mut self) -> Vec<Hired> {
        let all = 0..self.searches.len();
        let mut idle = [Vec::new(), Vec::new(), Vec::new()];
        idle[self.worker].clone_from(&self.idle);
        let near = Near::new(&idle, self.places);
        let looking: Vec<_> = all.clone().map(|_| Looking::default()).collect();
        let mut state = (self, near, looking);
        match_all(
            &mut state,
            all,
            |(it, near, looking), at| {
                if it.open[at] == 0 || it.is_over() {
                    return None;
                }
                let search = &it.searches[at];
                let looking = &mut looking[at];
                loop {
                    let left = &looking.ring[looking.asked..];
                    let has_people = |&home: &u32| it.idle[home as usize] > 0;
                    if let Some(skipped) = left.iter().position(has_people) {
                        looking.asked += skipped;
                        break;
                    }
                    // Everyone who is still without work takes any offer.
                    let distance = near.find(search.place, it.worker, looking.next, 0.0)?;
                    near.ring(search.place, it.worker, distance, 0.0, &mut looking.ring);
                    looking.asked = 0;
                    looking.next = distance + 1;
                }
                // Among pairs that cost the same, the healthiest firm comes first.
                Some((search.cost(looking.next - 1), at))
            },
            |(it, near, looking), at, _| {
                let looking = &looking[at];
                let home = looking.ring[looking.asked] as usize;
                it.hire(at, home);
                if it.idle[home] == 0 {
                    near.expect(home, it.worker, f32::NEG_INFINITY);
                }
            },
        );
        mem::take(&mut state.0.hired)
    }

    fn people_ask(&mut self, first: Vec<(usize, (f64, usize))>) -> Vec<Hired> {
        match_from(
            self,
            first,
            |it, home| it.best(home),
            |it, home, at| it.hire(at, home),
        );
        mem::take(&mut self.hired)
    }
}

/// A firm on the map that has open jobs of some skill.
#[derive(Clone, Copy)]
struct Vacancy {
    place: Place,
    /// What it costs next door.
    cost: f64,
    search: usize,
}

/// Firms with open jobs of some skill, by squares of the map.
struct Vacancies {
    across: usize,
    down: usize,
    squares: Vec<Vec<Vacancy>>,
    /// The least that a firm in each square costs next door, or less.
    least: Vec<f64>,
    /// Firms that are nowhere, the best first. They are near everyone.
    nowhere: Vec<usize>,
}

impl Vacancies {
    fn new(searches: &[Search], open: &[u64]) -> Self {
        let known = || searches.iter().filter_map(|it| it.place);
        let across = known().map(|it| it.0 / SQUARE + 1).max().unwrap_or(0);
        let down = known().map(|it| it.1 / SQUARE + 1).max().unwrap_or(0);
        let mut vacancies = Self {
            across,
            down,
            squares: vec![Vec::new(); across * down],
            least: vec![f64::INFINITY; across * down],
            nowhere: Vec::new(),
        };
        for (at, search) in searches.iter().enumerate() {
            if open[at] == 0 {
                continue;
            }
            let Some(place) = search.place else {
                vacancies.nowhere.push(at);
                continue;
            };
            let square = place.1 / SQUARE * across + place.0 / SQUARE;
            let cost = search.cost(0);
            vacancies.squares[square].push(Vacancy {
                place,
                cost,
                search: at,
            });
            vacancies.least[square] = vacancies.least[square].min(cost);
        }
        vacancies
    }

    /// Forgets a firm that has no open jobs any more.
    fn remove(&mut self, search: usize, place: Option<Place>) {
        match place {
            Some((column, row)) => {
                let square = row / SQUARE * self.across + column / SQUARE;
                self.squares[square].retain(|it| it.search != search);
            }
            None => self.nowhere.retain(|&it| it != search),
        }
    }

    /// The firm that costs the least from a home, and what it costs. Among equal ones the first.
    fn best(&self, home: Option<Place>, searches: &[Search], open: &[u64]) -> Option<(f64, usize)> {
        let Some((column, row)) = home else {
            // Everything is next door, and healthy firms come first.
            let first = open.iter().position(|&open| open > 0)?;
            return Some((searches[first].cost(0), first));
        };
        let nowhere = self.nowhere.first();
        let mut best = nowhere.map(|&at| (searches[at].cost(0), at));
        let most = LONGEST_COMMUTE as usize;
        for &(columns, rows, least) in AROUND.iter() {
            if best.is_some_and(|best| least as f64 > best.0) {
                break;
            }
            let size = (self.across, self.down);
            let square = square_at((column, row), (columns, rows), size);
            let Some((square_column, square_row)) = square else {
                continue;
            };
            let square = square_row * self.across + square_column;
            let least = (away(square_row, row) + away(square_column, column)) as f64;
            if best.is_some_and(|best| least + self.least[square] > best.0) {
                continue;
            }
            for it in &self.squares[square] {
                let far = it.place.0.abs_diff(column) + it.place.1.abs_diff(row);
                let found = (far as f64 + it.cost, it.search);
                if far <= most && best.is_none_or(|best| found < best) {
                    best = Some(found);
                }
            }
        }
        best
    }
}

/// How many homes ask in one part of the work.
const HOMES_AT_ONCE: usize = 256;

/// Fills all jobs that can be filled. Tells who was hired, in the order of `ROUNDS`.
fn fill_all(
    searches: &mut [Search],
    idle: &mut Idle,
    places: &[Option<Place>],
    cores: &Cores,
) -> Vec<Hired> {
    let mut all = Vec::new();
    for rounds in AT_ONCE {
        let fair = |(): &mut (), at: usize| {
            let fair = Fair::new(searches, rounds[at], idle, places).prepare();
            let homes = 0..if fair.vacancies.is_some() {
                places.len()
            } else {
                0
            };
            let homes: Vec<_> = homes.filter(|&home| fair.idle[home] > 0).collect();
            (fair, homes)
        };
        let fairs = cores.map(rounds.len(), || (), fair);
        // What people ask for first does not depend on others.
        let parts = fairs.iter().enumerate();
        let parts =
            parts.flat_map(|(at, (_, homes))| homes.chunks(HOMES_AT_ONCE).map(move |it| (at, it)));
        let parts: Vec<_> = parts.collect();
        let ask = |(): &mut (), part: usize| {
            let (at, homes) = parts[part];
            let firsts = homes
                .iter()
                .filter_map(|&home| Some((home, fairs[at].0.best(home)?)));
            firsts.collect::<Vec<_>>()
        };
        let asked = cores.map(parts.len(), || (), ask);
        let mut firsts = vec![Vec::new(); rounds.len()];
        for (&(at, _), mut asked) in parts.iter().zip(asked) {
            firsts[at].append(&mut asked);
        }
        let fairs = fairs.into_iter().map(|it| it.0).zip(firsts);
        let fairs: Vec<_> = fairs.map(|it| Mutex::new(Some(it))).collect();
        let fill = |(): &mut (), at: usize| {
            let fair = fairs[at]
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take();
            fair.map(|(fair, first)| fair.fill(first))
        };
        let hired = cores.map(rounds.len(), || (), fill);
        for it in hired.into_iter().flatten().flatten() {
            searches[it.search].take(it.job, it.worker, u64::from(it.people), it.distance);
            idle.homes[it.home][it.worker] -= it.people;
            idle.all[it.worker] -= u64::from(it.people);
            all.push(it);
        }
    }
    all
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
        place: impl Fn(&Firm) -> Option<Place> + Sync,
        places: impl Fn(&Firm) -> u32 + Sync,
        cores: &Cores,
    ) -> Self {
        let firms: Vec<_> = firms.collect();
        let search = |firm: &&Firm| {
            let is_open = firm.is_open();
            is_open.then(|| Search::new(firm, places(firm), place(firm)))
        };
        let searches = cores.each(&firms, search);
        let mut searches: Vec<_> = searches.into_iter().flatten().collect();
        searches.sort_by(Search::order);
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
        place: impl Fn(&Firm) -> Option<Place> + Sync,
        cores: &Cores,
    ) -> Self {
        Self::new(
            firms,
            workers,
            civic,
            place,
            |firm| firm.job_capacity,
            cores,
        )
    }

    /// Fills all jobs that can be filled. Who looked longest is hired first.
    fn hire(&mut self, workers: &Workers, cores: &Cores) {
        // Of each home and skill, one after another. Who looked longest is first.
        let group = |home: usize, skill: usize| home * SKILLS + skill;
        let mut next = Vec::with_capacity(workers.homes.len() * SKILLS);
        let mut count = 0;
        for idle in self.idle.homes.iter().flatten() {
            next.push(count);
            count += *idle as usize;
        }
        let mut ends = next.clone();
        let mut waiting = vec![0; count];
        for &at in &workers.by_time {
            let worker = at as usize;
            if self.jobs[worker].is_none() && workers.present[worker] {
                let home = workers.home_of[worker] as usize;
                let end = &mut ends[group(home, workers.skills[worker])];
                waiting[*end] = at;
                *end += 1;
            }
        }
        let hired = fill_all(&mut self.searches, &mut self.idle, &workers.homes, cores);
        for it in hired {
            let job = Job::Firm(self.searches[it.search].number.get());
            let next = &mut next[group(it.home, it.worker)];
            let first = *next;
            *next += it.people as usize;
            for &at in &waiting[first..*next] {
                self.jobs[at as usize] = Some(job);
            }
        }
    }
}

/// People of a home with one skill who found work, and what it costs both sides.
#[derive(Clone, Copy, Debug)]
struct Holding {
    search: usize,
    job: usize,
    /// The position in `ROUNDS`.
    round: usize,
    cost: f64,
    people: u32,
}

/// The firms that have open jobs, and who is without work, before anybody is hired and before
/// other firms open.
pub struct Start {
    searches: Vec<Search>,
    idle: Idle,
    places: Vec<Option<Place>>,
}

/// The market when all jobs are filled that can be.
pub struct Filled {
    searches: Vec<Search>,
    idle: Idle,
    hired: Vec<Hired>,
}

/// A firm that could open.
#[derive(Clone)]
pub struct Newcomer(Search);

impl Newcomer {
    pub fn new(firm: &Firm, place: Option<Place>) -> Self {
        Self(Search::new(firm, firm.job_capacity, place))
    }
}

impl Start {
    /// See `clear`.
    pub fn new<'a>(
        firms: impl Iterator<Item = &'a Firm>,
        workers: &Workers,
        civic: u64,
        place: impl Fn(&Firm) -> Option<Place> + Sync,
    ) -> Self {
        let cores = &Cores::default();
        let Market {
            mut searches, idle, ..
        } = Market::open(firms, workers, civic, place, cores);
        searches.retain(|it| it.filled != it.jobs);
        Self {
            searches,
            idle,
            places: workers.homes.clone(),
        }
    }

    /// Whether there are surely enough people for all of these firms.
    fn is_enough_for(&self, new: &[Newcomer], enough: u64) -> bool {
        let jobs = |it: &Search| it.jobs.iter().sum::<u64>() - it.filled.iter().sum::<u64>();
        let known: u64 = self.searches.iter().map(jobs).sum();
        let wanted = known + new.iter().map(|it| jobs(&it.0)).sum::<u64>();
        self.idle.all[SKILLS - 1] >= wanted + enough
    }

    /// How many of these firms it is best to try first in `fill_while`. That can be done before it
    /// is known whether all of them want to open.
    pub fn counts_to_try(&self, new: &[Newcomer], enough: u64) -> Vec<usize> {
        if self.is_enough_for(new, enough) {
            vec![new.len()]
        } else if self.idle.all[SKILLS - 1] < enough || new.len() < 4 {
            Vec::new()
        } else {
            [1, 2, 3].map(|part| new.len() * part / 4).to_vec()
        }
    }

    /// Lets the first of these firms open together, as many as can do so one after another while
    /// so many people who can do any job are still without work. Tells how many that are. It can
    /// be less than possible, but not so much that it takes long to open the others, and it is
    /// all of them if there is surely enough for all.
    ///
    /// `tried` can have the matchings of some of the counts that `counts_to_try` gives.
    pub fn fill_while(
        &self,
        new: &[Newcomer],
        tried: Vec<(usize, Filled)>,
        enough: u64,
        cores: &Cores,
    ) -> (usize, Filled) {
        let mut tried: HashMap<_, _> = tried.into_iter().collect();
        if self.is_enough_for(new, enough) {
            let known = tried.remove(&new.len());
            return (new.len(), known.unwrap_or_else(|| self.fill(new, cores)));
        }
        let have = self.idle.all[SKILLS - 1];
        let left = |filled: &Filled| filled.idle.all[SKILLS - 1];
        // Each new firm can only leave fewer people without work.
        let mut end = if have < enough { 0 } else { new.len() };
        let mut best = (0, None);
        for (count, filled) in tried {
            if left(&filled) < enough {
                end = end.min(count - 1);
            } else if count > best.0 {
                best = (count, Some(filled));
            }
        }
        let is_close = |filled: &Filled| left(filled) <= enough + have / 32;
        while end - best.0 > new.len() / 64 && !best.1.as_ref().is_some_and(is_close) {
            let count = best.0 + (end - best.0).div_ceil(2);
            let filled = self.fill(&new[..count], cores);
            if left(&filled) < enough {
                end = count - 1;
            } else {
                best = (count, Some(filled));
            }
        }
        let filled = best.1.unwrap_or_else(|| self.fill(&[], cores));
        (best.0, filled)
    }

    /// Matches everyone after all of these firms have opened.
    pub fn fill(&self, new: &[Newcomer], cores: &Cores) -> Filled {
        let all = self.searches.iter().chain(new.iter().map(|it| &it.0));
        let mut searches: Vec<_> = all.cloned().collect();
        searches.sort_by(Search::order);
        let mut idle = self.idle.clone();
        let hired = fill_all(&mut searches, &mut idle, &self.places, cores);
        Filled {
            searches,
            idle,
            hired,
        }
    }

    /// Goes on from there, while other firms open.
    pub fn open(&self, filled: Filled) -> Openings {
        let Filled {
            searches,
            idle,
            hired,
        } = filled;
        let mut holdings = vec![<[Vec<Holding>; SKILLS]>::default(); self.places.len()];
        for it in hired {
            let mut rounds = ROUNDS.iter();
            let round = rounds.position(|&round| round == (it.job, it.worker));
            holdings[it.home][it.worker].push(Holding {
                search: it.search,
                job: it.job,
                round: round.expect("people are hired in some round"),
                cost: it.cost,
                people: it.people,
            });
        }
        let mut openings = Openings {
            near: Near::new(&idle.by_skill(), &self.places),
            asked: searches.iter().map(Asked::after).collect(),
            searches,
            idle,
            holdings,
            waiting: Vec::new(),
            new_jobs: 0,
            ring: Vec::new(),
        };
        for home in 0..self.places.len() {
            for skill in 0..SKILLS {
                openings.follow(home, skill);
            }
        }
        openings
    }
}

/// Where a firm goes on to look for people for its jobs of one skill.
#[derive(Clone, Copy, Debug, Default)]
struct Asked {
    /// The position in `ROUNDS`, and how far away. Nobody nearer comes to it any more, and never
    /// will, because others only offer more.
    round: usize,
    distance: u64,
    /// Whether it is in `Openings::waiting`.
    is_waiting: bool,
}

impl Asked {
    /// For each skill when all jobs are filled that can be. Whoever still has open jobs found
    /// nobody else for them.
    fn after(search: &Search) -> [Self; SKILLS] {
        [0, 1, 2].map(|job: usize| Self {
            round: if search.filled[job] < search.jobs[job] {
                ROUNDS.len()
            } else {
                0
            },
            ..Self::default()
        })
    }
}

/// How much worse an offer is for each earlier round. More than any way and bad health.
const WORTH_OF_ROUND: f32 = 1_000.0;

/// What `Limits` compares. The lower, the better.
fn offer(round: usize, cost: f64) -> f32 {
    WORTH_OF_ROUND * round as f32 + cost as f32
}

/// Tells how many people have no work while one firm after another opens. Only what new firms
/// change is matched again: they hire those without work, or people who would otherwise go to a
/// firm that is worse for them, which then looks on for others. As all agree on which pairs are
/// better, that ends just as if all had been matched at once.
///
/// A firm that opens takes at most as many people off the list of those without work as it has
/// jobs. So new firms wait to be matched until somebody has to know more. If nobody ever has to,
/// they never are.
pub struct Openings {
    near: Near,
    /// The firms that had open jobs before anyone was hired, and those that were added.
    searches: Vec<Search>,
    /// When all were last matched.
    idle: Idle,
    /// By home and skill, who does what.
    holdings: Vec<[Vec<Holding>; SKILLS]>,
    /// By search and skill of the job.
    asked: Vec<[Asked; SKILLS]>,
    /// Searches and skills of jobs for which somebody has yet to look for people.
    waiting: Vec<(usize, usize)>,
    /// Jobs of firms that were added since all were last matched.
    new_jobs: u64,
    /// Homes that are all as far away, only while a firm asks them.
    ring: Vec<u32>,
}

impl Openings {
    #[cfg(test)]
    fn new<'a>(
        firms: impl Iterator<Item = &'a Firm>,
        workers: &Workers,
        civic: u64,
        place: impl Fn(&Firm) -> Option<Place> + Sync,
    ) -> Self {
        let start = Start::new(firms, workers, civic, place);
        start.open(start.fill(&[], &Cores::default()))
    }

    /// Lets another firm look for workers, as if it had always been there.
    pub fn add(&mut self, firm: &Firm, place: Option<Place>) {
        // Nobody ever loses their work because of another firm.
        if self.idle.all == [0; SKILLS] {
            return;
        }
        self.new_jobs += u64::from(firm.job_capacity);
        self.searches
            .push(Search::new(firm, firm.job_capacity, place));
    }

    /// How many find no work, by skill.
    pub fn idle(&mut self) -> [u64; SKILLS] {
        self.settle();
        self.idle.all
    }

    /// The least and the most that this can be, which is known at once.
    pub fn idle_between(&self) -> [[u64; SKILLS]; 2] {
        let most = self.idle.all;
        [most.map(|it| it.saturating_sub(self.new_jobs)), most]
    }

    /// Matches all firms that were added.
    fn settle(&mut self) {
        for at in self.asked.len()..self.searches.len() {
            self.asked.push([Asked::default(); SKILLS]);
            for job in 0..SKILLS {
                self.wait(at, job);
            }
        }
        while let Some((at, job)) = self.waiting.pop() {
            if self.idle.all == [0; SKILLS] {
                // That is how it stays, whoever goes where.
                self.waiting.clear();
                break;
            }
            self.asked[at][job].is_waiting = false;
            self.look(at, job);
        }
        self.new_jobs = 0;
    }

    fn wait(&mut self, at: usize, job: usize) {
        let asked = &mut self.asked[at][job];
        if !asked.is_waiting {
            asked.is_waiting = true;
            self.waiting.push((at, job));
        }
    }

    /// Lets a firm look for people for its open jobs that need one skill, until all are filled or
    /// nobody is left who could come.
    fn look(&mut self, at: usize, job: usize) {
        let is_open = |it: &Self| it.searches[at].filled[job] < it.searches[at].jobs[job];
        let mut ring = mem::take(&mut self.ring);
        while is_open(self) {
            let asked = &mut self.asked[at][job];
            let Some(&(needed, worker)) = ROUNDS.get(asked.round) else {
                break;
            };
            let search = &self.searches[at];
            let offer = offer(asked.round, search.cost(0));
            let from = asked.distance;
            let found = (needed == job)
                .then(|| self.near.find(search.place, worker, from, offer))
                .flatten();
            let Some(distance) = found else {
                asked.round += 1;
                asked.distance = 0;
                continue;
            };
            asked.distance = distance;
            let round = asked.round;
            self.near
                .ring(search.place, worker, distance, offer, &mut ring);
            for &home in &ring {
                if !is_open(self) {
                    break;
                }
                self.hire_from(at, (round, home as usize, distance));
            }
            if is_open(self) {
                self.asked[at][job].distance += 1;
            }
        }
        self.ring = ring;
    }

    /// Hires as many from a home as there are open jobs, if they have nothing better.
    fn hire_from(&mut self, at: usize, (round, home, distance): (usize, usize, u64)) {
        let (job, worker) = ROUNDS[round];
        let us = Holding {
            search: at,
            job,
            round,
            cost: self.searches[at].cost(distance),
            people: 0,
        };
        let open = |it: &Self| it.searches[at].jobs[job] - it.searches[at].filled[job];
        let hired = u64::from(self.idle.homes[home][worker]).min(open(self));
        self.idle.homes[home][worker] -= hired as u32;
        self.idle.all[worker] -= hired;
        self.searches[at].filled[job] += hired;
        let mut hired = hired;
        while open(self) > 0 {
            let all = &mut self.holdings[home][worker];
            let Some(worst) = worst(all, &self.searches) else {
                break;
            };
            let lost = all[worst];
            if order(&us, &lost, &self.searches).is_ge() {
                break;
            }
            let taken = open(self).min(u64::from(lost.people));
            let all = &mut self.holdings[home][worker];
            all[worst].people -= taken as u32;
            if all[worst].people == 0 {
                all.swap_remove(worst);
            }
            self.searches[lost.search].filled[lost.job] -= taken;
            self.searches[at].filled[job] += taken;
            hired += taken;
            self.wait(lost.search, lost.job);
        }
        if hired == 0 {
            return;
        }
        self.holdings[home][worker].push(Holding {
            people: hired as u32,
            ..us
        });
        self.follow(home, worker);
    }

    /// Notes what people expect who have work now.
    fn follow(&mut self, home: usize, worker: usize) {
        let all = &self.holdings[home][worker];
        if self.idle.homes[home][worker] == 0
            && let Some(worst) = worst(all, &self.searches)
        {
            let limit = offer(all[worst].round, all[worst].cost);
            self.near.expect(home, worker, limit);
        }
    }
}

/// What is better for people comes first.
fn order(a: &Holding, b: &Holding, searches: &[Search]) -> Ordering {
    let order = a.round.cmp(&b.round).then(a.cost.total_cmp(&b.cost));
    order.then_with(|| searches[a.search].order(&searches[b.search]))
}

fn worst(all: &[Holding], searches: &[Search]) -> Option<usize> {
    (0..all.len()).max_by(|&a, &b| order(&all[a], &all[b], searches))
}

/// Finds people for the jobs that firms and the city filled already, when nobody knows who
/// has them.
pub(crate) fn fill<'a>(
    firms: impl Iterator<Item = &'a Firm>,
    list: Vec<Worker>,
    civic: u64,
    place: impl Fn(&Firm) -> Option<Place> + Sync,
) -> Vec<Option<Job>> {
    let workers = Workers::new(list, f64::INFINITY, [0.0; 2]);
    let mut market = Market::new(
        firms,
        &workers,
        civic,
        place,
        |firm| firm.filled_jobs,
        &Cores::default(),
    );
    market.hire(&workers, &Cores::default());
    market.jobs
}

/// Fills all jobs that can be filled, of which the city has `civic`, and reports on it.
/// `place` gives the column and row of a firm.
pub fn clear<'a>(
    firms: impl Iterator<Item = &'a Firm>,
    workers: &Workers,
    civic: u64,
    place: impl Fn(&Firm) -> Option<Place> + Sync,
    tick: u64,
    cores: &Cores,
) -> Clearing {
    let mut market = Market::open(firms, workers, civic, place, cores);
    market.hire(workers, cores);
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
    let mut hirings = HashMap::with_capacity(searches.len());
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
    let open = sum(|search| [0, 1, 2].map(|skill| search.jobs[skill] - search.filled[skill]));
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
            without_work: WithoutWork::of(idle, open),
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
fn apportion<const PARTS: usize>(total: u64, weights: &[f64; PARTS]) -> [u64; PARTS] {
    let sum = weights.iter().fold(0.0, |sum, weight| sum + weight);
    if total == 0 || sum <= 0.0 {
        return [0; PARTS];
    }
    let exact = weights.map(|weight| weight / sum * total as f64);
    let mut parts = exact.map(|exact| exact.floor() as u64);
    let left = total.saturating_sub(parts.iter().sum());
    let lost = |at: &usize| exact[*at] - exact[*at].floor();
    let mut order: [usize; PARTS] = std::array::from_fn(|at| at);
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
        place: impl Fn(&Firm) -> Option<Place> + Sync,
    ) -> Clearing {
        let workers = Workers::new(people.to_vec(), 1.0, [0.0; 2]);
        let clearing = clear(firms.iter(), &workers, civic, &place, 9, &Cores::threads(3));
        let new = || Workers::new(people.to_vec(), 1.0, [0.0; 2]);
        let mut all = Openings::new(firms.iter(), &new(), civic, &place);
        assert_eq!(all.idle(), clearing.idle);
        // Nothing is left over from one time to the next.
        let again = clear(firms.iter(), &workers, civic, &place, 9, &Cores::threads(3));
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
            let all = clear(
                firms[..open].iter(),
                &new(),
                2,
                place,
                9,
                &Cores::threads(3),
            );
            assert_eq!(openings.idle(), all.idle, "{open}");
            if let Some(next) = firms.get(open) {
                openings.add(next, place(next));
            }
        }
        assert_eq!(openings.idle()[1..], [0, 0]);
    }

    #[test]
    fn rings_have_the_homes_of_everyone_who_is_that_far() {
        use prism_world::random::SeededRandom;

        let mut random = SeededRandom::new(5);
        let mut found = 0;
        for _ in 0..60 {
            let mut roll = |below: usize| (random.next_f64() * below as f64) as usize;
            let mut homes: Vec<_> = (0..200).map(|_| Some((roll(50), roll(30)))).collect();
            homes.push(None);
            homes.sort_by_cached_key(|_| roll(1_000));
            let mut known = std::collections::HashSet::new();
            homes.retain(|&home| known.insert(home));
            let idle = Idle {
                homes: homes
                    .iter()
                    .map(|_| [0; SKILLS].map(|_| roll(2) as u32))
                    .collect(),
                all: [1; SKILLS],
            };
            let mut near = Near::new(&idle.by_skill(), &homes);
            for place in [None, Some((roll(60), roll(40))), Some((0, 0))] {
                for skill in 0..SKILLS {
                    for far in 0..=LONGEST_COMMUTE {
                        let mut ring = vec![7];
                        near.ring(place, skill, far, 0.0, &mut ring);
                        let all = (0..).zip(&homes);
                        let all = all.filter(|&(at, &home)| {
                            idle.homes[at as usize][skill] > 0 && distance(place, home) == far
                        });
                        assert_eq!(ring, all.map(|(at, _)| at).collect::<Vec<u32>>());
                        found += ring.len();
                        let next = (far..=LONGEST_COMMUTE).find(|&far| {
                            let mut homes = idle.homes.iter().zip(&homes);
                            homes.any(|(idle, &home)| {
                                idle[skill] > 0 && distance(place, home) == far
                            })
                        });
                        assert_eq!(near.find(place, skill, far, 0.0), next);
                    }
                }
            }
        }
        assert!(found > 10_000, "{found}");
    }

    #[test]
    fn it_does_not_matter_who_asks_whom() {
        use std::collections::BTreeSet;

        use prism_world::random::SeededRandom;

        let mut random = SeededRandom::new(11);
        let (mut short, mut long) = (0, 0);
        for _ in 0..300 {
            let mut roll = |below: usize| (random.next_f64() * below as f64) as usize;
            // One of them has no home, and no two are in the same place.
            let places: BTreeSet<_> = (0..60)
                .map(|at| (at > 0).then(|| (roll(70), roll(20))))
                .collect();
            let places: Vec<_> = places.into_iter().collect();
            let mut searches: Vec<_> = (1..40)
                .map(|number| {
                    let health = roll(4) as f64 / 3.0;
                    let firm = Firm {
                        job_capacity: roll(12) as u32,
                        ..shop(number, health)
                    };
                    let place = (roll(12) > 0).then(|| (roll(70), roll(20)));
                    Search::new(&firm, firm.job_capacity, place)
                })
                .collect();
            searches.sort_by(Search::order);
            let most = 1 + roll(8);
            let homes: Vec<_> = (places.iter())
                .map(|_| [0; SKILLS].map(|_| roll(most) as u32))
                .collect();
            let sum = |skill: usize| homes.iter().map(|it| u64::from(it[skill])).sum();
            let idle = Idle {
                all: [0, 1, 2].map(sum),
                homes,
            };
            for round in ROUNDS {
                let fair = || Fair::new(&searches, round, &idle, &places);
                let firms = fair().firms_ask();
                let mut people = fair();
                people.vacancies = Some(Vacancies::new(&searches, &people.open));
                let first = (0..places.len()).filter_map(|it| Some((it, people.best(it)?)));
                let first = first.collect();
                assert_eq!(firms, people.people_ask(first));
                let is_short = fair().all_idle <= fair().all_open;
                *(if is_short { &mut short } else { &mut long }) += 1;
            }
        }
        assert!(short > 100 && long > 100, "{short} {long}");
    }

    #[test]
    fn firms_open_together_while_there_are_enough_people() {
        use prism_world::random::SeededRandom;

        let mut random = SeededRandom::new(21);
        let mut some = 0;
        for _ in 0..60 {
            let mut roll = |below: usize| (random.next_f64() * below as f64) as usize;
            let people: Vec<_> = (0..200 + roll(300))
                .map(|_| worker(roll(120), Education::Tertiary))
                .collect();
            let workers = Workers::new(people, 1.0, [0.0; 2]);
            let firms: Vec<_> = (1..=80).map(|number| shop(number, 0.6)).collect();
            let cells: Vec<_> = (0..=80).map(|_| roll(120)).collect();
            let place = |firm: &Firm| Some((cells[firm.number.get() as usize], 0));
            let new: Vec<_> = (firms.iter())
                .map(|it| Newcomer::new(it, place(it)))
                .collect();
            let start = Start::new([].iter(), &workers, 0, place);
            let cores = Cores::threads(3);
            let left = |count: usize| start.fill(&new[..count], &cores).idle.all;
            assert_eq!(start.fill_while(&new, Vec::new(), 10_000, &cores).0, 0);
            let try_it = |count: usize| (count, start.fill(&new[..count], &cores));
            let tried = start.counts_to_try(&new, 16).into_iter().map(try_it);
            let after_tries = start.fill_while(&new, tried.collect(), 16, &cores);
            let (count, filled) = start.fill_while(&new, Vec::new(), 16, &cores);
            assert!(after_tries.0.abs_diff(count) <= new.len() / 4);
            let mut openings = start.open(filled);
            assert_eq!(openings.idle(), left(count));
            assert!(count == 0 || left(count)[2] >= 16);
            some += usize::from(count > 10 && count < 80);
            // From there on, they open one after another.
            for next in count..80 {
                openings.add(&firms[next], place(&firms[next]));
                let [least, most] = openings.idle_between();
                let exact = left(next + 1);
                assert!((0..SKILLS).all(|at| (least[at]..=most[at]).contains(&exact[at])));
                if next % 3 > 0 {
                    assert_eq!(openings.idle(), exact);
                    let is_known = openings.idle_between() == [exact; 2];
                    assert!(is_known, "nothing has changed since");
                }
            }
        }
        assert!(some > 20, "{some}");
    }

    #[test]
    fn any_firms_can_open_in_any_order() {
        use prism_world::random::SeededRandom;

        let mut random = SeededRandom::new(3);
        let mut lost = 0;
        for _ in 0..150 {
            let mut roll = |below: usize| (random.next_f64() * below as f64) as usize;
            let skills = [Education::Basic, Education::Secondary, Education::Tertiary];
            let people: Vec<_> = (0..60 + roll(100))
                .map(|_| Worker {
                    since: roll(9) as u64,
                    ..worker(roll(12) * 9, skills[roll(3)])
                })
                .collect();
            let new = || Workers::new(people.clone(), 1.0, [0.0; 2]);
            let count = 2 + roll(14);
            let firms: Vec<_> = (1..=count)
                .map(|number| Firm {
                    job_capacity: 1 + roll(20) as u32,
                    ..shop(number as u64, roll(4) as f64 / 3.0)
                })
                .collect();
            let cells: Vec<_> = (0..=count).map(|_| roll(110)).collect();
            let place = |firm: &Firm| Some((cells[firm.number.get() as usize], 0));
            let first = roll(count);
            let mut openings = Openings::new(firms[..first].iter(), &new(), 0, place);
            for open in first..count {
                openings.add(&firms[open], place(&firms[open]));
                // The city keeps its firms in the order of their numbers, which sort as text.
                let mut open: Vec<_> = firms[..=open].iter().collect();
                open.sort_by_key(|firm| firm.number);
                let all = clear(open.into_iter(), &new(), 0, place, 9, &Cores::threads(3));
                assert_eq!(openings.idle(), all.idle);
                if all.idle == [0; SKILLS] {
                    // From now on nobody is matched any more.
                    break;
                }
                for search in &openings.searches {
                    let filled = all.firms[&search.number].filled;
                    assert_eq!(BySkill::from(search.filled), filled);
                }
                lost += usize::from(all.idle.iter().sum::<u64>() > 0);
            }
        }
        assert!(lost > 100, "{lost}");
    }

    #[test]
    fn people_find_work_near_home_but_pass_a_firm_that_fails() {
        // At cells 0 and 30.
        let place = |firm: &Firm| Some((firm.number.get() as usize * 30 - 30, 0));
        let firms = |healths: [f64; 2]| [shop(1, healths[0]), shop(2, healths[1])];
        let start: Vec<_> = (0..16)
            .map(|at| worker(if at < 8 { 29 } else { 5 }, Education::Tertiary))
            .collect();
        let find = |healths: [f64; 2]| {
            let mut people = start.clone();
            let clearing = market(&firms(healths), &mut people, 0, place);
            let near = |at: usize| people[at].job == Some(Job::Firm(if at < 8 { 2 } else { 1 }));
            let count = (0..16).filter(|&at| near(at)).count();
            (count, clearing.report.average_commute_cells)
        };
        // The stronger firm would have taken those next to it anyway, and the other gets its own.
        assert_eq!(find([0.9, 0.5]), (16, 3.0));
        assert_eq!(find([0.5, 0.9]), (16, 3.0));
        // Somebody in the middle works for the firm that does well.
        for (healths, best) in [([0.1, 0.9], 2), ([0.9, 0.1], 1)] {
            let mut people = [worker(16, Education::Secondary)];
            market(&firms(healths), &mut people, 0, place);
            assert_eq!(people[0].job, Some(Job::Firm(best)));
        }
        // But not if that is much farther.
        let mut people = [worker(3, Education::Secondary)];
        market(&firms([0.1, 0.9]), &mut people, 0, place);
        assert_eq!(people[0].job, Some(Job::Firm(1)));
    }

    #[test]
    fn some_jobs_are_too_far() {
        let firms = [shop(1, 0.5)];
        let mut people = [worker(41, Education::Tertiary); 9];
        let clearing = market(&firms, &mut people, 0, |_| Some((0, 0)));
        assert_eq!(clearing.report.out_of_reach_vacancies, 8);
        assert_eq!(clearing.report.without_work.too_far, 9);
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
    fn everyone_without_work_has_one_reason() {
        let of = |idle, open| {
            let WithoutWork {
                too_far,
                unskilled,
                no_jobs,
            } = WithoutWork::of(idle, open);
            [too_far, unskilled, no_jobs]
        };
        assert_eq!(of([4, 2, 1], [0; 3]), [0, 0, 7]);
        assert_eq!(of([4, 2, 1], [0, 3, 0]), [3, 4, 0]);
        assert_eq!(of([4, 2, 1], [1, 0, 0]), [7, 0, 0]);
        // A city without any firm says so.
        let clearing = market(&[], &mut [worker(1, Education::Basic); 5], 0, |_| None);
        assert_eq!(clearing.report.without_work.no_jobs, 5);
    }

    #[test]
    fn parts_add_up() {
        assert_eq!(apportion(7, &[0.5, 0.3, 0.2]), [4, 2, 1]);
        assert_eq!(apportion(2, &[1.0, 1.0, 1.0]), [1, 1, 0]);
        assert_eq!(apportion(5, &[0.0, 0.0]), [0, 0]);
    }
}
