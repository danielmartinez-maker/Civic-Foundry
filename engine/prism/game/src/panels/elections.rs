//! How residents voted, and how they would vote today.

use prism_city::city::City;
use prism_city::elections::{Election, FEWEST_ADULTS, is_won, next_after};
use prism_city::opinion::Opinion;
use prism_city::taxes::{HIGHEST_RATE, TaxRefusal};

use super::escape;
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
        ("", " Voters allowed new bonds.")
    } else {
        ("no new bonds, and ", "")
    };
    Some(format!(
        "The mayor lost the last election. For {left}, the council allows {bonds}taxes of at most {} for homes, {} for shops and {} for industry.{allowed}",
        rate(limit.residential),
        rate(limit.commercial),
        rate(limit.industrial)
    ))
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

/// `opinion` is that of the whole city now.
pub fn html(city: &City, opinion: &Opinion) -> String {
    let next = months(next_after(city.tick) - city.tick);
    let next = if opinion.adults < FEWEST_ADULTS {
        let fewest = plain(FEWEST_ADULTS);
        format!("A city with fewer than {fewest} adults does not vote. Next election: in {next}.")
    } else {
        format!("Adults vote for or against you. Next election: in {next}.")
    };
    let votes = opinion.votes_for + opinion.votes_against;
    let turnout = share(votes, opinion.adults);
    let poll = Row::new(
        format!("If they voted today: {turnout} turnout"),
        share(opinion.votes_for, votes) + " for you",
    );
    let results = city.elections().results().iter().rev().take(SHOWN);
    let rows: Vec<_> = std::iter::once(poll).chain(results.map(result)).collect();
    let council = council(city).map(|text| format!(r#"<p role="status">{}</p>"#, escape(&text)));
    format!(
        r#"<h4>Elections</h4><p class="legend">{}</p>{}{}"#,
        escape(&next),
        council.unwrap_or_default(),
        rows_html(&rows)
    )
}

fn result(election: &Election) -> Row {
    let votes = (election.votes_for + election.votes_against) as f64;
    let outcome = if is_won(election) { "won" } else { "lost" };
    let turnout = share(votes, election.eligible as f64);
    let tick = grouped(election.tick as f64, 0, 0);
    Row::new(
        format!("Tick {tick}: {outcome}, {turnout} turnout"),
        share(election.votes_for as f64, votes) + " for you",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alerts::alerts;
    use prism_domain::compat::city_save::ByZone;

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
        while city.tick < 1_200 {
            city.step().unwrap();
        }
        let html = page(&city);
        assert!(html.contains("Tick 1,200: lost"), "{html}");
        assert!(html.contains("For 24 months"), "{html}");
        let refusal = city.set_taxes(rates(0.25)).unwrap_err();
        assert!(why_not_taxed(&city, refusal).contains("at most 20% for homes"));
        assert!(alerts(&city).iter().any(|it| it.name == "election-lost"));
    }
}
