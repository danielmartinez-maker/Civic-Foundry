//! What follows for people whom the police caught, and what that does to crime.

use prism_city::city::City;
use prism_city::justice::{FINDS_WORK, MADE_WORSE, PRISON_COST, Sentence, TRAINING_COST};

use super::rows::{Row, money, number, percent, rows_html};
use prism_city::justice::{BENCH_COST, Bench};

pub fn bench_choice(city: &City) -> &'static str {
    match city.justice().bench() {
        Bench::Direct => "direct",
        Bench::One => "one",
        Bench::Two => "two",
    }
}
pub fn parse_bench(key: &str) -> Option<Bench> {
    match key {
        "direct" => Some(Bench::Direct),
        "one" => Some(Bench::One),
        "two" => Some(Bench::Two),
        _ => None,
    }
}
pub fn court_status(city: &City) -> String {
    let j = city.justice();
    if j.judges() == 0 {
        return "Direct sentencing. No court payroll or waiting cases.".into();
    }
    let [prison, training] = j
        .queue()
        .map(|n| number(f64::from(n) * prism_city::justice::CAUGHT));
    let intake = if j.bench() == Bench::Direct {
        "New cases go directly to sentencing. One judge stays until the docket clears."
    } else {
        "Warnings go home immediately. Each docket can hold 100 people; excess referrals receive a warning."
    };
    format!(
        "{} hearings a month · {} monthly payroll. Awaiting prison hearings: {prison}; training hearings: {training}. {intake}",
        j.hearing_capacity(),
        money(f64::from(j.judges()) * BENCH_COST)
    )
}

/// Each choice as the page has it.
const CHOICES: [(&str, Sentence); 3] = [
    ("warning", Sentence::Warning),
    ("prison", Sentence::Prison),
    ("training", Sentence::Training),
];

/// What the field shows.
pub fn choice(city: &City) -> &'static str {
    let now = city.justice().sentence();
    let own = CHOICES.iter().find(|it| it.1 == now);
    own.map_or("warning", |it| it.0)
}

pub fn of_choice(name: &str) -> Option<Sentence> {
    let own = CHOICES.iter().find(|it| it.0 == name);
    own.map(|it| it.1)
}

/// What happens to those who are caught from now on, and whether there are any.
pub fn status(city: &City) -> String {
    let sentence = city.justice().sentence();
    let mut rule = rule(sentence);
    if city.justice().bench() != Bench::Direct && sentence != Sentence::Warning {
        rule = format!("New referrals wait for a hearing before starting this sentence. {rule}");
    }
    if city.has_police() {
        rule
    } else {
        format!("{rule} Now nobody is caught, as the city has no police station.")
    }
}

pub fn rule(sentence: Sentence) -> String {
    match sentence {
        Sentence::Warning => {
            "Those who are caught get a warning and go home. It costs nothing.".to_owned()
        }
        Sentence::Prison => format!(
            "Those who are caught stay in prison for about a year, at {} a month each. Meanwhile they do no crimes, but {} come out worse than before.",
            money(PRISON_COST),
            percent(MADE_WORSE)
        ),
        Sentence::Training => format!(
            "Those who are caught work and learn for about half a year, at {} a month each. If there is work for all, {} find a better life.",
            money(TRAINING_COST),
            percent(FINDS_WORK)
        ),
    }
}

pub fn html(city: &City) -> String {
    let justice = city.justice();
    let change = city.crime() - 1.0;
    let crime = if change.abs() < 0.005 {
        "As with warnings only".to_owned()
    } else {
        let than = if change < 0.0 { "less" } else { "more" };
        format!("{} {than} than with warnings only", percent(change.abs()))
    };
    rows_html(&[
        Row::new("Crime", crime),
        Row::new(
            "Sentenced now",
            format!(
                "{} in prison · {} in training",
                number(justice.held()),
                number(justice.trained())
            ),
        ),
        Row::new(
            "Out again",
            format!(
                "{} found a better life · {} came out worse",
                number(justice.settled()),
                number(justice.bitter())
            ),
        ),
        Row::new(
            "Costs",
            format!(
                "{} a month · not paid yet: {}",
                money(justice.cost()),
                money(justice.owed())
            ),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staffing_round_trips_and_charges_only_while_staffed() {
        let mut city = City::starter().ok().unwrap();
        let initial = serde_json::to_vec(&city.saved()).unwrap();
        assert_eq!(bench_choice(&city), "direct");
        assert_eq!(parse_bench("four"), None);
        let _ = court_status(&city);
        assert_eq!(serde_json::to_vec(&city.saved()).unwrap(), initial);
        city.staff_court(parse_bench("two").unwrap());
        assert_eq!(bench_choice(&city), "two");
        assert!(court_status(&city).contains("8 hearings"));
        let raw = serde_json::to_vec(&city.saved()).unwrap();
        let mut loaded = City::load(&raw).unwrap();
        for _ in 0..51 {
            loaded.step().unwrap();
            city.step().unwrap();
        }
        assert_eq!(
            serde_json::to_vec(&loaded.saved()).unwrap(),
            serde_json::to_vec(&city.saved()).unwrap()
        );
        let mut bad = serde_json::from_slice::<serde_json::Value>(&raw).unwrap();
        bad["justice"]["court"]["waiting"] = serde_json::json!([201, 0]);
        assert!(City::load(&serde_json::to_vec(&bad).unwrap()).is_err());
    }

    #[test]
    fn players_read_what_each_sentence_means() {
        let mut city = City::living().ok().unwrap();
        assert_eq!(choice(&city), "warning");
        assert!(html(&city).contains("As with warnings only"));
        for (name, part) in [
            ("warning", "go home"),
            ("prison", "$600 a month"),
            ("training", "$200 a month"),
        ] {
            city.choose_sentence(of_choice(name).unwrap());
            assert_eq!(choice(&city), name);
            assert!(status(&city).contains("no police station"));
            assert!(status(&city).contains(part), "{}", status(&city));
        }
        assert_eq!(of_choice("exile"), None);
    }

    #[test]
    fn prisoners_and_what_they_change_are_shown() {
        let mut save = serde_json::to_value(City::living().ok().unwrap().saved()).unwrap();
        save["justice"] = serde_json::json!({
            "sentence": "prison", "held": 1.0, "trained": 0.0,
            "settled": 0.0, "bitter": 0.0, "owed": 0.0,
        });
        let mut city = City::load(save.to_string().as_bytes()).ok().unwrap();
        for _ in 0..40 {
            city.step().ok().unwrap();
        }
        let text = html(&city);
        assert!(text.contains("less than with warnings only"), "{text}");
        // A twelfth of them came out at the end of the month, after it was paid for.
        assert!(text.contains("$550 a month · not paid yet: $600"), "{text}");
    }
}
