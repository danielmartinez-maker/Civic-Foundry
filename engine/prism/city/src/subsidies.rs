//! Money that the city pays to firms: a share of their wages.
//!
//! Firms get it when their books are settled, into their own accounts. It keeps weak ones
//! open, and more people start one. Besides, the city can pay for the moves of firms that lose
//! their building.

use crate::Invalid;
use prism_domain::economy::{FirmKind, Statement};
use prism_domain::js_math::round;
pub use prism_domain::subsidies::MovingHelp;
use prism_domain::subsidies::{SavedSubsidies, Trade};

pub const MOST_SHARE: f64 = 0.3;

/// Not a number, below zero or too high.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidSupport;

/// Who gets money, and how much.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Support {
    share: f64,
    trade: Trade,
}

fn is_in(trade: Trade, kind: FirmKind) -> bool {
    match trade {
        Trade::All => true,
        Trade::Shops => kind == FirmKind::RetailLocal,
        Trade::Warehouses => kind == FirmKind::WholesaleLogistics,
        Trade::Factories => matches!(
            kind,
            FirmKind::LightManufacturing | FirmKind::AssemblyManufacturing
        ),
    }
}

impl Support {
    pub fn new(share: f64, trade: Trade) -> Result<Self, InvalidSupport> {
        (0.0..=MOST_SHARE)
            .contains(&share)
            .then_some(Self { share, trade })
            .ok_or(InvalidSupport)
    }

    pub fn share(&self) -> f64 {
        self.share
    }

    pub fn trade(&self) -> Trade {
        self.trade
    }

    /// The share of its wages that a firm of this kind gets.
    pub fn share_for(&self, kind: FirmKind) -> f64 {
        if is_in(self.trade, kind) {
            self.share
        } else {
            0.0
        }
    }

    /// What a firm gets for these books, in cents.
    pub(crate) fn due(&self, lines: &Statement, kind: FirmKind) -> i64 {
        round(lines.payroll as f64 * self.share_for(kind)) as i64
    }

    /// How much this draws founders of such a firm, from 0 to 1.
    pub fn attraction(&self, kind: FirmKind) -> f64 {
        self.share_for(kind) / MOST_SHARE
    }
}

/// What the city pays for a move with this price, in cents.
pub(crate) fn part_of_move(help: MovingHelp, price: i64) -> i64 {
    match help {
        MovingHelp::None => 0,
        MovingHelp::Half => price / 2,
        MovingHelp::All => price,
    }
}

/// Who gets money, and what the treasury has not paid yet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Subsidies {
    support: Support,
    owed: f64,
    moving: MovingHelp,
}

/// What firms would get if their next books are like the last.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outlook {
    /// Those that get something.
    pub firms: usize,
    pub amount: f64,
    /// Those that would lose money without it, and do not with it.
    pub rescued: usize,
}

impl Subsidies {
    pub(crate) fn load(saved: Option<SavedSubsidies>) -> Result<Self, Invalid> {
        let Some(saved) = saved else {
            return Ok(Self::default());
        };
        let support = Support::new(saved.share, saved.trade).map_err(|_| Invalid("subsidies"))?;
        let owed = saved.owed;
        (owed.is_finite() && owed >= 0.0)
            .then_some(Self {
                support,
                owed,
                moving: saved.moving,
            })
            .ok_or(Invalid("subsidies"))
    }

    pub(crate) fn saved(&self) -> Option<SavedSubsidies> {
        (*self != Self::default()).then_some(SavedSubsidies {
            share: self.support.share,
            trade: self.support.trade,
            owed: self.owed,
            moving: self.moving,
        })
    }

    pub fn support(&self) -> Support {
        self.support
    }

    pub(crate) fn choose(&mut self, support: Support) {
        self.support = support;
    }

    /// How much of a move the city pays.
    pub fn moving(&self) -> MovingHelp {
        self.moving
    }

    pub(crate) fn help_to_move(&mut self, help: MovingHelp) {
        self.moving = help;
    }

    /// Notes what firms got.
    pub(crate) fn owe(&mut self, amount: f64) {
        self.owed += amount;
    }

    /// Hands over the bill.
    pub(crate) fn settle(&mut self) -> f64 {
        std::mem::take(&mut self.owed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [FirmKind; 4] = [
        FirmKind::RetailLocal,
        FirmKind::WholesaleLogistics,
        FirmKind::LightManufacturing,
        FirmKind::AssemblyManufacturing,
    ];

    #[test]
    fn only_the_chosen_trade_gets_money() {
        let books = Statement {
            payroll: 1_000,
            ..Statement::default()
        };
        let due = |trade| {
            let support = Support::new(0.2, trade).unwrap();
            KINDS.map(|kind| support.due(&books, kind))
        };
        assert_eq!(due(Trade::All), [200; 4]);
        assert_eq!(due(Trade::Shops), [200, 0, 0, 0]);
        assert_eq!(due(Trade::Warehouses), [0, 200, 0, 0]);
        assert_eq!(due(Trade::Factories), [0, 0, 200, 200]);
        let most = Support::new(MOST_SHARE, Trade::Shops).unwrap();
        assert_eq!(most.attraction(FirmKind::RetailLocal), 1.0);
        assert_eq!(most.attraction(FirmKind::WholesaleLogistics), 0.0);
    }

    #[test]
    fn what_cannot_be_is_refused() {
        for share in [-0.01, 0.31, f64::NAN, f64::INFINITY] {
            assert_eq!(Support::new(share, Trade::All), Err(InvalidSupport));
        }
        let good = SavedSubsidies {
            share: 0.1,
            trade: Trade::Shops,
            owed: 5.0,
            moving: MovingHelp::Half,
        };
        assert_eq!(Subsidies::load(Some(good)).unwrap().saved(), Some(good));
        for (share, owed) in [(0.5, 0.0), (0.1, -1.0), (0.1, f64::NAN)] {
            let saved = SavedSubsidies {
                share,
                owed,
                ..good
            };
            assert_eq!(Subsidies::load(Some(saved)), Err(Invalid("subsidies")));
        }
    }
}
