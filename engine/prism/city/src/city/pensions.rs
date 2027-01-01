//! What a city promised to those who work for it.

use super::City;
use crate::pensions::{Month, Pensions, SetAside};

impl City {
    pub fn pensions(&self) -> &Pensions {
        &self.pensions
    }

    /// Whether staff earn pensions from now on. What they earned before stays theirs.
    pub(super) fn do_promise_pensions(&mut self, is_promised: bool) {
        self.pensions.promise(is_promised);
    }

    pub(super) fn do_save_for_pensions(&mut self, set_aside: SetAside) {
        self.pensions.save_up(set_aside);
    }

    /// What utilities, services, transit and parks cost each month, which is mostly wages.
    pub(super) fn staff_cost(&self, transit: f64) -> f64 {
        self.utilities.operating_cost()
            + self.services.total_operating_cost()
            + transit
            + self.parks.operating_cost()
    }

    /// The next month, with or without a promise.
    pub fn forecast_pensions(&self, is_promised: bool) -> Month {
        let mut pensions = self.pensions;
        pensions.promise(is_promised);
        let transit = self.last_settlement().transit_operating_cost;
        pensions.month(self.staff_cost(transit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bonds::BondRefusal;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    #[test]
    fn a_promise_makes_the_city_cheaper_and_builds_up_claims() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 10);
        let mut other = city.clone();
        city.promise_pensions(true);
        pass(&mut city, 50);
        pass(&mut other, 50);
        let cost = |city: &City| city.last_settlement().facility_operating_cost;
        let settlement = city.last_settlement();
        let saved = settlement.saved_wages;
        assert!(saved > 0.0);
        assert!((cost(&other) - cost(&city) - saved).abs() < 1e-6);
        assert!((city.pensions().owed() - saved * 1.6).abs() < 1e-6);
        assert!(city.treasury.balance() > other.treasury.balance());
        // A year later they cost something, too.
        pass(&mut city, 600);
        assert!(city.last_settlement().pension_cost > 0.0);
    }

    #[test]
    fn lenders_count_half_of_the_claims_without_money_as_debt() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 150);
        let offer = |city: &City| city.bond_offer(10_000.0, 24).unwrap().rate;
        let (limit, rate) = (city.debt_limit(), offer(&city));
        let with = |owed, fund| {
            let mut save = serde_json::to_value(city.saved()).unwrap();
            save["pensions"] = serde_json::json!({
                "promised": true, "setAside": "half", "owed": owed, "fund": fund
            });
            City::load(save.to_string().as_bytes()).ok().unwrap()
        };
        let claims = 0.4 * limit;
        let owing = with(claims, 0.0);
        assert!((limit - owing.debt_limit() - 0.5 * claims).abs() < 1e-6);
        // A fifth of the limit more debt, at 3 points for all of it.
        assert!((offer(&owing) - rate - 0.03 * 0.2).abs() < 1e-9);

        // Nobody lends more than what is left, and the same amount is fine with a fund.
        let all = (limit - 1_000.0).floor();
        assert!(city.bond_offer(all, 24).is_ok());
        assert_eq!(owing.bond_offer(all, 24), Err(BondRefusal::Limit));
        let covered = with(claims, claims);
        assert_eq!(offer(&covered), rate);
        assert!(covered.bond_offer(all, 24).is_ok());

        // Claims beyond the limit leave nothing to borrow.
        let broke = with(3.0 * limit, 0.0);
        assert_eq!(broke.debt_limit(), 0.0);
        assert_eq!(broke.bond_offer(10_000.0, 24), Err(BondRefusal::Limit));
    }

    #[test]
    fn money_for_the_fund_leaves_the_treasury() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 10);
        city.promise_pensions(true);
        let mut saver = city.clone();
        saver.save_for_pensions(SetAside::All);
        pass(&mut city, 50);
        pass(&mut saver, 50);
        let less = city.treasury.balance() - saver.treasury.balance();
        assert!(less > 0.0 && (less - saver.pensions().fund()).abs() < 1e-6);
        assert!(saver.pensions().missing() < 1e-6);
    }

    #[test]
    fn a_loaded_city_owes_the_same() {
        let mut city = City::living().ok().unwrap();
        city.promise_pensions(true);
        city.save_for_pensions(SetAside::Half);
        pass(&mut city, 120);
        let save = serde_json::to_vec(&city.saved()).unwrap();
        let mut loaded = City::load(&save).ok().unwrap();
        pass(&mut city, 60);
        pass(&mut loaded, 60);
        let [here, there] = [&city, &loaded].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert!(here == there);
    }
}
