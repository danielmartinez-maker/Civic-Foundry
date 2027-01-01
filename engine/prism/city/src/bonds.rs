//! Money that the city borrows, and how it pays that back.
//!
//! Every bond has the rate of the day it was sold. The city pays interest and a part of the
//! debt each month, so that the last payment is the last of the debt. What it cannot pay is
//! added to the debt.

use crate::Invalid;
use prism_domain::compat::city_save::{SavedBond, Settlement};
use prism_world::js_math::round;

use crate::budget::interest_rate;
use crate::credit_history::Terms;
use crate::homes::level_payment;
use crate::rescue::FORGIVEN;

/// How many months a bond can run.
pub const TERMS: [u32; 3] = [24, 60, 120];
/// The smallest bond.
pub const LEAST: f64 = 10_000.0;
/// The reasons for payments on bonds. See also `budget::DEBT_SERVICE`.
pub const BOND_ISSUE: &str = "Municipal bond issue";
pub const EARLY_REPAYMENT: &str = "Early bond repayment";
/// How many a city can have at once.
pub const MOST_BONDS: usize = 12;
/// What lenders trust any city with, and for how many months of income they lend more.
const BASE_LIMIT: f64 = 50_000.0;
const MONTHS_OF_INCOME: f64 = 24.0;
/// What lenders ask on top for each of the terms.
const TERM_PREMIUMS: [f64; TERMS.len()] = [0.0, 0.005, 0.01];
/// What the rate rises by if the city borrows all it can.
const FULL_DEBT_PREMIUM: f64 = 0.03;
/// What lenders ask to change the rate of a bond, as a share of what the city owes on it.
const REFINANCING_FEE: f64 = 0.01;
/// For less time than that, lenders do not write a new contract.
const LEAST_EXTENSION: u32 = 12;
/// No city ever paid this much.
const HIGHEST_RATE: f64 = 0.2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bond {
    /// Bonds count up from 1.
    pub number: u32,
    /// What the city got for it.
    pub principal: f64,
    /// What the city still owes.
    pub balance: f64,
    /// Each year.
    pub rate: f64,
    pub months: u32,
    pub months_left: u32,
}

/// What a new bond would cost.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Offer {
    pub amount: f64,
    pub months: u32,
    pub rate: f64,
    pub payment: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BondRefusal {
    /// Too small, or not whole dollars.
    Amount,
    Term,
    /// More than lenders trust the city with.
    Limit,
    /// The city did not pay all it had to in the last settlement.
    MissedPayments,
    TooMany,
    /// The council allows none after a defeat in an election.
    Council,
    /// The region allows none while the city owes it money.
    Region,
    /// The city did not pay its last bonds back, and nobody has forgotten that.
    Defaulted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepayRefusal {
    NoBond,
    InsufficientFunds,
}

/// What a lower rate for a bond would change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Refinancing {
    pub rate: f64,
    pub fee: f64,
    /// What the city pays less until the bond is paid back, after the fee.
    pub saved: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefinancingRefusal {
    NoBond,
    /// Nobody would lend to the city.
    Lenders(BondRefusal),
    /// The fee is more than the city would save.
    NotCheaper,
    InsufficientFunds,
}

/// What more time for a bond would change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extension {
    /// From now on.
    pub months: u32,
    pub rate: f64,
    pub fee: f64,
    pub payment: f64,
    /// What the city pays more until the bond is paid back, with the fee.
    pub more: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExtensionRefusal {
    NoBond,
    /// Nobody would lend to the city.
    Lenders(BondRefusal),
    /// No bond runs for so much longer.
    Longest,
    /// The city would not pay less each month.
    NotLower,
    InsufficientFunds,
}

/// What was due on all bonds in a month, and what the city paid of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DebtService {
    pub due: f64,
    pub paid: f64,
}

/// The bonds that are not paid back yet, oldest first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bonds {
    list: Vec<Bond>,
}

