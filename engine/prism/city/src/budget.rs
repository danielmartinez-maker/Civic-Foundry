//! What the city earns and pays each round.

use prism_domain::compat::city_save::Settlement;
use prism_world::js_math::{clamp, clamp01};

use crate::bonds::Bonds;
use crate::car_tax::CAR_TAX;
use crate::carbon::POWER_SALES;
use crate::emission_tax::EMISSION_TAX;
use crate::inspections::FINES;
use crate::public_homes::RENTS;
use crate::treasury::Treasury;
use crate::wage_tax::WAGE_TAX;

/// The reason for monthly payments on bonds.
pub const DEBT_SERVICE: &str = "Bond debt service";

/// What it costs to run things, and what comes in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bill {
    pub taxes: f64,
    pub fares: f64,
    pub tolls: f64,
    pub water: f64,
    pub sewage: f64,
    /// Tax on the guests of hotels.
    pub rooms: f64,
    /// Tax on the profits of firms.
    pub profits: f64,
    /// Of homes that the city owns.
    pub rents: f64,
    /// What the region pays for low emissions.
    pub climate: f64,
    /// Of owners who did not repair their buildings.
    pub fines: f64,
    /// The tax on dirty air.
    pub emissions: f64,
    /// Of power from wind and sun that the region buys.
    pub power: f64,
    /// The tax on cars.
    pub cars: f64,
    /// The tax on wages.
    pub wages: f64,
    pub utilities: f64,
    pub services: f64,
    pub transit: f64,
    pub parks: f64,
    /// Pensions of staff, and what is set aside for them.
    pub pensions: f64,
    /// What staff ask for less because of those.
    pub saved_wages: f64,
    /// What an official takes.
    pub unexplained: f64,
    /// What the region asks for high emissions.
    pub climate_charge: f64,
}

impl Bill {
    /// What comes in.
    pub fn income(&self) -> f64 {
        self.taxes
            + self.fares
            + self.tolls
            + self.water
            + self.sewage
            + self.rooms
            + self.profits
            + self.rents
            + self.climate
            + self.fines
            + self.emissions
            + self.power
            + self.cars
            + self.wages
    }

    /// What it costs to run things.
    pub fn cost(&self) -> f64 {
        self.utilities
            + self.services
            + self.transit
            + self.parks
            + self.climate_charge
            + self.unexplained
            + self.pensions
            - self.saved_wages
    }
}

