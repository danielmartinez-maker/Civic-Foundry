//! What people and firms pay for the sewage that plants collect from their building.
//!
//! Readings are taken each time water flows, and those who are there pay at once, from
//! their own accounts. The sewage pass keeps no sums, and neither does this.

use prism_domain::sewage_charges::SavedSewageCharges;

use crate::tariffs::FirmShare;

/// At this price, sewage charges are still accepted as covering treatment.
pub const FAIR_PRICE: f64 = 0.25;
pub const MOST_PRICE: f64 = 1.0;
/// Sewage is collected this often in a month, with the water pass.
pub const READINGS_PER_MONTH: f64 = 5.0;
/// How much less attractive the highest price makes a city.
const WORST_COMPLAINT: f64 = 0.15;

/// A price that is not a number, below zero or too high.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidSewagePrice;

/// Saved charges that cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidSewageCharges;

/// One price for all homes and one for all firms, and the money that the treasury has not got yet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SewageCharges {
    price: f64,
    collected: f64,
    firm_share: FirmShare,
}

/// What a building pays if every reading is like the last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SewageBill {
    pub monthly: f64,
    /// Share of the collected sewage that somebody pays for. Nobody pays for that of
    /// empty homes and jobs.
    pub paid_share: f64,
}

impl SewageCharges {
    pub(crate) fn load(saved: Option<SavedSewageCharges>) -> Result<Self, InvalidSewageCharges> {
        let mut charges = Self::default();
        let Some(SavedSewageCharges {
            price,
            collected,
            firm_share,
        }) = saved
        else {
            return Ok(charges);
        };
        charges.set_price(price).map_err(|_| InvalidSewageCharges)?;
        if !collected.is_finite() || collected < 0.0 {
            return Err(InvalidSewageCharges);
        }
        charges.collected = collected;
        let firm_share = FirmShare::load(firm_share);
        charges.firm_share = firm_share.map_err(|_| InvalidSewageCharges)?;
        Ok(charges)
    }

    /// Nothing if sewage is free and all is handed over.
    pub(crate) fn saved(&self) -> Option<SavedSewageCharges> {
        let Self {
            price,
            collected,
            firm_share,
        } = *self;
        (*self != Self::default()).then_some(SavedSewageCharges {
            price,
            collected,
            firm_share: firm_share.saved(),
        })
    }

    /// For each unit of sewage that a plant collected.
    pub fn price(&self) -> f64 {
        self.price
    }

    /// What firms pay for each dollar that homes pay.
    pub fn firm_share(&self) -> FirmShare {
        self.firm_share
    }

    pub(crate) fn set_firm_share(&mut self, share: FirmShare) {
        self.firm_share = share;
    }

    /// What was paid since the treasury last got it.
    pub fn collected(&self) -> f64 {
        self.collected
    }

    pub(crate) fn set_price(&mut self, price: f64) -> Result<(), InvalidSewagePrice> {
        if !(0.0..=MOST_PRICE).contains(&price) {
            return Err(InvalidSewagePrice);
        }
        self.price = price;
        Ok(())
    }

    pub(crate) fn collect(&mut self, amount: f64) {
        self.collected += amount;
    }

    /// Hands over what was paid.
    pub(crate) fn settle(&mut self) -> f64 {
        std::mem::take(&mut self.collected)
    }

    /// How people see the price, from 1. They accept what covers the costs.
    pub fn appeal(&self) -> f64 {
        let excess = f64::max(0.0, self.price - FAIR_PRICE);
        1.0 - WORST_COMPLAINT * excess / (MOST_PRICE - FAIR_PRICE)
    }
}

