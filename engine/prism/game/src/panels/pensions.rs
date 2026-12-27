//! What the city promised to those who work for it, and what that will cost.

use prism_city::city::City;
use prism_city::pensions::SetAside;

use super::rows::{money, percent};

/// The names of the choices.
pub const CHOICES: [(SetAside, &str); 3] = [
    (SetAside::Nothing, "nothing"),
    (SetAside::Half, "half"),
    (SetAside::All, "all"),
];

pub fn choice(set_aside: SetAside) -> &'static str {
    CHOICES
        .iter()
        .find(|it| it.0 == set_aside)
        .map_or("nothing", |it| it.1)
}

pub fn of_choice(name: &str) -> Option<SetAside> {
    CHOICES.iter().find(|it| it.1 == name).map(|it| it.0)
}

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
    text
}

#[cfg(test)]
mod tests {
    use super::*;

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
        for (it, name) in CHOICES {
            assert_eq!((choice(it), of_choice(name)), (name, Some(it)));
        }
        assert_eq!(of_choice("some"), None);
    }
}
