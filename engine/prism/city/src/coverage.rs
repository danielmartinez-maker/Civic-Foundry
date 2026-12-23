//! How well services reach buildings.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap, HashSet};

use prism_domain::compat::city_save::{SavedAccess, Schooling};
use prism_world::drainage::Grid;
use prism_world::js_math::clamp01;
use serde::Serialize;

use crate::network::Network;
use crate::routes::Reach;
use crate::service_demand::{Needs, Site, homes};
use crate::services::{DEPARTMENTS, Department, Services};

/// Costs, and numbers of pupils, this close are the same.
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

    /// The cost of the cheapest route between two groups of junctions, of which the second
    /// are among the targets. Kept, so that asking again costs nothing.
    fn routes_to(self, targets: HashSet<usize>) -> impl FnMut(&[usize], &[usize]) -> Option<f64> {
        let mut from: HashMap<usize, Reach> = HashMap::new();
        move |starts, ends| {
            for &start in starts {
                from.entry(start).or_insert_with(|| {
                    let cost = |way: usize| self.costs[way];
                    self.network.reach(start, &targets, cost)
                });
            }
            let mut best: Option<(&Reach, usize, f64)> = None;
            for start in starts {
                let reach = &from[start];
                for &end in ends {
                    let Some(cost) = reach.cost_to(end) else {
                        continue;
                    };
                    let is_better = best.is_none_or(|(other, other_end, other_cost)| {
                        is_less(cost, other_cost, || {
                            self.compare_names((reach, end), (other, other_end))
                        })
                    });
                    if is_better {
                        best = Some((reach, end, cost));
                    }
                }
            }
            best.map(|(_, _, cost)| cost)
        }
    }

    /// The order of the names of routes, which are those of their streets.
    fn compare_names(&self, a: (&Reach, usize), b: (&Reach, usize)) -> Ordering {
        let [a, b] = [a, b].map(|(reach, end)| {
            let route = self.network.route_within(reach, end);
            let ways = route.map_or(Vec::new(), |route| route.carriageways);
            ways.into_iter().map(|way| {
                let way = self.network.carriageways()[way];
                (way.from, way.to)
            })
        });
        a.cmp(b)
    }
}

