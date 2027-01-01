//! What a city is known for.

use std::collections::BTreeMap;

use prism_domain::economy::Sector;

use super::City;
use crate::economy::clusters::college_cluster;
use crate::research::Effort;
use crate::specialties::{CollegeLearning, CollegePartnership, Specialties};

impl City {
    pub fn specialties(&self) -> &Specialties {
        &self.specialties
    }

    /// Pays each month for fairs, courses and advice for a trade, or for none.
    pub(super) fn do_promote_trade(&mut self, sector: Option<Sector>) {
        self.specialties.promote(sector);
    }

    /// The same live assessment used by the Economy panel and by monthly learning.
    pub fn college_partnership(&self) -> Option<CollegePartnership> {
        let sector = self.specialties.promoted()?;
        let campus = self.training.college()?.cell;
        if self.research.effort() == Effort::None {
            return None;
        }
        let knowledge = self.research.knowledge();
        if knowledge == 0.0 {
            return Some(CollegePartnership::ResearchStarting);
        }
        let staffed = self
            .economy
            .firms()
            .filter(|firm| firm.is_open() && firm.sector() == sector)
            .map(|firm| (firm.cell, firm.filled_jobs));
        let width = self.world.terrain().grid.width;
        let cluster = college_cluster(campus, width, staffed);
        Some(match cluster {
            Some((firms, local_jobs, trade_jobs)) => CollegePartnership::Active(CollegeLearning {
                firms,
                local_jobs,
                trade_jobs,
                knowledge,
            }),
            None => CollegePartnership::NoStaffedCluster,
        })
    }

    /// The end of a month. Returns what it cost.
    pub(super) fn settle_specialties(&mut self) -> f64 {
        let mut jobs = BTreeMap::new();
        for firm in self.economy.firms().filter(|it| it.is_open()) {
            *jobs.entry(firm.sector()).or_insert(0) += u64::from(firm.filled_jobs);
        }
        let college = match self.college_partnership() {
            Some(CollegePartnership::Active(learning)) => Some(learning),
            Some(CollegePartnership::ResearchStarting | CollegePartnership::NoStaffedCluster)
            | None => None,
        };
        self.specialties.pass_month(&jobs, college);
        self.specialties.price()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specialties::PROMOTION_PRICE;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    #[test]
    fn a_city_becomes_known_for_its_trades() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 600);
        let known = city.specialties().known();
        assert!(!known.is_empty());
        let mut firms = city.economy().firms();
        assert!(firms.any(|it| it.sector() == known[0].0));
    }

    #[test]
    fn promotion_costs_money_each_month() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 10);
        let mut other = city.clone();
        city.promote_trade(Some(Sector::Machinery));
        pass(&mut city, 50);
        pass(&mut other, 50);
        let less = other.treasury.balance() - city.treasury.balance();
        assert!((less - PROMOTION_PRICE).abs() < 1e-6, "{less}");
    }

    #[test]
    fn idn01_college_cluster_faster_learning_on_the_same_support_budget() {
        use crate::research::{Effort, Research};
        use prism_domain::research::SavedResearch;

        let mut city = City::living()
            .unwrap_or_else(|err| panic!("Test city could not be founded: {}", err.0));
        city.place_college(50.0, 40.0).unwrap();
        pass(&mut city, 300);
        let college = city.training.college().unwrap().cell;
        let width = city.world.terrain().grid.width;
        let joined = |first: usize, second: usize| {
            let dx = (first % width).abs_diff(second % width);
            let dy = (first / width).abs_diff(second / width);
            dx * dx + dy * dy < 100
        };
        let local: Vec<_> = city
            .economy
            .firms()
            .filter(|firm| firm.is_open() && firm.filled_jobs > 0 && joined(firm.cell, college))
            .collect();
        let sector = local
            .iter()
            .find(|first| {
                crate::economy::clusters::can_cluster(first.sector())
                    && local.iter().any(|second| {
                        first.number != second.number
                            && first.sector() == second.sector()
                            && joined(first.cell, second.cell)
                    })
            })
            .expect("fixture must have a staffed cluster near the college")
            .sector();
        // Compare the same trade, jobs, prior knowledge and promotions, with only the
        // live research partnership eligibility different.
        city.specialties = Specialties::default();
        city.promote_trade(Some(sector));
        city.research = Research::load(
            Some(SavedResearch {
                effort: Effort::None,
                knowledge: 0.5,
                ..Default::default()
            }),
            true,
            city.tick,
        )
        .unwrap();
        let mut control = city.clone();
        city.fund_research(Effort::Leading).unwrap();
        assert_eq!(city.settle_specialties(), control.settle_specialties());
        let with_partnership = city.specialties.of(sector);
        let with_only_promotion = control.specialties.of(sector);
        assert!(
            with_partnership > with_only_promotion,
            "funded college and staffed cluster should learn faster; got {with_partnership} vs {with_only_promotion}"
        );
        // Knowledge of half can give at most 0.5x the base pace, relative to the
        // control's 2x for promotion.
        assert!(with_partnership <= with_only_promotion * 1.25 + 1e-12);
        for other in crate::specialties::TRADES
            .into_iter()
            .filter(|&other| other != sector)
        {
            assert_eq!(city.specialties.of(other), control.specialties.of(other));
        }
    }

    #[test]
    fn a_loaded_city_is_known_for_the_same() {
        let mut city = City::living().ok().unwrap();
        city.promote_trade(Some(Sector::Machinery));
        pass(&mut city, 320);
        let save = serde_json::to_vec(&city.saved()).unwrap();
        let mut loaded = City::load(&save).ok().unwrap();
        pass(&mut city, 60);
        pass(&mut loaded, 60);
        let [here, there] = [&city, &loaded].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert!(here == there);
    }
}
