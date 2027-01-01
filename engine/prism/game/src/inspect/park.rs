//! Parks, and what they are worth to a home.

use prism_city::city::City;
use prism_city::lots::CELL_METERS;

use super::Inspection;
use super::controls::short_dollars;
use crate::numbers::{plain, whole};

/// The park in a cell that has one.
pub fn park(city: &City, cell: usize) -> Inspection {
    let access = city.park_access();
    let mut parks = access.list().iter();
    let park = parks.find(|it| it.cell == cell).expect("it has a park");
    let definition = park.kind.definition();
    let is_crowded = park.visitors > definition.capacity;
    let state = if park.visitors == 0.0 {
        "Nobody lives within a walk yet. Zone homes along the streets nearby."
    } else if is_crowded {
        "Crowded, so it is worth less to each visitor. Build another park nearby."
    } else {
        "There is room for more people."
    };
    Inspection {
        kind: "park",
        title: definition.label.to_owned(),
        lines: vec![
            format!(
                "Visitors: {} of {} people it has room for{}",
                whole(park.visitors),
                plain(definition.capacity),
                from_hotels(park.guests)
            ),
            format!(
                "Walking distance: up to {} m along streets",
                whole(definition.reach as f64 * CELL_METERS)
            ),
            format!(
                "Worth to homes nearby: {}% of {}% at best",
                whole(park.worth * 100.0),
                whole(definition.worth * 100.0)
            ),
            format!(
                "Upkeep: {} each month",
                short_dollars(definition.operating_cost)
            ),
            format!(
                "Upkeep paid: {}%",
                whole(city.services().payment_ratio() * 100.0)
            ),
            format!(
                "Condition: {}%",
                whole((1.0 - city.parks().wear(cell)) * 100.0)
            ),
            state.to_owned(),
        ],
    }
}

/// Those who do not live here.
fn from_hotels(guests: f64) -> String {
    if guests >= 0.5 {
        format!(", {} from hotels", whole(guests))
    } else {
        String::new()
    }
}

/// Making a park as good as new.
pub fn renewal(city: &City, cell: usize) -> String {
    let row = if let Some(worn) = city.parks().worn_at(cell) {
        let is_poor = worn.cost > city.treasury.balance();
        let warning = if is_poor { " Insufficient funds." } else { "" };
        let disabled = if is_poor { " disabled" } else { "" };
        format!(
            r#"<p id="park-renew-detail">New paths, lawns and benches. The price goes up as the park wears down.{warning}</p><button type="button" class="plate-btn" data-testid="park-renew" aria-describedby="park-renew-detail"{disabled}>Renew for {}</button>"#,
            short_dollars(worn.cost)
        )
    } else {
        "<p>Weather and visitors wear the park down. It can be renewed at 80% condition or below.</p>"
            .to_owned()
    };
    format!(
        r#"<section class="facility-renewal-editor" aria-labelledby="park-care-heading"><h4 id="park-care-heading" tabindex="-1">Renewal</h4>{row}</section>"#
    )
}

/// What someone who lives in a cell has of parks.
pub fn nearby(city: &City, cell: usize) -> String {
    let access = city.park_access();
    let near = access.parks_near(city.streets(), cell);
    if near.is_empty() {
        return "Parks: none within a walk".to_owned();
    }
    let names: Vec<_> = near.iter().map(|it| it.kind.definition().label).collect();
    format!(
        "Parks: {} within a walk ({}), worth {}%",
        near.len(),
        names.join(", "),
        whole(access.worth_at(city.streets(), cell) * 100.0)
    )
}

#[cfg(test)]
mod tests {
    use prism_city::city::City;

    use crate::overlays::{Overlay, ServiceView, View};
    use crate::panels::budget;
    use crate::scene::art::{Catalog, Kind};
    use crate::scene::sprites::Stand;
    use crate::tools::{TOOLS, drag};
    use prism_city::parks::PARKS;
    use prism_city::zones::ZoneKind;

