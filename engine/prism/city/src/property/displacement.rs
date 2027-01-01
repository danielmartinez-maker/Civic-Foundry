//! Rules for tearing down homes that people live in, and what developers pay them.

use crate::Invalid;
use std::collections::BTreeMap;

use prism_domain::property::{OwnerKind, SavedDisplacement, SavedDisplacements};
use serde::Serialize;

use super::ledger::Ledger;
use super::mortgages::Mortgages;
use super::{are_counts, cents};
use crate::homes::Address;

/// Months of rent that renters get.
const RENT_MONTHS: f64 = 3.0;
/// What owners get on top of the price.
const PREMIUM: f64 = 0.1;
const KEPT_CASES: usize = 24;

/// Why homes cannot be torn down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Block {
    RelocationCapacity,
    LowerIncomeProtection,
    NetLossOfHomes,
}

const BLOCKS: [(Block, &str); 3] = [
    (Block::RelocationCapacity, "relocation-capacity"),
    (Block::LowerIncomeProtection, "lower-income-protection"),
    (Block::NetLossOfHomes, "net-loss-of-homes"),
];

/// Who would have to leave, and where they could go.
#[derive(Clone, Copy, Debug)]
pub struct Situation {
    pub renters: i64,
    pub owners: i64,
    /// Homes in the new building.
    pub new_homes: i64,
    pub open_elsewhere: i64,
    /// Homes for rent that people of the lower band can afford.
    pub affordable_elsewhere: i64,
    /// Share of the renters in the city who are of the lower band.
    pub lower_income_share: f64,
    /// Share of those who need a home that they can afford.
    pub protection: f64,
}

impl Situation {
    pub fn block(&self) -> Option<Block> {
        let leaving = self.renters + self.owners;
        let poor = (self.renters as f64 * self.lower_income_share * self.protection).ceil();
        if leaving == 0 {
            None
        } else if self.open_elsewhere < leaving {
            Some(Block::RelocationCapacity)
        } else if (self.affordable_elsewhere as f64) < poor {
            Some(Block::LowerIncomeProtection)
        } else if self.new_homes < leaving {
            Some(Block::NetLossOfHomes)
        } else {
            None
        }
    }
}

/// Homes that make way for a new building. Prices are in whole currency.
#[derive(Clone, Copy, Debug)]
pub struct Eviction<'a> {
    pub address: Address,
    pub award_id: &'a str,
    pub developer_id: &'a str,
    pub renters: i64,
    pub owners: i64,
    pub rent: f64,
    pub price: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Displacements {
    saved: SavedDisplacements,
}

impl Displacements {
    pub fn load(saved: Option<SavedDisplacements>) -> Result<Self, Invalid> {
        let mut saved = saved.unwrap_or_else(|| SavedDisplacements {
            blocked: BLOCKS.map(|(_, name)| (name.into(), 0)).into(),
            ..SavedDisplacements::default()
        });
        let blocked: Option<BTreeMap<_, _>> = BLOCKS
            .iter()
            .map(|(_, name)| Some(((*name).into(), *saved.blocked.get(*name)?)))
            .collect();
        saved.blocked = blocked.ok_or(Invalid("property"))?;
        let totals = [
            saved.approved,
            saved.displaced_renters,
            saved.displaced_owners,
            saved.assistance_paid,
            saved.buyouts_paid,
        ];
        let is_valid = saved.cases.len() <= KEPT_CASES
            && saved.cases.len() as i64 <= saved.approved
            && are_counts(totals)
            && are_counts(saved.blocked.values().copied())
            && saved.cases.iter().all(|case| {
                are_counts([
                    case.tick,
                    case.displaced_renters,
                    case.displaced_owners,
                    case.assistance,
                    case.buyouts,
                    case.loans_repaid,
                ])
            });
        is_valid
            .then_some(Self { saved })
            .ok_or(Invalid("property"))
    }

    pub fn saved(&self) -> &SavedDisplacements {
        &self.saved
    }

    /// Why homes cannot be torn down, if they cannot. Counts the reasons.
    pub fn block(&mut self, situation: &Situation) -> Option<Block> {
        let block = situation.block()?;
        let (_, name) = BLOCKS.into_iter().find(|(it, _)| *it == block)?;
        *self.saved.blocked.entry(name.into()).or_default() += 1;
        Some(block)
    }

    /// Pays those who have to leave.
    pub fn settle(
        &mut self,
        eviction: &Eviction,
        tick: i64,
        ledger: &mut Ledger,
        mortgages: &mut Mortgages,
    ) {
        let assistance = cents(eviction.renters as f64 * eviction.rent * RENT_MONTHS);
        let buyouts = cents(eviction.owners as f64 * eviction.price * (1.0 + PREMIUM));
        ledger.register(eviction.developer_id, OwnerKind::Developer);
        let paid = assistance + buyouts;
        if paid > 0 {
            ledger.pay_households(eviction.developer_id, paid);
        }
        let loans_repaid = if eviction.owners > 0 {
            mortgages.pay_off_building(eviction.address, ledger)
        } else {
            0
        };
        let saved = &mut self.saved;
        saved.cases.push(SavedDisplacement {
            tick,
            building_id: eviction.address.building_id(),
            award_id: eviction.award_id.into(),
            displaced_renters: eviction.renters,
            displaced_owners: eviction.owners,
            assistance,
            buyouts,
            loans_repaid,
        });
        if saved.cases.len() > KEPT_CASES {
            saved.cases.remove(0);
        }
        saved.approved += 1;
        saved.displaced_renters += eviction.renters;
        saved.displaced_owners += eviction.owners;
        saved.assistance_paid += assistance;
        saved.buyouts_paid += buyouts;
    }
}
