//! What the mayor can promise before an election, and what became of it.

use prism_city::city::City;
use prism_city::elections::{CAMPAIGN_TICKS, next_after};
use prism_city::opinion::Concern;
use prism_city::promises::{BROKEN, HOPE, KEPT, Promise, PromiseRefusal, due, goal, is_judged};

use super::elections::months;
use super::opinion;
use super::rows::{capitalized, percent};

fn votes(share: f64) -> String {
    let count = percent(share);
    format!("{} of 100 votes", count.trim_end_matches('%'))
}

/// What a promise about something would do, or why there can be none.
pub fn offer(city: &City, topic: Concern) -> Result<String, String> {
    let promise = city
        .possible_promise(topic)
        .map_err(|why| why_not(city, why))?;
    Ok(format!(
        "A promise wins {} in this election. Residents are {} satisfied with {} now. By the election after this one, it must be {}: that wins {}, and less costs {}.",
        votes(HOPE),
        percent(promise.satisfaction),
        opinion::name(topic),
        percent(goal(&promise)),
        votes(KEPT),
        votes(BROKEN)
    ))
}

pub fn why_not(city: &City, refusal: PromiseRefusal) -> String {
    let left = next_after(city.tick) - city.tick;
    match refusal {
        PromiseRefusal::TermLimited => {
            "Term limit: the outgoing mayor cannot make a new campaign promise.".to_owned()
        }
        PromiseRefusal::NoVote => "Nobody votes in a city this small.".to_owned(),
        PromiseRefusal::TooEarly => format!(
            "You can also promise to improve a topic, from {} before an election.",
            months(CAMPAIGN_TICKS)
        ),
        PromiseRefusal::Underway => city
            .promise()
            .map_or_else(String::new, |it| course(city, it, left)),
        PromiseRefusal::NotKnown => "Nobody would know yet whether you keep a promise.".to_owned(),
        PromiseRefusal::GoodAlready => {
            "Residents are satisfied with this. There is little to promise.".to_owned()
        }
    }
}

/// How it goes with a promise.
fn course(city: &City, promise: &Promise, left: u64) -> String {
    let now = city.public_opinion().city;
    let now = now.map_or(0.0, |it| it.of(promise.topic).satisfaction);
    let topic = opinion::name(promise.topic);
    let state = if city.tick <= next_after(promise.tick) {
        format!("It wins {} in this election.", votes(HOPE))
    } else if promise.is_kept {
        format!("You keep it, which wins {}.", votes(KEPT))
    } else if is_judged(promise, city.tick) {
        format!("You did not keep it, which costs {}.", votes(BROKEN))
    } else {
        format!(
            "If that is not so in {}, it costs {}.",
            months(left.saturating_sub(CAMPAIGN_TICKS)),
            votes(BROKEN)
        )
    };
    capitalized(&format!(
        "you promised to improve {topic}: residents must be {} satisfied with it by the election in {}, and are {} now. {state}",
        percent(goal(promise)),
        months(due(promise) - city.tick),
        percent(now)
    ))
}

/// What the player reads after giving one.
pub fn given(promise: &Promise) -> String {
    let topic = opinion::name(promise.topic);
    format!("You promised to improve {topic}. Voters will remember it.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_city::opinion::CONCERNS;

    #[test]
    fn players_read_what_a_promise_does() {
        let mut city = City::living().ok().unwrap();
        let early = offer(&city, Concern::Work).unwrap_err();
        assert!(
            early.contains("from 6 months before an election"),
            "{early}"
        );
        while city.tick < 900 {
            city.step().unwrap();
        }
        let topic = CONCERNS.into_iter().find(|&it| offer(&city, it).is_ok());
        let topic = topic.unwrap();
        let text = offer(&city, topic).unwrap();
        assert!(text.starts_with("A promise wins 3 of 100 votes"), "{text}");
        assert!(text.ends_with("wins 4 of 100 votes, and less costs 8 of 100 votes."));
        let promise = city.give_promise(topic).unwrap();
        assert!(given(&promise).contains(opinion::name(topic)));
        let text = offer(&city, topic).unwrap_err();
        assert!(text.starts_with("You promised to improve "), "{text}");
        assert!(text.contains("It wins 3 of 100 votes"), "{text}");
        city.tick = 1_300;
        let text = offer(&city, topic).unwrap_err();
        assert!(text.contains("is not so in 16 months"), "{text}");
        city.tick = 2_200;
        let text = offer(&city, topic).unwrap_err();
        assert!(text.contains("which costs 8 of 100"), "{text}");
    }
}
