//! How near each lot is to jobs and people, and what that means for it.

use super::City;
use super::tick::TICKS_PER_ROUND;
use crate::lots::Lot;
use crate::nearness::{Crowd, Nearness};
use crate::zones::ZoneKind;

/// With this many jobs nearby, homes are halfway to being in a center.
const MANY_JOBS: f64 = 500.0;
/// The same with people for shops and factories.
const MANY_PEOPLE: f64 = 1_000.0;

/// How near jobs are to most homes, and people to most workplaces. Shares are as in
/// [`Nearness`], and none if there are no homes or workplaces.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usual {
    pub jobs: Option<f64>,
    pub people: Option<f64>,
    /// How many there are in the whole city.
    pub all_jobs: f64,
    pub all_people: f64,
}

impl City {
    /// How near each part of the city is to jobs and people.
    pub fn nearness(&self) -> &Nearness {
        &self.nearness
    }

    /// Finds out for a part of the city how near everything is.
    pub(super) fn measure_nearness(&mut self, tick: u64) {
        let (jobs, people) = (self.jobs_by_cell(), self.residents_by_cell());
        let mut nearness =
            std::mem::replace(&mut self.nearness, Nearness::new(self.world.terrain().grid));
        let width = self.world.terrain().grid.width;
        let gateways = self.economy.gateways();
        let gateways: Vec<_> = gateways.map(|(place, _)| place.cell(width)).collect();
        let round = tick / TICKS_PER_ROUND;
        nearness.measure(
            &self.cores,
            self.streets(),
            [&jobs, &people],
            &gateways,
            round,
        );
        self.nearness = nearness;
    }

    fn jobs_by_cell(&self) -> Crowd {
        let open = self.economy.firms().filter(|firm| firm.is_open());
        open.map(|firm| (firm.cell, f64::from(firm.job_capacity)))
            .collect()
    }

    pub fn usual_nearness(&self) -> Usual {
        let average = |crowd: Crowd, near: &dyn Fn(usize) -> Option<f64>| {
            let known = crowd
                .into_iter()
                .filter_map(|(cell, count)| Some((near(cell)?, count)));
            let (sum, count) = known.fold((0.0, 0.0), |(sum, all), (share, count)| {
                (sum + share * count, all + count)
            });
            (count > 0.0).then(|| sum / count)
        };
        let all = |crowd: &Crowd| crowd.iter().fold(0.0, |sum, it| sum + it.1);
        let (jobs, people) = (self.jobs_by_cell(), self.residents_by_cell());
        let (all_jobs, all_people) = (all(&jobs), all(&people));
        Usual {
            jobs: average(people, &|cell| self.nearness.jobs(cell)),
            people: average(jobs, &|cell| self.nearness.people(cell)),
            all_jobs,
            all_people,
        }
    }

    /// How well people get to a lot, or from it if it is for homes, from 0 to 1. Their journeys
    /// tell. Where there were few, homes should be better off near jobs and firms near people,
    /// compared to `everywhere`, which is how well they get around in the whole city. Where there
    /// are many jobs or people, it does not matter that journeys elsewhere are slow.
    pub fn way_there(&self, lot: &Lot, everywhere: f64, usual: &Usual) -> f64 {
        let (here, usual, all, many) = match lot.zone {
            ZoneKind::Residential => (
                self.nearness.jobs(lot.cell),
                usual.jobs,
                usual.all_jobs,
                MANY_JOBS,
            ),
            ZoneKind::Commercial | ZoneKind::Industrial => (
                self.nearness.people(lot.cell),
                usual.people,
                usual.all_people,
                MANY_PEOPLE,
            ),
        };
        let reached = self.travel.reached();
        let measured = |expected: f64| match lot.zone {
            ZoneKind::Residential => reached.from(lot.cell, expected),
            ZoneKind::Commercial | ZoneKind::Industrial => reached.to(lot.cell, expected),
        };
        let Some((here, usual)) = here.zip(usual) else {
            return measured(everywhere);
        };
        let nearby = here * all;
        let center = nearby / (nearby + many);
        f64::max(measured(everywhere + here - usual), center)
    }

    /// How well people get to the lot at a cell, or from it if it is for homes, and what it is
    /// for. `None` if there is no lot.
    pub fn way_at(&self, cell: usize) -> Option<(ZoneKind, f64)> {
        let lot = self.plots.lot_at(cell)?;
        let everywhere = self.person_accessibility();
        Some((
            lot.zone,
            self.way_there(lot, everywhere, &self.usual_nearness()),
        ))
    }

    /// How well goods get to a cell from outside and back, from 0 to 1. Before that is measured,
    /// it is as easy as for people who drive to work.
    pub fn way_for_goods(&self, cell: usize) -> f64 {
        let known = self.nearness.gateways(cell);
        known.unwrap_or(self.traffic_report.job_accessibility)
    }

