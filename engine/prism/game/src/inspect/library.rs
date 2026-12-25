//! Libraries: how long they are open, who comes, and what they are worth to homes.

use prism_city::city::City;
use prism_city::libraries::{HOURS, Hours, LABEL, Library, NoLibrary, REACH};
use prism_city::lots::CELL_METERS;

use super::Inspection;
use super::controls::{option, short_dollars};
use crate::numbers::{grouped, whole};
use crate::panels::budget::plural;

fn name(hours: Hours) -> &'static str {
    match hours {
        Hours::Short => "Short",
        Hours::Usual => "Usual",
        Hours::Long => "Long",
    }
}

/// The library in a cell that has it.
pub fn library(city: &City, cell: usize, library: &Library) -> Inspection {
    let opening = library.hours.opening();
    let visits = if library.wanted > 0.0 {
        format!(
            "Visitors the last time: {} of {} who wanted to come",
            whole(library.visitors),
            whole(library.wanted)
        )
    } else {
        "Nobody has come yet. People visit every 2 months.".to_owned()
    };
    let mut lines = vec![
        format!(
            "Open {} hours a day, with room for {} people and {} staff",
            opening.length, opening.places, opening.staff
        ),
        visits,
        format!("Cost: {} each month", short_dollars(opening.cost)),
        format!(
            "Homes up to {} m away along streets use it, if no other library is nearer.",
            whole(REACH as f64 * CELL_METERS)
        ),
    ];
    let wanted = city.library_demand(cell).unwrap_or(0.0);
    lines.extend(crowd(wanted, library.hours).map(str::to_owned));
    if city.services().payment_ratio() < 1.0 {
        lines.push(
            "The city does not pay all its bills, so the library is worth less to homes."
                .to_owned(),
        );
    }
    if !city.can_be_reached(cell) {
        lines.push("No open street leads from here out of the city.".to_owned());
    }
    Inspection {
        kind: "library",
        title: LABEL.to_owned(),
        lines,
    }
}

/// What helps if more want to come than there is room for.
fn crowd(wanted: f64, hours: Hours) -> Option<&'static str> {
    let is_full = wanted > hours.opening().places;
    is_full.then_some(if hours == Hours::Long {
        "It is too full. Another library nearby makes room for more people."
    } else {
        "It is too full. Longer hours or another library nearby make room for more people."
    })
}

/// What someone who lives in a cell has of libraries.
pub fn nearby(city: &City, cell: usize) -> String {
    let (access, streets) = (city.library_access(), city.streets());
    if access.nearest(streets, cell).is_none() {
        return "Library: none nearby".to_owned();
    }
    format!(
        "Library: one nearby, worth {}% of what it could be",
        whole(access.worth_at(streets, cell) * 100.0)
    )
}

/// The form for how long the library is open. Empty for other cells.
pub fn hours(city: &City, cell: usize) -> String {
    let Some(library) = city.libraries().at(cell) else {
        return String::new();
    };
    let choices = HOURS.map(|hours| {
        let opening = hours.opening();
        let label = format!(
            "{}, {} hours a day: room for {}, {} each month",
            name(hours),
            opening.length,
            opening.places,
            short_dollars(opening.cost)
        );
        option(name(hours), &label, hours == library.hours)
    });
    format!(
        r#"<section class="facility-renewal-editor festival-editor" data-testid="library" aria-labelledby="library-heading"><h4 id="library-heading" tabindex="-1">Opening hours</h4><p id="library-detail">About {} people would come now. Homes nearby are better to live in the more of them find a way and a place.</p><label class="field-row"><span>Open</span><select data-testid="library-hours">{}</select></label><button type="button" class="plate-btn" data-testid="library-set-hours" aria-describedby="library-detail">Set opening hours</button></section>"#,
        whole(city.library_demand(cell).unwrap_or(0.0)),
        choices.concat()
    )
}

/// The opening hours with this name.
pub fn choice(value: &str) -> Option<Hours> {
    HOURS.into_iter().find(|&it| name(it) == value)
}

/// What the player reads after changing the hours.
pub fn opened(hours: Hours, result: Result<(), NoLibrary>) -> Result<String, String> {
    match result {
        Ok(()) => Ok(format!(
            "The library is open {} hours a day now.",
            hours.opening().length
        )),
        Err(NoLibrary) => Err("There is no library here.".to_owned()),
    }
}

