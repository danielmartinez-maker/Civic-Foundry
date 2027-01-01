//! Areas with rules of their own, and the form to change them.

use prism_city::areas::{AreaRefusal, AreaRules, FUNDING_STEPS, Limit, MOST_AREAS, TAX_STEPS};
use prism_city::city::City;
use prism_city::levels::Level;
use prism_city::reconstruction::{STRICT_COST, STRONGER_LOSS};

use super::controls::option;
use crate::numbers::whole;
use crate::panels::budget::plural;
use crate::panels::escape;

/// A share more or less than elsewhere, in percent.
fn change(percent: i32) -> String {
    match percent {
        0 => "Like the city".to_owned(),
        1.. => format!("{percent}% more"),
        _ => format!("{}% less", -percent),
    }
}

const LIMITS: [(Option<Limit>, &str, &str); 3] = [
    (None, "any", "Like the city"),
    (
        Some(Limit::Medium),
        "medium",
        "No taller than blocks and rows",
    ),
    (Some(Limit::Small), "small", "Only houses and small shops"),
];

/// The form for the rules of the area of a cell. Empty where there is none.
pub fn rules(city: &City, cell: usize) -> String {
    let areas = city.areas();
    let Some(number) = areas.at(cell) else {
        return String::new();
    };
    let (rules, size) = (areas.rules_at(cell), areas.list()[&number].cells.len());
    let steps = |all: [i32; 5], now: i32| {
        let options = all.map(|it| option(&it.to_string(), &change(it), it == now));
        options.concat()
    };
    let limits = LIMITS.map(|(limit, name, label)| option(name, label, limit == rules.limit));
    let traffic = [
        option("open", "Open to all", !rules.is_calm),
        option("calm", "Drivers avoid its streets", rules.is_calm),
    ];
    let detail = [
        option("usual", "Like the city", !rules.is_watched),
        option("watched", "Watched closely", rules.is_watched),
    ];
    let schools = [
        option("open", "Citywide", !rules.local_schools),
        option("residents", "District residents only", rules.local_schools),
    ];
    let code = [
        option("usual", "Like the city", !rules.strong_buildings),
        option(
            "strong",
            "Withstand disasters better",
            rules.strong_buildings,
        ),
    ];
    let selects = [
        ("Taxes", "area-taxes", steps(TAX_STEPS, rules.taxes)),
        (
            "Money for its services",
            "area-funding",
            steps(FUNDING_STEPS, rules.funding),
        ),
        ("New buildings", "area-limit", limits.concat()),
        ("Building code", "area-code", code.concat()),
        ("Through traffic", "area-traffic", traffic.concat()),
        (
            "Traffic in a large city",
            "area-detail-level",
            detail.concat(),
        ),
        (
            "School enrollment",
            "area-school-enrollment",
            schools.concat(),
        ),
    ];
    let selects = selects.map(|(label, name, options)| {
        format!(
            r#"<label class="field-row"><span>{label}</span><select data-testid="{name}">{options}</select></label>"#
        )
    });
    let sets = city.definitions().policies().iter().map(|it| {
        format!(
            r#"<button type="button" class="plate-btn" data-testid="area-policy" data-policy="{}" title="{}">{}</button> "#,
            escape(&it.id),
            escape(&it.about),
            escape(&it.name)
        )
    });
    let sets: String = sets.collect();
    let bounds = city.tax_bounds();
    let held = match (bounds.can_be_lower, bounds.can_be_higher) {
        (true, true) => "",
        (false, _) => " Lower taxes have no effect while the region sets a least tax.",
        (_, false) => " Higher taxes have no effect while the council limits them.",
    };
    let levels = city.levels();
    let watched = match (rules.is_watched, levels.usual()) {
        (false, _) => "",
        (true, Level::Cars) => " Drivers foresee each car everywhere as long as the city is small.",
        (true, Level::Flows) if levels.is_refused(number) => {
            " The game cannot watch it closely, because all watched areas together have too many junctions."
        }
        (true, Level::Flows) => " Drivers foresee each car here, though the city is large.",
    };
    let school_help = if rules.local_schools {
        " No seats outside the district. Elementary and high schools inside reserve seats for local pupils, up to their funded capacity."
    } else {
        " District residents only limits pupils to elementary and high schools inside this area and reserves their seats."
    };
    let strong = if rules.strong_buildings {
        format!(
            " What is built here from now on costs its owners {}% more, and floods and earthquakes do {}% less damage to it.",
            whole(STRICT_COST * 100.0),
            whole((1.0 - STRONGER_LOSS) * 100.0)
        )
    } else {
        String::new()
    };
    format!(
        r#"<section class="facility-renewal-editor festival-editor" data-testid="area-rules" aria-labelledby="area-heading"><h4 id="area-heading" tabindex="-1">Policy area {number}</h4><p id="area-detail">{}. Rules that differ from the rest of the city. Drag the tool from inside the area to add land.{strong}{held}{watched}{school_help}</p>{}<button type="button" class="plate-btn" data-testid="area-set-rules" aria-describedby="area-detail">Set rules</button> <button type="button" class="plate-btn" data-testid="area-remove">Remove area</button><p class="legend">Or take rules that go well together:</p>{sets}</section>"#,
        plural(size, "cell", "cells"),
        selects.concat()
    )
}

