//! The stadium: its matches, its club and what a ticket costs.

use std::cmp::Ordering;

use prism_city::city::City;
use prism_city::stadium::{LABEL, Match, NoSuchPrice, OPERATING_COST, PLACES, PRICES, Stadium};

use super::Inspection;
use super::controls::{option, short_dollars};
use crate::numbers::grouped;
use crate::panels::budget::plural;
use crate::panels::elections::months;

/// The stadium in a cell that has it.
pub fn stadium(city: &City, stadium: &Stadium) -> Inspection {
    let mut lines = vec![
        format!(
            "Next match: in {}",
            months(stadium.next_open_match(city.tick) - city.tick)
        ),
        format!("Room for {} people", grouped(PLACES, 0, 0)),
        format!("Upkeep: {} each month", short_dollars(OPERATING_COST)),
    ];
    if !stadium.is_open_at(city.tick)
        && let Some(until) = stadium.commissioning_until()
    {
        lines.push(format!("Stadium commissioning until tick {until}. No matches, trips or ticket income while closed."));
    }
    lines.extend(stadium.matches().last().map(went));
    lines.push(form(stadium.matches()));
    if !city.can_be_reached(stadium.cell()) {
        lines.push("No open street leads from here out of the city.".to_owned());
    }
    Inspection {
        kind: "stadium",
        title: LABEL.to_owned(),
        lines,
    }
}

fn went(it: &Match) -> String {
    let [club, guests] = it.goals;
    let people = match it.people {
        1 => "1 person".to_owned(),
        people => format!("{} people", grouped(people.into(), 0, 0)),
    };
    format!("Last match: {club}–{guests}, with {people}")
}

/// How the club did lately.
fn form(matches: &[Match]) -> String {
    let [won, drew, lost] = [Ordering::Greater, Ordering::Equal, Ordering::Less].map(|wanted| {
        let games = matches.iter().map(|it| it.goals[0].cmp(&it.goals[1]));
        games.filter(|it| *it == wanted).count()
    });
    match (matches.len(), won, drew) {
        (0, ..) => "The club has not played here yet.".to_owned(),
        (1, 1, _) => "The club won its first match here.".to_owned(),
        (1, _, 1) => "The club drew its first match here.".to_owned(),
        (1, ..) => "The club lost its first match here.".to_owned(),
        (count, ..) => format!(
            "The club won {won}, drew {drew} and lost {lost} of its last {count} matches here."
        ),
    }
}

/// The form for the price of a ticket. Empty for other cells.
pub fn tickets(city: &City, cell: usize) -> String {
    let Some(stadium) = city.stadium().filter(|it| it.cell() == cell) else {
        return String::new();
    };
    if !stadium.is_open_at(city.tick)
        && let Some(until) = stadium.commissioning_until()
    {
        return format!(
            r#"<section data-testid="stadium" aria-labelledby="stadium-heading"><h4 id="stadium-heading" tabindex="-1">Commissioning</h4><p>Closed until tick {until}. No match tickets during commissioning; upkeep continues.</p></section>"#
        );
    }
    let prices = PRICES.map(|price| {
        let people = city.match_forecast(price).unwrap_or(0.0).round();
        let label = format!(
            "${price}: about {} people, {}",
            grouped(people, 0, 0),
            short_dollars(people * f64::from(price))
        );
        option(&price.to_string(), &label, price == stadium.price())
    });
    format!(
        r#"<section class="facility-renewal-editor festival-editor" data-testid="stadium" aria-labelledby="stadium-heading"><h4 id="stadium-heading" tabindex="-1">Tickets</h4><p id="stadium-detail">Residents and guests of hotels come if a street leads here. More come if the club wins, and fewer if tickets cost more. In the month before a match, it brings more visitors to hotels.</p><label class="field-row"><span>Ticket</span><select data-testid="stadium-price">{}</select></label><button type="button" class="plate-btn" data-testid="stadium-set-price" aria-describedby="stadium-detail">Set price</button></section>"#,
        prices.concat()
    )
}

