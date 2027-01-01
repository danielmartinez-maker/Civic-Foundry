//! Money that the city adds to the wages of apprentices.

use prism_city::apprentice_wages::RAISE;
use prism_city::city::City;

use super::recruiting::UNCOUNTED;
use super::rows::money;
use crate::numbers::fixed;

pub fn status(city: &City) -> String {
    if city.economy().labor_report().is_none() {
        return UNCOUNTED.to_owned();
    }
    let (usual, more) = (city.apprentices_if(false), city.apprentices_if(true));
    let price = money(RAISE * more);
    let who = format!("{} instead of {} people", fixed(more, 1), fixed(usual, 1));
    if !city.apprentice_wages().are_raised() {
        format!(
            "With {} more a month, {who} would learn a trade, for {price}.",
            money(RAISE)
        )
    } else if city.has_apprentices() {
        format!("{who} learn a trade now, and the city adds {price} a month to their wages.")
    } else {
        "The city pays for no apprentices, so there are no wages to raise.".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_how_many_more_would_learn() {
        let mut city = City::starter().ok().unwrap();
        assert_eq!(status(&city), UNCOUNTED);
        for _ in 0..50 {
            city.step().ok().unwrap();
        }
        assert!(status(&city).starts_with("With $80 more a month"));
        city.raise_apprentice_wages(true);
        assert!(status(&city).contains("no apprentices"));
        city.pay_for_apprentices(true);
        assert!(status(&city).contains("the city adds $"));
    }
}
