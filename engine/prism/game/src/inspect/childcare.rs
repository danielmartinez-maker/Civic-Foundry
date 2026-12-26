//! Childcare centers: how many places they have, and who stays home.

use prism_city::childcare::{LABEL, PLACES, PlacesRefusal, monthly_cost, staff};
use prism_city::city::City;

use super::Inspection;
use super::controls::{option, short_dollars};
use crate::numbers::{grouped, whole};
use crate::panels::budget::plural;

/// The center in a cell that has it.
pub fn childcare(city: &City, cell: usize, places: u32) -> Inspection {
    let children = city.children();
    let who = if children > 0.0 {
        format!(
            "{} children live in the city. {} of them have a place, of {} in all centers.",
            whole(children),
            whole(city.covered_children()),
            whole(city.open_places())
        )
    } else {
        "No children live in the city now.".to_owned()
    };
    let mut lines = vec![
        format!("{places} places and {} staff", staff(places)),
        who,
        format!(
            "{} adults stay home because a child has no place.",
            whole(city.parents_at_home())
        ),
        format!("Cost: {} each month", short_dollars(monthly_cost(places))),
        "A household with a child who has no place keeps one adult from looking for work."
            .to_owned(),
    ];
    if city.services().payment_ratio() < 1.0 {
        lines.push("The city does not pay all its bills, so fewer places are open.".to_owned());
    }
    if !city.can_be_reached(cell) {
        lines.push("No open street leads from here out of the city.".to_owned());
    }
    Inspection {
        kind: "childcare",
        title: LABEL.to_owned(),
        lines,
    }
}

/// The form for how many places the center has. Empty for other cells.
pub fn places(city: &City, cell: usize) -> String {
    let Some(now) = city.childcare().at(cell) else {
        return String::new();
    };
    let choices = PLACES.map(|places| {
        let cost = short_dollars(monthly_cost(places));
        let label = format!("{places} places, {cost} each month");
        option(&places.to_string(), &label, places == now)
    });
    format!(
        r#"<section class="facility-renewal-editor festival-editor" data-testid="childcare" aria-labelledby="childcare-heading"><h4 id="childcare-heading" tabindex="-1">Places</h4><p id="childcare-detail">{} children live here now. Every place costs money, used or not.</p><label class="field-row"><span>Places</span><select data-testid="childcare-places">{}</select></label><button type="button" class="plate-btn" data-testid="childcare-set-places" aria-describedby="childcare-detail">Set places</button></section>"#,
        whole(city.children()),
        choices.concat()
    )
}

/// What the player reads after changing the places.
pub fn changed(places: u32, result: Result<(), PlacesRefusal>) -> Result<String, String> {
    match result {
        Ok(()) => Ok(format!("The childcare center has {places} places now.")),
        Err(PlacesRefusal::NoCenter) => Err("There is no childcare center here.".to_owned()),
        Err(PlacesRefusal::Number) => {
            Err("A childcare center cannot have this number of places.".to_owned())
        }
    }
}

/// Who has a place, for the City panel. `None` if there are no children and no centers.
pub fn days(city: &City) -> Option<String> {
    if city.childcare().list().next().is_none() {
        let is_needed = city.children() > 0.0;
        return is_needed.then(|| {
            format!(
                "No places. {} adults stay home with children.",
                whole(city.parents_at_home())
            )
        });
    }
    Some(format!(
        "{} children have a place · {} places · {} adults stay home · {} each month",
        whole(city.covered_children()),
        whole(city.open_places()),
        whole(city.parents_at_home()),
        short_dollars(city.childcare().operating_cost())
    ))
}

