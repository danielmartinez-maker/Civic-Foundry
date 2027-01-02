//! The stadium, where the club of the city plays at home at regular times.

use crate::Invalid;
use prism_domain::js_math::round;
use prism_domain::stadium::{SavedMatch, SavedStadium};
use prism_world::js_math::clamp01;
use prism_world::world::World;

use crate::festivals::Draw;
use crate::roads::Roads;
use crate::weather::hash_unit;
use crate::zones::Zones;

pub const LABEL: &str = "Stadium";
pub const CONSTRUCTION_COST: f64 = 120_000.0;
/// Each month.
pub const OPERATING_COST: f64 = 500.0;
/// How many people there is room for.
pub const PLACES: f64 = 1200.0;
/// The reason for what those who watch pay.
pub const TICKETS: &str = "Match tickets";
/// Dollars for a ticket.
pub const PRICES: [u32; 4] = [10, 20, 30, 40];
/// What a ticket costs in a new stadium.
const USUAL_PRICE: u32 = 20;
/// A match is this often.
pub const TICKS_PER_MATCH: u64 = 200;
/// Optional municipal commissioning durations, selected only at placement.
pub const COMMISSIONING_DURATIONS: [u64; 3] = [100, 200, 400];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommissioningRefusal {
    InvalidDuration,
    Place(crate::city::PlaceRefusal),
}
/// Nobody pays this much.
const TOO_MUCH: f64 = 50.0;
/// The shares of residents and of guests of hotels who like to watch a club that does neither
/// well nor badly, if it costs nothing.
const RESIDENTS: f64 = 0.15;
const GUESTS: f64 = 0.3;
/// How many matches are remembered.
const REMEMBERED: usize = 5;
/// How often each side can score in a match.
const CHANCES: u8 = 5;
/// How likely the club scores each time in an empty stadium, and how much likelier in a full
/// one.
const SKILL: f64 = 0.2;
const CHEERING: f64 = 0.2;
/// The same for those who came to play, always.
const GUEST_SKILL: f64 = 0.28;
/// How long before a match visitors come because of it.
const EVE: u64 = 50;
/// How many shops a match is worth to them if the club always wins.
const SIGHTS: f64 = 20.0;

/// Not one of the prices, or there is no stadium.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoSuchPrice;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match {
    pub tick: u64,
    pub people: u32,
    /// Of the club, and of those who came to play.
    pub goals: [u8; 2],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stadium {
    cell: usize,
    price: u32,
    commissioning_until: Option<u64>,
    /// The last ones, oldest first.
    matches: Vec<Match>,
}

/// When the next match is.
pub fn next_match(tick: u64) -> u64 {
    (tick / TICKS_PER_MATCH + 1) * TICKS_PER_MATCH
}

/// How many goals both score. More people help the club.
fn play(seed: u32, tick: u64, people: u32) -> [u8; 2] {
    let club = SKILL + CHEERING * clamp01(f64::from(people) / PLACES);
    let score = |side: &str, skill: f64| {
        let chances = 0..CHANCES;
        let scores = |at: &u8| hash_unit(seed, tick, &format!("{side}-goal-{at}")) < skill;
        chances.filter(scores).count() as u8
    };
    [score("club", club), score("guest", GUEST_SKILL)]
}

impl Stadium {
    pub(crate) fn new(cell: usize) -> Self {
        Self {
            cell,
            price: USUAL_PRICE,
            commissioning_until: None,
            matches: Vec::new(),
        }
    }

    /// `is_taken` tells where something else stands. `tick` is when the city was saved.
    pub(crate) fn load(
        saved: Option<SavedStadium>,
        world: &World,
        roads: &Roads,
        zones: &Zones,
        is_taken: impl Fn(usize) -> bool,
        tick: u64,
    ) -> Result<Option<Self>, Invalid> {
        let Some(saved) = saved else {
            return Ok(None);
        };
        let cell = world
            .buildable_cell(saved.x, saved.y)
            .filter(|&cell| roads.cells()[cell].is_none() && zones.cells()[cell].is_none())
            .filter(|&cell| !is_taken(cell))
            .ok_or(Invalid("stadium"))?;
        let mut stadium = Self::new(cell);
        stadium
            .set_price(saved.price)
            .map_err(|_| Invalid("stadium"))?;
        let due = saved.commissioning_until;
        if due.is_some_and(|until| {
            until == 0
                || until > prism_domain::js_math::MAX_SAFE_INTEGER as u64
                || until.saturating_sub(tick) > 400
        }) {
            return Err(Invalid("stadium"));
        }
        stadium.commissioning_until = due;
        let mut before = 0;
        for it in &saved.matches {
            let is_possible = it.tick > before
                && it.tick <= tick
                && stadium.is_open_at(it.tick)
                && it.tick.is_multiple_of(TICKS_PER_MATCH)
                && f64::from(it.people) <= PLACES
                && it.goals.iter().all(|&goals| goals <= CHANCES);
            if !is_possible {
                return Err(Invalid("stadium"));
            }
            before = it.tick;
        }
        if saved.matches.len() > REMEMBERED {
            return Err(Invalid("stadium"));
        }
        let matches = saved.matches.into_iter().map(|it| Match {
            tick: it.tick,
            people: it.people,
            goals: it.goals,
        });
        stadium.matches = matches.collect();
        Ok(Some(stadium))
    }

