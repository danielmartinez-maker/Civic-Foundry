//! Renews what is worn at services and parks each month, as far as the budget for it goes.

use prism_domain::cadastre::id_order::compare_ids;

use super::City;
use crate::Invalid;
use crate::parks::WornPark;
use crate::renewal_budget::RenewalBudget;
use crate::upkeep::{Asset, RenewalQuote};

enum Worn {
    Service(RenewalQuote),
    Park(WornPark),
}

impl Worn {
    fn condition(&self) -> f64 {
        match self {
            Self::Service(it) => it.condition,
            Self::Park(it) => it.condition,
        }
    }

    fn cost(&self) -> f64 {
        match self {
            Self::Service(it) => it.cost,
            Self::Park(it) => it.cost,
        }
    }
}

impl City {
    pub fn renewal_budget(&self) -> &RenewalBudget {
        &self.renewal_budget
    }

    /// Changes what the city spends on renewals each month, or changes nothing.
    pub(super) fn do_set_renewal_budget(&mut self, monthly: u32) -> Result<(), Invalid> {
        self.renewal_budget.resize(monthly)
    }

    /// Every building and fleet of services that can be renewed, the most worn first.
    pub fn worn_services(&self) -> Vec<RenewalQuote> {
        let services = self.services.list().iter();
        let mut worn: Vec<_> = services
            .flat_map(|it| [Asset::Building, Asset::Fleet].map(|asset| it.renewal(asset)))
            .flatten()
            .filter(|it| it.eligible)
            .collect();
        worn.sort_by(|a, b| {
            let by_name = || compare_ids(&a.facility_id, &b.facility_id);
            a.condition.total_cmp(&b.condition).then_with(by_name)
        });
        worn
    }

    /// Services and parks, the most worn first.
    fn all_worn(&self) -> Vec<Worn> {
        let services = self.worn_services().into_iter().map(Worn::Service);
        let parks = self.worn_parks().into_iter().map(Worn::Park);
        let mut worn: Vec<_> = services.chain(parks).collect();
        worn.sort_by(|a, b| a.condition().total_cmp(&b.condition()));
        worn
    }

    /// Spends the budget of a month after the bills, if the city could pay all of them. What is
    /// too dear waits, and what comes after it may still be renewed.
    pub(super) fn spend_renewal_budget(&mut self, paid_share: f64) {
        let monthly = f64::from(self.renewal_budget.monthly());
        if monthly == 0.0 {
            return;
        }
        let worn = if paid_share < 1.0 {
            Vec::new()
        } else {
            self.all_worn()
        };
        let (mut spent, mut renewed) = (0.0, 0);
        for item in worn {
            if spent + item.cost() > monthly {
                continue;
            }
            let cost = match item {
                Worn::Service(item) => self.renew_worn_service(&item),
                Worn::Park(park) => self.do_renew_park(park.cell, park.cost).ok(),
            };
            if let Some(cost) = cost {
                spent += cost;
                renewed += 1;
            }
        }
        self.renewal_budget.note(spent, renewed);
    }

