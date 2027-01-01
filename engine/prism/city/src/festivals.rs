//! Festivals that the mayor holds in parks. Residents and guests of hotels come, and buy
//! tickets. One that is near brings more visitors to the city.

use crate::Invalid;
use prism_domain::festivals::{SavedFestival, SavedFestivals, SavedPastFestival};
use prism_domain::js_math::round;
use prism_world::js_math::clamp01;
use prism_world::world::World;

use crate::parks::{PARKS, ParkKind, Parks};
use crate::travel::TICKS_PER_ROUND;

/// The reason for paying for a festival.
pub const FESTIVAL: &str = "Festival";
/// The reason for what visitors pay.
pub const TICKETS: &str = "Festival tickets";
/// Dollars for a ticket.
pub const PRICES: [u32; 4] = [0, 5, 10, 20];

/// Nobody pays this much.
const TOO_MUCH: f64 = 25.0;
/// The share of residents who come if it is free and they can get there.
const RESIDENTS: f64 = 0.4;
/// Guests of hotels have more time.
const GUESTS: f64 = 0.8;
const BASE_COST: f64 = 500.0;
const COST_PER_PLACE: f64 = 2.0;
/// It takes this long at least to prepare one.
const PREPARATION: u64 = 100;
/// How long before a festival visitors come for it.
const EVE: u64 = 50;
const YEAR: u64 = 600;
/// The part of its cost that comes back if a festival is called off.
const REFUND: f64 = 0.5;
/// Places that bring as many visitors as a shop.
const PLACES_PER_SIGHT: f64 = 20.0;

/// Why there can be no festival.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FestivalRefusal {
    NoPark,
    /// Another one is planned.
    Planned,
    /// Not one of the days, or not one of the prices.
    Terms,
    InsufficientFunds,
    /// There is none to call off or to hold again.
    NotPlanned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Festival {
    /// Of the park.
    pub cell: usize,
    pub tick: u64,
    pub price: u32,
}

/// How a festival went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PastFestival {
    pub tick: u64,
    pub people: u32,
    pub price: u32,
}

impl PastFestival {
    /// Dollars from tickets.
    pub fn income(&self) -> f64 {
        f64::from(self.people) * f64::from(self.price)
    }
}

/// How many people there is room for.
pub fn places(kind: ParkKind) -> f64 {
    kind.definition().capacity
}

/// What comes back if one is called off.
pub fn refund(kind: ParkKind) -> f64 {
    REFUND * cost(kind)
}

/// What it costs to hold one.
pub fn cost(kind: ParkKind) -> f64 {
    BASE_COST + COST_PER_PLACE * places(kind)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Festivals {
    planned: Option<Festival>,
    last: Option<PastFestival>,
    yearly: Option<Festival>,
}

/// The days that the mayor can choose from. People travel only on some.
pub fn days(tick: u64) -> [u64; 3] {
    let first = (tick + PREPARATION).next_multiple_of(TICKS_PER_ROUND);
    [0, 1, 2].map(|round| first + round * TICKS_PER_ROUND)
}

/// How many people an event draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Draw {
    /// The shares of residents and of guests of hotels who like to come.
    pub shares: [f64; 2],
    /// How many of them come at its price and for what it offers.
    pub ready: f64,
}

/// What a festival draws at a price.
pub(crate) fn draw(price: u32) -> Draw {
    Draw {
        shares: [RESIDENTS, GUESTS],
        ready: clamp01(1.0 - f64::from(price) / TOO_MUCH),
    }
}

/// Who would come to an event if they can get there: some of the residents and guests of
/// each place, and never more than there is room for.
pub(crate) fn audience(
    residents: impl Iterator<Item = (usize, f64)>,
    guests: impl Iterator<Item = (usize, f64)>,
    draw: Draw,
    places: f64,
) -> Vec<(usize, f64)> {
    let Draw { shares, ready } = draw;
    let residents = residents.map(|(cell, count)| (cell, count * shares[0] * ready));
    let guests = guests.map(|(cell, count)| (cell, count * shares[1] * ready));
    let mut come: Vec<_> = residents.chain(guests).filter(|it| it.1 > 0.0).collect();
    let all: f64 = come.iter().map(|it| it.1).sum();
    if all > places {
        for (_, count) in &mut come {
            *count *= places / all;
        }
    }
    come
}

