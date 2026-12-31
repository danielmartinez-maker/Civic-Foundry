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

    pub(super) fn do_join_climate_agreement(&mut self) -> Result<(), AgreementRefusal> {
        self.carbon.join(self.tick, self.population())
    }

    pub(super) fn do_leave_climate_agreement(&mut self) -> Result<(), AgreementRefusal> {
        self.carbon.leave(self.tick)
    }

    /// Counts what is on the road now. Trams burn nothing.
    pub(super) fn count_traffic(&mut self) {
        let streets = self.traffic.streets().iter();
        let all = streets.fold(0.0, |sum, it| sum + it.weighted_vehicles);
        let trams = self.transit.load_of(TransitMode::Tram, &self.network);
        self.carbon.count_traffic(all - trams);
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
