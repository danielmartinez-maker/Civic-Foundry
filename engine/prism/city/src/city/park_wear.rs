//! Parks wear down, and the city renews them.

use super::City;
use crate::breakdowns::CareRefusal;
use crate::parks::WornPark;

/// How much a round under deep water wears down a park, and how deep that is, in meters.
const FLOODED: f64 = 0.06;
const DEEPEST: f64 = 2.0;
/// The same for a round of the worst storm, which breaks trees everywhere.
const STORM: f64 = 0.04;

impl City {
    /// What water and wind do to the parks in a round of a flood or storm.
    pub(super) fn damage_parks(&mut self) {
        if self.parks.list().next().is_none() {
            return;
        }
        let flooded = self.flooded();
        let wind = self.storm().map_or(0.0, |it| it.strength * STORM);
        if flooded.is_empty() && wind == 0.0 {
            return;
        }
        let cells: Vec<_> = self.parks.list().map(|(cell, _)| cell).collect();
        for cell in cells {
            let depth = flooded.get(&cell).copied().unwrap_or(0.0);
            let water = f64::min(1.0, depth / DEEPEST) * FLOODED;
            self.parks.damage(cell, water + wind);
        }
    }

    /// What weather and visitors do to the parks in a month.
    pub(super) fn wear_parks(&mut self) {
        let access = self.park_access();
        let programs = self.park_programs().wear();
        self.parks.wear_down(access.list(), programs);
    }

    /// All parks that can be renewed, the most worn first.
    pub fn worn_parks(&self) -> Vec<WornPark> {
        let cells = self.parks.list().map(|(cell, _)| cell);
        let mut worn: Vec<_> = cells.filter_map(|it| self.parks.worn_at(it)).collect();
        worn.sort_by(|a, b| {
            let by_cell = || a.cell.cmp(&b.cell);
            a.condition.total_cmp(&b.condition).then_with(by_cell)
        });
        worn
    }

    /// Makes a park as good as new, if that costs what the player agreed to. Returns what it
    /// cost.
    pub(super) fn do_renew_park(&mut self, cell: usize, agreed: f64) -> Result<f64, CareRefusal> {
        self.parks.at(cell).ok_or(CareRefusal::Unavailable)?;
        let worn = self.parks.worn_at(cell).ok_or(CareRefusal::Unneeded)?;
        if worn.cost != agreed {
            return Err(CareRefusal::PriceChanged);
        }
        let reason = format!("Renewal of {}", worn.kind.definition().label);
        self.treasury
            .try_debit(worn.cost, reason)
            .map_err(|_| CareRefusal::InsufficientFunds)?;
        self.parks.renew(cell);
        Ok(worn.cost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parks::ParkKind;

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    /// A living city with three new parks.
    fn city() -> (City, Vec<usize>) {
        let mut city = City::living().ok().unwrap();
        let grid = city.world.terrain().grid;
        let places = (0..grid.width * grid.height).map(|it| (it % grid.width, it / grid.width));
        let built = places.filter(|&(x, y)| {
            city.place_park(ParkKind::PocketPark, x as f64, y as f64)
                .is_ok()
        });
        let cells: Vec<_> = built.take(3).map(|(x, y)| y * grid.width + x).collect();
        assert_eq!(cells.len(), 3);
        (city, cells)
    }

    fn wear(city: &mut City, months: usize) {
        for _ in 0..months {
            city.wear_parks();
        }
    }

    #[test]
    fn each_month_wears_parks_and_saves_go_on_in_the_same_way() {
        let (mut city, cells) = city();
        assert!(city.saved().city.parks.unwrap()[0].wear.is_none());
        for _ in 0..120 {
            city.step().unwrap();
        }
        assert!(city.parks().wear(cells[0]) >= 0.02);
        let mut again = City::load(&save(&city)).ok().unwrap();
        for _ in 0..120 {
            city.step().unwrap();
            again.step().unwrap();
        }
        assert!(save(&city) == save(&again));
    }

    #[test]
    fn a_park_is_renewed_for_the_price_that_was_agreed() {
        let (mut city, cells) = city();
        assert_eq!(city.renew_park(cells[0], 0.0), Err(CareRefusal::Unneeded));
        wear(&mut city, 40);
        let price = city.parks().worn_at(cells[0]).unwrap().cost;
        let before = save(&city);
        let free = (0..).find(|&it| city.parks().at(it).is_none()).unwrap();
        assert_eq!(city.renew_park(free, 0.0), Err(CareRefusal::Unavailable));
        let other = city.renew_park(cells[0], price - 1.0);
        assert_eq!(other, Err(CareRefusal::PriceChanged));
        assert!(before == save(&city));

        let cash = city.treasury.balance();
        assert_eq!(city.renew_park(cells[0], price), Ok(price));
        assert!((cash - city.treasury.balance() - price).abs() < 1e-6);
        assert_eq!(city.parks().wear(cells[0]), 0.0);
        assert!(city.parks().wear(cells[1]) > 0.0);

        let cash = city.treasury.balance();
        city.treasury.try_debit(cash, "Test".into()).unwrap();
        let price = city.parks().worn_at(cells[1]).unwrap().cost;
        let result = city.renew_park(cells[1], price);
        assert_eq!(result, Err(CareRefusal::InsufficientFunds));
    }

    #[test]
    fn only_parks_under_water_suffer_in_a_flood() {
        let mut city = super::super::floods::tests::before_flood();
        let width = city.world.terrain().grid.width;
        let risks = city.flood_risks();
        let all = 0..city.world.terrain().grid.len();
        let mut place = |is_low: bool| {
            let mut cells = all.clone().filter(|it| risks.contains_key(it) == is_low);
            let cell = cells.find(|&it| {
                let (x, y) = ((it % width) as f64, (it / width) as f64);
                city.place_park(ParkKind::PocketPark, x, y).is_ok()
            });
            cell.unwrap()
        };
        let (low, high) = (place(true), place(false));
        while !city.flooded().contains_key(&low) {
            city.tick += 1;
            assert!(city.tick < 200_000, "it stays dry");
        }
        city.damage_parks();
        assert!(city.parks().wear(low) > 0.0);
        assert_eq!(city.parks().wear(high), 0.0);
    }

    #[test]
    fn storms_wear_all_parks_and_calm_days_none() {
        let (mut city, cells) = city();
        city.damage_parks();
        assert!(cells.iter().all(|&it| city.parks().wear(it) == 0.0));
        while city.storm().is_none() {
            city.tick += 1;
            assert!(city.tick < 100_000, "no storm");
        }
        let strength = city.storm().unwrap().strength;
        city.damage_parks();
        for cell in cells {
            assert!(city.parks().wear(cell) >= strength * STORM);
        }
    }

    #[test]
    fn the_budget_for_renewals_takes_parks_too() {
        let (mut city, _) = city();
        wear(&mut city, 60);
        let costs: f64 = city.worn_parks().iter().map(|it| it.cost).sum();
        assert_eq!(city.worn_parks().len(), 3);
        let services: f64 = city.worn_services().iter().map(|it| it.cost).sum();
        city.set_renewal_budget(50_000).unwrap();
        assert!(costs + services <= 50_000.0);
        let cash = city.treasury.balance();
        city.spend_renewal_budget(1.0);
        assert!(city.worn_parks().is_empty());
        assert_eq!(city.renewal_budget().spent(), costs + services);
        assert!((cash - city.treasury.balance() - costs - services).abs() < 1e-6);
        assert_eq!(city.treasury.audit().mistakes(), 0);
    }
}
