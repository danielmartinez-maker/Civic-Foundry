//! What players read about goods that are scarce in the region.

use prism_city::city::City;
use prism_domain::economy::Commodity;

use super::rows::percent;
use super::weather::ticks;

fn name(commodity: Commodity) -> &'static str {
    match commodity {
        Commodity::IndustrialInputs => "Raw materials",
        Commodity::ManufacturedGoods => "Factory goods",
        Commodity::ConsumerGoods => "Goods for shops",
    }
}

/// What firms can do about it.
fn advice(commodity: Commodity) -> &'static str {
    match commodity {
        Commodity::IndustrialInputs => {
            "No firm in the city makes them. Subsidies can keep factories open."
        }
        Commodity::ManufacturedGoods | Commodity::ConsumerGoods => {
            "This does not count for firms in the city that sell them."
        }
    }
}

/// What people know of the shortage of now or the next one. `None` if there is nothing to
/// say.
pub fn news(city: &City) -> Option<String> {
    if let Some(shortage) = city.shortage() {
        let surcharge = percent(shortage.surcharge_at(city.tick));
        let next = if city.tick < shortage.recovery {
            format!(
                "Prices start to fall in {}.",
                ticks(shortage.recovery - city.tick)
            )
        } else {
            format!(
                "Prices fall, and are as usual in {}.",
                ticks(shortage.end - city.tick)
            )
        };
        return Some(format!(
            "{} are scarce in the region and cost {surcharge} more. {next} {}",
            name(shortage.commodity),
            advice(shortage.commodity)
        ));
    }
    let shortage = city.coming_shortage()?;
    Some(format!(
        "{} will be scarce in the region in {}, and cost {} more. {}",
        name(shortage.commodity),
        ticks(shortage.start - city.tick),
        percent(shortage.surcharge),
        advice(shortage.commodity)
    ))
}

/// What goods from the region cost.
pub fn status(city: &City) -> String {
    let usual = || "Goods from the region cost as much as usual.".to_owned();
    news(city).unwrap_or_else(usual)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_of_shortages_before_and_while_they_last() {
        let mut city = City::living().ok().unwrap();
        assert_eq!(
            status(&city),
            "Goods from the region cost as much as usual."
        );
        while city.coming_shortage().is_none() {
            city.tick += 1;
        }
        let shortage = city.coming_shortage().unwrap();
        let text = status(&city);
        assert!(text.contains("scarce in the region in 50 ticks"), "{text}");
        city.tick = shortage.start;
        let text = news(&city).unwrap();
        let price = format!("cost {} more", percent(shortage.surcharge));
        assert!(
            text.contains(&price) && text.contains("start to fall"),
            "{text}"
        );
        city.tick = shortage.end - 1;
        let text = news(&city).unwrap();
        assert!(text.contains("as usual in 1 tick."), "{text}");
        city.tick = shortage.end;
        assert_eq!(news(&city), None);
    }
}
