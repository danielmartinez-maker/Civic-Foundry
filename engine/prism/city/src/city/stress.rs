//! Which households are under stress, and what they do about it.

use std::collections::BTreeMap;

use super::City;
use super::counselors::{CounselingDeskReport, DESK_RADIUS, desk_capacity};
use crate::community::worries;
use crate::homes::Home;
use crate::nightlife::OpeningHours;
use crate::opinion::with_work;
use crate::stress::{MORE_PATIENTS, Stress, debt, money, relief};
use crate::wealth::needs;

/// What weighs on everyone in a home alike, and what helps them.
struct Place {
    /// How hard it is to get where they want to.
    stuck: f64,
    supply: f64,
    /// Fire brigade, police and doctors.
    help: f64,
    schools: f64,
    noise: f64,
    air: f64,
    relief: f64,
}

impl City {
    /// Who is under stress in the whole city, and in each building.
    pub fn stress(&self) -> (Stress, BTreeMap<usize, Stress>) {
        let mut all = Stress::default();
        let mut buildings: BTreeMap<usize, Stress> = BTreeMap::new();
        for (home, stress) in self.stress_at_home() {
            all.include(&stress);
            let here = buildings.entry(home.address.cell).or_default();
            here.include(&stress);
        }
        (all, buildings)
    }

    /// Those who live in the same homes, together.
    pub(super) fn stress_at_home(&self) -> BTreeMap<Home, Stress> {
        self.stress_with(self.features.counselors.is_paid(), self.opening_hours)
    }

    /// The same if counselors help, or if they do not, and if shops are open that long.
    pub(super) fn stress_with(
        &self,
        has_counselors: bool,
        hours: OpeningHours,
    ) -> BTreeMap<Home, Stress> {
        self.stress_with_report(has_counselors, hours).0
    }

    pub(super) fn stress_with_report(
        &self,
        has_counselors: bool,
        hours: OpeningHours,
    ) -> (BTreeMap<Home, Stress>, Option<CounselingDeskReport>) {
        let desk = if has_counselors {
            self.desk_site()
        } else {
            None
        };
        let width = self.world.terrain().grid.width;
        let (parks, libraries) = (self.park_access(), self.library_access());
        let (noise, nights) = (self.noise_everywhere(), self.noise_at_night(hours));
        let (everywhere, usual) = (self.person_accessibility(), self.usual_nearness());
        let citywide_alone = worries(self.community().members());
        let (help, incomes) = (self.rent_help(), self.incomes());
        let cells = self.households.home_cells();
        let homes = self.cores.each(&cells, |&cell| {
            let alone = if self.community().area().is_some() {
                worries(self.community_members_at(cell))
            } else {
                citywide_alone
            };
            let quality = self.quality.get(&cell);
            let supplied = self.supply.buildings.get(&cell);
            let missing = |value: Option<f64>| 1.0 - value.unwrap_or(1.0);
            let counseling = if has_counselors && desk.is_none() {
                self.counseling_at(cell)
            } else {
                0.0
            };
            let lot = self.plots.lot_at(cell);
            let way = lot.map(|lot| self.way_there(lot, everywhere, &usual));
            let place = Place {
                stuck: 1.0 - way.unwrap_or(everywhere),
                supply: missing(supplied.map(|it| f64::min(it.power, it.water))),
                help: missing(
                    quality
                        .map(|it| (it.fire_safety + it.police_safety + it.healthcare_access) / 3.0),
                ),
                schools: missing(quality.map(|it| it.education_access)),
                noise: noise[cell] / 100.0 + nights.get(&cell).copied().unwrap_or(0.0),
                air: self.harm_at(cell),
                relief: relief(
                    parks.worth_at(self.streets(), cell),
                    libraries.worth_at(self.streets(), cell),
                ) + counseling
                    + self.traditions_at(cell),
            };
            let mut homes: Vec<(Home, Stress)> = Vec::new();
            let mut candidates = Vec::new();
            let local = desk.is_some_and(|site| {
                let distance = (cell % width).abs_diff(site.cell % width)
                    + (cell / width).abs_diff(site.cell / width);
                distance <= DESK_RADIUS && self.counseling_at(cell) > 0.0
            });
            let mut last: Option<(Home, f64)> = None;
            for means in self.households.means_at(cell, false, incomes) {
                let home = means.home;
                // Households in the same homes come one after another.
                let cost = match last {
                    Some((before, cost)) if before == home => cost,
                    _ => self.cost_at_home(home, help, incomes),
                };
                last = Some((home, cost));
                let (who, size) = (means.household.ages(), means.household.size());
                let works = who.youths + who.adults > 0.0;
                let strains = [
                    alone * money(means.income - cost, needs(size), means.savings, cost),
                    alone * debt(means.debt, cost),
                    1.0 - with_work(1.0 - means.jobless),
                    // Pensioners do not have to go anywhere each day.
                    if works {
                        place.stuck
                    } else {
                        place.stuck / 2.0
                    },
                    if who.children > 0.0 {
                        f64::midpoint(place.help, place.schools)
                    } else {
                        place.help
                    },
                    place.supply,
                    place.noise,
                    place.air,
                ];
                if local {
                    let mut baseline = Stress::default();
                    baseline.add(1.0, size, strains, place.relief);
                    if baseline.stressed_households > 0.0 {
                        candidates.push((
                            means.household.number,
                            home,
                            size,
                            strains,
                            place.relief,
                            baseline.stressed_households,
                            self.counseling_at(cell),
                        ));
                        continue;
                    }
                }
                if homes.last().is_none_or(|(last, _)| *last != home) {
                    homes.push((home, Stress::default()));
                }
                if let Some((_, stress)) = homes.last_mut() {
                    stress.add(1.0, size, strains, place.relief);
                }
            }
            (homes, candidates)
        });
        if desk.is_none() {
            return (
                homes.into_iter().flat_map(|(homes, _)| homes).collect(),
                None,
            );
        }
        let mut all = BTreeMap::<Home, Stress>::new();
        let mut candidates = Vec::new();
        for (homes, local) in homes {
            for (home, stress) in homes {
                all.entry(home).or_default().include(&stress);
            }
            candidates.extend(local);
        }
        candidates.sort_by(|a, b| b.5.total_cmp(&a.5).then(a.0.cmp(&b.0)));
        let capacity = desk.map_or(0, desk_capacity);
        let eligible = candidates.len() as u64;
        let served = eligible.min(capacity);
        let mut report = CounselingDeskReport {
            capacity,
            eligible,
            served,
            waiting: eligible - served,
            served_people: 0.0,
        };
        if served == 0 {
            return (self.stress_with(false, hours), Some(report));
        }
        for (index, (_, home, size, strains, relief, _, extra)) in
            candidates.into_iter().enumerate()
        {
            let selected = (index as u64) < served;
            if selected {
                report.served_people += size;
            }
            all.entry(home).or_default().add(
                1.0,
                size,
                strains,
                relief + if selected { extra } else { 0.0 },
            );
        }
        (all, Some(report))
    }

