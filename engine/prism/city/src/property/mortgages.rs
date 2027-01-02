//! Loans that residents take to buy homes.

use crate::Invalid;
use std::collections::{HashMap, HashSet};

use prism_domain::households::Band;
use prism_domain::property::{BandCounts, SavedMortgage, SavedMortgages};
use prism_world::drainage::Grid;

use super::home_market::Sale;
use super::ledger::Ledger;
use super::{are_counts, cents, whole};
use crate::homes::{Address, BANDS, BandProfile, level_payment};

/// Rates are in millionths.
const RATE_SCALE: f64 = 1_000_000.0;
const MONTHS: i64 = 360;
const LOANS_ON_PAGE: usize = 12;
/// Share of the income that can go to a home.
const LARGEST_BURDEN: f64 = 0.36;
/// Interest on top of the usual rate.
const SPREAD: f64 = 0.005;
/// Loans for more than this share of the price cost more.
const SAFE_LOAN: f64 = 0.8;
const RISKY_SPREAD: f64 = 0.0075;
/// No bank lends more than this share of the price.
const LARGEST_LOAN: f64 = 0.965;
/// Of the price, each year.
const PROPERTY_TAX: f64 = 0.0075;
const INSURANCE: f64 = 0.0035;
const MAINTENANCE: f64 = 0.004;

/// The share of the price that people of a band want to borrow, and how many months of
/// income they have saved.
const fn habits(band: Band) -> (f64, f64) {
    match band {
        Band::Lower => (LARGEST_LOAN, 4.0),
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
    fn offer(&self, worth: f64, interest_rate: f64) -> LoanOffer {
        LoanOffer {
            number: self.number,
            balance: self.balance,
            rate: self.rate,
            payment: self.payment,
            terms: self.cheaper(worth, interest_rate),
        }
    }

    /// The loan with the lowest payment that is paid back just as soon and costs less.
    fn cheaper(&self, worth: f64, interest_rate: f64) -> Result<NewLoan, NoOffer> {
        let is_known = |value: f64| value.is_finite() && value > 0.0;
        if !is_known(worth) || !is_known(interest_rate) || interest_rate > 1.0 {
            return Err(NoOffer::NoMarket);
        }
        let balance = self.balance;
        let share = balance as f64 / 100.0 / worth;
        if share > LARGEST_LOAN {
            return Err(NoOffer::TooLarge);
        }
        let rate = whole(rate_for(share, interest_rate) * RATE_SCALE);
        if rate >= self.rate {
            return Err(NoOffer::NotCheaper);
        }
        let left = MONTHS - self.months_paid;
        let old = Payoff::with_rest(balance, self.rate, self.payment, left);
        let old = old.ok_or(NoOffer::UnclearPayoff)?;
        let pay = |payment| Payoff::of(balance, rate, payment, old.months);

        let mut low = month_of_interest(balance, rate) + 1;
        let mut high = self.payment - 1;
        if low > high || pay(high).is_none() {
            return Err(NoOffer::TakesLonger);
        }
        while low < high {
            let middle = low + (high - low) / 2;
            if pay(middle).is_some() {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        let new = pay(low).filter(|new| new.interest < old.interest);
        let new = new.ok_or(NoOffer::SavesNothing)?;
        let upkeep = Upkeep::of(worth);
        let monthly = low as f64 / 100.0 + upkeep.tax + upkeep.insurance + upkeep.maintenance;
        let income = BandProfile::of(self.band).monthly_income;
        if monthly > income * LARGEST_BURDEN + 1e-9 {
            return Err(NoOffer::TooExpensive);
        }
        Ok(NewLoan {
            rate,
            payment: low,
            months: new.months,
            saved: old.interest - new.interest,
        })
    }
}

/// How a loan ends.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Payoff {
    months: i64,
    interest: i64,
}

impl Payoff {
    /// `None` if the loan is not paid back in this many months.
    fn of(balance: i64, rate: i64, payment: i64, months: i64) -> Option<Self> {
        Self::find(balance, rate, payment, months, false)
    }

    /// The last payment is whatever is left.
    fn with_rest(balance: i64, rate: i64, payment: i64, months: i64) -> Option<Self> {
        Self::find(balance, rate, payment, months, true)
    }

    fn find(
        mut balance: i64,
        rate: i64,
        payment: i64,
        months: i64,
        pays_rest: bool,
    ) -> Option<Self> {
        let mut paid = 0;
        for month in 1..=months {
            let interest = month_of_interest(balance, rate);
            let due = balance + interest;
            paid += interest;
            if !are_counts([due, paid]) {
                return None;
            }
            if payment >= due || pays_rest && month == months {
                return Some(Self {
                    months: month,
                    interest: paid,
                });
            }
            let is_enough = payment > interest || pays_rest && payment == interest;
            if !is_enough {
                return None;
            }
            balance = due - payment;
        }
        None
    }
}

/// A loan that could replace another, in cents and millionths.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewLoan {
    pub rate: i64,
    pub payment: i64,
    /// Until it is paid back.
    pub months: i64,
    /// The interest that the owner no longer pays.
    pub saved: i64,
}

/// Why a loan cannot be replaced.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NoOffer {
    NoMarket,
    TooLarge,
    NotCheaper,
    UnclearPayoff,
    TakesLonger,
    SavesNothing,
    TooExpensive,
}

