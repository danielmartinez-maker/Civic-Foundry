//! What sectors of the economy have, and what came and went: `economy.sectors` in saves, absent if
//! there are no firms.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::economy::{Commodity, Sector};

/// Units of each good, in the order of `Commodity::ALL`.
pub type Goods = [f64; Commodity::ALL.len()];

/// What keeps firms from doing all the work they could.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Limit {
    /// Nobody took some of the jobs.
    Workers,
    /// Workers are ill.
    Illness,
    /// There is not enough power or water.
    Utilities,
    /// The city serves the place badly.
    Services,
    /// There are not enough goods to work with or to sell.
    Goods,
    /// The store is full, as nobody takes what is made.
    Room,
    /// Few people want to buy.
    Buyers,
    /// Equipment is worn out.
    Equipment,
}

/// What the open firms of a sector have. The numbers are not checked here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SectorStocks {
    pub firms: u64,
    pub jobs: u64,
    pub workers: u64,
    #[serde(skip_serializing_if = "has_none")]
    pub goods: Goods,
    /// What it is worth, in cents, as the others.
    pub equipment: i64,
    pub cash: i64,
    pub debt: i64,
}

/// What came and went in a sector. Money is in cents.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SectorFlows {
    /// Jobs of firms that opened, and those that firms added.
    pub jobs_opened: u64,
    pub jobs_closed: u64,
    /// Goods that trucks brought, or brought back.
    #[serde(skip_serializing_if = "has_none")]
    pub came: Goods,
    #[serde(skip_serializing_if = "has_none")]
    pub made: Goods,
    /// Used up to make others, or sold to people.
    #[serde(skip_serializing_if = "has_none")]
    pub used: Goods,
    /// Taken away by trucks.
    #[serde(skip_serializing_if = "has_none")]
    pub sent: Goods,
    /// Gone bad, or left behind by firms that closed.
    #[serde(skip_serializing_if = "has_none")]
    pub lost: Goods,
    /// Equipment that firms paid for, and what founders brought.
    pub bought: i64,
    pub worn: i64,
    /// Left behind by firms that closed.
    pub scrapped: i64,
    /// Money from customers and the city.
    pub earned: i64,
    pub spent: i64,
    pub borrowed: i64,
    pub repaid: i64,
    /// Debts of firms that closed, which nobody pays.
    pub written_off: i64,
    /// What owners took when they closed.
    pub paid_out: i64,
    /// Shifts of work that all jobs could do, and how many of them were not done and why.
    pub possible: f64,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub missed: BTreeMap<Limit, f64>,
}

/// One sector in some time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SectorBook {
    pub before: SectorStocks,
    pub flows: SectorFlows,
    /// Absent while the time goes on, as the firms say it.
    #[serde(default, skip_serializing_if = "is_empty")]
    pub after: SectorStocks,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SavedSectors {
    /// Since firms last settled their accounts.
    pub open: BTreeMap<Sector, SectorBook>,
    /// Between the two times before.
    pub last: BTreeMap<Sector, SectorBook>,
}

fn has_none(goods: &Goods) -> bool {
    goods.iter().all(|it| *it == 0.0)
}

fn is_empty(stocks: &SectorStocks) -> bool {
    *stocks == SectorStocks::default()
}
