//! What a campaign before an election would cost and change.

use prism_city::city::City;
use prism_city::elections::{CAMPAIGN_TICKS, CampaignRefusal, campaign_price, next_after};
use prism_city::opinion::{CONCERNS, Concern, Opinion};

use super::elections::{months, share};
use super::opinion;
use crate::numbers::dollars;

/// The choices on the page, in the order of `CONCERNS`.
const IDS: [&str; 10] = [
    "work", "homes", "safety", "health", "schools", "waste", "supply", "travel", "parks", "taxes",
];

pub fn topic_of(id: &str) -> Option<Concern> {
    let at = IDS.iter().position(|it| *it == id)?;
    CONCERNS.get(at).copied()
}

/// How many of those who vote are for the mayor.
fn support(opinion: Option<Opinion>) -> String {
    let votes = opinion.map_or((0.0, 0.0), |it| (it.votes_for, it.votes_against));
    share(votes.0, votes.0 + votes.1)
}

/// What a campaign about something would do, or why there can be none.
pub fn offer(city: &City, topic: Concern) -> Result<String, String> {
    let price = city
        .campaign_price(topic)
        .map_err(|why| why_not(city, why))?;
    let with = support(city.opinion_during(Some(topic)).city);
    let without = support(city.public_opinion().city);
    Ok(format!(
        "This costs {}. If they voted today: {with} for you with this campaign, {without} without.",
        dollars(price, 0)
    ))
}

pub fn why_not(city: &City, refusal: CampaignRefusal) -> String {
    let left = next_after(city.tick) - city.tick;
    match refusal {
        CampaignRefusal::TermLimited => {
            "Term limit: the outgoing mayor cannot campaign in the open election.".to_owned()
        }
        CampaignRefusal::NoVote => "A city this small does not vote.".to_owned(),
        CampaignRefusal::TooEarly => format!(
            "Campaigns start {} before an election. That is in {}.",
            months(CAMPAIGN_TICKS),
            months(left.saturating_sub(CAMPAIGN_TICKS))
        ),
        CampaignRefusal::Underway => {
            let about = city
                .elections()
                .campaign()
                .map(|it| opinion::name(it.topic));
            format!(
                "You campaign about {} until the election in {}.",
                about.unwrap_or("something"),
                months(left)
            )
        }
        CampaignRefusal::NotKnown => "Nobody can judge the city by this yet.".to_owned(),
        CampaignRefusal::InsufficientFunds => {
            let adults = city.public_opinion().city.map_or(0.0, |it| it.adults);
            format!(
                "A campaign costs {}. The city does not have that much.",
                dollars(campaign_price(adults), 0)
            )
        }
    }
}

/// What the player reads after starting one.
pub fn begun(topic: Concern, price: f64) -> String {
    format!(
        "Your campaign about {} has begun. It cost {}.",
        opinion::name(topic),
        dollars(price, 0)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::panels::budget::cash_statement;

    #[test]
    fn players_read_what_a_campaign_does() {
        let mut city = City::living().ok().unwrap();
        let taxes = topic_of("taxes").unwrap();
        assert_eq!(taxes, Concern::Taxes);
        assert_eq!(topic_of("weather"), None);
        let early = offer(&city, taxes).unwrap_err();
        assert!(
            early.contains("start 6 months before") && early.contains("in 16 months."),
            "{early}"
        );
        while city.tick < 900 {
            city.step().unwrap();
        }
        let text = offer(&city, taxes).unwrap();
        assert!(
            text.starts_with("This costs $") && text.contains("with this campaign"),
            "{text}"
        );
        let unclassified = |city: &City| {
            let statement = cash_statement(city);
            let (_, row) = statement.split_once("Unclassified").unwrap();
            row.to_owned()
        };
        let before = unclassified(&city);
        city.start_campaign(taxes).unwrap();
        assert_eq!(unclassified(&city), before);
        let running = offer(&city, taxes).unwrap_err();
        assert_eq!(
            running,
            "You campaign about taxes and charges until the election in 6 months."
        );
    }
}
