//! Shelters: how many beds they have, and who sleeps there.

use prism_city::city::City;
use prism_city::shelters::{BEDS, BedsRefusal, LABEL, monthly_cost, staff};

use super::Inspection;
use super::controls::{option, short_dollars};
use crate::numbers::{grouped, whole};
use crate::panels::budget::plural;

/// The shelter in a cell that has it.
pub fn shelter(city: &City, cell: usize, beds: u32) -> Inspection {
    let homeless = city.households().homeless();
    let who = if homeless > 0.0 {
        format!(
            "{} people in the city have no home. {} of them have a bed, of {} in all shelters.",
            whole(homeless),
            whole(city.sheltered()),
            whole(city.open_beds())
        )
    } else {
        "Everybody has a home now.".to_owned()
    };
    let mut lines = vec![
        format!("{beds} beds and {} staff", staff(beds)),
        who,
        format!("Cost: {} each month", short_dollars(monthly_cost(beds))),
        "Those with a bed stay in the city and move into the next home that they can have. \
         Those without a bed leave soon after the month ends."
            .to_owned(),
    ];
    if city.services().payment_ratio() < 1.0 {
        lines.push("The city does not pay all its bills, so fewer beds are open.".to_owned());
    }
    if !city.can_be_reached(cell) {
        lines.push("No open street leads from here out of the city.".to_owned());
    }
    Inspection {
        kind: "shelter",
        title: LABEL.to_owned(),
        lines,
    }
}

/// The form for how many beds the shelter has. Empty for other cells.
pub fn beds(city: &City, cell: usize) -> String {
    let Some(now) = city.shelters().at(cell) else {
        return String::new();
    };
    let choices = BEDS.map(|beds| {
        let cost = short_dollars(monthly_cost(beds));
        let label = format!("{beds} beds, {cost} each month");
        option(&beds.to_string(), &label, beds == now)
    });
    format!(
        r#"<section class="facility-renewal-editor festival-editor" data-testid="shelter" aria-labelledby="shelter-heading"><h4 id="shelter-heading" tabindex="-1">Beds</h4><p id="shelter-detail">{} people have no home now. Every bed costs money, used or not.</p><label class="field-row"><span>Beds</span><select data-testid="shelter-beds">{}</select></label><button type="button" class="plate-btn" data-testid="shelter-set-beds" aria-describedby="shelter-detail">Set beds</button></section>"#,
        whole(city.households().homeless()),
        choices.concat()
    )
}

/// What the player reads after changing the beds.
pub fn changed(beds: u32, result: Result<(), BedsRefusal>) -> Result<String, String> {
    match result {
        Ok(()) => Ok(format!("The shelter has {beds} beds now.")),
        Err(BedsRefusal::NoShelter) => Err("There is no shelter here.".to_owned()),
        Err(BedsRefusal::Number) => Err("A shelter cannot have this number of beds.".to_owned()),
    }
}

/// Who sleeps in shelters, for the City panel. `None` if everybody has a home and there are
/// no shelters.
pub fn nights(city: &City) -> Option<String> {
    if city.shelters().list().next().is_none() {
        let is_needed = city.households().homeless() > 0.0;
        return is_needed.then(|| {
            "No beds. Those without a home leave the city soon after the month ends.".to_owned()
        });
    }
    Some(format!(
        "{} people have a bed · {} beds · {} each month",
        whole(city.sheltered()),
        whole(city.open_beds()),
        short_dollars(city.shelters().operating_cost())
    ))
}

