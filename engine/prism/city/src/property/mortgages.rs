//! Loans that residents take to buy homes.

use std::collections::{HashMap, HashSet};

use prism_domain::households::Band;
use prism_domain::property::{BandCounts, SavedMortgage, SavedMortgages};
use prism_world::drainage::Grid;

use super::home_market::Sale;
use super::ledger::Ledger;
use super::{InvalidProperty, are_counts, cents, whole};
use crate::homes::{Address, BANDS, BandProfile, level_payment};

/// Rates are in millionths.
const RATE_SCALE: f64 = 1_000_000.0;
const MONTHS: i64 = 360;
/// Share of the income that can go to a home.
const LARGEST_BURDEN: f64 = 0.36;
/// Interest on top of the usual rate.
const SPREAD: f64 = 0.005;
/// Loans for more than this share of the price cost more.
const SAFE_LOAN: f64 = 0.8;
const RISKY_SPREAD: f64 = 0.0075;
/// Of the price, each year.
const PROPERTY_TAX: f64 = 0.0075;
const INSURANCE: f64 = 0.0035;
const MAINTENANCE: f64 = 0.004;

/// The share of the price that people of a band want to borrow, and how many months of
/// income they have saved.
const fn habits(band: Band) -> (f64, f64) {
    match band {
        Band::Lower => (0.965, 4.0),
        Band::Middle => (0.9, 10.0),
        Band::Upper => (0.8, 30.0),
    }
}

/// See `SavedMortgage`.
#[derive(Clone, Debug, PartialEq)]
struct Mortgage {
    number: i64,
    address: Address,
    band: Band,
    principal: i64,
    balance: i64,
    rate: i64,
    payment: i64,
    originated_tick: i64,
    months_paid: i64,
}

impl Mortgage {
    fn interest(&self) -> i64 {
        month_of_interest(self.balance, self.rate)
    }
}

fn month_of_interest(balance: i64, rate: i64) -> i64 {
    whole(balance as f64 * rate as f64 / RATE_SCALE / 12.0)
}

/// What a bank would lend, in whole currency.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Loan {
    amount: f64,
    rate: f64,
    payment: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mortgages {
    /// The oldest first.
    loans: Vec<Mortgage>,
    next_loan: i64,
    originated: i64,
    originated_volume: i64,
    cash_purchases: i64,
    /// By band.
    rejected: [i64; 3],
    interest_paid: i64,
    principal_repaid: i64,
    prepaid: i64,
}

impl Default for Mortgages {
    fn default() -> Self {
        Self {
            loans: Vec::new(),
            next_loan: 1,
            originated: 0,
            originated_volume: 0,
            cash_purchases: 0,
            rejected: [0; 3],
            interest_paid: 0,
            principal_repaid: 0,
            prepaid: 0,
        }
    }
}

impl Mortgages {
    pub fn load(saved: SavedMortgages, grid: &Grid) -> Result<Self, InvalidProperty> {
        let BandCounts {
            lower,
            middle,
            upper,
        } = saved.rejected_applications;
        let rejected = [lower, middle, upper];
        let counts = [
            saved.next_loan,
            saved.originated,
            saved.originated_volume,
            saved.cash_purchases,
            saved.interest_paid,
            saved.principal_repaid,
            saved.prepaid,
        ];
        let mut numbers = HashSet::new();
        let loans = saved.loans.into_iter();
        let loans = loans
            .map(|loan| load_mortgage(&loan, grid))
            .collect::<Option<Vec<_>>>()
            .ok_or(InvalidProperty)?;
        let is_valid = are_counts(counts)
            && saved.next_loan > 0
            && are_counts(rejected)
            && loans
                .iter()
                .all(|loan| loan.number < saved.next_loan && numbers.insert(loan.number));
        is_valid
            .then_some(Self {
                loans,
                next_loan: saved.next_loan,
                originated: saved.originated,
                originated_volume: saved.originated_volume,
                cash_purchases: saved.cash_purchases,
                rejected,
                interest_paid: saved.interest_paid,
                principal_repaid: saved.principal_repaid,
                prepaid: saved.prepaid,
            })
            .ok_or(InvalidProperty)
    }

    pub fn saved(&self) -> SavedMortgages {
        let [lower, middle, upper] = self.rejected;
        let loans = self.loans.iter().map(|loan| SavedMortgage {
            loan_id: format!("mortgage:{}", loan.number),
            building_id: loan.address.building_id(),
            band: loan.band,
            principal: loan.principal,
            balance: loan.balance,
            rate: loan.rate,
            payment: loan.payment,
            originated_tick: loan.originated_tick,
            months_paid: loan.months_paid,
        });
        SavedMortgages {
            loans: loans.collect(),
            next_loan: self.next_loan,
            originated: self.originated,
            originated_volume: self.originated_volume,
            cash_purchases: self.cash_purchases,
            rejected_applications: BandCounts {
                lower,
                middle,
                upper,
            },
            interest_paid: self.interest_paid,
            principal_repaid: self.principal_repaid,
            prepaid: self.prepaid,
        }
    }

    /// Everybody pays for a month. Those who moved out pay everything back.
    /// `owned` says how many homes in a building the residents own.
    pub fn run_month(&mut self, owned: &HashMap<usize, i64>, ledger: &mut Ledger) {
        for loan in &mut self.loans {
            let interest = loan.interest();
            let due = loan.balance + interest;
            let payment = if loan.months_paid + 1 >= MONTHS {
                due
            } else {
                i64::min(loan.payment, due)
            };
            ledger.repay_lenders(payment);
            loan.balance -= payment - interest;
            loan.months_paid += 1;
            self.interest_paid += interest;
            self.principal_repaid += payment - interest;
        }
        self.loans.retain(|loan| loan.balance > 0);

        let mut left = owned.clone();
        self.pay_off(ledger, |loan| {
            let homes = left.entry(loan.address.cell).or_default();
            *homes -= 1;
            *homes < 0
        });
    }

