//! What the city emits, clean power, and an agreement with the region about it.
//!
//! Stations emit with the power that they supply, and vehicles with the time that they
//! are on the road, also in jams.

use crate::Invalid;
use prism_domain::carbon::{SavedCarbon, SavedFootprint};

/// Tonnes for each unit of power that is not clean, in a month.
const TONNES_PER_UNIT: f64 = 0.5;
/// Tonnes for each unit of heat from a heating plant, in a month. It burns gas, but loses less
/// of it than a power station.
const TONNES_PER_HEAT: f64 = 0.25;
/// Tonnes for a vehicle that is on the road for one tick.
const TONNES_PER_VEHICLE_TICK: f64 = 0.02;
/// What each unit costs on top if all power is clean. The first units are the cheapest,
/// so a share costs its square.
const PREMIUM: f64 = 5.0;
/// Tonnes for each resident in a month that the agreement allows.
pub const TARGET: f64 = 1.5;
/// What the region pays or asks for each tonne below or above the target.
pub const PRICE: f64 = 5.0;
/// The region wants no city that is this small.
pub const LEAST_RESIDENTS: f64 = 100.0;
/// Those who join stay for a year.
pub const LEAST_STAY: u64 = 600;

/// What the region pays for each unit of power in a round of ten ticks.
pub const POWER_PRICE: f64 = 0.5;
/// What the treasury writes beside it.
pub const POWER_SALES: &str = "Power for the region";

/// Not a number, below zero or above one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidShare;

/// Why a city cannot join the agreement or leave it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgreementRefusal {
    TooSmall,
    Joined,
    NotJoined,
    /// It has to stay for this many ticks.
    TooEarly(u64),
}

/// Tonnes in a month.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Footprint {
    pub power: f64,
    pub driving: f64,
    /// Of heating plants.
    pub heating: f64,
}

impl Footprint {
    pub fn total(&self) -> f64 {
        self.power + self.driving + self.heating
    }

    /// What the region pays for it, or asks for if below zero.
    pub fn payment(&self, residents: f64) -> f64 {
        PRICE * (TARGET * residents - self.total())
    }
}

/// What a month of emissions means for the budget.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Month {
    pub clean_power: f64,
    /// What the region paid for power.
    pub power_sales: f64,
    pub revenue: f64,
    pub charge: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Carbon {
    traffic: f64,
    clean_share: f64,
    joined: Option<u64>,
    last_month: Option<Footprint>,
    sells_power: bool,
    /// Units of power since the last settlement.
    sold: f64,
}

/// What this share of clean power costs on top in a month.
pub fn clean_power_cost(units: f64, share: f64) -> f64 {
    PREMIUM * units * share * share
}

impl Carbon {
    pub(crate) fn load(saved: Option<SavedCarbon>, now: u64) -> Result<Self, Invalid> {
        let Some(saved) = saved else {
            return Ok(Self::default());
        };
        let is_amount = |value: f64| value.is_finite() && value >= 0.0;
        let last = saved.last_month;
        let is_valid = is_amount(saved.traffic)
            && is_amount(saved.sold)
            && (0.0..=1.0).contains(&saved.clean_share)
            && saved.joined.is_none_or(|tick| tick <= now)
            && last.is_none_or(|it| {
                is_amount(it.power) && is_amount(it.driving) && is_amount(it.heating)
            });
        is_valid
            .then_some(Self {
                traffic: saved.traffic,
                clean_share: saved.clean_share,
                joined: saved.joined,
                sells_power: saved.sells_power,
                sold: saved.sold,
                last_month: last.map(
                    |SavedFootprint {
                         power,
                         driving,
                         heating,
                     }| Footprint {
                        power,
                        driving,
                        heating,
                    },
                ),
            })
            .ok_or(Invalid("carbon"))
    }

    pub(crate) fn saved(&self) -> Option<SavedCarbon> {
        (*self != Self::default()).then_some(SavedCarbon {
            traffic: self.traffic,
            clean_share: self.clean_share,
            joined: self.joined,
            sells_power: self.sells_power,
            sold: self.sold,
            last_month: self.last_month.map(
                |Footprint {
                     power,
                     driving,
                     heating,
                 }| SavedFootprint {
                    power,
                    driving,
                    heating,
                },
            ),
        })
    }

    pub fn clean_share(&self) -> f64 {
        self.clean_share
    }

    /// Whether the region buys power from wind and sun that nobody needs here.
    pub fn sells_power(&self) -> bool {
        self.sells_power
    }

