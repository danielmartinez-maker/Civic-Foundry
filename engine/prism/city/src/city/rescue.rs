//! Helps a city that has no money left.

use prism_domain::compat::city_save::ByZone;

use super::City;
use crate::rescue::{
    Condition, HELP, REPAYMENT, Rescue, RescueRefusal, SERVICE_CEILING, tax_floor,
};
use crate::taxes::Taxes;

impl City {
    pub fn rescue(&self) -> &Rescue {
        &self.rescue
    }

    /// For how many more months the city can pay, if it loses money.
    pub fn months_of_money(&self) -> Option<f64> {
        let loss = -self.last_settlement().net_recurring_balance;
        (loss > 0.0).then(|| self.treasury.balance() / loss)
    }

    /// The lowest rates that the region allows, while the city owes it money.
    pub fn region_tax_floor(&self) -> Option<ByZone> {
        let is_wanted = self.rescue.demands(Condition::Taxes);
        let limit = self.elections.tax_limit(self.tick);
        is_wanted.then(|| tax_floor(limit.as_ref()))
    }

    /// The money that the region offers now.
    pub fn rescue_offer(&self) -> Result<f64, RescueRefusal> {
        self.rescue.offer(self.last_settlement(), self.tick)
    }

    /// The region lets a city spend less on services if it chose that.
    pub(super) fn follow_region(&mut self) {
        let is_wanted = self.rescue.demands(Condition::Services);
        self.services
            .limit_budgets(is_wanted.then_some(SERVICE_CEILING));
        self.field_services.responders.sync(&self.services);
    }

    /// Takes the money of the region, which raises low taxes or lowers the budgets of
    /// services. Returns how much it is.
    pub(super) fn do_accept_rescue(&mut self, condition: Condition) -> Result<f64, RescueRefusal> {
        let amount = self.rescue_offer()?;
        if condition == Condition::Taxes {
            self.raise_low_taxes();
        }
        self.rescue.borrow(amount, condition, self.tick);
        self.follow_region();
        self.treasury.credit(amount, HELP.into());
        Ok(amount)
    }

    fn raise_low_taxes(&mut self) {
        let floor = tax_floor(self.elections.tax_limit(self.tick).as_ref());
        let now = self.taxes.rates();
        let rates = ByZone {
            residential: f64::max(now.residential, floor.residential),
            commercial: f64::max(now.commercial, floor.commercial),
            industrial: f64::max(now.industrial, floor.industrial),
        };
        if let Ok(taxes) = Taxes::new(rates) {
            self.taxes = taxes;
        }
    }

    /// What the city would not have to pay back if it decided that now.
    pub fn default_relief(&self) -> Result<f64, RescueRefusal> {
        self.rescue.can_default(self.tick)?;
        let relief = self.bonds.relief();
        (relief > 0.0)
            .then_some(relief)
            .ok_or(RescueRefusal::NoBonds)
    }

    /// Does not pay a part of all bonds back. Returns how much that is.
    pub(super) fn do_default_on_bonds(&mut self) -> Result<f64, RescueRefusal> {
        let relief = self.default_relief()?;
        self.bonds.forgive();
        self.rescue.default_at(self.tick);
        self.credit_history.ruin();
        Ok(relief)
    }

    /// Pays all that the city owes the region. Returns how much that was.
    pub(super) fn do_repay_rescue(&mut self) -> Result<f64, RescueRefusal> {
        let owed = self.rescue.loan().ok_or(RescueRefusal::NoLoan)?.owed;
        let paid = self.treasury.try_debit(owed, REPAYMENT.into());
        paid.map_err(|_| RescueRefusal::InsufficientFunds)?;
        self.rescue.repay(owed);
        self.follow_region();
        Ok(owed)
    }

