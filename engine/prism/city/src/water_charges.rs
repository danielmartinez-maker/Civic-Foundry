//! What people and firms pay for the water that their building gets.
//!
//! Meters are read each time water flows, and those who are there pay at once, from
//! their own accounts. Meters keep no sums, and neither does this.

use crate::Invalid;
use prism_domain::water_charges::SavedWaterCharges;

use crate::tariffs::FirmShare;

/// At this price, a water plant that runs full earns what it costs.
pub const FAIR_PRICE: f64 = 0.25;
pub const MOST_PRICE: f64 = 1.0;
/// What the city can ask of each home and firm in a month, whatever they use.
pub const BASE_FEES: [f64; 4] = [0.0, 2.0, 5.0, 10.0];
/// Water flows this often in a month.
pub const READINGS_PER_MONTH: f64 = 5.0;
/// How much less attractive the highest price makes a city.
const WORST_COMPLAINT: f64 = 0.15;
/// The same for the highest base fee.
const WORST_FEE_COMPLAINT: f64 = 0.05;

/// A price that is not a number, below zero or too high.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidWaterPrice;

/// Why a base fee stays as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeeRefusal {
    /// Not one of `BASE_FEES`.
    Fee,
    /// A board sets the prices, and it asks for no fee.
    Board,
}

/// One price for all homes and one for all firms, and the money that the treasury has not got yet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WaterCharges {
    price: f64,
    collected: f64,
    firm_share: FirmShare,
    base_fee: f64,
}

/// What a building pays if every reading is like the last.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterBill {
    pub monthly: f64,
    /// What households with low incomes do not have to pay.
    pub spared: f64,
    /// Share of the water that somebody pays for. Nobody pays for that of empty homes
    /// and jobs.
    pub paid_share: f64,
}

impl WaterCharges {
    pub(crate) fn load(saved: Option<SavedWaterCharges>) -> Result<Self, Invalid> {
        let mut charges = Self::default();
        let Some(SavedWaterCharges {
            price,
            collected,
            firm_share,
            base_fee,
        }) = saved
        else {
            return Ok(charges);
        };
        charges
            .set_price(price)
            .map_err(|_| Invalid("water charges"))?;
        if !collected.is_finite() || collected < 0.0 {
            return Err(Invalid("water charges"));
        }
        charges.collected = collected;
        let firm_share = FirmShare::load(firm_share);
        charges.firm_share = firm_share.map_err(|_| Invalid("water charges"))?;
        if let Some(fee) = base_fee {
            // Saves say nothing about a fee that there is not, and must not say so.
            if fee == 0.0 || charges.set_base_fee(fee).is_err() {
                return Err(Invalid("water charges"));
            }
        }
        Ok(charges)
    }

    /// Nothing if water is free and all is handed over.
    pub(crate) fn saved(&self) -> Option<SavedWaterCharges> {
        let Self {
            price,
            collected,
            firm_share,
            base_fee,
        } = *self;
        (*self != Self::default()).then_some(SavedWaterCharges {
            price,
            collected,
            firm_share: firm_share.saved(),
            base_fee: (base_fee > 0.0).then_some(base_fee),
        })
    }

    /// For each unit of water.
    pub fn price(&self) -> f64 {
        self.price
    }

    /// What each home with running water pays in a month, whatever it uses.
    pub fn base_fee(&self) -> f64 {
        self.base_fee
    }

    pub(crate) fn set_base_fee(&mut self, fee: f64) -> Result<(), FeeRefusal> {
        if !BASE_FEES.contains(&fee) {
            return Err(FeeRefusal::Fee);
        }
        self.base_fee = fee;
        Ok(())
    }

    pub(crate) fn end_base_fee(&mut self) {
        self.base_fee = 0.0;
    }

