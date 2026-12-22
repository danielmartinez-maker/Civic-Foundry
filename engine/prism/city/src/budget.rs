//! What the city earns and pays each round, from `EconomySystem.ts`, and what makes
//! people want to live there.

use prism_domain::compat::city_save::Settlement;
use prism_world::js_math::{clamp, clamp01};

use crate::treasury::Treasury;

/// What it costs to run things, and what comes in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bill {
    pub taxes: f64,
    pub fares: f64,
    pub utilities: f64,
    pub services: f64,
    pub transit: f64,
}

/// Collects taxes and fares, then pays as much of the bill as the city can.
pub fn settle(treasury: &mut Treasury, bill: &Bill) -> Settlement {
    treasury.credit(bill.taxes, "Recurring tax revenue".into());
    if bill.fares > 0.0 {
        treasury.credit(bill.fares, "Transit fare revenue".into());
    }
    let cost = bill.utilities + bill.services + bill.transit;
    let paid = f64::min(cost, treasury.balance());
    if paid > 0.0 {
        treasury
            .try_debit(paid, "Operating costs".into())
            .expect("the city has at least that much");
    }
    Settlement {
        tax_revenue: bill.taxes,
        facility_operating_cost: cost,
        utility_operating_cost: bill.utilities,
        service_operating_cost: bill.services,
        transit_operating_cost: bill.transit,
        transit_fare_revenue: bill.fares,
        paid_operating_cost: paid,
        unpaid_operating_cost: cost - paid,
        net_recurring_balance: bill.taxes + bill.fares - cost,
        cash_balance: treasury.balance(),
    }
}

/// Share of the bill that the city could pay.
pub fn paid_share(settlement: &Settlement) -> f64 {
    if settlement.facility_operating_cost <= 0.0 {
        1.0
    } else {
        settlement.paid_operating_cost / settlement.facility_operating_cost
    }
}

/// Lenders ask more from a city that does not pay its bills.
pub fn interest_rate(settlement: &Settlement) -> f64 {
    let unpaid = f64::max(0.0, settlement.unpaid_operating_cost);
    clamp(0.045 + unpaid / 1_000_000.0, 0.03, 0.12)
}

/// What people know about a city before they come. All go from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Appeal {
    pub power: f64,
    pub water: f64,
    /// Share of the workforce with work.
    pub employment: f64,
    pub paid_share: f64,
    pub service_quality: f64,
    /// Share of the homes that people can afford.
    pub affordability: f64,
}

impl Appeal {
    /// From 0 to 1. Without enough power or water, people leave.
    pub fn attractiveness(&self) -> f64 {
        const SCARCE: f64 = 0.5;
        const MOST_IF_SCARCE: f64 = 0.2;
        let score = clamp01(
            0.45 * f64::min(self.power, self.water)
                + 0.18 * self.employment
                + 0.12 * self.paid_share
                + 0.25 * self.service_quality,
        );
        let is_scarce = self.power < SCARCE || self.water < SCARCE;
        let score = if is_scarce {
            f64::min(score, MOST_IF_SCARCE)
        } else {
            score
        };
        clamp01(score * (0.85 + 0.15 * self.affordability))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_domain::compat::city_save::SavedTreasury;

    #[test]
    fn a_poor_city_pays_what_it_can() {
        let mut treasury = Treasury::from(SavedTreasury {
            balance: 10.0,
            transactions: Vec::new(),
        });
        let bill = Bill {
            taxes: 50.0,
            fares: 0.0,
            utilities: 60.0,
            services: 20.0,
            transit: 0.0,
        };
        let settlement = settle(&mut treasury, &bill);
        assert_eq!(settlement.paid_operating_cost, 60.0);
        assert_eq!(settlement.unpaid_operating_cost, 20.0);
        assert_eq!(settlement.net_recurring_balance, -30.0);
        assert_eq!(paid_share(&settlement), 0.75);
        assert_eq!(treasury.balance(), 0.0);
        // No fares, so no posting for them.
        assert_eq!(treasury.postings().len(), 2);
    }

    #[test]
    fn nobody_comes_without_water() {
        let good = Appeal {
            power: 1.0,
            water: 1.0,
            employment: 1.0,
            paid_share: 1.0,
            service_quality: 1.0,
            affordability: 1.0,
        };
        assert_eq!(good.attractiveness(), 1.0);
        let dry = Appeal { water: 0.4, ..good };
        assert_eq!(dry.attractiveness(), 0.2);
    }
}