fn cents(amount: f64) -> f64 {
    round(amount * 100.0) / 100.0
}

/// The most that lenders let a city owe that nobody knows, with what it earned in the last settlement.
pub fn limit(settlement: &Settlement) -> f64 {
    let Settlement {
        tax_revenue,
        transit_fare_revenue,
        toll_revenue,
        water_revenue,
        sewage_revenue,
        room_tax_revenue,
        ..
    } = settlement;
    BASE_LIMIT
        + MONTHS_OF_INCOME
            * (tax_revenue
                + transit_fare_revenue
                + toll_revenue
                + water_revenue
                + sewage_revenue
                + room_tax_revenue)
}

impl Bond {
    /// Interest for this month.
    fn interest(&self) -> f64 {
        cents(self.balance * self.rate / 12.0)
    }

    /// What is due this month, with interest.
    pub fn payment(&self) -> f64 {
        let owed = self.balance + self.interest();
        if self.months_left <= 1 {
            return owed;
        }
        let part = level_payment(self.balance, self.rate, f64::from(self.months_left));
        f64::min(cents(part), owed)
    }
}

/// What lenders ask of a city that will owe this much, for a bond with one of the `TERMS`.
fn rate_of(
    owed: f64,
    months: u32,
    settlement: &Settlement,
    terms: Terms,
) -> Result<f64, BondRefusal> {
    let term = TERMS.iter().position(|&it| it == months);
    let term = term.ok_or(BondRefusal::Term)?;
    if settlement.unpaid_operating_cost > 0.0 || settlement.unpaid_debt_service > 0.0 {
        return Err(BondRefusal::MissedPayments);
    }
    let share = (owed + terms.claims) / (limit(settlement) * terms.limit);
    if share > terms.part {
        return Err(BondRefusal::Limit);
    }
    let premiums = TERM_PREMIUMS[term] + FULL_DEBT_PREMIUM * share + terms.premium;
    Ok(interest_rate(settlement) + premiums)
}

/// What the city still owes on a bond after a default.
fn kept(bond: &Bond) -> f64 {
    cents(bond.balance * (1.0 - FORGIVEN))
}

impl Bonds {
    pub(crate) fn load(saved: &[SavedBond]) -> Result<Self, Invalid> {
        if saved.len() > MOST_BONDS {
            return Err(Invalid("bonds"));
        }
        let mut list: Vec<Bond> = Vec::with_capacity(saved.len());
        for it in saved {
            let is_next = it.number > list.last().map_or(0, |last| last.number);
            let is_amount = |amount: f64| amount.is_finite() && amount > 0.0;
            let is_valid = is_next
                && is_amount(it.principal)
                && it.principal >= LEAST
                && is_amount(it.balance)
                && it.rate > 0.0
                && it.rate <= HIGHEST_RATE
                && TERMS.contains(&it.months)
                && (1..=it.months).contains(&it.months_left);
            if !is_valid {
                return Err(Invalid("bonds"));
            }
            list.push(Bond {
                number: it.number,
                principal: it.principal,
                balance: it.balance,
                rate: it.rate,
                months: it.months,
                months_left: it.months_left,
            });
        }
        Ok(Self { list })
    }

    /// Nothing if there are none.
    pub(crate) fn saved(&self) -> Option<Vec<SavedBond>> {
        let saved = self.list.iter().map(|it| SavedBond {
            number: it.number,
            principal: it.principal,
            balance: it.balance,
            rate: it.rate,
            months: it.months,
            months_left: it.months_left,
        });
        (!self.list.is_empty()).then(|| saved.collect())
    }

    /// What the city would not have to pay after `forgive`.
    pub(crate) fn relief(&self) -> f64 {
        self.list
            .iter()
            .map(|it| it.balance - kept(it))
            .fold(0.0, |sum, it| sum + it)
    }

    /// Lenders lose a part of what the city owes them.
    pub(crate) fn forgive(&mut self) {
        for bond in &mut self.list {
            bond.balance = kept(bond);
        }
    }

