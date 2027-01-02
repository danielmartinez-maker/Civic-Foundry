//! Everything that happens in a tick.

use crate::Invalid;
use std::collections::HashSet;

use prism_domain::compat::city_save::SavedPolicy;
use prism_domain::error::P2AError;

use super::{City, CityInput, ClearRefusal, Cleared, Moves, RoundInput};
use crate::economy::EconomyInput;
use crate::ecs::Workers;
use crate::service_demand::People;
use crate::zones::ZoneKind;

/// Services are measured, developers build, renovations go on and water flows.
pub(super) const TICKS_PER_ROUND: u64 = 10;
/// The tick of a round in which developers look at lots. What they read is in saves, so a city
/// that was loaded since the round began goes on in the same way.
const MID_ROUND: u64 = 4;
/// The tick of a round in which services are measured.
const LATE_ROUND: u64 = 8;
/// The last tick of a round.
const END_OF_ROUND: u64 = 9;
/// The tick of a month in which people live their lives, between two rounds.
const MID_MONTH: u64 = 36;
/// Taxes, bills, moves, sales and what else happens in a month.
pub(crate) const TICKS_PER_MONTH: u64 = prism_domain::compat::city_save::MUNICIPAL_MONTH_TICKS;
/// The tick of a month for what can happen at any time in it. Few other systems run here.
pub(crate) const EARLY_MONTH: u64 = 16;
/// The tick of a month in which people move, as many as its end found out that want to.
pub(crate) const AFTER_MONTH: u64 = 6;
/// When only few other things happen.
const NEW_MONTH: u64 = 2;
const TICKS_PER_LAND_MARKET: u64 = 250;
/// Land is sold when nothing else that takes long happens, some time before the firms settle
/// their accounts and a month ends.
const LAND_MARKET_AT: u64 = 226;
/// Before that, as both take long, and also when little else happens.
const LAND_VALUES_AT: u64 = 182;

/// When a system runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    Tick,
    Round,
    /// Also in every round, but not in the tick of `Round`, so that no tick takes too long.
    MidRound,
    /// Also in every round, shortly before the tick of `Round`.
    LateRound,
    /// The same, right before it.
    EndOfRound,
    Month,
    /// Also once a month, but not in the tick of `Month`, so that no tick takes too long.
    MidMonth,
    /// Once a month as well, between two rounds.
    EarlyMonth,
    /// Shortly after a month has ended.
    AfterMonth,
    /// The same, a little earlier. What happens counts for the month that ended.
    NewMonth,
    /// Every year of the land market.
    LandMarket,
    /// Shortly before it.
    LandValues,
}

impl When {
    fn is_at(self, tick: u64) -> bool {
        let (every, at) = match self {
            Self::Tick => (1, 0),
            Self::Round => (TICKS_PER_ROUND, 0),
            Self::LateRound => (TICKS_PER_ROUND, LATE_ROUND),
            Self::EndOfRound => (TICKS_PER_ROUND, END_OF_ROUND),
            Self::MidRound => (TICKS_PER_ROUND, MID_ROUND),
            Self::Month => (TICKS_PER_MONTH, 0),
            Self::MidMonth => (TICKS_PER_MONTH, MID_MONTH),
            Self::EarlyMonth => (TICKS_PER_MONTH, EARLY_MONTH),
            Self::AfterMonth => (TICKS_PER_MONTH, AFTER_MONTH),
            Self::NewMonth => (TICKS_PER_MONTH, NEW_MONTH),
            Self::LandValues => (TICKS_PER_LAND_MARKET, LAND_VALUES_AT),
            Self::LandMarket => (TICKS_PER_LAND_MARKET, LAND_MARKET_AT),
        };
        tick % every == at
    }
}

/// A part of a tick.
pub struct System {
    /// For errors and measurements.
    pub name: &'static str,
    pub when: When,
    run: fn(&mut City, u64) -> Result<(), P2AError>,
}

/// What stopped a tick, and in which system.
#[derive(Clone, Debug, PartialEq)]
pub struct TickError {
    pub system: &'static str,
    pub reason: P2AError,
}

