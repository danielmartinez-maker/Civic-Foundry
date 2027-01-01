//! How well services reach buildings.

use std::collections::{HashMap, HashSet};

use prism_domain::compat::city_save::{SavedAccess, Schooling};
use prism_world::drainage::Grid;
use prism_world::js_math::clamp01;
use serde::Serialize;

use crate::areas::{Areas, MOST_AREAS};
use crate::ecs::Workers;
use crate::matching::match_all;
use crate::network::Network;
use crate::routes::{Board, Ends};
use crate::school_runs::SchoolRun;
use crate::service_demand::{Needs, Site};
use crate::services::{DEPARTMENTS, Department, Service, ServiceKind, Services};

/// Less than this is nothing.
const TOLERANCE: f64 = 1e-9;
/// Ways to a school are first looked for up to here, without what makes them quicker.
const FIRST_WAY_TO_SCHOOL: f64 = 150.0;
/// A school this far away is of no use.
const LONGEST_WAY_TO_SCHOOL: f64 = 300.0;

/// How well each department serves a building, from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Access {
    pub fire: f64,
    pub police: f64,
    pub healthcare: f64,
    pub education: f64,
    pub garbage: f64,
}

impl From<SavedAccess> for Access {
    /// Departments that a save does not name count as reaching the building.
    fn from(saved: SavedAccess) -> Self {
        Self {
            fire: saved.fire.unwrap_or(1.0),
            police: saved.police.unwrap_or(1.0),
            healthcare: saved.healthcare.unwrap_or(1.0),
            education: saved.education.unwrap_or(1.0),
            garbage: saved.garbage.unwrap_or(1.0),
        }
    }
}

impl From<Access> for SavedAccess {
    fn from(access: Access) -> Self {
        Self {
            fire: Some(access.fire),
            police: Some(access.police),
            healthcare: Some(access.healthcare),
            education: Some(access.education),
            garbage: Some(access.garbage),
        }
    }
}

impl Access {
    pub fn of(&self, department: Department) -> f64 {
        match department {
            Department::Fire => self.fire,
            Department::Police => self.police,
            Department::Healthcare => self.healthcare,
            Department::Education => self.education,
            Department::Garbage => self.garbage,
        }
    }

    fn of_mut(&mut self, department: Department) -> &mut f64 {
        match department {
            Department::Fire => &mut self.fire,
            Department::Police => &mut self.police,
            Department::Healthcare => &mut self.healthcare,
            Department::Education => &mut self.education,
            Department::Garbage => &mut self.garbage,
        }
    }
}

/// The streets as they are at one moment.
#[derive(Clone, Copy)]
pub struct Streets<'a> {
    pub network: &'a Network,
    pub grid: Grid,
    /// See `Network::cheapest_route`.
    pub costs: &'a [f64],
}

impl Streets<'_> {
    /// The junctions beside a cell.
    pub(crate) fn doors(&self, cell: usize) -> Vec<usize> {
        let mut doors: Vec<_> = self
            .grid
            .sides(cell)
            .filter_map(|side| self.network.junction_at(side))
            .collect();
        doors.sort_unstable();
        doors
    }
}

impl Department {
    /// Services that take this long to arrive are of no use.
    fn longest_ticks(self) -> f64 {
        match self {
            Self::Fire => 180.0,
            Self::Police => 220.0,
            Self::Healthcare => 240.0,
            Self::Education | Self::Garbage => 300.0,
        }
    }
}

impl Department {
    /// How much need one unit of capacity takes care of: an engine, a patrol, a bed, a seat or
    /// waste in a tick. Buildings make waste once in a month of 50 ticks.
    pub fn need_per_unit(self) -> f64 {
        match self {
            Self::Fire => 40.0,
            Self::Police => 25.0,
            Self::Healthcare | Self::Education => 1.0,
            Self::Garbage => 50.0,
        }
    }
}

/// How much need a facility takes care of. Crews that are out on calls share their time.
fn room(service: &Service, busy: f64) -> f64 {
    let capacity = f64::max(0.0, service.operation().effective_capacity);
    let calls = f64::max(0.0, busy);
    if capacity <= 0.0 {
        return 0.0;
    }
    capacity * (capacity / (capacity + calls)) * service.definition.department.need_per_unit()
}

/// How much need a facility takes care of, and how much it could.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Work {
    pub done: f64,
    pub possible: f64,
}

/// What a facility does for a site.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Share {
    /// Its position among those that were asked.
    facility: usize,
    amount: f64,
    /// How long the way takes.
    travel: f64,
}

/// The facilities that reach each site, with how long the way takes. There are far too many
/// of both in a large city for a table of all with all.
struct Near {
    /// Where the list of each site begins, and where the last one ends.
    begins: Vec<usize>,
    /// Those that a site turns to first come first.
    list: Vec<(usize, f64)>,
}

