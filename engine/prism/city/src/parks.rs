//! Parks that players build, and what they are worth to those who live near them.
//!
//! People walk to a park along the streets. Those who live near more than one spread over
//! them, and a park with more visitors than it has room for is worth less to each. Weather and
//! visitors wear it down, and a worn park is worth less, too.

use crate::Invalid;
use std::collections::{BTreeMap, VecDeque};

use prism_domain::compat::city_save::{SavedPark, SavedParkKind};
use prism_world::js_math::clamp01;
use prism_world::world::World;

use crate::coverage::Streets;
use crate::roads::Roads;
use crate::zones::Zones;

/// In the order of the toolbar.
pub const PARKS: [ParkKind; 3] = [
    ParkKind::PocketPark,
    ParkKind::Playground,
    ParkKind::SportsCourt,
];

/// How much weather wears down each park in a month.
const WEAR_BY_WEATHER: f64 = 0.01;
/// What as many visitors as it has room for add. More of them add more.
const WEAR_BY_VISITORS: f64 = 0.02;
/// However crowded it is, it gets no more visitors than so many times its room.
const MOST_CROWDED: f64 = 2.0;
/// The share of its worth that a park loses by the time it is worn out.
const LOST_TO_WEAR: f64 = 0.6;
/// From here on, the city can renew it.
const WORN: f64 = 0.2;
/// What it costs to renew a park that is worn out, as a share of a new one.
const RENEWAL_SHARE: f64 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ParkKind {
    PocketPark,
    Playground,
    SportsCourt,
}

/// What a kind of park costs and does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParkType {
    pub label: &'static str,
    pub construction_cost: f64,
    /// Each month.
    pub operating_cost: f64,
    /// How many road cells people walk at most.
    pub reach: usize,
    /// Residents nearby that it has room for.
    pub capacity: f64,
    /// What it is worth to them while there is room, from 0 to 1. Several parks add up.
    pub worth: f64,
}

impl ParkKind {
    pub fn definition(self) -> ParkType {
        match self {
            Self::PocketPark => ParkType {
                label: "Pocket Park",
                construction_cost: 4_000.0,
                operating_cost: 30.0,
                reach: 6,
                capacity: 120.0,
                worth: 0.4,
            },
            Self::Playground => ParkType {
                label: "Playground",
                construction_cost: 7_000.0,
                operating_cost: 55.0,
                reach: 9,
                capacity: 240.0,
                worth: 0.5,
            },
            Self::SportsCourt => ParkType {
                label: "Sports Court",
                construction_cost: 11_000.0,
                operating_cost: 80.0,
                reach: 13,
                capacity: 420.0,
                worth: 0.5,
            },
        }
    }
}

impl From<SavedParkKind> for ParkKind {
    fn from(saved: SavedParkKind) -> Self {
        match saved {
            SavedParkKind::PocketPark => Self::PocketPark,
            SavedParkKind::Playground => Self::Playground,
            SavedParkKind::SportsCourt => Self::SportsCourt,
        }
    }
}

impl From<ParkKind> for SavedParkKind {
    fn from(kind: ParkKind) -> Self {
        match kind {
            ParkKind::PocketPark => Self::PocketPark,
            ParkKind::Playground => Self::Playground,
            ParkKind::SportsCourt => Self::SportsCourt,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Park {
    kind: ParkKind,
    /// From 0 to 1.
    wear: f64,
}

/// A park that is worn enough to be renewed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WornPark {
    pub cell: usize,
    pub kind: ParkKind,
    /// In percent.
    pub condition: f64,
    pub cost: f64,
}

/// All parks, by cell.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Parks {
    by_cell: BTreeMap<usize, Park>,
}

impl Parks {
    /// `is_taken` tells where something else stands.
    pub fn load(
        saved: &[SavedPark],
        world: &World,
        roads: &Roads,
        zones: &Zones,
        is_taken: impl Fn(usize) -> bool,
    ) -> Result<Self, Invalid> {
        let mut parks = Self::default();
        for park in saved {
            let cell = world
                .buildable_cell(park.x, park.y)
                .filter(|&cell| roads.cells()[cell].is_none() && zones.cells()[cell].is_none())
                .filter(|&cell| !is_taken(cell))
                .ok_or(Invalid("parks"))?;
            let wear = park.wear.unwrap_or(0.0);
            if !(0.0..=1.0).contains(&wear) || park.wear == Some(0.0) {
                return Err(Invalid("parks"));
            }
            let kind = park.kind.into();
            if parks.by_cell.insert(cell, Park { kind, wear }).is_some() {
                return Err(Invalid("parks"));
            }
        }
        Ok(parks)
    }

