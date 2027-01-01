//! Homes that the city builds: what they cost, who lives there, and what they earn.

use prism_city::building_types::{Definition, Intensity};
use prism_city::city::City;
use prism_city::public_homes::{HomesRefusal, Plan, homes_in, most, upkeep};

use super::controls::{option, short_dollars};
use crate::numbers::{grouped, whole};
use crate::panels::budget::plural;

fn kind_name(definition: &Definition) -> &'static str {
    match definition.intensity {
        Intensity::Low => "Houses",
        Intensity::Medium => "Row houses",
        Intensity::High => "Apartments",
    }
}

/// The form for building homes on a free lot. Empty for other cells.
pub fn form(city: &City, cell: usize) -> String {
    let plans = city.public_home_plans(cell).unwrap_or_default();
    if plans.is_empty() {
        return String::new();
    }
    let choices = plans.iter().map(|plan| {
        let kind = plan.definition;
        let label = format!(
            "{} for {} people, {}",
            kind_name(kind),
            kind.resident_capacity,
            short_dollars(plan.cost)
        );
        option(kind.id, &label, kind == plans[0].definition)
    });
    format!(
        r#"<section class="facility-renewal-editor festival-editor" data-testid="public-homes" aria-labelledby="public-homes-heading"><h4 id="public-homes-heading" tabindex="-1">City homes</h4><p id="public-homes-detail">The city can build homes here for people with low incomes. A household pays {} a month at most, and each home costs the city {} a month. Those without a home come first: {} people now.</p><label class="field-row"><span>Building</span><select data-testid="public-homes-kind">{}</select></label><button type="button" class="plate-btn" data-testid="public-homes-build" aria-describedby="public-homes-detail">Build homes</button></section>"#,
        short_dollars(most(city.public_homes().rent())),
        short_dollars(upkeep(plans[0].definition) / homes_in(plans[0].definition) as f64),
        whole(city.households().homeless()),
        choices.collect::<String>()
    )
}

/// What the player reads after ordering a building.
pub fn built(result: Result<Plan, HomesRefusal>) -> Result<String, String> {
    match result {
        Ok(plan) => Ok(format!(
            "The city builds homes for {} people for {}.",
            plan.definition.resident_capacity,
            short_dollars(plan.cost)
        )),
        Err(HomesRefusal::NoLot) => {
            Err("The city can only build homes on a lot that is zoned for homes.".to_owned())
        }
        Err(HomesRefusal::Taken) => Err("Something stands on this lot.".to_owned()),
        Err(HomesRefusal::NotAllowed) => {
            Err("The rules or the ground do not allow this building here.".to_owned())
        }
        Err(HomesRefusal::InsufficientFunds) => {
            Err("The city does not have enough money for this building.".to_owned())
        }
    }
}

/// Who owns a building, if it is the city.
pub(crate) fn owner(city: &City, cell: usize) -> Option<String> {
    let is_public = city.public_homes().is_at(cell);
    is_public.then(|| "Owner: The city. Only people with low incomes can live here.".to_owned())
}

/// What a finished building of the city earns and costs.
pub(crate) fn money(city: &City, cell: usize, definition: &Definition) -> String {
    format!(
        "Rents: {} each month · Upkeep: {} each month",
        short_dollars(city.public_rents(Some(cell)).round()),
        short_dollars(upkeep(definition))
    )
}

/// Who lives in homes of the city, for the City panel.
pub fn tenants(city: &City) -> Option<String> {
    let count = city.public_homes().list().count();
    (count > 0).then(|| {
        format!(
            "{} people in {} · rents {} · upkeep {} each month",
            whole(city.public_tenants()),
            plural(count, "building", "buildings"),
            short_dollars(city.public_rents(None).round()),
            short_dollars(city.public_homes_upkeep())
        )
    })
}

/// What tenants pay, for the Housing panel.
pub fn rent_status(city: &City) -> String {
    let rent = short_dollars(most(city.public_homes().rent()));
    match tenants(city) {
        Some(tenants) => format!("A household pays {rent} a month at most. {tenants}."),
        None => {
            format!("A household would pay {rent} a month at most. The city owns no homes yet.")
        }
    }
}