impl Near {
    /// `reached` has the sites that each facility reaches, each once, and `preparation` how
    /// long each facility needs before the way.
    fn new(sites: usize, reached: &[&[(usize, f64)]], preparation: &[f64]) -> Self {
        let mut begins = vec![0; sites + 1];
        for &(site, _) in reached.iter().copied().flatten() {
            begins[site + 1] += 1;
        }
        for site in 0..sites {
            begins[site + 1] += begins[site];
        }
        let mut list = vec![(0, 0.0); begins[sites]];
        let mut next = begins.clone();
        for (facility, reached) in reached.iter().enumerate() {
            for &(site, travel) in *reached {
                list[next[site]] = (facility, travel);
                next[site] += 1;
            }
        }
        for ends in begins.windows(2) {
            let cost = |&(facility, travel): &(usize, f64)| travel + preparation[facility];
            // Among equal ones, the first facility stays first.
            list[ends[0]..ends[1]].sort_by(|a, b| cost(a).total_cmp(&cost(b)));
        }
        Self { begins, list }
    }

    fn to(&self, site: usize) -> &[(usize, f64)] {
        &self.list[self.begins[site]..self.begins[site + 1]]
    }
}

/// Notes that are forgotten all at once, as clearing them takes longer than most searches.
#[derive(Default)]
struct Marks {
    /// The search that wrote each, and the note.
    marks: Vec<(u32, u32)>,
    search: u32,
}

impl Marks {
    fn begin(&mut self, count: usize) {
        self.search = self.search.wrapping_add(1);
        if self.search == 0 || self.marks.len() != count {
            self.marks.clear();
            self.marks.resize(count, (0, 0));
            self.search = 1;
        }
    }

    fn get(&self, at: usize) -> Option<usize> {
        let (search, note) = self.marks[at];
        (search == self.search).then_some(note as usize)
    }

    fn set(&mut self, at: usize, note: usize) {
        self.marks[at] = (self.search, note as u32);
    }
}

/// What a worker uses for one search after the other.
#[derive(Default)]
struct Searcher {
    board: Board,
    /// By junction, and by site its place in what was found.
    met: Marks,
    known: Marks,
}

/// Which sites are beside which junctions.
struct Doors {
    /// How many sites there are.
    count: usize,
    ends: Ends,
    /// Where the list of each junction begins, and where the last one ends.
    begins: Vec<usize>,
    sites: Vec<usize>,
}

/// The places that services are for.
pub struct Served<'a> {
    sites: &'a [Site],
    doors: Doors,
}

impl<'a> Served<'a> {
    pub fn of(workers: &Workers, streets: &Streets, sites: &'a [Site]) -> Self {
        let doors = workers.each(sites, |site| streets.doors(site.cell));
        Self {
            sites,
            doors: Doors::new(streets.network, &doors),
        }
    }

    pub fn sites(&self) -> &[Site] {
        self.sites
    }
}

impl Doors {
    /// `doors` has the junctions beside each site.
    fn new(network: &Network, doors: &[Vec<usize>]) -> Self {
        let mut begins = vec![0; network.junctions().len() + 1];
        for &junction in doors.iter().flatten() {
            begins[junction + 1] += 1;
        }
        for junction in 1..begins.len() {
            begins[junction] += begins[junction - 1];
        }
        let mut next = begins.clone();
        let mut sites = vec![0; begins[begins.len() - 1]];
        for (site, doors) in doors.iter().enumerate() {
            for &junction in doors {
                sites[next[junction]] = site;
                next[junction] += 1;
            }
        }
        Self {
            count: doors.len(),
            ends: network.ends(doors.iter().flatten().copied()),
            begins,
            sites,
        }
    }

    /// The sites within a limit from some junctions, or to them if `is_back`, each with what
    /// the way costs, and whether there may be more beyond the limit.
    fn within(
        &self,
        streets: &Streets,
        Searcher { board, met, known }: &mut Searcher,
        from: (&[usize], bool),
        limit: f64,
    ) -> (Vec<(usize, f64)>, bool) {
        met.begin(self.begins.len());
        known.begin(self.count);
        let mut found: Vec<(usize, f64)> = Vec::new();
        let cost = |way: usize| streets.costs[way];
        let network = streets.network;
        let is_cut = network.near(board, from, &self.ends, limit, cost, |junction, cost| {
            if met.get(junction).is_some() {
                return false;
            }
            met.set(junction, 0);
            for &site in &self.sites[self.begins[junction]..self.begins[junction + 1]] {
                if let Some(at) = known.get(site) {
                    found[at].1 = f64::min(found[at].1, cost);
                } else {
                    known.set(site, found.len());
                    found.push((site, cost));
                }
            }
            true
        });
        (found, is_cut)
    }
}

