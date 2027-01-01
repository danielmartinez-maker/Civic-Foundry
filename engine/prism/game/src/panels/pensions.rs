//! What the city promised to those who work for it, and what that will cost.

use prism_city::city::City;

use super::rows::{money, percent};

pub fn status(city: &City) -> String {
    let pensions = city.pensions();
    let is_promised = pensions.is_promised();
    let month = city.forecast_pensions(true);
    let mut text = if is_promised {
        format!(
            "Wages are {} lower each month. Staff earn {} for later in that time.",
            money(month.saved),
            money(month.earned)
        )
    } else {
        format!(
            "Staff earn no pensions. With them, wages would be {} lower each month, and staff would earn {} for later.",
            money(month.saved),
            money(month.earned)
        )
    };
    if pensions.owed() <= 0.0 {
        return text;
    }
    let month = city.forecast_pensions(is_promised);
    text += &format!(
        " The city owes {} for past work. The fund has {}, which is {} of it. Next month, those who retired get {}, of which {} come from the budget.",
        money(pensions.owed()),
        money(pensions.fund()),
        percent(f64::min(1.0, pensions.fund() / pensions.owed())),
        money(month.from_fund + month.from_budget),
        money(month.from_budget)
    );
    if month.set_aside > 0.0 {
        text += &format!(" The budget puts {} into the fund.", money(month.set_aside));
    }
    let as_debt = pensions.as_debt();
    if as_debt > 0.0 {
        text += &format!(
            " Lenders count {} of what is missing in the fund as debt, so the city can borrow that much less, and new bonds cost more.",
            money(as_debt)
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use prism_city::pensions::SetAside;

    #[test]
    fn players_read_what_they_promise_and_owe() {
        let mut city = City::living().ok().unwrap();
        let text = status(&city);
        assert!(text.starts_with("Staff earn no pensions."), "{text}");
        assert!(!text.contains("owes"));
        city.promise_pensions(true);
        city.save_for_pensions(SetAside::Half);
        for _ in 0..60 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(text.starts_with("Wages are $"), "{text}");
        assert!(text.contains("which is 50% of it."), "{text}");
        assert!(text.contains(" into the fund."), "{text}");
        assert!(text.contains("Lenders count $"), "{text}");
    }
}