    /// `None` if there are no parks, so that such a save is as it was before there were any.
    pub fn saved(&self, width: usize) -> Option<Vec<SavedPark>> {
        let park = |(&cell, park): (&usize, &Park)| SavedPark {
            x: (cell % width) as f64,
            y: (cell / width) as f64,
            kind: park.kind.into(),
            wear: (park.wear > 0.0).then_some(park.wear),
        };
        (!self.by_cell.is_empty()).then(|| self.by_cell.iter().map(park).collect())
    }

    /// Whether the cell is free is for the caller to check.
    pub fn add(&mut self, kind: ParkKind, cell: usize) {
        self.by_cell.insert(cell, Park { kind, wear: 0.0 });
    }

    pub fn remove(&mut self, cell: usize) -> Option<ParkKind> {
        self.by_cell.remove(&cell).map(|it| it.kind)
    }

    pub fn at(&self, cell: usize) -> Option<ParkKind> {
        self.by_cell.get(&cell).map(|it| it.kind)
    }

    /// From 0 to 1, and 0 where no park is.
    pub fn wear(&self, cell: usize) -> f64 {
        self.by_cell.get(&cell).map_or(0.0, |it| it.wear)
    }

    /// The park in a cell, if it is worn enough to be renewed.
    pub fn worn_at(&self, cell: usize) -> Option<WornPark> {
        let park = self.by_cell.get(&cell).filter(|it| it.wear >= WORN)?;
        let price = park.kind.definition().construction_cost * RENEWAL_SHARE;
        Some(WornPark {
            cell,
            kind: park.kind,
            condition: (1.0 - park.wear) * 100.0,
            cost: (price * park.wear).round(),
        })
    }

    pub(crate) fn renew(&mut self, cell: usize) {
        if let Some(park) = self.by_cell.get_mut(&cell) {
            park.wear = 0.0;
        }
    }

    /// Wears down a park at once, if there is one.
    pub(crate) fn damage(&mut self, cell: usize, more: f64) {
        if let Some(park) = self.by_cell.get_mut(&cell) {
            park.wear = clamp01(park.wear + more);
        }
    }

    /// What a month does to all parks. `use_by_programs` says how much more visitors use them.
    pub(crate) fn wear_down(&mut self, uses: &[ParkUse], use_by_programs: f64) {
        for it in uses {
            if let Some(park) = self.by_cell.get_mut(&it.cell) {
                let crowd = it.visitors / park.kind.definition().capacity;
                let more =
                    WEAR_BY_WEATHER + WEAR_BY_VISITORS * use_by_programs * crowd.min(MOST_CROWDED);
                park.wear = clamp01(park.wear + more);
            }
        }
    }

    /// In the order of the cells.
    pub fn list(&self) -> impl Iterator<Item = (usize, ParkKind)> {
        self.by_cell.iter().map(|(&cell, park)| (cell, park.kind))
    }

    /// What all parks cost each month.
    pub fn operating_cost(&self) -> f64 {
        self.list()
            .map(|(_, it)| it.definition().operating_cost)
            .sum()
    }
}

/// How a park is used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParkUse {
    pub cell: usize,
    pub kind: ParkKind,
    /// People who come here, some of whom also go to other parks.
    pub visitors: f64,
    /// Those of them who stay in hotels.
    pub guests: f64,
    /// What it is worth to them now, from 0 to 1.
    pub worth: f64,
}

/// Who can walk to which parks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParkAccess {
    parks: Vec<ParkUse>,
    /// For each junction near parks, their positions in the list.
    near: BTreeMap<usize, Vec<usize>>,
    /// Residents who can walk to a park.
    served: f64,
    /// The share of all residents that parks serve, by what those are worth to them.
    share: f64,
}