impl Festivals {
    /// `tick` is when the city was saved.
    pub(crate) fn load(
        saved: Option<SavedFestivals>,
        parks: &Parks,
        world: &World,
        tick: u64,
    ) -> Result<Self, Invalid> {
        let saved = saved.unwrap_or_default();
        let is_day = |day: u64| day.is_multiple_of(TICKS_PER_ROUND);
        let [.., furthest] = days(tick);
        let festival = |it: SavedFestival, from: u64, to: u64| {
            let cell = world.buildable_cell(it.x, it.y);
            let cell = cell.filter(|&cell| parks.at(cell).is_some());
            let cell = cell.ok_or(Invalid("festivals"))?;
            let is_right =
                is_day(it.tick) && (from..=to).contains(&it.tick) && PRICES.contains(&it.price);
            is_right
                .then_some(Festival {
                    cell,
                    tick: it.tick,
                    price: it.price,
                })
                .ok_or(Invalid("festivals"))
        };
        let planned = saved.planned.map(|it| festival(it, tick + 1, furthest));
        // It is planned as soon as there is just enough time.
        let yearly = saved
            .yearly
            .map(|it| festival(it, tick + PREPARATION + 1, furthest + YEAR));
        let last = saved.last.map(|it| {
            let room = PARKS.map(places).into_iter().fold(0.0, f64::max);
            let is_right = is_day(it.tick)
                && it.tick <= tick
                && f64::from(it.people) <= room
                && PRICES.contains(&it.price);
            is_right
                .then_some(PastFestival {
                    tick: it.tick,
                    people: it.people,
                    price: it.price,
                })
                .ok_or(Invalid("festivals"))
        });
        Ok(Self {
            planned: planned.transpose()?,
            last: last.transpose()?,
            yearly: yearly.transpose()?,
        })
    }

    /// `None` if there never was one, so that such a save is as it was before.
    pub(crate) fn saved(&self, width: usize) -> Option<SavedFestivals> {
        let festival = |it: Festival| SavedFestival {
            x: (it.cell % width) as f64,
            y: (it.cell / width) as f64,
            tick: it.tick,
            price: it.price,
        };
        let saved = SavedFestivals {
            planned: self.planned.map(festival),
            last: self.last.map(|it| SavedPastFestival {
                tick: it.tick,
                people: it.people,
                price: it.price,
            }),
            yearly: self.yearly.map(festival),
        };
        (saved != SavedFestivals::default()).then_some(saved)
    }

    pub fn planned(&self) -> Option<Festival> {
        self.planned
    }

    pub fn last(&self) -> Option<PastFestival> {
        self.last
    }

    pub(crate) fn plan(&mut self, festival: Festival) {
        self.planned = Some(festival);
    }

    /// The next one that is held again, if it is not planned yet.
    pub fn yearly(&self) -> Option<Festival> {
        self.yearly
    }

    /// Holds the festival that is planned again each year from now on, or no longer.
    pub(crate) fn repeat(&mut self, is_yearly: bool) -> Result<(), FestivalRefusal> {
        self.yearly = if is_yearly {
            let it = self.planned.ok_or(FestivalRefusal::NotPlanned)?;
            let tick = it.tick + YEAR;
            Some(Festival { tick, ..it })
        } else {
            None
        };
        Ok(())
    }

    /// The one of this year, when it is time to prepare it. The one after that is a year
    /// later.
    pub(crate) fn next_yearly(&mut self, tick: u64) -> Option<Festival> {
        let due = self.yearly.filter(|it| it.tick <= tick + PREPARATION)?;
        let tick = due.tick + YEAR;
        self.yearly = Some(Festival { tick, ..due });
        Some(due)
    }

    pub(crate) fn call_off(&mut self) {
        self.planned = None;
    }

    /// There is no festival without its park.
    pub(crate) fn cancel_at(&mut self, cell: usize) {
        self.planned = self.planned.filter(|it| it.cell != cell);
        self.yearly = self.yearly.filter(|it| it.cell != cell);
    }

    /// The one that is held in a tick.
    pub(crate) fn held(&self, tick: u64) -> Option<Festival> {
        self.planned.filter(|it| it.tick == tick)
    }

    /// It is over, with so many people.
    pub(crate) fn end(&mut self, people: f64) -> Option<PastFestival> {
        let Festival { tick, price, .. } = self.planned.take()?;
        self.last = Some(PastFestival {
            tick,
            people: round(people) as u32,
            price,
        });
        self.last
    }

