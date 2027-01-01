//! Batteries that players add to wind parks and solar parks.

use super::City;
use crate::batteries::{BatteryRefusal, PRICE, SIZE, after};
use crate::utilities::UtilityKind;

/// What all batteries of a city do.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Storage {
    pub batteries: usize,
    /// In units of power for a round.
    pub stored: f64,
    pub size: f64,
    /// What they gave in the last round.
    pub given: f64,
    /// What wind and sun gave in the last round and nobody needed or stored.
    pub wasted: f64,
}

impl City {
    /// What the battery in a cell has stored. `None` without one.
    pub fn battery_at(&self, cell: usize) -> Option<f64> {
        let mut stations = self.utilities.of_kind(UtilityKind::Power).into_iter();
        stations.find(|it| it.cell == cell)?.battery
    }

    /// Adds an empty battery to a wind park or solar park.
    pub(super) fn do_add_battery(&mut self, cell: usize) -> Result<(), BatteryRefusal> {
        let stations = self.utilities.of_kind_mut(UtilityKind::Power);
        let mut parks = stations.into_iter().filter(|it| it.source.is_clean());
        let park = parks.find(|it| it.cell == cell);
        let park = park.ok_or(BatteryRefusal::NoPark)?;
        if park.battery.is_some() {
            return Err(BatteryRefusal::Same);
        }
        if park.health.is_broken() {
            return Err(BatteryRefusal::Broken);
        }
        self.treasury
            .try_debit(PRICE, "Build battery".to_owned())
            .map_err(|_| BatteryRefusal::InsufficientFunds)?;
        park.battery = Some(0.0);
        Ok(())
    }

    pub fn storage(&self) -> Storage {
        let stations = self.utilities.of_kind(UtilityKind::Power).into_iter();
        let stored: Vec<_> = stations.filter_map(|it| it.battery).collect();
        let last = self.last_stations().iter();
        let (given, surplus, charged) = last.fold((0.0, 0.0, 0.0), |sums, it| {
            (sums.0 + it.drawn, sums.1 + it.surplus, sums.2 + it.charged)
        });
        Storage {
            batteries: stored.len(),
            stored: stored.iter().fold(0.0, |sum, it| sum + it),
            size: SIZE * stored.len() as f64,
            given,
            wasted: f64::max(0.0, surplus - charged),
        }
    }

