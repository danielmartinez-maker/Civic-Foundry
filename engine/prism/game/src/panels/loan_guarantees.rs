//! The loans of new firms that the city vouches for.

use prism_city::city::City;
use prism_city::loan_guarantees::loan;
use prism_domain::economy::FirmKind;

use super::rows::money;

pub fn status(city: &City) -> String {
    let guarantees = city.loan_guarantees();
    let loans = guarantees.loans().len();
    let firms = if loans == 1 { "firm" } else { "firms" };
    let mut text = if guarantees.is_offered() {
        format!("The city vouches for the debts of new firms, {loans} {firms} now.")
    } else if loans > 0 {
        format!("The city vouches for no more new firms, but still for {loans} {firms}.")
    } else {
        let shop = money(loan(FirmKind::RetailLocal));
        let factory = money(loan(FirmKind::LightManufacturing));
        format!(
            "The city vouches for nobody. Most firms that fail do so in their first years, when banks lend them nothing more. If the city vouched for up to {shop} of the debts of each new shop, and {factory} of a factory, banks would lend them more."
        )
    };
    if loans > 0 {
        let risk = money(city.loans_at_risk());
        text += &format!(" If all of them failed now, it would pay {risk}.");
    }
    if guarantees.paid() > 0.0 {
        let paid = money(guarantees.paid());
        text += &format!(" It paid {paid} so far for firms that failed.");
    }
    text
}

/// What the player reads after a choice.
pub fn chosen(is_offered: bool) -> &'static str {
    if is_offered {
        "The city vouches for the debts of new firms."
    } else {
        "The city vouches for no more new firms."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_loans_could_cost() {
        let mut city = City::living().ok().unwrap();
        let text = status(&city);
        assert!(
            text.contains("up to $160 of the debts of each new shop, and $280 of a factory"),
            "{text}"
        );
        city.vouch_for_loans(true);
        while city.loan_guarantees().loans().is_empty() {
            city.step().ok().unwrap();
            assert!(city.tick < 5000);
        }
        let text = status(&city);
        assert!(
            text.contains("If all of them failed now, it would pay $"),
            "{text}"
        );
        city.vouch_for_loans(false);
        assert!(status(&city).contains("but still for"));
        assert_ne!(chosen(true), chosen(false));
    }
}
