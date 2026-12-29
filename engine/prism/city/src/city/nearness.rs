//! How near each lot is to jobs and people, and what that means for it.

use prism_world::js_math::clamp01;

use super::City;
use super::libraries::Leisure;
use super::tick::TICKS_PER_ROUND;
use crate::lots::Lot;
use crate::nearness::{Crowd, Nearness};
use crate::zones::ZoneKind;

/// How near jobs are to most homes, and people to most workplaces. Shares are as in
/// [`Nearness`], and none if there are no homes or workplaces.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usual {
    pub jobs: Option<f64>,
    pub people: Option<f64>,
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
        nearness.measure(self.streets(), &jobs, &people, tick / TICKS_PER_ROUND);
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
        Usual {
            jobs: average(self.residents_by_cell(), &|cell| self.nearness.jobs(cell)),
            people: average(self.jobs_by_cell(), &|cell| self.nearness.people(cell)),
        }
    }

    /// How well people get to a lot, from 0 to 1. `everywhere` is how well they get around in
    /// the whole city. Homes are better off near jobs, and firms near people.
    pub fn way_there(&self, lot: &Lot, everywhere: f64, leisure: &Leisure) -> f64 {
        let (here, usual) = match lot.zone {
            ZoneKind::Residential => (self.nearness.jobs(lot.cell), leisure.nearness.jobs),
            ZoneKind::Commercial | ZoneKind::Industrial => {
                (self.nearness.people(lot.cell), leisure.nearness.people)
            }
        };
        let better = here.zip(usual).map_or(0.0, |(here, usual)| here - usual);
        clamp01(everywhere + better)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;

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
        assert_eq!(city.usual_nearness(), Usual::default());
        while city.nearness().saved().is_none() {
            city.step().unwrap();
        }
        assert_eq!(city.tick % TICKS_PER_ROUND, 0);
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
        assert!(usual.jobs.is_some() && usual.people.is_some(), "{usual:?}");
        for zone in [ZoneKind::Residential, ZoneKind::Commercial] {
            let lots = city.plots.lots().iter().copied();
            let lots = lots.map(|lot| Lot { zone, ..lot });
            let mut lots: Vec<_> = lots
                .map(|lot| (city.way_there(&lot, 0.5, &leisure), lot))
                .collect();
            lots.sort_by(|a, b| a.0.total_cmp(&b.0));
            let [(far, there), (near, here)] = [lots[0], lots[lots.len() - 1]];
            assert!(far < 0.5 && near > 0.5, "{zone:?} {far} {near}");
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
            Some(CityError::Nearness)
        );
        assert_eq!(
            wrong(|it| it.people[0] = Some(-0.1)),
            Some(CityError::Nearness)
        );
        assert_eq!(wrong(|it| _ = it.people.pop()), Some(CityError::Nearness));
        let mut save = city.saved();
        save.city.nearness = None;
        let old = City::load(&serde_json::to_vec(&save).unwrap())
            .ok()
            .unwrap();
        assert_eq!(old.nearness().jobs(0), None);
    }
}
