//! Elections in a city.

use super::City;
use crate::elections::{
    CAMPAIGN, Campaign, CampaignRefusal, Elections, FEWEST_ADULTS, TICKS_PER_TERM, campaign_price,
    is_season, is_won, next_after,
};
use crate::opinion::Concern;
use crate::opponents::name;
use crate::referendums::{
    Question, REFERENDUM, Referendum, ReferendumRefusal, TalkRefusal, day_of, is_question, price,
    raised, talk_price,
};

const TICKS_PER_MONTH: u64 = 50;

impl City {
    pub fn elections(&self) -> &Elections {
        &self.elections
    }

    pub(super) fn do_adopt_term_limits(
        &mut self,
    ) -> Result<(), crate::elections::CharterAlreadyAdopted> {
        self.elections.adopt_charter(self.tick)
    }

    /// Lets residents vote if this is the day.
    pub(super) fn hold_election(&mut self, tick: u64) {
        if !tick.is_multiple_of(TICKS_PER_TERM) {
            return;
        }
        self.elections.clear_council_bond_vote();
        if let Some(opinion) = self.public_opinion().city {
            self.elections.hold(tick, &opinion, self.taxes.rates());
            let result = self.elections.results().last();
            if result.is_some_and(|it| it.tick == tick && !it.open_seat && !is_won(it)) {
                self.repeal_newest_rule(tick);
            }
        }
        self.elections.end_campaigns();
        self.end_promise(tick);
        self.elections.referendums_mut().forget();
        self.petitions.forget();
        self.protests.forget();
    }

    /// Sees at the end of a month who stands against the mayor, and what became better.
    pub(super) fn review_opponents(&mut self, tick: u64) {
        if let Some(opinion) = self.public_opinion().city {
            self.elections.review_opponents(tick, &opinion);
        }
    }

    /// Whether somebody began to stand against the mayor in the month that ends at a tick.
    pub(super) fn has_new_opponent(&self, tick: u64) -> bool {
        let opponent = self.elections.opponent();
        opponent.is_some_and(|it| it.tick + TICKS_PER_MONTH == tick)
    }

    /// The name of who stands against the mayor in the next election.
    pub fn opponent_name(&self) -> Option<String> {
        self.elections.opponent()?;
        Some(name(self.fate().seed, next_after(self.tick)))
    }

    /// The name of who leads the council.
    pub fn council_leader_name(&self) -> Option<String> {
        let leader = self.elections.leader(self.tick)?;
        Some(name(self.fate().seed, leader.tick))
    }

    /// What a campaign about something would cost now, or why there can be none.
    pub fn campaign_price(&self, topic: Concern) -> Result<f64, CampaignRefusal> {
        if self.elections.open_seat_due() {
            return Err(CampaignRefusal::TermLimited);
        }
        if !is_season(self.tick) {
            return Err(CampaignRefusal::TooEarly);
        }
        if self.elections.campaign().is_some() {
            return Err(CampaignRefusal::Underway);
        }
        let opinion = self.public_opinion().city;
        let voters = opinion.filter(|it| it.adults >= FEWEST_ADULTS);
        let voters = voters.ok_or(CampaignRefusal::NoVote)?;
        if voters.of(topic).importance <= 0.0 {
            return Err(CampaignRefusal::NotKnown);
        }
        let price = campaign_price(voters.adults);
        if price > self.treasury.balance() {
            return Err(CampaignRefusal::InsufficientFunds);
        }
        Ok(price)
    }

    /// Pays for a campaign that lasts until the election, or changes nothing. Returns the
    /// price.
    pub(super) fn do_start_campaign(&mut self, topic: Concern) -> Result<f64, CampaignRefusal> {
        let price = self.campaign_price(topic)?;
        let paid = self.treasury.try_debit(price, CAMPAIGN.to_owned());
        paid.map_err(|_| CampaignRefusal::InsufficientFunds)?;
        let tick = self.tick;
        self.elections.begin_campaign(Campaign { tick, topic });
        Ok(price)
    }

    /// Whether the council watches the money, after a defeat.
    pub fn is_watched(&self) -> bool {
        self.elections.is_defeated(self.tick)
    }

