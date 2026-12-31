//! Stations that players rebuild for wind, sun or gas.

use super::City;
use crate::breakdowns::Health;
use crate::renewables::{Skies, Source, SourceRefusal};
use crate::utilities::UtilityKind;

impl City {
    /// The weather for wind parks and solar parks.
    pub fn skies(&self) -> Skies {
        Skies::at(self.world.climate().seed, self.tick)
    }

    /// What the power station in a cell runs on. `None` for anything else.
    pub fn source_at(&self, cell: usize) -> Option<Source> {
        let mut stations = self.utilities.of_kind(UtilityKind::Power).into_iter();
        stations.find(|it| it.cell == cell).map(|it| it.source)
    }

    /// Rebuilds a station, which is as good as new then.
    pub(super) fn do_change_source(
        &mut self,
        cell: usize,
        source: Source,
    ) -> Result<(), SourceRefusal> {
        let stations = self.utilities.of_kind_mut(UtilityKind::Power);
        let station = stations.into_iter().find(|it| it.cell == cell);
        let station = station.ok_or(SourceRefusal::NoStation)?;
        if station.source == source {
            return Err(SourceRefusal::Same);
        }
        if station.health.is_broken() {
            return Err(SourceRefusal::Broken);
        }
        self.treasury
            .try_debit(source.price(), "Rebuild power station".to_owned())
            .map_err(|_| SourceRefusal::InsufficientFunds)?;
        station.source = source;
        // A battery stays with a park, but gas stations have none.
        station.battery = station.battery.filter(|_| source.is_clean());
        station.health = Health::default();
        Ok(())
    }