    /// Whether nobody pays for water.
    pub fn is_free(&self) -> bool {
        self.price == 0.0 && self.base_fee == 0.0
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

    pub(crate) fn set_price(&mut self, price: f64) -> Result<(), InvalidWaterPrice> {
        if !(0.0..=MOST_PRICE).contains(&price) {
            return Err(InvalidWaterPrice);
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

    /// How people see the price and the fee, from 1. They accept a price that covers the
    /// costs, but nobody likes to pay a fee.
    pub fn appeal(&self) -> f64 {
        let excess = f64::max(0.0, self.price - FAIR_PRICE);
        let most_fee = BASE_FEES[BASE_FEES.len() - 1];
        1.0 - WORST_COMPLAINT * excess / (MOST_PRICE - FAIR_PRICE)
            - WORST_FEE_COMPLAINT * self.base_fee / most_fee
    }
}

/// The water for each person or job in a building with this many places, of which so
/// many are taken. Crowds share all there is.
pub(crate) fn units_each(delivered: u64, places: f64, taken: f64) -> f64 {
    let places = f64::max(places, taken);
    if places > 0.0 {
        delivered as f64 / places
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
        city.set_water_price(price).unwrap();
        city
    }

    /// Cents that households have, less what they owe.
    fn wealth(city: &City) -> f64 {
        city.households().wealth() as f64
    }

    #[test]
    fn prices_have_limits() {
        let mut charges = WaterCharges::default();
        for price in [-0.01, 1.01, f64::NAN, f64::INFINITY] {
            assert_eq!(charges.set_price(price), Err(InvalidWaterPrice));
        }
        assert_eq!(charges, WaterCharges::default());
        for price in [0.0, FAIR_PRICE, MOST_PRICE] {
            assert_eq!(charges.set_price(price), Ok(()));
        }
    }

    #[test]
    fn saves_only_have_charges_that_can_be() {
        let load = |price, collected| {
            WaterCharges::load(Some(SavedWaterCharges {
                price,
                collected,
                firm_share: None,
                base_fee: None,
            }))
        };
        let charges = load(0.25, 4.5).unwrap();
        assert_eq!(WaterCharges::load(charges.saved()), Ok(charges));
        assert_eq!(WaterCharges::load(None), Ok(WaterCharges::default()));
        assert_eq!(WaterCharges::default().saved(), None);
        // What was paid before water became free is not lost.
        assert!(load(0.0, 1.0).unwrap().saved().is_some());
        let wrong = [
            (-0.1, 0.0),
            (1.1, 0.0),
            (f64::NAN, 0.0),
            (0.1, -1.0),
            (0.1, f64::NAN),
        ];
        for (price, collected) in wrong {
            assert_eq!(load(price, collected), Err(Invalid("water charges")));
        }
    }

    #[test]
    fn only_some_fees_exist_and_nobody_likes_them() {
        let mut charges = WaterCharges::default();
        for fee in [-2.0, 1.0, 11.0, f64::NAN] {
            assert_eq!(charges.set_base_fee(fee), Err(FeeRefusal::Fee));
        }
        assert_eq!(charges, WaterCharges::default());
        let mut appeal = 1.1;
        for fee in BASE_FEES {
            charges.set_base_fee(fee).unwrap();
            assert!(charges.appeal() < appeal);
            appeal = charges.appeal();
            assert_eq!(charges.is_free(), fee == 0.0);
            assert_eq!(WaterCharges::load(charges.saved()), Ok(charges));
        }
        for fee in [0.0, 3.0, f64::NAN] {
            let saved = charges.saved().map(|it| SavedWaterCharges {
                base_fee: Some(fee),
                ..it
            });
            assert_eq!(WaterCharges::load(saved), Err(Invalid("water charges")));
        }
    }

    /// What homes and firms paid in the next reading, in cents.
    fn paid_next(city: &mut City) -> (i64, i64) {
        let firms = |city: &City| city.economy().ledger().balances.municipal;
        while city.tick % 50 != 9 {
            city.step().unwrap();
        }
        let before = (city.water_charges().collected(), firms(city));
        city.step().unwrap();
        let all = (city.water_charges().collected() - before.0) * 100.0;
        let firms = firms(city) - before.1;
        (all.round() as i64 - firms, firms)
    }

    #[test]
    fn each_home_and_firm_with_water_pays_the_fee() {
        let mut city = living(0.0);
        for _ in 0..200 {
            city.step().unwrap();
        }
        assert_eq!(paid_next(&mut city), (0, 0));
        city.set_water_fee(5.0).unwrap();
        city.set_water_share(2.0).unwrap();
        let (homes, firms) = paid_next(&mut city);
        // A fifth of the fee in each of the five readings of a month.
        assert!(homes > 0 && homes % 100 == 0, "{homes}");
        assert!(homes as usize <= 100 * city.households().at_home().count());
        assert!(firms > 0 && firms % 200 == 0, "{firms}");
        let bills = city.water_bills();
        assert_eq!(bills.homes, homes as f64 * 5.0 / 100.0);
        assert_eq!(2.0 * bills.firms, firms as f64 * 5.0 / 100.0);
        let sites = city.sites();
        let monthly = sites.iter().filter_map(|it| city.water_bill(it.cell));
        let monthly: f64 = monthly.map(|it| it.monthly).sum();
        assert!((monthly - bills.homes - 2.0 * bills.firms).abs() < 1e-6);
        city.set_social_tariff(crate::tariffs::SocialTariff::Free);
        let sites = city.sites();
        let spared = sites.iter().filter_map(|it| city.water_bill(it.cell));
        let spared: f64 = spared.map(|it| it.spared).sum();
        assert!(spared > 0.0);
        let less = paid_next(&mut city).0;
        assert_eq!(homes - less, (spared * 100.0 / 5.0).round() as i64);
    }

    #[test]
    fn a_board_asks_for_no_fee() {
        let mut city = living(0.25);
        city.set_water_fee(10.0).unwrap();
        city.use_utility_board(true).unwrap();
        assert_eq!(city.water_charges().base_fee(), 0.0);
        assert_eq!(city.set_water_fee(2.0), Err(FeeRefusal::Board));
        let mut save = serde_json::to_value(city.saved()).unwrap();
        assert!(City::load(save.to_string().as_bytes()).is_ok());
        save["waterCharges"]["baseFee"] = serde_json::json!(2.0);
        assert!(City::load(save.to_string().as_bytes()).is_err());
    }

    #[test]
    fn a_loaded_city_asks_for_the_same_fee() {
        let mut city = living(0.1);
        city.set_water_fee(2.0).unwrap();
        for _ in 0..125 {
            city.step().unwrap();
        }
        let saved = |city: &City| serde_json::to_string(&city.saved()).unwrap();
        let mut again = City::load(saved(&city).as_bytes()).ok().unwrap();
        for _ in 0..200 {
            city.step().unwrap();
            again.step().unwrap();
        }
        assert_eq!(saved(&again), saved(&city));
    }

    #[test]
    fn people_only_mind_prices_above_the_costs() {
        let appeal = |price| {
            let mut charges = WaterCharges::default();
            charges.set_price(price).unwrap();
            charges.appeal()
        };
        assert_eq!((appeal(0.0), appeal(FAIR_PRICE)), (1.0, 1.0));
        assert!(appeal(0.5) < 1.0 && appeal(MOST_PRICE) < appeal(0.5));
        assert!((appeal(MOST_PRICE) - 0.85).abs() < 1e-12);
    }

    #[test]
    fn empty_places_do_not_make_water_dearer_for_others() {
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
            let before = city.water_charges().collected();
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
                let taken = city.water_charges().collected() - before;
                assert!(homes > 0.0);
                assert!(
                    (homes + firms - taken).abs() < 1e-6,
                    "{homes} {firms} {taken}"
                );
            }
            if city.tick.is_multiple_of(50) {
                earned += city.last_settlement().water_revenue;
                paid += before;
            }
        }
        assert!(earned > 0.0);
        assert!((earned - paid).abs() < 1e-9, "{earned} {paid}");
        let postings = city.treasury.audit().postings;
        assert!(
            postings
                .iter()
                .any(|it| it.posting.reason == "Water charges")
        );
        assert_eq!(free.last_settlement().water_revenue, 0.0);
        // It is the same water.
        assert_eq!(free.waterworks(), city.waterworks());
    }

    /// Firms pay from their own cash or borrow, and the money of all stays zero in sum.
    #[test]
    fn firms_pay_for_their_water() {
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
            were_charged |= books.into_iter().any(|it| it.water_cost > 0.0);
            let balances = city.economy().ledger().balances;
            let cash = city.economy().firms().filter_map(|it| it.account);
            let cash: i64 = cash.map(|it| it.cash).sum();
            let others = balances.households + balances.landlords + balances.utilities;
            let others = others + balances.lenders + balances.municipal + balances.region;
            assert_eq!(others + cash, 0);
        }
        assert!(were_charged);
        assert!(city.economy().ledger().flows.water > 0);
        assert_eq!(free.economy().ledger().flows.water, 0);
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
            let bill = city.water_bill(site.cell).unwrap();
            let (_, meter) = city.water_meter(site.cell).unwrap();
            let people = city.households().people_at(site.cell);
            let places = f64::max(people, f64::from(site.definition.resident_capacity));
            assert!((bill.paid_share - people / places).abs() < 1e-9);
            let units = meter.delivered_units as f64 * READINGS_PER_MONTH;
            assert!((bill.monthly - units * FAIR_PRICE * bill.paid_share).abs() < 1e-9);
            were_bills |= bill.monthly > 0.0;
        }
        assert!(were_bills);
        assert_eq!(city.water_bill(0), None);
    }

    /// Nothing gets lost in a save between two settlements.
    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = living(0.5);
        for _ in 0..125 {
            city.step().unwrap();
        }
        assert!(city.water_charges().collected() > 0.0);
        let saved = serde_json::to_vec(&city.saved()).unwrap();
        let mut loaded = City::load(&saved).unwrap();
        assert_eq!(loaded.water_charges(), city.water_charges());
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
        assert!(save.get("waterCharges").is_none());
        save["waterCharges"] = serde_json::json!({ "price": 2, "collected": 0 });
        let refused = City::load(save.to_string().as_bytes());
        assert_eq!(
            refused.err(),
            Some(crate::city::CityError::Damaged("water charges"))
        );
    }
}
