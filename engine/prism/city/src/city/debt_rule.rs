//! A promise to owe less than lenders allow, and what lenders make of it.

use prism_domain::debt_rule::SavedDebtRule;

use super::City;
use super::features::InCity;
use crate::credit_history::Terms;
use crate::features::Feature;

/// The part of what lenders allow that a city with the rule can owe.
pub const PART: f64 = 0.5;
/// How much less each bond costs in a year, as a share of it, if lenders believe the promise.
pub const DISCOUNT: f64 = 0.005;
/// How much more after the city gave it up.
pub const DOUBT: f64 = 0.01;
/// How many months lenders remember that.
pub const MEMORY: u32 = 12;

/// The city owes more already than it would promise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwesTooMuch;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DebtRule {
    is_kept: bool,
    doubt: u32,
}

impl Feature for DebtRule {
    type Saved = SavedDebtRule;
    type Reads = ();

    fn of_saved(saved: Self::Saved) -> Self {
        let SavedDebtRule { is_kept, doubt } = saved;
        Self { is_kept, doubt }
    }

    fn to_saved(&self) -> Self::Saved {
        let Self { is_kept, doubt } = *self;
        SavedDebtRule { is_kept, doubt }
    }

    fn can_be(&self, _: u64) -> bool {
        self.doubt <= MEMORY
    }

    fn pass_month(&mut self, (): ()) -> f64 {
        self.doubt = self.doubt.saturating_sub(1);
        0.0
    }
}

impl DebtRule {
    pub fn is_kept(&self) -> bool {
        self.is_kept
    }

    /// How many months lenders still remember that the city gave the rule up.
    pub fn doubt(&self) -> u32 {
        self.doubt
    }

    fn change(&mut self, is_kept: bool) {
        if self.is_kept && !is_kept {
            self.doubt = MEMORY;
        }
        self.is_kept = is_kept;
    }

    /// The part of what lenders allow that the city can owe.
    pub(super) fn part(&self) -> f64 {
        if self.is_kept { PART } else { 1.0 }
    }

    /// What lenders make of it. They do not believe a city that just gave up the rule.
    pub(super) fn apply(&self, terms: &mut Terms) {
        terms.part = self.part();
        if self.doubt > 0 {
            terms.premium += DOUBT;
        } else if self.is_kept {
            terms.premium -= DISCOUNT;
        }
    }
}

impl InCity for DebtRule {
    fn read(&self, _: &City) {}
}

impl City {
    pub fn debt_rule(&self) -> &DebtRule {
        &self.features.debt_rule
    }

    /// The most that the city could owe if it had the rule.
    pub fn debt_under_rule(&self) -> f64 {
        self.debt_limit_with(PART)
    }

    /// Promises to owe no more than that, or gives the rule up.
    pub(super) fn do_keep_debt_rule(&mut self, is_kept: bool) -> Result<(), OwesTooMuch> {
        if is_kept && self.bonds.owed() > self.debt_under_rule() {
            return Err(OwesTooMuch);
        }
        self.features.debt_rule.change(is_kept);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bonds::BondRefusal;
    use crate::city::CityError;

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    fn rate(city: &City) -> f64 {
        city.bond_offer(10_000.0, 60).unwrap().rate
    }

    #[test]
    fn a_promise_makes_bonds_cheaper_and_debt_smaller() {
        let mut city = City::living().ok().unwrap();
        let (usual, limit) = (rate(&city), city.debt_limit());
        city.keep_debt_rule(true).unwrap();
        assert!((usual - DISCOUNT - rate(&city)).abs() < 1e-12);
        assert_eq!(city.debt_limit(), limit * PART);
        let most = city.debt_limit().floor();
        assert!(city.bond_offer(most, 60).is_ok());
        let more = city.bond_offer(most + 1.0, 60).err();
        assert_eq!(more, Some(BondRefusal::Limit));
    }

    #[test]
    fn a_city_that_owes_too_much_cannot_promise() {
        let mut city = City::living().ok().unwrap();
        let most = city.debt_limit().floor();
        city.issue_bond(most, 60).unwrap();
        let before = save(&city);
        assert_eq!(city.keep_debt_rule(true), Err(OwesTooMuch));
        assert_eq!(save(&city), before);
    }

    #[test]
    fn lenders_remember_for_a_year_that_the_rule_was_given_up() {
        let mut city = City::living().ok().unwrap();
        let usual = rate(&city);
        city.keep_debt_rule(false).unwrap();
        assert_eq!(rate(&city), usual, "there was none to give up");
        city.keep_debt_rule(true).unwrap();
        city.keep_debt_rule(false).unwrap();
        assert!((rate(&city) - DOUBT - usual).abs() < 1e-12);
        // Nobody believes the next promise at once.
        city.keep_debt_rule(true).unwrap();
        assert!(rate(&city) > usual);
        for _ in 0..MEMORY {
            city.features.debt_rule.pass_month(());
        }
        assert!(rate(&city) < usual);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        let text = String::from_utf8(save(&city)).unwrap();
        assert!(!text.contains("\"debtRule\""));
        city.keep_debt_rule(true).unwrap();
        city.keep_debt_rule(false).unwrap();
        let mut loaded = City::load(&save(&city)).unwrap();
        for city in [&mut city, &mut loaded] {
            for _ in 0..200 {
                city.step().unwrap();
            }
        }
        assert_eq!(save(&loaded), save(&city));
        assert!(city.debt_rule().doubt() < MEMORY);
    }

    #[test]
    fn doubt_that_lasts_too_long_is_refused() {
        let mut saved = serde_json::to_value(City::living().ok().unwrap().saved()).unwrap();
        for (doubt, is_valid) in [(MEMORY, true), (MEMORY + 1, false)] {
            saved["debtRule"] = serde_json::json!({ "isKept": false, "doubt": doubt });
            let loaded = City::load(saved.to_string().as_bytes());
            if is_valid {
                assert!(loaded.is_ok());
            } else {
                assert_eq!(loaded.err(), Some(CityError::Damaged("debt_rule")));
            }
        }
    }
}