    pub(crate) fn sell_power(&mut self, sells: bool) {
        self.sells_power = sells;
    }

    /// Hands over what was left in a round, if the city sells it.
    pub(crate) fn hand_over(&mut self, units: f64) {
        if self.sells_power {
            self.sold += f64::max(0.0, units);
        }
    }

    /// What the region owes the city for power.
    pub fn power_owed(&self) -> f64 {
        self.sold * POWER_PRICE
    }

    pub fn is_in_agreement(&self) -> bool {
        self.joined.is_some()
    }

    /// `None` before the first settlement.
    pub fn last_month(&self) -> Option<Footprint> {
        self.last_month
    }

    pub(crate) fn set_clean_share(&mut self, share: f64) -> Result<(), InvalidShare> {
        if !(0.0..=1.0).contains(&share) {
            return Err(InvalidShare);
        }
        self.clean_share = share;
        Ok(())
    }

    pub(crate) fn join(&mut self, now: u64, residents: f64) -> Result<(), AgreementRefusal> {
        if self.joined.is_some() {
            return Err(AgreementRefusal::Joined);
        }
        if residents < LEAST_RESIDENTS {
            return Err(AgreementRefusal::TooSmall);
        }
        self.joined = Some(now);
        Ok(())
    }

    pub(crate) fn leave(&mut self, now: u64) -> Result<(), AgreementRefusal> {
        let joined = self.joined.ok_or(AgreementRefusal::NotJoined)?;
        let left = (joined + LEAST_STAY).saturating_sub(now);
        if left > 0 {
            return Err(AgreementRefusal::TooEarly(left));
        }
        self.joined = None;
        Ok(())
    }

    /// Counts the vehicles that are on the road in a tick.
    pub(crate) fn count_traffic(&mut self, vehicles: f64) {
        self.traffic += f64::max(0.0, vehicles);
    }