    /// Ends all loans for homes in a building. Returns how many there were.
    pub fn pay_off_building(&mut self, address: Address, ledger: &mut Ledger) -> i64 {
        let before = self.prepaid;
        self.pay_off(ledger, |loan| loan.address == address);
        self.prepaid - before
    }

    fn pay_off(&mut self, ledger: &mut Ledger, mut is_over: impl FnMut(&Mortgage) -> bool) {
        self.loans.retain(|loan| {
            let is_over = is_over(loan);
            if is_over {
                ledger.repay_lenders(loan.balance);
                self.principal_repaid += loan.balance;
                self.prepaid += 1;
            }
            !is_over
        });
    }

    /// Lends to those who bought homes. `owners` are the residents of each band who own
    /// their homes.
    pub fn lend(
        &mut self,
        sales: &[Sale],
        owners: [f64; 3],
        interest_rate: f64,
        tick: i64,
        ledger: &mut Ledger,
    ) {
        for sale in sales {
            for (band, buyers) in BANDS.into_iter().zip(split(sale.homes, owners)) {
                for _ in 0..buyers {
                    self.lend_to(sale, band, interest_rate, tick, ledger);
                }
            }
        }
    }

    /// Whoever cannot get a loan makes way for someone who earns more.
    fn lend_to(
        &mut self,
        sale: &Sale,
        band: Band,
        interest_rate: f64,
        tick: i64,
        ledger: &mut Ledger,
    ) {
        for band in BANDS.into_iter().filter(|other| *other >= band) {
            let Some(loan) = quote(band, sale.price as f64 / 100.0, interest_rate) else {
                self.rejected[band as usize] += 1;
                continue;
            };
            let principal = cents(loan.amount);
            if principal <= 0 {
                break;
            }
            ledger.lend_to_households(principal);
            self.loans.push(Mortgage {
                number: self.next_loan,
                address: sale.address,
                band,
                principal,
                balance: principal,
                rate: whole(loan.rate * RATE_SCALE),
                payment: i64::max(1, cents(loan.payment)),
                originated_tick: tick,
                months_paid: 0,
            });
            self.next_loan += 1;
            self.originated += 1;
            self.originated_volume += principal;
            return;
        }
        self.cash_purchases += 1;
    }
}

/// None for people who lack the savings to pay the rest.
fn quote(band: Band, price: f64, interest_rate: f64) -> Option<Loan> {
    let (share, savings) = habits(band);
    let income = BandProfile::of(band).monthly_income;
    let monthly = |rate: f64| price * rate / 12.0;
    let upkeep = monthly(PROPERTY_TAX) + monthly(INSURANCE) + monthly(MAINTENANCE);
    let rate_for = |share: f64| {
        let risk = if share > SAFE_LOAN { RISKY_SPREAD } else { 0.0 };
        interest_rate + SPREAD + risk
    };
    let affordable = f64::max(0.0, income * LARGEST_BURDEN - upkeep);
    let payment_of = |loan: f64, rate: f64| level_payment(loan, rate, MONTHS as f64);
    let mut loan = price * share;
    let mut rate = rate_for(share);
    let per_unit = payment_of(1.0, rate);
    if loan * per_unit > affordable {
        loan = affordable / per_unit;
    }
    if price > 0.0 && loan / price <= SAFE_LOAN {
        rate = rate_for(loan / price);
    }
    let amount = f64::max(0.0, f64::min(loan, affordable / payment_of(1.0, rate)));
    let is_enough = price - amount <= income * savings + 1e-9;
    is_enough.then(|| Loan {
        amount,
        rate,
        payment: payment_of(amount, rate),
    })
}

/// Splits homes by the shares of `parts`. Those with the largest rest get what is left.
fn split(homes: i64, parts: [f64; 3]) -> [i64; 3] {
    let parts = parts.map(|part| f64::max(0.0, part));
    let total = parts.iter().fold(0.0, |sum, part| sum + part);
    if total <= 0.0 {
        return [0, homes, 0];
    }
    let exact = parts.map(|part| part / total * homes as f64);
    let mut split = exact.map(|share| share.floor() as i64);
    let left = homes - split.iter().sum::<i64>();
    let rest = |at: usize| exact[at] - exact[at].floor();
    let mut order = [0, 1, 2];
    order.sort_by(|&a, &b| rest(b).total_cmp(&rest(a)));
    for at in order.into_iter().take(left as usize) {
        split[at] += 1;
    }
    split
}

fn load_mortgage(saved: &SavedMortgage, grid: &Grid) -> Option<Mortgage> {
    let digits = saved.loan_id.strip_prefix("mortgage:")?;
    let number = digits.parse().ok()?;
    let loan = Mortgage {
        number,
        address: Address::parse(&saved.building_id, grid)?,
        band: saved.band,
        principal: saved.principal,
        balance: saved.balance,
        rate: saved.rate,
        payment: saved.payment,
        originated_tick: saved.originated_tick,
        months_paid: saved.months_paid,
    };
    let numbers = [
        number,
        loan.principal,
        loan.balance,
        loan.rate,
        loan.payment,
        loan.originated_tick,
        loan.months_paid,
    ];
    let is_valid = are_counts(numbers)
        && number.to_string() == digits
        && (1..=loan.principal).contains(&loan.balance)
        && loan.payment > 0
        && loan.rate as f64 <= RATE_SCALE
        && loan.months_paid <= MONTHS * 2
        && loan.payment >= month_of_interest(loan.principal, loan.rate);
    is_valid.then_some(loan)
}
