//! Marches: why people are on the street, and what each answer would change.

use prism_city::city::City;
use prism_city::opinion::Concern;
use prism_city::protests::{March, Outcome, ProtestRefusal, TALK_TICKS};

use super::budget::plural;
use super::elections::months;
use super::petitions::{hint, support};
use super::rows::{Row, percent, rows_html};
use crate::numbers::grouped;

/// What they call for.
pub(super) fn demand(about: Concern) -> &'static str {
    match about {
        Concern::Work => "work",
        Concern::Homes => "homes that they can pay",
        Concern::Safety => "safer streets",
        Concern::Health => "doctors and clean air",
        Concern::Schools => "schools",
        Concern::Waste => "someone who collects the waste",
        Concern::Supply => "power and water",
        Concern::Travel => "better ways to get around",
        Concern::Parks => "parks",
        Concern::Taxes => "lower taxes and charges",
    }
}

pub(super) fn help(about: Concern) -> &'static str {
    match about {
        Concern::Work => "More shops, offices and factories help.",
        Concern::Homes => "More homes and rent assistance help.",
        _ => hint(about),
    }
}

fn people(march: &March) -> String {
    let people = grouped(march.people as f64, 0, 0);
    let who = if march.people == 1 {
        "resident"
    } else {
        "residents"
    };
    format!("{people} {who} of district {}", march.district + 1)
}

/// What the panel says.
pub fn status(city: &City) -> String {
    let left = |until: u64| months(until.saturating_sub(city.tick));
    let protests = city.protests();
    if let Some(march) = protests.march() {
        let street = if city.march_street().is_some() {
            " and close a street"
        } else {
            ""
        };
        return format!(
            "{} march for {}{street}. If you wait, they go home in {}. {}",
            people(&march),
            demand(march.about),
            left(march.until),
            help(march.about)
        );
    }
    if let Some((district, talks)) = protests.talks().iter().next() {
        let opinion = city.public_opinion();
        let here = opinion.districts.iter().find(|it| it.0 == *district);
        // Never more than there is, or it would look like enough when it is not.
        let now = here.map_or(0.0, |it| (it.1.approval * 100.0 + 1e-6).floor() / 100.0);
        return format!(
            "After talks, district {} expects that things get better. {} have to approve of the city there, and {} do now. You have {} left.",
            district + 1,
            percent((talks.target * 100.0 - 1e-6).ceil() / 100.0),
            percent(now),
            left(talks.until)
        );
    }
    match protests.angriest() {
        Some((district, count)) => format!(
            "Nobody marches now. But in district {} most have been against you for {}. After {} months in a row, people march, at most every {}.",
            district + 1,
            plural(count as usize, "month", "months"),
            city.temper().patience,
            months(prism_city::protests::CALM_TICKS)
        ),
        None => format!(
            "Nobody marches now. People do if fewer than {} in a district approve of the city for {} months, or if you break a promise.",
            percent(city.temper().angry),
            city.temper().patience
        ),
    }
}

/// How residents would vote today after each way in which the march can end. Empty
/// without one.
pub fn votes(city: &City) -> String {
    if city.protests().march().is_none() {
        return String::new();
    }
    let ends = [
        ("If you talk and things get better", Outcome::Kept),
        ("If you talk and they do not", Outcome::Broken),
        ("If you wait", Outcome::Waited),
        ("If the police clear the street", Outcome::Cleared),
    ];
    let row = |(label, outcome)| Row::new(label, support(city.votes_after_march(outcome)));
    format!(
        r#"<p class="legend">Votes for you in the whole city, if it voted today:</p>{}"#,
        rows_html(&ends.map(row))
    )
}

/// What the player reads after talks.
pub fn talked(march: &March) -> String {
    format!(
        "You talked with {}. They go home, and give you {} to make things better.",
        people(march),
        months(TALK_TICKS)
    )
}

/// What the player reads after the police came.
pub fn cleared(march: &March) -> String {
    format!(
        "The police cleared the street. District {} will remember it.",
        march.district + 1
    )
}

pub fn refusal(refusal: ProtestRefusal) -> &'static str {
    match refusal {
        ProtestRefusal::NoMarch => "Nobody marches now.",
        ProtestRefusal::NoPolice => "There is no police station that could clear the street.",
    }
}

/// What players should know while people march.
pub fn news(city: &City) -> Option<String> {
    let march = city.protests().march()?;
    Some(format!(
        "{} march for {}. Talk with them in the City panel, wait or send the police.",
        people(&march),
        demand(march.about)
    ))
}

/// What to tell players about what ended after a tick, and whether it is good. They know
/// whom they sent the police to.
pub fn ended_after(city: &City, tick: u64) -> Option<(String, bool)> {
    let remembered = city.protests().remembered().iter().rev();
    let mut news = remembered.take_while(|it| it.tick > tick);
    let last = news.find(|it| it.outcome != Outcome::Cleared)?;
    let district = last.district + 1;
    let text = match last.outcome {
        Outcome::Kept => {
            format!("Things got better in district {district}, as you said to those who marched.")
        }
        Outcome::Broken => format!(
            "Nothing got better in district {district} after your talks. People there will remember it."
        ),
        Outcome::Waited | Outcome::Cleared => {
            format!(
                "Those who marched in district {district} went home, and nobody talked with them."
            )
        }
    };
    Some((text, last.outcome == Outcome::Kept))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alerts::alerts;
    use prism_domain::compat::city_save::ByZone;

    fn run(city: &mut City, tick: u64) {
        while city.tick < tick {
            city.step().unwrap();
        }
    }

    fn has_news(city: &City) -> bool {
        alerts(city).iter().any(|it| it.name == "protest")
    }

    #[test]
    fn players_read_why_people_march_and_what_helps() {
        let mut city = City::living().ok().unwrap();
        run(&mut city, 200);
        assert!(status(&city).starts_with("Nobody marches now. People do if fewer than 35%"));
        assert!(!has_news(&city) && votes(&city).is_empty());
        // High taxes and a broken promise.
        let rates = ByZone {
            residential: 0.25,
            commercial: 0.25,
            industrial: 0.25,
        };
        city.set_taxes(rates).unwrap();
        city.promise_petition().unwrap();
        while !has_news(&city) {
            assert!(city.tick < 2_400, "nobody marches");
            city.step().unwrap();
        }
        let text = status(&city);
        assert!(text.contains("of district 1 march for "), "{text}");
        assert!(text.contains("and close a street. If you wait, they go home in 2 months."));
        assert!(votes(&city).contains("If the police clear the street"));

        let mut talks = city.clone();
        let march = talks.talk_with_protesters().unwrap();
        assert!(talked(&march).ends_with("give you 8 months to make things better."));
        assert!(
            status(&talks).contains("You have 8 months left."),
            "{}",
            status(&talks)
        );
        assert!(!has_news(&talks));
        let end = city.protests().march().unwrap().until;
        run(&mut city, end);
        let (text, is_good) = ended_after(&city, end - 1).unwrap();
        assert!(text.contains("went home") && !is_good);
        assert_eq!(ended_after(&city, end), None, "old news");
    }
}
