//! Licences for what the college found out. Firms in other cities pay for them, and then make the
//! same things as those at home.

use prism_domain::research_licences::SavedResearchLicences;

use super::City;
use super::features::InCity;
use crate::features::Feature;
use crate::research::boost;

/// The reason for payments of firms elsewhere.
pub const LICENCES: &str = "Research licences";
/// What they pay in a month to a city that knows all that it can.
pub const MOST: f64 = 6_000.0;
/// How much of what factories at home gain is left while others know the same.
pub const LEFT: f64 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ResearchLicences {
    are_sold: bool,
    earned: f64,
}

impl Feature for ResearchLicences {
    type Saved = SavedResearchLicences;
    type Reads = ();

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedResearchLicences { are_sold, earned } = saved;
        Self { are_sold, earned }
    }

    fn to_saved(&self) -> Self::Saved {
        SavedResearchLicences {
            are_sold: self.are_sold,
            earned: self.earned,
        }
    }

    fn can_be(&self, _: u64) -> bool {
        (0.0..=MOST).contains(&self.earned)
    }

    /// The city pays nothing for them, see `pass`.
    fn pass_month(&mut self, (): ()) -> f64 {
        0.0
    }
}

impl InCity for ResearchLicences {
    fn read(&self, _: &City) {}
}

impl ResearchLicences {
    pub fn are_sold(&self) -> bool {
        self.are_sold
    }

    /// What the city got for the last month.
    pub fn earned(&self) -> f64 {
        self.earned
    }

    /// The end of a month in which the city knows so much, from 0 to 1. Returns what it gets.
    fn pass(&mut self, knowledge: f64) -> f64 {
        self.earned = if self.are_sold { MOST * knowledge } else { 0.0 };
        self.earned
    }
}

impl City {
    pub fn research_licences(&self) -> &ResearchLicences {
        &self.features.research_licences
    }

    pub(super) fn do_sell_licences(&mut self, are_sold: bool) {
        self.features.research_licences.are_sold = are_sold;
    }

    /// How much more factories make because of research, from 1.
    pub fn research_boost(&self) -> f64 {
        let left = if self.research_licences().are_sold {
            LEFT
        } else {
            1.0
        };
        boost(self.research().knowledge() * left)
    }

    /// Firms elsewhere pay for the month that ends.
    pub(super) fn sell_research(&mut self) {
        let knowledge = self.research().knowledge();
        let income = self.features.research_licences.pass(knowledge);
        if income > 0.0 {
            self.treasury.credit(income, LICENCES.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    /// A city that knows half of all there is, long after its college is gone.
    fn learned() -> City {
        let mut saved = serde_json::to_value(City::living().ok().unwrap().saved()).unwrap();
        saved["research"] = serde_json::json!({ "knowledge": 0.5 });
        City::load(saved.to_string().as_bytes()).unwrap()
    }

    #[test]
    fn others_pay_for_what_a_city_knows_and_its_factories_gain_less() {
        let mut city = learned();
        assert_eq!(city.research_boost(), boost(0.5));
        city.sell_licences(true);
        assert_eq!(city.research_boost(), boost(0.25));
        pass(&mut city, 110);
        let earned = city.research_licences().earned();
        assert!(earned > 0.45 * MOST && earned < 0.5 * MOST, "{earned}");
        let postings = city.treasury.postings().iter();
        let paid: f64 = postings
            .filter(|it| it.reason == LICENCES)
            .map(|it| it.amount)
            .sum();
        assert!(paid >= 2.0 * earned, "{paid}");
        city.sell_licences(false);
        assert!(city.research_boost() > boost(0.45));
    }

    #[test]
    fn nobody_pays_a_city_that_knows_nothing() {
        let mut city = City::living().ok().unwrap();
        city.sell_licences(true);
        pass(&mut city, 110);
        assert_eq!(city.research_licences().earned(), 0.0);
        assert_eq!(city.research_boost(), 1.0);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = learned();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"researchLicences\""));
        city.sell_licences(true);
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        for earned in [-1.0, MOST + 1.0] {
            let mut bad = serde_json::to_value(city.saved()).unwrap();
            bad["researchLicences"]["earned"] = serde_json::json!(earned);
            let refused = City::load(bad.to_string().as_bytes());
            assert_eq!(refused.err(), Some(CityError::Damaged("research_licences")));
        }
    }
}