    /// The current elected-council bond motion, including the actual poll that
    /// would be used if it were called now. This quote changes nothing.
    pub fn council_bond_offer(
        &self,
    ) -> Result<crate::elections::CouncilTally, crate::elections::CouncilRefusal> {
        if self.elections.council_bond_result(self.tick).is_some() {
            return Err(crate::elections::CouncilRefusal::AlreadyVoted);
        }
        if self.elections.allow_bonds(self.tick) {
            return Err(crate::elections::CouncilRefusal::NotNeeded);
        }
        if self
            .elections
            .referendums()
            .coming()
            .is_some_and(|vote| vote.question == Question::Bonds)
        {
            return Err(crate::elections::CouncilRefusal::PendingReferendum);
        }
        let poll = self.opinion_on(Question::Bonds).city;
        self.elections
            .council_bond_offer(self.tick, poll.as_ref())
            .map(|(_, tally)| tally)
    }

    /// Hold one binding vote per defeated term. A rejected motion is an actual vote;
    /// only an unavailable motion is a refusal. Neither moves cash or creates a bond.
    pub(super) fn do_vote_on_bonds(
        &mut self,
    ) -> Result<crate::elections::CouncilTally, crate::elections::CouncilRefusal> {
        let poll = self.opinion_on(Question::Bonds).city;
        let (vote, tally) = self
            .elections
            .council_bond_offer(self.tick, poll.as_ref())?;
        self.elections.hold_council_bond_vote(vote);
        Ok(tally)
    }

    /// Lets residents vote on what the mayor asked, if this is the day.
    pub(super) fn hold_referendum(&mut self, tick: u64) {
        let referendums = self.elections.referendums();
        let coming = referendums.coming().filter(|it| day_of(it.tick) <= tick);
        let Some(Referendum { question, .. }) = coming else {
            return;
        };
        let opinion = self.opinion_on(question).city;
        self.elections.referendums_mut().hold(opinion.as_ref());
    }

    /// What a vote on something would cost now, or why there can be none.
    pub fn referendum_price(&self, question: Question) -> Result<f64, ReferendumRefusal> {
        let limit = self.elections.tax_limit(self.tick);
        let limit = limit.ok_or(ReferendumRefusal::NotNeeded)?;
        if question == Question::Bonds
            && self
                .elections
                .council_bond_result(self.tick)
                .is_some_and(|(_, tally)| tally.passed())
        {
            return Err(ReferendumRefusal::NotNeeded);
        }
        if !is_question(question) {
            return Err(ReferendumRefusal::Points);
        }
        let referendums = self.elections.referendums();
        if referendums.coming().is_some() {
            return Err(ReferendumRefusal::Underway);
        }
        if referendums.about(question).is_some() {
            return Err(ReferendumRefusal::Answered);
        }
        if let Question::Taxes { points } = question
            && raised(&limit, points) == limit
        {
            return Err(ReferendumRefusal::Points);
        }
        if day_of(self.tick) >= next_after(self.tick) {
            return Err(ReferendumRefusal::TooLate);
        }
        let opinion = self.public_opinion().city;
        let voters = opinion.filter(|it| it.adults >= FEWEST_ADULTS);
        let price = price(voters.ok_or(ReferendumRefusal::NoVote)?.adults);
        if price > self.treasury.balance() {
            return Err(ReferendumRefusal::InsufficientFunds);
        }
        Ok(price)
    }

    /// Pays for a vote that comes later, or changes nothing. Returns the price.
    pub(super) fn do_call_referendum(
        &mut self,
        question: Question,
    ) -> Result<f64, ReferendumRefusal> {
        let price = self.referendum_price(question)?;
        let paid = self.treasury.try_debit(price, REFERENDUM.to_owned());
        paid.map_err(|_| ReferendumRefusal::InsufficientFunds)?;
        self.elections.referendums_mut().call(self.tick, question);
        Ok(price)
    }

    /// What it costs now to speak for a yes in the next vote, or why that cannot be.
    pub fn talk_price(&self) -> Result<f64, TalkRefusal> {
        let coming = self.elections.referendums().coming();
        if coming.ok_or(TalkRefusal::NoVote)?.campaign {
            return Err(TalkRefusal::Underway);
        }
        let adults = self.public_opinion().city.map(|it| it.adults);
        let price = talk_price(adults.ok_or(TalkRefusal::NoVote)?);
        if price > self.treasury.balance() {
            return Err(TalkRefusal::InsufficientFunds);
        }
        Ok(price)
    }