/// A loan, and what could replace it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoanOffer {
    pub number: i64,
    pub balance: i64,
    pub rate: i64,
    pub payment: i64,
    pub terms: Result<NewLoan, NoOffer>,
}

/// A page of the loans in a building.
#[derive(Clone, Debug, PartialEq)]
pub struct LoanOffers {
    /// On all pages.
    pub count: usize,
    /// From 0.
    pub page: usize,
    pub pages: usize,
    pub offers: Vec<LoanOffer>,
}

impl Default for LoanOffers {
    fn default() -> Self {
        Self {
            count: 0,
            page: 0,
            pages: 1,
            offers: Vec::new(),
        }
    }
}

/// Why a loan was not replaced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoanRefusal {
    /// Nobody owns a home there.
    Property,
    Loan,
    NoOffer(NoOffer),
    Changed,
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
    pub fn load(saved: SavedMortgages, grid: &Grid) -> Result<Self, Invalid> {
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
            .ok_or(Invalid("property"))?;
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
            .ok_or(Invalid("property"))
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
            let (interest, payment) =
                scheduled_payment(loan.balance, loan.rate, loan.payment, loan.months_paid);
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

    /// What everyone together still has to repay, in cents, without interest.
    pub(crate) fn outstanding(&self) -> i64 {
        self.loans.iter().map(|it| it.balance).sum()
    }

    pub fn at(&self, address: Address) -> HomeLoans {
        let loans = self.loans.iter().filter(|loan| loan.address == address);
        let sum = |of: fn(&Mortgage) -> i64| loans.clone().map(of).sum::<i64>() as f64;
        let count = loans.clone().count() as f64;
        if count == 0.0 {
            return HomeLoans::default();
        }
        HomeLoans {
            balances: loans.clone().map(|it| it.balance as f64 / 100.0).collect(),
            outstanding: sum(|it| it.balance) / 100.0,
            average_rate: sum(|it| it.rate) / count / RATE_SCALE,
            average_payment: sum(|it| it.payment) / count / 100.0,
        }
    }

    /// One page of the loans in a building, with what each could be replaced with. `worth` is
    /// what a home should cost.
    pub fn offers(
        &self,
        address: Address,
        worth: f64,
        interest_rate: f64,
        page: usize,
    ) -> LoanOffers {
        let loans = self.loans.iter().filter(|loan| loan.address == address);
        let count = loans.clone().count();
        let pages = usize::max(1, count.div_ceil(LOANS_ON_PAGE));
        let page = usize::min(page, pages - 1);
        let shown = loans.skip(page * LOANS_ON_PAGE).take(LOANS_ON_PAGE);
        LoanOffers {
            count,
            page,
            pages,
            offers: shown.map(|it| it.offer(worth, interest_rate)).collect(),
        }
    }

    /// Replaces a loan. The new one pays the old one back, so no money is left over.
    pub fn accept(
        &mut self,
        address: Address,
        offer: &LoanOffer,
        worth: f64,
        interest_rate: f64,
        tick: i64,
    ) -> Result<(), LoanRefusal> {
        let is_it = |it: &Mortgage| it.address == address && it.number == offer.number;
        let at = self.loans.iter().position(is_it);
        let at = at.ok_or(LoanRefusal::Loan)?;
        let loan = &self.loans[at];
        let live = loan.offer(worth, interest_rate);
        let terms = live.terms.map_err(LoanRefusal::NoOffer)?;
        if live != *offer {
            return Err(LoanRefusal::Changed);
        }
        let new = Mortgage {
            number: self.next_loan,
            address,
            band: loan.band,
            principal: loan.balance,
            balance: loan.balance,
            rate: terms.rate,
            payment: terms.payment,
            originated_tick: tick,
            months_paid: 0,
        };
        self.loans.remove(at);
        self.loans.push(new);
        self.next_loan += 1;
        Ok(())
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

/// The loans for homes in a building.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HomeLoans {
    /// What is still owed for each, in whole currency.
    pub balances: Vec<f64>,
    /// Together.
    pub outstanding: f64,
    pub average_rate: f64,
    pub average_payment: f64,
}

/// What loans are for, compared with what homes are worth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Equity {
    pub sum: f64,
    /// Loans for more than the home is worth.
    pub underwater: usize,
    /// Loans that are too large for a bank to lend now.
    pub above_limit: usize,
}

