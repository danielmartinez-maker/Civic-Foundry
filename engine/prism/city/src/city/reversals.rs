//! What the mayor changed, and whether that was before.

use prism_domain::emission_tax::EmissionRate;
use prism_domain::js_math::round;

use super::City;
use crate::inspections::Visits;
use crate::justice::Sentence;
use crate::profit_tax::ProfitRate;
use crate::rent_assistance::Help;
use crate::reversals::{Reversals, Rule, Rules};
use crate::subsidies::Support;

const TICKS_PER_MONTH: u64 = 50;

impl City {
    pub fn reversals(&self) -> &Reversals {
        &self.reversals
    }

    /// The rules of now as numbers, which saves keep: they must not change their meaning.
    pub(super) fn rules_of_now(&self) -> Rules {
        let percent = |share: f64| round(share * 100.0) as u16;
        let support = self.subsidies.support();
        let inspections = &self.inspections;
        let is_inspected = inspections.visits() as u16;
        let rules = [
            (
                Rule::MinimumWage,
                self.minimum_wage().map_or(0, |it| it as u16 + 1),
            ),
            (
                Rule::RentLimit,
                self.rent_limit().rise().map_or(0, |it| it as u16 + 1),
            ),
            (Rule::RentAssistance, self.rent_help() as u16),
            (Rule::Sentence, self.justice.sentence() as u16),
            (Rule::Filters, u16::from(self.has_factory_filters)),
            (Rule::EmissionTax, self.emission_tax.rate() as u16),
            (Rule::ProfitTax, percent(self.profit_tax.rate().share())),
            // Who gets nothing does not matter.
            (
                Rule::Subsidies,
                match percent(support.share()) {
                    0 => 0,
                    share => share * 10 + support.trade() as u16,
                },
            ),
            (Rule::Meals, u16::from(self.school_attendance.has_meals())),
            (Rule::Vaccinations, u16::from(self.flu.is_vaccinating())),
            (
                Rule::Inspections,
                match is_inspected {
                    0 => 0,
                    visits => visits * 10 + inspections.strictness() as u16,
                },
            ),
            (Rule::Auditors, u16::from(self.oversight.has_auditors())),
            (Rule::Books, u16::from(self.press.is_public())),
            (Rule::Pensions, u16::from(self.pensions.is_promised())),
        ];
        rules.into_iter().collect()
    }

    /// The end of a month.
    pub(super) fn review_rules(&mut self, tick: u64) {
        let rules = self.rules_of_now();
        self.reversals.review(tick, &rules);
    }

    /// A new council takes back the newest rule that the mayor brought in.
    pub(super) fn repeal_newest_rule(&mut self, tick: u64) {
        let Some(rule) = self.reversals.at_stake(tick) else {
            return;
        };
        self.drop_rule(rule);
        self.reversals.repeal(rule, tick);
    }

    /// Makes a rule what it is in a new city.
    fn drop_rule(&mut self, rule: Rule) {
        match rule {
            Rule::MinimumWage => self.do_set_minimum_wage(None),
            Rule::RentLimit => self.do_limit_rents(None),
            Rule::RentAssistance => self.do_assist_renters(Help::None),
            Rule::Sentence => self.do_choose_sentence(Sentence::default()),
            Rule::Filters => self.do_require_factory_filters(false),
            Rule::EmissionTax => self.do_tax_emissions(EmissionRate::None),
            Rule::ProfitTax => self.do_set_profit_tax(ProfitRate::default()),
            Rule::Subsidies => self.do_support_firms(Support::default()),
            Rule::Meals => self.do_offer_meals(false),
            Rule::Vaccinations => self.do_offer_vaccinations(false),
            Rule::Inspections => {
                self.do_plan_inspections(Visits::None, self.inspections.strictness());
            }
            Rule::Auditors => self.do_pay_auditors(false),
            Rule::Books => self.do_publish_books(false),
            Rule::Pensions => self.do_promise_pensions(false),
        }
    }

    /// Whether the mayor turned something around in the month that ends now.
    pub(super) fn has_new_reversal(&self, tick: u64) -> bool {
        self.reversals
            .after(tick.saturating_sub(TICKS_PER_MONTH))
            .next()
            .is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reversals::{DOUBT, RULES};
    use prism_domain::subsidies::Trade;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn again(city: &City) -> City {
        City::load(&serde_json::to_vec(&city.saved()).unwrap()).unwrap()
    }

    #[test]
    fn a_new_city_has_no_rules() {
        let city = City::starter().ok().unwrap();
        let rules = city.rules_of_now();
        assert_eq!(rules.len(), RULES.len());
        assert!(rules.values().all(|&it| it == 0), "{rules:?}");
        assert!(city.saved().city.reversals.is_none());
    }

    #[test]
    fn voters_doubt_a_mayor_who_turns_around() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 60);
        let mut other = city.clone();
        for is_offered in [true, false] {
            city.offer_vaccinations(is_offered);
            other.offer_vaccinations(true);
            pass(&mut city, 50);
            pass(&mut other, 50);
        }
        assert_eq!(city.reversals().doubt(city.tick), DOUBT);
        assert_eq!(other.reversals().doubt(other.tick), 0.0);
        let votes = |city: &City| {
            let city = city.public_opinion().city.unwrap();
            city.votes_for / (city.votes_for + city.votes_against)
        };
        let mut calm = city.clone();
        calm.reversals = Reversals::default();
        assert!(votes(&city) < votes(&calm));
    }

    #[test]
    fn every_rule_can_be_dropped() {
        let mut city = City::living().ok().unwrap();
        city.set_minimum_wage(Some(crate::homes::MinimumWage::TenPercent));
        city.limit_rents(Some(crate::rent_limit::Rise::None));
        city.assist_renters(Help::Full);
        city.choose_sentence(Sentence::Prison);
        city.require_factory_filters(true);
        city.tax_emissions(EmissionRate::High);
        city.set_profit_tax(ProfitRate::new(0.1, false).unwrap());
        city.support_firms(Support::new(0.1, Trade::Shops).unwrap());
        city.offer_meals(true);
        city.offer_vaccinations(true);
        city.plan_inspections(Visits::Many, crate::inspections::Strictness::Usual);
        city.pay_auditors(true);
        city.publish_books(true);
        city.promise_pensions(true);
        assert!(city.rules_of_now().values().all(|&it| it != 0));
        for rule in RULES {
            city.drop_rule(rule);
            assert_eq!(city.rules_of_now()[&rule], 0, "{rule:?}");
        }
    }

    #[test]
    fn what_is_tried_within_a_month_does_not_count() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 60);
        city.offer_meals(true);
        pass(&mut city, 10);
        city.offer_meals(false);
        pass(&mut city, 100);
        assert_eq!(*city.reversals(), Reversals::default());
    }

    #[test]
    fn a_loaded_city_remembers_the_same() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 60);
        city.pay_auditors(true);
        let mut loaded = again(&city);
        for is_paid in [true, false] {
            for city in [&mut city, &mut loaded] {
                city.pay_auditors(is_paid);
                pass(city, 70);
            }
            loaded = again(&loaded);
        }
        assert!(city.reversals().doubt(city.tick) > 0.0);
        let [here, there] = [&city, &loaded].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert!(here == there);
    }
}