/// The line about them in the budget, if there are any.
pub fn accounts(city: &City) -> Option<String> {
    let count = city.libraries().list().count();
    let visitors: f64 = city.libraries().list().map(|it| it.1.visitors).sum();
    (count > 0).then(|| {
        format!(
            "{}: ${} each month, part of the operating bill. {} people came the last time.",
            plural(count, "library", "libraries"),
            grouped(city.libraries().operating_cost(), 2, 2),
            whole(visitors)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::news::News;
    use crate::panels::budget;
    use crate::preview;
    use crate::scene::art::{Catalog, Kind};
    use crate::scene::sprites::Stand;
    use crate::search::search;
    use crate::tools::{TOOLS, ToolSpec, drag};

    fn tool(id: &str) -> &'static ToolSpec {
        TOOLS.iter().find(|it| it.id == id).expect("a tool")
    }

    /// A city with a library near its middle.
    fn city() -> (City, usize) {
        let mut city = City::living().ok().unwrap();
        let grid = city.world.terrain().grid;
        let mut cells: Vec<_> = (0..grid.len()).collect();
        cells.sort_by_key(|cell| {
            let (x, y) = (cell % grid.width, cell / grid.width);
            x.abs_diff(grid.width / 2) + y.abs_diff(grid.height / 2)
        });
        let build = |cell: &usize| drag(&mut city, tool("library"), [*cell, *cell]).is_ok();
        let cell = cells.into_iter().find(build).expect("room for a library");
        (city, cell)
    }

    fn run_to(city: &mut City, tick: u64) {
        while city.tick < tick {
            city.step().unwrap();
        }
    }

    fn text(city: &City, cell: usize) -> String {
        super::super::cell(&mut city.clone(), cell).lines.join("\n")
    }

    #[test]
    fn players_see_what_a_library_does() {
        let (mut city, cell) = city();
        let shown = text(&city, cell);
        for part in [
            "Open 8 hours a day, with room for 60 people and 4 staff",
            "Nobody has come yet. People visit every 2 months.",
            "Cost: $350 each month",
            "Homes up to 600 m away along streets use it, if no other library is nearer.",
        ] {
            assert!(shown.contains(part), "{part}: {shown}");
        }
        run_to(&mut city, 200);
        let library = *city.libraries().at(cell).unwrap();
        let shown = text(&city, cell);
        let came = format!(
            "Visitors the last time: {} of {} who wanted to come",
            whole(library.visitors),
            whole(library.wanted)
        );
        assert!(shown.contains(&came), "{came}: {shown}");
        assert!(!shown.contains("too full"), "{shown}");
        assert_eq!(crowd(30.0, Hours::Short), None);
        assert!(crowd(31.0, Hours::Short).is_some_and(|it| it.contains("Longer hours")));
        assert!(crowd(91.0, Hours::Long).is_some_and(|it| !it.contains("Longer hours")));
        let access = city.library_access();
        let sites = city.sites().into_iter();
        let mut near = sites.filter(|it| access.nearest(city.streets(), it.cell) == Some(cell));
        let home = near.find(|it| text(&city, it.cell).contains("Parks: "));
        let home = home.expect("a home nearby").cell;
        let worth = whole(access.worth_at(city.streets(), home) * 100.0);
        let line = format!("Library: one nearby, worth {worth}% of what it could be");
        assert!(text(&city, home).contains(&line), "{line}");
        city.tear_down(cell).unwrap();
        assert!(text(&city, home).contains("Library: none nearby"));
    }

    #[test]
    fn players_see_what_hours_bring_before_they_choose() {
        let (mut city, cell) = city();
        let form = hours(&city, cell);
        for choice in [
            r#"<option value="Short">Short, 4 hours a day: room for 30, $200 each month</option>"#,
            r#"<option value="Usual" selected="">Usual, 8 hours a day: room for 60, $350 each month</option>"#,
            r#"<option value="Long">Long, 12 hours a day: room for 90, $500 each month</option>"#,
        ] {
            assert!(form.contains(choice), "{choice} is not in {form}");
        }
        let wanted = whole(city.library_demand(cell).unwrap());
        let line = format!("About {wanted} people would come now.");
        assert!(form.contains(&line), "{line} is not in {form}");
        assert_eq!(hours(&city, 0), "", "elsewhere");

        let long = choice("Long").unwrap();
        assert_eq!(choice("Never"), None);
        let result = opened(long, city.set_library_hours(cell, long));
        assert_eq!(
            result,
            Ok("The library is open 12 hours a day now.".to_owned())
        );
        assert!(hours(&city, cell).contains(r#"<option value="Long" selected="""#));
        let result = opened(long, city.set_library_hours(0, long));
        assert_eq!(result, Err("There is no library here.".to_owned()));
    }

    #[test]
    fn the_budget_names_what_libraries_cost() {
        let (mut city, _) = city();
        run_to(&mut city, 200);
        let cash = budget::cash_statement(&city);
        let line = "1 library: $350.00 each month, part of the operating bill.";
        assert!(cash.contains(line), "{cash}");
        assert!(
            cash.contains("$0.00 · Net $0.00 · 0 postings</dd></dl>"),
            "everything is classified: {cash}"
        );
    }

    #[test]
    fn a_library_is_found_and_players_know_what_building_and_removing_it_does() {
        let (city, cell) = city();
        let found = search(&city, &News::default(), "library");
        assert!(found.shown.iter().any(|it| it.title == "Library"));
        let before = City::living().ok().unwrap();
        let shown = preview::of(&before, tool("library"), [cell, cell]).unwrap();
        let people = whole(city.library_demand(cell).unwrap());
        let expected = format!("Library, about {people} people would come now: $35,000");
        assert_eq!(shown.text, expected);
        let shown = format!("{:?}", preview::of(&city, tool("bulldoze"), [cell, cell]));
        assert!(shown.contains("Remove library: free"), "{shown}");
    }

    #[test]
    fn a_library_is_drawn_and_people_go_there_to_read() {
        let (mut city, cell) = city();
        let art = Catalog::rich();
        let pictures = art.of(Kind::Library).to_vec();
        let count = |city: &City| {
            let stand = Stand {
                city,
                art: &art,
                turn: 0,
            };
            let objects = stand.objects();
            let objects = objects.iter();
            objects.filter(|it| pictures.contains(&it.picture)).count()
        };
        assert_eq!(count(&city), 1);
        run_to(&mut city, 200);
        let mut journeys = city.street_journeys().iter();
        let there = journeys.find(|it| it.destination == cell).unwrap();
        let errand = crate::streets::errand(&city, there.purpose, cell);
        assert_eq!(errand, "library");
        city.tear_down(cell).unwrap();
        assert_eq!(count(&city), 0);
    }
}
