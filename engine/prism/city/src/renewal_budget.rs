//! What the city spends on worn buildings and vehicles of its services, and on worn parks,
//! each month by itself.

use crate::Invalid;
use prism_domain::renewal_budget::SavedRenewalBudget;

/// What players can choose, in dollars a month. 0 is no budget.
pub const SIZES: [u32; 6] = [0, 2_000, 5_000, 10_000, 20_000, 50_000];
const MOST: f64 = 50_000.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RenewalBudget {
    monthly: u32,
    spent: f64,
    renewed: u32,
}

impl RenewalBudget {
    pub(crate) fn load(saved: Option<SavedRenewalBudget>) -> Result<Self, Invalid> {
        let Some(saved) = saved else {
            return Ok(Self::default());
        };
        let SavedRenewalBudget {
            monthly,
            spent,
            renewed,
        } = saved;
        // The budget may have been larger then.
        let is_valid = monthly != 0
            && SIZES.contains(&monthly)
            && (0.0..=MOST).contains(&spent)
            && (spent > 0.0) == (renewed > 0);
        let budget = Self {
            monthly,
            spent,
            renewed,
        };
        is_valid.then_some(budget).ok_or(Invalid("renewal budget"))
    }

    pub(crate) fn saved(&self) -> Option<SavedRenewalBudget> {
        let Self {
            monthly,
            spent,
            renewed,
        } = *self;
        (monthly > 0).then_some(SavedRenewalBudget {
            monthly,
            spent,
            renewed,
        })
    }

    /// In dollars.
    pub fn monthly(&self) -> u32 {
        self.monthly
    }

    /// In the last month.
    pub fn spent(&self) -> f64 {
        self.spent
    }

    /// How many buildings, fleets and parks were renewed in the last month.
    pub fn renewed(&self) -> u32 {
        self.renewed
    }

    pub(crate) fn resize(&mut self, monthly: u32) -> Result<(), Invalid> {
        if !SIZES.contains(&monthly) {
            return Err(Invalid("renewal budget"));
        }
        *self = if monthly == 0 {
            Self::default()
        } else {
            Self { monthly, ..*self }
        };
        Ok(())
    }

    pub(crate) fn note(&mut self, spent: f64, renewed: u32) {
        (self.spent, self.renewed) = (spent, renewed);
    }
}
