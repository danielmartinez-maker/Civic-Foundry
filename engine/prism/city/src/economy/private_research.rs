//! Voluntary private research purchases use real firm cash and the existing
//! regional balance and sector cash reconciliation. No subsidy or capex.

use prism_domain::economy::FirmStatus;
use prism_domain::js_math::MAX_SAFE_INTEGER;

use super::accounts::payroll;
use super::names::FirmNumber;
use super::{Economy, firm_id};
use crate::research::{MAX_PRIVATE_RESEARCH_STAFF, PrivateResearchRefusal, private_research_fee};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FirmTerms {
    pub firm_id: String,
    pub staff: u32,
    pub fee_cents: i64,
    pub reserve_cents: i64,
}

impl Economy {
    pub(crate) fn private_research_terms(
        &self,
        cell: usize,
    ) -> Result<FirmTerms, PrivateResearchRefusal> {
        let firm = self
            .firm_at(cell)
            .filter(|firm| {
                firm.status == FirmStatus::Operating
                    && firm.can_run_equipment()
                    && firm.filled_jobs > 0
            })
            .ok_or(PrivateResearchRefusal::NoManufacturer)?;
        let account = firm
            .account
            .as_ref()
            .ok_or(PrivateResearchRefusal::NoManufacturer)?;
        let staff = firm.filled_jobs.min(MAX_PRIVATE_RESEARCH_STAFF);
        let fee_cents = private_research_fee(staff);
        let reserve_cents = payroll(firm.job_capacity, firm.profile(), 1.0);
        let is_safe = |amount: Option<i64>| {
            amount.is_some_and(|amount| amount.unsigned_abs() <= MAX_SAFE_INTEGER as u64)
        };
        if !is_safe(self.ledger.balances.region.checked_add(fee_cents))
            || !is_safe(self.ledger.flows.research.checked_add(fee_cents))
            || !is_safe(self.books.spent(account.sector).checked_add(fee_cents))
        {
            return Err(PrivateResearchRefusal::AccountingLimit);
        }
        if fee_cents
            .checked_add(reserve_cents)
            .is_none_or(|required| account.cash < required)
        {
            return Err(PrivateResearchRefusal::CashReserve);
        }
        Ok(FirmTerms {
            firm_id: firm_id(firm.number),
            staff,
            fee_cents,
            reserve_cents,
        })
    }

    /// All three postings are performed only after the quote is revalidated.
    pub(crate) fn pay_private_research(
        &mut self,
        cell: usize,
        expected: &FirmTerms,
    ) -> Result<(), PrivateResearchRefusal> {
        let terms = self.private_research_terms(cell)?;
        if &terms != expected {
            return Err(PrivateResearchRefusal::ChangedQuote);
        }
        let number =
            FirmNumber::read(&terms.firm_id).ok_or(PrivateResearchRefusal::NoManufacturer)?;
        let firm = self
            .firms
            .get_mut(number)
            .ok_or(PrivateResearchRefusal::NoManufacturer)?;
        let account = firm
            .account
            .as_mut()
            .ok_or(PrivateResearchRefusal::NoManufacturer)?;
        account.cash -= terms.fee_cents;
        self.ledger.balances.region += terms.fee_cents;
        self.ledger.flows.research += terms.fee_cents;
        self.books.of(account.sector).spent += terms.fee_cents;
        Ok(())
    }
}
