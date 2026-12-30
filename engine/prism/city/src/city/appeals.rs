//! What firms ask of the mayor of a city.

use prism_world::js_math::clamp01;

use super::City;
use crate::appeals::{Appeal, Appeals, Burdens, Wish};
use crate::opinion::Concern;
use crate::petitions::NothingToAnswer;
use crate::zones::ZoneKind;

/// What residents want before firms get lower taxes.
const NEEDS: [Concern; 5] = [
    Concern::Safety,
    Concern::Health,
    Concern::Schools,
    Concern::Parks,
    Concern::Waste,
];

impl City {
    pub fn appeals(&self) -> &Appeals {
        &self.appeals
    }

    /// Promises what firms ask for.
    pub(super) fn do_promise_appeal(&mut self) -> Result<Appeal, NothingToAnswer> {
        self.appeals.promise(self.tick)
    }

    pub(super) fn do_decline_appeal(&mut self) -> Result<Appeal, NothingToAnswer> {
        self.appeals.decline(self.tick)
    }

    /// What bothers firms now, in the order of `appeals::WISHES`.
    fn burdens(&self) -> Burdens {
        let rates = self.taxes.rates();
        [
            self.profit_tax.rate().share(),
            f64::max(rates.commercial, rates.industrial),
            1.0 - clamp01(
                self.supplied_to(|kind| kind.zone != ZoneKind::Residential)
                    .least(),
            ),
        ]
    }

    pub fn burden(&self, wish: Wish) -> f64 {
        let at = crate::appeals::WISHES.iter().position(|&it| it == wish);
        at.map_or(0.0, |at| self.burdens()[at])
    }

    /// How much residents miss of what the city gives them, from 0 to 1.
    fn missing_services(&self) -> f64 {
        let opinion = self.public_opinion().city;
        opinion.map_or(0.0, |it| {
            let missing = NEEDS.map(|need| 1.0 - it.of(need).satisfaction);
            missing.iter().sum::<f64>() / NEEDS.len() as f64
        })
    }

    /// The end of a month.
    pub(super) fn review_appeals(&mut self, tick: u64) {
        let firms = self.economy.firms().filter(|it| it.is_open()).count();
        let mut appeals = std::mem::take(&mut self.appeals);
        appeals.review(tick, &self.burdens(), firms as u32, || {
            self.missing_services()
        });
        self.appeals = appeals;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profit_tax::ProfitRate;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn set_profit_tax(city: &mut City, share: f64) {
        let rate = ProfitRate::new(share, false).unwrap();
        city.set_profit_tax(rate);
    }

    /// A city whose firms ask for a lower profit tax.
    fn asked() -> City {
        let mut city = City::living().ok().unwrap();
        set_profit_tax(&mut city, 0.2);
        let left = 250 - city.tick;
        pass(&mut city, left);
        assert_eq!(city.appeals().open().unwrap().wish, Wish::ProfitTax);
        city
    }

    #[test]
    fn firms_get_what_the_mayor_promised() {
        let mut city = asked();
        city.promise_appeal().unwrap();
        pass(&mut city, 50);
        assert!(city.appeals().open().is_some());
        set_profit_tax(&mut city, 0.1);
        pass(&mut city, 50);
        assert_eq!(city.appeals().open(), None);
        assert!(city.appeals().trust(city.tick) > 0.5);
        // Residents who miss parks and doctors do not like it.
        let envy = city.appeals().envy(city.tick);
        assert!(envy > 0.0);
        let mut other = city.clone();
        other.appeals = Appeals::default();
        let votes = |city: &City| city.public_opinion().city.unwrap().votes_for;
        assert!(votes(&city) < votes(&other));
    }

    #[test]
    fn a_city_without_high_taxes_hears_nothing() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 260);
        assert_eq!(*city.appeals(), Appeals::default());
        assert!(city.promise_appeal().is_err());
    }

    #[test]
    fn a_loaded_city_has_the_same_appeal() {
        let mut city = asked();
        city.promise_appeal().unwrap();
        pass(&mut city, 20);
        let save = serde_json::to_vec(&city.saved()).unwrap();
        let mut loaded = City::load(&save).ok().unwrap();
        pass(&mut city, 400);
        pass(&mut loaded, 400);
        assert!(!city.appeals().remembered().is_empty());
        let [here, there] = [&city, &loaded].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert!(here == there);
    }
}