    /// Pays for a campaign for a yes, or changes nothing. Returns the price.
    pub(super) fn do_speak_for_a_yes(&mut self) -> Result<f64, TalkRefusal> {
        let price = self.talk_price()?;
        let paid = self.treasury.try_debit(price, REFERENDUM.to_owned());
        paid.map_err(|_| TalkRefusal::InsufficientFunds)?;
        self.elections.referendums_mut().speak();
        Ok(price)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bonds::BondRefusal;
    use crate::city::CityError;
    use crate::elections::is_won;
    use crate::opponents::{Opponent, answer, relief};
    use crate::reversals::Rule;
    use crate::taxes::TaxRefusal;
    use prism_domain::compat::city_save::ByZone;

    const SEASON: u64 = TICKS_PER_TERM - 300;

    fn run(city: &mut City, tick: u64) {
        while city.tick < tick {
            city.step().unwrap();
        }
    }

    fn living_until(tick: u64) -> City {
        let mut city = City::living().ok().unwrap();
        run(&mut city, tick);
        city
    }

    fn rates(rate: f64) -> ByZone {
        ByZone {
            residential: rate,
            commercial: rate,
            industrial: rate,
        }
    }

    /// The opponent talks about the highest taxes.
    fn taxed() -> City {
        let mut city = living_until(SEASON - 1);
        city.set_taxes(rates(0.25)).unwrap();
        run(&mut city, SEASON);
        let taxes = city.public_opinion().city.unwrap().of(Concern::Taxes);
        let mut save = serde_json::to_value(city.saved()).unwrap();
        save["opponent"]["topic"] = "taxes".into();
        save["opponent"]["satisfaction"] = taxes.satisfaction.into();
        City::load(save.to_string().as_bytes()).ok().unwrap()
    }

    /// The mayor lost, and the opponent leads the council.
    fn beaten() -> City {
        let mut city = taxed();
        run(&mut city, TICKS_PER_TERM);
        assert!(!is_won(city.elections.results().last().unwrap()));
        city
    }

    #[test]
    fn a_campaign_for_a_yes_wins_votes_and_costs_trust_if_it_fails() {
        let mut city = beaten();
        let question = Question::Bonds;
        assert_eq!(city.speak_for_a_yes(), Err(TalkRefusal::NoVote));
        city.call_referendum(question).unwrap();
        let share = |city: &City| {
            let it = city.opinion_on(question).city.unwrap();
            it.votes_for / (it.votes_for + it.votes_against)
        };
        let (before, balance) = (share(&city), city.treasury.balance());
        let price = city.speak_for_a_yes().unwrap();
        assert_eq!(city.treasury.balance(), balance - price);
        assert!(share(&city) > before, "{before}");
        let minds = city.opinion_spoken(question, false).city.unwrap();
        assert_eq!(
            minds.votes_for / (minds.votes_for + minds.votes_against),
            before
        );
        assert_eq!(city.speak_for_a_yes(), Err(TalkRefusal::Underway));
        let day = day_of(city.tick);
        run(&mut city, day - 20);
        let mut loaded = City::load(&city.save_file().unwrap()).ok().unwrap();
        run(&mut city, day);
        run(&mut loaded, day);
        assert_eq!(loaded.save_file().unwrap(), city.save_file().unwrap());
        // Whatever they said: a no costs trust, and a yes does not.
        let answered = |city: &City, yes: u64, no: u64| {
            let mut save = serde_json::to_value(city.saved()).unwrap();
            assert_eq!(save["referendums"][0]["campaign"], true);
            let result = &mut save["referendums"][0]["result"];
            (result["yes"], result["no"]) = (yes.into(), no.into());
            City::load(save.to_string().as_bytes()).ok().unwrap()
        };
        let votes = |city: &City| city.public_opinion().city.unwrap().votes_for;
        let (won, lost) = (answered(&city, 20, 10), answered(&city, 10, 20));
        assert_eq!(won.elections().referendums().rebuff(), 0.0);
        assert_eq!(
            lost.elections().referendums().rebuff(),
            crate::referendums::REBUFF
        );
        assert!(votes(&lost) < votes(&won));
    }

    #[test]
    fn council_bond_motion_persists_without_borrowing_and_replays_exactly() {
        use crate::elections::CouncilRefusal;
        let mut city = beaten();
        assert!(!city.elections().allow_bonds(city.tick));
        let before = city.saved().city;
        let preview = city.council_bond_offer().unwrap();
        let tally = city.vote_on_bonds().unwrap();
        assert_eq!(tally, preview);
        let after = city.saved().city;
        assert_eq!(after.treasury, before.treasury);
        assert_eq!(after.bonds, before.bonds);
        let vote = after.council_bond_vote.unwrap();
        assert_eq!(city.elections().allow_bonds(city.tick), tally.passed());
        // A passed motion removes only the elected council's refusal. The
        // actual lender still rejects an invalid bond request.
        let quote = city.bond_offer(1.0, 24);
        assert!(quote.is_err());
        assert_eq!(matches!(quote, Err(BondRefusal::Council)), !tally.passed());
        if tally.passed() {
            assert_eq!(
                city.referendum_price(Question::Bonds),
                Err(ReferendumRefusal::NotNeeded)
            );
        }
        let bytes = city.save_file().unwrap();
        assert_eq!(city.vote_on_bonds(), Err(CouncilRefusal::AlreadyVoted));
        assert_eq!(city.save_file().unwrap(), bytes);
        let mut loaded = City::load(&bytes).ok().unwrap();
        assert_eq!(
            loaded.elections().council_bond_result(loaded.tick),
            Some((vote, tally))
        );
        assert_eq!(loaded.vote_on_bonds(), Err(CouncilRefusal::AlreadyVoted));
        let first = city.journal().first_save().unwrap();
        let mut replay = City::load(first).ok().unwrap();
        for entry in city.journal().entries() {
            run(&mut replay, entry.tick);
            assert!(replay.redo(&entry.edit));
        }
        run(&mut replay, city.tick);
        assert_eq!(replay.save_file(), city.save_file());

        let mut damaged = serde_json::to_value(city.saved()).unwrap();
        damaged["councilBondVote"]["yes"] = (vote.eligible + 1).into();
        assert!(City::load(damaged.to_string().as_bytes()).is_err());
        damaged["councilBondVote"] = serde_json::Value::Null;
        assert!(City::load(damaged.to_string().as_bytes()).is_err());
        run(&mut loaded, 2 * TICKS_PER_TERM);
        assert!(
            loaded
                .elections()
                .council_bond_result(loaded.tick)
                .is_none()
        );
        assert!(loaded.saved().city.council_bond_vote.is_none());
    }

    #[test]
    fn somebody_stands_with_what_costs_the_mayor_votes() {
        let mut city = living_until(SEASON - 1);
        assert_eq!(city.elections.opponent(), None);
        assert_eq!(city.opponent_name(), None);
        run(&mut city, SEASON);
        let opinion = city.public_opinion().city.unwrap();
        let opponent = city.elections.opponent().unwrap();
        let about = opinion.of(opponent.topic);
        assert_eq!(opponent.satisfaction, about.satisfaction);
        assert!(city.opinion_without_opponent().city.unwrap().votes_for > opinion.votes_for);
        assert_eq!(opponent.tick, SEASON);
        let name = city.opponent_name();
        assert!(name.is_some());
        run(&mut city, TICKS_PER_TERM - 1);
        assert_eq!(city.opponent_name(), name);
        run(&mut city, TICKS_PER_TERM);
        assert_eq!(city.elections.opponent(), None);
    }

    #[test]
    fn an_opponent_wins_votes_but_changes_no_minds() {
        let city = taxed();
        let with = city.public_opinion();
        let without = city.opinion_without_opponent();
        let (with, without) = (with.city.unwrap(), without.city.unwrap());
        assert!(with.votes_for < without.votes_for);
        assert_eq!(with.approval, without.approval);
        assert_eq!(with.judgments, without.judgments);
    }

    #[test]
    fn an_opponent_has_nothing_to_say_once_it_is_better() {
        let mut city = taxed();
        let opponent = city.elections.opponent().unwrap();
        run(&mut city, SEASON + 50);
        assert_eq!(city.elections.opponent(), Some(opponent), "nothing changed");
        city.set_taxes(rates(0.2)).unwrap();
        run(&mut city, SEASON + 100);
        let now = city.public_opinion().city.unwrap();
        assert!(now.of(Concern::Taxes).satisfaction >= answer(&opponent));
        let after = city.elections.opponent().unwrap();
        assert!(after.is_answered);
        assert_eq!(city.public_opinion(), city.opinion_without_opponent());
        // It does not matter what happens later.
        city.set_taxes(rates(0.25)).unwrap();
        run(&mut city, SEASON + 150);
        assert_eq!(city.elections.opponent(), Some(after));
    }

    #[test]
    fn a_new_council_takes_back_the_newest_rule() {
        let mut city = taxed();
        city.offer_meals(true);
        run(&mut city, TICKS_PER_TERM - 60);
        city.offer_vaccinations(true);
        run(&mut city, TICKS_PER_TERM - 1);
        let rules = |city: &City| {
            let reversals = city.saved().city.reversals.unwrap();
            reversals.known.into_keys().collect::<Vec<_>>()
        };
        assert_eq!(rules(&city), [Rule::Meals, Rule::Vaccinations]);
        run(&mut city, TICKS_PER_TERM);
        assert!(city.is_watched());
        assert_eq!(rules(&city), [Rule::Meals]);
        let repealed: Vec<_> = city.reversals().repealed_after(0).collect();
        assert_eq!(repealed, [Rule::Vaccinations]);
        // The mayor is not to blame.
        run(&mut city, TICKS_PER_TERM + 50);
        assert_eq!(city.reversals().doubt(city.tick), 0.0);
        let save = serde_json::to_string(&city.saved()).unwrap();
        let again = City::load(save.as_bytes()).ok().unwrap();
        assert_eq!(again.reversals(), city.reversals());
    }

    #[test]
    fn a_council_stops_to_watch_once_its_topic_is_much_better() {
        let mut city = beaten();
        let leader = city.elections.leader(city.tick).unwrap();
        assert_eq!(
            (leader.tick, leader.topic),
            (TICKS_PER_TERM, Concern::Taxes)
        );
        assert!(city.council_leader_name().is_some());
        assert_eq!(city.set_taxes(rates(0.251)), Err(TaxRefusal::Rate));
        assert_eq!(city.issue_bond(10_000.0, 24), Err(BondRefusal::Council));
        city.set_taxes(rates(0.15)).unwrap();
        assert!(city.is_watched());
        run(&mut city, TICKS_PER_TERM + 50);
        let now = city.public_opinion().city.unwrap();
        assert!(now.of(Concern::Taxes).satisfaction >= relief(&leader));
        assert!(!city.is_watched());
        assert_eq!(city.elections.tax_limit(city.tick), None);
        assert!(city.elections.allow_bonds(city.tick));
        assert!(city.elections.leader(city.tick).unwrap().is_answered);
        // A loaded city still has a satisfied council.
        let text = serde_json::to_vec(&city.saved()).unwrap();
        let mut other = City::load(&text).ok().unwrap();
        assert!(!other.is_watched());
        run(&mut city, 2 * TICKS_PER_TERM + 10);
        run(&mut other, 2 * TICKS_PER_TERM + 10);
        let saves = [&city, &other].map(|it| serde_json::to_string(&it.saved()).unwrap());
        assert_eq!(saves[0], saves[1]);
    }

    #[test]
    fn saves_with_impossible_opponents_are_refused() {
        let error = |city: &City, change: &dyn Fn(&mut serde_json::Value)| {
            let mut save = serde_json::to_value(city.saved()).unwrap();
            change(&mut save);
            City::load(save.to_string().as_bytes()).err()
        };
        let refused = Some(CityError::Damaged("finances"));
        let city = taxed();
        assert_eq!(error(&city, &|_| ()), None);
        for (field, value) in [("tick", 850.0), ("tick", 950.0), ("satisfaction", 1.5)] {
            let change = |it: &mut serde_json::Value| it["opponent"][field] = value.into();
            let whole = |it: &mut serde_json::Value| it["opponent"][field] = (value as u64).into();
            let is_tick = field == "tick";
            let change: &dyn Fn(&mut serde_json::Value) = if is_tick { &whole } else { &change };
            assert_eq!(error(&city, change), refused, "{field} {value}");
        }
        let leads = |it: &mut serde_json::Value| it["councilLeader"] = it["opponent"].clone();
        assert_eq!(error(&city, &leads), refused, "nobody won");
        let city = beaten();
        assert_eq!(error(&city, &|_| ()), None);
        let early = |it: &mut serde_json::Value| it["councilLeader"]["tick"] = 1_100.into();
        assert_eq!(error(&city, &early), refused);
        // As before there were opponents.
        let nobody = |it: &mut serde_json::Value| {
            it.as_object_mut().unwrap().remove("councilLeader");
        };
        assert_eq!(error(&city, &nobody), None);
    }

    #[test]
    fn nobody_stands_in_a_place_that_does_not_vote() {
        let mut opinion = living_until(5).public_opinion().city.unwrap();
        let stands = |opinion: &_| -> Option<Opponent> {
            let mut elections = Elections::default();
            elections.review_opponents(SEASON, opinion);
            elections.opponent()
        };
        assert!(stands(&opinion).is_some());
        opinion.adults = 99.0;
        assert_eq!(stands(&opinion), None);
    }
}