    /// Ends a month in which stations supplied this much power, some of it from
    /// wind and sun, and heating plants sent this much heat.
    pub(crate) fn settle(&mut self, supplied: f64, own: f64, heat: f64, residents: f64) -> Month {
        let power = f64::max(0.0, supplied - own);
        let footprint = Footprint {
            power: power * (1.0 - self.clean_share) * TONNES_PER_UNIT,
            driving: std::mem::take(&mut self.traffic) * TONNES_PER_VEHICLE_TICK,
            heating: heat * TONNES_PER_HEAT,
        };
        self.last_month = Some(footprint);
        let payment = if self.is_in_agreement() {
            footprint.payment(residents)
        } else {
            0.0
        };
        let power_sales = self.power_owed();
        self.sold = 0.0;
        Month {
            power_sales,
            clean_power: clean_power_cost(power, self.clean_share),
            revenue: f64::max(0.0, payment),
            charge: f64::max(0.0, -payment),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::City;

    #[test]
    fn power_and_traffic_make_the_footprint() {
        let mut carbon = Carbon::default();
        carbon.count_traffic(30.0);
        carbon.count_traffic(20.0);
        assert_eq!(carbon.settle(100.0, 0.0, 0.0, 200.0), Month::default());
        let dirty = carbon.last_month().unwrap();
        assert_eq!((dirty.power, dirty.driving), (50.0, 1.0));
        // The count starts again.
        carbon.set_clean_share(0.5).unwrap();
        let month = carbon.settle(100.0, 0.0, 0.0, 200.0);
        let cleaner = carbon.last_month().unwrap();
        assert_eq!((cleaner.power, cleaner.driving), (25.0, 0.0));
        assert_eq!(month.clean_power, clean_power_cost(100.0, 0.5));
        // The second half costs more than the first.
        assert_eq!(clean_power_cost(100.0, 0.5), 125.0);
        assert_eq!(clean_power_cost(100.0, 1.0), 500.0);
        assert_eq!(carbon.set_clean_share(1.1), Err(InvalidShare));
        assert_eq!(carbon.set_clean_share(f64::NAN), Err(InvalidShare));
    }

    #[test]
    fn the_region_pays_or_charges_for_what_differs_from_the_target() {
        let mut carbon = Carbon::default();
        assert_eq!(carbon.join(0, 99.0), Err(AgreementRefusal::TooSmall));
        assert_eq!(carbon.leave(0), Err(AgreementRefusal::NotJoined));
        carbon.join(50, 100.0).unwrap();
        assert_eq!(carbon.join(60, 100.0), Err(AgreementRefusal::Joined));
        // 200 tonnes, where 150 are allowed.
        let above = carbon.settle(400.0, 0.0, 0.0, 100.0);
        assert_eq!((above.charge, above.revenue), (250.0, 0.0));
        let below = carbon.settle(200.0, 0.0, 0.0, 100.0);
        assert_eq!((below.charge, below.revenue), (0.0, 250.0));
        assert_eq!(carbon.settle(300.0, 0.0, 0.0, 100.0), Month::default());
        assert_eq!(carbon.leave(649), Err(AgreementRefusal::TooEarly(1)));
        carbon.leave(650).unwrap();
        assert_eq!(carbon.settle(400.0, 0.0, 0.0, 100.0), Month::default());
    }

    #[test]
    fn a_city_pays_for_clean_power_and_emits_less() {
        let mut dirty = City::living().ok().unwrap();
        let mut clean = City::living().ok().unwrap();
        clean.set_clean_power(0.5).unwrap();
        clean.join_climate_agreement().unwrap();
        let mut residents = 0.0;
        while clean.tick < 200 {
            // Others move in after a month was settled.
            residents = clean.population();
            dirty.step().unwrap();
            clean.step().unwrap();
        }
        let of = |city: &City| city.carbon().last_month().unwrap();
        assert!(of(&dirty).driving > 0.0);
        assert_eq!(of(&clean).driving, of(&dirty).driving);
        assert_eq!(of(&clean).power, of(&dirty).power / 2.0);
        let (with, without) = (clean.last_settlement(), dirty.last_settlement());
        let extra = with.utility_operating_cost - without.utility_operating_cost;
        let cost = clean_power_cost(clean.supply().power.served, 0.5);
        assert!((extra - cost).abs() < 1e-6, "{extra} {cost}");
        let payment = of(&clean).payment(residents);
        assert!(payment > 0.0);
        let paid = with.climate_revenue;
        assert!((paid - payment).abs() < 1e-6, "{paid} {payment}");
        let postings = clean.treasury.postings().iter();
        assert!(postings.clone().any(|it| it.reason == "Climate agreement"));
        // Without policies nothing is paid.
        assert_eq!(
            (without.climate_revenue, without.climate_charge),
            (0.0, 0.0)
        );
    }

    #[test]
    fn jams_and_trams_count_as_they_should() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..20 {
            city.step().unwrap();
        }
        let on_road = |city: &City| {
            let streets = city.traffic().streets().iter();
            streets.map(|it| it.weighted_vehicles).sum::<f64>()
        };
        let before = city.carbon().traffic;
        city.step().unwrap();
        // There are no trams in this city.
        assert!((city.carbon().traffic - before - on_road(&city)).abs() < 1e-9);
    }

    #[test]
    fn saves_keep_policies_and_the_count() {
        let mut city = City::living().ok().unwrap();
        city.set_clean_power(0.25).unwrap();
        city.join_climate_agreement().unwrap();
        for _ in 0..75 {
            city.step().unwrap();
        }
        let mut again = City::load(&city.save_file().unwrap()).ok().unwrap();
        assert_eq!(again.carbon(), city.carbon());
        for _ in 0..75 {
            city.step().unwrap();
            again.step().unwrap();
        }
        assert_eq!(again.save_file(), city.save_file());
        assert_eq!(Carbon::default().saved(), None);
    }

    #[test]
    fn saves_with_impossible_numbers_are_refused() {
        let good = SavedCarbon {
            traffic: 5.0,
            clean_share: 0.5,
            joined: Some(10),
            last_month: Some(SavedFootprint {
                power: 1.0,
                driving: 2.0,
                heating: 0.0,
            }),
            sells_power: true,
            sold: 12.0,
        };
        assert_eq!(Carbon::load(Some(good), 10).unwrap().saved(), Some(good));
        let is_bad = |change: fn(&mut SavedCarbon)| {
            let mut saved = good;
            change(&mut saved);
            Carbon::load(Some(saved), 10) == Err(Invalid("carbon"))
        };
        assert!(is_bad(|it| it.traffic = -1.0));
        assert!(is_bad(|it| it.traffic = f64::NAN));
        assert!(is_bad(|it| it.clean_share = 1.5));
        assert!(is_bad(|it| it.sold = -1.0));
        assert!(is_bad(|it| it.joined = Some(11)));
        assert!(is_bad(|it| it.last_month = Some(SavedFootprint {
            power: -1.0,
            driving: 0.0,
            heating: 0.0
        })));
    }
}
