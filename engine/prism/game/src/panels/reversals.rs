//! What players read about rules that they turned around.

use prism_city::city::City;
use prism_city::reversals::{DOUBT, Rule};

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

/// What voters think of the course of the mayor.
pub fn status(city: &City) -> String {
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
}
