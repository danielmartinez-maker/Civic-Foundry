//! Visitors who come more in some seasons, and the winter market that the city can hold.

use prism_world::climate::Season;

use super::City;
use crate::hotels::Interest;
use crate::seasons::{MARKET_PRICE, appeal, season_at};

impl City {
    pub(super) fn do_set_seasonal_pricing(&mut self, enabled: bool) {
        self.hotels.set_seasonal_pricing(enabled);
    }

    /// Both the per-season arrival forecast and the current booking round use this factor.
    pub(super) fn visitor_season_factor(&self, season: Season, market: bool) -> f64 {
        let baseline = appeal(season, market) * self.sales() * (1.0 + self.nights().visitors);
        if self.hotels.seasonal_pricing() {
            baseline * crate::seasons::price_appeal(self.hotels.room_price(season))
        } else {
            baseline
        }
    }

    pub fn has_winter_market(&self) -> bool {
        self.winter_market
    }

    /// Holds the market in this winter and those to come, or no longer.
    pub(super) fn do_hold_winter_market(&mut self, is_held: bool) {
        self.winter_market = is_held;
    }

    /// How many would want to come in a round if the city were as it is now in another
    /// season, with or without the market.
    pub fn visitors_in(&self, season: Season, has_market: bool) -> u32 {
        let interest = Interest {
            season: self.visitor_season_factor(season, has_market),
            ..self.interest()
        };
        interest.visitors()
    }

    /// What the market costs in the month that ends now.
    pub(super) fn market_cost(&self) -> f64 {
        let is_winter = season_at(self.tick.saturating_sub(1)) == Season::Winter;
        if self.winter_market && is_winter {
            MARKET_PRICE
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seasons::SEASONS;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    #[test]
    fn seasonal_quotes_change_real_bookings_not_the_tax_rate() {
        use crate::hotels::{HotelKind, USUAL_TAX};
        let mut city = City::living().ok().unwrap();
        let save = |c: &City| serde_json::to_vec(&c.saved()).unwrap();
        let baseline = save(&city);
        let counts = |c: &City| SEASONS.map(|s| c.visitors_in(s, false));
        let flat = counts(&city);
        city.set_seasonal_pricing(true);
        assert_eq!(
            SEASONS.map(|s| city.hotels().room_price(s)),
            [80, 100, 120, 100]
        );
        let priced = counts(&city);
        assert!(
            priced[0] > flat[0] && priced[2] < flat[2],
            "{priced:?} / {flat:?}"
        );
        assert_eq!([flat[1], flat[3]], [priced[1], priced[3]]);
        assert_eq!(city.interest().visitors(), priced[0]);
        assert_eq!(city.forecast_room_tax(USUAL_TAX).revenue, 0.0);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert!(loaded.hotels().seasonal_pricing());
        assert_eq!(counts(&loaded), priced);
        loaded.set_seasonal_pricing(false);
        assert_eq!(save(&loaded), baseline);
        // Actual turnover only taxes occupied beds; the larger private price never enters public cash.
        let cell = 0;
        city.hotels.add(HotelKind::GrandHotel, cell);
        let came = city.hotels.turn_over(cell, priced[0]).came;
        assert_eq!(came, priced[0].min(120));
        assert_eq!(city.hotels.settle(), 0.0);
        city.hotels.turn_over(cell, 0);
        assert_eq!(city.hotels.settle(), f64::from(came * USUAL_TAX));
        assert_eq!(city.hotels.settle(), 0.0);
    }

    #[test]
    fn more_come_in_summer_and_a_market_helps_only_in_winter() {
        let city = City::living().ok().unwrap();
        let count = |has_market| SEASONS.map(|it| city.visitors_in(it, has_market));
        let [winter, spring, summer, autumn] = count(false);
        assert!(winter < spring && spring == autumn && autumn < summer);
        let [market, rest @ ..] = count(true);
        assert!(market > winter);
        assert_eq!(rest, [spring, summer, autumn]);
    }

    #[test]
    fn the_market_costs_money_in_winter_only() {
        let mut city = City::living().ok().unwrap();
        // The last month of winter ends at tick 150.
        assert_eq!(city.tick, 110);
        let mut other = city.clone();
        city.hold_winter_market(true);
        let less = |a: &City, b: &City| b.treasury.balance() - a.treasury.balance();
        pass(&mut city, 45);
        pass(&mut other, 45);
        let paid = less(&city, &other);
        assert!((paid - MARKET_PRICE).abs() < 1e-6, "{paid}");
        pass(&mut city, 150);
        pass(&mut other, 150);
        assert!((less(&city, &other) - paid).abs() < 1e-6);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let save = |city: &City| serde_json::to_vec(&city.saved()).unwrap();
        let mut city = City::living().ok().unwrap();
        assert!(
            !String::from_utf8(save(&city))
                .unwrap()
                .contains("winterMarket")
        );
        city.hold_winter_market(true);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert!(loaded.has_winter_market());
        pass(&mut city, 100);
        pass(&mut loaded, 100);
        assert_eq!(save(&loaded), save(&city));
    }
}