impl ParkAccess {
    /// `residents` has how many live in each cell, in a fixed order. `upkeep` is the share
    /// of the bills that the city pays: parks that nobody looks after are worth less.
    /// `programs` says how much more they are worth with what the city offers there.
    /// `guests` are those who stay in the hotels. They take room, but parks do not serve them.
    pub fn of(
        parks: &Parks,
        streets: Streets,
        residents: &[(usize, f64)],
        guests: &[(usize, f64)],
        (upkeep, programs): (f64, f64),
    ) -> Self {
        let mut access = Self::default();
        if parks.by_cell.is_empty() {
            return access;
        }
        for (at, (cell, kind)) in parks.list().enumerate() {
            for junction in within(streets, cell, kind.definition().reach) {
                access.near.entry(junction).or_default().push(at);
            }
            access.parks.push(ParkUse {
                cell,
                kind,
                visitors: 0.0,
                guests: 0.0,
                worth: 0.0,
            });
        }
        for &(home, count) in residents {
            let near = access.near_to(streets, home);
            if !near.is_empty() {
                access.served += count;
            }
            for &at in &near {
                access.parks[at].visitors += count / near.len() as f64;
            }
        }
        for &(hotel, count) in guests {
            let near = access.near_to(streets, hotel);
            for &at in &near {
                let share = count / near.len() as f64;
                access.parks[at].visitors += share;
                access.parks[at].guests += share;
            }
        }
        for park in &mut access.parks {
            let definition = park.kind.definition();
            let room = if park.visitors > definition.capacity {
                definition.capacity / park.visitors
            } else {
                1.0
            };
            let left = 1.0 - LOST_TO_WEAR * parks.wear(park.cell);
            park.worth = definition.worth * programs * room * clamp01(upkeep) * left;
        }
        let (all, pleased) = residents.iter().fold((0.0, 0.0), |sums, &(home, count)| {
            let worth = access.worth_at(streets, home);
            (sums.0 + count, sums.1 + count * worth)
        });
        if all > 0.0 {
            access.share = pleased / all;
        }
        access
    }

    /// The parks that people beside a cell can walk to, by their positions in the list.
    fn near_to(&self, streets: Streets, cell: usize) -> Vec<usize> {
        let doors = streets.doors(cell);
        let near = doors.iter().filter_map(|door| self.near.get(door));
        let mut near: Vec<_> = near.flatten().copied().collect();
        near.sort_unstable();
        near.dedup();
        near
    }

    /// What the parks nearby are worth to people in a cell, from 0 to 1.
    pub fn worth_at(&self, streets: Streets, cell: usize) -> f64 {
        if self.parks.is_empty() {
            return 0.0;
        }
        let near = self.near_to(streets, cell);
        clamp01(near.iter().map(|&at| self.parks[at].worth).sum())
    }

    /// The parks that people in a cell can walk to.
    pub fn parks_near(&self, streets: Streets, cell: usize) -> Vec<ParkUse> {
        let near = self.near_to(streets, cell);
        near.into_iter().map(|at| self.parks[at]).collect()
    }

    /// In the order of their cells.
    pub fn list(&self) -> &[ParkUse] {
        &self.parks
    }

    pub fn served(&self) -> f64 {
        self.served
    }

    pub fn share(&self) -> f64 {
        self.share
    }
}

