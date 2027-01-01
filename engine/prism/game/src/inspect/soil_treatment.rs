//! The treatment control quotes the city's actual stock and cash, never changes it.

use prism_city::city::City;
use prism_city::city::soil_treatment::Refusal;

use crate::numbers::fixed;
use crate::panels::rows::money;

pub fn refused(reason: Refusal) -> &'static str {
    match reason {
        Refusal::OutsideMap => "The selected site is outside the city.",
        Refusal::Clean => "There is no sewage dirt to treat.",
        Refusal::Wet => "Treatment is unavailable on water or flooded land.",
        Refusal::Occupied => "Treatment is unavailable on occupied or zoned land, including roads.",
        Refusal::SurveyedLand => {
            "Treatment is unavailable on land overlapping a surveyed parcel or standing building."
        }
        Refusal::Changed => "The sewage dirt has changed. Read the updated quote before treating.",
        Refusal::InsufficientFunds => "The city cannot pay the treatment fee.",
    }
}

pub fn controls(city: &City, cell: usize) -> String {
    if city.soil().at(cell) == 0.0 {
        return String::new();
    }
    let detail = match city.quote_soil_treatment(cell) {
        Ok(quote) => {
            let (disabled, reason) = if city.can_pay(quote.cost) {
                ("", "")
            } else {
                (" disabled", "<p>The city cannot pay the treatment fee.</p>")
            };
            format!(
                r#"<p>Existing sewage dirt: {}% → {}%. Removal: {} percentage points. Fee: {} for one treatment.</p><p>Only sewage dirt is removed. Another spill can contaminate the site again.</p>{reason}<button type="button" data-testid="treat-soil" data-before="{}"{disabled}>Treat soil</button>"#,
                fixed(quote.before * 100.0, 1),
                fixed(quote.after * 100.0, 1),
                fixed(quote.removed * 100.0, 1),
                money(quote.cost),
                quote.before
            )
        }
        Err(reason) => format!("<p>{}</p>", refused(reason)),
    };
    format!(
        r#"<section data-testid="soil-treatment"><h4 id="soil-treatment-heading" tabindex="-1">Municipal soil treatment</h4>{detail}</section>"#
    )
}