    pub fn list(&self) -> &[Bond] {
        &self.list
    }

    pub fn owed(&self) -> f64 {
        self.list.iter().map(|it| it.balance).sum()
    }

    /// What all bonds together cost this month.
    pub fn payment(&self) -> f64 {
        self.list.iter().map(Bond::payment).sum()
    }

    /// What lenders ask for a new bond, after the last settlement.
    pub(crate) fn offer(
        &self,
        amount: f64,
        months: u32,
        settlement: &Settlement,
        terms: Terms,
    ) -> Result<Offer, BondRefusal> {
        if !(amount >= LEAST && amount.is_finite() && amount.fract() == 0.0) {
            return Err(BondRefusal::Amount);
        }
        let rate = rate_of(self.owed() + amount, months, settlement, terms)?;
        if self.list.len() >= MOST_BONDS {
            return Err(BondRefusal::TooMany);
        }
        let bond = Bond {
            number: 0,
            principal: amount,
            balance: amount,
            rate,
            months,
            months_left: months,
        };
        Ok(Offer {
            amount,
            months,
            rate,
            payment: bond.payment(),
        })
    }

    pub(crate) fn add(&mut self, offer: &Offer) {
        self.list.push(Bond {
            number: self.list.last().map_or(1, |last| last.number + 1),
            principal: offer.amount,
            balance: offer.amount,
            rate: offer.rate,
            months: offer.months,
            months_left: offer.months,
        });
    }

    /// What it would change to give a bond the rate of today. The rest stays as it is.
    pub(crate) fn refinancing(
        &self,
        number: u32,
        settlement: &Settlement,
        terms: Terms,
    ) -> Result<Refinancing, RefinancingRefusal> {
        let bond = self.list.iter().find(|it| it.number == number);
        let bond = bond.ok_or(RefinancingRefusal::NoBond)?;
        let rate = rate_of(self.owed(), bond.months, settlement, terms);
        let rate = rate.map_err(RefinancingRefusal::Lenders)?;
        let fee = cents(bond.balance * REFINANCING_FEE);
        let less = bond.payment() - Bond { rate, ..*bond }.payment();
        let saved = less * f64::from(bond.months_left) - fee;
        if saved <= 0.0 {
            return Err(RefinancingRefusal::NotCheaper);
        }
        Ok(Refinancing { rate, fee, saved })
    }

    pub(crate) fn refinance(&mut self, number: u32, offer: &Refinancing) {
        for bond in self.list.iter_mut().filter(|it| it.number == number) {
            bond.rate = offer.rate;
        }
    }

    /// What it would change to pay a bond back over the next longer term, at the rate of today.
    pub(crate) fn extension(
        &self,
        number: u32,
        settlement: &Settlement,
        terms: Terms,
    ) -> Result<Extension, ExtensionRefusal> {
        let bond = self.list.iter().find(|it| it.number == number);
        let bond = bond.ok_or(ExtensionRefusal::NoBond)?;
        let is_longer = |it: &u32| *it >= bond.months_left + LEAST_EXTENSION;
        let months = TERMS.into_iter().find(is_longer);
        let months = months.ok_or(ExtensionRefusal::Longest)?;
        let rate = rate_of(self.owed(), months, settlement, terms);
        let rate = rate.map_err(ExtensionRefusal::Lenders)?;
        let longer = Bond {
            rate,
            months,
            months_left: months,
            ..*bond
        };
        let payment = longer.payment();
        if payment >= bond.payment() {
            return Err(ExtensionRefusal::NotLower);
        }
        let fee = cents(bond.balance * REFINANCING_FEE);
        let in_all = |it: &Bond| it.payment() * f64::from(it.months_left);
        Ok(Extension {
            months,
            rate,
            fee,
            payment,
            more: in_all(&longer) - in_all(bond) + fee,
        })
    }