/// The line about them in the budget, if there are any.
pub fn accounts(city: &City) -> Option<String> {
    let shelters = city.shelters();
    let count = shelters.list().count();
    let beds: u32 = shelters.list().map(|it| it.1).sum();
    (count > 0).then(|| {
        format!(
            "{}: ${} each month, part of the operating bill. {beds} beds.",
            plural(count, "shelter", "shelters"),
            grouped(shelters.operating_cost(), 2, 2)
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
    use prism_city::zones::ZoneKind;

    fn tool(id: &str) -> &'static ToolSpec {
        TOOLS.iter().find(|it| it.id == id).expect("a tool")
    }

    /// A city with a shelter near its middle.
    fn city() -> (City, usize) {
        let mut city = City::living().ok().unwrap();
        let grid = city.world.terrain().grid;
        let mut cells: Vec<_> = (0..grid.len()).collect();
        cells.sort_by_key(|cell| {
            let (x, y) = (cell % grid.width, cell / grid.width);
            x.abs_diff(grid.width / 2) + y.abs_diff(grid.height / 2)
        });
        let build = |cell: &usize| drag(&mut city, tool("shelter"), [*cell, *cell]).is_ok();
        let cell = cells.into_iter().find(build).expect("room for a shelter");
        (city, cell)
    }

    /// Tears down homes until some of the residents have none.
    fn lose_homes(city: &mut City) {
        // Their owners get money for the homes.
        city.treasury.credit(1e6, "Test".to_owned());
        while city.households().homeless() < 5.0 {
            let buildings = city.buildings().on_lots().iter();
            let mut homes = buildings.filter(|it| it.1.definition.zone == ZoneKind::Residential);
            let home = *homes.next().expect("a home").0;
            city.tear_down(home).unwrap();
            // Those who found another home do not need a bed.
            city.step().unwrap();
        }
    }

    fn text(city: &City, cell: usize) -> String {
        super::super::cell(city, cell).lines.join("\n")
    }

    #[test]
    fn players_see_who_has_no_home_and_who_has_a_bed() {
        let (mut city, cell) = city();
        let shown = text(&city, cell);
        for part in [
            "20 beds and 2 staff",
            "Cost: $150 each month",
            "Everybody has a home now.",
        ] {
            assert!(shown.contains(part), "{part}: {shown}");
        }
        lose_homes(&mut city);
        let (homeless, sheltered) = (city.households().homeless(), city.sheltered());
        assert!(sheltered > 0.0);
        let line = format!(
            "{} people in the city have no home. {} of them have a bed, of 20 in all shelters.",
            whole(homeless),
            whole(sheltered)
        );
        assert!(text(&city, cell).contains(&line), "{line}");
        let panel = people::html(&city);
        let line = format!("{} people have a bed", whole(sheltered));
        assert!(panel.contains(&line), "{line}: {panel}");
        assert!(panel.contains("20 beds"), "{panel}");

        city.tear_down(cell).unwrap();
        let panel = people::html(&city);
        let line = "No beds. Those without a home leave the city soon after the month ends.";
        assert!(panel.contains(line), "{panel}");
        assert!(!people::html(&City::living().ok().unwrap()).contains("In shelters"));
    }

    #[test]
    fn players_see_what_beds_cost_before_they_choose() {
        let (mut city, cell) = city();
        let form = beds(&city, cell);
        for choice in [
            r#"<option value="20" selected="">20 beds, $150 each month</option>"#,
            r#"<option value="40">40 beds, $250 each month</option>"#,
            r#"<option value="80">80 beds, $450 each month</option>"#,
        ] {
            assert!(form.contains(choice), "{choice} is not in {form}");
        }
        assert_eq!(beds(&city, 0), "", "elsewhere");
        let result = changed(80, city.set_shelter_beds(cell, 80));
        assert_eq!(result, Ok("The shelter has 80 beds now.".to_owned()));
        assert!(beds(&city, cell).contains(r#"<option value="80" selected="""#));
        let result = changed(80, city.set_shelter_beds(0, 80));
        assert_eq!(result, Err("There is no shelter here.".to_owned()));
        let result = changed(5, city.set_shelter_beds(cell, 5));
        let expected = "A shelter cannot have this number of beds.".to_owned();
        assert_eq!(result, Err(expected));
    }

    #[test]
    fn the_budget_names_what_shelters_cost() {
        let (city, _) = city();
        let cash = budget::cash_statement(&city);
        let line = "1 shelter: $150.00 each month, part of the operating bill. 20 beds.";
        assert!(cash.contains(line), "{cash}");
        assert!(
            cash.contains("$0.00 · Net $0.00 · 0 postings</dd></dl>"),
            "everything is classified: {cash}"
        );
    }

    #[test]
    fn a_shelter_is_found_and_drawn_until_it_is_removed() {
        let (mut city, cell) = city();
        let found = search(&city, &News::default(), "homeless");
        assert!(found.shown.iter().any(|it| it.title == "Shelter"));
        let before = City::living().ok().unwrap();
        let shown = preview::of(&before, tool("shelter"), [cell, cell]).unwrap();
        assert_eq!(shown.text, "Shelter, 20 beds: $25,000");
        let shown = format!("{:?}", preview::of(&city, tool("bulldoze"), [cell, cell]));
        assert!(shown.contains("Remove shelter: free"), "{shown}");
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
                let objects = objects.iter();
                objects.filter(|it| pictures.contains(&it.picture)).count()
            };
            assert_eq!(count(&city), count(&before) + 1);
        }
        city.tear_down(cell).unwrap();
        let found = search(&city, &News::default(), "shelter");
        assert_eq!(found.shown.len(), 1, "only the tool is left");
    }
}
