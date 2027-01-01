//! What insurance against floods costs and covers.

use prism_city::city::City;
use prism_city::flood_insurance::{Cover, WAIT, share};

use super::rows::money;
use super::weather::ticks;
use crate::numbers::whole;

/// How much of the damage it covers.
fn part(cover: Cover) -> String {
    match cover {
        Cover::Half => format!("{}% of", whole(share(cover) * 100.0)),
        Cover::None | Cover::Full => "all".to_owned(),
    }
}

pub fn status(city: &City) -> String {
    let insurance = city.flood_insurance();
    let price = |cover| money(city.flood_premium(cover));
    let mut text = Vec::new();
    if insurance.has_lapsed() {
        text.push("The insurance ended because the city did not pay all its bills.".to_owned());
    }
    let now = insurance.in_force();
    if now != Cover::None {
        text.push(format!(
            "Insurers repair {} the damage of floods for {} a month.",
            part(now),
            price(now)
        ));
    }
    if let Some((cover, tick)) = insurance.coming() {
        text.push(format!(
            "In {}, insurers cover {} the damage for {} a month.",
            ticks(tick - city.tick),
            part(cover),
            price(cover)
        ));
    }
    if insurance.chosen() == Cover::None {
        text.push(if city.is_by_water() {
            format!(
                "Insurers would repair buildings after floods, half of the damage for {} a month or all for {}. Cover begins {} after you choose it.",
                price(Cover::Half),
                price(Cover::Full),
                ticks(WAIT)
            )
        } else {
            "There is no river or lake here to insure against.".to_owned()
        });
    }
    match insurance.claims() {
        0 => {}
        1 => text.push("1 building waits for repairs.".to_owned()),
        many => text.push(format!("{many} buildings wait for repairs.")),
    }
    text.join(" ")
}

/// What the Inspector says of a building that insurers still have to repair.
pub fn at(city: &City, cell: usize) -> Option<String> {
    let building = city.standing_at(cell)?;
    city.flood_insurance().claim(&building.id)?;
    let when = if city.flood().is_some() {
        "once the flood is over"
    } else {
        "now, bit by bit"
    };
    Some(format!("Insurers repair the damage of the flood {when}."))
}

/// What players read after they chose.
pub fn chosen(city: &City) -> String {
    let insurance = city.flood_insurance();
    let cover = match insurance.chosen() {
        Cover::None => return "Buildings are not insured against floods.".to_owned(),
        Cover::Half => "half of the damage of floods",
        Cover::Full => "all damage of floods",
    };
    match insurance.coming() {
        Some((_, tick)) => {
            format!("Insurers will cover {cover} in {} ticks.", tick - city.tick)
        }
        None => format!("Insurers cover {cover}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_cover_costs_and_when_it_begins() {
        let mut city = City::mountain_valley().ok().unwrap();
        let text = status(&city);
        assert!(text.starts_with("Insurers would repair"), "{text}");
        assert!(text.ends_with("Cover begins 150 ticks after you choose it."));
        city.insure_against_floods(Cover::Half);
        for _ in 0..10 {
            city.step().unwrap();
        }
        let text = status(&city);
        assert!(
            text.starts_with("In 140 ticks, insurers cover 50% of the damage for $0 a month."),
            "{text}"
        );
        while city.tick < 150 {
            city.step().unwrap();
        }
        let text = status(&city);
        assert!(
            text.starts_with("Insurers repair 50% of the damage of floods for $"),
            "{text}"
        );
        city.insure_against_floods(Cover::Full);
        let text = status(&city);
        assert!(
            text.contains("In 150 ticks, insurers cover all the damage"),
            "{text}"
        );
        let dry = City::starter().ok().unwrap();
        assert!(status(&dry).contains("no river or lake"));
    }
}
