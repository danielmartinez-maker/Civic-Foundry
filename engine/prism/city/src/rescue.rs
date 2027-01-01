//! What a city can do that has no money left. The region helps, with conditions, or the
//! city does not pay its bonds back.

use crate::Invalid;
use prism_domain::compat::city_save::{ByZone, Settlement};
pub use prism_domain::rescue::Condition;
use prism_domain::rescue::{SavedRescue, SavedRescueLoan};
use prism_world::js_math::round;

/// A city that could not pay its bills for so many months in a row is in an emergency.
pub const EMERGENCY_MONTHS: u32 = 3;
/// The region pays for as many months of what is missing now.
pub const MONTHS_COVERED: f64 = 6.0;
const LEAST: f64 = 25_000.0;
const MOST: f64 = 1_000_000.0;
/// The lowest tax rates while the city owes the region money.
pub const TAX_FLOOR: f64 = 0.12;
/// Percent of its usual budget that each department gets at most, if the city chose that.
pub const SERVICE_CEILING: f64 = 75.0;
/// The region leaves the city so many months of bills in cash.
pub const RESERVE_MONTHS: f64 = 2.0;
/// The part of all other cash that the region takes after a month without a loss.
pub const REPAID: f64 = 0.25;
/// The region never lends more than so many months of bills, or this much.
pub const MOST_MONTHS_OWED: f64 = 18.0;
const SMALL_DEBT: f64 = 50_000.0;
/// Ticks until the region helps again: a year.
pub const NEXT_HELP: u64 = 600;
/// The part of its bonds that a city does not pay back in a default.
pub const FORGIVEN: f64 = 0.5;
/// Ticks for which nobody lends to a city after that: four years.
pub const NO_LENDERS: u64 = 2_400;
/// Ticks for which voters hold it against the mayor: two years.
pub const ANGER: u64 = 1_200;
/// The share of voters who turn against the mayor for that.
pub const LOST_VOTERS: f64 = 0.1;

/// The reasons for payments.
pub const HELP: &str = "Regional rescue loan";
pub const REPAYMENT: &str = "Regional rescue repayment";

const TICKS_PER_MONTH: u64 = 50;

