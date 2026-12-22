//! Who owns land and homes, what homes cost, and who lends for them, from
//! `PropertyMarketSystem.ts`. Money is in cents, unless said otherwise.

pub mod construction;
pub mod displacement;
pub mod home_market;
pub mod ledger;
pub mod mortgages;
pub mod permits;
pub mod units;

use prism_domain::js_math::{MAX_SAFE_INTEGER, round};
use prism_domain::property::{SavedDeal, SavedProperty};
use prism_world::drainage::Grid;

use self::construction::ConstructionLoans;
use self::displacement::Displacements;
use self::home_market::HomeMarket;
use self::ledger::{Deal, Ledger};
use self::mortgages::Mortgages;
use self::permits::Permits;
use crate::developers::Developers;

/// Rents, prices and loans change this often.
pub const TICKS_PER_MONTH: i64 = 50;

/// A save with impossible owners, loans, listings or permits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidProperty;

#[derive(Clone, Debug, PartialEq)]
pub struct Property {
    pub ledger: Ledger,
    pub home_market: HomeMarket,
    pub mortgages: Mortgages,
    pub construction: ConstructionLoans,
    pub permits: Permits,
    pub displacements: Displacements,
}

impl Property {
    pub fn load(
        saved: SavedProperty,
        developers: &Developers,
        grid: &Grid,
        tick: i64,
    ) -> Result<Self, InvalidProperty> {
        let deals = saved.deals.into_iter().zip(1..).map(load_deal);
        let deals: Option<Vec<_>> = deals.collect();
        let mut property = Self {
            ledger: Ledger::load(saved.ledger, deals.ok_or(InvalidProperty)?)?,
            home_market: match saved.home_market {
                Some(saved) => HomeMarket::load(saved, grid)?,
                None => HomeMarket::default(),
            },
            mortgages: match saved.mortgages {
                Some(saved) => Mortgages::load(saved, grid)?,
                None => Mortgages::default(),
            },
            construction: ConstructionLoans::load(saved.construction.unwrap_or_default())?,
            permits: Permits::load(saved.permits.unwrap_or_default())?,
            displacements: Displacements::load(saved.displacements)?,
        };
        let last_month = tick - tick % TICKS_PER_MONTH;
        let Self {
            ledger,
            construction,
            ..
        } = &mut property;
        if !saved.has_construction_debts {
            let awards = developers.awards();
            construction.post(&awards, last_month, ledger);
            construction.settle_others(&awards, tick, ledger);
        } else if !construction.matches(developers, ledger, last_month) {
            return Err(InvalidProperty);
        }
        Ok(property)
    }

    pub fn saved(&self) -> SavedProperty {
        SavedProperty {
            ledger: Some(self.ledger.saved()),
            home_market: Some(self.home_market.saved()),
            mortgages: Some(self.mortgages.saved()),
            construction: Some(self.construction.saved()),
            permits: Some(self.permits.saved()),
            displacements: Some(self.displacements.saved().clone()),
            has_construction_debts: true,
            deals: Vec::new(),
        }
    }

    /// Ends projects that developers have their money back from. `developers` are those
    /// that go on.
    pub fn end_projects(
        &mut self,
        ended: &[String],
        was_unfinished: bool,
        developers: &Developers,
        tick: i64,
    ) {
        if ended.is_empty() {
            return;
        }
        for award in ended {
            self.construction
                .settle(award, tick, was_unfinished, &mut self.ledger);
        }
        self.permits.keep_awards(&developers.awards());
    }
}

fn load_deal((saved, number): (SavedDeal, i64)) -> Option<Deal> {
    let is_valid = saved.id == format!("property:tx:{number}")
        && saved.price.is_finite()
        && saved.price >= 0.0
        && saved.buyer_id != saved.seller_id;
    is_valid.then_some(Deal {
        number,
        buyer: saved.buyer_id,
        seller: saved.seller_id,
        price: saved.price,
    })
}

/// Amounts and ticks that JavaScript holds exactly.
fn are_counts(values: impl IntoIterator<Item = i64>) -> bool {
    values.into_iter().all(|value| value >= 0 && is_safe(value))
}

fn is_safe(value: i64) -> bool {
    value.unsigned_abs() <= MAX_SAFE_INTEGER as u64
}

/// Cents from an amount in whole currency.
fn cents(amount: f64) -> i64 {
    whole(amount * 100.0)
}

fn whole(amount: f64) -> i64 {
    round(amount) as i64
}
