//! What residents think of the city.

use prism_city::city::City;
use prism_city::opinion::{CONCERNS, Concern, Opinion};

use super::rows::{Row, percent, rows_html};
use super::{elections, escape};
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

fn adults(opinion: &Opinion) -> String {
    match grouped(opinion.adults, 0, 0).as_str() {
        "1" => "1 adult".to_owned(),
        adults => format!("{adults} adults"),
    }
}

fn main_concern(opinion: &Opinion) -> String {
    let issue = opinion.main_issue().map_or("none", name);
    format!("main concern: {issue}")
}

/// How many approve and what bothers them most.
pub fn verdict(opinion: &Opinion) -> String {
    let approval = percent(opinion.approval);
    format!(
        "{approval} of {} · {}",
        adults(opinion),
        main_concern(opinion)
    )
}

/// Values are short, so that there is room for what they are about.
pub fn html(city: &City) -> String {
    let opinion = city.public_opinion();
    let Some(all) = &opinion.city else {
        return r#"<p class="dashboard-empty">Nobody lives here yet.</p>"#.to_owned();
    };
    let row = |place: &str, it: &Opinion| {
        let label = format!("{place}: {}, {}", adults(it), main_concern(it));
        Row::new(label, percent(it.approval))
    };
    let mut rows = vec![row("Whole city", all)];
    let districts = opinion.districts.iter();
    rows.extend(districts.map(|(at, it)| row(&format!("District {}", at + 1), it)));
    if opinion.homeless_adults > 0.0 {
        let homeless = grouped(opinion.homeless_adults, 0, 1);
        let label = "Adults without a home, who do not approve";
        rows.push(Row::new(label, homeless));
    }
    let concerns = CONCERNS.map(|concern| {
        let judged = all.of(concern);
        if judged.importance > 0.0 {
            let weight = percent(judged.importance);
            let label = format!("{} ({weight} of what matters)", title(concern));
            Row::new(label, percent(judged.satisfaction))
        } else {
            Row::new(title(concern), "not known yet")
        }
    });
    let help = "Adults approve if the city gives them what they care about. Families look at schools, older people at healthcare, and those who earn less at the cost of homes.";
    format!(
        r#"{}<h4>Who approves</h4>{}<p class="legend">{}</p><h4>How satisfied people are</h4>{}"#,
        elections::html(city, all),
        rows_html(&rows),
        escape(help),
        rows_html(&concerns)
    )
}

/// An explicit snapshot of the player-drawn areas, separate from the ordinary city panel.
pub fn areas_html(city: &City) -> String {
    let (_, areas) = city.public_opinion_with_areas();
    if areas.is_empty() {
        return format!(
            r#"<p class="legend">No policy areas at tick {}. Draw an area and sample again.</p>"#,
            city.tick
        );
    }
    let rows = areas.iter().map(|(number, opinion)| match opinion {
        Some(it) => Row::new(
            format!("Policy area {number}: {}, {}", adults(it), main_concern(it)),
            percent(it.approval),
        ),
        None => Row::new(
            format!("Policy area {number}: no measured adult opinion"),
            "—",
        ),
    });
    let rows: Vec<_> = rows.collect();
    format!(
        r#"<p class="legend">Opinion at tick {}. Based on adults living in the homes of each policy area. These are separate reports, not election constituencies or service districts. Adults without a home are counted citywide only. Sample again after drawing, editing or removing an area.</p>{}"#,
        city.tick,
        rows_html(&rows),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawn_area_reports_match_home_and_explain_empty_areas() {
        let mut city = City::living().ok().unwrap();
        let (cell, opinion) = city.public_opinion().homes[0];
        let default = html(&city);
        assert!(areas_html(&city).contains("No policy areas"));
        let number = city.draw_area(None, &[cell]).unwrap();
        assert_eq!(html(&city), default);
        let report = areas_html(&city);
        assert!(report.contains(&format!(
            "Policy area {number}: {}, {}",
            adults(&opinion),
            main_concern(&opinion)
        )));
        assert!(report.contains("not election constituencies or service districts"));
        let mut empty = City::starter().ok().unwrap();
        empty.draw_area(None, &[0]).unwrap();
        assert!(areas_html(&empty).contains("Policy area 1: no measured adult opinion"));
        assert!(html(&empty).contains("Nobody lives here yet."));
    }

    #[test]
    fn players_read_who_approves_and_why() {
        let city = City::living().ok().unwrap();
        let html = html(&city);
        for text in [
            "Whole city",
            "District 1",
            "main concern: work",
            // More than without the newspapers, which wrote about parks.
            "Parks (6% of",
        ] {
            assert!(html.contains(text), "{text}: {html}");
        }
        let empty = City::starter().ok().unwrap();
        assert!(super::html(&empty).contains("Nobody lives here yet."));
    }
}
