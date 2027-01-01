//! What factories pay for dirty air.

use prism_domain::emission_tax::EmissionRate;

use super::City;
use crate::economy::accounts::CYCLES_PER_SETTLEMENT;
use crate::economy::firms::is_manufacturer;
use crate::emission_tax::{EmissionOutlook, EmissionRules, EmissionTax};

impl City {
    pub fn emission_tax(&self) -> &EmissionTax {
        &self.emission_tax
    }

    /// Sets what factories pay from their next cycle of work on.
    pub(super) fn do_tax_emissions(&mut self, rate: EmissionRate) {
        self.emission_tax.set_rate(rate);
    }

    pub fn emission_rules(&self) -> EmissionRules {
        EmissionRules {
            must_filter: self.has_factory_filters(),
            rate: self.emission_tax.rate(),
        }
    }

    /// What the factories of now do with these rules.
    pub fn emission_outlook(&self, rules: &EmissionRules) -> EmissionOutlook {
        let mut outlook = EmissionOutlook::default();
        let open = self.economy.firms().filter(|it| it.is_open());
        for firm in open.filter(|it| is_manufacturer(it.kind)) {
            let jobs = firm.job_capacity;
            outlook.factories += 1;
            outlook.filtering += usize::from(rules.has_filter(jobs));
            outlook.amount += f64::from(firm.filled_jobs) * rules.tax(jobs) * CYCLES_PER_SETTLEMENT;
        }
        outlook
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::air::Dirt;

    fn town(ticks: u64) -> City {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, ticks);
        city
    }

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn again(city: &City) -> City {
        City::load(&serde_json::to_vec(&city.saved()).unwrap()).unwrap()
    }

    #[test]
    fn what_factories_pay_reaches_the_treasury() {
        let mut free = town(500);
        let mut taxed = again(&free);
        taxed.tax_emissions(EmissionRate::Low);
        let outlook = taxed.emission_outlook(&taxed.emission_rules());
        assert!(outlook.factories > 0 && outlook.filtering == 0 && outlook.amount > 0.0);
        while taxed.economy().ledger().flows.emission_tax == 0 {
            assert!(taxed.tick < 1_500, "nobody paid");
            pass(&mut free, 1);
            pass(&mut taxed, 1);
        }
        // The city gets it when the month ends.
        while !taxed.tick.is_multiple_of(50) {
            pass(&mut free, 1);
            pass(&mut taxed, 1);
        }
        let paid = taxed.economy().ledger().flows.emission_tax as f64 / 100.0;
        assert_eq!(free.economy().ledger().flows.emission_tax, 0);
        assert_eq!(taxed.last_settlement().emission_revenue, paid);
        let gain = taxed.treasury.balance() - free.treasury.balance();
        assert!((gain - paid).abs() < 0.01, "{gain} {paid}");
        assert_ne!(
            crate::budget::operating_credit(taxed.last_settlement()).grade,
            crate::budget::Grade::Invalid
        );
        let health =
            [&taxed, &free].map(|it| it.economy().firms().map(|it| it.health).sum::<f64>());
        assert!(health[0] <= health[1]);
    }

    #[test]
    fn a_high_tax_cleans_the_air_without_a_rule() {
        let mut city = town(500);
        let part = |city: &City| {
            // The air takes a while to clear.
            let mut later = city.clone();
            for _ in 0..30 {
                later.pass_air();
            }
            let air = later.air();
            let cells = 0..city.world.terrain().grid.len();
            cells.fold(0.0, |sum, cell| {
                let parts = air.sources(cell);
                let part = parts.iter().find(|it| it.0 == Dirt::Factories);
                let index = air.index(cell);
                sum + part.map_or(0.0, |it| it.1) * index / (100.0 - index)
            })
        };
        let before = part(&city);
        city.tax_emissions(EmissionRate::Low);
        assert_eq!(part(&city), before);
        city.tax_emissions(EmissionRate::High);
        assert!(!city.has_factory_filters());
        let outlook = city.emission_outlook(&city.emission_rules());
        assert_eq!(outlook.filtering, outlook.factories);
        assert!(part(&city) < before / 2.0);
    }

    #[test]
    fn a_loaded_city_has_the_same_tax() {
        let mut city = town(60);
        assert!(city.saved().city.emission_tax.is_none());
        city.tax_emissions(EmissionRate::Medium);
        pass(&mut city, 320);
        let mut loaded = again(&city);
        assert_eq!(loaded.emission_tax(), city.emission_tax());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        let [here, there] = [&city, &loaded].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert!(here == there);
    }
}
