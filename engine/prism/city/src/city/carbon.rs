//! Clean power and the climate agreement.

use prism_domain::transit::TransitMode;

use super::City;
use crate::carbon::{AgreementRefusal, Carbon, InvalidShare, Month};

impl City {
    pub fn carbon(&self) -> &Carbon {
        &self.carbon
    }

    /// Buys this share of the power as clean power, from the next settlement on.
    pub(super) fn do_set_clean_power(&mut self, share: f64) -> Result<(), InvalidShare> {
        self.carbon.set_clean_share(share)
    }

    /// Sells power from wind and sun that nobody needs or stores to the region, or no longer.
    pub(super) fn do_sell_power(&mut self, sells: bool) {
        self.carbon.sell_power(sells);
    }

    /// The region takes what was left in the last round.
    pub(super) fn hand_over_power(&mut self) {
        if self.carbon.sells_power() {
            let left = self.storage().wasted;
            self.carbon.hand_over(left);
        }
    }

    pub(super) fn do_join_climate_agreement(&mut self) -> Result<(), AgreementRefusal> {
        self.carbon.join(self.tick, self.population())
    }

    pub(super) fn do_leave_climate_agreement(&mut self) -> Result<(), AgreementRefusal> {
        self.carbon.leave(self.tick)
    }

    /// Counts what is on the road now. Trams and electric cars burn nothing.
    pub(super) fn count_traffic(&mut self) {
        let streets = self.traffic.streets().iter();
        let all = streets.fold(0.0, |sum, it| sum + it.weighted_vehicles);
        let trams = self.transit.load_of(TransitMode::Tram, &self.network);
        let share = self.electric_cars().share();
        let electric = if share > 0.0 {
            let cars = self.traffic.on_the_road(&self.network);
            share * cars.fold(0.0, |sum, (_, cars)| sum + cars)
        } else {
            0.0
        };
        self.carbon.count_traffic(all - trams - electric);
    }

    pub(super) fn settle_carbon(&mut self) -> Month {
        let own = self.own_clean_power();
        self.carbon.settle(
            self.supply.power.served,
            own,
            self.heat_pass.sent,
            self.population(),
        )
    }
}
