//! How residents voted, and how they would vote today.

use prism_city::city::City;
use prism_city::elections::{Election, FEWEST_ADULTS, is_won, next_after};
use prism_city::opinion::Opinion;
use prism_city::opponents::{answer, relief};
use prism_city::taxes::{HIGHEST_RATE, TaxRefusal};

use super::escape;
use super::protests::{demand, help};
use super::rows::{Row, percent, rows_html};
use crate::numbers::{grouped, plain};

const TICKS_PER_MONTH: u64 = 50;
/// The results that the panel shows.
const SHOWN: usize = 5;

pub(super) fn share(part: f64, all: f64) -> String {
    percent(if all > 0.0 { part / all } else { 0.0 })
}

pub(crate) fn months(ticks: u64) -> String {
    match ticks.div_ceil(TICKS_PER_MONTH) {
        1 => "1 month".to_owned(),
        months => format!("{months} months"),
    }
}

/// What the council does after a defeat. `None` if it does not interfere.
pub fn council(city: &City) -> Option<String> {
    let limit = city.elections().tax_limit(city.tick)?;
    let rate = |rate: f64| plain((rate * 1e4).round() / 100.0) + "%";
    let left = months(next_after(city.tick) - city.tick);
    let (bonds, allowed) = if city.elections().allow_bonds(city.tick) {
        let allowed = if city
            .elections()
            .council_bond_result(city.tick)
            .is_some_and(|(_, tally)| tally.passed())
        {
            " The council passed a motion allowing new bonds."
        } else {
            " Voters allowed new bonds."
        };
        ("", allowed)
    } else {
        ("no new bonds, and ", "")
    };
    let outcome = if city
        .elections()
        .results()
        .last()
        .is_some_and(|it| it.open_seat)
    {
        "The challenger won the open election."
    } else {
        "The mayor lost the last election."
    };
    Some(format!(
        "{outcome} For {left}, the council allows {bonds}taxes of at most {} for homes, {} for shops and {} for industry.{allowed}",
        rate(limit.residential),
        rate(limit.commercial),
        rate(limit.industrial)
    ))
}

/// Satisfaction, as panels show it. Goals round up, so that reaching one is enough.
fn of_100(satisfaction: f64) -> String {
    plain((satisfaction * 100.0).floor())
}

fn goal(satisfaction: f64) -> String {
    plain((satisfaction * 100.0 - 1e-9).ceil())
}

/// Who stands against the mayor, and what helps. `None` if nobody does.
pub fn opponent(city: &City, opinion: &Opinion) -> Option<String> {
    let it = city.elections().opponent()?;
    let name = city.opponent_name()?;
    let topic = super::opinion::name(it.topic);
    if city.elections().open_seat_due() {
        return Some(format!(
            "{name} is the challenger in the open race. The campaign issue is {topic}."
        ));
    }
    if it.is_answered {
        return Some(format!(
            "{name} stands against you, but nobody listens: the city got better at {topic}."
        ));
    }
    Some(format!(
        "{name} stands against you and calls for {}. Voters care more about that now. Satisfaction with {topic} is {} of 100. From {} on, nobody listens to {name}. {}",
        demand(it.topic),
        of_100(opinion.of(it.topic).satisfaction),
        goal(answer(&it)),
        help(it.topic)
    ))
}

/// What the player reads when somebody begins to stand against the mayor.
pub fn news(city: &City) -> Option<String> {
    let it = city.elections().opponent().filter(|it| !it.is_answered)?;
    if city.elections().open_seat_due() {
        return Some(format!(
            "{} seeks the open seat on the issue of {}.",
            city.opponent_name()?,
            super::opinion::name(it.topic)
        ));
    }
    Some(format!(
        "{} stands against you in the next election and calls for {}. The City panel says what helps.",
        city.opponent_name()?,
        demand(it.topic)
    ))
}