impl HomeLoans {
    /// `worth` is what each home should cost.
    pub fn equity(&self, worth: f64) -> Equity {
        let owed = self.balances.iter();
        let outstanding = owed.clone().fold(0.0, |sum, owed| sum + owed);
        Equity {
            sum: worth * self.balances.len() as f64 - outstanding,
            underwater: owed.clone().filter(|&&owed| owed > worth).count(),
            above_limit: owed.filter(|&&owed| owed / worth > LARGEST_LOAN).count(),
        }
    }
}

/// What a home costs besides its loan, each month.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Upkeep {
    pub tax: f64,
    pub insurance: f64,
    pub maintenance: f64,
}

impl Upkeep {
    pub fn of(price: f64) -> Self {
        let monthly = |rate: f64| price * rate / 12.0;
        Self {
            tax: monthly(PROPERTY_TAX),
            insurance: monthly(INSURANCE),
            maintenance: monthly(MAINTENANCE),
        }
    }
}

/// The yearly rate for a loan of this share of the price.
fn rate_for(share: f64, interest_rate: f64) -> f64 {
    let risk = if share > SAFE_LOAN { RISKY_SPREAD } else { 0.0 };
    interest_rate + SPREAD + risk
}

/// None for people who lack the savings to pay the rest.
fn quote(band: Band, price: f64, interest_rate: f64) -> Option<Loan> {
    let (share, savings) = habits(band);
    let income = BandProfile::of(band).monthly_income;
    let upkeep = Upkeep::of(price);
    let upkeep = upkeep.tax + upkeep.insurance + upkeep.maintenance;
    let affordable = f64::max(0.0, income * LARGEST_BURDEN - upkeep);
    let payment_of = |loan: f64, rate: f64| level_payment(loan, rate, MONTHS as f64);
    let mut loan = price * share;
    let mut rate = rate_for(share, interest_rate);
    let per_unit = payment_of(1.0, rate);
    if loan * per_unit > affordable {
        loan = affordable / per_unit;
    }
    if price > 0.0 && loan / price <= SAFE_LOAN {
        rate = rate_for(loan / price, interest_rate);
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

/// Contractual installment used by both actual servicing and the read-only forecast.
fn scheduled_payment(balance: i64, rate: i64, contracted: i64, months_paid: i64) -> (i64, i64) {
    let interest = month_of_interest(balance, rate);
    let due = balance + interest;
    let payment = if months_paid + 1 >= MONTHS {
        due
    } else {
        i64::min(contracted, due)
    };
    (interest, payment)
}

pub mod collateral;
pub mod runoff;

#[cfg(test)]
mod runoff_tests {
    use super::*;

    #[test]
    fn contractual_runoff_matches_twelve_actual_servicing_rounds() {
        let loan = |number, cell, band, balance, rate, payment, months_paid| Mortgage {
            number,
            address: Address::new(cell, 10),
            band,
            principal: balance,
            balance,
            rate,
            payment,
            originated_tick: 1,
            months_paid,
        };
        let book = Mortgages {
            loans: vec![
                loan(1, 1, Band::Lower, 12_000, 0, 1_000, 0),
                loan(2, 1, Band::Middle, 20_000, 120_000, 1_000, 359),
                loan(3, 2, Band::Upper, 50_000, 60_000, 500, 0),
            ],
            next_loan: 4,
            ..Mortgages::default()
        };
        let saved = book.saved();
        let forecast = book.contractual_runoff();
        assert_eq!(book.saved(), saved);
        assert_eq!(forecast.total[0].opening, 82_000);
        assert_eq!(forecast.total[0].principal, 21_250);
        assert_eq!(forecast.total[0].interest, 450);
        assert_eq!(forecast.total[0].maturities, 1);
        assert_eq!(forecast.bands[1][0].closing, 0);
        assert_eq!(forecast.bands[0][11].maturities, 1);

        let mut actual = book.clone();
        let mut ledger = Ledger::default();
        let owned = HashMap::from([(1, 2), (2, 1)]);
        for (at, scheduled) in forecast.total.iter().enumerate() {
            let opening = actual.outstanding();
            let before = actual.saved();
            let balances = ledger.saved().balances;
            actual.run_month(&owned, &mut ledger);
            let after = actual.saved();
            let after_balances = ledger.saved().balances;
            assert_eq!(scheduled.opening, i128::from(opening));
            assert_eq!(scheduled.closing, i128::from(actual.outstanding()));
            assert_eq!(
                scheduled.principal,
                i128::from(after.principal_repaid - before.principal_repaid)
            );
            assert_eq!(
                scheduled.interest,
                i128::from(after.interest_paid - before.interest_paid)
            );
            assert_eq!(
                scheduled.cash(),
                i128::from(after_balances.lenders - balances.lenders)
            );
            assert_eq!(
                scheduled.cash(),
                i128::from(balances.households - after_balances.households)
            );
            assert_eq!(scheduled.maturities, before.loans.len() - after.loans.len());
            assert_eq!(scheduled.opening, scheduled.principal + scheduled.closing);
            assert_eq!(
                scheduled.opening,
                forecast
                    .bands
                    .iter()
                    .map(|band| band[at].opening)
                    .sum::<i128>()
            );
            assert_eq!(
                scheduled.principal,
                forecast
                    .bands
                    .iter()
                    .map(|band| band[at].principal)
                    .sum::<i128>()
            );
            assert_eq!(
                scheduled.interest,
                forecast
                    .bands
                    .iter()
                    .map(|band| band[at].interest)
                    .sum::<i128>()
            );
            assert_eq!(
                scheduled.closing,
                forecast
                    .bands
                    .iter()
                    .map(|band| band[at].closing)
                    .sum::<i128>()
            );
            assert_eq!(
                scheduled.maturities,
                forecast
                    .bands
                    .iter()
                    .map(|band| band[at].maturities)
                    .sum::<usize>()
            );
        }
        assert_eq!(book.saved(), saved);
    }

    #[test]
    fn contractual_runoff_empty_is_exact_zero() {
        let book = Mortgages::default();
        let forecast = book.contractual_runoff();
        for month in forecast.total.iter().chain(forecast.bands.iter().flatten()) {
            assert_eq!(month.opening, 0);
            assert_eq!(month.closing, 0);
            assert_eq!(month.cash(), 0);
            assert_eq!(month.maturities, 0);
        }
    }
}
