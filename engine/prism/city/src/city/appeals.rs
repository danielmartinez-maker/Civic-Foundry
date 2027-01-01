//! What firms ask of the mayor of a city.

use prism_world::js_math::clamp01;

use super::City;
use crate::appeals::{
    Appeal, Appeals, Burdens, CONTINUANCE_FEE, CONTINUANCE_POSTING, ContinuanceRefusal, Wish,
};
use crate::opinion::Concern;
use crate::petitions::NothingToAnswer;
use crate::zones::ZoneKind;

/// What residents want before firms get lower taxes.
const NEEDS: [Concern; 5] = [
    Concern::Safety,
    Concern::Health,
    Concern::Schools,
    Concern::Parks,
    Concern::Waste,
];

impl City {
    pub fn appeals(&self) -> &Appeals {
        &self.appeals
    }

    /// An unanswered appeal can be continued once for a fixed processing fee.
    pub fn appeal_continuance_offer(&self) -> Result<Appeal, ContinuanceRefusal> {
        let offered = self.appeals.continuance_quote(self.tick)?;
        if self.treasury.balance() < CONTINUANCE_FEE {
            return Err(ContinuanceRefusal::InsufficientFunds);
        }
        Ok(offered)
    }

    /// Pay the actual Treasury fee and change the existing open appeal, or
    /// change neither. This is an administrative notice, not an answer.
    pub(super) fn do_continue_appeal(&mut self) -> Result<Appeal, ContinuanceRefusal> {
        let continued = self.appeal_continuance_offer()?;
        self.treasury
            .try_debit(CONTINUANCE_FEE, CONTINUANCE_POSTING.to_owned())
            .map_err(|_| ContinuanceRefusal::InsufficientFunds)?;
        self.appeals.record_continuance(continued);
        Ok(continued)
    }

    /// Promises what firms ask for.
    pub(super) fn do_promise_appeal(&mut self) -> Result<Appeal, NothingToAnswer> {
        self.appeals.promise(self.tick)
    }

    pub(super) fn do_decline_appeal(&mut self) -> Result<Appeal, NothingToAnswer> {
        self.appeals.decline(self.tick)
    }

    /// What bothers firms now, in the order of `appeals::WISHES`.
    fn burdens(&self) -> Burdens {
        let rates = self.taxes.rates();
        [
            self.profit_tax.rate().share(),
            f64::max(rates.commercial, rates.industrial),
            1.0 - clamp01(
                self.supplied_to(|kind| kind.zone != ZoneKind::Residential)
                    .least(),
            ),
            self.appeals.late_freight(self.economy.freight()),
        ]
    }

    pub fn burden(&self, wish: Wish) -> f64 {
        let at = crate::appeals::WISHES.iter().position(|&it| it == wish);
        at.map_or(0.0, |at| self.burdens()[at])
    }

    /// How much residents miss of what the city gives them, from 0 to 1.
    fn missing_services(&self) -> f64 {
        let opinion = self.public_opinion().city;
        opinion.map_or(0.0, |it| {
            let missing = NEEDS.map(|need| 1.0 - it.of(need).satisfaction);
            missing.iter().sum::<f64>() / NEEDS.len() as f64
        })
    }