    pub(crate) fn saved(&self, width: usize) -> SavedStadium {
        let matches = self.matches.iter().map(|it| SavedMatch {
            tick: it.tick,
            people: it.people,
            goals: it.goals,
        });
        SavedStadium {
            x: (self.cell % width) as f64,
            y: (self.cell / width) as f64,
            price: self.price,
            commissioning_until: self.commissioning_until,
            matches: matches.collect(),
        }
    }

    pub fn commissioning_until(&self) -> Option<u64> {
        self.commissioning_until
    }

    pub fn is_open_at(&self, tick: u64) -> bool {
        self.commissioning_until.is_none_or(|until| tick >= until)
    }

    pub(crate) fn commissioned(cell: usize, until: u64) -> Self {
        Self {
            commissioning_until: Some(until),
            ..Self::new(cell)
        }
    }

    /// The next scheduled match which the venue can actually host.
    pub fn next_open_match(&self, tick: u64) -> u64 {
        let next = next_match(tick);
        if let Some(until) = self.commissioning_until {
            next.max(
                until
                    .div_ceil(TICKS_PER_MATCH)
                    .saturating_mul(TICKS_PER_MATCH),
            )
        } else {
            next
        }
    }

    pub fn cell(&self) -> usize {
        self.cell
    }

    pub fn price(&self) -> u32 {
        self.price
    }

    pub(crate) fn set_price(&mut self, price: u32) -> Result<(), NoSuchPrice> {
        if !PRICES.contains(&price) {
            return Err(NoSuchPrice);
        }
        self.price = price;
        Ok(())
    }

    /// The last ones, oldest first.
    pub fn matches(&self) -> &[Match] {
        &self.matches
    }

    /// How well the club did lately, from 0 to 1. Half without matches.
    pub fn form(&self) -> f64 {
        if self.matches.is_empty() {
            return 0.5;
        }
        let points = self.matches.iter().map(|it| match it.goals {
            [club, guests] if club > guests => 1.0,
            [club, guests] if club == guests => 0.5,
            _ => 0.0,
        });
        points.sum::<f64>() / self.matches.len() as f64
    }

    /// Who wants to watch at a price.
    pub(crate) fn fans(&self, price: u32) -> Draw {
        let ready = clamp01(1.0 - f64::from(price) / TOO_MUCH) * (0.5 + self.form());
        Draw {
            shares: [RESIDENTS, GUESTS],
            ready,
        }
    }

    /// Plays a match before so many people.
    pub(crate) fn hold(&mut self, seed: u32, tick: u64, people: f64) -> Match {
        let people = round(people) as u32;
        let game = Match {
            tick,
            people,
            goals: play(seed, tick, people),
        };
        if self.matches.len() == REMEMBERED {
            self.matches.remove(0);
        }
        self.matches.push(game);
        game
    }

