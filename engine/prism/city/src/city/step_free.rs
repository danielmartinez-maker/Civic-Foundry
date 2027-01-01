//! Ramps and lifts in a city, and who gets to work because of them.

use super::features::InCity;
use super::{City, CityError};
use crate::services::Department;
use crate::step_free::{ReachSite, ServiceReach, StepFree};
use std::collections::BTreeMap;

impl InCity for StepFree {
    const REFUSED: CityError = CityError::StepFree;

    fn read(&self, city: &City) -> f64 {
        city.population()
    }
}

impl City {
    pub fn step_free(&self) -> &StepFree {
        &self.features.step_free
    }

    /// Builds and maintains ramps and lifts from now on, or no longer.
    pub(super) fn do_build_step_free(&mut self, is_built: bool) {
        self.features.step_free.build(is_built);
    }

    /// What ramps and lifts cost this month, if the city cares for them.
    pub fn step_free_cost(&self) -> f64 {
        self.features.step_free.cost(self.population())
    }

    /// The share of the workers who get to work, from 0 to 1.
    pub fn way_to_work(&self) -> f64 {
        self.features.step_free.helped(self.person_accessibility())
    }

    /// Samples the existing coverage of residents' occupied buildings; people
    /// without homes or without a measurement remain unknown. Only called
    /// on demand, without changing coverage, the clock, or the simulation.
    pub fn service_reach(&self, department: Department) -> ServiceReach {
        const SHOWN: usize = 8;
        let mut audit = ServiceReach::default();
        let mut sites: BTreeMap<usize, ReachSite> = BTreeMap::new();
        for household in self.households().all() {
            let home = household.home();
            let ages = household.ages();
            let counts =
                [ages.children, ages.youths, ages.adults, ages.seniors].map(|count| count as u64);
            let people = counts.iter().sum::<u64>();
            let access = home
                .and_then(|it| self.access_at(it.address.cell))
                .map(|it| it.of(department))
                .filter(|it| (0.0..=1.0).contains(it));
            if home.is_none() {
                audit.unhoused += people;
            }
            audit.total.record(access, people);
            for (group, count) in audit.by_age.iter_mut().zip(counts) {
                group.record(access, count);
            }
            if let Some((home, access)) = home.zip(access).filter(|&(_, access)| access < 1.0) {
                let cell = home.address.cell;
                let site = sites.entry(cell).or_insert(ReachSite {
                    cell,
                    residents: 0,
                    access,
                });
                site.residents += people;
            }
        }
        let mut worst: Vec<_> = sites.into_values().collect();
        audit.deficient_sites = worst.len();
        let gap = |site: &ReachSite| site.residents as f64 * (1.0 - site.access);
        worst.sort_unstable_by(|a, b| gap(b).total_cmp(&gap(a)).then(a.cell.cmp(&b.cell)));
        worst.truncate(SHOWN);
        audit.worst = worst;
        audit
    }

