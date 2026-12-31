//! How much the region buys from a city.

use super::City;
use crate::slumps::Slump;

impl City {
    /// The bad time that lasts now.
    pub fn slump(&self) -> Option<Slump> {
        Slump::at(self.fate(), self.tick)
    }

    /// The one that people know will come.
    pub fn coming_slump(&self) -> Option<Slump> {
        Slump::coming(self.fate(), self.tick)
    }

    /// How much people buy now, of what they usually do.
    pub(super) fn sales(&self) -> f64 {
        self.slump().map_or(1.0, |it| 1.0 - it.depth)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::difficulty::Difficulty;

    #[test]
    fn firms_and_hotels_sell_less_in_a_slump() {
        let mut city = City::living().ok().unwrap();
        // It takes a while until shops have something to sell.
        while city.tick < 430 {
            city.step().unwrap();
        }
        while city.coming_slump().is_none() {
            city.tick += 1;
        }
        let slump = city.coming_slump().unwrap();
        assert_eq!(city.sales(), 1.0);
        city.tick = slump.start;
        assert_eq!(city.slump(), Some(slump));
        assert_eq!(city.sales(), 1.0 - slump.depth);
        // The same city on a map where nothing goes wrong.
        let mut calm = city.clone();
        calm.difficulty = Difficulty::Sandbox;
        assert_eq!(calm.sales(), 1.0);
        let wish = calm.interest().season * (1.0 - slump.depth);
        assert_eq!(city.interest().season, wish);
        let sold = [&mut city, &mut calm].map(|city| {
            let sold = |city: &City| city.economy.report(city.tick).retail_sales;
            let (before, input) = (sold(city), city.economy_input());
            for tick in slump.start..slump.end {
                city.run_economy(tick, &input);
                // Trucks wait for others at junctions.
                city.step_traffic(tick, &[], &HashSet::new());
            }
            sold(city) - before
        });
        assert!(0.0 < sold[0] && sold[0] < sold[1], "{sold:?}");
        city.tick = slump.end;
        assert_eq!(city.sales(), 1.0);
    }
}
