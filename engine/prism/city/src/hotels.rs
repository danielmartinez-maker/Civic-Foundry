//! Hotels that players build, and the visitors who stay in them.
//!
//! Visitors are not residents. They come from outside the city, stay for two rounds and
//! leave again. How many want to come depends on what there is to see, and on how well
//! streets and utilities work.

use std::collections::BTreeMap;

use prism_domain::hotels::{SavedHotel, SavedHotelKind, SavedHotels};
use prism_world::js_math::clamp01;
use prism_world::world::World;

use crate::roads::Roads;
use crate::zones::Zones;

/// In the order of the toolbar.
pub const HOTELS: [HotelKind; 2] = [HotelKind::Hotel, HotelKind::GrandHotel];

/// Rounds that a visitor stays.
const STAY: usize = 2;
/// Tax on each guest in each round.
pub const ROOM_TAX: f64 = 2.0;
/// Visitors who want to come in a round for each sight if all works well.
const PER_SIGHT: f64 = 1.5;
/// How many sights a park is. A shop is one.
pub const SIGHTS_PER_PARK: f64 = 3.0;
/// As many residents are worth as much as a shop, because they have guests.
pub const RESIDENTS_PER_SIGHT: f64 = 100.0;
/// A visitor spends as much as so many residents.
const SPENDING: f64 = 3.0;
/// Shops cannot sell more than this on top of what residents buy.
const MOST_SPENDING: f64 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotelKind {
    Hotel,
    GrandHotel,
}

/// What a kind of hotel costs and has. A company runs it, so there is no upkeep.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HotelType {
    pub label: &'static str,
    pub construction_cost: f64,
    /// Guests at once.
    pub capacity: u32,
}

impl HotelKind {
    pub fn definition(self) -> HotelType {
        match self {
            Self::Hotel => HotelType {
                label: "Hotel",
                construction_cost: 45_000.0,
                capacity: 40,
            },
            Self::GrandHotel => HotelType {
                label: "Grand Hotel",
                construction_cost: 110_000.0,
                capacity: 120,
            },
        }
    }
}

impl From<SavedHotelKind> for HotelKind {
    fn from(saved: SavedHotelKind) -> Self {
        match saved {
            SavedHotelKind::Hotel => Self::Hotel,
            SavedHotelKind::GrandHotel => Self::GrandHotel,
        }
    }
}

impl From<HotelKind> for SavedHotelKind {
    fn from(kind: HotelKind) -> Self {
        match kind {
            HotelKind::Hotel => Self::Hotel,
            HotelKind::GrandHotel => Self::GrandHotel,
        }
    }
}

/// A saved hotel where none can be, two in one place, more guests than rooms, or tax that
/// is not an amount.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidHotels;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hotel {
    pub kind: HotelKind,
    /// By when they came, the latest first.
    guests: [u32; STAY],
}

impl Hotel {
    pub fn guests(&self) -> u32 {
        self.guests.iter().sum()
    }

    /// Guests who still fit in once those leave who came first.
    fn room(&self) -> u32 {
        let staying: u32 = self.guests[..STAY - 1].iter().sum();
        self.kind.definition().capacity - staying
    }
}

/// All hotels, by cell, and the tax that the treasury has not got yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hotels {
    by_cell: BTreeMap<usize, Hotel>,
    collected: f64,
}

impl Hotels {
    /// `is_taken` tells where something else stands.
    pub(crate) fn load(
        saved: Option<SavedHotels>,
        world: &World,
        roads: &Roads,
        zones: &Zones,
        is_taken: impl Fn(usize) -> bool,
    ) -> Result<Self, InvalidHotels> {
        let SavedHotels {
            buildings,
            collected,
        } = saved.unwrap_or_default();
        if !collected.is_finite() || collected < 0.0 {
            return Err(InvalidHotels);
        }
        let mut by_cell = BTreeMap::new();
        for hotel in buildings {
            let cell = world
                .buildable_cell(hotel.x, hotel.y)
                .filter(|&cell| roads.cells()[cell].is_none() && zones.cells()[cell].is_none())
                .filter(|&cell| !is_taken(cell))
                .ok_or(InvalidHotels)?;
            let kind = HotelKind::from(hotel.kind);
            let guests = hotel.guests.iter().map(|&it| u64::from(it)).sum::<u64>();
            if guests > u64::from(kind.definition().capacity) {
                return Err(InvalidHotels);
            }
            let hotel = Hotel {
                kind,
                guests: hotel.guests,
            };
            if by_cell.insert(cell, hotel).is_some() {
                return Err(InvalidHotels);
            }
        }
        Ok(Self { by_cell, collected })
    }

