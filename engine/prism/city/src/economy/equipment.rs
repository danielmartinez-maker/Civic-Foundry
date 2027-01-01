//! Optional factory equipment: cash is settled by the existing ledger, and the
//! equipment wears only in the firm's existing production shift.

use prism_domain::js_math::MAX_SAFE_INTEGER;

use super::accounts::{Account, Ledger, cents, payroll};
use super::firms::{Firm, is_manufacturer};
use super::names::FirmNumber;
use super::sectors::Profile;
use super::{Economy, firm_id};

pub const EQUIPMENT_SHIFTS: u8 = 20;
pub const EQUIPMENT_MAX_GAIN_PERCENT: u8 = 25;
const EQUIPMENT_COST_SCALE: f64 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EquipmentRefusal {
    NotAvailable,
    AlreadyInstalled,
    TermsChanged,
    CashReserve,
    AccountingLimit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PurchaseQuote {
    pub firm_id: String,
    pub price_cents: i64,
    pub reserve_cents: i64,
    pub refusal: Option<EquipmentRefusal>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EquipmentReview {
    Installed { shifts: u8 },
    Purchase(PurchaseQuote),
}

impl Firm {
    pub(super) fn can_run_equipment(&self) -> bool {
        self.is_open() && is_manufacturer(self.kind) && self.trade().produces.is_some()
    }

    pub(super) fn equipment_multiplier(&self) -> f64 {
        self.equipment_shifts.map_or(1.0, |shifts| {
            1.0 + f64::from(EQUIPMENT_MAX_GAIN_PERCENT) / 100.0 * f64::from(shifts)
                / f64::from(EQUIPMENT_SHIFTS)
        })
    }

    pub(super) fn wear_equipment(&mut self) {
        self.equipment_shifts = self
            .equipment_shifts
            .and_then(|shifts| shifts.checked_sub(1))
            .filter(|&shifts| shifts > 0);
    }
}

impl Economy {
    /// Reports the currently selected factory's equipment or purchase terms.
    pub fn firm_equipment_at(&self, cell: usize) -> Option<EquipmentReview> {
        let firm = self.firm_at(cell).filter(|firm| firm.can_run_equipment())?;
        let account = firm.account.as_ref()?;
        Some(match firm.equipment_shifts {
            Some(shifts) => EquipmentReview::Installed { shifts },
            None => EquipmentReview::Purchase(self.ledger.equipment_quote(
                firm,
                account,
                self.books.spent(account.sector),
            )),
        })
    }

    pub(crate) fn buy_firm_equipment(
        &mut self,
        cell: usize,
        id: &str,
        price_cents: i64,
        reserve_cents: i64,
    ) -> Result<(), EquipmentRefusal> {
        use EquipmentRefusal::{AlreadyInstalled, NotAvailable, TermsChanged};
        let number = FirmNumber::read(id).ok_or(NotAvailable)?;
        let firm = self
            .firm_at(cell)
            .filter(|firm| firm.number == number && firm.can_run_equipment())
            .ok_or(NotAvailable)?;
        if firm.equipment_shifts.is_some() {
            return Err(AlreadyInstalled);
        }
        let account = firm.account.as_ref().ok_or(NotAvailable)?;
        let quote = self
            .ledger
            .equipment_quote(firm, account, self.books.spent(account.sector));
        if (price_cents, reserve_cents) != (quote.price_cents, quote.reserve_cents) {
            return Err(TermsChanged);
        }
        if let Some(refusal) = quote.refusal {
            return Err(refusal);
        }
        let firm = self.firms.get_mut(number).ok_or(NotAvailable)?;
        let account = firm.account.as_mut().ok_or(NotAvailable)?;
        self.ledger.pay_for_equipment(account, quote.price_cents);
        // Short-lived tooling is a purchase out of sector cash, not an addition
        // to SIM-03's reusable base plant. Count the cash once in that owner's books.
        self.books.of(account.sector).spent += quote.price_cents;
        firm.equipment_shifts = Some(EQUIPMENT_SHIFTS);
        Ok(())
    }
}

impl Ledger {
    fn equipment_quote(&self, firm: &Firm, account: &Account, sector_spent: i64) -> PurchaseQuote {
        let profile = Profile::of(account.sector);
        let price_cents =
            cents(f64::from(firm.job_capacity) * profile.capex_per_job * EQUIPMENT_COST_SCALE)
                .max(1);
        let reserve_cents = payroll(firm.job_capacity, profile, 1.0);
        let is_safe = |amount: Option<i64>| {
            amount.is_some_and(|amount| amount.unsigned_abs() <= MAX_SAFE_INTEGER as u64)
        };
        let refusal = if !is_safe(self.balances.region.checked_add(price_cents))
            || !is_safe(self.flows.capex.checked_add(price_cents))
            || !is_safe(sector_spent.checked_add(price_cents))
        {
            Some(EquipmentRefusal::AccountingLimit)
        } else if price_cents
            .checked_add(reserve_cents)
            .is_none_or(|required| account.cash < required)
        {
            Some(EquipmentRefusal::CashReserve)
        } else {
            None
        };
        PurchaseQuote {
            firm_id: firm_id(firm.number),
            price_cents,
            reserve_cents,
            refusal,
        }
    }

    /// Quote validation precedes the infallible three-way capex posting. Last
    /// settlement, taxes, debt and municipal balances describe separate events.
    fn pay_for_equipment(&mut self, account: &mut Account, price: i64) {
        account.cash -= price;
        self.balances.region += price;
        self.flows.capex += price;
    }
}
