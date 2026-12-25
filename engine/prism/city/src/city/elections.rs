//! Elections in a city.

use super::City;
use crate::elections::{
    CAMPAIGN, Campaign, CampaignRefusal, Elections, FEWEST_ADULTS, TICKS_PER_TERM, campaign_price,
    is_season,
};
use crate::opinion::Concern;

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
        self.petitions.forget();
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
        self.elections.tax_limit(self.tick).is_some()
    }
}