    /// `None` if there is nothing to save.
    pub(crate) fn saved(&self, width: usize) -> Option<SavedHotels> {
        let buildings = self.by_cell.iter().map(|(&cell, hotel)| SavedHotel {
            x: (cell % width) as f64,
            y: (cell / width) as f64,
            kind: hotel.kind.into(),
            guests: hotel.guests,
        });
        (*self != Self::default()).then(|| SavedHotels {
            buildings: buildings.collect(),
            collected: self.collected,
        })
    }

    /// Whether the cell is free is for the caller to check.
    pub(crate) fn add(&mut self, kind: HotelKind, cell: usize) {
        let guests = [0; STAY];
        self.by_cell.insert(cell, Hotel { kind, guests });
    }

    /// Its guests go home.
    pub(crate) fn remove(&mut self, cell: usize) -> Option<HotelKind> {
        self.by_cell.remove(&cell).map(|it| it.kind)
    }

    pub fn at(&self, cell: usize) -> Option<&Hotel> {
        self.by_cell.get(&cell)
    }

    /// In the order of the cells.
    pub fn list(&self) -> impl Iterator<Item = (usize, &Hotel)> {
        self.by_cell.iter().map(|(&cell, hotel)| (cell, hotel))
    }

    /// Everyone who stays in the city.
    pub fn guests(&self) -> u32 {
        self.by_cell.values().map(Hotel::guests).sum()
    }

    /// How many can stay in the city.
    pub fn capacity(&self) -> u32 {
        let all = self.by_cell.values();
        all.map(|it| it.kind.definition().capacity).sum()
    }

    /// Lets a round pass in a hotel: guests pay their tax, those who came first leave, and
    /// of those who want to come, as many as there is room for move in.
    pub(crate) fn turn_over(&mut self, cell: usize, wanting: u32) -> Turnover {
        let Some(hotel) = self.by_cell.get_mut(&cell) else {
            return Turnover::default();
        };
        self.collected += ROOM_TAX * f64::from(hotel.guests());
        let came = wanting.min(hotel.room());
        let left = hotel.guests[STAY - 1];
        hotel.guests.rotate_right(1);
        hotel.guests[0] = came;
        Turnover { came, left }
    }

    /// Hands over the tax.
    pub(crate) fn settle(&mut self) -> f64 {
        std::mem::take(&mut self.collected)
    }
}

/// Who came to a hotel and who left it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Turnover {
    pub came: u32,
    pub left: u32,
}

/// Why visitors come.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interest {
    pub shops: usize,
    pub parks: usize,
    pub residents: f64,
    /// How many shops a festival that is near is worth.
    pub festival: f64,
    /// The same for a match in the stadium.
    pub matches: f64,
    /// How well streets and utilities work, from 0 to 1.
    pub comfort: f64,
}

impl Interest {
    /// How many want to come in a round.
    pub fn visitors(&self) -> u32 {
        let parks = SIGHTS_PER_PARK * self.parks as f64;
        let sights = self.shops as f64
            + parks
            + self.residents / RESIDENTS_PER_SIGHT
            + self.festival
            + self.matches;
        (PER_SIGHT * sights * clamp01(self.comfort)).floor() as u32
    }
}

