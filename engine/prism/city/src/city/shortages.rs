//! What goods from the region cost firms of a city.

use super::City;
use crate::shortages::{Shortage, Surcharges};

impl City {
    /// The shortage that lasts now.
    pub fn shortage(&self) -> Option<Shortage> {
        Shortage::at(self.fate(), self.tick)
    }

    /// The one that people know will come.
    pub fn coming_shortage(&self) -> Option<Shortage> {
        Shortage::coming(self.fate(), self.tick)
    }

    pub(super) fn surcharges(&self) -> Surcharges {
        self.shortage()
            .map_or(Surcharges::default(), |it| it.surcharges(self.tick))
    }
}

#[cfg(test)]
mod tests {
    use prism_domain::economy::Commodity;

    use super::*;
    use crate::difficulty::Difficulty;

    #[test]
    fn goods_from_the_region_cost_more_in_a_shortage() {
        let mut city = City::living().ok().unwrap();
        // It takes a while until trucks bring goods.
        while city.tick < 430 {
            city.step().unwrap();
        }
        let is_for_factories = |it: Shortage| it.commodity == Commodity::IndustrialInputs;
        while !city.coming_shortage().is_some_and(is_for_factories) {
            city.tick += 1;
        }
        let shortage = city.coming_shortage().unwrap();
        assert_eq!(city.surcharges(), Surcharges::default());
        city.tick = shortage.start;
        assert_eq!(city.shortage(), Some(shortage));
        assert!(city.surcharges().contains(&shortage.surcharge));
        // The same city on a map where nothing goes wrong.
        let mut calm = city.clone();
        calm.difficulty = Difficulty::Sandbox;
        assert_eq!(calm.surcharges(), Surcharges::default());
        let prices = [&mut city, &mut calm].map(|city| {
            let before = city.economy.report(city.tick);
            let input = city.economy_input();
            for tick in shortage.start..shortage.recovery {
                city.tick = tick;
                city.run_economy(tick, &input);
            }
            let after = city.economy.report(city.tick);
            (
                after.cumulative_imports - before.cumulative_imports,
                after.cumulative_import_value - before.cumulative_import_value,
            )
        });
        let [(units, dear), (usual_units, usual)] = prices;
        assert!(units > 0.0 && usual_units > 0.0, "{prices:?}");
        let (price, usual_price) = (dear / units, usual / usual_units);
        let most = usual_price * (1.0 + shortage.surcharge);
        assert!(usual_price < price && price <= most + 1e-9, "{prices:?}");
        city.tick = shortage.end;
        assert_eq!(city.surcharges(), Surcharges::default());
    }
}