/// Collects taxes, fares, tolls and charges, then pays as much of the bill as the
/// city can, and with what is left the lenders.
pub fn settle(treasury: &mut Treasury, bill: &Bill, bonds: &mut Bonds) -> Settlement {
    treasury.credit(bill.taxes, "Recurring tax revenue".into());
    if bill.fares > 0.0 {
        treasury.credit(bill.fares, "Transit fare revenue".into());
    }
    if bill.tolls > 0.0 {
        treasury.credit(bill.tolls, "Road toll revenue".into());
    }
    if bill.water > 0.0 {
        treasury.credit(bill.water, "Water charges".into());
    }
    if bill.sewage > 0.0 {
        treasury.credit(bill.sewage, "Sewage charges".into());
    }
    if bill.rooms > 0.0 {
        treasury.credit(bill.rooms, "Room tax".into());
    }
    if bill.profits > 0.0 {
        treasury.credit(bill.profits, "Profit tax".into());
    }
    if bill.rents > 0.0 {
        treasury.credit(bill.rents, RENTS.into());
    }
    if bill.climate > 0.0 {
        treasury.credit(bill.climate, "Climate agreement".into());
    }
    if bill.fines > 0.0 {
        treasury.credit(bill.fines, FINES.into());
    }
    if bill.emissions > 0.0 {
        treasury.credit(bill.emissions, EMISSION_TAX.into());
    }
    if bill.power > 0.0 {
        treasury.credit(bill.power, POWER_SALES.into());
    }
    if bill.cars > 0.0 {
        treasury.credit(bill.cars, CAR_TAX.into());
    }
    if bill.wages > 0.0 {
        treasury.credit(bill.wages, WAGE_TAX.into());
    }
    let cost = bill.cost();
    let paid = f64::min(cost, treasury.balance());
    if paid > 0.0 {
        treasury
            .try_debit(paid, "Operating costs".into())
            .expect("the city has at least that much");
    }
    let debt = bonds.pay(treasury.balance());
    if debt.paid > 0.0 {
        treasury
            .try_debit(debt.paid, DEBT_SERVICE.into())
            .expect("no more than there is");
    }
    Settlement {
        tax_revenue: bill.taxes,
        facility_operating_cost: cost,
        utility_operating_cost: bill.utilities,
        service_operating_cost: bill.services,
        transit_operating_cost: bill.transit,
        park_operating_cost: bill.parks,
        transit_fare_revenue: bill.fares,
        toll_revenue: bill.tolls,
        water_revenue: bill.water,
        sewage_revenue: bill.sewage,
        room_tax_revenue: bill.rooms,
        profit_tax_revenue: bill.profits,
        public_rent_revenue: bill.rents,
        climate_revenue: bill.climate,
        fine_revenue: bill.fines,
        emission_revenue: bill.emissions,
        power_revenue: bill.power,
        car_tax_revenue: bill.cars,
        wage_tax_revenue: bill.wages,
        climate_charge: bill.climate_charge,
        pension_cost: bill.pensions,
        saved_wages: bill.saved_wages,
        unexplained_cost: bill.unexplained,
        paid_operating_cost: paid,
        unpaid_operating_cost: cost - paid,
        debt_service_cost: debt.due,
        unpaid_debt_service: debt.due - debt.paid,
        net_recurring_balance: bill.income() - cost - debt.due,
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
    let unpaid = settlement.unpaid_operating_cost + settlement.unpaid_debt_service;
    let unpaid = f64::max(0.0, unpaid);
    clamp(0.045 + unpaid / 1_000_000.0, 0.03, 0.12)
}

/// A single settlement describes operating risk, without assuming a debt history.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[repr(u8)]
pub enum Grade {
    Unrated = 0,
    Distressed = 1,
    Watch = 2,
    Stable = 3,
    Strong = 4,
    Invalid = 5,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OperatingCredit {
    pub grade: Grade,
    pub settlement: Settlement,
    pub recurring_gap: f64,
    pub reserve_gap: f64,
    pub rate: f64,
}

/// Missed payments take precedence over deficits. A balanced city needs
/// one more round of operating costs and debt service in cash to qualify as strong.
pub fn operating_credit(settlement: &Settlement) -> OperatingCredit {
    let due = settlement.facility_operating_cost + settlement.debt_service_cost;
    let recurring_gap = (-settlement.net_recurring_balance).max(0.0);
    let reserve_gap = (due - settlement.cash_balance).max(0.0);
    OperatingCredit {
        grade: operating_grade(settlement),
        settlement: *settlement,
        recurring_gap,
        reserve_gap,
        rate: interest_rate(settlement),
    }
}

fn operating_grade(settlement: &Settlement) -> Grade {
    let Settlement {
        facility_operating_cost: due,
        paid_operating_cost: paid,
        unpaid_operating_cost: unpaid,
        debt_service_cost: debt,
        unpaid_debt_service: unpaid_debt,
        net_recurring_balance: net,
        cash_balance: cash,
        ..
    } = *settlement;
    let income = [
        settlement.tax_revenue,
        settlement.transit_fare_revenue,
        settlement.toll_revenue,
        settlement.water_revenue,
        settlement.sewage_revenue,
        settlement.room_tax_revenue,
        settlement.profit_tax_revenue,
        settlement.public_rent_revenue,
        settlement.climate_revenue,
        settlement.fine_revenue,
        settlement.emission_revenue,
        settlement.power_revenue,
        settlement.car_tax_revenue,
        settlement.wage_tax_revenue,
    ];
    if [due, unpaid, cash, paid, debt, unpaid_debt]
        .into_iter()
        .chain(income)
        .any(|v| !v.is_finite() || v < 0.0)
        || !net.is_finite()
        || due - paid != unpaid
        || unpaid_debt > debt
        || income.iter().sum::<f64>() - due - debt != net
    {
        Grade::Invalid
    } else if unpaid > 0.0 || unpaid_debt > 0.0 {
        Grade::Distressed
    } else if due == 0.0 && debt == 0.0 {
        Grade::Unrated
    } else if net < 0.0 {
        Grade::Watch
    } else if cash < due + debt {
        Grade::Stable
    } else {
        Grade::Strong
    }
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
    /// What parks are worth to residents on average.
    pub parks: f64,
    /// See `WaterCharges::appeal`.
    pub water_price: f64,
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
                + 0.25 * self.service_quality
                + 0.05 * self.parks,
        );
        let is_scarce = self.power < SCARCE || self.water < SCARCE;
        let score = if is_scarce {
            f64::min(score, MOST_IF_SCARCE)
        } else {
            score
        };
        clamp01(score * (0.85 + 0.15 * self.affordability) * self.water_price)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bonds::Offer;
    use prism_domain::compat::city_save::SavedTreasury;

    #[test]
    fn operating_credit_tracks_shortfall_recovery_and_reserve_boundary() {
        let mut treasury = Treasury::from(SavedTreasury {
            balance: 0.0,
            transactions: Vec::new(),
            road_appropriation: None,
        });
        let mut bill = Bill {
            taxes: 0.0,
            fares: 0.0,
            tolls: 0.0,
            water: 0.0,
            sewage: 0.0,
            rooms: 0.0,
            profits: 0.0,
            rents: 0.0,
            climate: 0.0,
            fines: 0.0,
            emissions: 0.0,
            power: 0.0,
            cars: 0.0,
            wages: 0.0,
            climate_charge: 0.0,
            pensions: 0.0,
            saved_wages: 0.0,
            unexplained: 0.0,
            utilities: 0.0,
            services: 0.0,
            transit: 0.0,
            parks: 0.0,
        };
        assert_eq!(
            operating_credit(&settle(&mut treasury, &bill, &mut Bonds::default())).grade,
            Grade::Unrated
        );
        bill.services = 100.0;
        bill.taxes = 80.0;
        let missed = settle(&mut treasury, &bill, &mut Bonds::default());
        let report = operating_credit(&missed);
        assert_eq!(report.grade, Grade::Distressed);
        assert_eq!(report.rate, interest_rate(&missed));
        assert_eq!(report.recurring_gap, 20.0);
        assert_eq!(report, operating_credit(&missed));
        assert_eq!(treasury.balance(), 0.0);
        treasury.credit(119.0, "Grant".into());
        assert_eq!(
            operating_credit(&settle(&mut treasury, &bill, &mut Bonds::default())).grade,
            Grade::Watch
        );
        bill.fares = 20.0;
        assert_eq!(
            operating_credit(&settle(&mut treasury, &bill, &mut Bonds::default())).grade,
            Grade::Stable
        );
        bill.tolls = 0.5;
        bill.water = 0.5;
        let funded = settle(&mut treasury, &bill, &mut Bonds::default());
        assert_eq!(operating_credit(&funded).grade, Grade::Strong);
        assert_eq!(treasury.balance(), 100.0);
    }

    #[test]
    fn rent_settlement_reconciles() {
        let mut treasury = Treasury::from(SavedTreasury {
            balance: 1_000.0,
            transactions: Vec::new(),
            road_appropriation: None,
        });
        let bill = Bill {
            rents: 100.0,
            services: 25.0,
            ..Bill::default()
        };
        let settlement = settle(&mut treasury, &bill, &mut Bonds::default());
        assert_eq!(settlement.public_rent_revenue, 100.0);
        assert_eq!(settlement.net_recurring_balance, 75.0);
        assert_eq!(settlement.cash_balance, 1_075.0);
        assert_eq!(operating_credit(&settlement).grade, Grade::Strong);
        let invalid = Settlement {
            public_rent_revenue: -10.0,
            net_recurring_balance: -35.0,
            ..settlement
        };
        assert_eq!(operating_credit(&invalid).grade, Grade::Invalid);
    }

    #[test]
    fn lenders_get_what_is_left_after_the_bills() {
        let mut treasury = Treasury::from(SavedTreasury {
            balance: 500.0,
            transactions: Vec::new(),
            road_appropriation: None,
        });
        let mut bonds = Bonds::default();
        bonds.add(&Offer {
            amount: 24_000.0,
            months: 24,
            rate: 0.06,
            payment: 0.0,
        });
        let bill = Bill {
            taxes: 1_000.0,
            services: 900.0,
            ..Bill::default()
        };
        let due = bonds.payment();
        let settlement = settle(&mut treasury, &bill, &mut bonds);
        assert_eq!(settlement.unpaid_operating_cost, 0.0);
        assert_eq!(settlement.debt_service_cost, due);
        assert_eq!(settlement.unpaid_debt_service, due - 600.0);
        assert_eq!(settlement.net_recurring_balance, 100.0 - due);
        assert_eq!(settlement.cash_balance, 0.0);
        assert_eq!(operating_credit(&settlement).grade, Grade::Distressed);
        assert!(interest_rate(&settlement) > 0.045);
        treasury.credit(1e4, "Grant".into());
        let settlement = settle(&mut treasury, &bill, &mut bonds);
        assert_eq!(operating_credit(&settlement).grade, Grade::Watch);
    }

    #[test]
    fn a_poor_city_pays_what_it_can() {
        let mut treasury = Treasury::from(SavedTreasury {
            balance: 10.0,
            transactions: Vec::new(),
            road_appropriation: None,
        });
        let bill = Bill {
            taxes: 50.0,
            fares: 0.0,
            tolls: 0.0,
            water: 0.0,
            sewage: 0.0,
            rooms: 0.0,
            profits: 0.0,
            rents: 0.0,
            climate: 0.0,
            fines: 0.0,
            emissions: 0.0,
            power: 0.0,
            cars: 0.0,
            wages: 0.0,
            climate_charge: 0.0,
            pensions: 0.0,
            saved_wages: 0.0,
            unexplained: 0.0,
            utilities: 60.0,
            services: 20.0,
            transit: 0.0,
            parks: 0.0,
        };
        let settlement = settle(&mut treasury, &bill, &mut Bonds::default());
        assert_eq!(settlement.paid_operating_cost, 60.0);
        assert_eq!(settlement.unpaid_operating_cost, 20.0);
        assert_eq!(settlement.net_recurring_balance, -30.0);
        assert_eq!(paid_share(&settlement), 0.75);
        assert_eq!(treasury.balance(), 0.0);
        // No fares or tolls, so no postings for them.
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
            parks: 0.0,
            water_price: 1.0,
        };
        assert_eq!(good.attractiveness(), 1.0);
        let dry = Appeal { water: 0.4, ..good };
        assert_eq!(dry.attractiveness(), 0.2);
        // Parks do not make up for that, but they do for some of the poor services.
        let dry = Appeal { parks: 1.0, ..dry };
        assert_eq!(dry.attractiveness(), 0.2);
        let poor = Appeal {
            service_quality: 0.5,
            ..good
        };
        let green = Appeal { parks: 1.0, ..poor };
        assert!(green.attractiveness() > poor.attractiveness());
        assert!(green.attractiveness() < good.attractiveness());
    }
}
