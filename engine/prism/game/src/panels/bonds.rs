//! What the city owes, and what it could borrow.

use prism_city::bonds::{
    BondRefusal, Extension, ExtensionRefusal, LEAST, MOST_BONDS, Refinancing, RefinancingRefusal,
    RepayRefusal,
};
use prism_city::city::City;

use super::escape;
use crate::numbers::dollars;

fn money(value: f64) -> String {
    dollars(value, 0)
}

/// With two digits.
fn percent(rate: f64) -> String {
    format!("{:.2}%", rate * 100.0)
}

fn years(months: u32) -> String {
    format!("{} years", months / 12)
}

fn room(city: &City) -> f64 {
    f64::max(0.0, most(city) - city.bonds().owed())
}

fn most(city: &City) -> f64 {
    city.debt_limit()
}

/// What the city owes altogether.
pub fn status(city: &City) -> String {
    let unpaid = city.conditions().settlement.unpaid_debt_service;
    let owed = city.bonds().owed();
    let mut text = if owed == 0.0 {
        format!(
            "No debt. Lenders trust the city with {}.",
            money(most(city))
        )
    } else {
        format!(
            "Owed: {} of at most {}. Due next month: {}.",
            money(owed),
            money(most(city)),
            money(city.bonds().payment())
        )
    };
    if unpaid > 0.0 {
        text += &format!(
            " Last month {} was not paid. It was added to the debt.",
            money(unpaid)
        );
    }
    text
}

/// What a new bond would cost, or why there is none.
pub fn offer(city: &City, amount: f64, months: u32) -> Result<String, String> {
    match city.bond_offer(amount, months) {
        Ok(it) => Ok(format!(
            "{} each year. {} each month for {}, {} in all.",
            percent(it.rate),
            money(it.payment),
            years(months),
            money(it.payment * f64::from(months))
        )),
        Err(refusal) => Err(why_not(city, refusal)),
    }
}

/// Why lenders refuse.
pub fn why_not(city: &City, refusal: BondRefusal) -> String {
    match refusal {
        BondRefusal::Amount => format!("Borrow whole dollars, at least {}.", money(LEAST)),
        BondRefusal::Council => "The council allows no new debt until the next election, because the mayor lost the last one. Voters can allow it in a referendum, see the City panel.".to_owned(),
        BondRefusal::Region => {
            "The region allows no new bonds until the city has paid it back.".to_owned()
        }
        BondRefusal::Defaulted => {
            "Nobody lends to a city that did not pay its last bonds back.".to_owned()
        }
        BondRefusal::Term => "No lender offers this term.".to_owned(),
        BondRefusal::Limit => format!(
            "Lenders offer {} more at most. More income raises the limit{}.",
            money(room(city).floor()),
            if city.pensions().as_debt() > 0.0 {
                ", and so does money for the pensions of staff"
            } else {
                ""
            }
        ),
        BondRefusal::MissedPayments => {
            "Nobody lends to a city that did not pay all its bills last month.".to_owned()
        }
        BondRefusal::TooMany => {
            format!("The city has {MOST_BONDS} bonds already. Repay one first.")
        }
    }
}

pub fn why_not_repaid(refusal: RepayRefusal) -> &'static str {
    match refusal {
        RepayRefusal::NoBond => "This bond is paid back already.",
        RepayRefusal::InsufficientFunds => "The city does not have enough cash to repay this bond.",
    }
}

/// What a lower rate for a bond would cost and bring.
fn cheaper(it: &Refinancing) -> String {
    format!(
        "Lenders would take {} now, for a fee of {}. That saves {} in all.",
        percent(it.rate),
        money(it.fee),
        money(it.saved)
    )
}

/// What the player reads after the rate of a bond is lower.
pub fn refinanced(number: u32, it: &Refinancing) -> String {
    let (rate, saved) = (percent(it.rate), money(it.saved));
    format!("Bond {number} costs {rate} a year now. That saves {saved} in all.")
}

pub fn why_not_refinanced(city: &City, refusal: RefinancingRefusal) -> String {
    match refusal {
        RefinancingRefusal::NoBond => why_not_repaid(RepayRefusal::NoBond).to_owned(),
        RefinancingRefusal::Lenders(refusal) => why_not(city, refusal),
        RefinancingRefusal::NotCheaper => "A new rate would save less than its fee.".to_owned(),
        RefinancingRefusal::InsufficientFunds => {
            "The city does not have enough cash for the fee.".to_owned()
        }
    }
}

/// What more time for a bond would cost and bring.
fn longer(it: &Extension) -> String {
    // A much lower rate can make up for the longer time.
    let in_all = if it.more < 0.0 {
        format!("saves {}", money(-it.more))
    } else {
        format!("costs {} more", money(it.more))
    };
    format!(
        "Over {} at {}, the city would pay {} each month, for a fee of {}. That {in_all} in all.",
        years(it.months),
        percent(it.rate),
        money(it.payment),
        money(it.fee)
    )
}