    /// Fills and empties batteries after power flowed.
    pub(super) fn use_batteries(&mut self) {
        let last = self.last_stations().iter();
        let last = last.filter(|it| it.drawn > 0.0 || it.charged > 0.0);
        let flows: Vec<_> = last
            .map(|it| (it.facility_id.clone(), it.drawn, it.charged))
            .collect();
        for (id, drawn, charged) in flows {
            let mut stations = self.utilities.of_kind_mut(UtilityKind::Power).into_iter();
            let battery = stations.find(|it| it.id == id);
            if let Some(stored) = battery.and_then(|it| it.battery.as_mut()) {
                *stored = after(*stored, drawn, charged);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::breakdowns::Health;
    use crate::city::CityError;
    use crate::renewables::Source;

    fn run(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn stations(city: &City) -> Vec<usize> {
        let stations = city.utilities.of_kind(UtilityKind::Power).into_iter();
        stations.map(|it| it.cell).collect()
    }

    /// Six wind parks and solar parks, which give enough on most days.
    fn green(has_batteries: bool) -> City {
        let mut city = City::living().ok().unwrap();
        city.treasury.credit(1e6, "Test".to_owned());
        let width = city.world.terrain().grid.width;
        for cell in 0..city.world.terrain().grid.len() {
            if stations(&city).len() == 6 {
                break;
            }
            let (x, y) = ((cell % width) as f64, (cell / width) as f64);
            let _ = city.place_utility(UtilityKind::Power, x, y);
        }
        let cells = stations(&city);
        assert_eq!(cells.len(), 6);
        for (at, &cell) in cells.iter().enumerate() {
            let source = [Source::Wind, Source::Sun][at % 2];
            city.change_source(cell, source).unwrap();
            if has_batteries {
                city.add_battery(cell).unwrap();
            }
        }
        city
    }

    #[test]
    fn only_parks_get_one_battery_for_money() {
        let mut city = City::living().ok().unwrap();
        let cell = stations(&city)[0];
        assert_eq!(city.add_battery(cell), Err(BatteryRefusal::NoPark));
        assert_eq!(city.add_battery(0), Err(BatteryRefusal::NoPark));
        city.change_source(cell, Source::Wind).unwrap();
        let (money, costs) = (city.treasury.balance(), city.utilities.operating_cost());
        city.add_battery(cell).unwrap();
        assert_eq!(money - city.treasury.balance(), PRICE);
        assert_eq!(city.utilities.operating_cost() - costs, 40.0);
        assert_eq!(city.battery_at(cell), Some(0.0));
        assert_eq!(city.add_battery(cell), Err(BatteryRefusal::Same));
        city.change_source(cell, Source::Sun).unwrap();
        assert_eq!(city.battery_at(cell), Some(0.0), "it stays with the park");
        city.change_source(cell, Source::Gas).unwrap();
        assert_eq!(city.battery_at(cell), None);

        city.change_source(cell, Source::Wind).unwrap();
        let broken = Health {
            condition: 40.0,
            repaired_tick: Some(1_000),
        };
        city.utilities.breakable_at(cell).unwrap().health = broken;
        assert_eq!(city.add_battery(cell), Err(BatteryRefusal::Broken));
        city.utilities.breakable_at(cell).unwrap().health = Health::default();
        let rest = city.treasury.balance() - 100.0;
        city.treasury.try_debit(rest, "Test".to_owned()).unwrap();
        assert_eq!(
            city.add_battery(cell),
            Err(BatteryRefusal::InsufficientFunds)
        );
        assert_eq!(city.battery_at(cell), None);
    }

    #[test]
    fn batteries_take_in_what_nobody_needs_and_help_when_it_is_calm() {
        let (mut with, mut without) = (green(true), green(false));
        let (mut clean, mut most, mut has_given) = ([0.0, 0.0], 0.0, false);
        let mut short = [0, 0];
        for _ in 0..240 {
            let before = with.storage().stored;
            run(&mut with, 10);
            run(&mut without, 10);
            let now = with.storage();
            let charged: f64 = with.last_stations().iter().map(|it| it.charged).sum();
            assert!(now.given == 0.0 || charged == 0.0, "not both at once");
            let expected = before - now.given + charged * crate::batteries::KEPT;
            assert!((now.stored - expected).abs() < 1e-6, "{before} {now:?}");
            assert!((0.0..=now.size).contains(&now.stored));
            has_given |= now.given > 0.0;
            most = f64::max(most, now.stored);
            clean[0] += with.own_clean_power();
            clean[1] += without.own_clean_power();
            for (count, city) in short.iter_mut().zip([&with, &without]) {
                *count += usize::from(city.supply.power.service_ratio < 0.999);
            }
        }
        assert!(has_given && most > 0.0, "{most}");
        assert!(clean[0] > 1.01 * clean[1], "{clean:?}");
        assert!(10 * short[0] < 9 * short[1], "{short:?}");
        assert_eq!(without.storage().batteries, 0);
    }

    #[test]
    fn the_region_pays_for_what_nobody_needs() {
        let mut city = green(false);
        let mut other = city.clone();
        city.sell_power(true);
        let mut left = 0.0;
        loop {
            city.step().unwrap();
            other.step().unwrap();
            let ends = city.tick.is_multiple_of(50);
            if city.tick.is_multiple_of(10) && !ends {
                left += city.storage().wasted;
                assert!((city.carbon().power_owed() - left * 0.5).abs() < 1e-6);
            } else if ends {
                // Meters are read at the end of the month, before its last round.
                let paid = city.last_settlement().power_revenue;
                let owed = city.carbon().power_owed();
                if left > 0.0 {
                    assert!(paid > 0.0);
                    let more = city.treasury.balance() - other.treasury.balance();
                    assert!((more - paid).abs() < 1e-6, "{more} {paid}");
                    break;
                }
                left = owed / 0.5;
            }
            assert!(city.tick < 5_000, "never any power left");
        }
        assert_eq!(other.last_settlement().power_revenue, 0.0);
        assert!(
            other
                .saved()
                .city
                .carbon
                .is_none_or(|it| !it.sells_power && it.sold == 0.0)
        );
        let save = serde_json::to_vec(&city.saved()).unwrap();
        let mut loaded = City::load(&save).ok().unwrap();
        for city in [&mut city, &mut loaded] {
            for _ in 0..70 {
                city.step().unwrap();
            }
        }
        let [here, there] = [&city, &loaded].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert!(here == there);
    }

    /// The sun does not shine on every park, but wind can fill the battery of any.
    #[test]
    fn empty_batteries_fill_from_other_parks() {
        let mut city = green(true);
        let mut has_filled = false;
        for _ in 0..240 {
            run(&mut city, 10);
            let last = city.last_stations().iter();
            has_filled |= last.clone().any(|it| it.charged > it.surplus + 1.0);
            let sums = last.fold((0.0, 0.0), |sums, it| {
                (sums.0 + it.charged, sums.1 + it.surplus)
            });
            assert!(sums.0 <= sums.1 + 1e-6, "{sums:?}");
        }
        assert!(has_filled);
    }

    #[test]
    fn a_loaded_city_goes_on_with_its_batteries() {
        let mut city = green(true);
        while city.storage().stored < 500.0 {
            run(&mut city, 5);
        }
        let text = serde_json::to_vec(&city.saved()).unwrap();
        let mut other = City::load(&text).ok().unwrap();
        run(&mut city, 200);
        run(&mut other, 200);
        let saves = [city, other].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert_eq!(saves[0], saves[1]);
    }

    #[test]
    fn saves_with_impossible_batteries_are_refused() {
        let city = green(true);
        let save = serde_json::to_value(city.saved()).unwrap();
        let plain = serde_json::to_string(&green(false).saved()).unwrap();
        assert!(!plain.contains("\"battery\""));
        let load = |change: &dyn Fn(&mut serde_json::Value)| {
            let mut save = save.clone();
            let all = save["utilities"]["facilities"].as_array_mut().unwrap();
            all.iter_mut().for_each(change);
            City::load(save.to_string().as_bytes()).err()
        };
        assert_eq!(load(&|_| ()), None);
        let set = |it: &mut serde_json::Value, value: f64| {
            if it.get("battery").is_some() {
                it["battery"] = value.into();
            }
        };
        assert_eq!(load(&|it| set(it, 1_500.0)), None);
        assert_eq!(
            load(&|it| set(it, 1_501.0)),
            Some(CityError::Damaged("utilities"))
        );
        assert_eq!(
            load(&|it| set(it, -1.0)),
            Some(CityError::Damaged("utilities"))
        );
        let on_gas = |it: &mut serde_json::Value| {
            it.as_object_mut().unwrap().remove("source");
        };
        assert_eq!(load(&on_gas), Some(CityError::Damaged("utilities")));
    }
}