/// What the player reads after changing the price.
pub fn priced(price: u32, result: Result<(), NoSuchPrice>) -> Result<String, String> {
    match result {
        Ok(()) => Ok(format!("A ticket costs ${price} now.")),
        Err(NoSuchPrice) => Err("That price is not possible.".to_owned()),
    }
}

/// The line about it in the budget, if there is one.
pub fn accounts(city: &City) -> Option<String> {
    let stadium = city.stadium()?;
    let last = stadium.matches().last().map(|it| {
        let people = plural(it.people as usize, "person", "people");
        format!(" {people} came to the last match.")
    });
    Some(format!(
        "Stadium: ${OPERATING_COST:.2} upkeep each month, part of the operating bill.{}",
        last.unwrap_or_default()
    ))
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
    use crate::tools::{TOOLS, drag};

    /// A city with a stadium near its middle.
    fn city() -> (City, usize) {
        let mut city = City::living().ok().unwrap();
        let grid = city.world.terrain().grid;
        let mut cells: Vec<_> = (0..grid.len()).collect();
        cells.sort_by_key(|cell| {
            let (x, y) = (cell % grid.width, cell / grid.width);
            x.abs_diff(grid.width / 2) + y.abs_diff(grid.height / 2)
        });
        let tool = TOOLS.iter().find(|it| it.id == "stadium").expect("a tool");
        let build = |cell: &usize| drag(&mut city, tool, [*cell, *cell]).is_ok();
        let cell = cells.into_iter().find(build).expect("room for a stadium");
        (city, cell)
    }

    fn run_to(city: &mut City, tick: u64) {
        while city.tick < tick {
            city.step().unwrap();
        }
    }

    fn text(city: &City, cell: usize) -> String {
        super::super::cell(city, cell).lines.join("\n")
    }

    #[test]
    fn players_follow_the_club_from_match_to_match() {
        let (mut city, cell) = city();
        run_to(&mut city, 150);
        let shown = text(&city, cell);
        for part in [
            "Next match: in 1 month",
            "Room for 1,200 people",
            "Upkeep: $500 each month",
            "The club has not played here yet.",
        ] {
            assert!(shown.contains(part), "{part}: {shown}");
        }
        run_to(&mut city, 200);
        let [game] = *city.stadium().unwrap().matches() else {
            panic!("one match");
        };
        let shown = text(&city, cell);
        let last = format!(
            "Last match: {}–{}, with {} people",
            game.goals[0], game.goals[1], game.people
        );
        assert!(shown.contains(&last), "{shown}");
        let done = match game.goals[0].cmp(&game.goals[1]) {
            Ordering::Greater => "won",
            Ordering::Equal => "drew",
            Ordering::Less => "lost",
        };
        let first = format!("The club {done} its first match here.");
        assert!(shown.contains(&first), "{first}: {shown}");
        run_to(&mut city, 800);
        let matches = city.stadium().unwrap().matches();
        let count = |is: fn(&u8, &u8) -> bool| {
            let games = matches.iter();
            games.filter(|it| is(&it.goals[0], &it.goals[1])).count()
        };
        let form = format!(
            "The club won {}, drew {} and lost {} of its last 4 matches here.",
            count(u8::gt),
            count(u8::eq),
            count(u8::lt)
        );
        let shown = text(&city, cell);
        assert!(shown.contains(&form), "{form}: {shown}");
    }

    #[test]
    fn players_see_what_each_price_brings_before_they_change_it() {
        let (mut city, cell) = city();
        let form = tickets(&city, cell);
        for price in PRICES {
            let people = city.match_forecast(price).unwrap().round();
            let income = short_dollars(people * f64::from(price));
            let chosen = if price == 20 { r#" selected="""# } else { "" };
            let choice = format!(
                r#"<option value="{price}"{chosen}>${price}: about {people} people, {income}</option>"#
            );
            assert!(form.contains(&choice), "{choice} is not in {form}");
        }
        assert_eq!(tickets(&city, 0), "", "elsewhere");
        let result = priced(30, city.set_match_price(30));
        assert_eq!(result, Ok("A ticket costs $30 now.".to_owned()));
        assert!(tickets(&city, cell).contains(r#"<option value="30" selected="""#));
        let result = priced(31, city.set_match_price(31));
        assert_eq!(result, Err("That price is not possible.".to_owned()));
    }

    #[test]
    fn the_budget_names_what_the_stadium_costs_and_earns() {
        let (mut city, _) = city();
        run_to(&mut city, 200);
        let people = city.stadium().unwrap().matches()[0].people;
        let cash = budget::cash_statement(&city);
        let line = format!(
            "Stadium: $500.00 upkeep each month, part of the operating bill. {people} people came to the last match."
        );
        assert!(cash.contains(&line), "{cash}");
        assert!(
            cash.contains("$0.00 · Net $0.00 · 0 postings</dd></dl>"),
            "everything is classified: {cash}"
        );
    }

    #[test]
    fn a_city_has_one_stadium_that_is_found_and_whose_removal_is_named() {
        let (mut city, cell) = city();
        let found = search(&city, &News::default(), "stadium");
        let places = found.shown.iter().filter(|it| it.title == "Stadium");
        assert!(places.count() >= 1);
        let before = City::living().ok().unwrap();
        let tool = TOOLS.iter().find(|it| it.id == "stadium").expect("a tool");
        let shown = preview::of(&before, tool, [cell, cell]).unwrap();
        let people = city.match_forecast(20).unwrap().round();
        let expected = format!("Stadium, about {people} people would come now: $120,000");
        assert_eq!(shown.text, expected);
        let bulldoze = TOOLS.iter().find(|it| it.id == "bulldoze").expect("it");
        let shown = format!("{:?}", preview::of(&city, bulldoze, [cell, cell]));
        assert!(shown.contains("Remove stadium: free"), "{shown}");
        let width = city.world.terrain().grid.width;
        let free = (0..city.world.terrain().grid.len())
            .find(|&cell| {
                let kind = prism_city::parks::ParkKind::PocketPark;
                let (x, y) = ((cell % width) as f64, (cell / width) as f64);
                city.clone().place_park(kind, x, y).is_ok()
            })
            .unwrap();
        let refused = drag(&mut city, tool, [free, free]);
        assert!(
            format!("{refused:?}").contains("the city has one already"),
            "{refused:?}"
        );
    }

    #[test]
    fn a_stadium_is_drawn_and_stands_on_level_ground() {
        let (mut city, cell) = city();
        let art = Catalog::rich();
        let count = |city: &City| {
            let stand = Stand {
                city,
                art: &art,
                turn: 0,
            };
            let sheet = art.of(Kind::Stadium)[0].sheet;
            let objects = stand.objects();
            objects
                .iter()
                .filter(|it| it.picture.sheet == sheet)
                .count()
        };
        assert_eq!(count(&city), 1);
        let plain = Catalog::new();
        let stand = Stand {
            city: &city,
            art: &plain,
            turn: 0,
        };
        assert!(!stand.objects().is_empty(), "also without its picture");
        city.tear_down(cell).unwrap();
        assert_eq!(count(&city), 0);
    }

    #[test]
    fn people_on_their_way_to_a_match_are_not_shopping() {
        let (mut city, cell) = city();
        run_to(&mut city, 200);
        let journeys = city.street_journeys().iter();
        let there: Vec<_> = journeys.filter(|it| it.destination == cell).collect();
        assert!(!there.is_empty());
        let errand = crate::streets::errand(&city, there[0].purpose, cell);
        assert_eq!(errand, "match");
    }
}
