//! What the mayor can ask voters after a lost election, and what they answered.

use prism_city::city::City;
use prism_city::elections::next_after;
use prism_city::referendums::{
    Question, REBUFF, Referendum, ReferendumRefusal, TalkRefusal, day_of, has_passed, price,
};

use super::elections::{months, share};
use crate::numbers::{dollars, grouped};

/// How long the news tells of a result.
const NEWS_TICKS: u64 = 50;

/// By the value of a choice on the page.
pub fn question_of(id: &str) -> Option<Question> {
    match id {
        "bonds" => Some(Question::Bonds),
        "taxes-2" => Some(Question::Taxes { points: 2 }),
        "taxes-5" => Some(Question::Taxes { points: 5 }),
        "taxes-10" => Some(Question::Taxes { points: 10 }),
        _ => None,
    }
}

fn name(question: Question) -> String {
    match question {
        Question::Bonds => "new bonds".to_owned(),
        Question::Taxes { points } => format!("taxes up to {points} points higher"),
    }
}

/// What a vote on something would cost and bring, or why there can be none.
pub fn offer(city: &City, question: Question) -> Result<String, String> {
    let price = city
        .referendum_price(question)
        .map_err(|why| why_not(city, question, why))?;
    let opinion = city.opinion_on(question).city;
    let (yes, no) = opinion.map_or((0.0, 0.0), |it| (it.votes_for, it.votes_against));
    Ok(format!(
        "This costs {}. The vote is in {}. If they voted today: {} yes.",
        dollars(price, 0),
        months(day_of(city.tick) - city.tick),
        share(yes, yes + no)
    ))
}

pub fn why_not(city: &City, question: Question, refusal: ReferendumRefusal) -> String {
    let referendums = city.elections().referendums();
    match refusal {
        ReferendumRefusal::NotNeeded => {
            if question == Question::Bonds
                && city
                    .elections()
                    .council_bond_result(city.tick)
                    .is_some_and(|(_, tally)| tally.passed())
            {
                "The council already permitted new bonds this term.".to_owned()
            } else {
                "The council forbids nothing now, so there is nothing to ask.".to_owned()
            }
        }
        ReferendumRefusal::Points => "Taxes can be no higher than they already may be.".to_owned(),
        ReferendumRefusal::NoVote => "A city this small does not vote.".to_owned(),
        ReferendumRefusal::Underway => referendums.coming().map_or_else(String::new, |it| {
            let left = day_of(it.tick).saturating_sub(city.tick);
            format!(
                "Residents vote on {} in {}.",
                name(it.question),
                months(left)
            )
        }),
        ReferendumRefusal::Answered => {
            let answer = referendums.about(question).and_then(|it| answer(&it));
            let next = months(next_after(city.tick) - city.tick);
            format!(
                "{} You can ask again after the election in {next}.",
                answer.unwrap_or_default()
            )
        }
        ReferendumRefusal::TooLate => {
            "The next election is too close. It comes before a vote could.".to_owned()
        }
        ReferendumRefusal::InsufficientFunds => {
            let adults = city.public_opinion().city.map_or(0.0, |it| it.adults);
            let price = dollars(price(adults), 0);
            format!("A referendum costs {price}. The city does not have that much.")
        }
    }
}

/// What a campaign for a yes would cost and bring, or how it goes.
pub fn campaign(city: &City) -> Result<String, String> {
    let coming = city.elections().referendums().coming();
    let now = |has_campaign| {
        let opinion = coming.and_then(|it| city.opinion_spoken(it.question, has_campaign).city);
        opinion.map_or_else(String::new, |it| {
            share(it.votes_for, it.votes_for + it.votes_against)
        })
    };
    let price = city.talk_price().map_err(|why| match why {
        TalkRefusal::NoVote => {
            "Before a vote, the mayor can speak for a yes. That wins votes, but costs trust if residents say no.".to_owned()
        }
        TalkRefusal::Underway => format!(
            "The mayor speaks for a yes. If they voted today: {} yes, and {} without that.",
            now(true),
            now(false)
        ),
        TalkRefusal::InsufficientFunds => {
            "The city does not have enough money to speak for a yes.".to_owned()
        }
    })?;
    Ok(format!(
        "To speak for a yes costs {}. If they voted today: {} yes, not {}. If they say no anyway, the mayor loses {} of the voters until the next election.",
        dollars(price, 0),
        now(true),
        now(false),
        share(REBUFF, 1.0)
    ))
}

/// How residents voted. `None` if they have not yet.
fn answer(referendum: &Referendum) -> Option<String> {
    let vote = referendum.result?;
    let word = if has_passed(&vote) { "yes" } else { "no" };
    let votes = (vote.yes + vote.no) as f64;
    Some(format!(
        "Residents said {word} to {}: {} yes, {} turnout.",
        name(referendum.question),
        share(vote.yes as f64, votes),
        share(votes, vote.eligible as f64)
    ))
}

