//! Fraud in a city hall, and what the mayor does about it.

use super::City;
use crate::budget::paid_share;
use crate::oversight::{
    LAWYERS, Luck, Month, NoTrial, NothingToSay, Oversight, RETURNED, auditors_price, lawyers_price,
};
use crate::weather::hash_unit;

impl City {
    pub fn oversight(&self) -> &Oversight {
        &self.oversight
    }

    /// Decides whether the city pays auditors.
    pub(super) fn do_pay_auditors(&mut self, is_paid: bool) {
        self.oversight.pay_auditors(is_paid);
    }

    /// What auditors ask each month.
    pub fn auditors_price(&self) -> f64 {
        auditors_price(self.running_costs())
    }

    /// The same, if the city pays them.
    pub(super) fn auditors_cost(&self) -> f64 {
        if self.oversight.has_auditors() {
            self.auditors_price()
        } else {
            0.0
        }
    }

    /// What an official adds to the costs of the next month.
    pub(super) fn unexplained_cost(&self) -> f64 {
        self.oversight.unexplained(self.running_costs())
    }

    /// Of the last month.
    fn running_costs(&self) -> f64 {
        self.conditions.settlement.facility_operating_cost
    }

    fn bring_back(&mut self, money: f64) {
        if money > 0.0 {
            self.treasury.credit(money, RETURNED.into());
        }
    }

    /// The mayor admits that money is gone. Returns what comes back.
    pub(super) fn do_admit_fraud(&mut self) -> Result<f64, NothingToSay> {
        let returned = self.oversight.admit(self.tick)?;
        self.bring_back(returned);
        Ok(returned)
    }

    /// The mayor says that no money is gone.
    pub(super) fn do_deny_fraud(&mut self) -> Result<(), NothingToSay> {
        self.oversight.deny()
    }

    /// What the city can ask judges to get back, and what lawyers want for that.
    pub fn trial_offer(&self) -> Result<[f64; 2], NoTrial> {
        let claim = self.oversight.claim()?;
        let price = lawyers_price(claim);
        if self.treasury.balance() < price {
            return Err(NoTrial::NoMoney);
        }
        Ok([claim, price])
    }

    /// Goes to court against those who took money.
    pub(super) fn do_sue_for_fraud(&mut self) -> Result<(), NoTrial> {
        let [_, price] = self.trial_offer()?;
        self.treasury
            .try_debit(price, LAWYERS.to_owned())
            .map_err(|_| NoTrial::NoMoney)?;
        self.oversight.sue(self.tick)
    }

    /// Whether newspapers can write about a new scandal in the month that ends now.
    pub(super) fn has_new_scandal(&self, tick: u64) -> bool {
        let scandal = self.oversight.scandal();
        scandal.is_some_and(|it| it.since + super::press::TICKS_PER_MONTH == tick)
    }

