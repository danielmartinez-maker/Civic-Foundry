//! What owners have and owe. Every payment goes from one account to another, so the
//! accounts always sum to zero.

use std::collections::BTreeMap;

use prism_domain::cadastre::id_order::id_key;
use prism_domain::property::{Balances, OwnerKind, SavedOwner, SavedPropertyLedger};

use super::{InvalidProperty, are_counts, cents, is_safe, whole};

/// Share of the price of land that the city takes when it is sold.
const TRANSFER_TAX: f64 = 0.01;

/// A sale of land.
#[derive(Clone, Debug, PartialEq)]
pub struct Deal {
    pub number: i64,
    pub buyer: String,
    pub seller: String,
    /// In whole currency.
    pub price: f64,
}

#[derive(Clone, Debug, PartialEq)]
struct Owner {
    kind: OwnerKind,
    cash: i64,
    debt: i64,
    /// What developers owe for buildings that are not finished and full yet.
    construction_debt: i64,
    purchases: i64,
    sales: i64,
}

impl Owner {
    /// Takes money from the owner, and borrows what they lack.
    fn pay(&mut self, amount: i64, lenders: &mut i64) {
        let missing = i64::max(0, amount - self.cash);
        *lenders -= missing;
        self.debt += missing;
        self.cash += missing - amount;
    }

