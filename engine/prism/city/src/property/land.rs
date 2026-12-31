//! Who owns which parcel, what they would sell it for, and which land was sold. Money is in
//! whole currency.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use prism_domain::cadastre::graph::CadastralGraph;
use prism_domain::cadastre::id_order::{compare_ids, id_key};
use prism_domain::property::{SavedDeal, SavedHolding, SavedLandMarket};

use super::{InvalidProperty, are_counts};
use crate::buildings::Buildings;

/// How far a price may be from the sum of its parts.
const PRICE_TOLERANCE: f64 = 0.01;

#[derive(Clone, Debug, PartialEq)]
struct Holding {
    owner: String,
    value: f64,
}

/// Copies share its lists, which change only at the end of a month or when somebody builds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LandMarket {
    /// By parcel.
    holdings: Arc<BTreeMap<String, Holding>>,
    /// The oldest first. They can name parcels that are gone.
    deals: Arc<Vec<SavedDeal>>,
    traded: Arc<BTreeSet<String>>,
}

impl LandMarket {
    pub fn load(saved: SavedLandMarket, parcels: &CadastralGraph) -> Result<Self, InvalidProperty> {
        let count = saved.holdings.len();
        let are_valid = saved.holdings.iter().all(|holding| {
            parcels.get_parcel(&holding.parcel_id).is_some()
                && is_name(&holding.owner_id)
                && is_amount(holding.reservation_value)
        });
        let holdings = saved.holdings.into_iter().map(|holding| {
            let (owner, value) = (holding.owner_id, holding.reservation_value);
            (holding.parcel_id, Holding { owner, value })
        });
        let holdings: BTreeMap<_, _> = holdings.collect();
        let history = parcels.list_lineage().iter();
        let former: BTreeSet<_> = history.flat_map(|event| &event.source_parcel_ids).collect();
        let mut deals = saved.transactions;
        let mut are_valid = are_valid
            && holdings.len() == count
            && saved.next_transaction_id == deals.len() as i64 + 1;
        for (deal, number) in deals.iter_mut().zip(1..) {
            let known = |id: &String| holdings.contains_key(id) || former.contains(id);
            are_valid &= is_valid(deal, number) && deal.parcel_ids.iter().all(known);
            deal.parcel_ids.sort_by_cached_key(|id| id_key(id));
        }
        if !are_valid {
            return Err(InvalidProperty);
        }
        let traded = deals.iter().flat_map(|deal| deal.parcel_ids.clone());
        Ok(Self {
            traded: Arc::new(traded.collect()),
            holdings: Arc::new(holdings),
            deals: Arc::new(deals),
        })
    }

    pub fn saved(&self) -> SavedLandMarket {
        let mut holdings: Vec<_> = self.holdings.iter().collect();
        holdings.sort_by_cached_key(|(parcel, _)| id_key(parcel));
        let holdings = holdings.into_iter().map(|(parcel, holding)| SavedHolding {
            parcel_id: parcel.clone(),
            owner_id: holding.owner.clone(),
            reservation_value: holding.value,
        });
        SavedLandMarket {
            holdings: holdings.collect(),
            transactions: self.deals.to_vec(),
            next_transaction_id: self.deals.len() as i64 + 1,
        }
    }

    pub fn deals(&self) -> &[SavedDeal] {
        &self.deals
    }

    /// The last sale of a parcel.
    pub fn last_deal(&self, parcel: &str) -> Option<&SavedDeal> {
        let deals = self.deals.iter();
        let deals = deals.filter(|deal| deal.parcel_ids.iter().any(|id| id == parcel));
        deals.max_by(|a, b| {
            let ticks = a.tick.cmp(&b.tick);
            ticks.then_with(|| compare_ids(&a.id, &b.id))
        })
    }

    /// Parcels that have an owner, in no order that means anything.
    pub fn parcels(&self) -> impl Iterator<Item = &String> {
        self.holdings.keys()
    }

    /// The owners of parcels, in the order of `parcels`.
    pub fn owners(&self) -> impl Iterator<Item = &str> {
        self.holdings.values().map(|holding| holding.owner.as_str())
    }

    pub fn owner_of(&self, parcel: &str) -> Option<&str> {
        self.holdings.get(parcel).map(|it| it.owner.as_str())
    }

    /// What the owner of a parcel would sell it for.
    pub fn value_of(&self, parcel: &str) -> Option<f64> {
        self.holdings.get(parcel).map(|holding| holding.value)
    }

    /// Gives a parcel without an owner to the people who were always there. Returns
    /// whether it had none.
    pub fn register(&mut self, parcel: &str) -> bool {
        let is_new = !self.holdings.contains_key(parcel);
        if is_new {
            let owner = format!("owner:{parcel}");
            let holding = Holding { owner, value: 0.0 };
            Arc::make_mut(&mut self.holdings).insert(parcel.into(), holding);
        }
        is_new
    }

    /// Changes what owners would sell their parcels for. Returns how many are different.
    pub fn revalue(&mut self, value: impl Fn(&str) -> Option<f64>) -> usize {
        let mut changed = 0;
        for (parcel, holding) in Arc::make_mut(&mut self.holdings) {
            if let Some(value) = value(parcel).filter(|&value| value != holding.value) {
                holding.value = value;
                changed += 1;
            }
        }
        changed
    }

    /// Takes parcels off the market that were never sold and have no building left.
    /// Returns how many.
    pub fn release_empty(&mut self, buildings: &Buildings) -> usize {
        let standing = buildings.standing().iter();
        let built_on: BTreeSet<_> = standing.flat_map(|it| &it.parcel_ids).collect();
        let before = self.holdings.len();
        Arc::make_mut(&mut self.holdings).retain(|parcel, holding| {
            holding.owner.strip_prefix("owner:") != Some(parcel)
                || built_on.contains(parcel)
                || self.traded.contains(parcel)
        });
        before - self.holdings.len()
    }
}

fn is_valid(deal: &SavedDeal, number: i64) -> bool {
    let parts = deal.land_value + deal.improvement_value;
    let parcels: BTreeSet<_> = deal.parcel_ids.iter().collect();
    deal.id == format!("property:tx:{number}")
        && are_counts([deal.tick])
        && is_name(&deal.buyer_id)
        && is_name(&deal.seller_id)
        && deal.buyer_id != deal.seller_id
        && [deal.price, deal.land_value, deal.improvement_value]
            .into_iter()
            .all(is_amount)
        && (deal.price - parts).abs() <= PRICE_TOLERANCE
        && !parcels.is_empty()
        && parcels.len() == deal.parcel_ids.len()
}

fn is_name(name: &str) -> bool {
    !name.trim().is_empty()
}

fn is_amount(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}
