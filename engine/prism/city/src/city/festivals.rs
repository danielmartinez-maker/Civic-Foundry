//! Festivals in the parks of a city.

use super::City;
use crate::festivals::{Draw, TICKETS, days, draw, places};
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

    /// Those who came pay for their tickets.
    pub(super) fn end_festival(&mut self, people: f64) {
        let past = self.festivals.end(people);
        let income = past.map_or(0.0, |it| it.income());
        if income > 0.0 {
            self.treasury.credit(income, TICKETS.to_owned());
        }
    }
}
