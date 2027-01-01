//! What becomes of a firm if its building goes.

use prism_city::city::City;
use prism_city::economy::moving::{Move, Removal};

use super::ground::position;
use crate::numbers::dollars;

fn price(there: &Move) -> String {
    let money = |cents: i64| dollars(cents as f64 / 100.0, 2);
    let price = money(there.price_cents);
    match there.help_cents {
        0 => price,
        help => format!("{price}, of which the city pays {},", money(help)),
    }
}

/// For the Inspector. `None` without an open firm.
pub fn outlook(city: &City, cell: usize) -> Option<String> {
    Some(match city.firm_removal(cell)? {
        Removal::Moves(there) => format!(
            "Without this building, the firm moves to {} for {} and keeps its workers.",
            position(city, there.to),
            price(&there)
        ),
        Removal::TooExpensive(there) => format!(
            "Without this building, the firm closes: nobody lends it the {} for a move to {}.",
            price(&there),
            position(city, there.to)
        ),
        Removal::Nowhere => {
            "Without this building, the firm closes: no building that suits it is empty.".to_owned()
        }
    })
}

/// The same in a few words, for the note beside the bulldozer.
pub fn in_short(city: &City, cell: usize) -> Option<String> {
    Some(match city.firm_removal(cell)? {
        Removal::Moves(there) => format!("its firm moves to {}", position(city, there.to)),
        Removal::TooExpensive(_) | Removal::Nowhere => "its firm closes".to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_the_city_pays_of_a_move() {
        let there = |help_cents| Move {
            to: 0,
            price_cents: 75_600,
            help_cents,
        };
        assert_eq!(price(&there(0)), "$756.00");
        let helped = price(&there(37_800));
        assert_eq!(helped, "$756.00, of which the city pays $378.00,");
    }

    use crate::preview;
    use crate::tools::TOOLS;

    /// The town with some open firms, and with what becomes of each.
    #[test]
    fn players_read_what_becomes_of_a_firm_before_they_tear_down_its_building() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..630 {
            city.step().unwrap();
        }
        let open = city.economy().firms().find(|it| it.is_open()).unwrap();
        let cell = open.cell;
        let told = outlook(&city, cell).unwrap();
        assert_eq!(
            told,
            "Without this building, the firm closes: no building that suits it is empty."
        );
        let bulldoze = TOOLS.iter().find(|it| it.id == "bulldoze").unwrap();
        let preview = preview::of(&city, bulldoze, [cell, cell]).unwrap();
        assert!(
            preview.text.contains(" building, its firm closes, "),
            "{}",
            preview.text
        );
        let home = city.buildings().on_lots().keys();
        let home = home
            .copied()
            .find(|&it| city.economy().firm_at(it).is_none());
        assert_eq!(outlook(&city, home.unwrap()), None);
    }
}
