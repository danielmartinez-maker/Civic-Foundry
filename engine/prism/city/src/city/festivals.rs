//! Festivals in the parks of a city.

use super::City;
use crate::festivals::{Draw, TICKETS, days, draw, places, refund};
use crate::festivals::{FESTIVAL, Festival, FestivalRefusal, Festivals, PRICES, audience, cost};
use crate::parks::within;

impl City {
    pub fn festivals(&self) -> &Festivals {
        &self.festivals
    }

    /// Who would come to a festival in a park, by where they set off.
    pub(super) fn festival_goers(&self, park: usize, price: u32) -> Vec<(usize, f64)> {
        let Some(kind) = self.parks.at(park) else {
            return Vec::new();
        };
        self.event_goers(park, draw(price), places(kind))
    }

    /// Who would come to an event in a cell, by where they set off, as far as streets lead
    /// there.
    pub(super) fn event_goers(&self, cell: usize, draw: Draw, places: f64) -> Vec<(usize, f64)> {
        let is_joined = self.joined_to(cell);
        let residents = self.residents_by_cell().into_iter();
        let guests = self.hotels.list();
        let guests = guests.map(|(cell, it)| (cell, f64::from(it.guests())));
        audience(
            residents.filter(|it| is_joined(it.0)),
            guests.filter(|it| is_joined(it.0)),
            draw,
            places,
        )
    }

    /// Tells whether streets lead from other places to a cell.
    pub(super) fn joined_to(&self, cell: usize) -> impl Fn(usize) -> bool {
        let streets = self.streets();
        let near = within(streets, cell, usize::MAX);
        move |from| {
            let doors = streets.doors(from);
            doors.iter().any(|it| near.binary_search(it).is_ok())
        }
    }

    /// How many people would come today, if all of them find a way. `None` without a park.
    pub fn festival_forecast(&self, park: usize, price: u32) -> Option<f64> {
        self.parks.at(park)?;
        let goers = self.festival_goers(park, price);
        Some(goers.iter().map(|it| it.1).sum())
    }

    /// Pays for a festival in a park, or changes nothing. Returns what it cost.
    pub(super) fn do_plan_festival(
        &mut self,
        park: usize,
        tick: u64,
        price: u32,
    ) -> Result<f64, FestivalRefusal> {
        let kind = self.parks.at(park).ok_or(FestivalRefusal::NoPark)?;
        if self.festivals.planned().is_some() {
            return Err(FestivalRefusal::Planned);
        }
        if !days(self.tick).contains(&tick) || !PRICES.contains(&price) {
            return Err(FestivalRefusal::Terms);
        }
        let cost = cost(kind);
        let paid = self.treasury.try_debit(cost, FESTIVAL.to_owned());
        paid.map_err(|_| FestivalRefusal::InsufficientFunds)?;
        self.festivals.plan(Festival {
            cell: park,
            tick,
            price,
        });
        Ok(cost)
    }

    /// Calls off the festival that is planned. Returns what comes back.
    pub(super) fn do_call_off_festival(&mut self) -> Result<f64, FestivalRefusal> {
        let planned = self.festivals.planned();
        let kind = planned.and_then(|it| self.parks.at(it.cell));
        let refund = refund(kind.ok_or(FestivalRefusal::NotPlanned)?);
        self.festivals.call_off();
        self.treasury.credit(refund, FESTIVAL.to_owned());
        Ok(refund)
    }

    /// Holds the festival that is planned again each year, or no longer.
    pub(super) fn do_repeat_festival(&mut self, is_yearly: bool) -> Result<(), FestivalRefusal> {
        self.festivals.repeat(is_yearly)
    }

    /// Pays for the festival of this year when it is time to. There is none this year if the
    /// city cannot pay, or prepares another.
    pub(super) fn plan_yearly_festival(&mut self, tick: u64) {
        self.tick = tick;
        if let Some(Festival { cell, tick, price }) = self.festivals.next_yearly(tick) {
            let _ = self.do_plan_festival(cell, tick, price);
        }
    }