    pub(crate) fn extend(&mut self, number: u32, offer: &Extension) {
        for bond in self.list.iter_mut().filter(|it| it.number == number) {
            bond.rate = offer.rate;
            bond.months = offer.months;
            bond.months_left = offer.months;
        }
    }

    /// Forgets a bond that is paid back. Returns what the city owed on it.
    pub(crate) fn remove(&mut self, number: u32) -> Option<f64> {
        let at = self.list.iter().position(|it| it.number == number)?;
        Some(self.list.remove(at).balance)
    }

    /// A month goes by. Pays the oldest bonds first, with no more than `cash`.
    pub(crate) fn pay(&mut self, cash: f64) -> DebtService {
        let due = self.payment();
        // Never more than there is, whatever rounding does to the sum.
        let paid = f64::min(due, cash);
        let is_short = due > cash;
        let mut left = cash;
        for bond in &mut self.list {
            let (owed, due) = (bond.balance + bond.interest(), bond.payment());
            let part = if is_short { f64::min(due, left) } else { due };
            left -= part;
            bond.balance = owed - part;
            bond.months_left = u32::max(1, bond.months_left - 1);
        }
        self.list.retain(|it| it.balance > 0.0);
        DebtService { due, paid }
    }
}

#[cfg(test)]
mod tests {
    use prism_domain::compat::city_save::SavedTreasury;

    use super::*;
    use crate::budget::{Bill, settle};
    use crate::city::City;
    use crate::credit_history::CreditHistory;
    use crate::treasury::Treasury;

    /// The books of a city that earns this much each month and owes no bills.
    fn earning(taxes: f64) -> Settlement {
        let bill = Bill {
            taxes,
            ..Bill::default()
        };
        let mut treasury = Treasury::from(SavedTreasury {
            balance: 0.0,
            transactions: Vec::new(),
            road_appropriation: None,
        });
        settle(&mut treasury, &bill, &mut Bonds::default())
    }

    fn with(amount: f64, months: u32) -> Bonds {
        let mut bonds = Bonds::default();
        let offer = bonds
            .offer(
                amount,
                months,
                &earning(1e6),
                CreditHistory::default().terms(),
            )
            .unwrap();
        bonds.add(&offer);
        bonds
    }

    #[test]
    fn a_bond_is_paid_back_in_equal_parts_by_the_end_of_its_term() {
        for months in TERMS {
            let mut bonds = with(100_000.0, months);
            let first = bonds.payment();
            let mut paid = 0.0;
            for month in 1..=months {
                assert_eq!(bonds.list().len(), 1, "month {month}");
                let service = bonds.pay(1e9);
                assert_eq!(service.due, service.paid);
                assert!((service.due - first).abs() < 1.5, "{service:?}, {first}");
                paid += service.paid;
            }
            assert!(bonds.list().is_empty(), "{bonds:?}");
            assert!(paid > 100_000.0, "lenders want interest: {paid}");
        }
    }

    #[test]
    fn what_the_city_cannot_pay_is_added_to_the_debt() {
        let mut bonds = with(24_000.0, 24);
        let (due, owed) = (bonds.payment(), bonds.owed());
        let interest = bonds.list()[0].interest();
        assert_eq!(bonds.pay(0.0), DebtService { due, paid: 0.0 });
        assert_eq!(bonds.owed(), owed + interest);
        assert!(bonds.payment() > due, "fewer months for more debt");
        // The debt stays until it is paid, also after the term.
        for _ in 0..40 {
            bonds.pay(0.0);
        }
        let all = bonds.payment();
        assert_eq!(all, bonds.owed() + bonds.list()[0].interest());
        assert_eq!(
            bonds.pay(all),
            DebtService {
                due: all,
                paid: all
            }
        );
        assert!(bonds.list().is_empty());
    }

