//! Elections in a city.

use super::City;
use crate::elections::{
    CAMPAIGN, Campaign, CampaignRefusal, Elections, FEWEST_ADULTS, TICKS_PER_TERM, campaign_price,
    is_season, next_after,
};
use crate::opinion::Concern;
use crate::referendums::{
    Question, REFERENDUM, Referendum, ReferendumRefusal, day_of, is_question, price, raised,
};

impl City {
    pub fn elections(&self) -> &Elections {
        &self.elections
    }

    /// Lets residents vote if this is the day.
    pub(super) fn hold_election(&mut self, tick: u64) {
        if !tick.is_multiple_of(TICKS_PER_TERM) {
            return;
        }
        if let Some(opinion) = self.public_opinion().city {
            self.elections.hold(tick, &opinion, self.taxes.rates());
        }
        self.elections.end_campaign();
        self.elections.referendums_mut().forget();
        self.petitions.forget();
        self.protests.forget();
    }

    /// What a campaign about something would cost now, or why there can be none.
    pub fn campaign_price(&self, topic: Concern) -> Result<f64, CampaignRefusal> {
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
    pub fn start_campaign(&mut self, topic: Concern) -> Result<f64, CampaignRefusal> {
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
    pub fn call_referendum(&mut self, question: Question) -> Result<f64, ReferendumRefusal> {
        let price = self.referendum_price(question)?;
        let paid = self.treasury.try_debit(price, REFERENDUM.to_owned());
        paid.map_err(|_| ReferendumRefusal::InsufficientFunds)?;
        self.elections.referendums_mut().call(self.tick, question);
        Ok(price)
    }
}