/// Whether a cost is lower. Those that are the same go by name.
fn is_less(cost: f64, best: f64, by_name: impl FnOnce() -> Ordering) -> bool {
    cost < best - TOLERANCE || (cost - best).abs() <= TOLERANCE && by_name().is_lt()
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

/// How well services reach each site. `busy` is the number of open calls of each
/// facility, by its position in the list.
pub fn access(
    streets: Streets,
    services: &Services,
    sites: &[Site],
    needs: &[Needs],
    waste: impl Fn(usize) -> f64,
    busy: &[f64],
) -> Vec<Access> {
    let doors: Vec<_> = sites.iter().map(|site| streets.doors(site.cell)).collect();
    let mut routes = streets.routes_to(doors.iter().flatten().copied().collect());
    let departments = DEPARTMENTS.map(|department| {
        let effectiveness = services.effectiveness(department);
        let facilities: Vec<_> = services
            .of(department)
            .into_iter()
            .map(|at| {
                let service = &services.list()[at];
                let turnaround = service
                    .definition
                    .fleet
                    .map_or(0.0, |fleet| fleet.turnaround_ticks);
                let capacity = service.operation().effective_capacity;
                Facility {
                    doors: streets.doors(service.cell),
                    preparation: turnaround / effectiveness,
                    free: f64::max(0.0, capacity - f64::max(0.0, busy[at])),
                }
            })
            .collect();
        (department, facilities)
    });

    let mut all = Vec::with_capacity(sites.len());
    for ((site, needs), doors) in sites.iter().zip(needs).zip(&doors) {
        let mut access = Access::default();
        for (department, facilities) in &departments {
            let need = match department {
                Department::Fire => needs.fire,
                Department::Police => needs.police,
                Department::Healthcare => needs.healthcare,
                Department::Education => needs.pupils,
                Department::Garbage => f64::max(1.0, waste(site.cell)),
            };
            let mut best = None;
            for facility in facilities {
                let Some(travel) = routes(&facility.doors, doors) else {
                    continue;
                };
                let cost = travel + facility.preparation;
                // Facilities come in the order of their names.
                let keep_first = || Ordering::Greater;
                if best.is_none_or(|(best, _)| is_less(cost, best, keep_first)) {
                    let nearness = clamp01(1.0 - travel / department.longest_ticks());
                    let share = if need <= 0.0 {
                        1.0
                    } else {
                        clamp01(facility.free / need)
                    };
                    best = Some((cost, nearness * share));
                }
            }
            *access.of_mut(*department) = best.map_or(0.0, |(_, access)| access);
        }
        all.push(access);
    }
    all
}

struct Facility {
    doors: Vec<usize>,
    /// Ticks until a crew is on its way.
    preparation: f64,
    /// Capacity that no call takes up.
    free: f64,
}

/// Pupils by the cell of their school. Those without any may be missing.
pub(crate) type Classes = HashMap<usize, f64>;

/// Sends pupils to the nearest schools with seats. `needs` belong to the sites.
pub fn schooling(
    streets: Streets,
    services: &Services,
    sites: &[Site],
    needs: &[Needs],
) -> (Schooling, Classes) {
    // Only homes have pupils.
    let pupils = needs.iter().fold(0.0, |sum, needs| sum + needs.pupils);
    let mut result = Schooling {
        pupils,
        reachable: 0.0,
        enrolled: 0.0,
        effective_seats: 0.0,
        without_seat: 0.0,
        average_ticks: 0.0,
        quality: 1.0,
    };
    let mut classes = Classes::new();
    if pupils == 0.0 {
        return (result, classes);
    }
    debug_assert!(homes(sites).next().is_some());

    let schools: Vec<_> = services
        .of(Department::Education)
        .into_iter()
        .map(|at| &services.list()[at])
        .map(|school| (school, streets.doors(school.cell)))
        .collect();
    let seats: Vec<_> = schools
        .iter()
        .map(|(school, _)| school.operation().effective_capacity)
        .collect();
    let mut free = seats.clone();
    let mut in_reach = BTreeSet::new();
    let targets = schools.iter().flat_map(|(_, doors)| doors).copied();
    let mut routes = streets.routes_to(targets.collect());
    let mut travel = 0.0;
    for (site, needs) in sites.iter().zip(needs) {
        if needs.pupils <= 0.0 {
            continue;
        }
        let doors = streets.doors(site.cell);
        let mut choices: Vec<_> = schools
            .iter()
            .enumerate()
            .filter_map(|(at, (_, school))| Some((routes(&doors, school)?, at)))
            .collect();
        in_reach.extend(choices.iter().map(|&(_, at)| at));
        // Equal ones stay in the order of their names.
        choices.sort_by(|a, b| a.0.total_cmp(&b.0));
        let Some(&(nearest, _)) = choices.first() else {
            continue;
        };
        result.reachable += needs.pupils;
        travel += nearest * needs.pupils;
        let mut left = needs.pupils;
        for (_, at) in choices {
            if left <= TOLERANCE {
                break;
            }
            let taken = f64::min(left, free[at]);
            free[at] -= taken;
            result.enrolled += taken;
            left -= taken;
        }
    }

    result.effective_seats = in_reach.iter().fold(0.0, |sum, &at| sum + seats[at]);
    result.without_seat = f64::max(0.0, result.reachable - result.enrolled);
    let mut nearness = 0.0;
    if result.reachable > 0.0 {
        result.average_ticks = travel / result.reachable;
        let share = clamp01(1.0 - result.average_ticks / LONGEST_WAY_TO_SCHOOL);
        nearness = share * (result.reachable / pupils);
    }
    let mut teaching = 1.0;
    if result.enrolled > TOLERANCE {
        let sum = schools.iter().enumerate().fold(0.0, |sum, (at, school)| {
            let enrolled = f64::max(0.0, seats[at] - free[at]);
            if enrolled <= TOLERANCE {
                return sum;
            }
            classes.insert(school.0.cell, enrolled);
            sum + school.0.teaching_quality(enrolled) * enrolled
        });
        teaching = sum / result.enrolled;
    }
    let effectiveness = services.effectiveness(Department::Education);
    result.quality =
        clamp01(clamp01(result.enrolled / pupils) * nearness * effectiveness * teaching);
    (result, classes)
}
