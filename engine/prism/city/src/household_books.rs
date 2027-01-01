//! Where the money of households comes from and goes to.
//!
//! Every cent has someone who pays it and someone who gets it, so all accounts together are
//! always zero, and what households have here is what they have at home. Firms and landlords
//! count in units of their own, see `economy::accounts` and `property::ledger`.

use crate::Invalid;
use prism_domain::js_math::round;
use prism_domain::people::{Month, SavedBooks};

use crate::family_allowance::CITY_SHARE;

/// Who pays and gets money.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Party {
    /// Savings less debts.
    Households,
    Employers,
    /// Funds that pay pensions, grants and help for people without work, and what the
    /// country pays for families and rents.
    Funds,
    City,
    Landlords,
    /// Banks and others that owners of homes pay, and that lose what nobody pays back.
    Banks,
    /// All that people need besides a home.
    Shops,
    /// Other towns, from where people bring money and where they take it.
    Elsewhere,
}

pub const PARTIES: usize = 8;

/// Far more than all households of a city have, in cents.
const MOST_IN_A_MONTH: i64 = 1 << 53;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Books {
    balances: [i64; PARTIES],
    /// The last one.
    pub month: Month,
}

impl Books {
    /// The books of people who already have so much, less what they owe.
    pub(crate) fn open(wealth: i64) -> Self {
        let mut books = Self::default();
        books.post(Party::Elsewhere, Party::Households, wealth);
        books
    }

    /// `wealth` is what all households have, less what they owe.
    pub(crate) fn load(saved: Option<&SavedBooks>, wealth: i64) -> Result<Self, Invalid> {
        let Some(saved) = saved else {
            return Ok(Self::open(wealth));
        };
        let SavedBooks { balances, month } = *saved;
        let sum: i128 = balances.iter().map(|&it| i128::from(it)).sum();
        let is_valid = sum == 0 && balances[Party::Households as usize] == wealth;
        let amounts = [
            month.wages,
            month.support,
            month.allowance,
            month.living,
            month.rent,
            month.public_rent,
            month.homes,
            month.rent_aid,
            month.written_off,
            month.interest,
            month.car_tax,
            month.wage_tax,
            month.debt_help,
        ];
        let is_valid = is_valid && amounts.iter().all(|it| (0..=MOST_IN_A_MONTH).contains(it));
        is_valid
            .then_some(Self { balances, month })
            .ok_or(Invalid("books"))
    }

    /// `None` if the books just say what loading works out by itself.
    pub(crate) fn saved(&self) -> Option<SavedBooks> {
        let opened = Self::open(self.balance(Party::Households));
        (*self != opened).then_some(SavedBooks {
            balances: self.balances,
            month: self.month,
        })
    }

    pub fn balance(&self, of: Party) -> i64 {
        self.balances[of as usize]
    }

    /// What all accounts add up to, which is always zero.
    pub fn sum(&self) -> i64 {
        self.balances.iter().sum()
    }

    pub(crate) fn post(&mut self, from: Party, to: Party, cents: i64) {
        self.balances[from as usize] -= cents;
        self.balances[to as usize] += cents;
    }

    /// Books what landlords got for people with low incomes this month. The country pays
    /// what the city does not.
    pub(crate) fn pay_aid(&mut self, cents: i64, by_city: i64) {
        self.post(Party::City, Party::Landlords, by_city);
        self.post(Party::Funds, Party::Landlords, cents - by_city);
        self.month.rent_aid = cents;
    }

    /// Books debts that banks will never get back this month, of so many households.
    pub(crate) fn write_off(&mut self, cents: i64, bankruptcies: u32) {
        self.post(Party::Banks, Party::Households, cents);
        self.month.written_off = cents;
        self.month.bankruptcies = bankruptcies;
    }

    /// Books what households got and paid in a month.
    pub(crate) fn close_month(&mut self, month: Month) {
        use Party::*;
        self.post(Employers, Households, month.wages);
        self.post(Funds, Households, month.support);
        let by_city = round(month.allowance as f64 * CITY_SHARE) as i64;
        self.post(City, Households, by_city);
        self.post(Funds, Households, month.allowance - by_city);
        self.post(Households, Shops, month.living);
        self.post(Households, Landlords, month.rent);
        self.post(Households, City, month.public_rent);
        self.post(Households, Banks, month.homes);
        self.post(Banks, Households, month.interest);
        self.post(Households, City, month.car_tax);
        self.post(Households, City, month.wage_tax);
        self.post(City, Households, month.debt_help);
        self.month = month;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cent_has_two_sides() {
        let mut books = Books::open(500);
        assert_eq!((books.balance(Party::Households), books.sum()), (500, 0));
        assert_eq!(books.saved(), None);
        books.close_month(Month {
            wages: 1_000,
            rent: 300,
            living: 600,
            ..Month::default()
        });
        assert_eq!((books.balance(Party::Households), books.sum()), (600, 0));
        let saved = books.saved().unwrap();
        let loaded = Books::load(Some(&saved), 600).unwrap();
        assert_eq!(loaded, books);
    }

    #[test]
    fn books_that_do_not_add_up_are_refused() {
        let mut saved = SavedBooks {
            balances: [600, 0, 0, 0, 0, 0, 0, -600],
            month: Month::default(),
        };
        assert!(Books::load(Some(&saved), 600).is_ok());
        assert_eq!(Books::load(Some(&saved), 601), Err(Invalid("books")));
        saved.month.rent = -1;
        assert_eq!(Books::load(Some(&saved), 600), Err(Invalid("books")));
        saved.month.rent = 0;
        saved.balances[1] = 5;
        assert_eq!(Books::load(Some(&saved), 600), Err(Invalid("books")));
        saved.balances[1] = i64::MAX;
        saved.balances[2] = i64::MAX;
        assert_eq!(Books::load(Some(&saved), 600), Err(Invalid("books")));
    }
}