/// Who leads the council after a defeat, and when it stops to watch the money.
fn leader(city: &City, opinion: &Opinion) -> Option<String> {
    let it = city.elections().leader(city.tick)?;
    let name = city.council_leader_name()?;
    let topic = super::opinion::name(it.topic);
    Some(if it.is_answered {
        format!(
            "{name} leads the council. The city got much better at {topic}, so the council does not watch the money any more."
        )
    } else {
        format!(
            "{name} leads the council and calls for {}. Satisfaction with {topic} is {} of 100. From {} on, the council stops to watch the money. {}",
            demand(it.topic),
            of_100(opinion.of(it.topic).satisfaction),
            goal(relief(&it)),
            help(it.topic)
        )
    })
}

/// Why the city cannot have some tax rates.
pub fn why_not_taxed(city: &City, refusal: TaxRefusal) -> String {
    if let (TaxRefusal::Region, Some(floor)) = (refusal, city.region_tax_floor()) {
        return format!(
            "The city owes the region money. Until it has paid that back, taxes are at least {} for homes, {} for shops and {} for industry.",
            percent(floor.residential),
            percent(floor.commercial),
            percent(floor.industrial)
        );
    }
    let council = council(city).filter(|_| refusal == TaxRefusal::Council);
    council.unwrap_or_else(|| format!("Enter a rate from 0% to {}.", percent(HIGHEST_RATE)))
}

/// Plain-language status for the charter control; the election system owns the rule.
pub fn charter(city: &City) -> &'static str {
    if city.elections().open_seat_due() {
        "Second and final term. At the next vote a continuity candidate and a challenger contest the open seat. The outgoing mayor cannot campaign or make new election promises."
    } else if city.elections().charter_adopted().is_some() {
        "First term. The incumbent may stand for one more consecutive term."
    } else {
        "No term limit. Adopting the permanent charter counts the current term as the first. It does not change past elections."
    }
}

