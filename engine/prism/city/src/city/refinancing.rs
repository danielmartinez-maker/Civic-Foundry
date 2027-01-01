//! Cheaper rates for bonds that the city sold in worse days, and more time to pay them back.

use super::City;
use crate::bonds::{BondRefusal, Extension, ExtensionRefusal, Refinancing, RefinancingRefusal};

/// The reason for the payment.
pub const REFINANCING: &str = "Bond refinancing";

impl City {
    /// Why nobody lends to the city now, whatever it wants. A council that allows no new debt
    /// does not mind cheaper debt.
    pub(super) fn no_lenders(&self) -> Option<BondRefusal> {
        if self.rescue.loan().is_some() {
            Some(BondRefusal::Region)
        } else if self.rescue.no_lenders_until(self.tick).is_some() {
            Some(BondRefusal::Defaulted)
        } else {
            None
        }
    }

    /// What it would change to refinance a bond now.
    pub fn refinancing(&self, number: u32) -> Result<Refinancing, RefinancingRefusal> {
        if let Some(refusal) = self.no_lenders() {
            return Err(RefinancingRefusal::Lenders(refusal));
        }
        let settlement = &self.conditions.settlement;
        self.bonds
            .refinancing(number, settlement, self.lending_terms())
    }

    /// Pays the fee and lowers the rate of a bond, or changes nothing.
    pub(super) fn do_refinance(&mut self, number: u32) -> Result<Refinancing, RefinancingRefusal> {
        let offer = self.refinancing(number)?;
        let paid = self.treasury.try_debit(offer.fee, REFINANCING.into());
        paid.map_err(|_| RefinancingRefusal::InsufficientFunds)?;
        self.bonds.refinance(number, &offer);
        Ok(offer)
    }

    /// What it would change to pay a bond back over a longer time.
    pub fn bond_extension(&self, number: u32) -> Result<Extension, ExtensionRefusal> {
        if let Some(refusal) = self.no_lenders() {
            return Err(ExtensionRefusal::Lenders(refusal));
        }
        let settlement = &self.conditions.settlement;
        self.bonds
            .extension(number, settlement, self.lending_terms())
    }

    /// Pays the fee and gives a bond more time, or changes nothing.
    pub(super) fn do_extend_bond(&mut self, number: u32) -> Result<Extension, ExtensionRefusal> {
        let offer = self.bond_extension(number)?;
        let paid = self.treasury.try_debit(offer.fee, REFINANCING.into());
        paid.map_err(|_| ExtensionRefusal::InsufficientFunds)?;
        self.bonds.extend(number, &offer);
        Ok(offer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    /// A city whose second bond got dearer because of the first, which is paid back.
    fn better_off() -> City {
        let mut city = City::living().ok().unwrap();
        city.issue_bond(25_000.0, 24).unwrap();
        city.issue_bond(25_000.0, 60).unwrap();
        assert_eq!(city.refinancing(2), Err(RefinancingRefusal::NotCheaper));
        city.repay_bond(1).unwrap();
        city
    }

    #[test]
    fn a_city_pays_a_fee_for_a_lower_rate() {
        let mut city = better_off();
        let (cash, before) = (city.treasury.balance(), city.bonds().list()[0]);
        let offer = city.refinance(2).unwrap();
        let after = city.bonds().list()[0];
        assert_eq!(city.treasury.balance(), cash - offer.fee);
        assert_eq!(offer.fee, 250.0);
        assert!(after.rate < before.rate, "{offer:?}");
        assert!(after.payment() < before.payment());
        assert!(offer.saved > 0.0, "{offer:?}");
        assert_eq!(
            (after.balance, after.months_left, after.principal),
            (before.balance, before.months_left, before.principal)
        );
        let again = city.refinance(2);
        assert_eq!(again, Err(RefinancingRefusal::NotCheaper));
        assert_eq!(city.refinance(1), Err(RefinancingRefusal::NoBond));
    }

    #[test]
    fn more_time_means_lower_payments_and_a_higher_cost_in_all() {
        let mut city = City::living().ok().unwrap();
        city.issue_bond(25_000.0, 24).unwrap();
        let (cash, before) = (city.treasury.balance(), city.bonds().list()[0]);
        let offer = city.extend_bond(1).unwrap();
        let after = city.bonds().list()[0];
        assert_eq!(city.treasury.balance(), cash - offer.fee);
        assert_eq!((offer.months, offer.fee), (60, 250.0));
        assert_eq!((after.months, after.months_left), (60, 60));
        assert_eq!(after.balance, before.balance);
        assert_eq!(after.payment(), offer.payment);
        assert!(offer.payment < before.payment() && offer.more > offer.fee);
        assert_eq!(city.extend_bond(1).unwrap().months, 120);
        assert_eq!(city.extend_bond(1), Err(ExtensionRefusal::Longest));
        assert_eq!(city.extend_bond(9), Err(ExtensionRefusal::NoBond));
        // It is paid back in the end, and a save keeps it.
        let loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.bonds(), city.bonds());
        let mut bonds = city.bonds().clone();
        for _ in 0..120 {
            bonds.pay(1e9);
        }
        assert!(bonds.list().is_empty());
    }

    #[test]
    fn no_more_time_without_lenders_or_cash() {
        let mut city = City::living().ok().unwrap();
        city.issue_bond(25_000.0, 24).unwrap();
        let bonds = city.bonds().clone();
        let mut late = city.clone();
        late.conditions.settlement.unpaid_operating_cost = 1.0;
        assert_eq!(
            late.extend_bond(1),
            Err(ExtensionRefusal::Lenders(BondRefusal::MissedPayments))
        );
        let cash = city.treasury.balance();
        city.treasury
            .try_debit(cash, "Nothing left".into())
            .unwrap();
        assert_eq!(
            city.extend_bond(1),
            Err(ExtensionRefusal::InsufficientFunds)
        );
        assert_eq!((city.bonds(), late.bonds()), (&bonds, &bonds));
    }

    #[test]
    fn a_refusal_changes_nothing() {
        let mut city = better_off();
        let cash = city.treasury.balance();
        city.treasury
            .try_debit(cash, "Nothing left".into())
            .unwrap();
        let bonds = city.bonds().clone();
        let refused = city.refinance(2);
        assert_eq!(refused, Err(RefinancingRefusal::InsufficientFunds));
        assert_eq!(*city.bonds(), bonds);
        assert_eq!(city.treasury.balance(), 0.0);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = better_off();
        city.refinance(2).unwrap();
        let mut loaded = City::load(&save(&city)).unwrap();
        for _ in 0..60 {
            city.step().unwrap();
            loaded.step().unwrap();
        }
        assert_eq!(city.bonds(), loaded.bonds());
        assert_eq!(save(&city), save(&loaded));
    }
}