    /// The same for most factories and shops. If there are none, all lots count.
    pub(super) fn usual_way_for_goods(&self) -> f64 {
        let firms = self.economy.firms().filter(|firm| firm.is_open());
        let mut cells: Vec<_> = firms.map(|firm| firm.cell).collect();
        if cells.is_empty() {
            cells = self.plots.lots().iter().map(|lot| lot.cell).collect();
        }
        let sum = cells
            .iter()
            .fold(0.0, |sum, &cell| sum + self.way_for_goods(cell));
        if cells.is_empty() {
            1.0
        } else {
            sum / cells.len() as f64
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use crate::nearness::{block_of, blocks_around};

    fn played(ticks: usize) -> City {
        let mut city = City::living().ok().unwrap();
        for _ in 0..ticks {
            city.step().unwrap();
        }
        city
    }

    #[test]
    fn the_next_round_measures_everything_and_saves_keep_it() {
        let mut city = City::living().ok().unwrap();
        city.nearness = Nearness::new(city.world.terrain().grid);
        let usual = city.usual_nearness();
        assert_eq!((usual.jobs, usual.people), (None, None));
        while city.nearness().saved().is_none() {
            city.step().unwrap();
        }
        assert!(city.tick <= 110 + TICKS_PER_ROUND, "{}", city.tick);
        let measured = city.nearness().saved().unwrap();
        assert!(measured.people.iter().any(Option::is_some));
        let again = City::load(&city.save_file().unwrap()).ok().unwrap();
        assert_eq!(again.nearness(), city.nearness());
    }

    #[test]
    fn equal_lots_are_worth_more_where_jobs_and_people_are_near() {
        let city = played(400);
        let leisure = city.leisure();
        let usual = leisure.nearness;
        let everywhere = city.person_accessibility();
        assert!(usual.jobs.is_some() && usual.people.is_some(), "{usual:?}");
        for zone in [ZoneKind::Residential, ZoneKind::Commercial] {
            let lots = city.plots.lots().iter().copied();
            let lots = lots.map(|lot| Lot { zone, ..lot });
            let mut lots: Vec<_> = lots
                .map(|lot| (city.way_there(&lot, everywhere, &usual), lot))
                .collect();
            lots.sort_by(|a, b| a.0.total_cmp(&b.0));
            let [(far, there), (near, here)] = [lots[0], lots[lots.len() - 1]];
            assert!(
                far < everywhere && near > everywhere,
                "{zone:?} {far} {near}"
            );
            let prices = city.land_prices(0.5);
            let [far, near] = [there, here].map(|lot| {
                let mut conditions = city.lot_conditions(&lot, 0.5, &leisure);
                // Only how far everything is differs.
                conditions.road_bonus = 0.02;
                conditions.neighborhood_quality = 0.5;
                prices.at(zone, &conditions)
            });
            assert!(near.land_value_multiplier > far.land_value_multiplier);
            assert!(near.market_rent_multiplier > far.market_rent_multiplier);
        }
    }

    #[test]
    fn journeys_that_fail_matter_only_where_they_begin() {
        let mut city = played(400);
        let grid = city.world.terrain().grid;
        let lots = city.plots.lots().iter().copied();
        let homes: Vec<_> = lots.filter(|it| it.zone == ZoneKind::Residential).collect();
        let from = homes[0];
        // Farther away, those journeys do not count.
        let here = block_of(grid, from.cell);
        let lots = city.plots.lots().iter();
        let mut lots = lots.map(|&lot| Lot {
            zone: ZoneKind::Residential,
            ..lot
        });
        let far = lots
            .find(|it| blocks_around(grid, it.cell).all(|(at, part)| at != here || part == 0.0));
        let ways = |city: &City| {
            let usual = city.usual_nearness();
            [Some(from), far].map(|lot| Some(city.way_there(&lot?, 0.5, &usual)))
        };
        let stress = |city: &City| city.stress().1;
        let (before, calm) = (ways(&city), stress(&city));
        for _ in 0..20 {
            city.travel.reached_mut().note([from.cell; 2], 50.0, 0.0);
        }
        let (after, tense) = (ways(&city), stress(&city));
        assert!(after[0] < before[0], "{before:?} {after:?}");
        assert_eq!(after[1], before[1]);
        assert!(far.is_some());
        let is_same = |cell: usize| tense[&cell].causes() == calm[&cell].causes();
        assert!(calm.keys().any(|&cell| !is_same(cell)));
        assert!(calm.keys().any(|&cell| is_same(cell)));

        let again = City::load(&city.save_file().unwrap()).ok().unwrap();
        assert_eq!(again.travel.reached(), city.travel.reached());
        assert_eq!(ways(&again), after);
        // Journeys that work out are measured too.
        assert!(
            city.saved()
                .city
                .reached
                .unwrap()
                .from
                .iter()
                .any(|it| it[1] > 0.0)
        );
    }

    #[test]
    fn centers_are_easy_to_get_to_even_if_journeys_are_slow() {
        let city = played(400);
        let mut leisure = city.leisure();
        let mut lots = city.plots.lots().iter();
        let home = lots.find(|it| it.zone == ZoneKind::Residential).unwrap();
        let small = city.way_there(home, 0.01, &leisure.nearness);
        leisure.nearness.all_jobs = 10_000.0;
        let large = city.way_there(home, 0.01, &leisure.nearness);
        assert!(small < 0.4 && large > 0.8, "{small} {large}");
    }

    #[test]
    fn saves_with_impossible_shares_are_refused() {
        let city = played(20);
        let wrong = |change: fn(&mut prism_domain::nearness::SavedNearness)| {
            let mut save = city.saved();
            change(save.city.nearness.as_mut().unwrap());
            City::load(&serde_json::to_vec(&save).unwrap()).err()
        };
        assert_eq!(wrong(|_| {}), None);
        assert_eq!(
            wrong(|it| it.jobs[0] = Some(1.1)),
            Some(CityError::Damaged("nearness"))
        );
        assert_eq!(
            wrong(|it| it.people[0] = Some(-0.1)),
            Some(CityError::Damaged("nearness"))
        );
        assert_eq!(
            wrong(|it| _ = it.people.pop()),
            Some(CityError::Damaged("nearness"))
        );
        let mut save = city.saved();
        save.city.nearness = None;
        let old = City::load(&serde_json::to_vec(&save).unwrap())
            .ok()
            .unwrap();
        assert_eq!(old.nearness().jobs(0), None);
    }
}
