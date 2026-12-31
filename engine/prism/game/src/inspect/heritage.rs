//! Protected buildings: what they cost, what they bring, and the form for them.

use prism_city::building_types::Definition;
use prism_city::city::City;
use prism_city::heritage::{HeritageRefusal, NOTICE, OLD_YEARS, SIGHTS_EACH};

use super::controls::short_dollars;
use crate::numbers::{grouped, plain, whole};
use crate::panels::budget::plural;

const TICKS_PER_MONTH: u64 = 50;

/// Until protection ends, as part of a sentence.
fn time_left(city: &City, ends: u64) -> String {
    let months = ends.saturating_sub(city.tick).div_ceil(TICKS_PER_MONTH);
    plural(months as usize, "month", "months")
}

fn what_for(larger: &Definition) -> String {
    if larger.resident_capacity > 0 {
        format!("{} people", larger.resident_capacity)
    } else {
        format!("{} jobs", larger.job_capacity)
    }
}

/// The form for protecting the building in a cell. Empty if it is too new, or if a
/// developer still has money in it.
pub fn form(city: &City, cell: usize) -> String {
    let protection = city.heritage().at(cell);
    if protection.is_none() && city.can_protect(cell).is_err() {
        return String::new();
    }
    let upkeep = short_dollars(city.heritage_upkeep(cell).round());
    let larger = city.larger_allowed(cell).map_or(String::new(), |larger| {
        format!(
            " The rules allow a larger building here, for {}.",
            what_for(larger)
        )
    });
    let (detail, name, label) = match protection.map(|it| it.ends) {
        None => (
            format!(
                "Nobody can replace or tear down a protected building. The city pays {upkeep} a month for repairs. Homes nearby are better to live in, and visitors come to see it. Protection ends only {} months after you decide it.{larger}",
                NOTICE / TICKS_PER_MONTH
            ),
            "heritage-protect",
            "Protect building",
        ),
        Some(None) => (
            format!(
                "This building is protected, and the city pays {upkeep} a month for repairs. If you end the protection, it stays for {} more months.{larger}",
                NOTICE / TICKS_PER_MONTH
            ),
            "heritage-end",
            "End protection",
        ),
        Some(Some(ends)) => (
            format!(
                "The protection of this building ends in {}. Until then, the city pays {upkeep} a month for repairs.{larger}",
                time_left(city, ends)
            ),
            "heritage-protect",
            "Keep protection",
        ),
    };
    format!(
        r#"<section class="facility-renewal-editor festival-editor" data-testid="heritage" aria-labelledby="heritage-heading"><h4 id="heritage-heading" tabindex="-1">Heritage</h4><p id="heritage-detail">{detail}</p><button type="button" class="plate-btn" data-testid="{name}" aria-describedby="heritage-detail">{label}</button></section>"#
    )
}

fn refusal(refusal: HeritageRefusal) -> String {
    match refusal {
        HeritageRefusal::NoBuilding => "Only a finished building can be protected.".to_owned(),
        HeritageRefusal::TooNew => format!(
            "Only buildings that are {} years old can be protected.",
            whole(OLD_YEARS)
        ),
        HeritageRefusal::Developer => {
            "A developer still has money in this building, so it cannot be protected.".to_owned()
        }
        HeritageRefusal::NoChange => "Nothing changes for this building.".to_owned(),
    }
}

/// What the player reads after protecting a building.
pub fn protected(result: Result<(), HeritageRefusal>) -> Result<String, String> {
    let text = |()| "The building is protected.".to_owned();
    result.map(text).map_err(refusal)
}

/// What the player reads after ending the protection of a building.
pub fn ended(city: &City, result: Result<u64, HeritageRefusal>) -> Result<String, String> {
    let text = |ends| format!("The protection ends in {}.", time_left(city, ends));
    result.map(text).map_err(refusal)
}

/// What the Inspector says of a protected building.
pub(crate) fn status(city: &City, cell: usize) -> Option<String> {
    let protection = city.heritage().at(cell)?;
    Some(match protection.ends {
        None => "Heritage: protected".to_owned(),
        Some(ends) => format!("Heritage: protected, ends in {}", time_left(city, ends)),
    })
}

