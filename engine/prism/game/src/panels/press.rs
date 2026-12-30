//! What the newspapers write, and what that does to votes.

use prism_city::city::City;
use prism_city::elections::FEWEST_ADULTS;
use prism_city::opinion::{Concern, PublicOpinion};
use prism_city::press::{
    Issue, Lead, PAPERS, PUBLIC, Paper, Report, SALIENCE, SECRET, is_good_news,
};
use prism_domain::press::{Event, Trouble};

use super::elections::{months, share};
use super::rows::{Row, percent, rows_html};
use super::{escape, opinion};
use crate::numbers::{dollars, grouped};

/// How many old issues players see.
const SHOWN: usize = 6;
const TICKS_PER_MONTH: u64 = 50;

fn title(paper: Paper) -> &'static str {
    match paper {
        Paper::Courier => "The Civic Courier",
        Paper::Ledger => "The Foundry Ledger",
    }
}

fn headline(lead: &Lead) -> &'static str {
    let is_good = is_good_news(lead);
    match lead.about {
        Concern::Homes if is_good => "Homes that people can afford",
        Concern::Homes => "Rents eat up our wages",
        Concern::Safety if is_good => "Streets are safe tonight",
        Concern::Safety => "Help comes too late",
        Concern::Health if is_good => "Doctors have time for all",
        Concern::Health => "Too far to a doctor",
        Concern::Schools if is_good => "Our schools shine",
        Concern::Schools => "Children need better schools",
        Concern::Parks if is_good => "A city in bloom",
        Concern::Parks => "Where can children play?",
        Concern::Work if is_good => "Work for nearly everyone",
        Concern::Work => "Too many look for work",
        Concern::Waste if is_good => "The cleanest city around",
        Concern::Waste => "Waste piles up",
        Concern::Supply if is_good => "Lights on, water running",
        Concern::Supply => "Power and water run short",
        Concern::Travel if is_good => "Getting around with ease",
        Concern::Travel => "Stuck on the way to work",
        Concern::Taxes if is_good => "Taxes that people can bear",
        Concern::Taxes => "City hall wants too much",
    }
}

/// Of the event, for the second story.
fn event(issue: &Issue) -> Option<String> {
    let text = match issue.event? {
        Event::OpenSeatContinuity => "A new mayor won the open seat on a continuity mandate.",
        Event::OpenSeatChange => {
            "The challenger won the open seat. The council now watches the money."
        }
        Event::Elected => "The mayor won the election.",
        Event::Defeated => "The mayor lost the election. The council now watches the money.",
        Event::Fraud => "Money is missing in city hall, and somebody took it.",
        Event::Hurt => "A disaster hurt many people, and ambulances had much to do.",
        Event::Earthquake => "The ground shook, and buildings are damaged.",
        Event::Flood => "The water rose and flooded parts of the city.",
        Event::Storm => "A storm threw trees onto streets.",
        Event::HeatWave => "Heat keeps the city awake.",
        Event::Drought => "It hardly rains, and water plants make less.",
        Event::Flu => "The flu is going around.",
        Event::Protest => "Angry residents marched and closed a street.",
        Event::Opponent => "Somebody stands against the mayor in the next election.",
        Event::Reversal => "The mayor changes course again. Is there a plan?",
        Event::Growth => {
            return Some(format!(
                "The city grows fast. It has {} residents now.",
                grouped(issue.residents, 0, 0)
            ));
        }
        Event::Decline => {
            return Some(format!(
                "People leave. The city has {} residents now.",
                grouped(issue.residents, 0, 0)
            ));
        }
    };
    Some(text.to_owned())
}

fn report(report: Report) -> String {
    let what = match report.trouble {
        Trouble::Bills => "the city did not pay all its bills",
        Trouble::Plants => "power stations or water plants are worn out",
        Trouble::Homeless => "people sleep on the street",
        Trouble::Waste => "waste is not collected",
    };
    if report.was_public {
        format!("In the city's own books: {what}.")
    } else {
        format!("What the mayor did not tell us: {what}.")
    }
}

fn front_page(paper: Paper, issue: &Issue) -> String {
    let mut stories = String::new();
    if let Some(lead) = paper.lead(issue) {
        stories += &format!(
            r#"<p class="headline">{}</p><p>Residents are {} satisfied with {}.</p>"#,
            escape(headline(&lead)),
            percent(lead.satisfaction),
            escape(opinion::name(lead.about))
        );
    }
    // The one asks what became of money, and the other what happened to people.
    let second = match paper {
        Paper::Courier => event(issue),
        Paper::Ledger => issue.report.map(report),
    };
    if let Some(second) = second {
        stories += &format!("<p>{}</p>", escape(&second));
    }
    if stories.is_empty() {
        stories = "<p>A quiet month.</p>".to_owned();
    }
    format!(
        r#"<article class="front-page"><h4>{}</h4><p class="dateline">Month {}</p>{stories}</article>"#,
        title(paper),
        issue.tick / TICKS_PER_MONTH
    )
}

