//! What must be so in every city between two ticks. Tests check it while they play; the game
//! itself does not. A city that breaks one of these has an error in its rules, whatever its
//! panels say.

use std::collections::BTreeMap;
use std::fmt;

use prism_domain::buildings::{BuildingStatus, LotBuildingStatus};

use crate::city::City;
use crate::economy::Economy;
use crate::economy::sector_books::adds_up;
use crate::household_books::Party;
use crate::people::{Ages, Job};
use crate::transit::passengers::weight;

/// Units of goods. Many sums of fractions differ by more than one.
const GOODS_TOLERANCE: f64 = 1e-6;

/// Something that must be so and is not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Violation {
    /// The same for all of a kind.
    pub invariant: &'static str,
    /// What is wrong, with the numbers.
    pub detail: String,
}

impl fmt::Display for Violation {
    fn fmt(&self, to: &mut fmt::Formatter) -> fmt::Result {
        write!(to, "{}: {}", self.invariant, self.detail)
    }
}

pub const BUILDINGS: &str = "what stands on a lot is what was built there";
pub const PEOPLE: &str = "everyone is counted once";
pub const HOMES: &str = "people live in homes that stand";
pub const ROOM: &str = "homes have no more people than room";
pub const HOUSEHOLD_MONEY: &str = "money of households has two sides";
pub const FIRM_MONEY: &str = "money of firms has two sides";
pub const SECTORS: &str = "what sectors have is what came without what went";
pub const TREASURY: &str = "the cash book of the city adds up";
pub const ROAD_APPROPRIATION: &str = "road construction does not exceed its budget";
pub const GOODS: &str = "goods only appear and vanish at work";
pub const SHIPMENTS: &str = "each truck carries what was ordered";
pub const JOBS: &str = "firms have no more workers than jobs";
pub const WORKERS: &str = "people work at firms that are open";
pub const FEATURES: &str = "features are as they can be";
pub const RIDERS: &str = "vehicles have no more riders than places";

/// Checks a city again and again. It remembers what it needs to compare two ticks.
#[derive(Clone, Debug, Default)]
pub struct Checker {
    /// The last tick, and the goods that there were then. See `Economy::goods_accounted`.
    goods: Option<(u64, f64)>,
    /// Where the cash book does not add up. Old saves can have some, but there must be no
    /// new ones.
    mistakes: Option<usize>,
}

impl Checker {
    /// What is wrong now. Ask after every tick, and after every edit: goods are compared from
    /// one tick to the next, and edits may change them.
    pub fn check(&mut self, city: &City) -> Vec<Violation> {
        let mut found = violations(city);
        let goods = city.economy().goods_accounted();
        let last = self.goods.replace((city.tick, goods));
        if let Some((tick, before)) = last
            && city.tick == tick + 1
            && !Economy::changes_goods(city.tick)
            && (goods - before).abs() > GOODS_TOLERANCE * before.abs().max(1.0)
        {
            found.push(Violation {
                invariant: GOODS,
                detail: format!("{before} units at tick {tick}, and {goods} after it"),
            });
        }
        let audit = city.treasury.audit();
        let is_open = audit.closing().is_some_and(|it| it != audit.balance);
        let mistakes = audit.mistakes() + usize::from(is_open);
        let known = self.mistakes.replace(mistakes).unwrap_or(mistakes);
        if mistakes > known {
            found.push(Violation {
                invariant: TREASURY,
                detail: format!("{} new mistakes", mistakes - known),
            });
        }
        found
    }
}

/// What is wrong in a city, in the order of the invariants above. Usually nothing.
pub fn violations(city: &City) -> Vec<Violation> {
    let mut found = Vec::new();
    let mut must = |invariant, is_so: bool, detail: &dyn Fn() -> String| {
        if !is_so {
            let detail = detail();
            found.push(Violation { invariant, detail });
        }
    };
    buildings(city, &mut must);
    people(city, &mut must);
    room(city, &mut must);
    workers(city, &mut must);
    money(city, &mut must);
    if let Some(cap) = city.treasury.saved_road_appropriation() {
        must(ROAD_APPROPRIATION, cap.is_valid_at(city.tick), &|| {
            format!(
                "{} cents paid from a {} cent allowance in period {} at tick {}",
                cap.spent_cents, cap.limit_cents, cap.period, city.tick
            )
        });
    }
    firms(city, &mut must);
    riders(city, &mut must);
    let impossible = city.impossible_feature();
    must(FEATURES, impossible.is_none(), &|| {
        impossible.unwrap_or_default().into()
    });
    found
}

