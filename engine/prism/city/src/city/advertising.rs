//! Advertising for a city and what comes of it.

use super::City;
use crate::advertising::{Advertising, Audience, Reach, gain};
use crate::wage_tax::still_come;

impl City {
    pub fn advertising(&self) -> &Advertising {
        &self.advertising
    }

    /// Advertises there from now on.
    pub(super) fn do_advertise(&mut self, reach: Reach) {
        self.advertising.advertise(reach);
    }

    /// Advertises to them from now on.
    pub(super) fn do_address_advertising(&mut self, audience: Audience) {
        self.advertising.address(audience);
    }

    /// How many more people want to live here because of advertising, as a share.
    pub(super) fn more_newcomers(&self) -> f64 {
        let heard = self.advertising.heard_by(Audience::Residents);
        (1.0 + self.advertised(heard)) * still_come(self.wage_tax().rate()) - 1.0
    }

    /// How well the city knows its best trade, from 0 to 1.
    fn fame(&self) -> f64 {
        self.specialties.known().first().map_or(0.0, |it| it.1)
    }

    /// How many more people want to come, as a share, if so many have heard of the city.
    pub fn advertised(&self, heard: f64) -> f64 {
        gain(heard, self.fame())
    }

    /// The end of a month. Returns what it cost.
    pub(super) fn settle_advertising(&mut self) -> f64 {
        self.advertising.pass_month()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use crate::parks::ParkKind;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    #[test]
    fn more_visitors_want_to_come_and_the_city_pays_for_it() {
        let mut city = City::living().ok().unwrap();
        city.treasury.credit(1e6, "Test".to_owned());
        // Something to see, as only whole visitors count.
        let grid = city.world.terrain().grid;
        let cells =
            (0..grid.len()).map(|cell| ((cell % grid.width) as f64, (cell / grid.width) as f64));
        let parks = cells.filter(|&(x, y)| city.place_park(ParkKind::Playground, x, y).is_ok());
        assert_eq!(parks.take(6).count(), 6);
        let mut other = city.clone();
        city.advertise(Reach::Country);
        assert_eq!(city.interest(), other.interest());
        pass(&mut city, 40);
        pass(&mut other, 40);
        let less = other.treasury.balance() - city.treasury.balance();
        assert!((less - 2_800.0).abs() < 1.0, "{less}");
        for _ in 0..60 {
            city.settle_advertising();
        }
        let gain = city.advertised(1.0);
        assert!(gain >= 0.06);
        assert!((city.interest().advertised / gain - 1.0).abs() < 0.02);
        assert!(city.interest().visitors() > other.interest().visitors());
    }

    #[test]
    fn those_who_look_for_a_home_come_instead_of_visitors() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 40);
        city.advertise(Reach::Country);
        city.address_advertising(Audience::Residents);
        // How many want to come, over many months.
        let coming = |city: &City| {
            let mut city = city.clone();
            let months = (0..2_000).map(|month| {
                city.tick = month * 50;
                city.coming_people(1.0, 500.0)
            });
            months.sum::<i64>() as f64
        };
        let before = coming(&city);
        for _ in 0..60 {
            city.settle_advertising();
        }
        assert_eq!(city.interest().advertised, 0.0);
        let gain = city.more_newcomers();
        assert!(gain > 0.05, "{gain}");
        assert!((coming(&city) / before - 1.0 - gain).abs() < 0.01);
        // Nobody comes if there is no home.
        assert_eq!(city.coming_people(1.0, 0.0), 0);
        city.address_advertising(Audience::Visitors);
        assert_eq!(city.more_newcomers(), 0.0);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        assert!(
            !String::from_utf8(save(&city))
                .unwrap()
                .contains("\"advertising\"")
        );
        city.advertise(Reach::Region);
        city.address_advertising(Audience::Residents);
        pass(&mut city, 130);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.advertising(), city.advertising());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["advertising"]["heard"] = serde_json::json!(2);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("advertising")));
    }
}
