//! What factories pay for dirty air, and what they do about it.

use prism_city::air::FILTERED;
use prism_city::city::City;
use prism_city::economy::firms::Firm;
use prism_city::emission_tax::EmissionRules;
use prism_domain::emission_tax::EmissionRate;

use crate::numbers::{dollars, whole};

/// The names of the choices.
pub const RATES: [(EmissionRate, &str); 4] = [
    (EmissionRate::None, "none"),
    (EmissionRate::Low, "low"),
    (EmissionRate::Medium, "medium"),
    (EmissionRate::High, "high"),
];

pub fn choice(rate: EmissionRate) -> &'static str {
    RATES
        .iter()
        .find(|it| it.0 == rate)
        .map_or("none", |it| it.1)
}

pub fn of_choice(name: &str) -> Option<EmissionRate> {
    RATES.iter().find(|it| it.1 == name).map(|it| it.0)
}

pub fn status(city: &City) -> String {
    let rules = city.emission_rules();
    let has_tax = rules.rate != EmissionRate::None;
    let shown = if has_tax {
        rules
    } else {
        EmissionRules {
            rate: EmissionRate::Medium,
            ..rules
        }
    };
    let outlook = city.emission_outlook(&shown);
    let paid = city.economy().ledger().flows.emission_tax as f64 / 100.0;
    let mut text = if outlook.factories == 0 {
        "No factory is open.".to_owned()
    } else if has_tax {
        format!(
            "{} of {} factories use filters. With their workers of now, all pay {} in 5 months.",
            outlook.filtering,
            outlook.factories,
            dollars(outlook.amount, 2)
        )
    } else {
        format!(
            "Factories pay nothing for dirty air. At a medium rate, {} of {} would use filters, and all would pay {} in 5 months.",
            outlook.filtering,
            outlook.factories,
            dollars(outlook.amount, 2)
        )
    };
    if paid > 0.0 {
        text += &format!(" Paid so far: {}.", dollars(paid, 2));
    }
    text
}

/// What the Inspector says of a factory, if there are any rules.
pub(crate) fn at(city: &City, factory: &Firm) -> Option<String> {
    let rules = city.emission_rules();
    if rules == EmissionRules::default() {
        return None;
    }
    let paid = factory.account.map_or(0, |it| it.last.emission_tax) as f64 / 100.0;
    let filter = if !rules.has_filter(factory.job_capacity) {
        "no filters".to_owned()
    } else {
        let less = whole((1.0 - FILTERED) * 100.0);
        let why = if rules.must_filter {
            "as the city demands"
        } else {
            "to save tax"
        };
        format!("filters take out {less}%, {why}")
    };
    let tax = if paid > 0.0 {
        format!(" · {} tax in the last cycle", dollars(paid, 2))
    } else {
        String::new()
    };
    Some(format!("Emissions: {filter}{tax}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_city::economy::firms::is_manufacturer;

    #[test]
    fn players_see_who_filters_and_who_pays() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..500 {
            city.step().ok().unwrap();
        }
        let none = status(&city);
        assert!(
            none.starts_with("Factories pay nothing for dirty air."),
            "{none}"
        );
        let told = |city: &City| {
            let firms = city.economy().firms();
            let mut factories = firms.filter(|it| it.is_open() && is_manufacturer(it.kind));
            at(city, factories.next().unwrap())
        };
        assert_eq!(told(&city), None);
        city.tax_emissions(EmissionRate::Low);
        assert!(status(&city).starts_with("0 of "));
        assert_eq!(told(&city).unwrap(), "Emissions: no filters");
        city.tax_emissions(EmissionRate::High);
        assert!(told(&city).unwrap().ends_with("60%, to save tax"));
        city.require_factory_filters(true);
        assert!(told(&city).unwrap().ends_with("as the city demands"));
        for _ in 0..500 {
            city.step().ok().unwrap();
        }
        assert!(status(&city).contains(" Paid so far: $"));
        let text = crate::panels::budget::cash_statement(&city);
        assert!(text.contains("<dt>Unclassified postings</dt><dd>In $0.00"));
    }

    #[test]
    fn choices_have_names() {
        for (rate, name) in RATES {
            assert_eq!((choice(rate), of_choice(name)), (name, Some(rate)));
        }
        assert_eq!(of_choice("huge"), None);
    }
}
