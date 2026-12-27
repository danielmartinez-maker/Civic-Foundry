//! Everything that happens in a tick.

use std::collections::HashSet;

use prism_domain::compat::city_save::SavedPolicy;
use prism_domain::error::P2AError;

use super::{City, CityInput, ClearRefusal, Cleared, Moves, RoundInput};
use crate::economy::EconomyInput;
use crate::policy::InvalidPolicy;
use crate::service_demand::People;
use crate::zones::ZoneKind;

/// Services are measured, land is auctioned, renovations go on and water flows.
const TICKS_PER_ROUND: u64 = 10;
/// Taxes, bills, moves, sales and what else happens in a month.
const TICKS_PER_MONTH: u64 = 50;
const TICKS_PER_LAND_MARKET: u64 = 250;

impl City {
    /// Lets one tick pass. After an error, the city is between two ticks and must not be
    /// used any more.
    pub fn step(&mut self) -> Result<(), P2AError> {
        let tick = self.tick + 1;
        let is_round = tick.is_multiple_of(TICKS_PER_ROUND);
        let is_month = tick.is_multiple_of(TICKS_PER_MONTH);

        self.heritage.expire(tick);
        self.prepare_streets(tick);
        let unemployed = self.economy.employment().unemployed;
        self.run_services(tick, unemployed, self.population as u64);
        self.step_field_services(tick);
        self.run_economy(tick, &self.economy_input());
        self.step_travel(tick);
        self.divert(tick);
        self.step_traffic(tick, &[], &HashSet::new());
        self.advance_projects(tick);
        if is_round {
            let input = self.round_input();
            self.run_service_round(tick, &input);
            self.build(tick, self.person_accessibility())?;
        }
        if is_round {
            self.host_visitors(tick);
        }
        if is_month {
            let [transit_cost, transit_fares] = self.settle_transit();
            let input = CityInput {
                person_accessibility: self.person_accessibility(),
                transit_cost,
                transit_fares,
            };
            self.run_city_round(tick, &input);
        }

        self.follow_residents();
        if is_round {
            self.advance_renovations(tick);
        }
        if is_month {
            self.age_buildings(tick)?;
            self.inspect_buildings(tick)?;
            if tick.is_multiple_of(TICKS_PER_LAND_MARKET) {
                self.run_land_market(tick, self.person_accessibility())?;
            }
            self.run_property_month(tick);
            self.settle_households(tick, self.employment_rate());
            self.run_life_cycle(tick, self.graduates());
            self.leave_because_of_stress(tick);
            self.change_incomes(tick, TICKS_PER_MONTH);
            self.follow_illness();
            self.charge_for_counselors();
            self.follow_justice();
            self.follow_attendance();
            self.review_rules(tick);
            // People read the papers before they vote.
            self.print_newspapers(tick);
            self.review_promise();
            self.hold_election(tick);
            self.hold_referendum(tick);
            self.review_goals(tick);
            self.review_grants(tick);
            self.review_petitions(tick);
            self.review_appeals(tick);
            self.review_protests(tick);
            self.review_opponents(tick);
            self.review_city_hall(tick);
        }
        if is_round {
            self.supply_water();
            self.charge_for_water();
            self.charge_for_sewage();
            self.use_batteries();
            self.check_utilities(tick);
            self.shake_utilities(tick);
            self.repair_flood_damage();
            self.rebuild();
            self.check_new_buildings();
            self.strengthen_buildings();
            self.hurt_people(tick);
            self.soak_buildings();
            self.shake_buildings(tick);
        }
        self.settle_buildings();
        if is_month {
            // Births, deaths, evictions and income mobility can change residents after
            // the market round. Publish the final count, without moving anyone again.
            self.residents.recount(self.population, &self.market);
            self.units = None;
        }
        self.refill_treasury();
        if is_round {
            self.write_chronicle(tick);
        }
        Ok(())
    }

    /// Bulldozes a cell between two ticks, as `clear`. Those who lose their home look for
    /// another at once.
    pub fn tear_down(&mut self, cell: usize) -> Result<Cleared, ClearRefusal> {
        let cleared = self.clear(cell)?;
        if cleared == Cleared::Building(ZoneKind::Residential) {
            self.rehome(self.person_accessibility());
            self.review_homes(self.person_accessibility());
            self.follow_residents();
        }
        self.settle_buildings();
        Ok(cleared)
    }

    /// Changes the policy between two ticks. That changes what homes cost.
    pub fn change_policy(&mut self, policy: SavedPolicy) -> Result<(), InvalidPolicy> {
        self.set_policy(policy)?;
        self.reprice_homes();
        Ok(())
    }

    /// Looks for homes again after something changed what they cost.
    pub(super) fn reprice_homes(&mut self) {
        self.appraise_homes(self.person_accessibility());
        self.settle_residents(Moves::IfNeeded);
        self.review_homes(self.person_accessibility());
        self.follow_residents();
    }

    /// How well people get around, from 0 to 1.
    pub(super) fn person_accessibility(&self) -> f64 {
        self.travel_report.person_accessibility
    }

    /// How many of those who study can graduate, from 0 to 1: as many as schools can teach
    /// well, and are there. Without pupils there are no schools to learn at.
    pub(super) fn graduates(&self) -> f64 {
        if self.schooling.pupils > 0.0 {
            self.schooling.quality * self.school_attendance.present()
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
            utility_ratio: self.supply.ratio(),
            service_ratio: self.service_quality(ZoneKind::Residential),
            attendance: self.attendance(),
            person_accessibility: self.way_to_work(),
            tax_rate: (rates.commercial + rates.industrial) / 2.0,
            incomes: self.incomes(),
            emissions: self.emission_rules(),
        }
    }

    /// Rates the utilities, and finds out what services have to know.
    fn round_input(&mut self) -> RoundInput {
        let consumers = self.consumers();
        let water = self.rate_utilities(&consumers);
        let jobs = self.economy.employment();
        RoundInput {
            people: People {
                residents: self.population,
                workforce: jobs.workforce as f64,
                unemployed: jobs.workforce.saturating_sub(jobs.employed) as f64,
            },
            elementary_pupils: self.households.pupils().into_iter().collect(),
            water: {
                let water = water.buildings.into_iter();
                water
                    .map(|building| (building.cell, building.ratio))
                    .collect()
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert!(std::ptr::eq(
            shown.buildings().standing(),
            worker.buildings().standing()
        ));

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
                let residents = city.residents();
                let report = residents.report();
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
