//! How much the city wants more of each kind of building.

use prism_domain::compat::city_save::ByZone;
use prism_domain::economy::Employment;
use prism_world::js_math::{clamp, clamp01};

use crate::economy::firms::JobGaps;

pub struct DemandInput<'a> {
    pub population: f64,
    /// Residents for whom there are homes that they can afford.
    pub affordable_room: f64,
    pub employment: &'a Employment,
    /// Jobs that shops, offices and factories lack.
    pub gaps: JobGaps,
    /// Shares of the power, water and waste collection that buildings of each kind need and
    /// get, on average.
    pub supplies: ByZone,
    pub tax_rates: &'a ByZone,
    pub person_accessibility: f64,
    /// How good services are for homes and for shops.
    pub homes_quality: f64,
    pub shops_quality: f64,
}

/// From 1 without taxes to -1 at 36%.
fn tax_signal(rate: f64) -> f64 {
    clamp((0.18 - rate) / 0.18, -1.0, 1.0)
}

/// From -1 for far too much to 1 for far too little.
pub fn demand(input: &DemandInput) -> ByZone {
    let DemandInput {
        population,
        affordable_room,
        ..
    } = *input;
    let workforce = input.employment.workforce as f64;
    let employed = input.employment.employed as f64;
    let jobs = input.employment.total_jobs as f64;

    let supplies = |share: f64| clamp01(share) * 2.0 - 1.0;
    let home_shortage = if affordable_room <= 0.0 {
        1.0
    } else {
        let missing = population + 4.0 - affordable_room;
        clamp(missing / f64::max(4.0, affordable_room), -1.0, 1.0)
    };
    let (employment, spare_jobs) = if workforce <= 0.0 {
        (0.5, 0.5)
    } else {
        (
            clamp01(employed / workforce) * 2.0 - 1.0,
            clamp((jobs - workforce) / f64::max(4.0, workforce), -1.0, 1.0),
        )
    };
    let homes_quality = clamp01(input.homes_quality);
    let shops_quality = clamp01(input.shops_quality);
    let homes_bonus = clamp((homes_quality - 0.7) * 0.5, -0.25, 0.15);
    let shops_bonus = clamp((shops_quality - 0.7) * 0.35, -0.2, 0.1);
    let access = clamp01(input.person_accessibility) * 2.0 - 1.0;

    let residential = 0.3 * home_shortage
        + 0.25 * employment
        + 0.2 * supplies(input.supplies.residential)
        + 0.15 * tax_signal(input.tax_rates.residential)
        + 0.1 * access
        + homes_bonus;
    let commercial = 0.35 * input.gaps.commercial
        + 0.2 * supplies(input.supplies.commercial)
        + 0.15 * tax_signal(input.tax_rates.commercial)
        + 0.15 * employment
        + 0.15 * (input.person_accessibility * 2.0 - 1.0)
        + shops_bonus;
    let industrial = 0.35 * input.gaps.industrial
        + 0.2 * supplies(input.supplies.industrial)
        + 0.15 * tax_signal(input.tax_rates.industrial)
        + 0.15 * spare_jobs
        + 0.15 * employment;
    ByZone {
        residential: clamp(residential, -1.0, 1.0),
        commercial: clamp(commercial, -1.0, 1.0),
        industrial: clamp(industrial, -1.0, 1.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_city_wants_homes_and_industry() {
        let employment = Employment {
            workforce: 0,
            total_jobs: 0,
            employed: 0,
            unemployed: 0,
            vacancies: 0,
            unemployment_rate: 0.0,
        };
        let new = DemandInput {
            population: 0.0,
            affordable_room: 0.0,
            employment: &employment,
            gaps: JobGaps {
                commercial: 1.0,
                industrial: 1.0,
            },
            supplies: ByZone {
                residential: 1.0,
                commercial: 1.0,
                industrial: 1.0,
            },
            tax_rates: &ByZone {
                residential: 0.18,
                commercial: 0.18,
                industrial: 0.18,
            },
            person_accessibility: 0.5,
            homes_quality: 0.7,
            shops_quality: 0.7,
        };
        let wanted = demand(&new);
        assert_eq!(wanted.residential, 0.3 + 0.25 * 0.5 + 0.2);
        assert_eq!(wanted.commercial, 0.35 + 0.2 + 0.15 * 0.5);
        assert!(wanted.industrial >= wanted.commercial);
        // Enough shops and too many factories.
        let there = demand(&DemandInput {
            gaps: JobGaps {
                commercial: 0.0,
                industrial: -1.0,
            },
            ..new
        });
        assert!((wanted.commercial - there.commercial - 0.35).abs() < 1e-12);
        assert!((wanted.industrial - there.industrial - 0.7).abs() < 1e-12);
    }
}
