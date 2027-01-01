//! Term-limited municipal rent ceilings, bound to existing building identities.

use std::collections::BTreeMap;
use std::sync::Arc;

use prism_domain::js_math::MAX_SAFE_INTEGER;
use prism_domain::rent_limit::SavedRentCovenant;

use crate::Invalid;
use crate::city::RENT_REPRICE_TICK;
use crate::kernel::BuildingId;

use super::TICKS_PER_MONTH;

pub const TERMS: [u8; 3] = [3, 6, 12];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CovenantRefusal {
    NotPrivateRental,
    AlreadyActive,
    TermsChanged,
    InvalidTerm,
    CalendarEnded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CovenantQuote {
    pub identity: u64,
    pub gross_cents: i64,
    pub first_bill: u64,
}

impl CovenantQuote {
    pub fn cap_cents(self) -> i64 {
        ceiling(self.gross_cents)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Covenant {
    pub gross_cents: i64,
    pub months: u8,
    pub signed_tick: u64,
    expires: u64,
}

impl Covenant {
    pub(crate) fn new(
        gross_cents: i64,
        months: u8,
        signed_tick: u64,
    ) -> Result<Self, CovenantRefusal> {
        if !TERMS.contains(&months) {
            return Err(CovenantRefusal::InvalidTerm);
        }
        if !valid_gross(gross_cents) {
            return Err(CovenantRefusal::NotPrivateRental);
        }
        // Billing is at a month boundary. The ordinary AfterMonth appraisal
        // after the last covered bill removes the ceiling before the next bill.
        let expires = signed_tick
            .checked_div(TICKS_PER_MONTH)
            .and_then(|month| month.checked_add(u64::from(months)))
            .and_then(|month| month.checked_mul(TICKS_PER_MONTH))
            .and_then(|bill| bill.checked_add(RENT_REPRICE_TICK))
            .filter(|&tick| tick <= MAX_SAFE_INTEGER as u64)
            .ok_or(CovenantRefusal::CalendarEnded)?;
        Ok(Self {
            gross_cents,
            months,
            signed_tick,
            expires,
        })
    }

    pub fn cap_cents(self) -> i64 {
        ceiling(self.gross_cents)
    }

    pub fn expires_at(self) -> u64 {
        self.expires
    }
}

fn ceiling(gross_cents: i64) -> i64 {
    gross_cents * 90 / 100
}

pub(crate) fn valid_gross(gross_cents: i64) -> bool {
    (2..=MAX_SAFE_INTEGER as i64).contains(&gross_cents)
}

/// Sparse and shared like the rest of the city's policy state. Default cities
/// have no covenants and no building scan.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Covenants(Arc<BTreeMap<BuildingId, Covenant>>);

impl Covenants {
    pub(super) fn load(
        rows: Vec<SavedRentCovenant>,
        now: u64,
        is_private: impl Fn(BuildingId) -> bool,
    ) -> Result<Self, Invalid> {
        let mut list = BTreeMap::new();
        for row in rows {
            let packed = u64::from(row.generation) << 32 | u64::from(row.slot);
            let id = BuildingId::from_packed(packed).ok_or(Invalid("rent covenant"))?;
            let agreement = Covenant::new(row.gross_cents, row.months, row.signed_tick)
                .map_err(|_| Invalid("rent covenant"))?;
            if !is_private(id)
                || row.signed_tick > now
                || agreement.expires <= now
                || list.insert(id, agreement).is_some()
            {
                return Err(Invalid("rent covenant"));
            }
        }
        Ok(Self(Arc::new(list)))
    }

    pub(super) fn saved(&self) -> Vec<SavedRentCovenant> {
        self.0
            .iter()
            .map(|(id, terms)| SavedRentCovenant {
                slot: id.index(),
                generation: id.generation(),
                gross_cents: terms.gross_cents,
                months: terms.months,
                signed_tick: terms.signed_tick,
            })
            .collect()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn at(&self, id: BuildingId, now: u64) -> Option<Covenant> {
        self.0.get(&id).copied().filter(|it| now < it.expires)
    }

    pub(super) fn start(&mut self, id: BuildingId, terms: Covenant) {
        Arc::make_mut(&mut self.0).insert(id, terms);
    }

    pub(super) fn retain(&mut self, now: u64, is_private: impl Fn(BuildingId) -> bool) {
        let keep = |id: &BuildingId, terms: &Covenant| now < terms.expires && is_private(*id);
        if self.0.iter().any(|(id, terms)| !keep(id, terms)) {
            Arc::make_mut(&mut self.0).retain(|id, terms| keep(id, terms));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expiry_follows_last_bill_and_terms_are_integer_cents() {
        for months in TERMS {
            let covenant = Covenant::new(10_001, months, 123).unwrap();
            assert_eq!(covenant.cap_cents(), 9000);
            assert_eq!(covenant.expires_at(), 100 + u64::from(months) * 50 + 6);
        }
        assert_eq!(
            Covenant::new(10000, 2, 123),
            Err(CovenantRefusal::InvalidTerm)
        );
        assert_eq!(
            Covenant::new(10000, 3, u64::MAX),
            Err(CovenantRefusal::CalendarEnded)
        );
    }
}
