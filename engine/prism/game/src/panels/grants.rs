//! What the region offers the city, and how the city gets on with it.

use prism_city::city::City;
use prism_city::grants::{
    ApplicationRefusal, Ask, BargainRefusal, Grant, LEAST_RESIDENTS, Project, Stage,
    TICKS_PER_OFFER,
};

use super::elections::months;
use super::rows::{money, percent};

/// What the city has to reach.
fn aim(project: Project, share: f64) -> String {
    let share = percent(share);
    match project {
        Project::Work => format!("{share} of the workforce with work"),
        Project::Services => format!("a service quality of {share}"),
        Project::Health => format!("healthcare that reaches homes at {share}"),
        Project::Parks => format!("parks nearby for {share} of residents"),
    }
}

fn name(project: Project) -> &'static str {
    match project {
        Project::Work => "work",
        Project::Services => "services",
        Project::Health => "healthcare",
        Project::Parks => "parks",
    }
}

fn now(city: &City, grant: &Grant) -> String {
    // Never more than there is, or it would look like enough when it is not.
    let share = (city.grant_standing(grant.project) * 100.0 + 1e-6).floor() / 100.0;
    percent(share)
}

/// What the panel says.
pub fn status(city: &City) -> String {
    let left = |until: u64| months(until.saturating_sub(city.tick));
    match city.grants().stage() {
        Stage::Offered(grant) => format!(
            "The region offers {} for {}. The city has {} for it, and is at {} now. Half of the money comes when you accept, the rest when it is done. If it is not done in time, the city pays the first half back. The offer stands for {}.",
            money(grant.amount),
            aim(grant.project, grant.target),
            months(grant.ticks()),
            now(city, grant),
            left(grant.until)
        ),
        Stage::Accepted(grant) => format!(
            "The city got {} for {} and is at {} now. {} more comes when it is done, within {}. Otherwise the city pays the first half back.",
            money(grant.half()),
            aim(grant.project, grant.target),
            now(city, grant),
            money(grant.half()),
            left(grant.until)
        ),
        Stage::Owing(owed) => format!(
            "The city still owes the region {} from a grant. It pays each month as much as it can, and gets no new offers until then.",
            money(*owed)
        ),
        Stage::None if city.population() < LEAST_RESIDENTS => {
            format!("The region offers grants to cities with {LEAST_RESIDENTS} residents or more.")
        }
        Stage::None => {
            let next = city.tick.next_multiple_of(TICKS_PER_OFFER);
            let next = if next == city.tick {
                next + TICKS_PER_OFFER
            } else {
                next
            };
            format!(
                "The region offers nothing now. It looks again in {} at what the city lacks.",
                left(next)
            )
        }
    }
}

pub fn application_refusal(refusal: ApplicationRefusal) -> &'static str {
    match refusal {
        ApplicationRefusal::ExistingBusiness => "An offer, project or repayment is already open.",
        ApplicationRefusal::TooSmall => "A city needs at least 100 residents to apply.",
        ApplicationRefusal::RecentlySettled => {
            "Wait six months after the last grant ended to apply again."
        }
        ApplicationRefusal::NoShortfall => {
            "This project is less than five percentage points below the regional standard."
        }
        ApplicationRefusal::NoFutureDeadline => "There is no later review date available.",
    }
}

/// What the mayor can ask for, or why not. Empty if there is no offer.
pub fn bargain(city: &City) -> String {
    let Stage::Offered(offer) = city.grants().stage() else {
        return String::new();
    };
    if offer.asked.is_some() {
        return "The region has changed this offer once, and does not do it again.".to_owned();
    }
    let money_text = match city.grant_after(Ask::Money) {
        Ok(it) => format!(
            "If you ask for more money, it pays {} for {}.",
            money(it.amount),
            aim(it.project, it.target)
        ),
        Err(refusal) => why_not(refusal).to_owned(),
    };
    let time_text = match city.grant_after(Ask::Time) {
        Ok(it) => format!(
            "If you ask for more time, the city has {}, and gets {}.",
            months(it.ticks()),
            money(it.amount)
        ),
        Err(refusal) => why_not(refusal).to_owned(),
    };
    format!("The region changes an offer once. {money_text} {time_text}")
}

pub fn why_not(refusal: BargainRefusal) -> &'static str {
    match refusal {
        BargainRefusal::NoOffer => "The region offers nothing now.",
        BargainRefusal::Again => "The region changes an offer only once.",
        BargainRefusal::Failed => {
            "It gives no more money, because the city did not do what the last grant was for."
        }
    }
}

/// Whether the mayor can ask for this.
pub fn can_ask(city: &City, ask: Ask) -> bool {
    city.grants().can_ask(ask).is_ok()
}