/// The junctions that are at most so many road cells from something beside the road.
pub(crate) fn within(streets: Streets, cell: usize, reach: usize) -> Vec<usize> {
    let network = streets.network;
    let mut steps = BTreeMap::new();
    let mut next = VecDeque::new();
    for door in streets.doors(cell) {
        steps.insert(door, 1);
        next.push_back(door);
    }
    while let Some(junction) = next.pop_front() {
        let step = steps[&junction] + 1;
        if step > reach {
            continue;
        }
        for &way in network.leaving(junction) {
            let to = network.carriageways()[way].to;
            steps.entry(to).or_insert_with(|| {
                next.push_back(to);
                step
            });
        }
    }
    steps.into_keys().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::{City, Cleared, PlaceRefusal};
    use crate::roads::RoadKind;
    use crate::utilities::UtilityKind;
    use crate::zones::{ZoneKind, Zoning};
    use prism_world::terrain_generator::Preset;

    const WIDTH: usize = 40;
    const ROAD: usize = 12;

    /// A road across a plain, with parks on demand on its south side.
    fn plain() -> City {
        let world = World::generate(6060, WIDTH, 24, 30.0, Preset::Plain).unwrap();
        let mut city = City::found(&world, 2e6).ok().unwrap();
        let road: Vec<_> = (0..WIDTH).map(|x| (x as f64, ROAD as f64)).collect();
        city.build_road(&road, RoadKind::Collector).unwrap();
        city
    }

    fn cell(x: usize, y: usize) -> usize {
        y * WIDTH + x
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    /// A town with homes on the north side.
    fn town() -> City {
        let mut city = plain();
        let homes: Vec<_> = (4..15).map(|x| (x as f64, 11.0)).collect();
        assert_eq!(city.paint_zone(&homes, Zoning::Residential), Ok(11));
        let shops: Vec<_> = (20..34).map(|x| (x as f64, 11.0)).collect();
        assert_eq!(city.paint_zone(&shops, Zoning::Commercial), Ok(14));
        for (x, kind) in [
            (20.0, UtilityKind::Power),
            (22.0, UtilityKind::Power),
            (24.0, UtilityKind::Water),
            (26.0, UtilityKind::Water),
            (28.0, UtilityKind::Landfill),
        ] {
            city.place_utility(kind, x, 13.0).unwrap();
        }
        for _ in 0..1_500 {
            city.step().unwrap();
        }
        assert!(city.population() > 20.0, "{}", city.population());
        city
    }

    fn worth(parks: &Parks, city: &City, homes: &[(usize, f64)], at: usize) -> f64 {
        ParkAccess::of(parks, city.streets(), homes, &[], (1.0, 1.0)).worth_at(city.streets(), at)
    }

    #[test]
    fn people_walk_only_so_far_and_only_along_streets() {
        let city = plain();
        let mut parks = Parks::default();
        parks.add(ParkKind::PocketPark, cell(10, 13));
        let reach = ParkKind::PocketPark.definition().reach;
        let last = cell(10 + reach - 1, 11);
        assert_eq!(worth(&parks, &city, &[], last), 0.4);
        assert_eq!(worth(&parks, &city, &[], last + 1), 0.0);
        // Close by, but not beside a street.
        assert_eq!(worth(&parks, &city, &[], cell(10, 14)), 0.0);
    }

    #[test]
    fn guests_of_hotels_take_room_but_are_not_served() {
        let city = plain();
        let mut parks = Parks::default();
        parks.add(ParkKind::PocketPark, cell(10, 13));
        let of = |guests: f64| {
            let (homes, hotels) = ([(cell(8, 11), 60.0)], [(cell(9, 11), guests)]);
            ParkAccess::of(&parks, city.streets(), &homes, &hotels, (1.0, 1.0))
        };
        let (quiet, busy) = (of(60.0), of(180.0));
        assert_eq!([quiet.share(), busy.share()], [0.4, 0.2]);
        assert_eq!([quiet.served(), busy.served()], [60.0; 2]);
        let park = busy.list()[0];
        assert_eq!((park.visitors, park.guests), (240.0, 180.0));
        // They wear it down, too.
        let mut worn = [parks.clone(), parks.clone()];
        worn[0].wear_down(quiet.list(), 1.0);
        worn[1].wear_down(busy.list(), 1.0);
        assert!(worn[0].wear(cell(10, 13)) < worn[1].wear(cell(10, 13)));
    }

    #[test]
    fn a_crowded_park_is_worth_less_until_there_is_another() {
        let city = plain();
        let mut parks = Parks::default();
        parks.add(ParkKind::PocketPark, cell(10, 13));
        let homes = [(cell(8, 11), 180.0), (cell(9, 11), 60.0)];
        assert_eq!(worth(&parks, &city, &homes, cell(9, 11)), 0.2);
        parks.add(ParkKind::PocketPark, cell(11, 13));
        assert_eq!(worth(&parks, &city, &homes, cell(9, 11)), 0.8);
        let access = ParkAccess::of(&parks, city.streets(), &homes, &[], (1.0, 1.0));
        let visitors = access.list().iter().map(|it| it.visitors);
        assert_eq!(visitors.sum::<f64>(), 240.0, "nobody is counted twice");
        assert_eq!(access.served(), 240.0);
        assert_eq!(access.share(), 0.8);
    }

    #[test]
    fn parks_without_upkeep_are_worth_less() {
        let city = plain();
        let mut parks = Parks::default();
        parks.add(ParkKind::Playground, cell(10, 13));
        let access = ParkAccess::of(&parks, city.streets(), &[], &[], (0.5, 1.0));
        assert_eq!(access.worth_at(city.streets(), cell(9, 11)), 0.25);
    }

    #[test]
    fn a_worn_park_is_worth_less_and_visitors_wear_it_faster() {
        let city = plain();
        let mut parks = Parks::default();
        parks.add(ParkKind::PocketPark, cell(10, 13));
        parks.add(ParkKind::PocketPark, cell(30, 13));
        let homes = [(cell(9, 11), 60.0)];
        let month = |parks: &mut Parks| {
            let access = ParkAccess::of(parks, city.streets(), &homes, &[], (1.0, 1.0));
            parks.wear_down(access.list(), 1.0);
        };
        month(&mut parks);
        assert_eq!(parks.wear(cell(10, 13)), 0.02, "half full");
        assert_eq!(parks.wear(cell(30, 13)), 0.01, "nobody comes");
        assert_eq!(parks.worn_at(cell(10, 13)), None);
        for _ in 0..200 {
            month(&mut parks);
        }
        let worn = parks.worn_at(cell(10, 13)).unwrap();
        assert_eq!((worn.condition, worn.cost), (0.0, 2_400.0));
        let left = worth(&parks, &city, &homes, cell(9, 11));
        assert!((left - 0.4 * 0.4).abs() < 1e-9, "{left}");
        parks.renew(cell(10, 13));
        assert_eq!(worth(&parks, &city, &homes, cell(9, 11)), 0.4);
    }

    #[test]
    fn a_park_that_is_refused_changes_nothing() {
        let mut city = plain();
        city.paint_zone(&[(5.0, 11.0)], Zoning::Residential)
            .unwrap();
        city.place_park(ParkKind::PocketPark, 10.0, 13.0).unwrap();
        let before = save(&city);
        for (x, y, why) in [
            (5.0, 11.0, PlaceRefusal::Occupied),
            (10.0, 13.0, PlaceRefusal::Occupied),
            (5.0, 12.0, PlaceRefusal::OnRoad),
            (5.0, 20.0, PlaceRefusal::NoRoadBeside),
            (-1.0, 5.0, PlaceRefusal::Unbuildable),
        ] {
            let result = city.place_park(ParkKind::SportsCourt, x, y);
            assert_eq!(result, Err(why), "{x}, {y}");
        }
        let cash = city.treasury.balance();
        city.treasury.try_debit(cash - 10.0, "Test".into()).unwrap();
        let poor = save(&city);
        let result = city.place_park(ParkKind::SportsCourt, 20.0, 13.0);
        assert_eq!(result, Err(PlaceRefusal::InsufficientFunds));
        assert!(poor == save(&city));
        assert!(before != poor);
    }

    #[test]
    fn nothing_else_goes_where_a_park_is_until_it_is_cleared() {
        let mut city = plain();
        let at = cell(10, 13);
        let cash = city.treasury.balance();
        city.place_park(ParkKind::PocketPark, 10.0, 13.0).unwrap();
        assert_eq!(city.treasury.balance(), cash - 4_000.0);
        assert!(!city.can_be_zoned(at, Zoning::Residential));
        assert_eq!(city.paint_zone(&[(10.0, 13.0)], Zoning::Residential), Ok(0));
        assert!(
            city.place_utility(UtilityKind::Power, 10.0, 13.0).is_err(),
            "a park is there"
        );
        assert!(city.build_road(&[(10.0, 13.0)], RoadKind::Local).is_err());
        // The street is all that leads there.
        assert!(city.tear_down(cell(10, ROAD)).is_err());
        assert_eq!(city.tear_down(at), Ok(Cleared::Park(ParkKind::PocketPark)));
        assert!(city.parks().at(at).is_none());
        assert!(city.can_be_zoned(at, Zoning::Residential));
        assert!(city.saved().city.parks.is_none());
    }

    #[test]
    fn homes_near_a_park_rent_for_more_and_the_city_pays_for_it() {
        let mut with = town();
        let mut without = City::load(&save(&with)).ok().unwrap();
        let mut with_too = City::load(&save(&with)).ok().unwrap();
        for city in [&mut with, &mut with_too] {
            city.place_park(ParkKind::PocketPark, 5.0, 13.0).unwrap();
            city.place_park(ParkKind::SportsCourt, 7.0, 13.0).unwrap();
        }
        let lots = with.lots();
        let lot = lots.iter().find(|it| it.cell == cell(6, 11)).unwrap();
        let quality = |city: &City| {
            let leisure = city.leisure();
            city.lot_conditions(lot, 0.3, &leisure).neighborhood_quality
        };
        assert!(quality(&with) > quality(&without) + 0.1);
        for _ in 0..50 {
            with.step().unwrap();
            without.step().unwrap();
        }
        let settlement = with.last_settlement();
        assert_eq!(settlement.park_operating_cost, 110.0);
        assert_eq!(without.last_settlement().park_operating_cost, 0.0);
        assert!(
            settlement.facility_operating_cost
                >= without.last_settlement().facility_operating_cost + 110.0
        );
        let rent = |city: &City| {
            let sites = city.sites();
            let homes = sites
                .iter()
                .filter(|it| it.definition.zone == ZoneKind::Residential);
            let quotes = homes.filter_map(|it| {
                let address = crate::homes::Address::new(it.cell, WIDTH);
                let offer = city.market().offer(address, crate::homes::Tenure::Renter);
                offer.map(|offer| offer.monthly_cost)
            });
            quotes.sum::<f64>()
        };
        assert!(rent(&with) > rent(&without));
    }

    #[test]
    fn a_loaded_city_with_parks_goes_on_in_the_same_way() {
        let mut city = town();
        city.place_park(ParkKind::Playground, 5.0, 13.0).unwrap();
        city.place_park(ParkKind::SportsCourt, 9.0, 13.0).unwrap();
        for _ in 0..137 {
            city.step().unwrap();
        }
        let text = save(&city);
        let mut loaded = City::load(&text).ok().unwrap();
        assert!(text == save(&loaded));
        for _ in 0..150 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert!(save(&city) == save(&loaded));
    }

    #[test]
    fn saves_with_impossible_parks_are_refused() {
        let mut city = plain();
        city.paint_zone(&[(5.0, 11.0)], Zoning::Residential)
            .unwrap();
        city.place_utility(UtilityKind::Power, 20.0, 13.0).unwrap();
        city.place_park(ParkKind::PocketPark, 10.0, 13.0).unwrap();
        let good = serde_json::to_value(city.saved()).unwrap();
        let load = |parks: serde_json::Value| {
            let mut save = good.clone();
            save["parks"] = parks;
            City::load(&serde_json::to_vec(&save).unwrap())
        };
        let park = |x: f64, y: f64| serde_json::json!({ "x": x, "y": y, "kind": "playground" });
        assert!(load(serde_json::json!([park(10.0, 13.0)])).is_ok());
        for parks in [
            serde_json::json!([park(10.0, 13.0), park(10.0, 13.0)]),
            serde_json::json!([park(5.0, 11.0)]),
            serde_json::json!([park(5.0, 12.0)]),
            serde_json::json!([park(20.0, 13.0)]),
            serde_json::json!([park(99.0, 13.0)]),
            serde_json::json!([park(10.5, 13.0)]),
            serde_json::json!([{ "x": 10, "y": 13, "kind": "zoo" }]),
            serde_json::json!([{ "x": 10, "y": 13, "kind": "playground", "wear": 0 }]),
            serde_json::json!([{ "x": 10, "y": 13, "kind": "playground", "wear": 1.1 }]),
            serde_json::json!([{ "x": 10, "y": 13, "kind": "playground", "wear": null }]),
            serde_json::json!({}),
        ] {
            assert!(load(parks.clone()).is_err(), "{parks}");
        }
        let mut without = good.clone();
        without.as_object_mut().unwrap().remove("parks");
        let without = City::load(&serde_json::to_vec(&without).unwrap());
        assert_eq!(without.ok().unwrap().parks().list().count(), 0);
    }
}
