//! What counselors do and cost.

use prism_city::city::City;
use prism_city::counselors::{COST_PER_HEAD, COUNSELORS_HELP};

use super::rows::{integer, money, percent};

pub fn status(city: &City) -> String {
    let (with, without) = (city.stress_if(true), city.stress_if(false));
    if without.households <= 0.0 {
        return "Nobody lives here yet.".to_owned();
    }
    let (reached, cost) = (
        integer(city.reached_by_counselors()),
        money(city.counselors_cost()),
    );
    let (with, without) = (percent(with.share()), percent(without.share()));
    let counselors = city.counselors();
    if counselors.is_paid() {
        return format!(
            "Counselors reach {reached} residents and cost {cost} a month. {with} of the households are under stress, and without counselors it would be {without}. Not paid yet: {}.",
            money(counselors.owed())
        );
    }
    format!(
        "{without} of the households are under stress. Counselors would reach {reached} residents and lower that to {with}. They would cost {cost} a month, ${COST_PER_HEAD:.2} for each resident they reach."
    )
}

/// What the player reads after a choice.
pub fn chosen(is_paid: bool) -> String {
    if is_paid {
        format!(
            "Counselors now take away up to {} of what weighs on people near clinics.",
            percent(COUNSELORS_HELP)
        )
    } else {
        "The city no longer pays counselors.".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_counselors_change() {
        let empty = City::starter().ok().unwrap();
        assert_eq!(status(&empty), "Nobody lives here yet.");
        let mut city = City::living().ok().unwrap();
        for _ in 0..900 {
            city.step().ok().unwrap();
        }
        let offer = status(&city);
        assert!(
            offer.contains("Counselors would reach ")
                && offer.ends_with("$0.40 for each resident they reach.")
        );
        city.pay_counselors(true);
        let now = status(&city);
        assert!(now.contains("without counselors it would be "), "{now}");
        assert!(chosen(true).contains("up to 20%"));
    }
}