impl From<TickError> for P2AError {
    fn from(error: TickError) -> Self {
        error.reason
    }
}

trait Passed {
    fn passed(self) -> Result<(), P2AError>;
}

impl Passed for () {
    fn passed(self) -> Result<(), P2AError> {
        Ok(())
    }
}

impl Passed for Result<(), P2AError> {
    fn passed(self) -> Result<(), P2AError> {
        self
    }
}

macro_rules! systems {
    ($($when:ident $name:literal => |$city:ident, $tick:pat_param| $run:expr;)*) => {
        &[$(System {
            name: $name,
            when: When::$when,
            run: |$city, $tick| Passed::passed($run),
        }),*]
    };
}

impl City {
    /// All that happens in a tick, in this order. Many systems read what others just wrote,
    /// so another order is another game: `game/tests/futures.txt` notices it.
    pub const SYSTEMS: &[System] = systems! {
        Tick "protected buildings" => |city, tick| city.heritage.expire(tick);
        Tick "streets" => |city, tick| city.prepare_streets(tick);
        Tick "services" => |city, tick| {
            let unemployed = city.economy.employment().unemployed;
            city.run_services(tick, unemployed, city.population() as u64);
        };
        Tick "calls and crews" => |city, tick| city.step_field_services(tick);
        Tick "economy" => |city, tick| city.run_economy(tick, &city.economy_input());
        Tick "journeys and better ways" => |city, tick| city.step_travel(tick);
        Tick "traffic" => |city, tick| city.step_traffic(tick, &[], &HashSet::new());
        Tick "building sites" => |city, tick| city.advance_projects(tick);
        Round "power and water" => |city, _| {
            let consumers = city.consumers();
            city.rate_utilities(&consumers);
        };
        Round "needs for services" => |city, tick| city.run_service_round(tick, &city.round_input());
        LateRound "reach of services" => |city, tick| city.measure_services(tick, &city.round_input());
        EndOfRound "dirty air" => |city, _| city.pass_air();
        MidRound "nearness" => |city, tick| city.measure_nearness(tick);
        MidRound "developers" => |city, tick| city.build(tick, city.person_accessibility());
        MidRound "visitors" => |city, tick| city.host_visitors(tick);
        Month "budget" => |city, tick| {
            let [transit_cost, transit_fares] = city.settle_transit();
            let input = CityInput {
                person_accessibility: city.person_accessibility(),
                transit_cost,
                transit_fares,
            };
            city.run_city_round(tick, &input);
        };
        MidRound "renovations" => |city, tick| city.advance_renovations(tick);
        AfterMonth "moves" => |city, tick| city.run_moves(tick, city.person_accessibility());
        EarlyMonth "wear of buildings" => |city, tick| city.age_buildings(tick);
        EarlyMonth "wear of parks" => |city, _| city.wear_parks();
        Month "inspections" => |city, tick| city.inspect_buildings(tick);
        LandValues "values of land" => |city, tick| city.appraise_land(tick, city.person_accessibility());
        LandMarket "land market" => |city, tick| city.run_land_market(tick, city.person_accessibility());
        Month "property" => |city, tick| city.run_property_month(tick);
        Month "money of households" => |city, tick| city.settle_households(tick);
        MidMonth "births and deaths" => |city, tick| city.run_life_cycle(tick, city.graduates());
        NewMonth "leaving because of stress" => |city, tick| {
            // Nobody leaves for a month that never was.
            if tick > TICKS_PER_MONTH {
                city.leave_because_of_stress(tick - NEW_MONTH);
            }
        };
        NewMonth "incomes" => |city, tick| {
            if tick > TICKS_PER_MONTH {
                city.change_incomes(tick - NEW_MONTH, TICKS_PER_MONTH);
            }
            city.residents.recount(&city.households, &city.market);
            city.units = None;
        };
        MidMonth "illness and attendance" => |city, _| {
            // It takes long to find, and both ask for it.
            let stress = city.stress().1;
            city.follow_illness(&stress);
            city.follow_attendance(&stress);
        };
        Month "counselors" => |city, _| city.charge_for_counselors();
        Month "courts" => |city, _| city.follow_justice();
        Month "review of rules" => |city, tick| city.review_rules(tick);
        Month "poll" => |city, _| city.take_poll();
        // People read the papers before they vote.
        Month "newspapers" => |city, tick| city.print_newspapers(tick);
        Month "promises" => |city, _| city.review_promise();
        Month "elections" => |city, tick| city.hold_election(tick);
        Month "referendums" => |city, tick| city.hold_referendum(tick);
        Month "Market Street charter" => |city, tick| city.review_market_street(tick);
        EarlyMonth "goals" => |city, tick| city.review_goals(tick);
        Month "grants" => |city, tick| city.review_grants(tick);
        Month "petitions" => |city, tick| city.review_petitions(tick);
        Month "appeals of firms" => |city, tick| city.review_appeals(tick);
        Month "protests" => |city, tick| city.review_protests(tick);
        Month "opponents" => |city, tick| city.review_opponents(tick);
        Month "city hall" => |city, tick| {
            city.end_poll();
            city.review_city_hall(tick);
        };
        Round "water supply" => |city, _| city.supply_water();
        Month "dirty ground" => |city, _| city.wash_soil();
        Round "water charges" => |city, _| city.charge_for_water();
        Round "sewage charges" => |city, _| city.charge_for_sewage();
        Round "power for the region" => |city, _| city.hand_over_power();
        Round "batteries" => |city, _| city.use_batteries();
        Round "breakdowns" => |city, tick| city.check_utilities(tick);
        Round "earthquakes at utilities" => |city, tick| city.shake_utilities(tick);
        Round "flood repairs" => |city, _| city.repair_flood_damage();
        Round "reconstruction" => |city, _| city.rebuild();
        Round "building code" => |city, _| city.check_new_buildings();
        Round "stronger buildings" => |city, _| city.strengthen_buildings();
        Round "people hurt" => |city, tick| city.hurt_people(tick);
        Round "floods in buildings" => |city, _| city.soak_buildings();
        Round "floods and storms in parks" => |city, _| city.damage_parks();
        Round "earthquakes at buildings" => |city, tick| city.shake_buildings(tick);
        Tick "standing buildings" => |city, _| city.settle_buildings();
        // Births, deaths, evictions and income mobility can change residents after the market
        // round. This publishes the final count, without moving anyone again.
        Month "count of residents" => |city, _| {
            city.residents.recount(&city.households, &city.market);
            city.units = None;
        };
        Month "months of households" => |city, tick| city.households.end_month(tick);
        Month "difficulty" => |city, tick| city.start_next_level(tick);
        Tick "treasury" => |city, _| city.refill_treasury();
        Round "chronicle" => |city, tick| city.write_chronicle(tick);
    };

