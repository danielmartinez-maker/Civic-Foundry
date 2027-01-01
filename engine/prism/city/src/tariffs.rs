//! What firms pay for water and sewage, compared to homes. The city sets the price for
//! homes, and firms pay a multiple of it.

pub use prism_domain::social_tariff::SocialTariff;

/// What the city can choose.
pub const SHARES: [f64; 3] = [0.5, 1.0, 2.0];

/// A share that the city cannot choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoSuchShare;

/// What firms pay for a unit for which homes pay 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FirmShare(f64);

impl Default for FirmShare {
    fn default() -> Self {
        Self(1.0)
    }
}

impl FirmShare {
    pub fn new(share: f64) -> Result<Self, NoSuchShare> {
        if SHARES.contains(&share) {
            Ok(Self(share))
        } else {
            Err(NoSuchShare)
        }
    }

    pub fn value(self) -> f64 {
        self.0
    }

    /// Saves say nothing about firms that pay the same as homes, and must not say so.
    pub(crate) fn load(saved: Option<f64>) -> Result<Self, NoSuchShare> {
        let Some(share) = saved else {
            return Ok(Self::default());
        };
        Self::new(share).and_then(|it| {
            if it == Self::default() {
                Err(NoSuchShare)
            } else {
                Ok(it)
            }
        })
    }

    pub(crate) fn saved(self) -> Option<f64> {
        (self != Self::default()).then_some(self.0)
    }
}

/// What all homes and firms pay each month if every reading is like the last, and everyone
/// pays the price of homes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bills {
    pub homes: f64,
    /// The part of `homes` for households with low incomes.
    pub low_incomes: f64,
    pub firms: f64,
}

impl Bills {
    /// What homes pay if those with low incomes pay less.
    pub fn of_homes(&self, tariff: SocialTariff) -> f64 {
        self.homes - self.spared(tariff)
    }

    /// What households with low incomes do not have to pay.
    pub fn spared(&self, tariff: SocialTariff) -> f64 {
        self.low_incomes * (1.0 - tariff.share())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{City, CityError};

    fn living(share: f64) -> City {
        let mut city = City::living().ok().unwrap();
        city.set_water_price(0.5).unwrap();
        city.set_sewage_price(0.5).unwrap();
        city.set_water_share(share).unwrap();
        city.set_sewage_share(share).unwrap();
        city
    }

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    /// Goes on until firms with workers got water, and the next tick is another reading
    /// but no end of a month.
    fn with_firms(city: &mut City) {
        while city.water_bills().firms == 0.0 || city.tick % 50 != 9 {
            pass(city, 1);
        }
    }

    #[test]
    fn only_some_shares_exist() {
        for share in SHARES {
            assert_eq!(FirmShare::new(share).unwrap().value(), share);
        }
        for share in [0.0, -1.0, 3.0, f64::NAN] {
            assert_eq!(FirmShare::new(share), Err(NoSuchShare));
        }
        let mut city = living(2.0);
        assert_eq!(city.set_water_share(3.0), Err(NoSuchShare));
        assert_eq!(city.water_charges().firm_share().value(), 2.0);
    }

    #[test]
    fn firms_pay_more_or_less_and_homes_the_same() {
        let mut city = living(1.0);
        with_firms(&mut city);
        let saved = serde_json::to_vec(&city.saved()).unwrap();
        // What homes and firms pay in one tick.
        let paid = |share| {
            let mut city = City::load(&saved).unwrap();
            city.set_water_share(share).unwrap();
            city.set_sewage_share(share).unwrap();
            let count = |city: &City| {
                let all = city.water_charges().collected() + city.sewage_charges().collected();
                let firms = city.economy().ledger().balances.municipal as f64 / 100.0;
                (all, firms)
            };
            let before = count(&city);
            pass(&mut city, 1);
            let after = count(&city);
            let firms = after.1 - before.1;
            (after.0 - before.0 - firms, firms)
        };
        let (homes, firms) = paid(1.0);
        assert!(homes > 0.0 && firms > 1.0, "{homes} {firms}");
        for share in [0.5, 2.0] {
            let (now_homes, now_firms) = paid(share);
            assert!((now_homes - homes).abs() < 1e-6, "{homes} {now_homes}");
            // Each firm pays whole cents.
            let expected = firms * share;
            assert!((now_firms - expected).abs() < 0.3, "{expected} {now_firms}");
        }
    }

    #[test]
    fn a_forecast_and_the_bills_of_all_buildings_agree() {
        let mut city = living(2.0);
        with_firms(&mut city);
        let cells: Vec<usize> = city.sites().iter().map(|it| it.cell).collect();
        let sum = |bill: &dyn Fn(usize) -> f64| cells.iter().fold(0.0, |sum, it| sum + bill(*it));
        let water = sum(&|cell| city.water_bill(cell).map_or(0.0, |it| it.monthly));
        let sewage = sum(&|cell| city.sewage_bill(cell).map_or(0.0, |it| it.monthly));
        let (water_bills, sewage_bills) = (city.water_bills(), city.sewage_bills());
        assert!(water_bills.homes > 0.0 && water_bills.firms > 0.0);
        assert!((water_bills.homes + 2.0 * water_bills.firms - water).abs() < 1e-6);
        assert!((sewage_bills.homes + 2.0 * sewage_bills.firms - sewage).abs() < 1e-6);
    }

    #[test]
    fn a_loaded_city_asks_for_the_same() {
        let mut city = living(0.5);
        pass(&mut city, 125);
        let saved = serde_json::to_string(&city.saved()).unwrap();
        assert_eq!(saved.matches(r#""firmShare":0.5"#).count(), 2);
        let mut loaded = City::load(saved.as_bytes()).unwrap();
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(
            serde_json::to_string(&loaded.saved()).unwrap(),
            serde_json::to_string(&city.saved()).unwrap()
        );
        let saved = serde_json::to_string(&living(1.0).saved()).unwrap();
        assert!(!saved.contains("firmShare"));
    }

    #[test]
    fn saves_with_other_shares_are_refused() {
        let kinds = [
            ("waterCharges", CityError::Damaged("water charges")),
            ("sewageCharges", CityError::Damaged("sewage charges")),
        ];
        for (kind, error) in kinds {
            for share in [0.0, 1.0, 3.0] {
                let mut save = serde_json::to_value(living(2.0).saved()).unwrap();
                save[kind]["firmShare"] = serde_json::json!(share);
                let refused = City::load(save.to_string().as_bytes());
                assert_eq!(refused.err(), Some(error.clone()));
            }
        }
    }
}