type Must<'a> = &'a mut dyn FnMut(&'static str, bool, &dyn Fn() -> String);

fn buildings(city: &City, must: Must) {
    let buildings = city.buildings();
    if buildings.is_unsettled() {
        return;
    }
    let width = city.world.terrain().grid.width;
    must(BUILDINGS, buildings.are_found(width), &|| {
        "a new search finds buildings elsewhere".into()
    });
    for (&cell, &position) in buildings.by_cell() {
        let (built, standing) = (&buildings.on_lots()[&cell], &buildings.standing()[position]);
        let is_so = built.construction_started_tick == standing.year_built
            && (built.status == LotBuildingStatus::Construction)
                == (standing.status == BuildingStatus::Construction);
        must(BUILDINGS, is_so, &|| {
            let (began, year, status) = (
                built.construction_started_tick,
                standing.year_built,
                standing.status,
            );
            format!("cell {cell} got one at tick {began}, but {status:?} from {year} stands")
        });
    }
}

fn people(city: &City, must: Must) {
    let households = city.households();
    let mut numbers = Vec::new();
    for household in households.all() {
        numbers.extend(household.members.iter().map(|it| it.number));
        let ages = Ages::of(&household.members, households.today());
        must(PEOPLE, household.ages == ages, &|| {
            let known = household.ages;
            format!("household {} has {ages:?}, not {known:?}", household.number)
        });
    }
    let members = numbers.len();
    must(PEOPLE, members as f64 == households.people(), &|| {
        format!("{members} members, and {} people", households.people())
    });
    numbers.sort_unstable();
    numbers.dedup();
    must(PEOPLE, numbers.len() == members, &|| {
        format!("{members} members have {} numbers", numbers.len())
    });

    must(PEOPLE, households.are_counted_right(), &|| {
        "a new count of who lives where differs from the kept one".into()
    });

    let mut living: BTreeMap<usize, usize> = BTreeMap::new();
    let mut homeless = 0;
    for household in households.all() {
        let count = household.members.len();
        match household.home() {
            Some(home) => *living.entry(home.address.cell).or_default() += count,
            None => homeless += count,
        }
    }
    must(PEOPLE, homeless as f64 == households.homeless(), &|| {
        format!(
            "{homeless} without a home, and not {}",
            households.homeless()
        )
    });
    for (cell, count) in living {
        let building = city.buildings().on_lots().get(&cell);
        let is_home = building.is_some_and(|it| {
            it.status == LotBuildingStatus::Occupied && it.definition.has_homes()
        });
        must(HOMES, is_home, &|| {
            format!("{count} people live at cell {cell}")
        });
    }
}

fn room(city: &City, must: Must) {
    let mut living: BTreeMap<_, f64> = BTreeMap::new();
    for (home, people) in city.households().housed() {
        *living.entry((home.address, home.tenure)).or_default() += people;
    }
    for ((address, tenure), people) in living {
        let offer = city.market().offer(address, tenure);
        let room = offer.map_or(0.0, |it| it.capacity);
        must(ROOM, people <= room, &|| {
            let cell = address.cell;
            format!("{people} people have {tenure:?} homes for {room} at cell {cell}")
        });
    }
}

fn workers(city: &City, must: Must) {
    let mut staff: BTreeMap<u64, u32> = BTreeMap::new();
    let members = city.households().all().flat_map(|it| it.members.iter());
    for person in members {
        if let Some(Job::Firm(number)) = person.job {
            *staff.entry(number).or_default() += 1;
        }
    }
    let firms = city.economy().firms().map(|it| (it.number.get(), it));
    let firms: BTreeMap<_, _> = firms.collect();
    for (number, count) in staff {
        let firm = firms.get(&number).filter(|it| it.is_open());
        let jobs = firm.map_or(0, |it| it.job_capacity);
        must(WORKERS, count <= jobs, &|| {
            format!("{count} people work at firm {number}, which has {jobs} jobs")
        });
    }
}

fn money(city: &City, must: Must) {
    let households = city.households();
    let books = households.books();
    must(HOUSEHOLD_MONEY, books.sum() == 0, &|| {
        format!("all books add up to {} cents", books.sum())
    });
    let (has, booked) = (households.wealth(), books.balance(Party::Households));
    must(HOUSEHOLD_MONEY, has == booked, &|| {
        format!("households have {has} cents, and {booked} in the books")
    });
    let sum = city.economy().money();
    must(FIRM_MONEY, sum == 0, &|| {
        format!("all accounts add up to {sum} cents")
    });
}

fn firms(city: &City, must: Must) {
    let economy = city.economy();
    for (sector, book) in economy.open_books() {
        must(SECTORS, adds_up(&book), &|| format!("{sector:?}: {book:?}"));
    }
    must(SHIPMENTS, economy.are_shipments_right(), &|| {
        "a truck and its order do not fit".to_owned()
    });
    for firm in economy.firms() {
        let (filled, jobs) = (firm.filled_jobs, firm.job_capacity);
        must(JOBS, filled <= jobs, &|| {
            format!(
                "firm {} has {filled} workers for {jobs} jobs",
                firm.number.get()
            )
        });
        let amounts = firm.stocks.0.iter().flatten();
        for stock in amounts {
            let on_hand = stock.on_hand;
            must(GOODS, on_hand.is_finite() && on_hand >= 0.0, &|| {
                format!("firm {} has {on_hand} units", firm.number.get())
            });
        }
    }
}

fn riders(city: &City, must: Must) {
    for (number, vehicle) in city.transit().vehicles() {
        let (riders, places) = (weight(&vehicle.onboard), vehicle.capacity);
        must(RIDERS, riders <= places as f64 + GOODS_TOLERANCE, &|| {
            format!(
                "vehicle {} has {riders} riders for {places} places",
                number.get()
            )
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cities_that_live_break_nothing() {
        let mut city = City::living().ok().unwrap();
        let mut checker = Checker::default();
        for _ in 0..700 {
            city.step().unwrap();
            assert_eq!(checker.check(&city), []);
        }
    }

    #[test]
    fn invariant_checker_catches_planted_conservation_violation() {
        let mut city = City::living().ok().unwrap();
        let mut checker = Checker::default();
        for _ in 0..601 {
            city.step().unwrap();
        }
        let named = |found: Vec<Violation>| -> Vec<_> {
            found.into_iter().map(|it| it.invariant).collect()
        };
        assert_eq!(named(checker.check(&city)), Vec::<&str>::new());
        city.step().unwrap();
        city.economy_mut().plant_goods(5.0);
        assert_eq!(named(checker.check(&city)), [SECTORS, GOODS]);
        // They stay too many for the books of their sector.
        city.step().unwrap();
        assert_eq!(named(checker.check(&city)), [SECTORS]);
        city.households_mut().plant_savings(1);
        assert_eq!(named(checker.check(&city)), [HOUSEHOLD_MONEY, SECTORS]);
    }

    #[test]
    fn who_works_in_a_building_that_is_torn_down_has_no_job() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..601 {
            city.step().unwrap();
        }
        let firms = city.economy().firms();
        let staffed = firms.filter(|it| it.is_open() && it.filled_jobs > 0);
        let (firm, cell) = staffed.map(|it| (it.number.get(), it.cell)).next().unwrap();
        let staff = |city: &City| {
            let households = city.households().all();
            let people = households.flat_map(|it| it.members.iter());
            let staff = people.filter(|it| it.job == Some(Job::Firm(firm)));
            staff.count()
        };
        assert!(staff(&city) > 0);

        city.tear_down(cell).unwrap();
        assert_eq!(staff(&city), 0);
        assert_eq!(violations(&city), []);
    }
}
