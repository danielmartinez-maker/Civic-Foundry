//! Cemeteries and crematoriums, and who waits for a funeral.

use prism_city::city::City;
use prism_city::funerals::{ELSEWHERE, Place};

use super::Inspection;
use super::controls::short_dollars;
use crate::numbers::grouped;
use crate::panels::budget::plural;

fn count(people: u32) -> String {
    grouped(f64::from(people), 0, 0)
}

/// The cemetery or crematorium in a cell that has it.
pub fn cemetery(city: &City, cell: usize, place: &Place) -> Inspection {
    let definition = place.kind.definition();
    let mut lines = vec![
        format!(
            "{} hearses and {} staff",
            definition.hearses, definition.staff
        ),
        format!("Funerals in the last month: {}", count(place.last_month)),
    ];
    if let (Some(all), Some(free)) = (definition.graves, place.free_graves()) {
        lines.push(format!(
            "Graves: {} of {} are free",
            count(free),
            count(all)
        ));
    }
    if place.is_full() {
        lines.push("It is full. Another cemetery or a crematorium takes over.".to_owned());
    }
    lines.push(waiting(city));
    lines.push(format!(
        "Cost: {} each month",
        short_dollars(definition.operating_cost)
    ));
    lines.push("Hearses can do more where the ways are short.".to_owned());
    if city.services().payment_ratio() < 1.0 {
        lines.push("The city does not pay all its bills, so hearses drive less.".to_owned());
    }
    if !city.can_be_reached(cell) {
        lines.push("No open street leads from here out of the city.".to_owned());
    }
    Inspection {
        kind: "cemetery",
        title: definition.label.to_owned(),
        lines,
    }
}

/// How many wait in the whole city.
fn waiting(city: &City) -> String {
    match city.funerals().waiting() {
        0 => "Nobody in the city waits for a funeral.".to_owned(),
        1 => "One person in the city waits for a funeral.".to_owned(),
        many => format!("{} people in the city wait for a funeral.", count(many)),
    }
}

/// What someone who lives in a cell has to live with.
pub fn at_home(city: &City, cell: usize) -> Option<String> {
    let here = city.funerals().waiting_by_cell().remove(&cell)?;
    Some(format!(
        "Waiting for a funeral: {}. That makes those who live here ill.",
        count(here)
    ))
}

/// The funerals of the last month in the whole city.
pub fn summary(city: &City) -> String {
    let funerals = city.funerals();
    let here: u32 = funerals.list().map(|it| it.1.last_month).sum();
    format!(
        "{} in the city · {} in other towns, which help with {ELSEWHERE} a month · {} still wait",
        count(here),
        count(funerals.elsewhere()),
        count(funerals.waiting())
    )
}

/// What they cost, for the budget.
pub fn accounts(city: &City) -> Option<String> {
    let funerals = city.funerals();
    let count = funerals.list().count();
    (count > 0).then(|| {
        format!(
            "{}: ${} each month, part of the operating bill.",
            plural(count, "place for funerals", "places for funerals"),
            grouped(funerals.operating_cost(), 2, 2)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inspect;
    use crate::panels::people;
    use prism_city::funerals::Kind;

    #[test]
    fn players_see_what_a_cemetery_does_and_costs() {
        let mut city = City::living().ok().unwrap();
        assert!(accounts(&city).is_none());
        assert!(people::html(&city).contains("Funerals last month"));
        let width = city.world.terrain().grid.width;
        let cells = city.world.terrain().buildable.len();
        let cell = (0..cells)
            .find(|cell| {
                let (x, y) = ((cell % width) as f64, (cell / width) as f64);
                city.place_cemetery(Kind::Cemetery, x, y).is_ok()
            })
            .unwrap();
        let shown = inspect::cell(&city, cell);
        assert_eq!((shown.kind, shown.title.as_str()), ("cemetery", "Cemetery"));
        let text = shown.lines.join("\n");
        assert!(text.contains("2 hearses and 3 staff"), "{text}");
        assert!(text.contains("Graves: 600 of 600 are free"), "{text}");
        assert!(accounts(&city).unwrap().contains("$150.00"));
    }
}