    #[test]
    fn a_city_never_pays_more_than_it_has() {
        for cash in 0..400 {
            let mut bonds = with(24_000.0, 24);
            for amount in [13_333.0, 17_771.0] {
                let offer = bonds
                    .offer(amount, 60, &earning(1e6), CreditHistory::default().terms())
                    .unwrap();
                bonds.add(&offer);
            }
            let cash = f64::from(cash) * 5.37;
            let service = bonds.pay(cash);
            assert!(service.paid <= cash, "{service:?}");
            assert_eq!(service.paid == service.due, service.due <= cash);
        }
    }

    #[test]
    fn the_oldest_bond_is_paid_first() {
        let mut bonds = with(24_000.0, 24);
        let offer = bonds
            .offer(
                48_000.0,
                60,
                &earning(1e6),
                CreditHistory::default().terms(),
            )
            .unwrap();
        bonds.add(&offer);
        let first = bonds.list()[0].payment();
        let owed = bonds.list()[1].balance;
        bonds.pay(first);
        assert_eq!(bonds.list()[0].months_left, 23);
        assert!(bonds.list()[0].balance < 24_000.0);
        assert!(bonds.list()[1].balance > owed);
    }

    #[test]
    fn lenders_look_at_income_and_debt() {
        let none = Bonds::default();
        let (poor, rich) = (earning(0.0), earning(10_000.0));
        assert_eq!(limit(&poor), 50_000.0);
        assert_eq!(limit(&rich), 290_000.0);
        assert_eq!(
            none.offer(60_000.0, 24, &poor, CreditHistory::default().terms()),
            Err(BondRefusal::Limit)
        );
        let rate = |bonds: &Bonds, amount, months| {
            let offer = bonds
                .offer(amount, months, &rich, CreditHistory::default().terms())
                .unwrap();
            offer.rate
        };
        assert!(rate(&none, 20_000.0, 120) > rate(&none, 20_000.0, 24));
        assert!(rate(&none, 200_000.0, 24) > rate(&none, 20_000.0, 24));
        let indebted = with(200_000.0, 24);
        assert!(rate(&indebted, 20_000.0, 24) > rate(&none, 20_000.0, 24));
        let more = indebted.offer(100_000.0, 24, &rich, CreditHistory::default().terms());
        assert_eq!(more, Err(BondRefusal::Limit));
        for amount in [0.0, -1e5, 9_999.0, 10_000.5, f64::NAN, f64::INFINITY] {
            let result = none.offer(amount, 24, &rich, CreditHistory::default().terms());
            assert!(result.is_err(), "{amount}");
        }
        assert_eq!(
            none.offer(2e4, 25, &rich, CreditHistory::default().terms()),
            Err(BondRefusal::Term)
        );
        let mut many = Bonds::default();
        for _ in 0..MOST_BONDS {
            let offer = many
                .offer(LEAST, 24, &earning(1e6), CreditHistory::default().terms())
                .unwrap();
            many.add(&offer);
        }
        let result = many.offer(LEAST, 24, &earning(1e6), CreditHistory::default().terms());
        assert_eq!(result, Err(BondRefusal::TooMany));
    }

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    /// Whether every payment follows from the one before.
    fn assert_books_balance(city: &City) {
        let audit = city.treasury.audit();
        assert_eq!(audit.mistakes(), 0);
        assert!(audit.is_current());
    }