fn support(opinion: &PublicOpinion) -> String {
    let votes = opinion
        .city
        .map_or((0.0, 0.0), |it| (it.votes_for, it.votes_against));
    share(votes.0, votes.0 + votes.1)
}

/// The last issue of both papers, and older ones. It changes once a month.
pub fn html(city: &City) -> String {
    let issues = city.press().issues();
    let Some(last) = issues.last() else {
        return format!(
            "<p>There are no newspapers yet. They come with {} adults.</p>",
            grouped(FEWEST_ADULTS, 0, 0)
        );
    };
    let pages: String = PAPERS.iter().map(|&it| front_page(it, last)).collect();
    let older = issues.iter().rev().skip(1).take(SHOWN).map(|issue| {
        let leads = PAPERS.iter().filter_map(|it| it.lead(issue));
        let mut parts: Vec<_> = leads.map(|it| headline(&it).to_owned()).collect();
        parts.extend(event(issue).map(|it| it.trim_end_matches('.').to_owned()));
        parts.extend(
            issue
                .report
                .map(|it| report(it).trim_end_matches('.').to_owned()),
        );
        let text = if parts.is_empty() {
            "A quiet month".to_owned()
        } else {
            parts.join(". ")
        };
        let month = issue.tick / TICKS_PER_MONTH;
        format!(
            "<li><p>Month {month}: {}.</p></li>",
            escape(&text).replace("?.", "?")
        )
    });
    let older: String = older.collect();
    let older = if older.is_empty() {
        older
    } else {
        format!(
            r#"<details><summary>Older issues</summary><ul class="news past">{older}</ul></details>"#
        )
    };
    pages + &older
}

/// What the papers do to votes now. Empty without papers.
pub fn effects(city: &City) -> String {
    if city.press().issues().is_empty() {
        return String::new();
    }
    let scandals = city.press().scandals(city.tick);
    let scandals: String = scandals
        .map(|(it, until)| {
            let cost = if it.was_public { PUBLIC } else { SECRET };
            let text = format!(
                "{} It costs {} of the votes for {}.",
                report(it),
                percent(cost),
                months((until - city.tick).max(1))
            );
            format!("<p>{}</p>", escape(&text))
        })
        .collect();
    let votes = [
        Row::new(
            if city.elections().open_seat_due() {
                "Votes for continuity today"
            } else {
                "Votes for you today"
            },
            support(&city.public_opinion()),
        ),
        Row::new("Without newspapers", support(&city.opinion_without_press())),
    ];
    format!(
        r#"<p class="legend">Voters care {} more about something for each front page on it in the last 3 issues.</p>{scandals}{}"#,
        percent(SALIENCE),
        rows_html(&votes)
    )
}

/// What public books cost, and what they are good for.
pub fn books(city: &City) -> String {
    let price = dollars(city.books_price(), 0);
    let press = city.press();
    if !press.is_public() {
        return format!(
            "Publishing them would cost {price} a month now. If reporters find trouble that you kept to yourself, {} of voters turn against you for 6 months. After 2 months of public books, only {} do.",
            percent(SECRET),
            percent(PUBLIC)
        );
    }
    if press.is_known_to_be_public(city.tick) {
        format!("Everyone can read them, for {price} a month.")
    } else {
        format!(
            "Everyone can read them, for {price} a month. In the first 2 months, voters still think that you keep secrets."
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(months: u64) -> City {
        let mut city = City::living().ok().unwrap();
        for _ in 0..50 * months {
            city.step().unwrap();
        }
        city
    }

    #[test]
    fn both_front_pages_and_older_issues_are_there() {
        let village = City::starter().ok().unwrap();
        assert!(html(&village).contains("They come with 100 adults"));
        let city = after(6);
        let text = html(&city) + &effects(&city);
        for part in [
            "The Civic Courier",
            "The Foundry Ledger",
            r#"class="headline""#,
            "Votes for you today",
            "Without newspapers",
            "Older issues",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert!(!text.contains("?.") && !text.contains(".."), "{text}");
    }

    #[test]
    fn the_ledger_tells_what_reporters_found() {
        let city = after(6);
        let mut save = serde_json::to_value(city.saved()).unwrap();
        let issues = save["press"]["issues"].as_array_mut().unwrap();
        let last = issues.last_mut().unwrap();
        last["report"] = serde_json::json!({ "trouble": "plants" });
        last["event"] = "growth".into();
        let city = City::load(&serde_json::to_vec(&save).unwrap())
            .ok()
            .unwrap();
        let text = html(&city) + &effects(&city);
        let secret = "What the mayor did not tell us: power stations or water plants are worn out.";
        assert!(text.contains(secret), "{text}");
        assert!(
            text.contains("It costs 4% of the votes for 6 months."),
            "{text}"
        );
        assert!(text.contains("The city grows fast."), "{text}");
    }

    #[test]
    fn players_see_what_public_books_cost() {
        let mut city = after(3);
        assert!(books(&city).contains("would cost $1"), "{}", books(&city));
        city.publish_books(true);
        assert!(books(&city).contains("still think"));
        for _ in 0..100 {
            city.step().unwrap();
        }
        assert!(!books(&city).contains("still think"));
    }
}
