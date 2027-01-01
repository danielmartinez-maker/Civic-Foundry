//! Hotels, and what brings visitors to them.

use prism_city::city::City;
use prism_city::hotels::Interest;

use super::Inspection;
use super::controls::short_dollars;
use crate::numbers::{plain, whole};
use crate::panels::budget::plural;

/// Rounds in a month.
const ROUNDS: f64 = 5.0;

/// The hotel in a cell that has one.
pub fn hotel(city: &City, cell: usize) -> Inspection {
    let hotel = city.hotels().at(cell).expect("it has a hotel");
    let definition = hotel.kind.definition();
    let guests = hotel.guests();
    let interest = city.interest();
    let hotels = city.hotels();
    let (all, room) = (hotels.guests(), hotels.capacity());
    let state = if !city.can_be_reached(cell) {
        "No open street leads from here out of the city, so nobody comes."
    } else if interest.visitors() == 0 {
        "Nobody wants to visit now. Shops, parks, good streets, power and water bring visitors."
    } else if guests == definition.capacity {
        "It is full. Another hotel can take more visitors."
    } else {
        "There are free rooms. More shops and parks bring more visitors."
    };
    Inspection {
        kind: "hotel",
        title: definition.label.to_owned(),
        lines: vec![
            format!("Guests: {guests} of {}", definition.capacity),
            format!(
                "Within a walk: worth {} sights",
                plain(city.sights_near(cell))
            ),
            format!(
                "Room tax for the city: {} each month",
                short_dollars(f64::from(guests) * f64::from(hotels.room_tax()) * ROUNDS)
            ),
            brings(&interest),
            format!("All hotels: {all} of {room} guests"),
            state.to_owned(),
        ],
    }
}

fn brings(interest: &Interest) -> String {
    let Interest {
        shops,
        parks,
        residents,
        festival,
        matches,
        heritage,
        trades,
        comfort,
        ..
    } = *interest;
    let festival = if festival > 0.0 { ", a festival" } else { "" };
    let old = if heritage > 0.0 {
        ", protected buildings"
    } else {
        ""
    };
    let game = if matches > 0.0 { ", a match" } else { "" };
    let buyers = if trades > 0.0 {
        ", trades that the city is known for"
    } else {
        ""
    };
    format!(
        "Visitors who want to come: {} each week, for {}, {}{festival}{game}{old}{buyers} and {} residents, with streets and utilities at {}%",
        interest.visitors(),
        plural(shops, "shop", "shops"),
        plural(parks, "park", "parks"),
        whole(residents),
        whole(comfort * 100.0)
    )
}

#[cfg(test)]
mod tests {
    use prism_city::city::City;
    use prism_city::hotels::HOTELS;

    use crate::news::News;
    use crate::panels::budget;
    use crate::preview;
    use crate::scene::art::{Catalog, Kind};
    use crate::scene::sprites::Stand;
    use crate::search::search;
    use crate::tools::{TOOLS, drag};

    /// A city with a hotel in a cell near its middle.
    fn city() -> (City, usize) {
        let mut city = City::living().map_err(|it| it.0).expect("a city");
        let grid = city.world.terrain().grid;
        let mut cells: Vec<_> = (0..grid.len()).collect();
        cells.sort_by_key(|cell| {
            let (x, y) = (cell % grid.width, cell / grid.width);
            x.abs_diff(grid.width / 2) + y.abs_diff(grid.height / 2)
        });
        let tool = TOOLS.iter().find(|it| it.id == "hotel").expect("a tool");
        let build = |cell: &usize| drag(&mut city, tool, [*cell, *cell]).is_ok();
        let cell = cells.into_iter().find(build).expect("room for a hotel");
        (city, cell)
    }

    #[test]
    fn players_see_who_stays_in_a_hotel_and_why() {
        let (mut city, cell) = city();
        let text = |city: &City| super::super::cell(city, cell).lines.join("\n");
        assert!(
            text(&city).starts_with("Guests: 0 of 40\n"),
            "{}",
            text(&city)
        );
        for _ in 0..100 {
            city.step().expect("it goes on");
        }
        let guests = city.hotels().guests();
        assert!(guests > 0);
        let shown = text(&city);
        for part in [
            format!("Guests: {guests} of 40"),
            format!("Room tax for the city: ${} each month", guests * 10),
            "for 8 shops, 0 parks and".to_owned(),
            "There are free rooms.".to_owned(),
        ] {
            assert!(shown.contains(&part), "{part}: {shown}");
        }
        let cash = budget::cash_statement(&city);
        assert!(
            cash.contains(&format!("1 hotel: {guests} of 40 guests")),
            "{cash}"
        );
        assert!(
            !cash.contains("Unclassified</dt><dd>In $0.00 · Out $4"),
            "{cash}"
        );
    }

    #[test]
    fn hotels_are_found_and_their_removal_is_named() {
        let (city, cell) = city();
        let found = search(&city, &News::default(), "hotel");
        assert!(found.shown.iter().any(|it| it.title == "Hotel"));
        let bulldoze = TOOLS.iter().find(|it| it.id == "bulldoze").expect("it");
        let shown = preview::of(&city, bulldoze, [cell, cell]);
        assert!(
            format!("{shown:?}").contains("Remove hotel: free"),
            "{shown:?}"
        );
    }

    #[test]
    fn a_hotel_is_drawn_and_nothing_else_looks_like_one() {
        let (mut city, cell) = city();
        let art = Catalog::rich();
        let hotels = HOTELS.map(Kind::Hotel);
        let hotels: Vec<_> = hotels.iter().flat_map(|&it| art.of(it)).copied().collect();
        let count = |city: &City| {
            let objects = Stand {
                city,
                art: &art,
                turn: 0,
            }
            .objects();
            let objects = objects.iter();
            let shown = objects.filter(|it| {
                hotels.iter().any(|hotel| {
                    hotel.sheet == it.picture.sheet
                        && (0..4).any(|side| hotel.seen_from(side) == it.picture)
                })
            });
            shown.count()
        };
        assert_eq!(count(&city), 1);
        city.tear_down(cell).expect("a hotel");
        assert_eq!(count(&city), 0);
    }
}