    /// Lets one tick pass. After an error, the city is between two ticks and must not be
    /// used any more.
    pub fn step(&mut self) -> Result<(), TickError> {
        self.step_watched(|_| {})
    }

    /// Who does the work from now on. The city becomes the same with any of them.
    pub fn set_workers(&mut self, workers: Workers) {
        self.cores = workers;
    }

    /// Like `step`. Tells `watch` which system comes next, to measure them.
    pub fn step_watched(&mut self, mut watch: impl FnMut(&'static str)) -> Result<(), TickError> {
        let tick = self.tick + 1;
        for System { name, when, run } in Self::SYSTEMS {
            if when.is_at(tick) {
                watch(name);
                run(self, tick).map_err(|reason| TickError {
                    system: name,
                    reason,
                })?;
            }
        }
        Ok(())
    }

    /// Bulldozes a cell between two ticks, as `clear`. Those who lose their home look for
    /// another at once.
    pub(super) fn do_tear_down(&mut self, cell: usize) -> Result<Cleared, ClearRefusal> {
        let building = self.buildings.on_lots().get(&cell);
        let had_homes = building.is_some_and(|it| it.definition.has_homes());
        let cleared = self.clear(cell)?;
        if had_homes && matches!(cleared, Cleared::Building(_)) {
            self.rehome(self.person_accessibility());
            self.review_homes(self.person_accessibility());
        }
        self.settle_buildings();
        Ok(cleared)
    }

    /// Changes the policy between two ticks. That changes what homes cost.
    pub(super) fn do_change_policy(&mut self, policy: SavedPolicy) -> Result<(), Invalid> {
        self.set_policy(policy)?;
        self.reprice_homes();
        Ok(())
    }

    /// Looks for homes again after something changed what they cost.
    pub(super) fn reprice_homes(&mut self) {
        self.appraise_homes(self.person_accessibility(), &self.leisure());
        self.settle_residents(Moves::IfNeeded);
        self.review_homes(self.person_accessibility());
    }

    /// How well people get around, from 0 to 1.
    pub(super) fn person_accessibility(&self) -> f64 {
        self.travel_report.person_accessibility
    }

    /// How many of those who study can graduate, from 0 to 1: as many as schools can teach
    /// well, and are there. Without pupils there are no schools to learn at.
    pub(super) fn graduates(&self) -> f64 {
        if self.schooling.pupils > 0.0 {
            self.schooling.quality
                * (self.school_attendance.present() + self.school_attendance.recovered())
        } else {
            0.0
        }
    }

    /// The share of the workforce with work.
    pub fn employment_rate(&self) -> f64 {
        let jobs = self.economy.employment();
        if jobs.workforce == 0 {
            1.0
        } else {
            f64::min(1.0, jobs.employed as f64 / jobs.workforce as f64)
        }
    }

    pub(super) fn economy_input(&self) -> EconomyInput {
        let rates = self.taxes.rates();
        EconomyInput {
            utility_ratio: self
                .supplied_to(|kind| kind.zone != ZoneKind::Residential)
                .least(),
            service_ratio: self.service_quality(ZoneKind::Residential),
            attendance: self.attendance(),
            person_accessibility: self.way_to_work(),
            tax_rate: (rates.commercial + rates.industrial) / 2.0,
            incomes: self.incomes(),
            emissions: self.emission_rules(),
        }
    }

    /// What services have to know.
    fn round_input(&self) -> RoundInput {
        let jobs = self.economy.employment();
        RoundInput {
            people: People {
                workforce: jobs.workforce as f64,
                unemployed: jobs.workforce.saturating_sub(jobs.employed) as f64,
            },
            elementary_pupils: (self.households.pupils().iter())
                .map(|(&cell, &pupils)| (cell, pupils))
                .collect(),
            water: {
                let supplied = self.supply.buildings.iter();
                supplied.map(|(&cell, it)| (cell, it.water)).collect()
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lines::LastFlow;

    #[test]
    fn systems_have_names_of_their_own_and_run_when_they_are_due() {
        let names: HashSet<_> = City::SYSTEMS.iter().map(|it| it.name).collect();
        assert_eq!(names.len(), City::SYSTEMS.len());
        let mut city = City::living().ok().unwrap();
        while !(city.tick + 1).is_multiple_of(TICKS_PER_ROUND) {
            let mut seen = Vec::new();
            city.step_watched(|name| seen.push(name)).unwrap();
            let due = City::SYSTEMS.iter().filter(|it| {
                it.when == When::Tick
                    || it.when == When::MidRound && city.tick % 10 == MID_ROUND
                    || it.when == When::LateRound && city.tick % 10 == LATE_ROUND
                    || it.when == When::EndOfRound && city.tick % 10 == END_OF_ROUND
                    || it.when == When::EarlyMonth && city.tick % 50 == EARLY_MONTH
                    || it.when == When::AfterMonth && city.tick % 50 == AFTER_MONTH
                    || it.when == When::NewMonth && city.tick % 50 == NEW_MONTH
            });
            assert_eq!(seen, due.map(|it| it.name).collect::<Vec<_>>());
        }
        let mut seen = HashSet::new();
        city.step_watched(|name| {
            seen.insert(name);
        })
        .unwrap();
        assert!(seen.contains("water supply"));
    }

    #[test]
    fn a_month_ends_with_what_services_knew_of_power_and_water() {
        let mut city = City::living().ok().unwrap();
        let mut compared = 0;
        for _ in 0..3 * TICKS_PER_MONTH {
            let tick = city.tick + 1;
            for System { name, when, run } in City::SYSTEMS {
                if !when.is_at(tick) {
                    continue;
                }
                if *name == "budget" {
                    compared += 1;
                    let mut again = city.clone();
                    let consumers = again.consumers();
                    again.last_water = LastFlow::default();
                    again.rate_utilities(&consumers);
                    let power = |city: &City| format!("{:?}", city.supply.power);
                    let water = |city: &City| format!("{:?}", city.supply.water);
                    assert_eq!(power(&city), power(&again));
                    assert_eq!(water(&city), water(&again));
                    for consumer in &consumers {
                        let of = |city: &City| {
                            format!("{:?}", city.supply.buildings.get(&consumer.cell))
                        };
                        assert_eq!(of(&city), of(&again));
                    }
                }
                run(&mut city, tick).unwrap();
            }
        }
        assert_eq!(compared, 3);
    }

    #[test]
    fn water_flows_as_planned_or_as_a_new_plan_says() {
        let mut city = City::living().ok().unwrap();
        let (mut known, mut new) = (0, 0);
        for _ in 0..12 * TICKS_PER_ROUND {
            let tick = city.tick + 1;
            for System { name, when, run } in City::SYSTEMS {
                if !when.is_at(tick) {
                    continue;
                }
                if *name == "water supply" {
                    let consumers = city.consumers();
                    let mut copy = city.clone();
                    if let Some(plan) = copy.known_water_plan(&consumers) {
                        copy.last_water = LastFlow::default();
                        assert_eq!(plan, copy.plan_water(&consumers));
                        known += 1;
                    } else {
                        new += 1;
                    }
                    // Whatever plants have now, an old plan does not count.
                    assert!(copy.water_plan.is_none());
                    let mut other = city.clone();
                    let mut fewer = consumers.clone();
                    fewer.pop();
                    assert_eq!(other.known_water_plan(&fewer), None);
                }
                run(&mut city, tick).unwrap();
            }
        }
        assert!(known >= 8, "{known} known, {new} new");
    }

    /// Births, illness and attendance at schools read much that was measured before.
    #[test]
    fn a_city_that_is_loaded_before_people_live_a_month_goes_on_the_same() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..400 {
            city.step().unwrap();
        }
        while city.tick % TICKS_PER_MONTH != MID_MONTH - 6 {
            city.step().unwrap();
        }
        for _ in 0..7 {
            let mut one = city.clone();
            let mut again = City::load(&serde_json::to_vec(&city.saved()).unwrap())
                .ok()
                .unwrap();
            for _ in 0..70 {
                one.step().unwrap();
                again.step().unwrap();
            }
            assert!(
                one.save_file() == again.save_file(),
                "from tick {}",
                city.tick
            );
            city.step().unwrap();
        }
    }

    /// Between its budget and the moves, prices of homes are older than what they come from.
    #[test]
    fn a_city_that_is_loaded_before_people_move_goes_on_the_same() {
        let mut city = City::living().ok().unwrap();
        while !(city.tick + 1).is_multiple_of(TICKS_PER_MONTH) {
            city.step().unwrap();
        }
        for _ in 0..AFTER_MONTH + 2 {
            let mut one = city.clone();
            let mut again = City::load(&serde_json::to_vec(&city.saved()).unwrap())
                .ok()
                .unwrap();
            for _ in 0..70 {
                one.step().unwrap();
                again.step().unwrap();
            }
            assert!(
                one.save_file() == again.save_file(),
                "from tick {}",
                city.tick
            );
            city.step().unwrap();
        }
    }

    #[test]
    fn land_markets_say_the_same_with_what_the_last_one_knew() {
        let mut city = City::living().ok().unwrap();
        let mut other = city.clone();
        for _ in 0..4 * TICKS_PER_LAND_MARKET {
            city.step().unwrap();
            other.rooms = std::sync::Arc::default();
            other.step().unwrap();
        }
        assert!(city.renewal().assembly_candidates == other.renewal().assembly_candidates);
        assert!(city.renewal().highest_best_use == other.renewal().highest_best_use);
        assert!(city.save_file() == other.save_file());
    }

    #[test]
    fn a_poll_says_the_same_until_it_ends() {
        let mut city = City::living().ok().unwrap();
        let mut compared = 0;
        for _ in 0..14 * TICKS_PER_MONTH {
            let tick = city.tick + 1;
            for System { name, when, run } in City::SYSTEMS {
                if !when.is_at(tick) {
                    continue;
                }
                run(&mut city, tick).unwrap();
                if city.poll.is_some() {
                    compared += 1;
                    let mut other = city.clone();
                    other.end_poll();
                    assert!(
                        city.public_opinion() == other.public_opinion(),
                        "after {name}"
                    );
                }
            }
            assert!(city.poll.is_none());
        }
        assert!(compared > 14 * 5, "{compared}");
    }

    #[test]
    fn long_work_of_a_month_is_not_all_in_one_tick() {
        let of = |name| City::SYSTEMS.iter().find(|it| it.name == name).unwrap();
        for name in ["births and deaths", "illness and attendance"] {
            let when = of(name).when;
            let ticks: Vec<_> = (1..=TICKS_PER_MONTH).filter(|&it| when.is_at(it)).collect();
            assert_eq!(ticks.len(), 1, "{name} is once a month");
            assert!(!When::Month.is_at(ticks[0]) && !When::Round.is_at(ticks[0]));
        }
        // Homes leave in all ticks that are odd.
        assert!(MID_ROUND.is_multiple_of(2));
        let mut before = 0;
        for name in ["values of land", "land market"] {
            let when = of(name).when;
            let ticks = (1..=TICKS_PER_LAND_MARKET).filter(|&it| when.is_at(it));
            let ticks: Vec<_> = ticks.collect();
            assert_eq!(
                ticks.len(),
                1,
                "{name} is once in {TICKS_PER_LAND_MARKET} ticks"
            );
            let others = [When::Month, When::MidMonth, When::Round, When::MidRound];
            assert!(!others.iter().any(|it| it.is_at(ticks[0])), "{name}");
            assert!(ticks[0].is_multiple_of(2) && ticks[0] > before);
            before = ticks[0];
        }
    }

    /// Much is only measured in rounds, and when a city is loaded.
    #[test]
    fn a_city_loaded_between_two_rounds_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..500 {
            city.step().unwrap();
        }
        for ticks in [1, 13, 11, 14, 17] {
            for _ in 0..ticks {
                city.step().unwrap();
            }
            let save = city.save_file().unwrap();
            let mut loaded = City::load(&save).ok().unwrap();
            let mut played = city.clone();
            for _ in 0..60 {
                loaded.step().unwrap();
                played.step().unwrap();
            }
            assert!(
                loaded.save_file() == played.save_file(),
                "from {}",
                city.tick
            );
        }
    }

    /// The page plays ticks on a thread, on a copy of the city that it shows.
    #[test]
    fn a_copy_plays_the_same_on_another_thread() {
        let mut city = City::living().ok().unwrap();
        let mut copy = city.clone();
        let copy = std::thread::spawn(move || {
            for _ in 0..120 {
                copy.step().unwrap();
            }
            copy
        });
        for _ in 0..120 {
            city.step().unwrap();
        }
        assert_eq!(copy.join().unwrap().save_file(), city.save_file());
    }

    #[test]
    fn tick_copies_share_the_map_until_a_road_edit() {
        use crate::network::TurnKind;

        let shown = City::living().ok().unwrap();
        let mut worker = shown.clone();
        worker.step().unwrap();
        assert!(std::ptr::eq(shown.parcels(), worker.parcels()));
        assert!(std::ptr::eq(shown.lots(), worker.lots()));
        assert!(std::ptr::eq(shown.network(), worker.network()));
        let standing = [&shown, &worker].map(|it| it.buildings().standing());
        let blocks = standing[0].blocks().len();
        assert!(blocks > 0);
        assert_eq!(standing[0].shared_blocks(standing[1]), blocks);
        // Who asks to change these in each tick, whether or not something changes, has all of
        // it copied in each tick.
        assert!(std::ptr::eq(shown.world.terrain(), worker.world.terrain()));
        assert!(std::ptr::eq(&*shown.roads, &*worker.roads));
        assert!(std::ptr::eq(&*shown.zones, &*worker.zones));
        assert!(std::ptr::eq(&*shown.market, &*worker.market));
        assert!(std::ptr::eq(&*shown.property, &*worker.property));
        assert!(std::ptr::eq(&*shown.pavement, &*worker.pavement));
        assert!(std::ptr::eq(&*shown.utilities, &*worker.utilities));
        assert!(std::ptr::eq(&*shown.supply, &*worker.supply));

        let turn = shown
            .network()
            .turns()
            .iter()
            .position(|turn| turn.kind == TurnKind::Left)
            .unwrap();
        let banned = shown.network().turns()[turn].closed_to_private_cars;
        assert!(worker.set_turn_ban(turn, !banned));
        assert_eq!(
            worker.network().turns()[turn].closed_to_private_cars,
            !banned
        );
        assert_eq!(shown.network().turns()[turn].closed_to_private_cars, banned);
    }

    #[test]
    fn through_turn_policy_round_trips_and_is_journaled() {
        use crate::network::TurnKind;

        let mut city = City::living().ok().expect("living city");
        let through = city
            .network()
            .turns()
            .iter()
            .position(|turn| turn.kind == TurnKind::Through)
            .unwrap();
        let before = city.saved();
        assert!(before.city.private_car_through_turn_bans.is_none());
        assert_eq!(city.set_through_turn_ban(through, true), Some(()));
        let saved = city.saved();
        let names = saved.city.private_car_through_turn_bans.as_ref().unwrap();
        assert_eq!(names.len(), 1);
        assert_eq!(
            saved.city.private_car_left_turn_bans,
            before.city.private_car_left_turn_bans
        );
        let mut loaded = City::load(&city.save_file().unwrap()).unwrap();
        assert_eq!(loaded.save_file(), city.save_file());
        city.step().unwrap();
        loaded.step().unwrap();
        assert_eq!(loaded.save_file(), city.save_file());
        let mut invalid = saved;
        let list = invalid.city.private_car_through_turn_bans.as_mut().unwrap();
        list.push(list[0].clone());
        assert!(City::load(&serde_json::to_vec(&invalid).unwrap()).is_err());
    }

    #[test]
    fn threads_can_share_a_city() {
        fn shared<T: Send + Sync>() {}
        shared::<City>();
    }

    #[test]
    fn housing_reports_count_the_current_residents_after_month_end() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..100 {
            city.step().unwrap();
            if city.tick.is_multiple_of(TICKS_PER_MONTH) {
                let residents = city.households();
                let report = city.residents().report();
                for band in &report.by_band {
                    let actual = residents
                        .housed()
                        .iter()
                        .filter(|(home, _)| home.band == band.band)
                        .map(|(_, amount)| amount)
                        .sum::<f64>();
                    assert!(
                        (actual - band.housed_residents).abs() < 1e-6,
                        "tick {} band {:?}: count {actual}, report {}",
                        city.tick,
                        band.band,
                        band.housed_residents
                    );
                }
                assert!(
                    (report.housed_residents - residents.housed().values().sum::<f64>()).abs()
                        < 1e-6
                );
                assert_eq!(report.unplaced_residents, residents.homeless());
                assert_eq!(report.population, city.population());
                let reloaded = City::load(&city.save_file().unwrap()).unwrap();
                for (before, after) in report
                    .by_band
                    .iter()
                    .zip(&reloaded.residents().report().by_band)
                {
                    assert_eq!(before.band, after.band);
                    assert!((before.housed_residents - after.housed_residents).abs() < 1e-6);
                }
            }
        }
    }
}