    /// Pays a part of the money of the region back, before the bills of a month.
    pub(super) fn repay_region(&mut self) {
        let cash = self.treasury.balance();
        let due = self.rescue.due(cash, self.last_settlement());
        if due > 0.0 && self.treasury.try_debit(due, REPAYMENT.into()).is_ok() {
            self.rescue.repay(due);
            self.follow_region();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bonds::BondRefusal;
    use crate::rescue::{
        EMERGENCY_MONTHS, LOST_VOTERS, NEXT_HELP, NO_LENDERS, SERVICE_CEILING, TAX_FLOOR, help_for,
    };
    use crate::services::Department;
    use crate::taxes::TaxRefusal;

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    fn again(city: &City) -> City {
        City::load(&save(city)).ok().unwrap()
    }

    fn months(city: &mut City, count: u32) {
        for _ in 0..50 * count {
            city.step().unwrap();
        }
    }

    fn spend_all(city: &mut City) {
        let cash = city.treasury.balance();
        city.treasury.try_debit(cash, "Test".into()).unwrap();
    }

    /// Nobody pays taxes here.
    fn poor() -> City {
        let mut city = City::living().ok().unwrap();
        months(&mut city, 2);
        city.set_taxes(ByZone::default()).unwrap();
        spend_all(&mut city);
        city
    }

    fn broke() -> City {
        let mut city = poor();
        months(&mut city, EMERGENCY_MONTHS);
        city
    }

    /// The same, but with bonds from better days.
    fn broke_with_bonds() -> City {
        let mut city = City::living().ok().unwrap();
        months(&mut city, 2);
        city.issue_bond(50_000.0, 60).unwrap();
        city.set_taxes(ByZone::default()).unwrap();
        spend_all(&mut city);
        months(&mut city, EMERGENCY_MONTHS);
        city
    }

    #[test]
    fn the_region_helps_after_months_without_money() {
        let mut city = poor();
        months(&mut city, EMERGENCY_MONTHS - 1);
        assert_eq!(
            city.accept_rescue(Condition::Taxes),
            Err(RescueRefusal::NoEmergency)
        );
        months(&mut city, 1);
        assert!(city.rescue.is_emergency());
        let settlement = *city.last_settlement();
        let missing = settlement.unpaid_operating_cost;
        assert!(missing > 0.0);
        let before = city.treasury.balance();
        let amount = city.accept_rescue(Condition::Taxes).unwrap();
        assert_eq!(amount, help_for(&settlement));
        assert!(amount >= missing * 6.0 && amount % 1_000.0 == 0.0);
        assert_eq!(city.treasury.balance(), before + amount);
        assert_eq!(city.rescue.loan().unwrap().owed, amount);
        assert_eq!(city.treasury.audit().mistakes(), 0);
    }

    #[test]
    fn a_city_that_can_pay_starts_over() {
        let mut city = poor();
        months(&mut city, EMERGENCY_MONTHS - 1);
        city.treasury.credit(500_000.0, "Test".into());
        months(&mut city, 1);
        assert_eq!(city.rescue.short_months(), 0);
    }

    #[test]
    fn the_region_wants_taxes_and_no_new_bonds() {
        let mut city = broke();
        assert_eq!(city.region_tax_floor(), None);
        city.accept_rescue(Condition::Taxes).unwrap();
        assert_eq!(city.taxes().rates().residential, TAX_FLOOR);
        assert_eq!(city.taxes().rates().industrial, TAX_FLOOR);
        let low = ByZone {
            residential: 0.11,
            commercial: 0.2,
            industrial: 0.2,
        };
        assert_eq!(city.set_taxes(low), Err(TaxRefusal::Region));
        let high = ByZone {
            residential: 0.15,
            ..low
        };
        assert_eq!(city.set_taxes(high), Ok(()));
        months(&mut city, 1);
        assert_eq!(city.last_settlement().unpaid_operating_cost, 0.0);
        assert_eq!(city.bond_offer(10_000.0, 24), Err(BondRefusal::Region));
    }

    #[test]
    fn a_city_can_save_on_services_instead() {
        let mut city = broke();
        let taxes = *city.taxes().rates();
        city.set_funding(Department::Police, 50.0);
        city.set_funding(Department::Fire, 120.0);
        let before = city.services().total_operating_cost();
        city.accept_rescue(Condition::Services).unwrap();
        assert_eq!(*city.taxes().rates(), taxes);
        assert_eq!(city.region_tax_floor(), None);
        let funding = |city: &City, it| city.services().funding(it);
        assert_eq!(funding(&city, Department::Police), 50.0);
        assert_eq!(funding(&city, Department::Fire), SERVICE_CEILING);
        assert!(city.services().total_operating_cost() < before);
        assert_eq!(city.set_funding(Department::Fire, 100.0), SERVICE_CEILING);
        assert_eq!(city.bond_offer(10_000.0, 24), Err(BondRefusal::Region));
        let mut loaded = again(&city);
        assert_eq!(save(&loaded), save(&city));
        assert_eq!(loaded.set_funding(Department::Fire, 100.0), SERVICE_CEILING);
        city.treasury.credit(100_000.0, "Test".into());
        city.repay_rescue().unwrap();
        assert_eq!(city.set_funding(Department::Fire, 100.0), 100.0);
        // A save cannot have more money for services than the region allows.
        let mut bad = serde_json::to_value(loaded.saved()).unwrap();
        let fire = bad.pointer_mut("/services/funding/fire").unwrap();
        *fire = 100.into();
        assert!(City::load(bad.to_string().as_bytes()).is_err());
    }

    #[test]
    fn the_council_can_force_taxes_below_what_the_region_wants() {
        let limit = ByZone {
            residential: 0.05,
            commercial: 0.2,
            industrial: 0.12,
        };
        let floor = tax_floor(Some(&limit));
        assert_eq!(floor.residential, 0.05);
        assert_eq!((floor.commercial, floor.industrial), (0.12, 0.12));
    }

    #[test]
    fn a_city_with_a_surplus_pays_the_region_back() {
        let mut city = broke();
        let amount = city.accept_rescue(Condition::Taxes).unwrap();
        months(&mut city, 1);
        assert_eq!(city.rescue.loan().unwrap().owed, amount);
        let high = ByZone {
            residential: 0.25,
            commercial: 0.25,
            industrial: 0.25,
        };
        city.set_taxes(high).unwrap();
        city.set_water_price(1.0).unwrap();
        city.set_sewage_price(1.0).unwrap();
        months(&mut city, 2);
        let settlement = city.last_settlement();
        assert!(settlement.net_recurring_balance > 0.0, "{settlement:?}");
        let owed = city.rescue.loan().unwrap().owed;
        assert!(owed < amount, "{owed}");
        assert_eq!(city.treasury.audit().mistakes(), 0);
    }

    #[test]
    fn a_city_that_paid_all_back_is_free_again() {
        let mut city = broke();
        assert_eq!(city.repay_rescue(), Err(RescueRefusal::NoLoan));
        let amount = city.accept_rescue(Condition::Taxes).unwrap();
        months(&mut city, 1);
        let before = save(&city);
        assert_eq!(city.repay_rescue(), Err(RescueRefusal::InsufficientFunds));
        assert_eq!(save(&city), before);
        city.treasury.credit(100_000.0, "Test".into());
        assert_eq!(city.repay_rescue(), Ok(amount));
        assert_eq!(city.rescue.loan(), None);
        assert_eq!(city.set_taxes(ByZone::default()), Ok(()));
        assert!(city.bond_offer(10_000.0, 24).is_ok());
    }

    #[test]
    fn the_region_does_not_help_twice_in_a_year() {
        let mut city = broke();
        let first = city.accept_rescue(Condition::Taxes).unwrap();
        let since = city.tick;
        spend_all(&mut city);
        city.taxes = Taxes::new(ByZone::default()).unwrap();
        months(&mut city, EMERGENCY_MONTHS);
        let next = since + NEXT_HELP;
        assert_eq!(
            city.accept_rescue(Condition::Taxes),
            Err(RescueRefusal::TooSoon(next))
        );
        while city.tick < next {
            spend_all(&mut city);
            city.step().unwrap();
        }
        let second = city.accept_rescue(Condition::Taxes).unwrap();
        let loan = city.rescue.loan().unwrap();
        assert_eq!((loan.owed, loan.granted), (first + second, first + second));
    }

    #[test]
    fn a_default_halves_the_bonds_and_scares_lenders_away() {
        let mut city = broke_with_bonds();
        let owed = city.bonds().owed();
        let forgiven = city.default_on_bonds().unwrap();
        assert!((forgiven - owed / 2.0).abs() < 0.01);
        assert!((city.bonds().owed() - (owed - forgiven)).abs() < 1e-6);
        let until = city.tick + NO_LENDERS;
        let again_now = city.default_on_bonds();
        assert_eq!(again_now, Err(RescueRefusal::TooSoon(until)));
        city.treasury.credit(1_000_000.0, "Test".into());
        months(&mut city, 1);
        assert_eq!(city.bond_offer(10_000.0, 24), Err(BondRefusal::Defaulted));
        let mut later = city.rescue;
        later.default_at(0);
        assert_eq!(later.no_lenders_until(NO_LENDERS), None);
    }

    #[test]
    fn voters_are_angry_after_a_default() {
        let mut city = broke_with_bonds();
        let votes = |city: &City| {
            let opinion = city.public_opinion().city.unwrap();
            opinion.votes_for / (opinion.votes_for + opinion.votes_against)
        };
        let before = votes(&city);
        city.default_on_bonds().unwrap();
        let after = votes(&city);
        assert!(after < before - LOST_VOTERS / 2.0, "{before} {after}");
    }

    #[test]
    fn a_city_without_bonds_or_trouble_cannot_default() {
        assert_eq!(broke().default_on_bonds(), Err(RescueRefusal::NoBonds));
        let mut rich = City::living().ok().unwrap();
        assert_eq!(rich.default_on_bonds(), Err(RescueRefusal::NoEmergency));
    }

    #[test]
    fn players_know_for_how_long_there_is_money() {
        let mut city = City::living().ok().unwrap();
        months(&mut city, 2);
        city.set_taxes(ByZone::default()).unwrap();
        months(&mut city, 1);
        let loss = -city.last_settlement().net_recurring_balance;
        let months = city.months_of_money().unwrap();
        assert!((months * loss - city.treasury.balance()).abs() < 1e-3);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        months(&mut city, 2);
        assert!(city.saved().city.rescue.is_none());
        let mut city = broke_with_bonds();
        city.default_on_bonds().unwrap();
        city.accept_rescue(Condition::Taxes).unwrap();
        months(&mut city, 1);
        let mut loaded = again(&city);
        assert_eq!(save(&loaded), save(&city));
        months(&mut city, 4);
        months(&mut loaded, 4);
        assert_eq!(save(&loaded), save(&city));
    }

    #[test]
    fn an_impossible_rescue_is_refused() {
        let mut city = broke_with_bonds();
        city.default_on_bonds().unwrap();
        city.accept_rescue(Condition::Taxes).unwrap();
        let loads = |change: &dyn Fn(&mut prism_domain::rescue::SavedRescue)| {
            let mut save = city.saved();
            change(save.city.rescue.as_mut().unwrap());
            City::load(&serde_json::to_vec(&save).unwrap()).is_ok()
        };
        let later = city.tick + 1;
        assert!(loads(&|_| ()));
        assert!(!loads(&|it| it.short_months = 10_000));
        assert!(!loads(&|it| it.defaulted = Some(later)));
        assert!(!loads(&|it| it.loan.as_mut().unwrap().since = later));
        assert!(!loads(&|it| it.loan.as_mut().unwrap().owed = 0.0));
        assert!(!loads(&|it| it.loan.as_mut().unwrap().granted = 1.0));
    }
}