/// What the player reads after a bond has more time.
pub fn extended(number: u32, it: &Extension) -> String {
    let (years, payment) = (years(it.months), money(it.payment));
    format!("Bond {number} runs for {years} from now on, with {payment} each month.")
}

pub fn why_not_extended(city: &City, refusal: ExtensionRefusal) -> String {
    match refusal {
        ExtensionRefusal::NoBond => why_not_repaid(RepayRefusal::NoBond).to_owned(),
        ExtensionRefusal::Lenders(refusal) => why_not(city, refusal),
        ExtensionRefusal::Longest => "No bond can run for longer.".to_owned(),
        ExtensionRefusal::NotLower => {
            "The city would not pay less each month, as lenders want more interest now.".to_owned()
        }
        ExtensionRefusal::InsufficientFunds => {
            "The city does not have enough cash for the fee.".to_owned()
        }
    }
}

/// The bonds, each with a button to repay it, one for a lower rate if that saves money, and
/// one for more time if lenders would give it.
pub fn list(city: &City) -> String {
    let rows = city.bonds().list().iter().map(|it| {
        let text = format!(
            "Bond {}: {} of {} owed at {}. {} each month, {} left.",
            it.number,
            money(it.balance),
            money(it.principal),
            percent(it.rate),
            money(it.payment()),
            match it.months_left {
                1 => "1 month".to_owned(),
                months => format!("{months} months"),
            }
        );
        let button = format!(
            r#"<button class="action-btn ghost" type="button" data-action="repay-bond" data-bond="{}">Repay {} now</button>"#,
            it.number,
            money(it.balance)
        );
        let refinancing = city.refinancing(it.number).map(|offer| {
            format!(
                r#" {} <button class="action-btn ghost" type="button" data-action="refinance-bond" data-bond="{}">Lower the rate of bond {}</button>"#,
                escape(&cheaper(&offer)),
                it.number,
                it.number
            )
        });
        let refinancing = refinancing.unwrap_or_default();
        let extension = city.bond_extension(it.number).map(|offer| {
            format!(
                r#" {} <button class="action-btn ghost" type="button" data-action="extend-bond" data-bond="{}">Give bond {} more time</button>"#,
                escape(&longer(&offer)),
                it.number,
                it.number
            )
        });
        let extension = extension.unwrap_or_default();
        format!("<li>{} {button}{refinancing}{extension}</li>", escape(&text))
    });
    let rows: String = rows.collect();
    if rows.is_empty() {
        rows
    } else {
        format!("<ul>{rows}</ul>")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_see_what_the_city_owes_and_what_more_would_cost() {
        let mut city = City::living().ok().expect("a city");
        assert!(status(&city).starts_with("No debt."));
        assert_eq!(list(&city), "");
        let quote = offer(&city, 24_000.0, 24).expect("an offer");
        assert!(quote.contains("each month for 2 years"), "{quote}");
        let refused = offer(&city, 1e9, 24).expect_err("too much");
        assert!(refused.starts_with("Lenders offer $"), "{refused}");

        city.issue_bond(24_000.0, 24).expect("a bond");
        assert!(status(&city).starts_with("Owed: $24,000 of at most $"));
        let html = list(&city);
        assert!(
            html.contains("Bond 1: $24,000 of $24,000 owed at "),
            "{html}"
        );
        assert!(html.contains("24 months left."), "{html}");
        assert!(html.contains(r#"data-bond="1""#), "{html}");
    }

    #[test]
    fn players_see_when_a_lower_rate_saves_money() {
        let mut city = City::living().ok().expect("a city");
        city.issue_bond(25_000.0, 24).expect("a bond");
        city.issue_bond(25_000.0, 60).expect("another");
        assert!(!list(&city).contains("refinance-bond"));
        let refused = city.refinance(2).expect_err("no gain");
        let why = why_not_refinanced(&city, refused);
        assert_eq!(why, "A new rate would save less than its fee.");
        city.repay_bond(1).expect("enough cash");
        let html = list(&city);
        assert!(html.contains("for a fee of $250. That saves $"), "{html}");
        assert!(html.contains("Lower the rate of bond 2"), "{html}");
        let offer = city.refinance(2).expect("a lower rate");
        let told = refinanced(2, &offer);
        assert!(told.starts_with("Bond 2 costs "), "{told}");
        assert!(!list(&city).contains("refinance-bond"));
        assert!(list(&city).contains("Over 10 years at "));
        let offer = city.extend_bond(2).expect("more time");
        let told = extended(2, &offer);
        assert!(told.starts_with("Bond 2 runs for 10 years"), "{told}");
        let refused = city.extend_bond(2).expect_err("the longest");
        let why = why_not_extended(&city, refused);
        assert_eq!(why, "No bond can run for longer.");
        assert!(!list(&city).contains("extend-bond"));
    }
}