/// The line about them in the budget, if there are any.
pub fn accounts(city: &City) -> Option<String> {
    let count = city.public_homes().list().count();
    (count > 0).then(|| {
        format!(
            "{}: ${} upkeep each month, part of the operating bill. Rents in the latest settlement: ${}.",
            plural(count, "building with city homes", "buildings with city homes"),
            grouped(city.public_homes_upkeep(), 2, 2),
            grouped(city.last_settlement().public_rent_revenue, 2, 2)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::news::News;
    use crate::panels::{budget, people};
    use crate::search::search;
    use prism_city::public_homes::PublicRent;
    use prism_city::zones::ZoneKind;

    /// A town with a free lot for homes.
    fn city() -> (City, usize) {
        let mut city = City::living().ok().unwrap();
        let buildings = city.buildings().on_lots().iter();
        let mut homes = buildings.filter(|it| it.1.definition.zone == ZoneKind::Residential);
        let lot = *homes.next().expect("a home").0;
        city.tear_down(lot).unwrap();
        (city, lot)
    }

    fn with_homes() -> (City, usize) {
        let (mut city, lot) = city();
        let kind = city.public_home_plans(lot).unwrap()[0].definition.id;
        let cell = city.build_public_homes(lot, kind).unwrap().cell;
        (city, cell)
    }

    fn text(city: &City, cell: usize) -> String {
        super::super::cell(city, cell).lines.join("\n")
    }

    #[test]
    fn players_see_what_homes_cost_before_they_build() {
        let (mut city, lot) = city();
        let shown = form(&city, lot);
        let plan = city.public_home_plans(lot).unwrap()[0];
        let cost = grouped(plan.cost, 0, 0);
        let choice = format!(
            r#"<option value="residential_cottage" selected="">Houses for 10 people, ${cost}</option>"#
        );
        for part in [
            choice.as_str(),
            "pays $500 a month at most",
            "costs the city $450 a month",
        ] {
            assert!(shown.contains(part), "{part}: {shown}");
        }
        let result = built(city.build_public_homes(lot, plan.definition.id));
        let expected = format!("The city builds homes for 10 people for ${cost}.");
        assert_eq!(result, Ok(expected));
        assert_eq!(form(&city, lot), "", "it is taken");
        assert_eq!(form(&city, 0), "", "no lot");
        let result = built(city.build_public_homes(lot, plan.definition.id));
        assert_eq!(result, Err("Something stands on this lot.".to_owned()));
    }

    #[test]
    fn players_see_whose_homes_they_are_and_what_they_earn() {
        let (mut city, cell) = with_homes();
        let owner = "Owner: The city. Only people with low incomes can live here.";
        assert!(text(&city, cell).contains(owner), "{}", text(&city, cell));
        for _ in 0..200 {
            city.step().unwrap();
        }
        let shown = text(&city, cell);
        let rents = grouped(city.public_rents(Some(cell)).round(), 0, 0);
        assert_ne!(rents, "0");
        let line = format!("Rents: ${rents} each month · Upkeep: $1,800 each month");
        for part in [owner, "Asking rent: $500", &line] {
            assert!(shown.contains(part), "{part}: {shown}");
        }
        for part in ["Owner monthly cost", "Asking price", "Redevelopment"] {
            assert!(!shown.contains(part), "nobody can buy it: {shown}");
        }
        let panel = people::html(&city);
        let line = format!("{} people in 1 building", whole(city.public_tenants()));
        assert!(panel.contains(&line), "{line}: {panel}");
        assert!(!people::html(&City::living().ok().unwrap()).contains("City homes"));
    }

    #[test]
    fn players_choose_the_rent() {
        let (mut city, cell) = with_homes();
        city.set_public_rent(PublicRent::Half);
        for _ in 0..200 {
            city.step().unwrap();
        }
        assert!(text(&city, cell).contains("Asking rent: $250"));
        let shown = rent_status(&city);
        assert!(
            shown.starts_with("A household pays $250 a month at most."),
            "{shown}"
        );
        assert!(shown.contains("people in 1 building"), "{shown}");
        let (other, _) = super::tests::city();
        assert!(rent_status(&other).ends_with("The city owns no homes yet."));
    }

    #[test]
    fn the_budget_names_what_the_homes_cost_and_bring_in() {
        let (mut city, _) = with_homes();
        for _ in 0..200 {
            city.step().unwrap();
        }
        let rents = city.last_settlement().public_rent_revenue;
        assert!(rents > 0.0);
        let cash = budget::cash_statement(&city);
        let line = format!(
            "1 building with city homes: $1,800.00 upkeep each month, part of the operating bill. Rents in the latest settlement: ${}.",
            grouped(rents, 2, 2)
        );
        assert!(cash.contains(&line), "{cash}");
        assert!(
            cash.contains("$0.00 · Net $0.00 · 0 postings</dd></dl>"),
            "everything is classified: {cash}"
        );
    }

    #[test]
    fn homes_of_the_city_can_be_found() {
        let found = |city: &City| {
            let found = search(city, &News::default(), "city homes").shown;
            found.iter().any(|it| it.title == "City homes")
        };
        assert!(found(&with_homes().0));
        assert!(!found(&city().0));
    }
}