/// All answers since the last election.
pub fn answers(city: &City) -> String {
    let list = city.elections().referendums().list().iter();
    list.filter_map(answer).collect::<Vec<_>>().join(" ")
}

/// The result of a vote in the last month.
pub fn news(city: &City) -> Option<String> {
    let last = city.elections().referendums().list().last()?;
    let is_new = city.tick < day_of(last.tick) + NEWS_TICKS;
    answer(last).filter(|_| is_new)
}

/// What the player reads after calling one.
pub fn called(city: &City, question: Question, price: f64) -> String {
    format!(
        "Residents will vote on {} at tick {}. It cost {}.",
        name(question),
        grouped(day_of(city.tick) as f64, 0, 0),
        dollars(price, 0)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alerts::alerts;
    use crate::panels::budget::cash_statement;
    use crate::panels::elections::council;
    use prism_domain::compat::city_save::ByZone;

    /// After an election that the mayor lost.
    fn defeated() -> City {
        let mut city = City::living().ok().unwrap();
        let rate = 0.2;
        let rates = ByZone {
            residential: rate,
            commercial: rate,
            industrial: rate,
        };
        city.set_taxes(rates).unwrap();
        run(&mut city, 1_200);
        assert!(city.is_watched());
        // Nobody leads the council who could be content before the next election.
        let mut save = serde_json::to_value(city.saved()).unwrap();
        save.as_object_mut().unwrap().remove("councilLeader");
        City::load(save.to_string().as_bytes()).ok().unwrap()
    }

    fn run(city: &mut City, tick: u64) {
        while city.tick < tick {
            city.step().unwrap();
        }
    }

    /// Goes on until the vote, as if it had ended like this.
    fn voted(mut city: City, yes: u64, no: u64) -> City {
        run(&mut city, 1_350);
        let mut save = serde_json::to_value(city.saved()).unwrap();
        let result = &mut save["referendums"][0]["result"];
        (result["yes"], result["no"]) = (yes.into(), no.into());
        City::load(save.to_string().as_bytes()).ok().unwrap()
    }

    #[test]
    fn players_read_what_a_vote_brings_and_how_it_ended() {
        let two = question_of("taxes-2").unwrap();
        assert_eq!(question_of("taxes-3"), None);
        let fine = City::living().ok().unwrap();
        let text = offer(&fine, two).unwrap_err();
        assert!(text.contains("forbids nothing"), "{text}");

        let mut city = defeated();
        let text = offer(&city, two).unwrap();
        assert!(text.starts_with("This costs $"), "{text}");
        assert!(text.contains("The vote is in 3 months."), "{text}");
        let unclassified = |city: &City| {
            let statement = cash_statement(city);
            let (_, row) = statement.split_once("Unclassified").unwrap();
            row.to_owned()
        };
        let before = unclassified(&city);
        city.call_referendum(two).unwrap();
        assert_eq!(unclassified(&city), before);
        let text = offer(&city, two).unwrap_err();
        assert_eq!(
            text,
            "Residents vote on taxes up to 2 points higher in 3 months."
        );
        assert_eq!((answers(&city), news(&city)), (String::new(), None));
        let text = campaign(&city).unwrap();
        assert!(text.contains("loses 3% of the voters"), "{text}");
        let mut spoken = city.clone();
        spoken.speak_for_a_yes().unwrap();
        let text = campaign(&spoken).unwrap_err();
        assert!(text.starts_with("The mayor speaks for a yes."), "{text}");
        assert!(campaign(&fine).unwrap_err().starts_with("Before a vote"));

        let mut city = voted(city, 30, 20);
        let told = |city: &City| {
            let all = alerts(city);
            let it = all.iter().find(|it| it.name == "referendum");
            it.map(|it| it.text.clone())
        };
        let answer = answers(&city);
        assert!(
            answer.starts_with("Residents said yes to taxes up to 2 points higher: 60% yes"),
            "{answer}"
        );
        assert_eq!(told(&city), Some(answer.clone()));
        assert!(offer(&city, two).unwrap_err().starts_with(&answer));
        let council = council(&city).unwrap();
        assert!(council.contains("no new bonds"), "{council}");
        assert!(council.contains("at most 22% for homes"), "{council}");
        run(&mut city, 1_400);
        assert_eq!(told(&city), None);
        assert_eq!(answers(&city), answer);
    }

    #[test]
    fn the_council_no_longer_speaks_of_bonds_that_voters_allowed() {
        let mut city = defeated();
        city.call_referendum(Question::Bonds).unwrap();
        let city = voted(city, 30, 20);
        let council = council(&city).unwrap();
        assert!(council.contains("Voters allowed new bonds."), "{council}");
        assert!(!council.contains("no new bonds"), "{council}");
    }
}
