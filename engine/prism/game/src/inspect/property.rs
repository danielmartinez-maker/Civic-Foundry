//! Who wants to build in a place, and the loans of those who live there.

use prism_city::city::City;
use prism_city::city::building::Decision;
use prism_city::city::insight::Contest;
use prism_city::property::construction::Refusal;
use prism_city::property::displacement::Block;
use prism_city::property::mortgages::{LoanOffer, LoanRefusal, NoOffer};
use prism_city::property::permits::Stage;
use prism_domain::js_math::round;

use crate::numbers::{dollars, fixed, grouped};
use crate::panels::escape;
use crate::panels::finance::{company_label, crew_fit_label};

const BIDS_SHOWN: usize = 8;

fn paragraph(text: impl AsRef<str>) -> String {
    format!("<p>{}</p>", escape(text.as_ref()))
}

/// The last auction of the place in a cell. `parcel` is one that the player looks at.
pub fn auction(city: &City, cell: usize, parcel: Option<&str>) -> String {
    let contest = city.contest_at(cell, parcel);
    let stake = contest.as_ref().and_then(|it| it.stake);
    let stake = stake.map(|(developer, building)| {
        paragraph(format!("Live commitment: {developer} · {}", building.id))
    });
    let last = match (contest, city.auction().tick) {
        (Some(contest), Some(tick)) => last_auction(city, &contest, tick),
        _ => paragraph("No auction evidence yet. Recent bids are not retained after loading."),
    };
    format!(
        r#"<details data-testid="development-auction"><summary>Developer competition</summary><div>{}{last}</div></details>"#,
        stake.unwrap_or_default()
    )
}

fn last_auction(city: &City, contest: &Contest, tick: u64) -> String {
    let bids = &contest.bids;
    let mut html = paragraph(format!("Last auction: tick {tick} · {} bids", bids.len()));
    if let Some((award, decision)) = contest.award {
        html += &paragraph(format!(
            "Tentative winner: {} · {}",
            award.developer_id, award.definition.id
        ));
        html += &paragraph(format!("Admission: {}", admission(decision)));
        if *decision == Decision::Cleared && contest.stake.is_none() {
            html += &paragraph("No current commitment for this auction site.");
        }
    }
    if bids.is_empty() {
        return html;
    }
    let shown = bids.iter().take(BIDS_SHOWN).map(|bid| {
        let line = format!(
            "{} · {} · expected return {}% · equity ${}",
            city.developers().bidder(bid),
            city.bid_for(bid).id,
            fixed(bid.expected_return * 100.0, 1),
            grouped(round(bid.required_equity), 0, 0)
        );
        format!("<li>{}</li>", escape(&line))
    });
    html += &format!("<ol>{}</ol>", shown.collect::<String>());
    if bids.len() > BIDS_SHOWN {
        html += &paragraph("Showing the first eight ranked bids.");
    }
    html
}

fn admission(decision: &Decision) -> &'static str {
    match decision {
        Decision::Displacement(Block::RelocationCapacity) => "displacement · relocation capacity",
        Decision::Displacement(Block::LowerIncomeProtection) => {
            "displacement · lower income protection"
        }
        Decision::Displacement(Block::NetLossOfHomes) => "displacement · net loss of homes",
        Decision::Permit(Stage::Concept) => "permit · concept",
        Decision::Permit(Stage::Zoning) => "permit · zoning",
        Decision::Permit(Stage::Variance) => "permit · variance",
        Decision::Permit(Stage::PlanningReview) => "permit · planning review",
        Decision::Permit(Stage::Permit) => "permit · permit",
        Decision::Permit(Stage::Financing) => "permit · financing",
        Decision::Financing(Refusal::NoContractor) => "financing · no contractor",
        Decision::Financing(Refusal::NoLender) => "financing · no lender",
        Decision::Financing(Refusal::NoEquity) => "financing · no equity",
        Decision::Cleared => "cleared · Permit and funding cleared.",
    }
}

