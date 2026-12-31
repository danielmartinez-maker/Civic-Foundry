//! How well services reach buildings.

use std::cmp::Ordering;
use std::collections::{BTreeSet, BinaryHeap, HashMap};

use prism_domain::compat::city_save::{SavedAccess, Schooling};
use prism_world::drainage::Grid;
use prism_world::js_math::clamp01;
use serde::Serialize;

use crate::ecs::Workers;
use crate::network::Network;
use crate::routes::Board;
use crate::school_runs::SchoolRun;
use crate::service_demand::{Needs, Site};
use crate::services::{DEPARTMENTS, Department, Service, ServiceKind, Services};

/// Less than this is nothing.
const TOLERANCE: f64 = 1e-9;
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

/// The least that it costs to any of these junctions.
fn least(costs: &[Option<f64>], junctions: &[usize]) -> Option<f64> {
    let costs = junctions.iter().filter_map(|&junction| costs[junction]);
    costs.min_by(f64::total_cmp)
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

/// How long the ways from some facilities to all sites take, one site after the other.
/// Endless if there is no way.
struct Travels {
    facilities: usize,
    ticks: Vec<f64>,
}

impl Travels {
    fn new(facilities: usize, sites: usize, travel: impl Fn(usize, usize) -> Option<f64>) -> Self {
        let mut ticks = Vec::with_capacity(facilities * sites);
        for site in 0..sites {
            let all = (0..facilities).map(|facility| travel(facility, site));
            ticks.extend(all.map(|it| it.unwrap_or(f64::INFINITY)));
        }
        Self { facilities, ticks }
    }

    /// Those with a way there, in the order of facilities.
    fn to(&self, site: usize) -> impl Iterator<Item = (usize, f64)> + '_ {
        let all = &self.ticks[site * self.facilities..][..self.facilities];
        all.iter()
            .copied()
            .enumerate()
            .filter(|it| it.1 < f64::INFINITY)
    }
}

/// Shares out what facilities can do, the shortest ways first, until nothing is left or nobody
/// needs more. `room` is what is left at each, and `preparation` how long each facility needs
/// before the way.
fn assign(
    wants: &[f64],
    room: &mut [f64],
    preparation: &[f64],
    travels: &Travels,
) -> Vec<Vec<Share>> {
    // The next one after a facility that was full. Those that are full by now have nothing
    // to give later either.
    let next = |site: usize, after: Option<Choice>, room: &[f64]| {
        let open = travels.to(site).filter(|&(it, _)| room[it] > TOLERANCE);
        let choices = open.map(|(facility, travel)| Choice {
            cost: travel + preparation[facility],
            facility,
            site,
        });
        let choices = choices.filter(|it| after.is_none_or(|after| *it < after));
        choices.max()
    };
    let mut shares = vec![Vec::new(); wants.len()];
    let mut left = wants.to_vec();
    let sites = (0..wants.len()).filter(|&site| wants[site] > 0.0);
    let mut choices: BinaryHeap<_> = sites.filter_map(|site| next(site, None, room)).collect();
    while let Some(choice) = choices.pop() {
        let Choice { facility, site, .. } = choice;
        let amount = f64::min(left[site], room[facility]);
        if amount > TOLERANCE {
            room[facility] -= amount;
            left[site] -= amount;
            shares[site].push(Share {
                facility,
                amount,
                travel: travels.ticks[site * travels.facilities + facility],
            });
        }
        if left[site] > TOLERANCE {
            choices.extend(next(site, Some(choice), room));
        }
    }
    shares
}

/// How well a department serves a site, from 0 to 1: the share of its need that someone takes
/// care of, by how near they are.
fn served(want: f64, shares: &[Share], nearness: impl Fn(f64) -> f64) -> f64 {
    let sum = shares
        .iter()
        .fold(0.0, |sum, it| sum + it.amount * nearness(it.travel));
    clamp01(sum / want)
}