/// What `assign` knows so far.
struct Assigning<'a> {
    room: &'a mut [f64],
    /// What each site still needs.
    left: Vec<f64>,
    /// How many in the list of each site were asked. Those that are full by now have nothing
    /// to give later either.
    asked: Vec<usize>,
    /// How far it is to the one that was asked last.
    travels: Vec<f64>,
    shares: Vec<Vec<Share>>,
}

/// Shares out what facilities can do, the shortest ways first, until nothing is left or nobody
/// needs more. `room` is what is left at each, and `preparation` how long each facility needs
/// before the way. Also returns whether someone still needs something.
fn assign(
    wants: &[f64],
    room: &mut [f64],
    preparation: &[f64],
    near: &Near,
) -> (Vec<Vec<Share>>, bool) {
    let mut state = Assigning {
        room,
        left: wants.to_vec(),
        asked: vec![0; wants.len()],
        travels: vec![0.0; wants.len()],
        shares: vec![Vec::new(); wants.len()],
    };
    match_all(
        &mut state,
        (0..wants.len()).filter(|&site| wants[site] > 0.0),
        |it, site| {
            let is_new = it.asked[site] == 0;
            if !is_new && it.left[site] <= TOLERANCE {
                return None;
            }
            let left = &near.to(site)[it.asked[site]..];
            let skipped = left.iter().position(|&(at, _)| it.room[at] > TOLERANCE)?;
            it.asked[site] += skipped + 1;
            let (facility, travel) = left[skipped];
            it.travels[site] = travel;
            Some((travel + preparation[facility], facility))
        },
        |it, site, facility| {
            let amount = f64::min(it.left[site], it.room[facility]);
            if amount > TOLERANCE {
                it.room[facility] -= amount;
                it.left[site] -= amount;
                it.shares[site].push(Share {
                    facility,
                    amount,
                    travel: it.travels[site],
                });
            }
        },
    );
    let is_short = state.left.iter().any(|&left| left > TOLERANCE);
    (state.shares, is_short)
}

/// How well a department serves a site, from 0 to 1: the share of its need that someone takes
/// care of, by how near they are.
fn served(want: f64, shares: &[Share], nearness: impl Fn(f64) -> f64) -> f64 {
    let sum = shares
        .iter()
        .fold(0.0, |sum, it| sum + it.amount * nearness(it.travel));
    clamp01(sum / want)
}

/// Why some of what is needed from a department is not done, in units of need.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Unserved {
    /// All that is needed.
    pub needed: f64,
    /// Where no facility is near enough.
    pub too_far: f64,
    /// Where all that are near enough have too much to do.
    pub too_busy: f64,
}

impl Unserved {
    fn of(wants: &[f64], shares: &[Vec<Share>], near: &Near) -> Self {
        let mut sums = Self::default();
        for (site, &want) in wants.iter().enumerate().filter(|it| *it.1 > 0.0) {
            sums.needed += want;
            let got = shares[site].iter().fold(0.0, |sum, it| sum + it.amount);
            let left = f64::max(0.0, want - got);
            if near.to(site).is_empty() {
                sums.too_far += left;
            } else if left > TOLERANCE {
                sums.too_busy += left;
            }
        }
        sums
    }
}

/// What `access` found.
pub struct Reach {
    /// By site.
    pub access: Vec<Access>,
    /// By the cell of the facility.
    pub work: HashMap<usize, Work>,
    /// All departments but schools.
    pub unserved: Vec<(Department, Unserved)>,
}