/// What the Inspector says of a home near protected buildings.
pub(crate) fn nearby(city: &City, cell: usize) -> Option<String> {
    let access = city.heritage_access();
    let streets = city.streets();
    let count = access.near_to(streets, cell).len();
    (count > 0).then(|| {
        format!(
            "Protected buildings: {count} nearby, worth {}% of what they could be",
            whole(access.worth_at(streets, cell) * 100.0)
        )
    })
}

/// The line about them in the budget, if there are any.
pub fn accounts(city: &City) -> Option<String> {
    let cells: Vec<_> = city.heritage().list().map(|it| it.0).collect();
    let upkeep = cells.iter().map(|&cell| city.heritage_upkeep(cell));
    (!cells.is_empty()).then(|| {
        format!(
            "{}: ${} for repairs each month, part of the operating bill while the city can pay its bills. Visitors like each as much as {} shops.",
            plural(cells.len(), "protected building", "protected buildings"),
            grouped(upkeep.fold(0.0, |sum, it| sum + it), 2, 2),
            plain(SIGHTS_EACH)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inspect;
    use crate::news::News;
    use crate::panels::budget;
    use crate::search::search;

    fn old_town() -> (City, usize) {
        let mut city = City::living().ok().unwrap();
        for _ in 0..1290 {
            city.step().unwrap();
        }
        let homes = city.sites();
        let homes = homes
            .iter()
            .filter(|it| it.definition.resident_capacity > 0);
        let mut homes = homes.map(|it| it.cell);
        let home = homes.find(|&it| city.can_protect(it).is_ok()).unwrap();
        (city, home)
    }

    #[test]
    fn players_protect_a_building_and_change_their_mind() {
        let (mut city, home) = old_town();
        assert!(status(&city, home).is_none() && accounts(&city).is_none());
        assert!(nearby(&city, home).is_none());
        let html = form(&city, home);
        assert!(html.contains("Protect building"), "{html}");
        let upkeep = short_dollars(city.heritage_upkeep(home).round());
        assert!(html.contains(&format!("pays {upkeep} a month")), "{html}");

        let text = protected(city.protect(home));
        assert_eq!(text.unwrap(), "The building is protected.");
        assert!(form(&city, home).contains("End protection"));
        let lines = inspect::cell(&city, home).lines.join("\n");
        assert!(lines.contains("Heritage: protected\n"), "{lines}");
        assert!(
            lines.contains("Protected buildings: 1 nearby, worth 25%"),
            "{lines}"
        );
        assert!(budget::cash_statement(&city).contains("1 protected building: $"));
        let found = search(&city, &News::default(), "protected building").shown;
        assert!(found.iter().any(|it| it.title == "Protected building"));

        let ends = city.end_protection(home);
        let text = ended(&city, ends);
        assert_eq!(text.unwrap(), "The protection ends in 6 months.");
        assert!(form(&city, home).contains("Keep protection"));
        let again = city.end_protection(home);
        assert!(ended(&city, again).is_err());
        for _ in 0..60 {
            city.step().unwrap();
        }
        let line = status(&city, home).unwrap();
        assert_eq!(line, "Heritage: protected, ends in 5 months");
    }

    #[test]
    fn a_new_building_has_no_form() {
        let city = City::living().ok().unwrap();
        let home = city.sites()[0].cell;
        assert_eq!(form(&city, home), "");
        assert_eq!(form(&city, 0), "");
        let text = protected(city.can_protect(home));
        assert!(text.unwrap_err().contains("5 years old"));
    }

    #[test]
    fn players_read_what_could_stand_there_instead() {
        let shop = prism_city::definitions::Definitions::stock()
            .building("commercial_shop")
            .unwrap();
        let home = prism_city::definitions::Definitions::stock()
            .building("residential_rowhouse")
            .unwrap();
        assert!(what_for(shop).ends_with(" jobs"));
        assert_eq!(what_for(home), "28 people");
    }
}
