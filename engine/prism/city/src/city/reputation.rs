//! What people say about the districts of a city.

use super::City;
use crate::reputation::deserved;

/// What people know of a district where somebody lives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Named {
    /// Its position in `City::district_reports`.
    pub district: usize,
    /// What people say about it, from -1 to 1.
    pub reputation: f64,
    /// What it deserves now, from -1 to 1. Its name goes there with time.
    pub deserved: f64,
}

impl City {
    /// What people say about the district of a cell, from -1 to 1.
    pub fn reputation_at(&self, cell: usize) -> f64 {
        let district = self.field_services.districts.by_cell.get(cell);
        let district = district.copied().flatten();
        district.map_or(0.0, |it| self.reputations.of(it))
    }

    /// The districts where people live, in their order. None if there is only one: then
    /// there is nothing to compare it with.
    pub fn named_districts(&self) -> Vec<Named> {
        let opinion = self.public_opinion();
        let Some(city) = opinion.city.filter(|_| opinion.districts.len() > 1) else {
            return Vec::new();
        };
        let districts = opinion.districts.iter().map(|(at, it)| Named {
            district: *at,
            reputation: self.reputations.of(*at),
            deserved: deserved(it, &city),
        });
        districts.collect()
    }

    /// Once a month, before anyone looks for a home.
    pub(super) fn hear_of_districts(&mut self) {
        let districts = self.named_districts();
        let districts = districts.iter().map(|it| (it.district, it.deserved));
        let recovery = self.image_campaign().pace();
        self.reputations.pass_month(&districts.collect(), recovery);
    }

    pub(super) fn saved_reputations(&self) -> Option<prism_domain::reputation::SavedReputations> {
        self.reputations.saved(&self.field_services.districts.names)
    }

    #[cfg(test)]
    pub(crate) fn name_district(&mut self, cell: usize, value: f64) {
        let names = &self.field_services.districts.names;
        let at = self.field_services.districts.by_cell[cell].unwrap();
        let saved = prism_domain::reputation::SavedReputations([(names[at].clone(), value)].into());
        self.reputations = crate::reputation::Reputations::load(Some(saved), names)
            .ok()
            .unwrap();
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

    #[test]
    fn homes_in_a_district_with_a_good_name_cost_more() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 20);
        let (&home, _) = city.households().housed().iter().next().unwrap();
        let rent = |value: f64| {
            let mut city = city.clone();
            city.name_district(home.address.cell, value);
            city.price_homes(city.person_accessibility());
            city.market()
                .offer(home.address, home.tenure)
                .unwrap()
                .monthly_cost
        };
        let (bad, good) = (rent(-1.0), rent(1.0));
        assert!(bad < good && good < bad * 1.1, "{bad} {good}");
    }

    #[test]
    fn districts_get_a_name_and_a_loaded_city_knows_it() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 310);
        let districts = city.named_districts();
        assert!(districts.len() > 1, "{districts:?}");
        assert!(
            districts.iter().any(|it| it.reputation != 0.0),
            "{districts:?}"
        );
        assert!(districts.iter().all(|it| it.deserved.abs() <= 1.0));
        let save = serde_json::to_vec(&city.saved()).unwrap();
        let mut loaded = City::load(&save).ok().unwrap();
        assert_eq!(loaded.named_districts(), districts);
        pass(&mut city, 60);
        pass(&mut loaded, 60);
        let [here, there] = [&city, &loaded].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert!(here == there);
    }
}