/// How well services other than schools reach each site. `busy` is the number of open calls of
/// each facility, by its position in the list. `schools` is what `schooling` found.
pub fn access(
    workers: &Workers,
    streets: Streets,
    services: &Services,
    Served { sites, doors }: &Served,
    needs: &[Needs],
    busy: &[f64],
    schools: &[f64],
) -> Reach {
    let mut work = HashMap::new();
    let mut all = vec![Access::default(); sites.len()];
    for (access, &education) in all.iter_mut().zip(schools) {
        access.education = education;
    }
    let list = services.list();
    let others = DEPARTMENTS.into_iter();
    let others: Vec<_> = others.filter(|&it| it != Department::Education).collect();
    // How far it is from each facility takes longest, and some departments have many.
    let facilities = others.iter().map(|&it| services.of(it));
    let facilities: Vec<_> = facilities.collect();
    let all_of_them = others.iter().zip(&facilities);
    let searches =
        all_of_them.flat_map(|(&department, all)| all.iter().map(move |&at| (department, at)));
    let searches: Vec<_> = searches.collect();
    let reached = workers.map(searches.len(), Searcher::default, |searcher, search| {
        let (department, at) = searches[search];
        let starts = streets.doors(list[at].cell);
        let limit = department.longest_ticks();
        doors.within(&streets, searcher, (&starts, false), limit).0
    });
    let mut reached = reached.into_iter();
    let reached: Vec<Vec<_>> = facilities
        .iter()
        .map(|all| reached.by_ref().take(all.len()).collect())
        .collect();
    let found = workers.map(
        others.len(),
        || (),
        |(), part| {
            let (department, facilities) = (others[part], &facilities[part]);
            let effectiveness = services.effectiveness(department);
            let mut room: Vec<_> = facilities
                .iter()
                .map(|&at| room(&list[at], busy[at]))
                .collect();
            let preparation: Vec<_> = facilities
                .iter()
                .map(|&at| {
                    let fleet = list[at].definition.fleet;
                    fleet.map_or(0.0, |fleet| fleet.turnaround_ticks) / effectiveness
                })
                .collect();
            let lists: Vec<_> = reached[part].iter().map(|it: &Vec<_>| &it[..]).collect();
            let near = Near::new(sites.len(), &lists, &preparation);
            let wants: Vec<_> = needs.iter().map(|it| it.of(department)).collect();
            let possible = room.clone();
            let (shares, _) = assign(&wants, &mut room, &preparation, &near);
            let left = possible.iter().zip(&room);
            let work = facilities.iter().zip(left).map(|(&at, (&possible, left))| {
                let done = possible - left;
                (list[at].cell, Work { done, possible })
            });
            let nearness = |travel: f64| clamp01(1.0 - travel / department.longest_ticks());
            let access = wants.iter().enumerate().map(|(site, &want)| {
                if want > 0.0 {
                    served(want, &shares[site], nearness)
                } else {
                    let ways = near.to(site).iter().map(|it| nearness(it.1));
                    ways.fold(0.0, f64::max)
                }
            });
            let access = access.collect::<Vec<_>>();
            let unserved = Unserved::of(&wants, &shares, &near);
            (work.collect::<Vec<_>>(), access, unserved)
        },
    );
    let mut unserved = Vec::new();
    for (&department, (done, found, not_done)) in others.iter().zip(found) {
        work.extend(done);
        unserved.push((department, not_done));
        for (access, found) in all.iter_mut().zip(found) {
            *access.of_mut(department) = found;
        }
    }
    Reach {
        access: all,
        work,
        unserved,
    }
}

/// Pupils by the cell of their school. Those without any may be missing.
pub(crate) type Classes = HashMap<usize, f64>;

/// Which pupils go to which school.
#[derive(Clone, Debug, PartialEq)]
pub struct Enrollment {
    pub report: Schooling,
    pub(crate) classes: Classes,
    pub(crate) runs: Vec<SchoolRun>,
    /// How well schools serve each site, from 0 to 1.
    pub access: Vec<f64>,
    /// By cell.
    pub(crate) work: Vec<(usize, Work)>,
}

/// All callers take both rules from the city: bus time and opt-in policy districts.
pub(crate) struct SchoolAccess<'a> {
    to_school: f64,
    areas: &'a Areas,
}

impl<'a> SchoolAccess<'a> {
    pub(crate) fn new(to_school: f64, areas: &'a Areas) -> Self {
        Self { to_school, areas }
    }
}

/// Separate possible pairs, not separate road networks: a trip may use any open street.
struct SchoolDistricts {
    homes: Vec<u32>,
    schools: Vec<u32>,
}

struct SchoolDoors {
    junctions: Vec<Vec<usize>>,
    districts: Option<SchoolDistricts>,
}

impl SchoolDoors {
    fn groups(&self) -> impl Iterator<Item = u32> + use<> {
        // Only visit groups that have a school with road frontage.
        let occupied = self
            .junctions
            .iter()
            .enumerate()
            .filter(|(_, at)| !at.is_empty())
            .fold(0u16, |mask, (school, _)| {
                let group = self.districts.as_ref().map_or(0, |it| it.schools[school]);
                mask | (1 << group)
            });
        (0..=MOST_AREAS).filter(move |group| occupied & (1 << group) != 0)
    }

    fn school_in(&self, school: usize, group: u32) -> bool {
        self.districts
            .as_ref()
            .is_none_or(|districts| districts.schools[school] == group)
    }

    fn home_in(&self, home: usize, group: u32) -> bool {
        self.districts
            .as_ref()
            .is_none_or(|districts| districts.homes[home] == group)
    }

    /// Which sites can reach any eligible school, regardless of funded capacity.
    fn known_sites(&self, streets: &Streets, doors: &Doors) -> Vec<(usize, f64)> {
        let mut searcher = Searcher::default();
        if self.districts.is_none() {
            let all: Vec<_> = self.junctions.iter().flatten().copied().collect();
            return doors
                .within(streets, &mut searcher, (&all, true), f64::INFINITY)
                .0;
        }
        let mut known = Vec::new();
        for group in self.groups() {
            let starts: Vec<_> = self
                .junctions
                .iter()
                .enumerate()
                .filter(|&(school, _)| self.school_in(school, group))
                .flat_map(|(_, starts)| starts.iter().copied())
                .collect();
            if starts.is_empty() {
                continue;
            }
            let (found, _) = doors.within(streets, &mut searcher, (&starts, true), f64::INFINITY);
            known.extend(
                found
                    .into_iter()
                    .filter(|&(home, _)| self.home_in(home, group)),
            );
        }
        known
    }