/// How well services other than schools reach each site. `busy` is the number of open calls of
/// each facility, by its position in the list. `schools` is what `schooling` found.
pub fn access(
    workers: &Workers,
    streets: Streets,
    services: &Services,
    sites: &[Site],
    needs: &[Needs],
    busy: &[f64],
    schools: &[f64],
) -> (Vec<Access>, HashMap<usize, Work>) {
    let mut work = HashMap::new();
    let doors: Vec<_> = sites.iter().map(|site| streets.doors(site.cell)).collect();
    let ends = streets.network.ends(doors.iter().flatten().copied());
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
    let costs = workers.map(searches.len(), Board::default, |board, search| {
        let (department, at) = searches[search];
        let starts = streets.doors(list[at].cell);
        let cost = |way: usize| streets.costs[way];
        let limit = department.longest_ticks();
        streets
            .network
            .costs_from(board, &starts, &ends, limit, cost)
    });
    let mut costs = costs.into_iter();
    let costs: Vec<Vec<_>> = facilities
        .iter()
        .map(|all| costs.by_ref().take(all.len()).collect())
        .collect();
    let found = workers.map(
        others.len(),
        || (),
        |(), part| {
            let (department, facilities, costs) = (others[part], &facilities[part], &costs[part]);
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
            let travels = Travels::new(facilities.len(), sites.len(), |facility, site| {
                least(&costs[facility], &doors[site])
            });
            let wants: Vec<_> = needs.iter().map(|it| it.of(department)).collect();
            let possible = room.clone();
            let shares = assign(&wants, &mut room, &preparation, &travels);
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
                    let ways = travels.to(site).map(|it| nearness(it.1));
                    ways.fold(0.0, f64::max)
                }
            });
            (work.collect::<Vec<_>>(), access.collect::<Vec<_>>())
        },
    );
    for (&department, (done, found)) in others.iter().zip(found) {
        work.extend(done);
        for (access, found) in all.iter_mut().zip(found) {
            *access.of_mut(department) = found;
        }
    }
    (all, work)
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

/// Sends pupils to schools of a kind that have seats, the shortest ways first. `wants` is how
/// many pupils live at each site, and `to_school` how long they travel, of the usual.
pub fn schooling(
    workers: &Workers,
    streets: Streets,
    services: &Services,
    kind: ServiceKind,
    sites: &[Site],
    wants: &[f64],
    to_school: f64,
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
    let doors: Vec<_> = sites.iter().map(|site| streets.doors(site.cell)).collect();
    let starts = streets.network.ends(doors.iter().flatten().copied());
    // There are fewer schools than homes, so ways are looked for from the schools.
    let ways = workers.map(schools.len(), Board::default, |board, at| {
        let cost = |way: usize| streets.costs[way];
        let ends = streets.doors(schools[at].cell);
        let network = streets.network;
        network.costs_to(board, &ends, &starts, f64::INFINITY, cost)
    });
    let travels = Travels::new(schools.len(), sites.len(), |school, site| {
        Some(least(&ways[school], &doors[site])? * to_school)
    });
    let mut free = seats.clone();
    let shares = assign(wants, &mut free, &vec![0.0; schools.len()], &travels);

    let work = schools.iter().zip(seats.iter().zip(&free));
    let work = work.map(|(school, (&possible, left))| {
        let done = possible - left;
        (school.cell, Work { done, possible })
    });
    let work = work.collect();

    let nearness = |travel: f64| clamp01(1.0 - travel / LONGEST_WAY_TO_SCHOOL);
    let mut in_reach = BTreeSet::new();
    let (mut enrolled_ticks, mut nearest_ticks) = (0.0, 0.0);
    let mut runs = Vec::new();
    let mut access = Vec::with_capacity(sites.len());
    for (site, shares) in shares.iter().enumerate() {
        let near = travels.to(site).map(|(school, ticks)| (ticks, school));
        if wants[site] <= 0.0 {
            access.push(near.map(|(ticks, _)| nearness(ticks)).fold(0.0, f64::max));
            continue;
        }
        let near: Vec<_> = near.collect();
        in_reach.extend(near.iter().map(|&(_, school)| school));
        let nearest = near.iter().map(|&(ticks, _)| ticks).min_by(f64::total_cmp);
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

    result.effective_seats = in_reach.iter().fold(0.0, |sum, &at| sum + seats[at]);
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

    /// Places on a line, by how far along they are.
    fn shares(facilities: &[(f64, f64)], sites: &[(f64, f64)]) -> (Vec<Vec<Share>>, Vec<f64>) {
        let wants: Vec<_> = sites.iter().map(|it| it.1).collect();
        let mut room: Vec<_> = facilities.iter().map(|it| it.1).collect();
        let travels = Travels::new(facilities.len(), sites.len(), |facility, site| {
            Some(f64::abs(facilities[facility].0 - sites[site].0))
        });
        let none = vec![0.0; facilities.len()];
        let shares = assign(&wants, &mut room, &none, &travels);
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
            let travels = Travels::new(facilities, sites, travel);
            let shares = assign(&wants, &mut room, &preparation, &travels);
            assert_eq!(shares, one_by_one(&wants, &mut other, &preparation, travel));
            assert_eq!(room, other);
            went_on += shares.iter().filter(|it| it.len() > 1).count();
        }
        assert!(went_on > 100, "{went_on}");
    }
}
