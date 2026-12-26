//! How much rents may rise, and what that saves for renters.

use prism_city::city::City;
use prism_city::homes::{Address, Tenure};
use prism_city::rent_limit::{Rise, yearly};

use super::rows::money;
use crate::numbers::{fixed, whole};

/// As part of a sentence.
pub fn rule(rise: Rise) -> String {
    match rise {
        Rise::None => "may not rise".to_owned(),
        _ => format!("may rise by {}% a year", whole(yearly(rise) * 100.0)),
    }
}

pub fn status(city: &City) -> String {
    let Some(rise) = city.rent_limit().rise() else {
        return "Owners ask for what the market pays.".to_owned();
    };
    let rule = rule(rise);
    let held = city.held_rents(None);
    if held.households == 0.0 {
        return format!("Rents {rule}. The market does not ask for more now.");
    }
    format!(
        "Rents {rule}. That saves {} households {} each a month. Owners lose it, and repair less.",
        fixed(held.households, 1),
        money(held.amount / held.households)
    )
}

/// What the Inspector says of a building where the limit holds the rent down.
pub(crate) fn at(city: &City, address: Address) -> Option<String> {
    let rental = city.market().offer(address, Tenure::Renter)?;
    let less = rental.held_back;
    (less > 0.0).then(|| {
        format!(
            "Rent limit: {} a month less than the market pays",
            money(less)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_a_limit_saves() {
        let mut city = City::living().ok().unwrap();
        assert_eq!(status(&city), "Owners ask for what the market pays.");
        city.limit_rents(Some(Rise::TwoPercent));
        assert!(status(&city).starts_with("Rents may rise by 2% a year. The market"));
        for _ in 0..600 {
            city.step().unwrap();
        }
        let held = city.held_rents(None);
        let text = status(&city);
        let each = money(held.amount / held.households);
        assert!(
            text.contains(&format!("households {each} each a month")),
            "{text}"
        );
        let rentals = city.market().buildings().map(|(rental, ..)| rental);
        let held = rentals.map(|it| (it.address.cell, it.held_back));
        let (cell, less) = held.into_iter().find(|it| it.1 > 1.0).unwrap();
        let lines = crate::inspect::cell(&mut city, cell).lines.join("\n");
        assert!(
            lines.contains(&format!("Rent limit: {} a month less", money(less))),
            "{lines}"
        );
        city.limit_rents(Some(Rise::None));
        assert!(status(&city).starts_with("Rents may not rise."));
    }
}