/// What the player reads after the region changed its offer.
pub fn changed(grant: &Grant) -> String {
    format!(
        "The region now offers {} for {}, within {}.",
        money(grant.amount),
        aim(grant.project, grant.target),
        months(grant.ticks())
    )
}

pub fn is_offered(city: &City) -> bool {
    matches!(city.grants().stage(), Stage::Offered(_))
}

/// What the player reads after accepting one.
pub fn accepted(grant: &Grant) -> String {
    format!(
        "The city got {} for {}.",
        money(grant.half()),
        name(grant.project)
    )
}

/// News of an offer, while it stands.
pub fn news(city: &City) -> Option<String> {
    let Stage::Offered(grant) = city.grants().stage() else {
        return None;
    };
    Some(format!(
        "The region offers {} for {}. Accept it in the City panel within {}.",
        money(grant.amount),
        name(grant.project),
        months(grant.until.saturating_sub(city.tick))
    ))
}

/// What to tell players about a grant that ended after a tick, and whether it is good.
pub fn ended_after(city: &City, tick: u64) -> Option<(String, bool)> {
    let last = city.grants().last().filter(|it| it.tick > tick)?;
    let name = name(last.project);
    let text = if last.is_done {
        format!(
            "The city did what the region paid for: {name}. The second half of the grant is here."
        )
    } else {
        format!("The grant for {name} ran out. The city has to pay the first half back.")
    };
    Some((text, last.is_done))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alerts::alerts;
    use crate::panels::budget::cash_statement;

    fn at(tick: u64) -> City {
        let mut city = City::living().ok().unwrap();
        while city.tick < tick {
            city.step().unwrap();
        }
        city
    }

    fn unclassified(city: &City) -> String {
        let statement = cash_statement(city);
        let (_, row) = statement.split_once("Unclassified").unwrap();
        row.split("</dd>").next().unwrap().to_owned()
    }

    #[test]
    fn players_read_what_the_region_offers_and_wants() {
        let mut city = at(110);
        assert!(
            status(&city).contains("looks again in 4 months"),
            "{}",
            status(&city)
        );
        assert!(!is_offered(&city) && news(&city).is_none());
        while city.tick < 300 {
            city.step().unwrap();
        }
        assert!(is_offered(&city));
        let text = status(&city);
        for part in [
            "The region offers $17,000 for parks nearby for 20% of residents.",
            "at 0% now",
            "has 12 months",
            "stands for 2 months",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert!(alerts(&city).iter().any(|it| it.name == "grant-offer"));
        let before = unclassified(&city);
        let grant = city.accept_grant().unwrap();
        assert_eq!(accepted(&grant), "The city got $8,500 for parks.");
        assert_eq!(unclassified(&city), before);
        assert!(
            status(&city).contains("$8,500 more comes"),
            "{}",
            status(&city)
        );
        assert!(!alerts(&city).iter().any(|it| it.name == "grant-offer"));
    }

    #[test]
    fn players_hear_how_a_grant_ended() {
        let mut city = at(300);
        city.accept_grant().unwrap();
        while city.tick < 900 {
            assert_eq!(ended_after(&city, 300), None);
            city.step().unwrap();
        }
        let (text, is_good) = ended_after(&city, 850).unwrap();
        assert!(
            text.contains("pay the first half back") && !is_good,
            "{text}"
        );
        assert_eq!(ended_after(&city, 900), None, "old news");
        assert!(
            unclassified(&city).contains("Out $0"),
            "{}",
            unclassified(&city)
        );
    }

    #[test]
    fn players_read_both_offers_before_they_ask() {
        let mut city = City::living().ok().unwrap();
        assert_eq!(bargain(&city), "");
        while !is_offered(&city) {
            city.step().ok().unwrap();
            assert!(city.tick < 2_000, "no offer");
        }
        let text = bargain(&city);
        assert!(
            text.contains("If you ask for more money, it pays $"),
            "{text}"
        );
        assert!(
            text.contains("If you ask for more time, the city has "),
            "{text}"
        );
        let expected = city.grant_after(Ask::Time).unwrap();
        let mut asked = city.clone();
        assert_eq!(asked.bargain(Ask::Time), Ok(expected));
        assert!(changed(&expected).starts_with("The region now offers $"));
        assert!(bargain(&asked).contains("does not do it again"));
        assert!(!can_ask(&asked, Ask::Money) && can_ask(&city, Ask::Money));
        let before = city.treasury.balance();
        city.bargain(Ask::Money).unwrap();
        let grant = city.accept_grant().unwrap();
        assert_eq!(city.treasury.balance() - before, grant.half());
        assert_eq!(bargain(&city), "");
    }
}