/// The line about them in the budget, if there are any.
pub fn accounts(city: &City) -> Option<String> {
    let centers = city.childcare();
    let count = centers.list().count();
    let places: u32 = centers.list().map(|it| it.1).sum();
    (count > 0).then(|| {
        format!(
            "{}: ${} each month, part of the operating bill. {places} places.",
            plural(count, "childcare center", "childcare centers"),
            grouped(centers.operating_cost(), 2, 2)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::news::News;
    use crate::panels::{budget, people};
    use crate::preview;
    use crate::scene::art::{Catalog, Civic, Kind};
    use crate::scene::sprites::Stand;
    use crate::search::search;
    use crate::tools::{TOOLS, ToolSpec, drag};
    use prism_city::hotels::HotelKind;
    use prism_city::services::ServiceKind;

    fn tool(id: &str) -> &'static ToolSpec {
        TOOLS.iter().find(|it| it.id == id).expect("a tool")
    }

    fn city() -> (City, usize) {
        let mut city = City::living().ok().unwrap();
        let grid = city.world.terrain().grid;
        let mut cells: Vec<_> = (0..grid.len()).collect();
        cells.sort_by_key(|cell| {
            let (x, y) = (cell % grid.width, cell / grid.width);
            x.abs_diff(grid.width / 2) + y.abs_diff(grid.height / 2)
        });
        let build = |cell: &usize| drag(&mut city, tool("childcare"), [*cell, *cell]).is_ok();
        let cell = cells.into_iter().find(build).expect("room for childcare");
        (city, cell)
    }

    fn text(city: &City, cell: usize) -> String {
        super::super::cell(&mut city.clone(), cell).lines.join("\n")
    }

    #[test]
    fn players_see_who_has_a_place_and_who_stays_home() {
        let (city, cell) = city();
        let shown = text(&city, cell);
        for part in [
            "20 places and 2 staff",
            "Cost: $160 each month",
            "adults stay home",
        ] {
            assert!(shown.contains(part), "{part}: {shown}");
        }
        let panel = people::html(&city);
        assert!(panel.contains("Childcare"), "{panel}");
        assert!(panel.contains("20 places"), "{panel}");
    }

    #[test]
    fn players_see_what_places_cost_before_they_choose() {
        let (mut city, cell) = city();
        let form = places(&city, cell);
        for choice in [
            r#"<option value="20" selected="">20 places, $160 each month</option>"#,
            r#"<option value="40">40 places, $240 each month</option>"#,
            r#"<option value="80">80 places, $400 each month</option>"#,
        ] {
            assert!(form.contains(choice), "{choice} is not in {form}");
        }
        assert_eq!(places(&city, 0), "", "elsewhere");
        let result = changed(80, city.set_childcare_places(cell, 80));
        assert_eq!(
            result,
            Ok("The childcare center has 80 places now.".to_owned())
        );
        assert!(places(&city, cell).contains(r#"<option value="80" selected="""#));
        let result = changed(80, city.set_childcare_places(0, 80));
        assert_eq!(result, Err("There is no childcare center here.".to_owned()));
        let result = changed(5, city.set_childcare_places(cell, 5));
        let expected = "A childcare center cannot have this number of places.".to_owned();
        assert_eq!(result, Err(expected));
    }

    #[test]
    fn the_budget_names_what_childcare_costs() {
        let (city, _) = city();
        let cash = budget::cash_statement(&city);
        let line = "1 childcare center: $160.00 each month, part of the operating bill. 20 places.";
        assert!(cash.contains(line), "{cash}");
    }

    #[test]
    fn a_center_is_found_and_drawn_until_it_is_removed() {
        let (mut city, cell) = city();
        let found = search(&city, &News::default(), "childcare");
        assert!(found.shown.iter().any(|it| it.title == "Childcare"));
        let before = City::living().ok().unwrap();
        let shown = preview::of(&before, tool("childcare"), [cell, cell]).unwrap();
        assert_eq!(shown.text, "Childcare, 20 places: $30,000");
        let shown = format!("{:?}", preview::of(&city, tool("bulldoze"), [cell, cell]));
        assert!(shown.contains("Remove childcare: free"), "{shown}");
        for (art, kind) in [
            (Catalog::rich(), Kind::Hotel(HotelKind::Hotel)),
            (
                Catalog::new(),
                Kind::Civic(Civic::Service(ServiceKind::ElementarySchool)),
            ),
        ] {
            let pictures = art.of(kind).to_vec();
            let count = |city: &City| {
                let stand = Stand {
                    city,
                    art: &art,
                    turn: 0,
                };
                let objects = stand.objects();
                objects
                    .iter()
                    .filter(|it| pictures.contains(&it.picture))
                    .count()
            };
            assert_eq!(count(&city), count(&before) + 1);
        }
        city.tear_down(cell).unwrap();
        let found = search(&city, &News::default(), "childcare");
        assert_eq!(found.shown.len(), 1, "only the tool is left");
    }
}
