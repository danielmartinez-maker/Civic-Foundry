//! A lower price of water and sewage for households with low incomes.

use super::City;
use crate::homes::Band;
use crate::tariffs::SocialTariff;

impl City {
    pub fn social_tariff(&self) -> SocialTariff {
        self.social_tariff
    }

    /// Sets what households with low incomes pay, from the next reading on.
    pub(super) fn do_set_social_tariff(&mut self, tariff: SocialTariff) {
        self.social_tariff = tariff;
    }

    /// Lets all households pay for water or sewage at a price for each person in a cell and
    /// a fee for each household there, or less if their income is low. Returns what they paid.
    pub(super) fn pay_from_homes(
        &mut self,
        price: impl Fn(usize) -> f64,
        fee: impl Fn(usize) -> f64,
    ) -> f64 {
        let low = self.social_tariff.share();
        self.households.pay_for_each(|cell, band| {
            let share = if band == Band::Lower { low } else { 1.0 };
            (price(cell) * share, fee(cell) * share)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    const TARIFFS: [SocialTariff; 3] = [SocialTariff::Full, SocialTariff::Half, SocialTariff::Free];

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> String {
        serde_json::to_string(&city.saved()).unwrap()
    }

    /// A town with dear water in which firms and all kinds of households pay. The next tick
    /// is a reading but no end of a month, so that nothing else touches their money.
    fn town() -> City {
        let mut city = City::living().ok().unwrap();
        city.set_water_price(0.5).unwrap();
        city.set_sewage_price(0.25).unwrap();
        while city.water_bills().firms == 0.0 || city.tick % 50 != 9 {
            pass(&mut city, 1);
        }
        for band in [Band::Lower, Band::Middle] {
            let mut homes = city.households().at_home();
            assert!(homes.any(|(home, _)| home.band == band));
        }
        city
    }

    /// Cents that each household has, less what it owes.
    fn wealth(city: &City) -> BTreeMap<u32, (Band, i64)> {
        let homes = city.households().at_home();
        homes
            .map(|(home, it)| (it.number, (home.band, it.savings - it.debt)))
            .collect()
    }

    fn collected(city: &City) -> f64 {
        city.water_charges().collected() + city.sewage_charges().collected()
    }

    /// What households pay in one reading, those with low incomes first, and what firms pay.
    /// All of it in cents.
    fn paid(mut city: City, tariff: SocialTariff) -> [i64; 3] {
        city.set_social_tariff(tariff);
        let firms = |city: &City| city.economy().ledger().balances.municipal;
        let (before, had, got) = (wealth(&city), collected(&city), firms(&city));
        pass(&mut city, 1);
        let after = wealth(&city);
        let mut sums = [0, 0, firms(&city) - got];
        for (number, (band, cents)) in before {
            sums[usize::from(band != Band::Lower)] += cents - after[&number].1;
        }
        // All of that reaches the city, and nothing else does.
        let all = sums.iter().sum::<i64>() as f64 / 100.0;
        assert!((collected(&city) - had - all).abs() < 1e-6);
        assert_eq!(city.households().books().sum(), 0);
        sums
    }

    #[test]
    fn only_households_with_low_incomes_pay_less() {
        let city = town();
        let [full, half, free] = TARIFFS.map(|it| paid(city.clone(), it));
        assert!(full.iter().all(|it| *it > 0), "{full:?}");
        assert_eq!([half[1], half[2]], [full[1], full[2]]);
        assert_eq!(free, [0, full[1], full[2]]);
        // Each of them pays whole cents, for water and for sewage.
        let most = city.households().at_home().count() as i64;
        assert!(
            (2 * half[0] - full[0]).abs() <= 2 * most,
            "{half:?} {full:?}"
        );
        assert!(half[0] < full[0]);
    }

    /// The panel, the Inspector and what is really paid agree.
    #[test]
    fn a_forecast_and_the_bills_of_all_buildings_agree() {
        let mut city = town();
        let full = city.water_bills();
        assert!(full.low_incomes > 0.0 && full.low_incomes < full.homes);
        for tariff in TARIFFS {
            city.set_social_tariff(tariff);
            let (water, sewage) = (city.water_bills(), city.sewage_bills());
            // What the choice brings can be read before it is made.
            assert_eq!(water, full);
            let spared = full.low_incomes * (1.0 - tariff.share());
            assert!((water.of_homes(tariff) - (full.homes - spared)).abs() < 1e-9);
            let sites = city.sites();
            let bills = sites.iter().filter_map(|it| city.water_bill(it.cell));
            let sums = bills.fold([0.0, 0.0], |[all, less], it| {
                [all + it.monthly, less + it.spared]
            });
            assert!((sums[0] - water.of_homes(tariff) - water.firms).abs() < 1e-6);
            assert!((sums[1] - spared).abs() < 1e-6);
            let bills = sites.iter().filter_map(|it| city.sewage_bill(it.cell));
            let sums = bills.fold([0.0, 0.0], |[all, less], it| {
                [all + it.monthly, less + it.spared]
            });
            assert!((sums[0] - sewage.of_homes(tariff) - sewage.firms).abs() < 1e-6);
            assert!((sums[1] - sewage.spared(tariff)).abs() < 1e-6);
        }
    }

    /// What costs somebody nothing is not paid for. Half the price is.
    #[test]
    fn free_water_does_not_count_as_paid_for() {
        let mut city = town();
        let shares = |city: &City| {
            let homes = city.households().home_cells().into_iter();
            let low = homes.filter(|it| city.households().low_incomes_at(*it) > 0.0);
            let share = |cell| {
                let (water, sewage) = (city.water_bill(cell), city.sewage_bill(cell));
                [water.unwrap().paid_share, sewage.unwrap().paid_share]
            };
            low.map(share).collect::<Vec<_>>()
        };
        let full = shares(&city);
        city.set_social_tariff(SocialTariff::Half);
        assert_eq!(shares(&city), full);
        city.set_social_tariff(SocialTariff::Free);
        let free = shares(&city);
        assert!(!full.is_empty());
        for (free, full) in free.iter().flatten().zip(full.iter().flatten()) {
            assert!(free < full || *full == 0.0, "{free} {full}");
        }
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = town();
        assert!(!save(&city).contains("socialTariff"));
        city.set_social_tariff(SocialTariff::Half);
        pass(&mut city, 75);
        assert!(save(&city).contains(r#""socialTariff":"half""#));
        let mut loaded = City::load(save(&city).as_bytes()).unwrap();
        assert_eq!(loaded.social_tariff(), SocialTariff::Half);
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["socialTariff"] = "double".into();
        assert!(City::load(bad.to_string().as_bytes()).is_err());
        city.set_social_tariff(SocialTariff::Full);
        assert!(!save(&city).contains("socialTariff"));
    }
}
