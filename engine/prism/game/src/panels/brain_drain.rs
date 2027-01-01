//! Graduates who leave for other cities.

use prism_city::city::City;
use prism_city::city::brain_drain::PRICE;

use super::recruiting::UNCOUNTED;
use super::rows::money;
use crate::numbers::fixed;

pub fn status(city: &City) -> String {
    if city.economy().labor_report().is_none() {
        return UNCOUNTED.to_owned();
    }
    let graduates: f64 = city.training().graduates().iter().sum();
    if graduates <= 0.0 {
        return "Nobody learned a trade or has a degree from a college yet.".to_owned();
    }
    let idle: f64 = city.graduates_without_fitting_jobs().iter().sum();
    if idle <= 0.0 {
        return "There are enough jobs for all graduates, so nobody leaves.".to_owned();
    }
    let gone = |are_paid| fixed(city.graduates_leaving(are_paid).iter().sum(), 1);
    let start = format!(
        "{} of {} graduates find no job that needs what they know.",
        fixed(idle, 1),
        fixed(graduates, 1)
    );
    let costs = money(PRICE * idle);
    if city.pays_to_stay() {
        format!(
            "{start} The city pays them {costs} a month, and about {} leave each month instead of {}.",
            gone(true),
            gone(false)
        )
    } else {
        format!(
            "{start} About {} leave each month. If the city paid them {costs} a month, about {} would.",
            gone(false),
            gone(true)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_how_many_leave_and_what_changes_that() {
        assert_eq!(status(&City::starter().ok().unwrap()), UNCOUNTED);
        let mut city = City::living().ok().unwrap();
        for _ in 0..50 {
            city.step().ok().unwrap();
        }
        assert!(status(&city).starts_with("Nobody learned a trade"));
        // By then, the first firms closed.
        while city.tick < 1_300 {
            city.step().ok().unwrap();
        }
        let mut save = serde_json::to_value(city.saved()).unwrap();
        save["training"] = serde_json::json!({ "graduates": [0, 8] });
        let mut city = City::load(save.to_string().as_bytes()).ok().unwrap();
        for _ in 0..50 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(text.contains("find no job that needs"), "{text}");
        assert!(
            text.contains(" leave each month. If the city paid"),
            "{text}"
        );
        city.pay_to_stay(true);
        let text = status(&city);
        assert!(text.contains("The city pays them $"), "{text}");
    }
}