    /// Officials take money, and others find out. After the newspapers of the month.
    pub(super) fn review_city_hall(&mut self, tick: u64) {
        let settlement = &self.conditions.settlement;
        let month = Month {
            cost: settlement.facility_operating_cost,
            taken: settlement.unexplained_cost * paid_share(settlement),
            has_newspapers: self.press.issues().last().is_some_and(|it| it.tick == tick),
            has_public_books: self.press.is_known_to_be_public(tick),
        };
        let seed = self.fate().seed;
        let luck = Luck {
            official: hash_unit(seed, tick, "official"),
            auditors: hash_unit(seed, tick, "auditors"),
            reporters: hash_unit(seed, tick, "fraud"),
            proof: hash_unit(seed, tick, "proof"),
            judges: hash_unit(seed, tick, "judges"),
        };
        let returned = self.oversight.pass_month(tick, month, luck);
        self.bring_back(returned);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use crate::oversight::End;

    /// The living town with this under `oversight`.
    fn town(oversight: &serde_json::Value) -> Result<City, CityError> {
        let mut save = serde_json::to_value(City::living().ok().unwrap().saved()).unwrap();
        save["oversight"] = oversight.clone();
        City::load(save.to_string().as_bytes())
    }

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    #[test]
    fn an_official_makes_the_city_more_expensive() {
        let mut city = town(&serde_json::json!({ "fraud": { "since": 0, "taken": 0.0 } }))
            .ok()
            .unwrap();
        let mut other = City::living().ok().unwrap();
        pass(&mut city, 50);
        pass(&mut other, 50);
        let gone = city.conditions().settlement.unexplained_cost;
        assert!(gone > 0.0);
        assert_eq!(other.conditions().settlement.unexplained_cost, 0.0);
        let more = other.treasury.balance() - city.treasury.balance();
        assert!((more - gone).abs() < 1.0, "{more} {gone}");
    }

    #[test]
    fn a_scandal_costs_votes_and_less_if_the_mayor_admits_it() {
        let quiet = City::living().ok().unwrap();
        let since = quiet.tick;
        let scandal = serde_json::json!({
            "scandal": { "since": since, "taken": 800.0 }, "distrust": 0.05
        });
        let mut city = town(&scandal).ok().unwrap();
        let votes = |city: &City| city.public_opinion().city.unwrap().votes_for;
        assert!(votes(&city) < votes(&quiet));
        let (before, cash) = (votes(&city), city.treasury.balance());
        assert_eq!(city.admit_fraud(), Ok(400.0));
        assert_eq!(city.treasury.balance(), cash + 400.0);
        assert!(votes(&city) > before && votes(&city) < votes(&quiet));
        assert_eq!(city.admit_fraud(), Err(NothingToSay));
        assert_eq!(
            city.oversight().last().map(|it| it.end),
            Some(End::Admitted)
        );
    }

    #[test]
    fn the_city_pays_lawyers_once_and_goes_on_with_its_trial() {
        let fraud = serde_json::json!({
            "last": { "tick": 0, "end": "proven", "missing": 900.0 }, "distrust": 0.1
        });
        let mut city = town(&fraud).ok().unwrap();
        let cash = city.treasury.balance();
        assert_eq!(city.trial_offer(), Ok([900.0, 190.0]));
        let mut poor = city.clone();
        poor.treasury
            .try_debit(cash - 189.0, String::new())
            .unwrap();
        let before = serde_json::to_string(&poor.saved()).unwrap();
        assert_eq!(poor.sue_for_fraud(), Err(NoTrial::NoMoney));
        assert_eq!(serde_json::to_string(&poor.saved()).unwrap(), before);
        assert_eq!(city.sue_for_fraud(), Ok(()));
        assert_eq!(city.treasury.balance(), cash - 190.0);
        assert_eq!(city.sue_for_fraud(), Err(NoTrial::InCourt));
        pass(&mut city, 60);
        let mut loaded = City::load(&serde_json::to_vec(&city.saved()).unwrap()).unwrap();
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(city.oversight(), loaded.oversight());
        assert_eq!(city.oversight().trial(), None);
        assert!(city.oversight().judgment().is_some());
    }

    #[test]
    fn auditors_cost_money_as_long_as_the_city_pays_them() {
        let mut city = City::living().ok().unwrap();
        assert_eq!(city.auditors_cost(), 0.0);
        let before = city.saved();
        city.pay_auditors(true);
        assert!(city.auditors_cost() >= 100.0);
        city.pay_auditors(false);
        assert_eq!(
            serde_json::to_string(&city.saved()).unwrap(),
            serde_json::to_string(&before).unwrap()
        );
    }

    #[test]
    fn a_loaded_city_goes_on_with_its_scandal() {
        let scandal = serde_json::json!({
            "auditors": true, "distrust": 0.05,
            "scandal": { "since": 0, "taken": 10.0, "denied": true }
        });
        let mut city = town(&scandal).ok().unwrap();
        pass(&mut city, 20);
        let save = serde_json::to_vec(&city.saved()).unwrap();
        let mut loaded = City::load(&save).ok().unwrap();
        pass(&mut city, 250);
        pass(&mut loaded, 250);
        assert_eq!(city.oversight(), loaded.oversight());
        assert_eq!(city.oversight().scandal(), None);
        assert!(city.oversight().last().is_some());
    }

    #[test]
    fn fraud_that_cannot_be_is_refused() {
        for wrong in [
            serde_json::json!({ "distrust": 2.0 }),
            serde_json::json!({ "fraud": { "since": 1_000_000, "taken": 0.0 } }),
            serde_json::json!({ "scandal": { "since": 0, "taken": -1.0 } }),
            serde_json::json!({ "trial": { "since": 1_000_000, "claim": 1.0 } }),
            serde_json::json!({ "trial": { "since": 0, "claim": -1.0 } }),
            serde_json::json!({ "judgment": { "tick": 1_000_000 } }),
            serde_json::json!({ "last": { "tick": 0, "end": "forgotten", "missing": 1.0 } }),
        ] {
            assert_eq!(
                town(&wrong).err(),
                Some(CityError::Damaged("oversight")),
                "{wrong}"
            );
        }
    }
}