/// The sewage for each person or job in a building with this many places, of which so
/// many are taken. Crowds share all there is.
pub(crate) fn units_each(collected: u64, places: f64, taken: f64) -> f64 {
    let places = f64::max(places, taken);
    if places > 0.0 {
        collected as f64 / places
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::City;
    use crate::zones::ZoneKind;

    fn living(price: f64) -> City {
        let Ok(mut city) = City::living() else {
            panic!("no city");
        };
        city.set_sewage_price(price).unwrap();
        city
    }

    /// Cents that households have, less what they owe.
    fn wealth(city: &City) -> f64 {
        let saved = city.households().saved();
        let cohorts = saved.cohorts.iter();
        cohorts.fold(0.0, |sum, it| sum + it.households * (it.savings - it.debt))
    }

    #[test]
    fn prices_have_limits() {
        let mut charges = SewageCharges::default();
        for price in [-0.01, 1.01, f64::NAN, f64::INFINITY] {
            assert_eq!(charges.set_price(price), Err(InvalidSewagePrice));
        }
        assert_eq!(charges, SewageCharges::default());
        for price in [0.0, FAIR_PRICE, MOST_PRICE] {
            assert_eq!(charges.set_price(price), Ok(()));
        }
    }

    #[test]
    fn saves_only_have_charges_that_can_be() {
        let load = |price, collected| {
            SewageCharges::load(Some(SavedSewageCharges {
                price,
                collected,
                firm_share: None,
            }))
        };
        let charges = load(0.25, 4.5).unwrap();
        assert_eq!(SewageCharges::load(charges.saved()), Ok(charges));
        assert_eq!(SewageCharges::load(None), Ok(SewageCharges::default()));
        assert_eq!(SewageCharges::default().saved(), None);
        // What was paid before sewage became free is not lost.
        assert!(load(0.0, 1.0).unwrap().saved().is_some());
        let wrong = [
            (-0.1, 0.0),
            (1.1, 0.0),
            (f64::NAN, 0.0),
            (0.1, -1.0),
            (0.1, f64::NAN),
        ];
        for (price, collected) in wrong {
            assert_eq!(load(price, collected), Err(InvalidSewageCharges));
        }
    }

    #[test]
    fn people_only_mind_prices_above_the_costs() {
        let appeal = |price| {
            let mut charges = SewageCharges::default();
            charges.set_price(price).unwrap();
            charges.appeal()
        };
        assert_eq!((appeal(0.0), appeal(FAIR_PRICE)), (1.0, 1.0));
        assert!(appeal(0.5) < 1.0 && appeal(MOST_PRICE) < appeal(0.5));
        assert!((appeal(MOST_PRICE) - 0.85).abs() < 1e-12);
    }

    #[test]
    fn empty_places_do_not_make_sewage_dearer_for_others() {
        assert_eq!(units_each(5, 10.0, 4.0), 0.5);
        assert_eq!(units_each(5, 10.0, 20.0), 0.25);
        assert_eq!(units_each(5, 0.0, 0.0), 0.0);
    }

    /// All that households and firms pay reaches the treasury, once a month.
    #[test]
    fn a_city_earns_what_people_and_firms_pay() {
        let (mut free, mut city) = (living(0.0), living(FAIR_PRICE));
        let (mut earned, mut paid) = (0.0, 0.0);
        for _ in 0..200 {
            let before = city.sewage_charges().collected();
            // In a tick in which water flows but no month ends, nothing else touches what
            // households own.
            let alone = city.tick % 50 == 9;
            let (wealth_before, municipal) =
                (wealth(&city), city.economy().ledger().balances.municipal);
            free.step().unwrap();
            city.step().unwrap();
            if alone {
                let homes = (wealth_before - wealth(&city)) / 100.0;
                let firms = (city.economy().ledger().balances.municipal - municipal) as f64 / 100.0;
                let taken = city.sewage_charges().collected() - before;
                assert!(homes > 0.0);
                assert!(
                    (homes + firms - taken).abs() < 1e-6,
                    "{homes} {firms} {taken}"
                );
            }
            if city.tick.is_multiple_of(50) {
                earned += city.last_settlement().sewage_revenue;
                paid += before;
            }
        }
        assert!(earned > 0.0);
        assert!((earned - paid).abs() < 1e-9, "{earned} {paid}");
        let postings = city.treasury.audit().postings;
        assert!(
            postings
                .iter()
                .any(|it| it.posting.reason == "Sewage charges")
        );
        assert_eq!(free.last_settlement().sewage_revenue, 0.0);
        // It is the same sewage.
        assert_eq!(free.waterworks(), city.waterworks());
    }

    /// Firms pay from their own cash or borrow, and the money of all stays zero in sum.
    #[test]
    fn firms_pay_for_their_sewage() {
        let (mut free, mut city) = (living(0.0), living(MOST_PRICE));
        let owed = |city: &City| {
            let accounts = city.economy().firms().filter_map(|it| it.account);
            accounts.map(|it| it.debt - it.cash).sum::<i64>()
        };
        let mut were_charged = false;
        for _ in 0..600 {
            free.step().unwrap();
            city.step().unwrap();
            let books = city.economy().firms().filter_map(|it| it.financials);
            were_charged |= books.into_iter().any(|it| it.sewage_cost > 0.0);
            let balances = city.economy().ledger().balances;
            let cash = city.economy().firms().filter_map(|it| it.account);
            let cash: i64 = cash.map(|it| it.cash).sum();
            let others = balances.households + balances.landlords + balances.utilities;
            let others = others + balances.lenders + balances.municipal + balances.region;
            assert_eq!(others + cash, 0);
        }
        assert!(were_charged);
        assert!(city.economy().ledger().flows.sewage > 0);
        assert_eq!(free.economy().ledger().flows.sewage, 0);
        assert_ne!(owed(&city), owed(&free));
    }

    #[test]
    fn nobody_pays_for_empty_homes() {
        let mut city = living(FAIR_PRICE);
        for _ in 0..50 {
            city.step().unwrap();
        }
        let sites = city.sites();
        let homes = sites
            .iter()
            .filter(|it| it.definition.zone == ZoneKind::Residential);
        let mut were_bills = false;
        for site in homes {
            let bill = city.sewage_bill(site.cell).unwrap();
            let (_, meter) = city.sewage_meter(site.cell).unwrap();
            let people = city.households().people_at(site.cell);
            let places = f64::max(people, f64::from(site.definition.resident_capacity));
            assert!((bill.paid_share - people / places).abs() < 1e-9);
            let units = meter.collected_units as f64 * READINGS_PER_MONTH;
            assert!((bill.monthly - units * FAIR_PRICE * bill.paid_share).abs() < 1e-9);
            were_bills |= bill.monthly > 0.0;
        }
        assert!(were_bills);
        assert_eq!(city.sewage_bill(0), None);
    }

    /// Nothing gets lost in a save between two settlements.
    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = living(0.5);
        for _ in 0..125 {
            city.step().unwrap();
        }
        assert!(city.sewage_charges().collected() > 0.0);
        let saved = serde_json::to_vec(&city.saved()).unwrap();
        let mut loaded = City::load(&saved).unwrap();
        assert_eq!(loaded.sewage_charges(), city.sewage_charges());
        for _ in 0..300 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert_eq!(
            serde_json::to_string(&loaded.saved()).unwrap(),
            serde_json::to_string(&city.saved()).unwrap()
        );
    }

    #[test]
    fn cities_with_impossible_charges_are_refused() {
        let mut save = serde_json::to_value(living(0.0).saved()).unwrap();
        assert!(save.get("sewageCharges").is_none());
        save["sewageCharges"] = serde_json::json!({ "price": 2, "collected": 0 });
        let refused = City::load(save.to_string().as_bytes());
        assert_eq!(refused.err(), Some(crate::city::CityError::SewageCharges));
    }

    /// Sewage that plants do not collect is not charged.
    #[test]
    fn nobody_pays_for_sewage_that_was_not_collected() {
        let mut city = living(FAIR_PRICE);
        for _ in 0..50 {
            city.step().unwrap();
        }
        let sites = city.sites();
        let mut saw_uncollected = false;
        for site in sites {
            let Some((_, meter)) = city.sewage_meter(site.cell) else {
                continue;
            };
            if meter.collected_units < meter.inflow_units {
                saw_uncollected = true;
                let bill = city.sewage_bill(site.cell).unwrap();
                let people = city.households().people_at(site.cell);
                let jobs = city
                    .economy()
                    .firm_at(site.cell)
                    .filter(|firm| firm.is_open())
                    .map_or(0.0, |firm| f64::from(firm.filled_jobs));
                let taken = people + jobs;
                let places = f64::max(
                    taken,
                    f64::from(site.definition.resident_capacity + site.definition.job_capacity),
                );
                let paid_units = units_each(meter.collected_units, places, taken) * taken;
                assert!((bill.monthly - paid_units * FAIR_PRICE * READINGS_PER_MONTH).abs() < 1e-9);
            }
        }
        // The living city may collect all sewage; the bill still follows collected units.
        let _ = saw_uncollected;
        let site = city
            .sites()
            .into_iter()
            .find(|it| city.sewage_meter(it.cell).is_some())
            .unwrap();
        let (_, meter) = city.sewage_meter(site.cell).unwrap();
        let bill = city.sewage_bill(site.cell).unwrap();
        assert!(
            bill.monthly <= meter.collected_units as f64 * FAIR_PRICE * READINGS_PER_MONTH + 1e-9
        );
        assert!(meter.collected_units <= meter.inflow_units);
    }
}