    /// How much of the power that was used came from wind and sun in the last pass.
    pub fn own_clean_power(&self) -> f64 {
        let mut clean = self.utilities.of_kind(UtilityKind::Power);
        clean.retain(|it| it.source.is_clean());
        let stations = self.last_stations().iter();
        let used = stations.filter(|row| clean.iter().any(|it| it.id == row.facility_id));
        let used = used.fold(0.0, |sum, row| sum + row.capacity * row.load);
        f64::min(used, self.supply.power.served)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn station(city: &City) -> usize {
        city.utilities.of_kind(UtilityKind::Power)[0].cell
    }

    fn run(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    /// With all stations on wind and sun.
    fn green() -> City {
        let mut city = City::living().ok().unwrap();
        city.treasury.credit(1e6, "Test".to_owned());
        let cells: Vec<_> = city.utilities.of_kind(UtilityKind::Power);
        let cells: Vec<_> = cells.into_iter().map(|it| it.cell).collect();
        for (at, cell) in cells.into_iter().enumerate() {
            let source = [Source::Wind, Source::Sun][at % 2];
            city.change_source(cell, source).unwrap();
        }
        city
    }

    #[test]
    fn a_station_is_rebuilt_once_and_for_money() {
        let mut city = City::living().ok().unwrap();
        let cell = station(&city);
        assert_eq!(city.source_at(cell), Some(Source::Gas));
        assert_eq!(
            city.change_source(cell, Source::Gas),
            Err(SourceRefusal::Same)
        );
        let before = city.treasury.balance();
        city.change_source(cell, Source::Wind).unwrap();
        assert_eq!(before - city.treasury.balance(), 14_000.0);
        assert_eq!(city.source_at(cell), Some(Source::Wind));
        city.change_source(cell, Source::Gas).unwrap();
        assert_eq!(before - city.treasury.balance(), 22_000.0);
        assert_eq!(city.source_at(0), None);
        assert_eq!(
            city.change_source(0, Source::Wind),
            Err(SourceRefusal::NoStation)
        );
        while city.treasury.balance() >= 14_000.0 {
            city.treasury
                .try_debit(10_000.0, "Test".to_owned())
                .unwrap();
        }
        let poor = city.treasury.balance();
        let refused = city.change_source(cell, Source::Wind);
        assert_eq!(refused, Err(SourceRefusal::InsufficientFunds));
        assert_eq!(city.treasury.balance(), poor);
        assert_eq!(city.source_at(cell), Some(Source::Gas));
    }

    #[test]
    fn a_broken_station_has_to_be_repaired_first() {
        let mut city = City::living().ok().unwrap();
        let cell = station(&city);
        city.utilities.breakable_at(cell).unwrap().health = Health {
            condition: 40.0,
            repaired_tick: Some(1_000),
        };
        assert_eq!(
            city.change_source(cell, Source::Sun),
            Err(SourceRefusal::Broken)
        );
    }

    #[test]
    fn a_station_gives_what_the_weather_lets_it() {
        let mut city = green();
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..60 {
            run(&mut city, 10);
            let skies = city.skies();
            for station in city.last_stations() {
                let mut all = city.utilities.list().iter();
                let source = all.find(|it| it.id == station.facility_id).unwrap().source;
                if station.capacity > 0.0 {
                    // Power flows before the tick is counted.
                    let before = Skies::at(city.world.climate().seed, city.tick - 1);
                    let given = [skies.output(source), before.output(source)];
                    assert!(given.contains(&station.capacity), "{station:?} {given:?}");
                    seen.insert(station.capacity as u64);
                }
            }
        }
        assert!(seen.len() > 5, "{seen:?}");
    }

    #[test]
    fn wind_and_sun_go_first_and_emit_nothing() {
        let mut dirty = City::living().ok().unwrap();
        run(&mut dirty, 50);
        assert_eq!(dirty.own_clean_power(), 0.0);
        let mut city = green();
        run(&mut city, 50);
        let served = city.supply.power.served;
        assert!(served > 0.0);
        assert!((city.own_clean_power() - served).abs() < 1e-9);
        assert!(city.carbon.last_month().unwrap().power < 1e-9);
        assert!(city.utilities.operating_cost() < dirty.utilities.operating_cost());

        // Some of both.
        let mut mixed = City::living().ok().unwrap();
        mixed.treasury.credit(1e6, "Test".to_owned());
        let cell = station(&mixed);
        mixed.change_source(cell, Source::Wind).unwrap();
        run(&mut mixed, 50);
        let own = mixed.own_clean_power();
        assert!(own > 0.0);
        // How much gets lost on the way changed since the end of the month.
        mixed.settle_carbon();
        let emitted = mixed.carbon.last_month().unwrap().power;
        let rest = mixed.supply.power.served - own;
        assert!((emitted - 0.5 * rest).abs() < 1e-9, "{emitted} {rest}");
        // Clean power that the city buys is for the rest.
        mixed.set_clean_power(1.0).unwrap();
        let before = mixed.settle_carbon();
        assert!((before.clean_power - 5.0 * rest).abs() < 1e-9);
    }

    #[test]
    fn a_loaded_city_goes_on_with_its_parks() {
        let mut city = green();
        run(&mut city, 45);
        let text = serde_json::to_vec(&city.saved()).unwrap();
        let mut other = City::load(&text).ok().unwrap();
        assert_eq!(other.source_at(station(&city)), Some(Source::Wind));
        run(&mut city, 120);
        run(&mut other, 120);
        let saves = [city, other].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert_eq!(saves[0], saves[1]);
    }

    #[test]
    fn saves_that_make_no_sense_are_refused() {
        let city = City::living().ok().unwrap();
        let save = serde_json::to_value(city.saved()).unwrap();
        let text = save.to_string();
        assert!(!text.contains("\"source\""), "gas is not written down");
        let saves = [
            ("power", "wind", true),
            ("water", "wind", false),
            ("power", "gas", false),
            ("power", "coal", false),
        ];
        for (kind, source, is_possible) in saves {
            let mut save = save.clone();
            let facilities = save["utilities"]["facilities"].as_array_mut().unwrap();
            let mut plants = facilities.iter_mut();
            let plant = plants.find(|it| it["type"] == kind).unwrap();
            plant["source"] = source.into();
            let loaded = City::load(save.to_string().as_bytes());
            assert_eq!(loaded.is_ok(), is_possible, "{kind} {source}");
        }
    }
}