/// How much more shops can sell than with residents alone, from 1.
pub fn spending(guests: f64, residents: f64) -> f64 {
    if guests <= 0.0 {
        1.0
    } else if residents <= 0.0 {
        1.0 + MOST_SPENDING
    } else {
        1.0 + f64::min(MOST_SPENDING, SPENDING * guests / residents)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{City, Cleared, PlaceRefusal};
    use crate::parks::ParkKind;
    use crate::utilities::UtilityKind;

    fn living() -> City {
        City::living().map_err(|it| it.0).unwrap()
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    /// Builds something on the free cells beside a street that are nearest to the middle.
    fn build(city: &mut City, count: usize, place: impl Fn(&mut City, f64, f64) -> bool) -> usize {
        let grid = city.world.terrain().grid;
        let mut cells: Vec<_> = (0..grid.len()).collect();
        cells.sort_by_key(|cell| {
            let (x, y) = (cell % grid.width, cell / grid.width);
            x.abs_diff(grid.width / 2) + y.abs_diff(grid.height / 2)
        });
        let mut built = cells.into_iter().filter(|cell| {
            let (x, y) = (cell % grid.width, cell / grid.width);
            place(city, x as f64, y as f64)
        });
        let first = built.next().expect("a free cell");
        assert_eq!(built.take(count - 1).count(), count - 1);
        first
    }

    fn hotel(city: &mut City, kind: HotelKind) -> usize {
        build(city, 1, |city, x, y| city.place_hotel(kind, x, y).is_ok())
    }

    fn run(city: &mut City, ticks: usize) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    #[test]
    fn guests_stay_for_two_rounds_and_pay_for_each() {
        let mut hotels = Hotels::default();
        hotels.add(HotelKind::Hotel, 7);
        let turn = |hotels: &mut Hotels, wanting| {
            let it = hotels.turn_over(7, wanting);
            (it.came, it.left, hotels.guests())
        };
        assert_eq!(turn(&mut hotels, 30), (30, 0, 30));
        // Only ten more fit in.
        assert_eq!(turn(&mut hotels, 30), (10, 0, 40));
        assert_eq!(turn(&mut hotels, 50), (30, 30, 40));
        assert_eq!(turn(&mut hotels, 0), (0, 10, 30));
        assert_eq!(turn(&mut hotels, 0), (0, 30, 0));
        assert_eq!(hotels.settle(), ROOM_TAX * f64::from(30 + 40 + 40 + 30));
        assert_eq!(hotels.settle(), 0.0);
    }

    #[test]
    fn visitors_come_for_what_there_is_to_see_if_the_city_works() {
        let usual = Interest {
            shops: 10,
            parks: 0,
            residents: 200.0,
            festival: 0.0,
            matches: 0.0,
            comfort: 0.5,
        };
        assert_eq!(usual.visitors(), 9);
        assert_eq!(Interest { parks: 4, ..usual }.visitors(), 18);
        let good = Interest {
            comfort: 1.0,
            ..usual
        };
        assert_eq!(good.visitors(), 18);
        let broken = Interest {
            comfort: 0.0,
            ..usual
        };
        assert_eq!(broken.visitors(), 0);
    }

    #[test]
    fn visitors_spend_more_than_residents_but_not_without_limit() {
        assert_eq!(spending(0.0, 200.0), 1.0);
        assert_eq!(spending(0.0, 0.0), 1.0);
        assert_eq!(spending(20.0, 200.0), 1.3);
        assert_eq!(spending(500.0, 200.0), 1.5);
        assert_eq!(spending(5.0, 0.0), 1.5);
    }

    #[test]
    fn visitors_fill_hotels_spend_money_and_are_no_residents() {
        let mut with = living();
        let mut without = living();
        // Children without a place keep parents from work, and shops then sell less.
        for city in [&mut with, &mut without] {
            let grid = city.world.terrain().grid;
            let cell = (0..grid.len())
                .find(|&cell| {
                    let (x, y) = (cell % grid.width, cell / grid.width);
                    city.place_childcare(x as f64, y as f64).is_ok()
                })
                .expect("room for childcare");
            city.set_childcare_places(cell, 80).unwrap();
        }
        let cash = with.treasury.balance();
        let at = hotel(&mut with, HotelKind::Hotel);
        assert_eq!(with.treasury.balance(), cash - 45_000.0);
        let residents = with.population();
        // It takes a while until shops have something to sell.
        for city in [&mut with, &mut without] {
            run(city, 600);
        }
        let sold = [&with, &without].map(|it| it.economy().report(it.tick).retail_sales);
        let tax = [&with, &without].map(|it| it.last_settlement().room_tax_revenue);
        let guests = with.hotels().at(at).unwrap().guests();
        assert!(guests > 0 && guests <= 40, "{guests}");
        assert!(tax[0] > 0.0 && tax[1] == 0.0, "{tax:?}");
        assert!(sold[0] > sold[1], "{sold:?}");
        // The city grows by two residents each month at most, with or without a hotel.
        assert!(with.population() <= residents + 12.0 * 2.0);
        assert_eq!(without.hotels().guests(), 0);
    }

    #[test]
    fn visitors_come_and_leave_by_car() {
        let mut city = living();
        let at = hotel(&mut city, HotelKind::Hotel);
        let width = city.world.terrain().grid.width;
        let name = crate::homes::Address::new(at, width).building_id();
        let (mut came, mut left) = (false, false);
        for _ in 0..220 {
            city.step().unwrap();
            let traffic = city.traffic().saved(city.network());
            for car in traffic
                .vehicles
                .iter()
                .filter(|it| it.trip_id.starts_with("visit:"))
            {
                came |= car.destination_building_id == name;
                left |= car.origin_building_id == name;
            }
        }
        assert!(came, "nobody drove to the hotel");
        assert!(left, "nobody left the hotel");
    }

    #[test]
    fn visitors_go_to_shops_but_reports_are_about_residents() {
        let mut with = living();
        let mut without = living();
        let at = hotel(&mut with, HotelKind::Hotel);
        for city in [&mut with, &mut without] {
            run(city, 89);
        }
        assert!(with.hotels().guests() > 0);
        let trips = |city: &City| city.saved_travel().trip_generation.next_trip_id;
        let decided = |city: &City| {
            let decisions = city.saved_travel().choices.decisions;
            decisions.iter().map(|it| it.traveler_weight).sum::<f64>()
        };
        let before = [trips(&with), trips(&without)];
        for city in [&mut with, &mut without] {
            run(city, 1);
        }
        let more = trips(&with) - before[0];
        assert_eq!(more, trips(&without) - before[1] + 1);
        assert!((decided(&with) - decided(&without)).abs() < 1e-9);
        assert!(with.hotels().at(at).is_some());
    }

    #[test]
    fn more_to_see_brings_more_visitors() {
        let mut plain = living();
        let mut green = living();
        for city in [&mut plain, &mut green] {
            hotel(city, HotelKind::GrandHotel);
        }
        build(&mut green, 6, |city, x, y| {
            city.place_park(ParkKind::PocketPark, x, y).is_ok()
        });
        for city in [&mut plain, &mut green] {
            run(city, 40);
        }
        assert!(green.interest().visitors() > plain.interest().visitors());
        assert!(green.hotels().guests() > plain.hotels().guests());
    }

    #[test]
    fn nobody_comes_without_power_or_a_way_from_outside() {
        let mut dark = living();
        hotel(&mut dark, HotelKind::Hotel);
        run(&mut dark, 40);
        assert!(dark.hotels().guests() > 0);
        let mut save = serde_json::to_value(dark.saved()).unwrap();
        let all = save["utilities"]["facilities"].as_array_mut().unwrap();
        all.retain(|it| it["type"] != "power");
        save.as_object_mut().unwrap().remove("utilityCondition");
        save["isolatedAlternatePowerPlantIds"] = serde_json::json!([]);
        let dark = City::load(&serde_json::to_vec(&save).unwrap());
        let mut dark = dark.map_err(|it| it as u8).unwrap();
        run(&mut dark, 50);
        assert_eq!(dark.hotels().guests(), 0, "it is dark");

        // A street that leads nowhere else.
        let mut remote = City::starter().map_err(|it| it.0).unwrap();
        let grid = remote.world.terrain().grid;
        let is_free = |city: &City, x: usize, y: usize| {
            (y - 2..=y + 2).all(|y| {
                (x - 2..=x + 5).all(|x| {
                    let cell = y * grid.width + x;
                    city.can_be_zoned(cell)
                })
            })
        };
        let mut places =
            (4..grid.height - 4).flat_map(|y| (4..grid.width - 8).map(move |x| (x, y)));
        let (x, y) = places.find(|&(x, y)| is_free(&remote, x, y)).unwrap();
        let street: Vec<_> = (x..x + 4).map(|x| (x as f64, y as f64)).collect();
        remote
            .build_road(&street, crate::roads::RoadKind::Local)
            .unwrap();
        remote
            .place_hotel(HotelKind::Hotel, x as f64, y as f64 + 1.0)
            .unwrap();
        assert!(!remote.can_be_reached(((y + 1) * grid.width) + x));
    }

    #[test]
    fn a_hotel_that_is_refused_changes_nothing_and_a_cleared_one_is_gone() {
        let mut city = living();
        let at = hotel(&mut city, HotelKind::Hotel);
        let width = city.world.terrain().grid.width;
        let (x, y) = ((at % width) as f64, (at / width) as f64);
        run(&mut city, 40);
        let before = save(&city);
        let again = city.place_hotel(HotelKind::GrandHotel, x, y);
        assert_eq!(again, Err(PlaceRefusal::Occupied));
        assert!(!city.can_be_zoned(at));
        assert!(city.place_utility(UtilityKind::Power, x, y).is_err());
        assert!(before == save(&city));
        assert!(city.hotels().guests() > 0);
        assert_eq!(city.tear_down(at), Ok(Cleared::Hotel(HotelKind::Hotel)));
        assert_eq!(city.hotels().guests(), 0);
        run(&mut city, 50);
        assert!(city.saved().city.hotels.is_none(), "the treasury has all");
    }

    #[test]
    fn a_loaded_city_with_visitors_goes_on_in_the_same_way() {
        let mut city = living();
        hotel(&mut city, HotelKind::Hotel);
        hotel(&mut city, HotelKind::GrandHotel);
        run(&mut city, 137);
        assert!(city.hotels().guests() > 0);
        let text = save(&city);
        let mut loaded = City::load(&text).ok().unwrap();
        assert!(text == save(&loaded));
        run(&mut city, 150);
        run(&mut loaded, 150);
        assert!(save(&city) == save(&loaded));
    }

    #[test]
    fn saves_with_impossible_hotels_are_refused() {
        let mut city = living();
        let at = hotel(&mut city, HotelKind::Hotel);
        let width = city.world.terrain().grid.width;
        let (x, y) = (at % width, at / width);
        let road = city.roads().cells().iter().position(Option::is_some);
        let road = road.unwrap();
        let good = serde_json::to_value(city.saved()).unwrap();
        let load = |buildings: serde_json::Value, collected: f64| {
            let mut save = good.clone();
            save["hotels"] = serde_json::json!({ "buildings": buildings, "collected": collected });
            City::load(&serde_json::to_vec(&save).unwrap()).is_ok()
        };
        let hotel = |x: usize, y: usize, guests: [u32; 2]| serde_json::json!({ "x": x, "y": y, "kind": "hotel", "guests": guests });
        assert!(load(serde_json::json!([hotel(x, y, [20, 20])]), 5.0));
        for (buildings, collected) in [
            (serde_json::json!([hotel(x, y, [20, 21])]), 5.0),
            (serde_json::json!([hotel(x, y, [u32::MAX, u32::MAX])]), 5.0),
            (serde_json::json!([hotel(x, y, [1, 1])]), -1.0),
            (
                serde_json::json!([hotel(x, y, [1, 1]), hotel(x, y, [1, 1])]),
                0.0,
            ),
            (
                serde_json::json!([hotel(road % width, road / width, [0, 0])]),
                0.0,
            ),
            (serde_json::json!([hotel(9_999, 0, [0, 0])]), 0.0),
            (
                serde_json::json!([{ "x": x, "y": y, "kind": "motel", "guests": [0, 0] }]),
                0.0,
            ),
        ] {
            assert!(
                !load(buildings.clone(), collected),
                "{buildings} {collected}"
            );
        }
    }
}