    /// How many shops a festival is worth to those who think of visiting the city.
    pub(crate) fn sights(&self, parks: &Parks, tick: u64) -> f64 {
        let near = self.planned.filter(|it| it.tick <= tick + EVE);
        let park = near.and_then(|it| parks.at(it.cell));
        park.map_or(0.0, |kind| places(kind) / PLACES_PER_SIGHT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{City, CityError};
    use crate::hotels::HotelKind;

    fn json(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    /// A living city with a park in its middle.
    fn city(kind: ParkKind) -> (City, usize) {
        let mut city = City::living().ok().unwrap();
        let grid = city.world.terrain().grid;
        let mut cells: Vec<_> = (0..grid.len()).collect();
        cells.sort_by_key(|cell| {
            let (x, y) = (cell % grid.width, cell / grid.width);
            x.abs_diff(grid.width / 2) + y.abs_diff(grid.height / 2)
        });
        let build = |cell: &usize| {
            let (x, y) = (cell % grid.width, cell / grid.width);
            city.place_park(kind, x as f64, y as f64).is_ok()
        };
        let cell = cells.into_iter().find(build).unwrap();
        (city, cell)
    }

    fn run_to(city: &mut City, tick: u64) {
        while city.tick < tick {
            city.step().unwrap();
        }
    }

    #[test]
    fn a_festival_is_on_a_day_when_people_travel() {
        assert_eq!(days(110), [300, 400, 500]);
        assert_eq!(days(200), [300, 400, 500]);
        assert_eq!(days(201), [400, 500, 600]);
    }

    #[test]
    fn fewer_come_if_tickets_cost_more_and_never_more_than_fit_in() {
        let come = |price, places| {
            let residents = [(1, 100.0), (2, 50.0)].into_iter();
            audience(residents, [(3, 10.0)].into_iter(), draw(price), places)
        };
        let is_about = |come: Vec<(usize, f64)>, expected: [(usize, f64); 3]| {
            assert_eq!(come.len(), 3);
            let pairs = come.iter().zip(expected);
            pairs.fold(true, |all, (it, to)| {
                all && it.0 == to.0 && (it.1 - to.1).abs() < 1e-9
            })
        };
        assert!(is_about(come(0, 500.0), [(1, 40.0), (2, 20.0), (3, 8.0)]));
        assert!(is_about(come(10, 500.0), [(1, 24.0), (2, 12.0), (3, 4.8)]));
        assert!(is_about(come(0, 34.0), [(1, 20.0), (2, 10.0), (3, 4.0)]));
        let nobody = audience([].into_iter(), [].into_iter(), draw(0), 10.0);
        assert!(nobody.is_empty());
    }

    #[test]
    fn people_come_to_a_festival_and_pay_for_tickets() {
        let (mut city, cell) = city(ParkKind::Playground);
        let mut other = city.clone();
        let cash = city.treasury.balance();
        assert_eq!(city.plan_festival(cell, 300, 10), Ok(980.0));
        assert_eq!(city.treasury.balance(), cash - 980.0);
        let expected = city.festival_forecast(cell, 10).unwrap();
        assert!((30.0..=45.0).contains(&expected), "{expected}");
        run_to(&mut city, 299);
        assert_eq!(city.festivals().last(), None);
        let cars = |city: &City| city.traffic().saved(city.network()).vehicles.len();
        run_to(&mut city, 300);
        run_to(&mut other, 300);
        let last = city.festivals().last().unwrap();
        assert_eq!((last.tick, last.price), (300, 10));
        assert!(
            last.people > 0 && f64::from(last.people) <= expected + 2.0,
            "{last:?}"
        );
        assert_eq!(city.festivals().planned(), None);
        let postings = city.treasury.audit().postings;
        let tickets = postings.iter().find(|it| it.posting.reason == TICKETS);
        assert_eq!(tickets.unwrap().posting.amount, last.income());
        // They are really on the streets, on foot or in cars.
        let on_foot = |city: &City| {
            let journeys = city.street_journeys().iter();
            journeys.filter(|it| it.destination == cell).count()
        };
        assert!(on_foot(&city) > 0 || cars(&city) > cars(&other));
        // Reports are about everyday trips.
        let ways = |city: &City| city.travel_report().of_residents();
        assert_eq!(ways(&city), ways(&other));
    }

    #[test]
    fn a_festival_that_is_near_brings_visitors_to_hotels() {
        let (mut city, cell) = city(ParkKind::SportsCourt);
        let grid = city.world.terrain().grid;
        let build = |at: usize| {
            let (x, y) = (at % grid.width, at / grid.width);
            city.place_hotel(HotelKind::GrandHotel, x as f64, y as f64)
                .is_ok()
        };
        assert!((0..grid.len()).any(build));
        let before = city.interest().visitors();
        city.plan_festival(cell, 300, 0).unwrap();
        assert_eq!(city.interest().visitors(), before, "too early");
        run_to(&mut city, 250);
        let eve = city.interest();
        assert_eq!(eve.festival, 21.0);
        assert!(eve.visitors() > before, "{eve:?}");
        run_to(&mut city, 300);
        assert_eq!(city.interest().festival, 0.0);
    }

    #[test]
    fn a_festival_that_is_refused_costs_nothing() {
        let (mut city, cell) = city(ParkKind::PocketPark);
        let before = json(&city);
        for (cell, tick, price, why) in [
            (0, 300, 5, FestivalRefusal::NoPark),
            (cell, 200, 5, FestivalRefusal::Terms),
            (cell, 350, 5, FestivalRefusal::Terms),
            (cell, 600, 5, FestivalRefusal::Terms),
            (cell, 300, 7, FestivalRefusal::Terms),
        ] {
            assert_eq!(city.plan_festival(cell, tick, price), Err(why));
        }
        assert_eq!(json(&city), before);
        city.plan_festival(cell, 300, 5).unwrap();
        let planned = json(&city);
        let again = city.plan_festival(cell, 400, 5);
        assert_eq!(again, Err(FestivalRefusal::Planned));
        assert_eq!(json(&city), planned);
        let cash = city.treasury.balance();
        city.treasury.try_debit(cash, "Test".to_owned()).unwrap();
        city.tear_down(cell).unwrap();
        assert_eq!(city.festivals().planned(), None, "no park, no festival");
        assert_eq!(city.treasury.balance(), 0.0, "no refund");
    }

    #[test]
    fn a_city_without_money_holds_no_festival() {
        let (mut city, cell) = city(ParkKind::PocketPark);
        let cash = city.treasury.balance();
        city.treasury
            .try_debit(cash - 739.0, "Test".to_owned())
            .unwrap();
        let result = city.plan_festival(cell, 300, 5);
        assert_eq!(result, Err(FestivalRefusal::InsufficientFunds));
        assert_eq!(city.treasury.balance(), 739.0);
    }

    #[test]
    fn a_loaded_city_with_a_festival_goes_on_in_the_same_way() {
        let (mut city, cell) = city(ParkKind::Playground);
        city.plan_festival(cell, 300, 5).unwrap();
        run_to(&mut city, 200);
        let mut loaded = City::load(&json(&city)).ok().unwrap();
        assert_eq!(loaded.festivals(), city.festivals());
        assert!(loaded.festivals().planned().is_some());
        run_to(&mut city, 310);
        run_to(&mut loaded, 310);
        assert!(json(&city) == json(&loaded));
        let again = City::load(&json(&city)).ok().unwrap();
        assert_eq!(again.festivals().last(), city.festivals().last());
        assert!(again.festivals().last().is_some());
    }

    #[test]
    fn cities_with_impossible_festivals_are_refused() {
        let (city, cell) = city(ParkKind::PocketPark);
        let width = city.world.terrain().grid.width;
        let (x, y) = (cell % width, cell / width);
        let save = serde_json::to_value(city.saved()).unwrap();
        let load = |festivals: serde_json::Value| {
            let mut save = save.clone();
            save["festivals"] = festivals;
            City::load(save.to_string().as_bytes()).map(|_| ())
        };
        let refused = Err(CityError::Damaged("festivals"));
        let planned = |x: usize, tick: u64, price: u32| serde_json::json!({ "planned": { "x": x, "y": y, "tick": tick, "price": price } });
        assert_eq!(load(planned(x, 300, 5)), Ok(()));
        for wrong in [
            planned(0, 300, 5),
            planned(x, 100, 5),
            planned(x, 310, 5),
            planned(x, 900, 5),
            planned(x, 300, 6),
        ] {
            assert_eq!(load(wrong.clone()), refused, "{wrong}");
        }
        let last = |tick: u64, people: u32, price: u32| serde_json::json!({ "last": { "tick": tick, "people": people, "price": price } });
        assert_eq!(load(last(100, 420, 20)), Ok(()));
        for wrong in [
            last(200, 1, 5),
            last(50, 1, 5),
            last(100, 421, 5),
            last(100, 1, 7),
        ] {
            assert_eq!(load(wrong.clone()), refused, "{wrong}");
        }
    }
}
