//! Medicines for those with an illness that stays, and what they do.

use prism_city::city::City;
use prism_city::long_illness::{MEDICINES_PRICE, Patients};

use super::rows::{money, number, percent};

fn controlled(patients: &Patients) -> String {
    percent(if patients.ill > 0.0 {
        patients.controlled / patients.ill
    } else {
        0.0
    })
}

pub fn status(city: &City) -> String {
    let ((without, visits), (with, fewer)) = (city.patients_with(false), city.patients_with(true));
    if with.ill <= 0.0 {
        return format!("Medicines cost ${MEDICINES_PRICE:.0} a month for each of the ill.");
    }
    let cost = money(city.medicines_cost());
    let effect = format!(
        "{} of the ill have it under control instead of {}, and doctors have {} fewer patients",
        controlled(&with),
        controlled(&without),
        number(visits - fewer)
    );
    if city.long_illness().has_medicines() {
        format!("The city pays for medicines: {effect}. That costs {cost} a month.")
    } else {
        format!("If the city pays for medicines, {effect}. That would cost {cost} a month.")
    }
}

/// What the player reads after a choice.
pub fn chosen(are_paid: bool) -> &'static str {
    if are_paid {
        "The city pays for medicines from now on."
    } else {
        "The ill pay for their medicines themselves again."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_medicines_do_and_cost() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..100 {
            city.step().ok().unwrap();
        }
        assert!(status(&city).starts_with("If the city pays for medicines, "));
        city.pay_medicines(true);
        let text = status(&city);
        assert!(text.contains("under control instead of"), "{text}");
        assert!(text.contains("That costs $"), "{text}");
        assert_ne!(chosen(true), chosen(false));
    }
}