    /// The end of a month.
    pub(super) fn review_appeals(&mut self, tick: u64) {
        let firms = self.economy.firms().filter(|it| it.is_open()).count();
        let burdens = self.burdens();
        let mut appeals = std::mem::take(&mut self.appeals);
        appeals.count_freight(self.economy.freight());
        appeals.review(tick, &burdens, firms as u32, || self.missing_services());
        self.appeals = appeals;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profit_tax::ProfitRate;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn set_profit_tax(city: &mut City, share: f64) {
        let rate = ProfitRate::new(share, false).unwrap();
        city.set_profit_tax(rate);
    }

    /// A city whose firms ask for a lower profit tax.
    fn asked() -> City {
        let mut city = City::living().ok().unwrap();
        set_profit_tax(&mut city, 0.2);
        let left = 250 - city.tick;
        pass(&mut city, left);
        assert_eq!(city.appeals().open().unwrap().wish, Wish::ProfitTax);
        city
    }

    #[test]
    fn appeal_continuance_costs_once_replays_and_expires_exactly() {
        use crate::appeals::{CONTINUANCE_FEE, CONTINUANCE_POSTING, ContinuanceRefusal};
        let mut city = asked();
        let before = city.save_file().unwrap();
        let cash = city.treasury.balance();
        let old = city.appeals().open().unwrap();
        let quote = city.appeal_continuance_offer().unwrap();
        assert_eq!(quote.until, old.until + 50);
        assert_eq!(city.save_file().unwrap(), before);
        let mut poor = city.clone();
        poor.treasury
            .try_debit(cash, "Test spend".to_owned())
            .unwrap();
        let poor_before = poor.save_file().unwrap();
        assert_eq!(
            poor.continue_appeal(),
            Err(ContinuanceRefusal::InsufficientFunds)
        );
        assert_eq!(poor.save_file().unwrap(), poor_before);
        assert_eq!(city.continue_appeal(), Ok(quote));
        assert_eq!(city.treasury.balance(), cash - CONTINUANCE_FEE);
        let last = city.treasury.postings().iter().last().unwrap();
        assert_eq!(last.amount, -CONTINUANCE_FEE);
        assert_eq!(last.reason, CONTINUANCE_POSTING);
        let paid = city.save_file().unwrap();
        assert_eq!(
            city.continue_appeal(),
            Err(ContinuanceRefusal::AlreadyContinued)
        );
        assert_eq!(city.save_file().unwrap(), paid);
        let mut loaded = City::load(&paid).ok().unwrap();
        assert_eq!(
            loaded.continue_appeal(),
            Err(ContinuanceRefusal::AlreadyContinued)
        );
        let mut replay = City::load(city.journal().first_save().unwrap())
            .ok()
            .unwrap();
        for entry in city.journal().entries() {
            let advance = entry.tick - replay.tick;
            pass(&mut replay, advance);
            assert!(replay.redo(&entry.edit));
        }
        let advance = city.tick - replay.tick;
        pass(&mut replay, advance);
        assert_eq!(replay.save_file().unwrap(), paid);

        let mut invalid = serde_json::to_value(city.saved()).unwrap();
        invalid["appeals"]["open"]["until"] = 450.into();
        assert!(City::load(invalid.to_string().as_bytes()).is_err());
        invalid["appeals"]["open"]["until"] = 400.into();
        invalid["appeals"]["open"]["isPromised"] = true.into();
        assert!(City::load(invalid.to_string().as_bytes()).is_err());

        for one in [&mut city, &mut loaded] {
            let advance = old.until - one.tick;
            pass(one, advance);
            assert!(one.appeals().open().is_some());
            pass(one, 50);
            assert!(one.appeals().open().is_none());
            assert_eq!(
                one.appeals().remembered().last().unwrap().ending,
                crate::petitions::Ending::Ignored
            );
            assert_eq!(one.continue_appeal(), Err(ContinuanceRefusal::NoUnanswered));
        }
        assert_eq!(loaded.save_file(), city.save_file());
        let mut answered = City::load(&before).ok().unwrap();
        answered.decline_appeal().unwrap();
        assert_eq!(
            answered.continue_appeal(),
            Err(ContinuanceRefusal::NoUnanswered)
        );
        assert_eq!(answered.treasury.balance(), cash);
    }

    #[test]
    fn firms_get_what_the_mayor_promised() {
        let mut city = asked();
        city.promise_appeal().unwrap();
        pass(&mut city, 50);
        assert!(city.appeals().open().is_some());
        set_profit_tax(&mut city, 0.1);
        pass(&mut city, 50);
        assert_eq!(city.appeals().open(), None);
        assert!(city.appeals().trust(city.tick) > 0.5);
        // Residents who miss parks and doctors do not like it.
        let envy = city.appeals().envy(city.tick);
        assert!(envy > 0.0);
        let mut other = city.clone();
        other.appeals = Appeals::default();
        let votes = |city: &City| city.public_opinion().city.unwrap().votes_for;
        assert!(votes(&city) < votes(&other));
    }

    #[test]
    fn a_city_without_high_taxes_hears_nothing() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 260);
        assert_eq!(city.appeals().open(), None);
        assert!(city.appeals().remembered().is_empty());
        assert!(city.promise_appeal().is_err());
    }

    #[test]
    fn a_loaded_city_has_the_same_appeal() {
        let mut city = asked();
        city.promise_appeal().unwrap();
        pass(&mut city, 20);
        let save = serde_json::to_vec(&city.saved()).unwrap();
        let mut loaded = City::load(&save).ok().unwrap();
        pass(&mut city, 400);
        pass(&mut loaded, 400);
        assert!(!city.appeals().remembered().is_empty());
        let [here, there] = [&city, &loaded].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert!(here == there);
    }
}
