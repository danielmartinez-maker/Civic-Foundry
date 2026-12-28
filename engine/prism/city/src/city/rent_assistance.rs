//! Helps households with low incomes to pay their rent.

use super::City;
use crate::homes::{Band, Tenure};
use crate::rent_assistance::{CITY_SHARE, Help, RentAssistance, aid};

/// What help does in a month.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Aided {
    /// Those who get some. It can be a fraction, as households are counted in groups.
    pub households: f64,
    /// What they get.
    pub amount: f64,
}

impl Aided {
    /// What the city pays of it.
    pub fn cost(&self) -> f64 {
        self.amount * CITY_SHARE
    }
}

impl City {
    pub fn rent_assistance(&self) -> &RentAssistance {
        &self.rent_assistance
    }

    /// The help that people get now. A city that did not pay all its bills of the last
    /// month gives none.
    pub fn rent_help(&self) -> Help {
        if self.conditions.settlement.unpaid_operating_cost > 0.0 {
            return Help::None;
        }
        self.rent_assistance.help()
    }

    /// Changes the help between two ticks. That changes what homes cost people.
    pub(super) fn do_assist_renters(&mut self, help: Help) {
        self.rent_assistance.choose(help);
        self.reprice_homes();
    }

    /// What help would do in a month, with the rents and the people as they are now.
    pub fn rent_aid(&self, help: Help) -> Aided {
        let (groups, incomes) = (self.households.groups(), self.incomes());
        let renters =
            groups.filter(|(home, ..)| home.band == Band::Lower && home.tenure == Tenure::Renter);
        renters.fold(Aided::default(), |sum, (home, _, households)| {
            let offer = self.market.offer(home.address, home.tenure);
            let aid = offer.map_or(0.0, |offer| aid(help, offer.monthly_cost, incomes));
            if aid == 0.0 {
                return sum;
            }
            Aided {
                households: sum.households + households,
                amount: sum.amount + households * aid,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::homes::BandProfile;

    /// A town in which some renters with low incomes pay more than they can afford.
    fn town() -> City {
        let mut city = City::living().ok().unwrap();
        while city.rent_aid(Help::Full).households < 1.0 || !city.tick.is_multiple_of(50) {
            city.step().unwrap();
            assert!(city.tick < 5_000, "all can pay their rent");
        }
        city
    }

    fn again(city: &City) -> City {
        City::load(&serde_json::to_vec(&city.saved()).unwrap()).unwrap()
    }

    fn month(city: &mut City) {
        for _ in 0..50 {
            city.step().unwrap();
        }
    }

    /// What all households have, less what they owe, in dollars.
    fn wealth(city: &City) -> f64 {
        let saved = city.households.saved();
        let cohorts = saved.cohorts.iter();
        let each = cohorts.map(|it| (it.savings - it.debt) * it.households);
        each.sum::<f64>() / 100.0
    }

    #[test]
    fn only_renters_with_low_incomes_pay_less() {
        let mut city = town();
        city.assist_renters(Help::Full);
        let fair = 525.0;
        let mut helped = 0;
        for (rental, owned, _) in city.market.buildings() {
            for band in [Band::Middle, Band::Upper] {
                assert_eq!(rental.cost_for(band), rental.monthly_cost);
            }
            assert_eq!(owned.cost_for(Band::Lower), owned.monthly_cost);
            let cost = rental.cost_for(Band::Lower);
            assert_eq!(
                cost,
                rental.monthly_cost - aid(Help::Full, rental.monthly_cost, city.incomes())
            );
            if rental.monthly_cost > fair {
                assert!(cost < rental.monthly_cost);
                helped += 1;
            }
        }
        assert!(helped > 0);
    }

    #[test]
    fn fewer_people_pay_too_much_and_homes_are_more_affordable() {
        let mut city = town();
        let mut same = again(&city);
        city.assist_renters(Help::Full);
        same.assist_renters(Help::None);
        let burdened = [&city, &same].map(|it| it.residents().report().cost_burdened_residents);
        assert!(burdened[0] < burdened[1], "{burdened:?}");
        let index = [&city, &same].map(|it| it.outlook().affordability.affordability_index);
        assert!(index[0] > index[1], "{index:?}");
        let spent = [&city, &same].map(|it| {
            let bands = &it.outlook().affordability.by_band;
            bands[Band::Lower as usize].average_rent_burden
        });
        assert!(spent[0] < spent[1], "{spent:?}");
        assert!(spent[1] > BandProfile::of(Band::Lower).fair_burden * 0.5);
    }

    #[test]
    fn households_keep_what_the_city_pays() {
        let mut city = town();
        city.assist_renters(Help::Half);
        let mut without = again(&city);
        // The same homes and people, so that only the help differs.
        without.rent_assistance.choose(Help::None);
        without.market = {
            let mut plain = again(&without);
            plain.reprice_homes();
            plain.market
        };
        city.follow_residents();
        let due = city.rent_aid(Help::Half);
        assert!(due.households > 0.0 && due.amount > 0.0);
        let tick = city.tick;
        let before = wealth(&city) - wealth(&without);
        city.settle_households(tick, 0.9);
        without.settle_households(tick, 0.9);
        let gain = wealth(&city) - wealth(&without) - before;
        assert!((gain - due.amount).abs() < 0.01, "{gain} {due:?}");
        let owed = city.rent_assistance.saved().unwrap().owed;
        assert_eq!(owed, due.amount * 0.1);
        assert!(without.rent_assistance.saved().is_none());
    }

    #[test]
    fn the_treasury_pays_a_month_later() {
        let mut city = town();
        city.assist_renters(Help::Full);
        month(&mut city);
        let owed = city.rent_assistance.saved().unwrap().owed;
        assert!(owed > 0.0);
        let mut free = again(&city);
        free.rent_assistance.settle();
        month(&mut city);
        month(&mut free);
        let costs = [&city, &free].map(|it| it.last_settlement().service_operating_cost);
        assert!(
            (costs[0] - costs[1] - owed).abs() < 0.01,
            "{costs:?} {owed}"
        );
    }

    #[test]
    fn a_city_that_cannot_pay_its_bills_gives_no_help_until_it_can() {
        let mut city = town();
        city.assist_renters(Help::Full);
        assert_eq!(city.rent_help(), Help::Full);
        city.conditions.settlement.unpaid_operating_cost = 1.0;
        city.reprice_homes();
        assert_eq!(city.rent_help(), Help::None);
        assert_eq!(city.rent_assistance().help(), Help::Full);
        for (rental, ..) in city.market.buildings() {
            assert_eq!(rental.cost_for(Band::Lower), rental.monthly_cost);
        }
        let tick = city.tick;
        city.settle_households(tick, 0.9);
        assert_eq!(city.rent_assistance.saved().unwrap().owed, 0.0);

        city.conditions.settlement.unpaid_operating_cost = 0.0;
        assert_eq!(city.rent_help(), Help::Full);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = town();
        assert!(city.saved().city.rent_assistance.is_none());
        city.assist_renters(Help::Half);
        month(&mut city);
        let save = serde_json::to_value(city.saved()).unwrap();
        assert_eq!(save["rentAssistance"]["help"], "half");
        let mut loaded = again(&city);
        for _ in 0..4 {
            month(&mut city);
            month(&mut loaded);
        }
        assert_eq!(
            serde_json::to_string(&city.saved()).unwrap(),
            serde_json::to_string(&loaded.saved()).unwrap()
        );
        let mut bad = save.clone();
        bad["rentAssistance"]["owed"] = serde_json::json!(-1);
        assert!(City::load(bad.to_string().as_bytes()).is_err());

        city.assist_renters(Help::None);
        month(&mut city);
        month(&mut city);
        assert!(city.saved().city.rent_assistance.is_none());
    }
}
