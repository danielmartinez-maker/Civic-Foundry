//! Parks wear down, and the city renews them.

use super::City;
use crate::breakdowns::CareRefusal;
use crate::parks::WornPark;

impl City {
    /// What weather and visitors do to the parks in a month.
    pub(super) fn wear_parks(&mut self) {
        let access = self.park_access();
        self.parks.wear_down(access.list());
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
