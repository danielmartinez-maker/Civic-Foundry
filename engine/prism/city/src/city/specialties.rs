//! What a city is known for.

use std::collections::BTreeMap;

use prism_domain::economy::Sector;

use super::City;
use crate::specialties::Specialties;

impl City {
    pub fn specialties(&self) -> &Specialties {
        &self.specialties
    }

    /// Pays each month for fairs, courses and advice for a trade, or for none.
    pub(super) fn do_promote_trade(&mut self, sector: Option<Sector>) {
        self.specialties.promote(sector);
    }

    /// The end of a month. Returns what it cost.
    pub(super) fn settle_specialties(&mut self) -> f64 {
        let mut jobs = BTreeMap::new();
        for firm in self.economy.firms().filter(|it| it.is_open()) {
            *jobs.entry(firm.sector()).or_insert(0) += u64::from(firm.filled_jobs);
        }
        self.specialties.pass_month(&jobs);
        self.specialties.price()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specialties::PROMOTION_PRICE;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    #[test]
    fn a_city_becomes_known_for_its_trades() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 600);
        let known = city.specialties().known();
        assert!(!known.is_empty());
        let mut firms = city.economy().firms();
        assert!(firms.any(|it| it.sector() == known[0].0));
    }

    #[test]
    fn promotion_costs_money_each_month() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 10);
        let mut other = city.clone();
        city.promote_trade(Some(Sector::Machinery));
        pass(&mut city, 50);
        pass(&mut other, 50);
        let less = other.treasury.balance() - city.treasury.balance();
        assert!((less - PROMOTION_PRICE).abs() < 1e-6, "{less}");
    }

    #[test]
    fn a_loaded_city_is_known_for_the_same() {
        let mut city = City::living().ok().unwrap();
        city.promote_trade(Some(Sector::Machinery));
        pass(&mut city, 320);
        let save = serde_json::to_vec(&city.saved()).unwrap();
        let mut loaded = City::load(&save).ok().unwrap();
        pass(&mut city, 60);
        pass(&mut loaded, 60);
        let [here, there] = [&city, &loaded].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert!(here == there);
    }
}