    /// A city that people live in, and a free cell beside a street that some of them can
    /// walk to.
    fn city() -> (City, usize) {
        let city = City::living().ok().expect("a city");
        let sites = city.sites();
        let homes = sites
            .iter()
            .filter(|it| it.definition.zone == ZoneKind::Residential);
        let grid = city.world.terrain().grid;
        let roads = homes.flat_map(|it| grid.sides(it.cell).collect::<Vec<_>>());
        let roads = roads.filter(|&it| city.roads().cells()[it].is_some());
        let mut sides = roads.flat_map(|it| {
            let along = grid.sides(it).collect::<Vec<_>>();
            let along = along.into_iter().flat_map(|it| grid.sides(it));
            along.collect::<Vec<_>>()
        });
        let park = TOOLS.iter().find(|it| it.id == "park-pocket").expect("it");
        let free = sides.find(|&cell| {
            let mut other = City::load(&serde_json::to_vec(&city.saved()).expect("JSON"))
                .expect("the same city");
            drag(&mut other, park, [cell, cell]).is_ok()
        });
        let free = free.expect("room for a park");
        (city, free)
    }

    #[test]
    fn players_see_who_comes_from_hotels() {
        assert_eq!(super::from_hotels(0.0), "");
        assert_eq!(super::from_hotels(41.6), ", 42 from hotels");
    }

    #[test]
    fn players_see_what_a_park_does() {
        let (mut city, cell) = city();
        let overlay = |city: &City| Overlay::of(city, View::Service(ServiceView::Parks));
        assert!(overlay(&city).legend.starts_with("No parks."));
        assert!(!budget::cash_statement(&city).contains("upkeep each month"));

        let park = TOOLS.iter().find(|it| it.id == "park-pocket").expect("it");
        let done = drag(&mut city, park, [cell, cell]);
        assert_eq!(done.as_deref(), Ok("Pocket park placed."));
        let shown = super::super::cell(&city, cell).text();
        assert!(
            shown.starts_with("park\nPocket Park\nVisitors: "),
            "{shown}"
        );
        assert!(shown.contains("Upkeep: $30 each month"), "{shown}");
        let marks = overlay(&city).marks;
        assert!(marks.iter().any(|it| it.label.ends_with("/120")));
        assert!(marks.iter().any(|it| it.label == "0%"));
        assert!(budget::cash_statement(&city).contains("1 park: $30.00 upkeep each month"));

        let served = city.sites().into_iter().find(|it| {
            let near = city.park_access().parks_near(city.streets(), it.cell);
            it.definition.zone == ZoneKind::Residential && !near.is_empty()
        });
        let served = served.expect("a home nearby").cell;
        let home = super::super::cell(&city, served).text();
        assert!(
            home.contains("Parks: 1 within a walk (Pocket Park)"),
            "{home}"
        );
    }

    #[test]
    fn players_read_how_worn_a_park_is_and_what_renewing_it_costs() {
        let (mut city, cell) = city();
        let park = TOOLS.iter().find(|it| it.id == "park-pocket").expect("it");
        drag(&mut city, park, [cell, cell]).expect("a park");
        let shown = super::super::cell(&city, cell).text();
        assert!(shown.contains("Condition: 100%"), "{shown}");
        assert!(!super::renewal(&city, cell).contains("<button"));
        let mut save = serde_json::to_value(city.saved()).expect("JSON");
        save["parks"][0]["wear"] = 0.5.into();
        let city = City::load(save.to_string().as_bytes()).expect("a worn park");
        let shown = super::super::cell(&city, cell).text();
        assert!(shown.contains("Condition: 50%"), "{shown}");
        let html = super::renewal(&city, cell);
        assert!(html.contains("Renew for $1,200</button>"), "{html}");
    }

    #[test]
    fn a_park_is_drawn_and_nothing_else_looks_like_one() {
        let (mut city, cell) = city();
        let art = Catalog::rich();
        let parks = PARKS.map(Kind::Park);
        let parks: Vec<_> = parks.iter().flat_map(|&it| art.of(it)).copied().collect();
        assert_eq!(parks.len(), 15);
        let drawn = |city: &City| {
            let stand = Stand {
                city,
                art: &art,
                turn: 0,
            };
            let objects = stand.objects().into_iter();
            objects
                .filter(|it| parks.contains(&it.picture))
                .map(|it| it.key)
                .collect::<Vec<_>>()
        };
        assert!(drawn(&city).is_empty());
        let court = TOOLS.iter().find(|it| it.id == "park-court").expect("it");
        drag(&mut city, court, [cell, cell]).expect("room for a park");
        let width = city.world.terrain().grid.width;
        let name = format!("park:{},{}", cell % width, cell / width);
        assert_eq!(drawn(&city), [name.into()]);
    }
}
