//! What a city can do that has no money left.

use prism_city::city::City;
use prism_city::rescue::{
    ANGER, Condition, EMERGENCY_MONTHS, FORGIVEN, LOST_VOTERS, NO_LENDERS, RESERVE_MONTHS,
    RescueRefusal, SERVICE_CEILING, TAX_FLOOR,
};

use super::elections::months;
use super::escape;
use crate::numbers::{dollars, plain};

/// More months of money than this do not worry anybody.
const LONG: f64 = 60.0;

fn money(value: f64) -> String {
    dollars(value, 0)
}

fn percent(share: f64) -> String {
    plain((share * 100.0).round()) + "%"
}

fn count(months: f64) -> String {
    match months.floor() {
        0.0 => "less than a month".to_owned(),
        1.0 => "1 month".to_owned(),
        many => format!("{} months", plain(many)),
    }
}

/// How the city stands.
fn standing(city: &City) -> String {
    let short = city.rescue().short_months();
    if city.rescue().is_emergency() {
        return format!(
            "Financial emergency. The city could not pay all its bills for {short} months in a row. Services get worse until it can."
        );
    }
    if short > 0 {
        let last = if short == 1 {
            "last month".to_owned()
        } else {
            format!("for {short} months in a row")
        };
        return format!(
            "The city could not pay all its bills {last}. After {EMERGENCY_MONTHS} such months, the region offers help."
        );
    }
    let loss = -city.last_settlement().net_recurring_balance;
    match city.months_of_money() {
        None => {
            "The city does not lose money. If it cannot pay its bills for months, the region helps."
                .to_owned()
        }
        Some(left) if left > LONG => format!(
            "The city loses {} a month, but it has money for years.",
            money(loss)
        ),
        Some(left) => format!(
            "The city loses {} a month. Its money lasts for {}.",
            money(loss),
            count(left)
        ),
    }
}

/// What the city owes the region, and what the region wants.
fn debt(city: &City) -> Option<String> {
    let loan = city.rescue().loan()?;
    let wish = match loan.condition {
        Condition::Taxes => format!("taxes are at least {}", percent(TAX_FLOOR)),
        Condition::Services => format!(
            "no department gets more than {} of its usual budget",
            percent(SERVICE_CEILING / 100.0)
        ),
    };
    Some(format!(
        "The city owes the region {} of {}. Until it has paid that back, {wish} and there are no new bonds. The region takes a part of all cash above {} months of bills, unless the city loses money.",
        money(loan.owed),
        money(loan.granted),
        plain(RESERVE_MONTHS)
    ))
}

/// What is left of a default.
fn aftermath(city: &City) -> Option<String> {
    let until = city.rescue().no_lenders_until(city.tick)?;
    let anger = city.rescue().anger_until(city.tick);
    let anger = anger.map_or(String::new(), |until| {
        format!(
            " Voters hold it against you for {}.",
            months(until - city.tick)
        )
    });
    Some(format!(
        "The city did not pay all its bonds back. Nobody lends to it for {}.{anger}",
        months(until - city.tick)
    ))
}

pub fn why_not(city: &City, refusal: RescueRefusal) -> String {
    match refusal {
        RescueRefusal::NoEmergency => format!(
            "This is only for a city that could not pay its bills for {EMERGENCY_MONTHS} months in a row."
        ),
        RescueRefusal::TooSoon(until) => {
            format!("This is possible again in {}.", months(until - city.tick))
        }
        RescueRefusal::NoBonds => "The city has no bonds.".to_owned(),
        RescueRefusal::TooMuch => {
            "The city owes the region too much already. Raise taxes or close services.".to_owned()
        }
        RescueRefusal::NoLoan => "The city owes the region nothing.".to_owned(),
        RescueRefusal::InsufficientFunds => {
            "The city does not have enough cash to pay the region back.".to_owned()
        }
    }
}

fn paragraph(text: &str) -> String {
    format!("<p>{}</p>", escape(text))
}

fn button(action: &str, label: &str) -> String {
    format!(
        r#"<button class="action-btn ghost" type="button" data-action="{action}">{}</button>"#,
        escape(label)
    )
}