/// Why neither the region nor lenders give way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RescueRefusal {
    /// The city can pay its bills, or could until lately.
    NoEmergency,
    /// It happened already, and not long ago. Ends at this tick.
    TooSoon(u64),
    /// The city has no bonds.
    NoBonds,
    /// The city owes the region as much as it lends.
    TooMuch,
    /// The city owes the region nothing.
    NoLoan,
    InsufficientFunds,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loan {
    pub granted: f64,
    pub owed: f64,
    pub since: u64,
    /// What the region wants in return.
    pub condition: Condition,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rescue {
    short_months: u32,
    loan: Option<Loan>,
    defaulted: Option<u64>,
}

/// All bills of a month.
fn bills(settlement: &Settlement) -> f64 {
    settlement.facility_operating_cost + settlement.debt_service_cost
}

/// The most that a city with such bills can owe the region.
pub fn most_owed(settlement: &Settlement) -> f64 {
    f64::max(SMALL_DEBT, bills(settlement) * MOST_MONTHS_OWED)
}

/// What the city could not pay in a settlement.
fn missing(settlement: &Settlement) -> f64 {
    settlement.unpaid_operating_cost + settlement.unpaid_debt_service
}

/// What the region pays after a settlement like this.
pub fn help_for(settlement: &Settlement) -> f64 {
    let needed = (missing(settlement) * MONTHS_COVERED / 1_000.0).ceil() * 1_000.0;
    needed.clamp(LEAST, MOST)
}

/// The lowest rates that the region accepts. The council can force them lower.
pub fn tax_floor(limit: Option<&ByZone>) -> ByZone {
    let floor = |limit: Option<f64>| limit.map_or(TAX_FLOOR, |limit| f64::min(limit, TAX_FLOOR));
    ByZone {
        residential: floor(limit.map(|it| it.residential)),
        commercial: floor(limit.map(|it| it.commercial)),
        industrial: floor(limit.map(|it| it.industrial)),
    }
}

impl Rescue {
    pub(crate) fn load(saved: Option<SavedRescue>, now: u64) -> Result<Self, Invalid> {
        let SavedRescue {
            short_months,
            loan,
            defaulted,
        } = saved.unwrap_or_default();
        let is_loan = |it: &SavedRescueLoan| {
            it.owed > 0.0 && it.owed <= it.granted && it.granted.is_finite() && it.since <= now
        };
        let is_valid = u64::from(short_months) <= now / TICKS_PER_MONTH
            && loan.as_ref().is_none_or(is_loan)
            && defaulted.is_none_or(|tick| tick <= now);
        let loan = loan.map(|it| Loan {
            granted: it.granted,
            owed: it.owed,
            since: it.since,
            condition: it.condition,
        });
        is_valid
            .then_some(Self {
                short_months,
                loan,
                defaulted,
            })
            .ok_or(Invalid("rescue"))
    }

    pub(crate) fn saved(&self) -> Option<SavedRescue> {
        let loan = self.loan.map(|it| SavedRescueLoan {
            granted: it.granted,
            owed: it.owed,
            since: it.since,
            condition: it.condition,
        });
        (*self != Self::default()).then_some(SavedRescue {
            short_months: self.short_months,
            loan,
            defaulted: self.defaulted,
        })
    }

    /// How many months in a row the city could not pay its bills.
    pub fn short_months(&self) -> u32 {
        self.short_months
    }

    pub fn is_emergency(&self) -> bool {
        self.short_months >= EMERGENCY_MONTHS
    }

    pub fn loan(&self) -> Option<&Loan> {
        self.loan.as_ref()
    }

    /// Tells whether the region wants that now.
    pub fn demands(&self, condition: Condition) -> bool {
        self.loan.is_some_and(|it| it.condition == condition)
    }

    /// When the city last did not pay its bonds back.
    pub fn defaulted(&self) -> Option<u64> {
        self.defaulted
    }

    /// The tick at which lenders come back, if they stay away now.
    pub fn no_lenders_until(&self, now: u64) -> Option<u64> {
        let until = self.defaulted? + NO_LENDERS;
        (until > now).then_some(until)
    }

    /// The tick until which voters are angry, if they are.
    pub fn anger_until(&self, now: u64) -> Option<u64> {
        let until = self.defaulted? + ANGER;
        (until > now).then_some(until)
    }

    /// The share of voters whom a default won, which is below 0.
    pub(crate) fn swing(&self, now: u64) -> f64 {
        self.anger_until(now).map_or(0.0, |_| -LOST_VOTERS)
    }

    pub(crate) fn note(&mut self, settlement: &Settlement) {
        self.short_months = if missing(settlement) > 0.0 {
            self.short_months.saturating_add(1)
        } else {
            0
        };
    }

    /// What the region would pay now.
    pub(crate) fn offer(&self, settlement: &Settlement, now: u64) -> Result<f64, RescueRefusal> {
        if !self.is_emergency() {
            return Err(RescueRefusal::NoEmergency);
        }
        let help = help_for(settlement);
        let Some(loan) = self.loan else {
            return Ok(help);
        };
        if loan.owed + help > most_owed(settlement) {
            return Err(RescueRefusal::TooMuch);
        }
        let next = loan.since + NEXT_HELP;
        (next <= now)
            .then_some(help)
            .ok_or(RescueRefusal::TooSoon(next))
    }

    pub(crate) fn borrow(&mut self, amount: f64, condition: Condition, now: u64) {
        let (granted, owed) = self.loan.map_or((0.0, 0.0), |it| (it.granted, it.owed));
        self.loan = Some(Loan {
            granted: granted + amount,
            owed: owed + amount,
            since: now,
            condition,
        });
        self.short_months = 0;
    }

    /// What the city pays back this month, with so much cash after its last settlement.
    pub fn due(&self, cash: f64, last: &Settlement) -> f64 {
        if last.net_recurring_balance < 0.0 {
            return 0.0;
        }
        let spare = f64::max(0.0, cash - bills(last) * RESERVE_MONTHS);
        let part = round(spare * REPAID * 100.0) / 100.0;
        self.loan.map_or(0.0, |loan| f64::min(loan.owed, part))
    }

    pub(crate) fn repay(&mut self, amount: f64) {
        self.loan = self.loan.and_then(|loan| {
            let owed = loan.owed - amount;
            (owed > 0.0).then_some(Loan { owed, ..loan })
        });
    }

    pub(crate) fn can_default(&self, now: u64) -> Result<(), RescueRefusal> {
        if !self.is_emergency() {
            return Err(RescueRefusal::NoEmergency);
        }
        self.no_lenders_until(now)
            .map_or(Ok(()), |until| Err(RescueRefusal::TooSoon(until)))
    }

    pub(crate) fn default_at(&mut self, now: u64) {
        self.defaulted = Some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::budget::{Bill, settle};
    use crate::treasury::Treasury;
    use prism_domain::compat::city_save::SavedTreasury;

    fn settlement(cash: f64, taxes: f64, cost: f64) -> Settlement {
        let mut treasury = Treasury::from(SavedTreasury {
            balance: cash,
            transactions: Vec::new(),
            road_appropriation: None,
        });
        let bill = Bill {
            taxes,
            services: cost,
            ..Bill::default()
        };
        settle(&mut treasury, &bill, &mut crate::bonds::Bonds::default())
    }

    fn owing(amount: f64) -> Rescue {
        let mut rescue = Rescue::default();
        rescue.borrow(amount, Condition::Taxes, 0);
        rescue
    }

    #[test]
    fn the_region_takes_money_only_after_months_without_a_loss() {
        let good = settlement(0.0, 5_000.0, 4_000.0);
        let rescue = owing(30_000.0);
        assert_eq!(rescue.due(8_000.0, &good), 0.0);
        assert_eq!(rescue.due(28_000.0, &good), 5_000.0);
        assert_eq!(rescue.due(900_000.0, &good), 30_000.0);
        let bad = settlement(0.0, 3_000.0, 4_000.0);
        assert_eq!(rescue.due(900_000.0, &bad), 0.0);
        assert_eq!(Rescue::default().due(900_000.0, &good), 0.0);
    }

    #[test]
    fn the_region_stops_at_eighteen_months_of_bills() {
        let bad = settlement(0.0, 0.0, 10_000.0);
        let mut rescue = owing(120_000.0);
        for _ in 0..EMERGENCY_MONTHS {
            rescue.note(&bad);
        }
        assert_eq!(rescue.offer(&bad, NEXT_HELP), Ok(60_000.0));
        rescue.borrow(60_000.0, Condition::Taxes, NEXT_HELP);
        for _ in 0..EMERGENCY_MONTHS {
            rescue.note(&bad);
        }
        let again = rescue.offer(&bad, 2 * NEXT_HELP);
        assert_eq!(again, Err(RescueRefusal::TooMuch));
    }
}
