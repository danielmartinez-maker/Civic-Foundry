//! Terms of a municipal covenant, from the city's rent owner.

use prism_city::rent_limit::{Covenant, CovenantQuote, CovenantRefusal, TERMS};

use crate::numbers::grouped;

fn dollars(cents: i64) -> String {
    grouped(cents as f64 / 100.0, 2, 2)
}

fn section(body: String) -> String {
    format!(
        r#"<section aria-labelledby="rental-covenant-heading"><h4 id="rental-covenant-heading" tabindex="-1">Municipal rental covenant</h4>{body}</section>"#
    )
}

pub fn active(terms: Covenant) -> String {
    let cap = dollars(terms.cap_cents());
    section(format!(
        r#"<p data-testid="rental-covenant-status">Active: up to ${cap} gross rent per rental home each month for {} bills. Ends at the normal reappraisal on tick {}.</p><p>Market rents and the citywide limit may be lower. Renter aid still follows the actual rent. Renewal is offered only after the term ends.</p>"#,
        terms.months,
        terms.expires_at()
    ))
}

pub fn offer(quote: CovenantQuote) -> String {
    let gross = dollars(quote.gross_cents);
    let cap = dollars(quote.cap_cents());
    let options: String = TERMS
        .into_iter()
        .map(|months| format!(r#"<option value="{months}">{months} months</option>"#))
        .collect();
    section(format!(
        r#"<p id="rental-covenant-terms">Current gross rent ${gross}; municipal covenant ceiling ${cap} per rental home. The first covered bill is at tick {}. No subsidy or city expenditure. Applies to this building's rented homes and ends after the chosen term.</p><label for="rental-covenant-term">Covenant term</label><select id="rental-covenant-term">{options}</select><button type="button" class="action-btn" data-testid="apply-rental-covenant" aria-describedby="rental-covenant-terms">Apply rental covenant</button>"#,
        quote.first_bill
    ))
}

pub fn refused(reason: CovenantRefusal) -> &'static str {
    match reason {
        CovenantRefusal::NotPrivateRental => "That private rental is no longer available.",
        CovenantRefusal::AlreadyActive => "The current covenant still binds this building.",
        CovenantRefusal::TermsChanged => {
            "The building, current gross rent or first bill changed. Read the new terms."
        }
        CovenantRefusal::InvalidTerm => "Choose one of the stated covenant terms.",
        CovenantRefusal::CalendarEnded => "The city calendar cannot accept this term.",
    }
}
