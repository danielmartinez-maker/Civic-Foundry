//! Player-facing descriptions of actual road construction spending.

use std::borrow::Cow;

use prism_city::city::City;
use prism_city::treasury::AppropriationRefusal;
use prism_domain::compat::city_save::MAX_ROAD_APPROPRIATION_CENTS;

use crate::numbers::dollars;

pub const INVALID_INPUT: &str = "Enter an amount from 0 to 100000000 with at most two decimal places, or leave it blank for no limit.";

/// Parse whole cents without rounding extra precision or allowing a number exponent.
pub fn parse_limit(text: &str) -> Result<Option<u64>, &'static str> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    if whole.is_empty()
        || !whole.bytes().all(|digit| digit.is_ascii_digit())
        || fraction.len() > 2
        || !fraction.bytes().all(|digit| digit.is_ascii_digit())
    {
        return Err(INVALID_INPUT);
    }
    let whole: u64 = whole.parse().map_err(|_| INVALID_INPUT)?;
    let fraction = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<u64>().map_err(|_| INVALID_INPUT)? * 10,
        _ => fraction.parse().map_err(|_| INVALID_INPUT)?,
    };
    whole
        .checked_mul(100)
        .and_then(|cents| cents.checked_add(fraction))
        .filter(|&cents| cents <= MAX_ROAD_APPROPRIATION_CENTS)
        .map(Some)
        .ok_or(INVALID_INPUT)
}

pub fn choice(city: &City) -> String {
    city.road_appropriation().map_or_else(String::new, |cap| {
        let cents = cap.limit_cents;
        format!("{}.{:02}", cents / 100, cents % 100)
    })
}

pub fn status(city: &City) -> Cow<'static, str> {
    let Some(cap) = city.road_appropriation() else {
        return "No limit. New roads and bridges still need cash in the Treasury.".into();
    };
    let amount = |cents| dollars(cents as f64 / 100.0, 2);
    let locked = if cap.spent_cents > 0 {
        " The limit is locked until then."
    } else {
        ""
    };
    format!(
        "{} limit; {} paid; {} left. Renews at tick {}.{locked}",
        amount(cap.limit_cents),
        amount(cap.spent_cents),
        amount(cap.remaining_cents()),
        cap.renews_at,
    )
    .into()
}

pub fn why_not(why: AppropriationRefusal) -> &'static str {
    match why {
        AppropriationRefusal::InvalidLimit => INVALID_INPUT,
        AppropriationRefusal::CurrentMonthLocked => {
            "The city has charged work to this limit. Change it next month."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_input_is_exact_and_blank_is_distinct_from_zero() {
        for (typed, cents) in [
            ("", None),
            ("0", Some(0)),
            (" 12.9 ", Some(1290)),
            ("23.04", Some(2304)),
            ("100000000.00", Some(MAX_ROAD_APPROPRIATION_CENTS)),
        ] {
            assert_eq!(parse_limit(typed), Ok(cents));
        }
        for typed in ["-1", "+1", "0.001", "1e2", "a", "..", "100000000.01"] {
            assert_eq!(parse_limit(typed), Err(INVALID_INPUT));
        }
    }
}
