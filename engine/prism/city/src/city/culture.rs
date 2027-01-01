//! Culture in the districts of a city.

use std::collections::BTreeMap;

use super::City;
use crate::culture::{Culture, Funding, price, relief, sights};

impl City {
    pub fn culture(&self) -> &Culture {
        &self.culture
    }

    /// Pays so much for clubs, choirs and theater groups from now on.
    pub(super) fn do_fund_culture(&mut self, funding: Funding) {
        self.culture.fund(funding);
    }

    /// What it would cost in a month with the people of now.
    pub fn culture_cost(&self, funding: Funding) -> f64 {
        self.population() * price(funding)
    }

    /// The share of what weighs on people in a building that traditions take away.
    pub(super) fn traditions_at(&self, cell: usize) -> f64 {
        let district = self.field_services.districts.by_cell[cell];
        district.map_or(0.0, |it| relief(self.culture.in_district(it)))
    }

    /// Residents by district.
    fn people_by_district(&self) -> BTreeMap<usize, f64> {
        let mut people = BTreeMap::new();
        for (&cell, count) in self.households.people_by_cell() {
            if let Some(district) = self.field_services.districts.by_cell[cell] {
                *people.entry(district).or_insert(0.0) += count;
            }
        }
        people.retain(|_, count| *count > 0.0);
        people
    }

    /// How strong traditions are for a usual resident, from 0 to 1.
    pub fn traditions(&self) -> f64 {
        if self.culture == Culture::default() {
            return 0.0;
        }
        let people = self.people_by_district();
        let all = people.values().fold(0.0, |sum, it| sum + it);
        let felt = people.iter().fold(0.0, |sum, (&district, count)| {
            sum + count * self.culture.in_district(district)
        });
        if all > 0.0 { felt / all } else { 0.0 }
    }

    /// How many shops they are worth to visitors.
    pub(super) fn culture_sights(&self) -> f64 {
        sights(self.traditions())
    }

    /// The end of a month. Returns what it cost.
    pub(super) fn settle_culture(&mut self) -> f64 {
        if self.culture == Culture::default() {
            return 0.0;
        }
        let lived_in = self.people_by_district().into_keys().collect();
        self.culture.pass_month(&lived_in);
        self.culture_cost(self.culture.funding())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    #[test]
    fn traditions_lower_stress_and_draw_visitors() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 850);
        let visitors = city.interest().visitors();
        let stressed = city.stress().0.stressed_households;
        assert_eq!(city.traditions(), 0.0);
        city.fund_culture(Funding::Generous);
        for _ in 0..60 {
            city.settle_culture();
        }
        assert!(city.traditions() > 0.8);
        assert!(city.interest().visitors() > visitors);
        assert!(city.stress().0.stressed_households < stressed);
    }

    #[test]
    fn it_costs_money_for_each_resident() {
        let mut city = City::living().ok().unwrap();
        let mut other = city.clone();
        city.fund_culture(Funding::Some);
        pass(&mut city, 40);
        pass(&mut other, 40);
        let less = other.treasury.balance() - city.treasury.balance();
        let population = other.population();
        assert!(
            (less - 0.5 * population).abs() < 0.05 * population,
            "{less}"
        );
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        assert!(
            !String::from_utf8(save(&city))
                .unwrap()
                .contains("\"culture\"")
        );
        city.fund_culture(Funding::Some);
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.culture(), city.culture());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["culture"]["traditions"][0]["strength"] = serde_json::json!(2);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("culture")));
    }
}