/// The rules that a player chose in the form.
pub fn choice(
    [taxes, funding, limit, code, traffic, detail, schools]: [&str; 7],
) -> Option<AreaRules> {
    let limit = LIMITS.into_iter().find(|it| it.1 == limit)?.0;
    Some(AreaRules {
        taxes: taxes.parse().ok()?,
        funding: funding.parse().ok()?,
        limit,
        strong_buildings: code == "strong",
        is_calm: traffic == "calm",
        is_watched: detail == "watched",
        local_schools: match schools {
            "open" => false,
            "residents" => true,
            _ => return None,
        },
    })
}

/// The rules of a set that the city knows.
pub fn policy(city: &City, id: &str) -> Option<AreaRules> {
    let mut all = city.definitions().policies().iter();
    Some(all.find(|it| it.id == id)?.rules)
}

pub fn refusal(refusal: AreaRefusal) -> &'static str {
    match refusal {
        AreaRefusal::Unknown => "There is no policy area here.",
        AreaRefusal::TooMany => "no more policy areas",
        AreaRefusal::Nowhere => "nothing to add to the policy area",
        AreaRefusal::Taxes | AreaRefusal::Funding => "An area cannot have that.",
    }
}

/// What the player reads after changing the rules.
pub fn changed(number: u32, result: Result<(), AreaRefusal>) -> Result<String, String> {
    let done = result.map(|()| format!("Policy area {number} has new rules."));
    done.map_err(|it| refusal(it).to_owned())
}

/// What the player reads after removing an area.
pub fn removed(number: u32, result: Result<(), AreaRefusal>) -> Result<String, String> {
    let done = result.map(|()| {
        format!("Policy area {number} is gone. The rules of the city are valid there again.")
    });
    done.map_err(|it| refusal(it).to_owned())
}

/// What the player reads after drawing.
pub fn drawn(city: &City, number: u32) -> String {
    let size = city
        .areas()
        .list()
        .get(&number)
        .map_or(0, |it| it.cells.len());
    format!(
        "Policy area {number} of at most {MOST_AREAS} has {} now. Choose its rules in the Inspector.",
        plural(size, "cell", "cells")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_can_set_all_rules_of_an_area() {
        let mut city = City::living().ok().unwrap();
        assert_eq!(rules(&city, 40), "");
        let number = city.draw_area(None, &[40, 41]).unwrap();
        let form = rules(&city, 41);
        assert!(form.contains("Policy area 1"), "{form}");
        assert!(form.contains("2 cells."), "{form}");
        let chosen = choice([
            "-25",
            "50",
            "small",
            "strong",
            "calm",
            "watched",
            "residents",
        ])
        .unwrap();
        city.set_area_rules(number, chosen).unwrap();
        let form = rules(&city, 41);
        for name in [
            "-25",
            "50",
            "small",
            "strong",
            "calm",
            "watched",
            "residents",
        ] {
            let selected = format!(r#"value="{name}" selected"#);
            assert!(form.contains(&selected), "{name}: {form}");
        }
        assert_eq!(
            choice(["-25", "50", "huge", "usual", "calm", "usual", "open"]),
            None
        );
        assert_eq!(
            choice(["-25", "50", "small", "usual", "calm", "usual", "unknown"]),
            None
        );
        assert!(form.contains("costs its owners 3% more"), "{form}");
        assert!(form.contains("No seats outside the district"), "{form}");
        assert!(form.contains(r#"data-policy="old_town""#), "{form}");
        let old_town = policy(&city, "old_town").unwrap();
        assert!(old_town.is_calm && old_town.limit == Some(Limit::Small));
    }
}
