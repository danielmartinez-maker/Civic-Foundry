//! Purchase terms for a selected manufacturer's equipment, read from the city.

use crate::numbers::grouped;
use prism_city::economy::equipment::{
    EQUIPMENT_MAX_GAIN_PERCENT, EQUIPMENT_SHIFTS, EquipmentRefusal, EquipmentReview,
};

pub fn html(review: &EquipmentReview) -> String {
    let body = match review {
        EquipmentReview::Installed { shifts } => {
            let gain = f64::from(EQUIPMENT_MAX_GAIN_PERCENT) * f64::from(*shifts)
                / f64::from(EQUIPMENT_SHIFTS);
            let gain = grouped(gain, 0, 2);
            format!(
                r#"<p data-testid="firm-equipment-installed">Installed: +{gain}% rated output. Productive shifts remaining: {shifts} of {EQUIPMENT_SHIFTS}.</p><p>Temporary tooling wears only when the firm makes goods. Base equipment is maintained separately.</p>"#
            )
        }
        EquipmentReview::Purchase(quote) => {
            let price = grouped(quote.price_cents as f64 / 100.0, 2, 2);
            let reserve = grouped(quote.reserve_cents as f64 / 100.0, 2, 2);
            let purchase = match quote.refusal {
                Some(refusal) => format!("<p>{}</p>", refused(refusal)),
                None => r#"<button type="button" class="action-btn" data-testid="firm-equipment-purchase" aria-describedby="firm-equipment-terms">Buy equipment with firm cash</button>"#.to_owned(),
            };
            format!(
                r#"<p id="firm-equipment-terms">Costs ${price} from this firm's cash. Keeps ${reserve} in base payroll reserve. Starts at +{EQUIPMENT_MAX_GAIN_PERCENT}% rated output and wears over {EQUIPMENT_SHIFTS} productive shifts. Temporary tooling does not replace base equipment. No city funds.</p>{purchase}"#
            )
        }
    };
    format!(
        r#"<section aria-labelledby="firm-equipment-heading"><h4 id="firm-equipment-heading" tabindex="-1">Factory equipment</h4>{body}</section>"#
    )
}

pub fn refused(refusal: EquipmentRefusal) -> &'static str {
    match refusal {
        EquipmentRefusal::NotAvailable => "That manufacturer is no longer available.",
        EquipmentRefusal::AlreadyInstalled => {
            "Finish using the installed equipment before replacing it."
        }
        EquipmentRefusal::TermsChanged => {
            "The equipment price or payroll reserve changed. Check the new terms."
        }
        EquipmentRefusal::CashReserve => "The firm cannot pay and keep its base payroll reserve.",
        EquipmentRefusal::AccountingLimit => {
            "The sector or regional accounting limit prevents another equipment purchase."
        }
    }
}

pub fn private_research(city: &prism_city::city::City, cell: usize) -> String {
    use prism_city::research::Effort;
    if city.training().college().is_none()
        || city.research().effort() == Effort::None
        || city.economy().firm_equipment_at(cell).is_none()
    {
        return String::new();
    }
    let detail = match city.private_research_quote(cell) {
        Ok(quote) => {
            let price = grouped(quote.fee_cents as f64 / 100.0, 2, 2);
            let reserve = grouped(quote.reserve_cents as f64 / 100.0, 2, 2);
            let gain = grouped(quote.gain * 100.0, 3, 3);
            format!(
                r#"<p>Staffed workers counted: {}. Firm pays ${price}, retaining ${reserve} for payroll. Gain: {gain} percentage points of existing research knowledge. No city funds or private patent.</p><button type="button" class="action-btn" data-testid="private-research-contract" data-firm="{}" data-staff="{}" data-fee="{}" data-gain="{}">Sponsor college research</button>"#,
                quote.staff,
                crate::panels::escape(&quote.firm_id),
                quote.staff,
                quote.fee_cents,
                quote.gain
            )
        }
        Err(reason) => format!("<p>{}</p>", private_research_refused(reason)),
    };
    format!(
        r#"<section data-testid="private-research" aria-labelledby="private-research-heading"><h4 id="private-research-heading" tabindex="-1">Private research contract</h4>{detail}</section>"#
    )
}

pub fn private_research_refused(
    reason: prism_city::research::PrivateResearchRefusal,
) -> &'static str {
    use prism_city::research::PrivateResearchRefusal::*;
    match reason {
        NoCollege => "There is no college to sponsor.",
        NoManufacturer => "Only an operating manufacturer with filled jobs can sponsor research.",
        CashReserve => "The firm cannot pay and keep its payroll reserve.",
        AccountingLimit => "The accounting limit prevents another research payment.",
        NotFunded => "Fund the college's research first.",
        AlreadyThisMonth => "A manufacturer has already sponsored research this month.",
        NoGap => "No eligible research gain remains at this effort.",
        ChangedQuote => "The research terms changed. Review the current quote.",
    }
}