    /// Capacity at schools with a route from at least one eligible pupil.
    fn reachable_seats(
        &self,
        streets: &Streets,
        sites: &[Site],
        wants: &[f64],
        seats: &[f64],
    ) -> f64 {
        let mut in_reach = vec![false; seats.len()];
        let mut board = Board::default();
        let mut reached = HashSet::new();
        let network = streets.network;
        let cost = |way: usize| streets.costs[way];
        for group in self.groups() {
            let schools = self
                .junctions
                .iter()
                .enumerate()
                .filter(|&(school, _)| self.school_in(school, group));
            let ends = network.ends(schools.clone().flat_map(|(_, at)| at.iter().copied()));
            let homes: Vec<_> = (0..sites.len())
                .filter(|&home| wants[home] > 0.0 && self.home_in(home, group))
                .flat_map(|home| streets.doors(sites[home].cell))
                .collect();
            if homes.is_empty() {
                continue;
            }
            reached.clear();
            network.near(
                &mut board,
                (&homes, false),
                &ends,
                f64::INFINITY,
                cost,
                |at, _| reached.insert(at),
            );
            for (school, at) in schools {
                in_reach[school] = at.iter().any(|it| reached.contains(it));
            }
        }
        seats
            .iter()
            .zip(in_reach)
            .filter(|&(_, reached)| reached)
            .fold(0.0, |sum, (seats, _)| sum + seats)
    }
}

struct Seating {
    /// The nearest school of each site is always among them.
    near: Near,
    shares: Vec<Vec<Share>>,
    /// The seats that are left.
    free: Vec<f64>,
}

/// Finds a seat for as many as possible, however far away it is. The junctions beside each
/// school are `schools`.
///
/// Most find one nearby, so ways are looked for farther and farther out, until nobody could
/// find a seat that they do not know yet.
fn seat_all(
    workers: &Workers,
    streets: &Streets,
    doors: &Doors,
    doors_of_schools: &SchoolDoors,
    wants: &[f64],
    seats: &[f64],
    to_school: f64,
) -> Seating {
    let sites = wants.len();
    let schools = &doors_of_schools.junctions;
    let known = doors_of_schools.known_sites(streets, doors);
    let same = vec![0.0; schools.len()];
    let mut limit = FIRST_WAY_TO_SCHOOL;
    // There are fewer schools than homes, so ways are looked for from the schools. Those that
    // were full are full again, so what is farther away from them does not matter.
    let mut wider: Vec<_> = (0..schools.len()).collect();
    let mut reached = vec![(Vec::new(), true); schools.len()];
    loop {
        let found = workers.map(wider.len(), Searcher::default, |searcher, at| {
            let school = wider[at];
            let to = (&schools[school][..], true);
            let (mut found, is_cut) = doors.within(streets, searcher, to, limit);
            if let Some(districts) = &doors_of_schools.districts {
                found.retain(|&(home, _)| districts.homes[home] == districts.schools[school]);
            }
            for (_, ticks) in &mut found {
                *ticks *= to_school;
            }
            (found, is_cut)
        });
        for (&school, found) in wider.iter().zip(found) {
            reached[school] = found;
        }
        let lists: Vec<_> = reached.iter().map(|it| &it.0[..]).collect();
        let near = Near::new(sites, &lists, &same);
        let mut free = seats.to_vec();
        let (shares, is_short) = assign(wants, &mut free, &same, &near);
        let is_known = known.iter().all(|&(site, _)| !near.to(site).is_empty());
        let has_use = |school: usize| !is_known || is_short && free[school] > TOLERANCE;
        wider = (0..schools.len())
            .filter(|&school| reached[school].1 && has_use(school))
            .collect();
        if wider.is_empty() {
            return Seating { near, shares, free };
        }
        limit *= 2.0;
    }
}