    /// How many residents clinics have to be ready for. Those under stress and the ill count
    /// more, and those whom a family doctor treats do not count.
    pub(super) fn future_patients(&self) -> u64 {
        let (stress, by_building) = self.stress();
        let more = stress.stressed_people * MORE_PATIENTS;
        let all = self.population() + more + self.extra_patients(&by_building);
        (all * self.family_doctors().left()) as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::life::Surroundings;
    use crate::stress::Strain;

    fn town(ticks: u64) -> City {
        let mut city = City::living().ok().unwrap();
        for _ in 0..ticks {
            city.step().unwrap();
        }
        city
    }

    #[test]
    fn everyone_with_a_home_is_counted_once() {
        let city = town(600);
        let (all, homes) = city.stress();
        let known = city.households().summary().households;
        assert!(known > 10.0 && (all.households - known).abs() < 1e-6);
        let sum = |part: fn(&Stress) -> f64| homes.values().fold(0.0, |sum, it| sum + part(it));
        assert!((sum(|it| it.stressed_people) - all.stressed_people).abs() < 1e-6);
        assert!((sum(|it| it.people) - all.people).abs() < 1e-6);
        assert!(all.share() > 0.0 && all.share() < 1.0, "{}", all.share());
    }

    #[test]
    fn noise_is_the_same_everywhere_as_in_one_place() {
        let city = town(200);
        let everywhere = city.noise_everywhere();
        assert!(everywhere.iter().filter(|&&it| it > 1.0).count() > 10);
        for (cell, &index) in everywhere.iter().enumerate() {
            if let Some(here) = city.noise_at(cell) {
                assert_eq!(here.index, index, "{cell}");
                assert!(here.index <= here.in_the_open, "{cell}");
            }
        }
    }

    #[test]
    fn power_cuts_and_missing_work_are_stress() {
        let mut city = town(600);
        let before = city.stress().0;
        let part = |stress: &Stress, strain| {
            let causes = stress.causes();
            causes
                .iter()
                .find(|it| it.0 == strain)
                .map_or(0.0, |it| it.1)
        };
        for building in city.supply.buildings.values_mut() {
            building.power = 0.0;
        }
        let dark = city.stress().0;
        assert!(dark.share() > before.share());
        assert!(part(&dark, Strain::Supply) > part(&before, Strain::Supply));
    }

    #[test]
    fn people_under_stress_need_doctors_more_often() {
        let city = town(600);
        let stressed = city.stress().0.stressed_people;
        let expected =
            city.population() + stressed * MORE_PATIENTS + city.extra_patients(&city.stress().1);
        assert!(stressed > 2.0);
        assert_eq!(city.future_patients(), expected as u64);
    }

    #[test]
    fn households_under_stress_have_fewer_children() {
        let city = town(600);
        let children = |stress: f64| {
            let mut households = city.households().clone();
            let before = households.summary().life_cycle.births;
            for month in 1..=120 {
                let tick = city.tick + 50 * month;
                let around = |_| Surroundings {
                    births: stress,
                    care: 1.0,
                    bad_air: 0.0,
                    unburied: 0.0,
                };
                households.live_month(tick, |_, _| 1e3, |_| 1.0, around);
            }
            households.summary().life_cycle.births - before
        };
        let (calm, stressed) = (children(1.0), children(0.5));
        assert!(calm > 10.0 && stressed > 0.0, "{calm} {stressed}");
        assert!(stressed < calm * 0.7, "{calm} {stressed}");
    }

    #[test]
    fn a_loaded_city_has_the_same_stress() {
        let mut city = town(300);
        let mut loaded = City::load(&serde_json::to_vec(&city.saved()).unwrap())
            .ok()
            .unwrap();
        for _ in 0..300 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert_eq!(city.stress(), loaded.stress());
        assert_eq!(city.population(), loaded.population());
    }
}