    fn renew_worn_service(&mut self, item: &RenewalQuote) -> Option<f64> {
        // A new building changes what new vehicles are good for, and so the quote.
        let at = self.services.find(&item.facility_id)?;
        let quote = self.services.list()[at].renewal(item.asset)?;
        self.do_renew_service(&quote).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use serde_json::{Value, json};

    fn saved(city: &City) -> Value {
        serde_json::to_value(city.saved()).unwrap()
    }

    fn load(save: &Value) -> Result<City, CityError> {
        City::load(save.to_string().as_bytes())
    }

    /// A living city whose services are worn: the building and the fleet of the n-th one have
    /// these conditions. The others are like new.
    fn worn(conditions: &[(f64, f64)]) -> City {
        let mut city = City::living().ok().unwrap();
        assert!(city.services.list.len() >= conditions.len());
        for (service, &(building, fleet)) in city.services.list.iter_mut().zip(conditions) {
            service.upkeep.condition = building;
            if service.definition.fleet.is_some() {
                service.upkeep.fleet_condition = fleet;
            }
        }
        city
    }

    #[test]
    fn a_month_renews_the_most_worn_that_the_budget_pays_for() {
        let mut city = worn(&[(50.0, 100.0), (20.0, 100.0), (70.0, 100.0)]);
        let all = city.worn_services();
        let conditions: Vec<_> = all.iter().map(|it| it.condition).collect();
        assert_eq!(conditions, [20.0, 50.0, 70.0]);
        city.set_renewal_budget(5_000).unwrap();
        let cash = city.treasury.balance();
        city.spend_renewal_budget(1.0);

        // The same by hand: in order, and only what fits.
        let (mut spent, mut left) = (0.0, Vec::new());
        for it in &all {
            if spent + it.cost <= 5_000.0 {
                spent += it.cost;
            } else {
                left.push(it.facility_id.clone());
            }
        }
        assert!(spent > 0.0 && !left.is_empty());
        assert_eq!(city.renewal_budget().spent(), spent);
        assert_eq!(
            city.renewal_budget().renewed() as usize,
            all.len() - left.len()
        );
        assert!((cash - city.treasury.balance() - spent).abs() < 1e-6);
        let waiting: Vec<_> = (city.worn_services().into_iter())
            .map(|it| it.facility_id)
            .collect();
        assert_eq!(waiting, left);
        assert_eq!(city.treasury.audit().mistakes(), 0);
    }

    #[test]
    fn nothing_is_renewed_without_a_budget_or_money() {
        let mut city = worn(&[(20.0, 20.0)]);
        let all = city.worn_services();
        assert!(!all.is_empty());
        city.spend_renewal_budget(1.0);
        assert_eq!(city.worn_services(), all);

        city.set_renewal_budget(50_000).unwrap();
        city.spend_renewal_budget(0.9);
        assert_eq!(city.worn_services(), all, "some bills were not paid");

        let cash = city.treasury.balance();
        city.treasury
            .try_debit(cash, "Terrain earthworks".into())
            .unwrap();
        city.spend_renewal_budget(1.0);
        assert_eq!(city.worn_services(), all);
        assert_eq!(city.treasury.balance(), 0.0);
        assert_eq!(city.renewal_budget().renewed(), 0);
    }

    #[test]
    fn the_budget_is_spent_each_month_and_saved() {
        let mut city = worn(&[(60.0, 100.0), (60.0, 100.0)]);
        assert!(saved(&city).get("renewalBudget").is_none());
        assert!(city.set_renewal_budget(1).is_err());
        city.set_renewal_budget(50_000).unwrap();
        while city.renewal_budget().renewed() == 0 {
            assert!(city.tick < 300, "a month has passed");
            city.step().unwrap();
        }
        let mut again = load(&saved(&city)).ok().unwrap();
        assert_eq!(again.renewal_budget(), city.renewal_budget());
        for _ in 0..200 {
            city.step().unwrap();
            again.step().unwrap();
        }
        assert_eq!(saved(&again), saved(&city));

        for (field, value) in [
            ("monthly", json!(0)),
            ("monthly", json!(7)),
            ("spent", json!(-1)),
            ("spent", json!(200_000)),
            ("renewed", json!(0)),
        ] {
            let mut bad = saved(&city);
            bad["renewalBudget"] = json!({ "monthly": 10_000, "spent": 500, "renewed": 1 });
            assert!(load(&bad).is_ok());
            bad["renewalBudget"][field] = value;
            let refused = load(&bad).err();
            assert_eq!(
                refused,
                Some(CityError::Damaged("renewal budget")),
                "{field}"
            );
        }
        city.set_renewal_budget(0).unwrap();
        assert!(saved(&city).get("renewalBudget").is_none());
    }
}