/// Sends pupils to schools of a kind that have seats, the shortest ways first. `wants` is how
/// many pupils live at each site. Access follows school districts and actual travel.
pub(crate) fn schooling(
    workers: &Workers,
    streets: Streets,
    services: &Services,
    kind: ServiceKind,
    Served { sites, doors }: &Served,
    wants: &[f64],
    policy: SchoolAccess<'_>,
) -> Enrollment {
    let pupils = wants.iter().fold(0.0, |sum, pupils| sum + pupils);
    let mut result = Schooling {
        pupils,
        reachable: 0.0,
        enrolled: 0.0,
        effective_seats: 0.0,
        without_seat: 0.0,
        average_ticks: 0.0,
        quality: 1.0,
    };
    let schools = services.of_kind(kind);
    let seats: Vec<_> = schools.iter().map(|school| room(school, 0.0)).collect();
    let schools_at = SchoolDoors {
        junctions: schools.iter().map(|it| streets.doors(it.cell)).collect(),
        districts: policy
            .areas
            .has_school_districts()
            .then(|| SchoolDistricts {
                homes: sites
                    .iter()
                    .map(|it| policy.areas.school_district(it.cell))
                    .collect(),
                schools: schools
                    .iter()
                    .map(|it| policy.areas.school_district(it.cell))
                    .collect(),
            }),
    };
    let Seating { near, shares, free } = seat_all(
        workers,
        &streets,
        doors,
        &schools_at,
        wants,
        &seats,
        policy.to_school,
    );

    let work = schools.iter().zip(seats.iter().zip(&free));
    let work = work.map(|(school, (&possible, left))| {
        let done = possible - left;
        (school.cell, Work { done, possible })
    });
    let work = work.collect();

    let nearness = |travel: f64| clamp01(1.0 - travel / LONGEST_WAY_TO_SCHOOL);
    let (mut enrolled_ticks, mut nearest_ticks) = (0.0, 0.0);
    let mut runs = Vec::new();
    let mut access = Vec::with_capacity(sites.len());
    for (site, shares) in shares.iter().enumerate() {
        let nearest = near.to(site).first().map(|it| it.1);
        if wants[site] <= 0.0 {
            access.push(nearest.map_or(0.0, nearness));
            continue;
        }
        if let Some(nearest) = nearest {
            result.reachable += wants[site];
            nearest_ticks += nearest * wants[site];
        }
        for share in shares {
            result.enrolled += share.amount;
            enrolled_ticks += share.travel * share.amount;
            runs.push((sites[site].cell, schools[share.facility].cell, share.amount));
        }
        access.push(served(wants[site], shares, nearness));
    }
    let mut classes = Classes::new();
    if pupils == 0.0 {
        return Enrollment {
            report: result,
            classes,
            runs,
            access,
            work,
        };
    }

    result.effective_seats = schools_at.reachable_seats(&streets, sites, wants, &seats);
    result.without_seat = f64::max(0.0, result.reachable - result.enrolled);
    let mut share_near = 0.0;
    if result.reachable > 0.0 {
        result.average_ticks = if result.enrolled > TOLERANCE {
            enrolled_ticks / result.enrolled
        } else {
            nearest_ticks / result.reachable
        };
        share_near = nearness(result.average_ticks) * (result.reachable / pupils);
    }
    let mut teaching = 1.0;
    if result.enrolled > TOLERANCE {
        let sum = schools.iter().enumerate().fold(0.0, |sum, (at, school)| {
            let enrolled = f64::max(0.0, seats[at] - free[at]);
            if enrolled <= TOLERANCE {
                return sum;
            }
            classes.insert(school.cell, enrolled);
            sum + school.teaching_quality(enrolled) * enrolled
        });
        teaching = sum / result.enrolled;
    }
    let effectiveness = services.effectiveness(Department::Education);
    result.quality =
        clamp01(clamp01(result.enrolled / pupils) * share_near * effectiveness * teaching);
    Enrollment {
        report: result,
        classes,
        runs,
        access,
        work,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cmp::Ordering;
    use std::collections::BinaryHeap;

    /// A facility that a site turns to next.
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Choice {
        cost: f64,
        facility: usize,
        site: usize,
    }

    impl Eq for Choice {}

    impl Ord for Choice {
        /// The nearest is the greatest, for a heap. Among equal ones, the first facility comes
        /// first, then the first site.
        fn cmp(&self, other: &Self) -> Ordering {
            let places = |it: &Self| (it.facility, it.site);
            let by_cost = other.cost.total_cmp(&self.cost);
            by_cost.then_with(|| places(other).cmp(&places(self)))
        }
    }

    impl PartialOrd for Choice {
        fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
            Some(self.cmp(other))
        }
    }

    fn near(
        sites: usize,
        preparation: &[f64],
        travel: impl Fn(usize, usize) -> Option<f64>,
    ) -> Near {
        let reached = |facility| -> Vec<_> {
            let all = (0..sites).filter_map(|site| Some((site, travel(facility, site)?)));
            all.collect()
        };
        let reached: Vec<_> = (0..preparation.len()).map(reached).collect();
        let lists: Vec<_> = reached.iter().map(|it| &it[..]).collect();
        Near::new(sites, &lists, preparation)
    }

    /// Served on a line, by how far along they are.
    fn shares(facilities: &[(f64, f64)], sites: &[(f64, f64)]) -> (Vec<Vec<Share>>, Vec<f64>) {
        let wants: Vec<_> = sites.iter().map(|it| it.1).collect();
        let mut room: Vec<_> = facilities.iter().map(|it| it.1).collect();
        let none = vec![0.0; facilities.len()];
        let near = near(sites.len(), &none, |facility, site| {
            Some(f64::abs(facilities[facility].0 - sites[site].0))
        });
        let (shares, _) = assign(&wants, &mut room, &none, &near);
        (shares, room)
    }

    fn sums(shares: &[Vec<Share>]) -> Vec<f64> {
        let sum = |shares: &Vec<Share>| shares.iter().fold(0.0, |sum, it| sum + it.amount);
        shares.iter().map(sum).collect()
    }

    #[test]
    fn the_shortest_ways_come_first() {
        let sites = [(50.0, 4.0), (10.0, 4.0), (20.0, 4.0)];
        let (all, room) = shares(&[(0.0, 6.0)], &sites);
        assert_eq!(sums(&all), [0.0, 4.0, 2.0]);
        assert_eq!(room, [0.0]);
    }

    #[test]
    fn those_who_find_a_place_full_go_on_to_the_next() {
        let (all, room) = shares(&[(0.0, 5.0), (100.0, 5.0)], &[(10.0, 4.0), (20.0, 4.0)]);
        assert_eq!(sums(&all), [4.0, 4.0]);
        let travels: Vec<_> = all[1].iter().map(|it| (it.facility, it.travel)).collect();
        assert_eq!(travels, [(0, 20.0), (1, 80.0)]);
        assert_eq!(room, [0.0, 2.0]);
    }

    #[test]
    fn nobody_does_more_than_they_can() {
        let sites: Vec<_> = (0..40).map(|at| (f64::from(at * 7 % 40), 1.3)).collect();
        let facilities = [(5.0, 9.0), (5.0, 9.0), (30.0, 7.5)];
        let (all, room) = shares(&facilities, &sites);
        let mut given = [0.0; 3];
        for share in all.iter().flatten() {
            given[share.facility] += share.amount;
        }
        for ((given, left), (_, had)) in given.iter().zip(room).zip(facilities) {
            assert!(left >= 0.0 && f64::abs(given + left - had) < 1e-9);
        }
        assert!(sums(&all).iter().all(|&it| it <= 1.3 + 1e-9));
    }

    /// The rule as such: everyone asks all facilities again when one was full.
    fn one_by_one(
        wants: &[f64],
        room: &mut [f64],
        preparation: &[f64],
        travel: impl Fn(usize, usize) -> Option<f64>,
    ) -> Vec<Vec<Share>> {
        // The next one after a facility that was full.
        let next = |site: usize, after: Option<Choice>| {
            let choices = (0..preparation.len()).filter_map(|facility| {
                let cost = travel(facility, site)? + preparation[facility];
                Some(Choice {
                    cost,
                    facility,
                    site,
                })
            });
            let choices = choices.filter(|it| after.is_none_or(|after| *it < after));
            choices.max()
        };
        let mut shares = vec![Vec::new(); wants.len()];
        let mut left = wants.to_vec();
        let sites = (0..wants.len()).filter(|&site| wants[site] > 0.0);
        let mut choices: BinaryHeap<_> = sites.filter_map(|site| next(site, None)).collect();
        while let Some(choice) = choices.pop() {
            let Choice { facility, site, .. } = choice;
            let amount = f64::min(left[site], room[facility]);
            if amount > TOLERANCE {
                room[facility] -= amount;
                left[site] -= amount;
                let travel = travel(facility, site).unwrap_or(0.0);
                shares[site].push(Share {
                    facility,
                    amount,
                    travel,
                });
            }
            if left[site] > TOLERANCE {
                choices.extend(next(site, Some(choice)));
            }
        }
        shares
    }

    #[test]
    fn facilities_that_are_full_need_not_be_asked_again() {
        // Few steps, so that many ways are equally long.
        let mut seed = 7_u64;
        let mut roll = |below: u64| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((seed >> 33) % below) as f64
        };
        let mut went_on = 0;
        for _ in 0..300 {
            let (facilities, sites) = (1 + roll(9) as usize, roll(40) as usize);
            let ways: Vec<_> = (0..facilities * sites)
                .map(|_| (roll(6) > 0.0).then_some(roll(12) * 2.5))
                .collect();
            let wants: Vec<_> = (0..sites)
                .map(|_| f64::max(0.0, roll(8) - 1.0) * 0.7)
                .collect();
            let preparation: Vec<_> = (0..facilities).map(|_| roll(3)).collect();
            let mut room: Vec<_> = (0..facilities).map(|_| roll(20)).collect();
            let mut other = room.clone();
            let travel = |facility: usize, site: usize| ways[site * facilities + facility];
            let near = near(sites, &preparation, travel);
            let (shares, _) = assign(&wants, &mut room, &preparation, &near);
            assert_eq!(shares, one_by_one(&wants, &mut other, &preparation, travel));
            assert_eq!(room, other);
            went_on += shares.iter().filter(|it| it.len() > 1).count();
        }
        assert!(went_on > 100, "{went_on}");
    }

    #[test]
    fn seats_are_found_as_if_everyone_knew_all_schools() {
        use prism_world::random::SeededRandom;

        use crate::roads::{RoadKind, Roads};

        const WIDTH: usize = 24;
        let mut random = SeededRandom::new(11);
        let (mut far, mut unreached, mut without) = (0, 0, 0);
        for _ in 0..120 {
            let mut roll = |below: f64| (random.next_f64() * below).floor();
            let roads = (0..WIDTH * WIDTH).map(|_| (roll(10.0) < 7.0).then_some(RoadKind::Local));
            let network = Network::build(&Roads::from_cells(roads.collect()), WIDTH);
            let ways = network.carriageways().len();
            // Each direction has its own, and some are closed.
            let costs = (0..ways).map(|_| match roll(20.0) {
                0.0 => f64::INFINITY,
                it => it * 10.0,
            });
            let costs: Vec<_> = costs.collect();
            let streets = Streets {
                network: &network,
                grid: Grid {
                    width: WIDTH,
                    height: WIDTH,
                },
                costs: &costs,
            };
            let mut doors = |count: usize| -> Vec<Vec<usize>> {
                let mut door = || roll(network.junctions().len() as f64) as usize;
                (0..count).map(|_| vec![door(), door()]).collect()
            };
            let (schools, homes) = (doors(6), doors(80));
            let wants: Vec<_> = (0..80).map(|_| f64::max(0.0, roll(9.0) - 2.0)).collect();
            let seats: Vec<_> = (0..6).map(|_| roll(80.0)).collect();
            let to_school = 0.7;

            let ends = network.ends(homes.iter().flatten().copied());
            let costs = |way: usize| costs[way];
            let table = schools.iter().map(|school| {
                let mut board = Board::default();
                network.costs_to(&mut board, school, &ends, f64::INFINITY, costs)
            });
            let table: Vec<_> = table.collect();
            let travel = |school: usize, home: usize| {
                let doors = homes[home].iter().filter_map(|&at| table[school][at]);
                Some(doors.min_by(f64::total_cmp)? * to_school)
            };
            let mut free = seats.clone();
            let expected = one_by_one(&wants, &mut free, &[0.0; 6], travel);

            let doors = Doors::new(&network, &homes);
            let mut school_doors = SchoolDoors {
                junctions: schools,
                districts: None,
            };
            for workers in [1, 3] {
                let workers = Workers::threads(workers);
                let found = seat_all(
                    &workers,
                    &streets,
                    &doors,
                    &school_doors,
                    &wants,
                    &seats,
                    to_school,
                );
                assert_eq!(found.shares, expected);
                assert_eq!(found.free, free);
                for home in 0..homes.len() {
                    let ways = (0..6).filter_map(|school| travel(school, home));
                    let nearest = found.near.to(home).first().map(|it| it.1);
                    assert_eq!(nearest, ways.min_by(f64::total_cmp));
                    unreached += usize::from(nearest.is_none());
                }
            }
            // Run the same exact oracle with three distinct enrollment groups,
            // including open schools. Roads themselves are still unrestricted.
            let districts = SchoolDistricts {
                homes: (0..80).map(|home| home % 3).collect(),
                schools: (0..6).map(|school| school % 3).collect(),
            };
            let district_travel = |school: usize, home: usize| {
                if districts.schools[school] == districts.homes[home] {
                    travel(school, home)
                } else {
                    None
                }
            };
            let mut district_free = seats.clone();
            let district_expected =
                one_by_one(&wants, &mut district_free, &[0.0; 6], district_travel);
            let district_nearest: Vec<_> = (0..homes.len())
                .map(|home| {
                    (0..6)
                        .filter_map(|school| district_travel(school, home))
                        .min_by(f64::total_cmp)
                })
                .collect();
            school_doors.districts = Some(districts);
            for workers in [1, 3] {
                let found = seat_all(
                    &Workers::threads(workers),
                    &streets,
                    &doors,
                    &school_doors,
                    &wants,
                    &seats,
                    to_school,
                );
                assert_eq!(found.shares, district_expected);
                assert_eq!(found.free, district_free);
                for (home, nearest) in district_nearest.iter().enumerate() {
                    assert_eq!(found.near.to(home).first().map(|it| it.1), *nearest);
                }
            }
            let ways = expected.iter().flatten().map(|it| it.travel);
            far += ways
                .filter(|it| it / to_school > FIRST_WAY_TO_SCHOOL)
                .count();
            without += expected.iter().filter(|it| it.is_empty()).count();
        }
        assert!(far > 50, "{far}");
        assert!(unreached > 50, "{unreached}");
        assert!(without > 50, "{without}");
    }
}