/// Shows actual demand for the latest tentative winner or top-ranked bid. A newly loaded
/// city has no previous auction, so it cannot have a candidate forecast.
pub fn crew_fit(city: &City, cell: usize, parcel: Option<&str>) -> String {
    let describe = || {
        let tick = city.auction().tick?;
        let contest = city.contest_at(cell, parcel)?;
        let (bid, label) = if let Some((award, _)) = contest.award {
            (&award.bid, "Tentative winner")
        } else {
            (*contest.bids.first()?, "Top-ranked bid")
        };
        let crews = city.bid_crew_demand(bid)?;
        let crew = if crews == 1 { "crew" } else { "crews" };
        let loans = &city.property().construction;
        let mut html = paragraph(format!(
            "{label} needs {crews} {crew} from one contractor. Candidate from auction tick {tick}."
        ));
        if let Some((award, decision)) = contest.award {
            if *decision == Decision::Cleared {
                html += &paragraph(
                    "The winning project was admitted; its own booking is not counted as a new request.",
                );
                if let Some(project) = loans.project(&award.award_id) {
                    let status = if project.completion_tick > city.tick as i64 {
                        "scheduled crew release at"
                    } else {
                        "crew reservation ended at"
                    };
                    html += &paragraph(format!(
                        "{}: {} crews; {status} tick {}.",
                        company_label(project.contractor),
                        project.crews,
                        project.completion_tick
                    ));
                } else {
                    html += &paragraph("No active booking remains for this award.");
                }
                return Some(html);
            }
            html += &paragraph(format!("Auction admission: {}.", admission(decision)));
        }
        let calendar = loans.crew_calendar(city.tick as i64);
        html += &paragraph(format!(
            "Earliest crew fit using today's bookings: {}.",
            crew_fit_label(&calendar, crews)
        ));
        html += &paragraph(
            "This forecast does not clear permits or financing and is not a scheduled start.",
        );
        Some(html)
    };
    let body = describe().unwrap_or_else(|| {
        paragraph("No recent candidate for this site. Auction evidence is recorded when developers bid and does not survive reload.")
    });
    format!(
        r#"<details data-testid="candidate-crew-fit"><summary>Construction crew fit</summary><div>{body}</div></details>"#
    )
}

fn cents(amount: i64) -> String {
    dollars(amount as f64 / 100.0, 2)
}

/// From millionths.
fn rate(rate: i64) -> String {
    fixed(rate as f64 / 10_000.0, 2) + "%"
}

/// A page of the loans of those who own homes in a cell. Empty if there are none.
pub fn loans(city: &City, cell: usize, page: usize) -> String {
    let loans = city.loan_offers_at(cell, page);
    if loans.count == 0 {
        return String::new();
    }
    let status = format!(
        "{} active loans · Page {} of {}",
        grouped(loans.count as f64, 0, 0),
        loans.page + 1,
        loans.pages
    );
    let rows: String = loans.offers.iter().map(loan).collect();
    let button = |label, is_off| {
        let off = if is_off { r#" disabled="""# } else { "" };
        format!(r#"<button class="action-btn" type="button"{off}>{label}</button>"#)
    };
    let buttons = if loans.pages > 1 {
        button("Previous loans", loans.page == 0)
            + &button("Next loans", loans.page + 1 == loans.pages)
    } else {
        String::new()
    };
    format!(
        r#"<details data-testid="mortgage-refinance"><summary>Mortgage refinance</summary><p>Replace the outstanding balance at a lower rate only when the same or earlier payoff is possible. No cash out or municipal funding.</p><div><p role="status">{status}</p>{rows}{buttons}</div></details>"#
    )
}

fn loan(offer: &LoanOffer) -> String {
    let name = format!("mortgage:{}", offer.number);
    let now = format!(
        "{name} · {} owed · {} · {} per month",
        cents(offer.balance),
        rate(offer.rate),
        cents(offer.payment)
    );
    let terms = match offer.terms {
        Err(reason) => paragraph(no_offer(reason)),
        Ok(new) => {
            let terms = paragraph(format!(
                "Offer: {} · {} per month · paid off by month {} · {} projected interest saved",
                rate(new.rate),
                cents(new.payment),
                new.months,
                cents(new.saved)
            ));
            format!(r#"{terms}<button class="action-btn" type="button">Refinance {name}</button>"#)
        }
    };
    format!("<div>{}{terms}</div>", paragraph(now))
}

fn no_offer(reason: NoOffer) -> &'static str {
    match reason {
        NoOffer::NoMarket => "Current market appraisal or rate is unavailable.",
        NoOffer::TooLarge => "Outstanding principal exceeds the loan-to-value limit.",
        NoOffer::NotCheaper => "The current market cannot lower this rate.",
        NoOffer::UnclearPayoff => "The current payoff schedule could not be verified.",
        NoOffer::TakesLonger => "Lower payments would extend the current payoff.",
        NoOffer::SavesNothing => "The replacement would not save interest.",
        NoOffer::TooExpensive => {
            "Replacement payment and carrying costs exceed the debt-to-income limit."
        }
    }
}

pub fn loan_refusal(refusal: LoanRefusal) -> &'static str {
    match refusal {
        LoanRefusal::Property => "The selected property is no longer eligible.",
        LoanRefusal::Loan => "The selected loan is no longer active.",
        LoanRefusal::NoOffer(reason) => no_offer(reason),
        LoanRefusal::Changed => "The quote changed. Review the current terms before refinancing.",
    }
}