    /// How many shops a match that is near is worth to those who think of visiting the city.
    pub(crate) fn sights(&self, tick: u64) -> f64 {
        if self.is_open_at(tick) && self.next_open_match(tick) <= tick + EVE {
            SIGHTS * self.form()
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{City, CityError, Cleared, PlaceRefusal};

    fn json(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    fn position(city: &City, cell: usize) -> (f64, f64) {
        let width = city.world.terrain().grid.width;
        ((cell % width) as f64, (cell / width) as f64)
    }

    /// A living city with a stadium in its middle.
    fn city() -> (City, usize) {
        let mut city = City::living().ok().unwrap();
        let grid = city.world.terrain().grid;
        let mut cells: Vec<_> = (0..grid.len()).collect();
        cells.sort_by_key(|cell| {
            let (x, y) = (cell % grid.width, cell / grid.width);
            x.abs_diff(grid.width / 2) + y.abs_diff(grid.height / 2)
        });
        let cell = cells.into_iter().find(|&cell| {
            let (x, y) = position(&city, cell);
            city.place_stadium(x, y).is_ok()
        });
        (city, cell.unwrap())
    }

    fn run_to(city: &mut City, tick: u64) {
        while city.tick < tick {
            city.step().unwrap();
        }
    }

    fn with(matches: &[[u8; 2]]) -> Stadium {
        let matches = matches.iter().zip(1..).map(|(&goals, at)| Match {
            tick: at * TICKS_PER_MATCH,
            people: 0,
            goals,
        });
        Stadium {
            matches: matches.collect(),
            ..Stadium::new(0)
        }
    }

    #[test]
    fn commissioned_stadium_holds_actual_opening_without_double_capital() {
        let (mut city, cell) = city();
        let (x, y) = position(&city, cell);
        city.tear_down(cell).unwrap();
        let before = json(&city);
        assert!(city.place_stadium_with_commissioning(x, y, 50).is_err());
        assert_eq!(json(&city), before);

        let mut ordinary = city.clone();
        ordinary.place_stadium(x, y).unwrap();
        let cash = city.treasury.balance();
        city.place_stadium_with_commissioning(x, y, 400).unwrap();
        assert_eq!(city.treasury.balance(), cash - CONSTRUCTION_COST);
        assert_eq!(city.treasury.balance(), ordinary.treasury.balance());
        let due = city.tick + 400;
        assert_eq!(city.stadium().unwrap().commissioning_until(), Some(due));
        assert_eq!(city.match_forecast(20), Some(0.0));

        let held = json(&city);
        assert!(city.place_stadium_with_commissioning(x, y, 100).is_err());
        assert_eq!(json(&city), held);
        let mut loaded = City::load(&held).unwrap();
        assert_eq!(json(&loaded), held);

        let mut replacement = city.clone();
        replacement.tear_down(cell).unwrap();
        // The living scenario cannot fund a third stadium from its initial budget.
        // A booked fixture grant funds this independent replacement, not the tested build.
        replacement
            .treasury
            .credit(CONSTRUCTION_COST, "Replacement fixture grant".into());
        let replacement_cash = replacement.treasury.balance();
        replacement.place_stadium(x, y).unwrap();
        assert_eq!(
            replacement.treasury.balance(),
            replacement_cash - CONSTRUCTION_COST
        );
        assert_eq!(replacement.stadium().unwrap().commissioning_until(), None);

        run_to(&mut city, 200);
        assert!(
            city.street_journeys()
                .iter()
                .all(|journey| journey.destination != cell)
        );
        run_to(&mut city, due - 50);
        assert!(city.stadium().unwrap().matches().is_empty());
        assert_eq!(city.match_forecast(20), Some(0.0));
        assert_eq!(city.interest().matches, 0.0);
        assert!(
            !city
                .treasury
                .audit()
                .postings
                .iter()
                .any(|it| it.posting.reason == TICKETS)
        );
        run_to(&mut ordinary, due - 50);
        assert!(!ordinary.stadium().unwrap().matches().is_empty());

        // The living scenario starts at tick 110. Commissioning ends at 510,
        // which opens the venue but does not invent a match off the 200-tick cadence.
        let first_match = due.div_ceil(TICKS_PER_MATCH) * TICKS_PER_MATCH;
        run_to(&mut city, due - 1);
        assert!(!city.stadium().unwrap().is_open_at(city.tick));
        assert_eq!(city.match_forecast(20), Some(0.0));
        assert!(city.stadium().unwrap().matches().is_empty());
        run_to(&mut city, due);
        run_to(&mut loaded, due);
        assert_eq!(json(&city), json(&loaded));
        assert!(city.stadium().unwrap().is_open_at(city.tick));
        assert!(city.match_forecast(20).unwrap() > 0.0);
        if first_match > due {
            run_to(&mut city, first_match - 1);
            assert!(city.stadium().unwrap().matches().is_empty());
        }
        run_to(&mut city, first_match);
        run_to(&mut loaded, first_match);
        assert_eq!(json(&city), json(&loaded));
        let [game] = city.stadium().unwrap().matches() else {
            panic!("one match at the first regular tick after commissioning");
        };
        assert_eq!(game.tick, first_match);
        assert!(game.people > 0);
        let tickets = city.treasury.audit().postings;
        assert!(tickets.iter().any(|it| {
            it.posting.reason == TICKETS && it.posting.amount == f64::from(game.people) * 20.0
        }));
    }

    #[test]
    fn commissioning_save_refuses_impossible_dates_and_early_matches() {
        let (mut city, _) = city();
        let mut saved: serde_json::Value = serde_json::from_slice(&json(&city)).unwrap();
        for until in [0, city.tick + 401] {
            saved["stadium"]["commissioningUntil"] = until.into();
            assert!(City::load(&serde_json::to_vec(&saved).unwrap()).is_err());
        }
        run_to(&mut city, 200);
        let mut saved: serde_json::Value = serde_json::from_slice(&json(&city)).unwrap();
        saved["stadium"]["commissioningUntil"] = 300.into();
        assert!(City::load(&serde_json::to_vec(&saved).unwrap()).is_err());
    }

    #[test]
    fn matches_are_at_regular_times() {
        assert_eq!([0, 110, 199, 200].map(next_match), [200, 200, 200, 400]);
    }

    #[test]
    fn a_club_that_wins_has_more_fans_and_high_prices_fewer() {
        assert_eq!(with(&[]).form(), 0.5);
        assert_eq!(with(&[[2, 0], [1, 1], [0, 3]]).form(), 0.5);
        assert_eq!(with(&[[2, 1], [1, 0]]).form(), 1.0);
        assert_eq!(with(&[[0, 1]]).form(), 0.0);
        let near = |draw: Draw, expected: [f64; 2]| {
            let [residents, guests] = draw.shares.map(|it| it * draw.ready);
            (residents - expected[0]).abs() + (guests - expected[1]).abs() < 1e-9
        };
        assert!(near(with(&[]).fans(20), [0.09, 0.18]));
        assert!(near(with(&[]).fans(40), [0.03, 0.06]));
        assert!(near(with(&[[1, 0]]).fans(20), [0.135, 0.27]));
        assert!(near(with(&[[0, 1]]).fans(20), [0.045, 0.09]));
    }

    #[test]
    fn a_full_stadium_helps_the_club() {
        let wins = |people| {
            let games = (1..=2000).map(|at| play(7, at * TICKS_PER_MATCH, people));
            let games: Vec<_> = games.collect();
            assert!(games.iter().flatten().all(|&it| it <= 5));
            games.iter().filter(|it| it[0] > it[1]).count()
        };
        let (empty, full) = (wins(0), wins(PLACES as u32));
        assert!((400..800).contains(&empty), "{empty}");
        assert!((900..1300).contains(&full), "{full}");
        assert_eq!(play(7, 200, 50), play(7, 200, 50));
    }

    #[test]
    fn people_come_to_a_match_and_pay_for_tickets() {
        let (mut city, cell) = city();
        let mut other = city.clone();
        assert!(other.tear_down(cell).is_ok());
        let expected = city.match_forecast(20).unwrap();
        assert!((10.0..=20.0).contains(&expected), "{expected}");
        run_to(&mut city, 200);
        run_to(&mut other, 200);
        let [game] = city.stadium().unwrap().matches() else {
            panic!("one match");
        };
        assert_eq!(game.tick, 200);
        assert!(game.people > 0 && f64::from(game.people) <= expected + 2.0);
        let postings = city.treasury.audit().postings;
        let tickets = postings.iter().find(|it| it.posting.reason == TICKETS);
        let income = f64::from(game.people) * 20.0;
        assert_eq!(tickets.unwrap().posting.amount, income);
        let ways = |city: &City| city.travel_report().of_residents();
        assert_eq!(ways(&city), ways(&other));
        run_to(&mut city, 1300);
        let ticks = city.stadium().unwrap().matches().iter().map(|it| it.tick);
        assert!(ticks.eq([400, 600, 800, 1000, 1200]), "the last five");
    }

    #[test]
    fn a_match_and_a_festival_can_be_at_the_same_time() {
        let (mut city, _) = city();
        let grid = city.world.terrain().grid;
        let park = (0..grid.len()).find(|&cell| {
            let (x, y) = position(&city, cell);
            let kind = crate::parks::ParkKind::Playground;
            city.place_park(kind, x, y).is_ok()
        });
        city.plan_festival(park.unwrap(), 400, 0).unwrap();
        run_to(&mut city, 400);
        let festival = city.festivals().last().unwrap();
        let game = city.stadium().unwrap().matches()[1];
        assert!(festival.people > game.people && game.people > 0);
    }

    #[test]
    fn a_match_that_is_near_brings_visitors() {
        let (mut city, _) = city();
        assert_eq!(city.interest().matches, 0.0);
        run_to(&mut city, 150);
        assert_eq!(city.interest().matches, 10.0);
        run_to(&mut city, 200);
        assert_eq!(city.interest().matches, 0.0);
    }

    #[test]
    fn a_stadium_costs_money_and_a_city_has_only_one() {
        let mut city = City::living().ok().unwrap();
        let bill = |city: &City| {
            let mut city = city.clone();
            run_to(&mut city, 150);
            city.last_settlement().service_operating_cost
        };
        let before = bill(&city);
        let cash = city.treasury.balance();
        let grid = city.world.terrain().grid;
        let mut built = (0..grid.len()).filter(|&cell| {
            let (x, y) = position(&city, cell);
            city.place_stadium(x, y).is_ok()
        });
        let cell = built.next().unwrap();
        assert_eq!(built.next(), None);
        assert_eq!(city.treasury.balance(), cash - CONSTRUCTION_COST);
        assert_eq!(bill(&city), before + OPERATING_COST);

        let (x, y) = position(&city, cell);
        let hotel = city.place_hotel(crate::hotels::HotelKind::Hotel, x, y);
        assert_eq!(hotel, Err(PlaceRefusal::Occupied));
        assert_eq!(city.tear_down(cell), Ok(Cleared::Stadium));
        assert_eq!(city.stadium(), None);
        let cash = city.treasury.balance();
        city.treasury.try_debit(cash, "Test".to_owned()).unwrap();
        let poor = json(&city);
        let refused = city.place_stadium(x, y);
        assert_eq!(refused, Err(PlaceRefusal::InsufficientFunds));
        assert_eq!(json(&city), poor);
    }

    #[test]
    fn only_some_prices_are_possible() {
        let (mut city, cell) = city();
        assert_eq!(city.set_match_price(30), Ok(()));
        assert_eq!(city.set_match_price(31), Err(NoSuchPrice));
        assert_eq!(city.stadium().unwrap().price(), 30);
        assert!(city.match_forecast(30) < city.match_forecast(20));
        city.tear_down(cell).unwrap();
        assert_eq!(city.set_match_price(30), Err(NoSuchPrice));
        assert_eq!(city.match_forecast(30), None);
    }

    #[test]
    fn a_loaded_city_with_a_stadium_goes_on_in_the_same_way() {
        let (mut city, _) = city();
        city.set_match_price(10).unwrap();
        run_to(&mut city, 450);
        let mut loaded = City::load(&json(&city)).ok().unwrap();
        assert_eq!(loaded.stadium(), city.stadium());
        assert_eq!(loaded.stadium().unwrap().matches().len(), 2);
        run_to(&mut city, 610);
        run_to(&mut loaded, 610);
        assert!(json(&city) == json(&loaded));
    }

    #[test]
    fn cities_with_impossible_stadiums_are_refused() {
        let (mut city, cell) = city();
        run_to(&mut city, 410);
        let save = serde_json::to_value(city.saved()).unwrap();
        let (x, y) = position(&city, cell);
        let load = |x: f64, price: u32, matches: &[(u64, u32, u8)]| {
            let matches = matches.iter().map(|(tick, people, goals)| {
                serde_json::json!({ "tick": tick, "people": people, "goals": [goals, 0] })
            });
            let matches: Vec<_> = matches.collect();
            let mut save = save.clone();
            save["stadium"] =
                serde_json::json!({ "x": x, "y": y, "price": price, "matches": matches });
            City::load(save.to_string().as_bytes()).map(|_| ())
        };
        let refused = Err(CityError::Damaged("stadium"));
        assert_eq!(load(x, 20, &[(200, 5, 1), (400, 1200, 5)]), Ok(()));
        assert_eq!(load(x, 20, &[]), Ok(()));
        assert_eq!(load(-1.0, 20, &[]), refused);
        assert_eq!(load(x, 25, &[]), refused);
        for wrong in [
            &[(300, 5, 1)][..],
            &[(600, 5, 1)],
            &[(0, 5, 1)],
            &[(400, 5, 1), (200, 5, 1)],
            &[(400, 5, 1), (400, 5, 1)],
            &[(400, 1201, 1)],
            &[(400, 5, 6)],
        ] {
            assert_eq!(load(x, 20, wrong), refused, "{wrong:?}");
        }
    }
}
