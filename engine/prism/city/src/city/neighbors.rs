//! A city compared with the towns around it.

use super::City;
use crate::neighbors::Neighbors;

impl City {
    /// What towns in the region take in taxes now.
    pub fn neighbors(&self) -> Neighbors {
        Neighbors::at(self.world.climate().seed, self.tick)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityInput;

    #[test]
    fn demand_follows_what_towns_take() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..100 {
            city.step().unwrap();
        }
        // The same month in later years, when towns take more or less of firms.
        let input = CityInput {
            person_accessibility: 0.8,
            transit_cost: 0.0,
            transit_fares: 0.0,
        };
        let month = |is_wanted: fn(Neighbors) -> bool| {
            let mut city = city.clone();
            while !is_wanted(city.neighbors()) {
                city.tick += 1200;
            }
            city.run_city_round(city.tick, &input);
            (city.conditions.demand, city.conditions.revenue)
        };
        let (cheap, revenue) = month(|it| it.firms > 0.12);
        let (dear, same) = month(|it| it.firms < 0.08);
        assert!(dear.industrial < cheap.industrial);
        assert!(dear.commercial < cheap.commercial);
        assert_eq!(revenue, same);
    }
}
