//! What residents think of the city.

use prism_city::city::City;
use prism_city::opinion::{CONCERNS, Concern, Opinion};

use super::escape;
use super::rows::{Row, percent, rows_html};
use crate::numbers::grouped;

/// As part of a sentence.
pub fn name(concern: Concern) -> &'static str {
    match concern {
        Concern::Work => "work",
        Concern::Homes => "the cost of homes",
        Concern::Safety => "safety",
        Concern::Health => "healthcare",
        Concern::Schools => "schools",
        Concern::Waste => "waste collection",
        Concern::Supply => "power and water",
        Concern::Travel => "getting around",
        Concern::Parks => "parks",
        Concern::Taxes => "taxes and charges",
    }
}

fn title(concern: Concern) -> String {
    super::rows::capitalized(name(concern))
}

/// How many approve and what bothers them most.
pub fn verdict(opinion: &Opinion) -> String {
    let adults = match grouped(opinion.adults, 0, 0).as_str() {
        "1" => "1 adult".to_owned(),
        adults => format!("{adults} adults"),
    };
    let issue = opinion
        .main_issue()
        .map_or("none".to_owned(), |it| name(it).to_owned());
    format!(
        "{} of {adults} · main concern: {issue}",
        percent(opinion.approval)
    )
}

pub fn html(city: &City) -> String {
    let opinion = city.public_opinion();
    let Some(all) = &opinion.city else {
        return r#"<p class="dashboard-empty">Nobody lives here yet.</p>"#.to_owned();
    };
    let mut rows = vec![Row::new("Approval", verdict(all))];
    let districts = opinion.districts.iter();
    rows.extend(districts.map(|(at, it)| Row::new(format!("District {}", at + 1), verdict(it))));
    if opinion.homeless_adults > 0.0 {
        let homeless = grouped(opinion.homeless_adults, 0, 1);
        let text = format!("{homeless} adults, who do not approve");
        rows.push(Row::new("Without a home", text));
    }
    let concerns = CONCERNS.map(|concern| {
        let judged = all.of(concern);
        let text = if judged.importance > 0.0 {
            format!(
                "{} satisfied · {} of what matters",
                percent(judged.satisfaction),
                percent(judged.importance)
            )
        } else {
            "not known yet".to_owned()
        };
        Row::new(title(concern), text)
    });
    let help = "Adults approve if the city gives them what they care about. Families look at schools, older people at healthcare, and those who earn less at the cost of homes.";
    format!(
        r#"{}<p class="legend">{}</p><h4>What people judge</h4>{}"#,
        rows_html(&rows),
        escape(help),
        rows_html(&concerns)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_who_approves_and_why() {
        let city = City::living().ok().unwrap();
        let html = html(&city);
        for text in [
            "Approval",
            "District 1",
            "main concern: work",
            "Parks",
            "0% satisfied",
        ] {
            assert!(html.contains(text), "{text}: {html}");
        }
        let empty = City::starter().ok().unwrap();
        assert!(super::html(&empty).contains("Nobody lives here yet."));
    }
}