    /// Those who came pay for their tickets.
    pub(super) fn end_festival(&mut self, people: f64) {
        let past = self.festivals.end(people);
        let income = past.map_or(0.0, |it| it.income());
        if income > 0.0 {
            self.treasury.credit(income, TICKETS.to_owned());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use crate::parks::ParkKind;

    fn run_to(city: &mut City, tick: u64) {
        while city.tick < tick {
            city.step().unwrap();
        }
    }

    /// A living city with a playground, and its cell.
    fn city() -> (City, usize) {
        let mut city = City::living().ok().unwrap();
        let grid = city.world.terrain().grid;
        let cell = (0..grid.len()).find(|cell| {
            let (x, y) = (cell % grid.width, cell / grid.width);
            city.place_park(ParkKind::Playground, x as f64, y as f64)
                .is_ok()
        });
        (city, cell.unwrap())
    }

    #[test]
    fn a_yearly_festival_comes_back_while_the_city_can_pay() {
        let (mut city, cell) = city();
        assert_eq!(city.repeat_festival(true), Err(FestivalRefusal::NotPlanned));
        city.plan_festival(cell, 300, 5).unwrap();
        city.repeat_festival(true).unwrap();
        run_to(&mut city, 799);
        assert_eq!(city.festivals().last().unwrap().tick, 300);
        assert_eq!(city.festivals().planned(), None);
        let mut poor = city.clone();
        let cash = city.treasury.balance();
        run_to(&mut city, 800);
        let next = city.festivals().planned().unwrap();
        assert_eq!((next.cell, next.tick, next.price), (cell, 900, 5));
        assert_eq!(city.festivals().yearly().unwrap().tick, 1_500);
        assert!(city.treasury.balance() < cash);
        // Without money there is none this year, but there may be one the next.
        let all = poor.treasury.balance();
        poor.treasury.try_debit(all, "Test".to_owned()).unwrap();
        poor.plan_yearly_festival(800);
        assert_eq!(poor.festivals().planned(), None);
        assert_eq!(poor.festivals().yearly().unwrap().tick, 1_500);

        let save = serde_json::to_vec(&city.saved()).unwrap();
        let mut loaded = City::load(&save).ok().unwrap();
        assert_eq!(loaded.festivals(), city.festivals());
        for city in [&mut city, &mut loaded] {
            run_to(city, 901);
            assert_eq!(city.festivals().last().unwrap().tick, 900);
        }
        let saves = [&city, &loaded].map(|it| serde_json::to_vec(&it.saved()).unwrap());
        assert!(saves[0] == saves[1]);
        city.repeat_festival(false).unwrap();
        assert_eq!(city.festivals().yearly(), None);
    }

    #[test]
    fn a_festival_that_is_called_off_gives_half_of_the_money_back() {
        let (mut city, cell) = city();
        assert_eq!(city.call_off_festival(), Err(FestivalRefusal::NotPlanned));
        let cash = city.treasury.balance();
        city.plan_festival(cell, 300, 5).unwrap();
        city.repeat_festival(true).unwrap();
        assert_eq!(city.call_off_festival(), Ok(490.0));
        assert_eq!(city.treasury.balance(), cash - 490.0);
        assert_eq!(city.festivals().planned(), None);
        assert!(
            city.festivals().yearly().is_some(),
            "only this year's is off"
        );
        // None is left without its park.
        city.tear_down(cell).unwrap();
        assert_eq!(city.festivals(), &Festivals::default());
    }

    #[test]
    fn damaged_yearly_festivals_are_refused() {
        let (mut city, cell) = city();
        city.plan_festival(cell, 300, 5).unwrap();
        city.repeat_festival(true).unwrap();
        let good = serde_json::to_value(city.saved()).unwrap();
        let wrong = [
            ("tick", 901),
            ("tick", 100),
            ("tick", 5_000),
            ("price", 7),
            ("x", 0),
        ];
        for (field, value) in wrong {
            let mut bad = good.clone();
            bad["festivals"]["yearly"][field] = value.into();
            let refused = City::load(bad.to_string().as_bytes()).err();
            assert_eq!(refused, Some(CityError::Damaged("festivals")), "{field}");
        }
    }
}