    /// The same if all of the city had ramps and lifts, or none.
    pub fn ways_to_work(&self) -> [f64; 2] {
        let access = self.person_accessibility();
        [access, StepFree::finished().helped(access)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    #[test]
    fn soc03_service_reach_partitions_actual_residents_and_missing_observations() {
        let mut city = City::living().ok().unwrap();
        city.access.clear();
        let people = city.households().people() as u64;
        assert!(people > 0);
        let unknown = city.service_reach(Department::Healthcare);
        assert_eq!(unknown.total.people(), people);
        assert_eq!(unknown.total.unknown, people);
        assert!(unknown.worst.is_empty());

        let homes = city.households().home_cells();
        for cell in homes {
            city.access.entry(cell).or_default().healthcare = 0.25;
        }
        let before = save(&city);
        let audit = city.service_reach(Department::Healthcare);
        assert_eq!(audit.total.people(), people);
        assert_eq!(
            audit.total.partial,
            people - city.households().homeless() as u64
        );
        assert_eq!(audit.total.unknown, city.households().homeless() as u64);
        assert_eq!(
            audit.by_age.iter().map(|it| it.people()).sum::<u64>(),
            people
        );
        assert!(!audit.worst.is_empty());
        assert_eq!(save(&city), before);
    }

    #[test]
    fn soc03_service_reach_distinguishes_measured_zero_full_and_unknown() {
        let mut city = City::living().ok().unwrap();
        let homes = city.households().home_cells();
        assert!(homes.len() >= 3);
        for (i, cell) in homes.iter().copied().enumerate() {
            city.access.entry(cell).or_default().healthcare = match i % 3 {
                0 => 0.0,
                1 => 1.0,
                _ => 0.5,
            };
        }
        let audit = city.service_reach(Department::Healthcare);
        assert!(audit.total.none > 0 && audit.total.full > 0 && audit.total.partial > 0);
        let mut counts = [0_u64; 4];
        for household in city.households().all() {
            let ages = household.ages();
            let groups = [ages.children, ages.youths, ages.adults, ages.seniors];
            for (count, group) in counts.iter_mut().zip(groups) {
                *count += group as u64;
            }
        }
        assert_eq!(audit.by_age.map(|it| it.people()), counts);
        let gap = |site: &ReachSite| site.residents as f64 * (1.0 - site.access);
        assert!(
            audit
                .worst
                .is_sorted_by(|a, b| { gap(a) > gap(b) || (gap(a) == gap(b) && a.cell < b.cell) })
        );
        assert!(audit.worst.len() <= 8);
        assert!(audit.deficient_sites >= audit.worst.len());
        assert_eq!(audit, city.service_reach(Department::Healthcare));
    }

    #[test]
    fn soc03_an_actual_city_snapshot_agrees_after_reload() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 50);
        let before = save(&city);
        let loaded = City::load(&before).unwrap();
        for department in crate::services::DEPARTMENTS {
            let audit = city.service_reach(department);
            assert_eq!(audit, loaded.service_reach(department));
            assert_eq!(audit.total.people(), city.households().people() as u64);
        }
        assert_eq!(save(&city), before);
    }

    #[test]
    fn soc03_demolition_and_continued_simulation_use_current_owners() {
        let mut city = City::living().ok().unwrap();
        let homes = city.households().home_cells();
        let cell = homes[0];
        let identity = city.buildings().id_at(cell).unwrap();
        for at in homes {
            city.access.entry(at).or_default().healthcare = if at == cell { 0.0 } else { 1.0 };
        }
        let before = save(&city);
        let initial = city.service_reach(Department::Healthcare);
        assert_eq!(initial.worst[0].cell, cell);
        assert_eq!(initial.total.people(), city.households().people() as u64);
        assert_eq!(save(&city), before);

        city.treasury.credit(100_000_000.0, "Test".into());
        city.tear_down(cell).unwrap();
        assert_eq!(city.buildings().cell_of(identity), None);
        let after_removal = city.service_reach(Department::Healthcare);
        assert!(after_removal.worst.iter().all(|site| site.cell != cell));
        assert_eq!(
            after_removal.total.people(),
            city.households().people() as u64
        );
        assert!(after_removal.total.unknown >= after_removal.unhoused);

        let checkpoint = save(&city);
        let mut loaded = City::load(&checkpoint).unwrap();
        assert_eq!(loaded.buildings().cell_of(identity), None);
        assert_eq!(loaded.service_reach(Department::Healthcare), after_removal);
        pass(&mut city, 50);
        pass(&mut loaded, 50);
        for department in crate::services::DEPARTMENTS {
            let sampled = city.service_reach(department);
            assert_eq!(sampled, loaded.service_reach(department));
            assert_eq!(sampled.total.people(), city.households().people() as u64);
            assert_eq!(
                sampled
                    .by_age
                    .iter()
                    .map(|group| group.people())
                    .sum::<u64>(),
                sampled.total.people()
            );
        }
        assert_eq!(save(&city), save(&loaded));
    }

    #[test]
    fn more_people_get_to_work_and_the_city_pays() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 150);
        let [without, with] = city.ways_to_work();
        assert!(without < with && with <= 1.0, "{without} {with}");
        assert_eq!(city.way_to_work(), without);
        assert_eq!(city.pass_month_of::<StepFree>(), 0.0);
        city.build_step_free(true);
        let price = city.step_free_cost();
        assert!(price > 0.0);
        assert_eq!(city.pass_month_of::<StepFree>(), price);
        for _ in 0..40 {
            city.pass_month_of::<StepFree>();
        }
        assert_eq!(city.way_to_work(), with);
        assert_eq!(city.economy_input().person_accessibility, with);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"stepFree\""));
        city.build_step_free(true);
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.step_free(), city.step_free());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["stepFree"]["done"] = serde_json::json!(2);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::StepFree));
    }
}
