//! Inspectors who check buildings, and what owners have to repair.

use prism_city::city::City;
use prism_city::inspections::{
    Strictness, TIME, Visits, least_condition, most_fine, visits_a_month,
};

use super::budget::plural;
use super::rows::money;
use crate::numbers::whole;

/// The choices on the page.
const VISITS: [(&str, Visits); 3] = [
    ("none", Visits::None),
    ("few", Visits::Few),
    ("many", Visits::Many),
];
const STRICTNESS: [(&str, Strictness); 3] = [
    ("lenient", Strictness::Lenient),
    ("normal", Strictness::Usual),
    ("strict", Strictness::Strict),
];

pub fn visits_of(choice: &str) -> Option<Visits> {
    VISITS.iter().find(|it| it.0 == choice).map(|it| it.1)
}

pub fn strictness_of(choice: &str) -> Option<Strictness> {
    STRICTNESS.iter().find(|it| it.0 == choice).map(|it| it.1)
}

/// How the page calls what the player chose.
pub fn choices(city: &City) -> [&'static str; 2] {
    let plan = city.inspections();
    let visits = VISITS.iter().find(|it| it.1 == plan.visits());
    let strictness = STRICTNESS.iter().find(|it| it.1 == plan.strictness());
    [
        visits.map_or("none", |it| it.0),
        strictness.map_or("normal", |it| it.0),
    ]
}

/// What inspectors do or would do, and what that costs.
pub fn status(city: &City) -> String {
    let plan = city.inspections();
    let (bad, all) = city.below_standard(plan.strictness());
    if all == 0 {
        return "There are no buildings yet.".to_owned();
    }
    let least = whole(least_condition(plan.strictness()));
    let verb = if bad == 1 { "is" } else { "are" };
    let mut text = format!("{bad} of {all} buildings {verb} in a condition below {least}%.");
    let abandoned = city.abandoned().len();
    if abandoned > 0 {
        let buildings = plural(abandoned, "building is", "buildings are");
        text += &format!(" {buildings} abandoned.");
    }
    if plan.visits() == Visits::None {
        text += &format!(
            " Inspectors could make owners repair them. They cost from {} each month.",
            money(city.inspection_cost(Visits::Few))
        );
        return text;
    }
    let count = visits_a_month(plan.visits(), all);
    text += &format!(
        " Inspectors check {} each month for {}.",
        plural(count, "building", "buildings"),
        money(city.inspection_cost(plan.visits()))
    );
    if !city.can_rebuild() {
        text += " Now they wait, as the city did not pay all its bills of last month.";
    }
    let orders = plan.orders().len();
    if orders > 0 {
        let owners = plural(orders, "owner has", "owners have");
        text += &format!(" {owners} to repair a building within {TIME} ticks.");
    }
    if plan.repaired() > 0 || plan.fined() > 0.0 {
        let repaired = usize::try_from(plan.repaired()).unwrap_or(usize::MAX);
        text += &format!(
            " So far owners repaired {} and paid {} in fines.",
            plural(repaired, "building", "buildings"),
            money(plan.fined())
        );
    }
    text
}

/// What the Inspector says of a building that has to be repaired.
pub fn at(city: &City, cell: usize) -> Option<String> {
    let building = city.standing_at(cell)?;
    let order = city.inspections().orders().get(&building.id)?;
    let fines = usize::try_from(order.fines).unwrap_or(usize::MAX);
    let paid = if fines == 0 {
        String::new()
    } else {
        format!(" It already cost {}.", plural(fines, "fine", "fines"))
    };
    Some(format!(
        "Inspectors want the owner to repair this building within {} ticks, or pay a fine of up to {}.{paid}",
        order.until.saturating_sub(city.tick),
        money(most_fine(building.gross_floor_area_m2))
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_inspectors_would_cost_and_what_they_found() {
        let mut city = City::living().ok().unwrap();
        let text = status(&city);
        assert!(
            text.contains("of 40 buildings are in a condition below 70%"),
            "{text}"
        );
        assert!(text.contains("Inspectors could make owners repair them."));
        assert_eq!(choices(&city), ["none", "normal"]);
        city.plan_inspections(Visits::Many, Strictness::Strict);
        assert_eq!(choices(&city), ["many", "strict"]);
        let text = status(&city);
        assert!(
            text.contains("Inspectors check 7 buildings each month for $420."),
            "{text}"
        );
        assert!(text.contains("below 80%"), "{text}");
    }

    #[test]
    fn the_inspector_tells_of_an_order() {
        let city = City::living().ok().unwrap();
        let cell = *city.buildings().on_lots().keys().next().unwrap();
        assert_eq!(at(&city, cell), None);
        let id = city.standing_at(cell).unwrap().id.clone();
        let mut save = serde_json::to_value(city.saved()).unwrap();
        save["inspections"] = serde_json::json!({
            "visits": "few", "orders": { id: { "until": city.tick + 40, "fines": 1 } }
        });
        let city = City::load(save.to_string().as_bytes()).ok().unwrap();
        let text = at(&city, cell).unwrap();
        assert!(
            text.contains("within 40 ticks, or pay a fine of up to $"),
            "{text}"
        );
        assert!(text.contains("It already cost 1 fine."), "{text}");
        assert!(status(&city).contains("1 owner has to repair a building"));
    }

    #[test]
    fn the_budget_knows_what_fines_are() {
        let city = City::living().ok().unwrap();
        let mut save = serde_json::to_value(city.saved()).unwrap();
        save["inspections"] = serde_json::json!({ "visits": "few", "collected": 100.0 });
        let mut city = City::load(save.to_string().as_bytes()).ok().unwrap();
        while city.conditions().settlement.fine_revenue == 0.0 {
            city.step().ok().unwrap();
        }
        let text = crate::panels::budget::cash_statement(&city);
        assert!(
            text.contains("<dt>Unclassified postings</dt><dd>In $0.00"),
            "{text}"
        );
    }

    #[test]
    fn every_choice_has_a_name() {
        for (name, visits) in VISITS {
            assert_eq!(visits_of(name), Some(visits));
        }
        for (name, strictness) in STRICTNESS {
            assert_eq!(strictness_of(name), Some(strictness));
        }
        assert_eq!((visits_of("all"), strictness_of("")), (None, None));
    }
}
