//! The heating plants of a city, and buildings that are cold.

use super::{City, PlaceRefusal};
use crate::heating::{CONSTRUCTION_COST, HeatPass, Heating, LABEL};
use crate::utilities::Consumer;

impl City {
    pub fn heating(&self) -> &Heating {
        &self.heating
    }

    /// What plants did when power was last shared out. Nothing after a load.
    pub fn heat_pass(&self) -> &HeatPass {
        &self.heat_pass
    }

    /// Builds a plant at these coordinates and pays for it.
    pub(super) fn do_place_heat_plant(&mut self, x: f64, y: f64) -> Result<(), PlaceRefusal> {
        let cell = self.free_cell(x, y)?;
        self.treasury
            .try_debit(CONSTRUCTION_COST, format!("Build {LABEL}"))
            .map_err(|_| PlaceRefusal::InsufficientFunds)?;
        self.heating.build(cell);
        Ok(())
    }

    /// The heat that a building needs now, in units of power for heaters.
    pub fn heat_needed(&self, cell: usize) -> f64 {
        let consumers = self.consumers();
        let building = consumers.iter().find(|it| it.cell == cell);
        building.map_or(0.0, |it| it.heat_demand)
    }

    /// Sends heat, and has all others heat with electricity.
    pub(super) fn send_heat(&mut self, consumers: &[Consumer]) -> Vec<Consumer> {
        let streets = (&*self.roads, &*self.road_groups);
        let paid = self.services.payment_ratio();
        self.heat_pass = self.heating.send(streets, consumers, paid);
        let heated = consumers.iter().map(|it| {
            let share = self.heat_pass.shares.get(&it.cell).copied();
            Consumer {
                power_demand: it.power_demand + it.heat_demand * (1.0 - share.unwrap_or(0.0)),
                ..*it
            }
        });
        heated.collect()
    }

    /// Finds out who is cold, once power is shared out.
    pub(super) fn feel_cold(&mut self, consumers: &[Consumer]) {
        let supplied = &self.supply.buildings;
        let power = |cell: usize| supplied.get(&cell).map_or(0.0, |it| it.power);
        // Services have a rating of their own.
        let buildings: Vec<_> = consumers
            .iter()
            .filter(|it| supplied.contains_key(&it.cell))
            .copied()
            .collect();
        self.heating.feel(&buildings, &self.heat_pass, power);
    }

    /// What all plants cost in a month as they do now.
    pub fn heating_cost(&self) -> f64 {
        self.heating.operating_cost(self.heat_pass.sent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::Cleared;
    use crate::utilities::UtilityKind;

    fn again(city: &City) -> City {
        let save = serde_json::to_vec(&city.saved()).unwrap();
        City::load(&save).unwrap()
    }

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    /// The living city in its first winter, with a plant beside a street if one is wanted.
    fn town(has_plant: bool) -> City {
        let mut city = City::living().ok().unwrap();
        city.treasury.credit(100_000.0, "Test".into());
        if has_plant {
            let width = city.world.terrain().grid.width;
            let cells = 0..city.world.terrain().grid.len();
            let place = |cell: usize| ((cell % width) as f64, (cell / width) as f64);
            let is_built = |cell: usize| {
                let (x, y) = place(cell);
                city.place_heat_plant(x, y).is_ok()
            };
            assert!(cells.into_iter().any(is_built));
        }
        city
    }

    #[test]
    fn heating_plants_take_load_off_power_stations_in_winter() {
        let (mut with, mut without) = (town(true), town(false));
        for city in [&mut with, &mut without] {
            pass(city, 10);
        }
        assert!(without.heat_pass().demand > 0.0);
        assert_eq!(without.heat_pass().served, 0.0);
        let heat = with.heat_pass().served;
        assert!(heat > 0.0);
        let saved = without.supply().power.demand - with.supply().power.demand;
        assert!((saved - heat).abs() < 1.0, "{saved} for {heat}");
        assert!(with.heating_cost() > crate::heating::OPERATING_COST);
        // Nobody heats in summer.
        pass(&mut with, 250);
        assert_eq!(with.heat_pass().demand, 0.0);
        assert_eq!(with.heating_cost(), crate::heating::OPERATING_COST);
    }

    #[test]
    fn people_are_cold_in_a_blackout_in_winter() {
        let mut city = town(false);
        for station in city.utilities.of_kind_mut(UtilityKind::Power) {
            station.health.repaired_tick = Some(100_000);
        }
        pass(&mut city, 10);
        let homes = city.buildings().on_lots().keys().copied();
        let cold: Vec<_> = homes
            .filter(|&cell| city.heating().cold(cell) > 0.0)
            .collect();
        assert!(!cold.is_empty());
        let air = city.air();
        assert!(city.harm_at(cold[0], &air) > air.harm(cold[0]));
        // No save has a repair in the future.
        for station in city.utilities.of_kind_mut(UtilityKind::Power) {
            station.health.repaired_tick = None;
        }
        assert_eq!(again(&city).heating(), city.heating());
    }

    #[test]
    fn plants_are_saved_and_cleared() {
        let mut city = town(true);
        let plant = city.heating().plants().next().unwrap();
        let loaded = again(&city);
        assert_eq!(loaded.heating(), city.heating());
        let mut twice = city.saved();
        let heating = twice.city.heating.as_mut().unwrap();
        heating.plants.push(heating.plants[0]);
        assert!(City::load(&serde_json::to_vec(&twice).unwrap()).is_err());
        assert!(matches!(city.clear(plant), Ok(Cleared::HeatPlant)));
        assert!(!city.heating().is_at(plant));
    }
}