    #[test]
    fn a_city_borrows_pays_each_month_and_can_repay_early() {
        let mut city = City::living().ok().unwrap();
        let (cash, before) = (city.treasury.balance(), save(&city));
        assert_eq!(city.issue_bond(1e12, 24), Err(BondRefusal::Limit));
        assert_eq!(city.repay_bond(1), Err(RepayRefusal::NoBond));
        assert!(before == save(&city), "refusals change nothing");

        let offer = city.issue_bond(40_000.0, 24).unwrap();
        assert_eq!(city.treasury.balance(), cash + 40_000.0);
        for _ in 0..50 {
            city.step().unwrap();
        }
        let settlement = *city.last_settlement();
        assert_eq!(settlement.debt_service_cost, offer.payment);
        assert_eq!(settlement.unpaid_debt_service, 0.0);
        let owed = city.bonds().owed();
        assert!(owed < 40_000.0);

        let cash = city.treasury.balance();
        city.treasury.try_debit(cash, "Test".into()).unwrap();
        let refused = city.repay_bond(1);
        assert_eq!(refused, Err(RepayRefusal::InsufficientFunds));
        assert_eq!(city.bonds().owed(), owed);
        city.treasury.credit(cash, "Test".into());
        assert_eq!(city.repay_bond(1), Ok(owed));
        assert_eq!(city.treasury.balance(), cash - owed);
        assert!(city.bonds().list().is_empty());
        assert_books_balance(&city);
    }

    #[test]
    fn a_city_that_misses_payments_cannot_borrow_until_it_pays_again() {
        let mut city = City::living().ok().unwrap();
        city.issue_bond(50_000.0, 24).unwrap();
        // Nothing comes in, so there is nothing for the lenders.
        let rates = *city.taxes().rates();
        let mut none = rates;
        (none.residential, none.commercial, none.industrial) = (0.0, 0.0, 0.0);
        city.set_taxes(none).unwrap();
        let cash = city.treasury.balance();
        city.treasury.try_debit(cash, "Test".into()).unwrap();
        for _ in 0..50 {
            city.step().unwrap();
        }
        assert!(city.last_settlement().unpaid_debt_service > 0.0);
        assert!(city.bonds().owed() > 50_000.0);
        let refused = city.issue_bond(LEAST, 24);
        assert_eq!(refused, Err(BondRefusal::MissedPayments));
        city.treasury.credit(1e6, "Test".into());
        for _ in 0..50 {
            city.step().unwrap();
        }
        assert_eq!(city.last_settlement().unpaid_debt_service, 0.0);
        assert_books_balance(&city);
    }

    #[test]
    fn debts_survive_saves() {
        let mut city = City::living().ok().unwrap();
        assert!(city.saved().city.bonds.is_none());
        city.issue_bond(20_000.0, 60).unwrap();
        city.issue_bond(15_000.0, 24).unwrap();
        for _ in 0..70 {
            city.step().unwrap();
        }
        let saved = save(&city);
        let mut other = City::load(&saved).unwrap();
        assert_eq!(other.bonds(), city.bonds());
        for _ in 0..120 {
            city.step().unwrap();
            other.step().unwrap();
        }
        assert!(save(&city) == save(&other));
    }

    #[test]
    fn debts_that_cannot_be_are_refused() {
        let mut city = City::living().ok().unwrap();
        city.issue_bond(20_000.0, 60).unwrap();
        city.issue_bond(15_000.0, 24).unwrap();
        let mut saved = serde_json::to_value(city.saved()).unwrap();
        let bonds = saved["bonds"].take();
        let mut load = |bonds| {
            saved["bonds"] = bonds;
            City::load(&serde_json::to_vec(&saved).unwrap())
        };
        assert!(load(bonds.clone()).is_ok());
        for (field, value) in [
            ("number", 0.into()),
            ("number", 2.into()),
            ("principal", 1.0.into()),
            ("balance", 0.0.into()),
            ("balance", (-5.0).into()),
            ("rate", 0.0.into()),
            ("rate", 3.0.into()),
            ("months", 25.into()),
            ("monthsLeft", 0.into()),
            ("monthsLeft", 61.into()),
        ] {
            let mut wrong: serde_json::Value = bonds.clone();
            wrong[0][field] = value;
            assert!(load(wrong.clone()).is_err(), "{wrong}");
        }
        let one = bonds[0].clone();
        let too_many = (1..=MOST_BONDS as u32 + 1).map(|number| {
            let mut bond = one.clone();
            bond["number"] = number.into();
            bond
        });
        assert!(load(too_many.collect()).is_err());
    }
}
