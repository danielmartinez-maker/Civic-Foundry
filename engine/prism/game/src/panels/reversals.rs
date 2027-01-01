//! What players read about rules that they turned around, or that a new council took back.

use prism_city::city::City;
use prism_city::elections::is_season;
use prism_city::reversals::{DOUBT, MEMORY, Rule};

use super::elections::months;
use super::rows::{capitalized, percent};

fn name(rule: Rule) -> &'static str {
    match rule {
        Rule::MinimumWage => "the minimum wage",
        Rule::RentLimit => "the limit on rents",
        Rule::RentAssistance => "rent assistance",
        Rule::Sentence => "sentences",
        Rule::Filters => "filters for factories",
        Rule::EmissionTax => "the tax on emissions",
        Rule::ProfitTax => "the tax on profits",
        Rule::Subsidies => "subsidies for firms",
        Rule::Meals => "free school meals",
        Rule::Vaccinations => "vaccinations",
        Rule::Inspections => "inspections",
        Rule::Auditors => "auditors",
        Rule::Books => "public books",
        Rule::Pensions => "pensions of city staff",
    }
}

fn votes(share: f64) -> String {
    let count = percent(share);
    format!("{} of 100 votes", count.trim_end_matches('%'))
}

fn names(rules: impl Iterator<Item = Rule>) -> String {
    rules.map(name).collect::<Vec<_>>().join(", ")
}

/// What voters think of the course of the mayor, and what a new council did or would do.
pub fn status(city: &City) -> String {
    let mut text = course(city);
    let tick = city.tick;
    let repealed = names(city.reversals().repealed_after(tick.saturating_sub(MEMORY)));
    if !repealed.is_empty() {
        text += &format!(
            " The council took back {repealed} after you lost. Bringing that back within a year costs votes, too."
        );
    } else if is_season(tick)
        && !city.elections().open_seat_due()
        && let Some(rule) = city.reversals().at_stake(tick)
    {
        text += &format!(
            " If you lose the election, the new council takes back {}.",
            name(rule)
        );
    }
    text
}

fn course(city: &City) -> String {
    let tick = city.tick;
    let turned: Vec<_> = city
        .reversals()
        .remembered(tick)
        .map(|(rule, until)| format!("{} (forgotten in {})", name(rule), months(until - tick)))
        .collect();
    if turned.is_empty() {
        return format!(
            "Voters see a clear course. If you bring back a rule that you changed less than a year ago, it costs {}.",
            votes(DOUBT)
        );
    }
    format!(
        "You changed your mind about {}. That costs you {} now.",
        turned.join(", "),
        votes(city.reversals().doubt(tick))
    )
}

/// What to tell players about rules that they turned around after a tick.
pub fn turned_after(city: &City, tick: u64) -> Option<String> {
    let names: Vec<_> = city.reversals().after(tick).map(name).collect();
    (!names.is_empty()).then(|| {
        capitalized(&format!(
            "{} back to what was before. Voters doubt that you have a plan.",
            names.join(", ")
        ))
    })
}

/// What to tell players about rules that a new council took back after a tick.
pub fn repealed_after(city: &City, tick: u64) -> Option<String> {
    let names = names(city.reversals().repealed_after(tick));
    (!names.is_empty()).then(|| format!("The new council took back what you brought in: {names}."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_they_turned_around() {
        let mut city = City::living().ok().unwrap();
        assert!(status(&city).starts_with("Voters see a clear course."));
        for is_offered in [true, false] {
            city.offer_meals(is_offered);
            for _ in 0..60 {
                city.step().ok().unwrap();
            }
        }
        let text = status(&city);
        assert!(text.contains("free school meals (forgotten in "), "{text}");
        assert!(text.ends_with("costs you 2 of 100 votes now."), "{text}");
        let told = turned_after(&city, 50).unwrap();
        assert!(told.starts_with("Free school meals back to"), "{told}");
        assert_eq!(turned_after(&city, city.tick), None);
    }

    #[test]
    fn players_read_what_a_new_council_takes_back() {
        let mut city = City::living().ok().unwrap();
        while !is_season(city.tick) {
            city.step().ok().unwrap();
        }
        assert!(!status(&city).contains("council"));
        city.offer_meals(true);
        for _ in 0..50 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(
            text.ends_with("the new council takes back free school meals."),
            "{text}"
        );
        assert_eq!(repealed_after(&city, 0), None);
        let mut save = serde_json::to_value(city.saved()).unwrap();
        save["reversals"] = serde_json::json!({ "known": {}, "changes": [
            { "tick": city.tick, "rule": "filters", "from": 1, "byCouncil": true }
        ]});
        let city = City::load(save.to_string().as_bytes()).ok().unwrap();
        let text = status(&city);
        assert!(
            text.contains("The council took back filters for factories after you lost."),
            "{text}"
        );
        let told = repealed_after(&city, 0).unwrap();
        assert!(told.ends_with("filters for factories."), "{told}");
    }
}
