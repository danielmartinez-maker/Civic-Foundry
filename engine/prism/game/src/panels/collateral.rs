//! Price shocks measured against individual outstanding home loans.
use prism_city::property::mortgages::collateral::{Exposure, Portfolio};

use super::rows::{Row, rows_html};

/// Exact cents; no conversion through floating point for portfolio totals.
pub(super) fn cash(cents: i128) -> String {
    let dollars = (cents / 100).to_string();
    let mut amount = String::from("$");
    for (i, digit) in dollars.bytes().enumerate() {
        if i != 0 && (dollars.len() - i).is_multiple_of(3) {
            amount.push(',');
        }
        amount.push(char::from(digit));
    }
    format!("{amount}.{:02}", cents % 100)
}

fn group(label: &str, exposure: &Exposure) -> String {
    let valued = exposure.loans - exposure.unpriced_loans;
    let shortfall = if valued == 0 {
        "Unavailable".to_owned()
    } else {
        cash(exposure.shortfall)
    };
    let below = if valued == 0 {
        "Unavailable".to_owned()
    } else {
        format!("{} of {valued} appraised", exposure.underwater)
    };
    let rows = [
        Row::new("Outstanding principal", cash(exposure.owed)),
        Row::new(
            "Loans with appraisals",
            format!("{valued} of {}", exposure.loans),
        ),
        Row::new(
            "Balance without an appraisal",
            cash(exposure.unpriced_balance),
        ),
        Row::new("Loans owing more than their home", below),
        Row::new("Collateral shortfall", shortfall),
    ];
    format!("<h4>{label}</h4>{}", rows_html(&rows))
}

/// No predicted default or cash loss is implied by a collateral shortfall.
pub fn html(book: &Portfolio) -> String {
    if book.total.loans == 0 {
        return "<p>No outstanding residential mortgages.</p>".to_owned();
    }
    let mut text = group("Citywide", &book.total);
    for (name, band) in [
        "Lower-income borrowers",
        "Middle-income borrowers",
        "Upper-income borrowers",
    ]
    .into_iter()
    .zip(&book.bands)
    {
        if band.loans > 0 {
            text.push_str(&group(name, band));
        }
    }
    text.push_str("<p class=\"legend\">Shortfall adds the uncovered part of each appraised loan. Equity in another home cannot cover it. Unpriced loans are excluded. Borrower bands are from origination. This is not a forecast of missed payments.</p>");
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distinguishes_unknown_shortfall_from_zero() {
        let mut book = Portfolio::default();
        assert!(html(&book).contains("No outstanding"));
        book.total = Exposure {
            loans: 1,
            owed: 123456,
            unpriced_loans: 1,
            unpriced_balance: 123456,
            ..Exposure::default()
        };
        let unknown = html(&book);
        assert!(unknown.contains("Unavailable"));
        assert!(unknown.contains("$1,234.56"));
        book.total.unpriced_loans = 0;
        book.total.unpriced_balance = 0;
        assert!(!html(&book).contains("Unavailable"));
        assert_eq!(
            cash(9_007_199_254_740_992_789),
            "$90,071,992,547,409,927.89"
        );
    }
}
