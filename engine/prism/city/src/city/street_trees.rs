//! Trees along the streets of a city, and how much cooler they make it.

use super::features::InCity;
use super::{City, CityError};
use crate::street_trees::{SHADE, StreetTrees};

impl InCity for StreetTrees {
    const REFUSED: CityError = CityError::Damaged("street trees");

    fn read(&self, city: &City) -> f64 {
        city.streets_for_trees()
    }
}

impl City {
    pub fn street_trees(&self) -> &StreetTrees {
        &self.features.street_trees
    }

    /// Plants trees along all streets and cares for them from now on, or no longer.
    pub(super) fn do_plant_street_trees(&mut self, are_planted: bool) {
        self.features.street_trees.plant(are_planted);
    }

    /// Whether a street with room for trees is there. Bridges have none.
    pub(super) fn has_room_for_trees(&self, cell: usize) -> bool {
        self.roads.cells()[cell].is_some() && !self.is_bridge(cell)
    }

    /// How many cells have such a street.
    fn streets_for_trees(&self) -> f64 {
        let cells = 0..self.roads.cells().len();
        cells.filter(|&it| self.has_room_for_trees(it)).count() as f64
    }

    /// What trees cost this month, if the city cares for them.
    pub fn street_trees_cost(&self) -> f64 {
        self.features.street_trees.cost(self.streets_for_trees())
    }

    /// How many degrees cooler it is in a cell if trees along streets are that far.
    fn shade(&self, cell: usize, grown: f64) -> f64 {
        if grown == 0.0 {
            return 0.0;
        }
        let grid = &self.world.terrain().grid;
        let (x, y) = (cell % grid.width, cell / grid.width);
        let (mut cells, mut streets) = (0.0, 0.0);
        for row in y.saturating_sub(1)..=(y + 1).min(grid.height - 1) {
            for column in x.saturating_sub(1)..=(x + 1).min(grid.width - 1) {
                cells += 1.0;
                if self.has_room_for_trees(row * grid.width + column) {
                    streets += 1.0;
                }
            }
        }
        SHADE * grown * streets / cells
    }

    /// The same with the trees of now.
    pub(super) fn shade_of_now(&self, cell: usize) -> f64 {
        self.shade(cell, self.features.street_trees.grown())
    }

    /// How many degrees cooler it is at the mean home if trees are that far.
    pub fn shade_at_home(&self, grown: f64) -> f64 {
        let people = self.residents_by_cell();
        let all = people.iter().fold(0.0, |sum, it| sum + it.1);
        if all <= 0.0 {
            return 0.0;
        }
        let cooler = people.iter();
        cooler.fold(0.0, |sum, it| sum + it.1 * self.shade(it.0, grown)) / all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    #[test]
    fn trees_clean_the_air_and_give_shade() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 150);
        let (home, _) = city.residents_by_cell()[0];
        let air = |city: &City| city.air_with_trees(city.street_trees().grown());
        let heat = |city: &City| city.heat(home).local.air_temperature;
        let (dirty, hot) = (air(&city), heat(&city));
        assert_eq!(city.pass_month_of::<StreetTrees>(), 0.0);
        city.plant_street_trees(true);
        let price = city.street_trees_cost();
        assert!(price > 0.0);
        assert_eq!(city.pass_month_of::<StreetTrees>(), price);
        for _ in 0..50 {
            city.pass_month_of::<StreetTrees>();
        }
        assert!(air(&city) < dirty);
        assert!((city.air_with_trees(0.0) - dirty).abs() < 1e-12);
        let cooler = hot - heat(&city);
        assert!(cooler > 0.1 && cooler <= SHADE, "{cooler}");
        let mean = city.shade_at_home(1.0);
        assert!(mean > 0.1 && mean <= SHADE, "{mean}");
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"streetTrees\""));
        city.plant_street_trees(true);
        pass(&mut city, 130);
        assert!(city.street_trees().grown() > 0.0);
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.street_trees(), city.street_trees());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["streetTrees"]["grown"] = serde_json::json!(2);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("street trees")));
    }
}