/// `opinion` is that of the whole city now.
pub fn html(city: &City, opinion: &Opinion) -> String {
    let next = months(next_after(city.tick) - city.tick);
    let open = city.elections().open_seat_due();
    let next = if opinion.adults < FEWEST_ADULTS {
        let fewest = plain(FEWEST_ADULTS);
        format!("A city with fewer than {fewest} adults does not vote. Next election: in {next}.")
    } else if open {
        format!(
            "Open seat: residents vote for continuity or a change of direction. Next election: in {next}."
        )
    } else {
        format!("Adults vote for or against you. Next election: in {next}.")
    };
    let votes = opinion.votes_for + opinion.votes_against;
    let turnout = share(votes, opinion.adults);
    let poll = Row::new(
        format!("If they voted today: {turnout} turnout"),
        share(opinion.votes_for, votes) + if open { " for continuity" } else { " for you" },
    );
    let results = city.elections().results().iter().rev().take(SHOWN);
    let is_opposed = city
        .elections()
        .opponent()
        .is_some_and(|it| !it.is_answered);
    let alone = is_opposed
        .then(|| city.opinion_without_opponent().city)
        .flatten();
    let alone = alone.map(|it| {
        let votes = it.votes_for + it.votes_against;
        Row::new(
            if open {
                "Without a challenger"
            } else {
                "If nobody stood against you"
            },
            share(it.votes_for, votes) + if open { " for continuity" } else { " for you" },
        )
    });
    let rows: Vec<_> = std::iter::once(poll)
        .chain(alone)
        .chain(results.map(result))
        .collect();
    let texts = [
        council(city),
        leader(city, opinion),
        opponent(city, opinion),
    ];
    let texts = texts.into_iter().flatten();
    let texts: String = texts
        .map(|text| format!(r#"<p role="status">{}</p>"#, escape(&text)))
        .collect();
    format!(
        r#"<h4>Elections</h4><p class="legend">{}</p>{}{}"#,
        escape(&next),
        texts,
        rows_html(&rows)
    )
}

fn result(election: &Election) -> Row {
    let votes = (election.votes_for + election.votes_against) as f64;
    let outcome = match (election.open_seat, is_won(election)) {
        (true, true) => "open seat: continuity candidate won",
        (true, false) => "open seat: challenger won",
        (false, true) => "won",
        (false, false) => "lost",
    };
    let turnout = share(votes, election.eligible as f64);
    let tick = grouped(election.tick as f64, 0, 0);
    Row::new(
        format!("Tick {tick}: {outcome}, {turnout} turnout"),
        share(election.votes_for as f64, votes)
            + if election.open_seat {
                " for continuity"
            } else {
                " for you"
            },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alerts::alerts;
    use prism_domain::compat::city_save::ByZone;

    #[test]
    fn charter_distinguishes_open_seats_from_personal_election_results() {
        let mut city = City::living().ok().unwrap();
        assert!(charter(&city).contains("No term limit."));
        city.adopt_term_limits().unwrap();
        assert!(charter(&city).contains("First term."));
        for (votes_for, votes_against, label) in [
            (60, 40, "continuity candidate won"),
            (40, 60, "challenger won"),
        ] {
            let ballot = Election {
                tick: 2400,
                eligible: 200,
                votes_for,
                votes_against,
                open_seat: true,
                tax_limit: None,
            };
            let text = result(&ballot).html();
            assert!(text.contains(label) && text.contains("for continuity"));
            assert!(!text.contains("for you"));
        }
    }

    fn run(city: &mut City, tick: u64) {
        while city.tick < tick {
            city.step().unwrap();
        }
    }

    #[test]
    fn players_read_who_stands_against_them_and_what_helps() {
        let mut city = City::living().ok().unwrap();
        let page = |city: &City| html(city, &city.public_opinion().city.unwrap());
        assert!(!page(&city).contains("against you and calls for"));
        assert_eq!(news(&city), None);
        run(&mut city, 900);
        let name = city.opponent_name().unwrap();
        let text = page(&city);
        assert!(
            text.contains(&format!("{name} stands against you and calls for ")),
            "{text}"
        );
        assert!(text.contains("If nobody stood against you"), "{text}");
        assert!(news(&city).unwrap().starts_with(&name));
        assert!(alerts(&city).iter().any(|it| it.name == "opponent"));

        let mut save = serde_json::to_value(city.saved()).unwrap();
        save["opponent"]["isAnswered"] = true.into();
        let better = City::load(save.to_string().as_bytes()).ok().unwrap();
        let text = page(&better);
        assert!(text.contains("but nobody listens"), "{text}");
        assert!(!text.contains("If nobody stood against you"), "{text}");
        assert_eq!(news(&better), None);
    }

    #[test]
    fn goals_are_reached_at_the_number_that_players_read() {
        assert_eq!(goal(0.3), "30");
        assert_eq!(goal(0.301), "31");
        assert_eq!(of_100(0.309), "30");
    }

    #[test]
    fn players_read_results_and_what_a_defeat_means() {
        let mut city = City::living().ok().unwrap();
        let page = |city: &City| html(city, &city.public_opinion().city.unwrap());
        assert!(page(&city).contains("Next election: in 22 months."));
        assert_eq!(council(&city), None);
        let rates = |rate| ByZone {
            residential: rate,
            commercial: rate,
            industrial: rate,
        };
        city.set_taxes(rates(0.2)).unwrap();
        run(&mut city, 1_200);
        let html = page(&city);
        assert!(html.contains("Tick 1,200: lost"), "{html}");
        assert!(html.contains("For 24 months"), "{html}");
        let name = city.council_leader_name().unwrap();
        assert!(
            html.contains(&format!("{name} leads the council and calls for ")),
            "{html}"
        );
        let refusal = city.set_taxes(rates(0.25)).unwrap_err();
        assert!(why_not_taxed(&city, refusal).contains("at most 20% for homes"));
        assert!(alerts(&city).iter().any(|it| it.name == "election-lost"));
    }
}
