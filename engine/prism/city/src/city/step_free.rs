//! Ramps and lifts in a city, and who gets to work because of them.

use super::features::InCity;
use super::{City, CityError};
use crate::step_free::StepFree;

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
        use crate::services::Department;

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