/// The state of the city's money, and what the mayor can do in an emergency.
pub fn html(city: &City) -> String {
    let mut html = format!(r#"<p role="status">{}</p>"#, escape(&standing(city)));
    if let Some(debt) = debt(city) {
        html += &paragraph(&debt);
        let owed = city.rescue().loan().map_or(0.0, |it| it.owed);
        if owed <= city.treasury.balance() {
            html += &button("repay-rescue", &format!("Pay {} back now", money(owed)));
        }
    }
    if let Some(aftermath) = aftermath(city) {
        html += &paragraph(&aftermath);
    }
    if !city.rescue().is_emergency() {
        return html;
    }
    html += &match city.rescue_offer() {
        Ok(amount) => {
            let text = format!(
                "The region lends {} without interest. Until it is paid back, there are no new bonds, and you choose what else the region wants: taxes of at least {}, or no more than {} of the usual budget for each department.",
                money(amount),
                percent(TAX_FLOOR),
                percent(SERVICE_CEILING / 100.0)
            );
            paragraph(&text)
                + &button(
                    "accept-rescue",
                    &format!("Take {} from the region and raise taxes", money(amount)),
                )
                + &button(
                    "accept-rescue-saving",
                    &format!(
                        "Take {} from the region and save on services",
                        money(amount)
                    ),
                )
        }
        Err(refusal) => paragraph(&format!(
            "Money from the region: {}",
            why_not(city, refusal)
        )),
    };
    html += &match city.default_relief() {
        Ok(relief) => {
            let text = format!(
                "The city can also refuse to pay {} of its bonds back. Then nobody lends to it for {}, and about {} of voters turn against you for {}.",
                percent(FORGIVEN),
                months(NO_LENDERS),
                percent(LOST_VOTERS),
                months(ANGER)
            );
            paragraph(&text)
                + &button(
                    "default-on-bonds",
                    &format!("Refuse to pay {}", money(relief)),
                )
        }
        Err(RescueRefusal::NoBonds) => String::new(),
        Err(refusal) => paragraph(&format!(
            "Refusing to pay bonds: {}",
            why_not(city, refusal)
        )),
    };
    html
}

/// For the list of alerts, if there is an emergency.
pub fn news(city: &City) -> Option<String> {
    city.rescue().is_emergency().then(|| {
        "The city has no money left and cannot pay its bills. The Budget panel shows what helps."
            .to_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alerts::alerts;
    use crate::panels::{bonds, elections};
    use prism_city::bonds::BondRefusal;
    use prism_city::taxes::TaxRefusal;
    use prism_domain::compat::city_save::ByZone;

    fn months_later(city: &mut City, count: u32) {
        for _ in 0..50 * count {
            city.step().unwrap();
        }
    }

    /// A city with a bond that lost all its money, after so many months.
    fn broke(count: u32) -> City {
        let mut city = City::living().ok().unwrap();
        months_later(&mut city, 2);
        city.issue_bond(50_000.0, 60).unwrap();
        city.set_taxes(ByZone::default()).unwrap();
        let mut save = serde_json::to_value(city.saved()).unwrap();
        save["treasury"]["balance"] = 0.0.into();
        save["treasury"]["transactions"] = serde_json::Value::Array(Vec::new());
        let mut city = City::load(&serde_json::to_vec(&save).unwrap())
            .ok()
            .unwrap();
        months_later(&mut city, count);
        city
    }

    fn is_told(city: &City) -> bool {
        alerts(city).iter().any(|it| it.name == "emergency")
    }

    #[test]
    fn players_see_trouble_coming() {
        let mut city = City::living().ok().unwrap();
        months_later(&mut city, 2);
        city.set_taxes(ByZone::default()).unwrap();
        months_later(&mut city, 1);
        assert!(
            html(&city).contains("The city loses $2,4"),
            "{}",
            html(&city)
        );
        let city = broke(1);
        let text = html(&city);
        assert!(text.contains("all its bills last month. After 3"), "{text}");
        assert!(!text.contains("<button") && !is_told(&city));
    }

    #[test]
    fn an_emergency_shows_two_ways_out_and_what_they_cost() {
        let mut city = broke(3);
        assert!(is_told(&city));
        let text = html(&city);
        assert!(text.contains("Financial emergency"), "{text}");
        assert!(text.contains("Take $25,000 from the region"), "{text}");
        assert!(
            text.contains("Then nobody lends to it for 48 months, and about 10% of voters"),
            "{text}"
        );
        city.default_on_bonds().unwrap();
        let text = html(&city);
        assert!(
            text.contains(
                "Nobody lends to it for 48 months. Voters hold it against you for 24 months."
            ),
            "{text}"
        );
        assert!(
            text.contains("Refusing to pay bonds: This is possible again in 48 months."),
            "{text}"
        );
        city.accept_rescue(Condition::Taxes).unwrap();
        assert!(!is_told(&city));
        let text = html(&city);
        assert!(
            text.contains("owes the region $25,000 of $25,000"),
            "{text}"
        );
        assert!(text.contains("Pay $25,000 back now"), "{text}");
    }

    #[test]
    fn players_read_how_much_services_get_at_most() {
        let mut city = broke(3);
        assert!(html(&city).contains("Take $25,000 from the region and save on services"));
        city.accept_rescue(Condition::Services).unwrap();
        let text = html(&city);
        let wish =
            "no department gets more than 75% of its usual budget and there are no new bonds";
        assert!(text.contains(wish), "{text}");
    }

    #[test]
    fn players_learn_why_taxes_and_bonds_are_refused() {
        let mut city = broke(3);
        city.accept_rescue(Condition::Taxes).unwrap();
        assert_eq!(city.set_taxes(ByZone::default()), Err(TaxRefusal::Region));
        let text = elections::why_not_taxed(&city, TaxRefusal::Region);
        assert!(text.contains("region") && text.contains("12%"), "{text}");
        assert!(bonds::why_not(&city, BondRefusal::Region).contains("region"));
        assert!(bonds::why_not(&city, BondRefusal::Defaulted).contains("not pay"));
    }
}