    /// Pays debts off as far as the money goes.
    fn repay(&mut self, lenders: &mut i64) {
        let amount = i64::min(self.debt, i64::max(0, self.cash));
        self.cash -= amount;
        self.debt -= amount;
        *lenders += amount;
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ledger {
    owners: BTreeMap<String, Owner>,
    balances: Balances,
    last_posted: i64,
    transfers: i64,
    transfer_volume: i64,
    transfer_taxes: i64,
    /// Sales that are not in the ledger yet, by number.
    pending: Vec<Deal>,
}

impl Ledger {
    /// Saves without a ledger have all `deals` behind them.
    pub fn load(
        saved: Option<SavedPropertyLedger>,
        mut deals: Vec<Deal>,
    ) -> Result<Self, InvalidProperty> {
        let last_deal = deals.iter().map(|deal| deal.number).max().unwrap_or(0);
        let saved = saved.unwrap_or_else(|| SavedPropertyLedger {
            last_posted_transaction: last_deal,
            ..SavedPropertyLedger::default()
        });
        let totals = [
            saved.last_posted_transaction,
            saved.transfers,
            saved.transfer_volume,
            saved.transfer_taxes,
        ];
        let count = saved.owners.len();
        let are_valid = saved.owners.iter().all(|owner| {
            let counts = [
                owner.debt,
                owner.construction_debt_cents,
                owner.purchases,
                owner.sales,
            ];
            !owner.owner_id.is_empty() && is_safe(owner.cash) && are_counts(counts)
        });
        let owners: BTreeMap<_, _> = saved.owners.into_iter().map(load_owner).collect();
        let Balances {
            lenders,
            municipal,
            region,
            households,
        } = saved.balances;
        let balances = [lenders, municipal, region, households];
        let cash = owners.values().map(|owner| owner.cash);
        let sum: i128 = balances.into_iter().chain(cash).map(i128::from).sum();
        let is_valid = are_valid
            && owners.len() == count
            && balances.into_iter().all(is_safe)
            && are_counts(totals)
            && sum == 0
            && saved.last_posted_transaction <= last_deal;
        if !is_valid {
            return Err(InvalidProperty);
        }
        deals.retain(|deal| deal.number > saved.last_posted_transaction);
        deals.sort_by_key(|deal| deal.number);
        Ok(Self {
            owners,
            balances: saved.balances,
            last_posted: saved.last_posted_transaction,
            transfers: saved.transfers,
            transfer_volume: saved.transfer_volume,
            transfer_taxes: saved.transfer_taxes,
            pending: deals,
        })
    }

    pub fn saved(&self) -> SavedPropertyLedger {
        let mut owners: Vec<_> = self.owners.iter().collect();
        owners.sort_by_cached_key(|(id, _)| id_key(id));
        let owners = owners.into_iter().map(|(id, owner)| SavedOwner {
            owner_id: id.clone(),
            kind: owner.kind,
            cash: owner.cash,
            debt: owner.debt,
            construction_debt_cents: owner.construction_debt,
            purchases: owner.purchases,
            sales: owner.sales,
        });
        SavedPropertyLedger {
            owners: owners.collect(),
            balances: self.balances,
            last_posted_transaction: self.last_posted,
            transfers: self.transfers,
            transfer_volume: self.transfer_volume,
            transfer_taxes: self.transfer_taxes,
        }
    }

    pub fn has_owner(&self, id: &str) -> bool {
        self.owners.contains_key(id)
    }

    /// What each owner owes for buildings that are not finished and full yet.
    pub fn construction_debts(&self) -> impl Iterator<Item = (&str, i64)> {
        let owners = self.owners.iter();
        owners.map(|(id, owner)| (id.as_str(), owner.construction_debt))
    }

    /// The kind of an owner stays as it is on the first day.
    pub fn register(&mut self, id: &str, kind: OwnerKind) {
        if !self.has_owner(id) {
            let owner = Owner {
                kind,
                cash: 0,
                debt: 0,
                construction_debt: 0,
                purchases: 0,
                sales: 0,
            };
            self.owners.insert(id.into(), owner);
        }
    }

    pub fn pending(&self) -> &[Deal] {
        &self.pending
    }

    /// Moves the money for all sales of land that are not in the ledger yet. Both sides
    /// have to be registered.
    pub fn post_deals(&mut self) {
        for deal in std::mem::take(&mut self.pending) {
            let price = i64::max(0, cents(deal.price));
            let tax = whole(price as f64 * TRANSFER_TAX);
            let buyer = self.owner(&deal.buyer);
            let mut lenders = 0;
            buyer.pay(price + tax, &mut lenders);
            buyer.purchases += 1;
            let seller = self.owner(&deal.seller);
            seller.cash += price;
            seller.repay(&mut lenders);
            seller.sales += 1;
            self.balances.lenders += lenders;
            self.balances.municipal += tax;
            self.transfers += 1;
            self.transfer_volume += price;
            self.transfer_taxes += tax;
            self.last_posted = deal.number;
        }
    }

    fn owner(&mut self, id: &str) -> &mut Owner {
        self.owners.get_mut(id).expect("the owner is registered")
    }

    /// Residents pay a registered owner, who first repays debts with it.
    pub fn collect_from_households(&mut self, id: &str, amount: i64) {
        let mut lenders = 0;
        let owner = self.owner(id);
        owner.cash += amount;
        owner.repay(&mut lenders);
        self.balances.households -= amount;
        self.balances.lenders += lenders;
    }

    /// A registered owner pays residents, and borrows what is missing.
    pub fn pay_households(&mut self, id: &str, amount: i64) {
        let mut lenders = 0;
        self.owner(id).pay(amount, &mut lenders);
        self.balances.households += amount;
        self.balances.lenders += lenders;
    }

    pub fn lend_to_households(&mut self, amount: i64) {
        self.balances.lenders -= amount;
        self.balances.households += amount;
    }

    pub fn repay_lenders(&mut self, amount: i64) {
        self.lend_to_households(-amount);
    }

    /// Lends a developer cash for construction, and adds interest to what they owe.
    pub fn lend_for_construction(&mut self, id: &str, cash: i64, interest: i64) {
        if cash + interest > 0 {
            self.register(id, OwnerKind::Developer);
            let owner = self.owner(id);
            owner.cash += cash;
            owner.construction_debt += cash + interest;
            self.balances.lenders -= cash;
        }
    }

    /// A developer pays a loan for construction and its interest back.
    pub fn repay_construction(&mut self, id: &str, amount: i64) {
        if amount > 0 {
            let owner = self.owner(id);
            owner.cash -= amount;
            owner.construction_debt -= amount;
            self.balances.lenders += amount;
        }
    }
}

fn load_owner(saved: SavedOwner) -> (String, Owner) {
    let owner = Owner {
        kind: saved.kind,
        cash: saved.cash,
        debt: saved.debt,
        construction_debt: saved.construction_debt_cents,
        purchases: saved.purchases,
        sales: saved.sales,
    };
    (saved.owner_id, owner)
}
