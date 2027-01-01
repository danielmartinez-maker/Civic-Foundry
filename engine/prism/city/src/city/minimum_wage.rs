//! What firms have to pay people with low incomes at least, and what that does to both.

use super::City;
use crate::economy::accounts::profit;
use crate::economy::sectors::Profile;
use crate::homes::{Incomes, MinimumWage};

/// Firms that a minimum wage costs money, by their last books.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Payers {
    pub firms: usize,
    /// Those that made a profit, but would not have with the higher wages.
    pub in_danger: usize,
    /// How much more all firms together pay in wages, from 0.
    pub rise: f64,
}

impl City {
    pub fn minimum_wage(&self) -> Option<MinimumWage> {
        self.minimum_wage
    }

    /// Decides what firms have to pay at least. Residents look at homes again, as some can
    /// pay for more.
    pub(super) fn do_set_minimum_wage(&mut self, wage: Option<MinimumWage>) {
        if self.minimum_wage != wage {
            self.minimum_wage = wage;
            self.reprice_homes();
        }
    }

    pub fn incomes(&self) -> Incomes {
        self.incomes_with(self.minimum_wage, self.paid_allowance())
    }

    /// What this minimum wage would cost firms on top of what they paid lately.
    pub fn wage_payers(&self, wage: Option<MinimumWage>) -> Payers {
        let (then, now) = (
            self.incomes_with(wage, self.paid_allowance()),
            self.incomes(),
        );
        let mut payers = Payers::default();
        let (mut before, mut after) = (0.0, 0.0);
        for firm in self.economy.firms().filter(|it| !it.is_closed()) {
            let Some(account) = firm.account.filter(|it| it.settlements > 0) else {
                continue;
            };
            let profile = Profile::of(account.sector);
            let paid = account.last.payroll as f64;
            let due = paid * then.wage_cost(profile) / now.wage_cost(profile);
            let gain = profit(&account.last) as f64;
            payers.firms += 1;
            payers.in_danger += usize::from(gain >= 0.0 && gain < due - paid);
            before += paid;
            after += due;
        }
        if before > 0.0 {
            payers.rise = after / before - 1.0;
        }
        payers
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::economy::firms::Firm;
    use crate::homes::Band;

    const HIGH: Option<MinimumWage> = Some(MinimumWage::ThirtyPercent);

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

    #[test]
    fn people_with_low_incomes_earn_more_and_fewer_are_poor() {
        let mut city = town(300);
        let (before, incomes) = (city.wealth(), city.incomes());
        city.set_minimum_wage(HIGH);
        let raised = city.incomes();
        // Work may already bring more than usual, and the minimum wage is measured from that.
        let usual = Incomes::default().of(Band::Lower);
        assert!((raised.of(Band::Lower) / usual - 1.3).abs() < 1e-12);
        assert!(raised.of(Band::Lower) > incomes.of(Band::Lower));
        for band in [Band::Middle, Band::Upper] {
            assert_eq!(raised.of(band), incomes.of(band));
        }
        let after = city.wealth();
        assert!(after.all.poor <= before.all.poor);
        assert!(after.income_gap < before.income_gap);
        // With whole households, not each month has one that the wage lifts out of poverty.
        let lifted = (0..12).map(|_| {
            pass(&mut city, 50);
            let poor = |incomes| city.wealth_if(false, city.rent_help(), incomes).all.poor;
            poor(incomes) - poor(raised)
        });
        let lifted: Vec<_> = lifted.collect();
        assert!(lifted.iter().all(|&it| it >= 0.0) && lifted.iter().any(|&it| it > 0.0));
    }

    #[test]
    fn homes_are_easier_to_pay() {
        // Right after homes were appraised.
        let city = town(104);
        let mut raised = city.clone();
        raised.set_minimum_wage(HIGH);
        assert!(!city.market().offers().is_empty());
        for (before, after) in city.market().offers().iter().zip(raised.market().offers()) {
            assert_eq!(before.monthly_cost, after.monthly_cost);
            let ease = |offer: &crate::homes::Offer, band| offer.affordability(band);
            assert!(ease(after, Band::Lower) > ease(before, Band::Lower));
            assert_eq!(ease(after, Band::Middle), ease(before, Band::Middle));
        }
    }

    #[test]
    fn firms_pay_for_it() {
        // Firms settle their books every 250 ticks.
        let mut city = town(250);
        while city.wage_payers(HIGH).firms < 2 {
            pass(&mut city, 250);
            assert!(city.tick < 5_000, "firms never settle");
        }
        let expected = city.wage_payers(HIGH);
        assert!(expected.rise > 0.05 && expected.rise < 0.3, "{expected:?}");
        assert_eq!(city.wage_payers(None).rise, 0.0);
        let mut raised = city.clone();
        raised.set_minimum_wage(HIGH);
        assert!(raised.wage_payers(None).rise < 0.0);
        // Firms that go on in both cities, with as many workers, for one settlement that began
        // after the change.
        pass(&mut city, 500);
        pass(&mut raised, 500);
        let (mut paid, mut firms) = ([0; 2], 0);
        for one in city.economy().firms().filter(|firm| firm.is_open()) {
            let same = |it: &&Firm| it.number == one.number && it.is_open();
            let mut others = raised.economy().firms();
            let Some(other) = others.find(same) else {
                continue;
            };
            if one.filled_jobs == other.filled_jobs {
                firms += 1;
                paid[0] += one.account.unwrap().last.payroll;
                paid[1] += other.account.unwrap().last.payroll;
            }
        }
        assert!(firms > 4, "{firms}");
        let more = paid[1] as f64 / paid[0] as f64 - 1.0;
        assert!(more > 0.05 && more < 0.3, "{more}");
    }

    #[test]
    fn a_loaded_city_goes_on_with_its_minimum_wage() {
        let mut city = town(20);
        let plain = serde_json::to_string(&city.saved()).unwrap();
        assert!(!plain.contains("minimumWage"));
        city.set_minimum_wage(HIGH);
        let save = serde_json::to_string(&city.saved()).unwrap();
        assert!(save.contains("\"minimumWage\":\"thirtyPercent\""));
        let mut loaded = City::load(save.as_bytes()).ok().unwrap();
        pass(&mut city, 100);
        pass(&mut loaded, 100);
        let [here, there] = [&city, &loaded].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert!(here == there);
        let wrong = save.replace("thirtyPercent", "double");
        assert!(City::load(wrong.as_bytes()).is_err());
    }
}
