//! The budget page.

use prism_city::appeals::CONTINUANCE_POSTING;
use prism_city::bonds::{BOND_ISSUE, EARLY_REPAYMENT};
use prism_city::budget::{DEBT_SERVICE, Grade, operating_credit};
use prism_city::carbon::POWER_SALES;
use prism_city::city::City;
use prism_city::city::refinancing::REFINANCING;
use prism_city::college;
use prism_city::compensation::COMPENSATION;
use prism_city::elections::CAMPAIGN;
use prism_city::emission_tax::EMISSION_TAX;
use prism_city::festivals::{FESTIVAL, TICKETS};
use prism_city::funerals;
use prism_city::grants::{FIRST_PART, PAID_BACK, SECOND_PART};
use prism_city::heating;
use prism_city::hotels::HOTELS;
use prism_city::inspections::FINES;
use prism_city::libraries;
use prism_city::oversight::RETURNED;
use prism_city::parks::PARKS;
use prism_city::public_homes;
use prism_city::referendums::REFERENDUM;
use prism_city::rescue::{HELP, REPAYMENT};
use prism_city::research::{CLINICAL_STUDY_POSTING, PATENT_FILING};
use prism_city::reserve_fund::{FROM_FUND, INTO_FUND};
use prism_city::roads::RoadKind;
use prism_city::services::ServiceKind;
use prism_city::shelters;
use prism_city::stadium;
use prism_city::transit::modes;
use prism_city::treasury::{CashAudit, Posting};
use prism_city::utilities::UtilityKind;
use prism_domain::compat::city_save::{ByZone, SavedRevenue};
use prism_domain::transit::{DepotKind, StopKind};
use prism_world::js_math::max;

use super::escape;
use crate::inspect::{
    cemetery, college as courses, heritage, library, public_homes as homes, shelter,
    stadium as club,
};
use crate::numbers::{dollars, grouped};

/// Taxes and bills are settled every so many ticks.
const ROUND_TICKS: u64 = 50;

const ROADS: [RoadKind; 3] = [RoadKind::Local, RoadKind::Collector, RoadKind::Arterial];
const UTILITIES: [UtilityKind; 3] = [
    UtilityKind::Power,
    UtilityKind::Water,
    UtilityKind::Landfill,
];
const DEPOTS: [DepotKind; 2] = [DepotKind::BusDepot, DepotKind::RailYard];
const STOPS: [StopKind; 2] = [StopKind::SurfaceStop, StopKind::MetroStation];

fn money(value: f64) -> String {
    dollars(value, 2)
}

fn paragraph(text: impl AsRef<str>) -> String {
    format!("<p>{}</p>", escape(text.as_ref()))
}

fn status(text: impl AsRef<str>) -> String {
    format!(r#"<p role="status">{}</p>"#, escape(text.as_ref()))
}

pub fn plural(count: usize, one: &str, more: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { more })
}

/// What the city has to keep when it builds a depot.
pub fn depot_reserve(city: &City) -> String {
    let reserve = city.reserve();
    let cash = city.treasury.balance();
    let depots = DEPOTS.map(modes::depot);
    let prices = depots.map(|it| format!("{}: {}", it.label, money(it.cost)));
    format!(
        "At tick {}: {} cash. Base utilities: {}. Funded civic services: {}. Required reserve: {}. Cash above reserve: {}. {}.",
        city.tick,
        money(cash),
        money(reserve.utilities),
        money(reserve.services),
        money(reserve.required()),
        money(max(0.0, cash - reserve.required())),
        prices.join(" · ")
    )
}

/// Whether the last payments add up.
pub fn cash_audit(city: &City) -> String {
    let audit = city.treasury.audit();
    let heading = paragraph(format!(
        "Sampled at tick {} · Current cash: {}",
        grouped(city.tick as f64, 0, 0),
        money(audit.balance)
    ));
    let Some(closing) = audit.closing() else {
        return heading + &status("No cash postings to reconcile yet.");
    };
    let mistakes = audit.mistakes();
    let checked = audit.postings.len() - usize::from(audit.is_inferred);
    let summary = status(format!(
        "Checked {} in {} of {} postings. {} {}",
        plural(checked, "balance transition", "balance transitions"),
        audit.postings.len(),
        audit.total,
        match mistakes {
            0 => "No transition mismatches.".to_owned(),
            _ => plural(mistakes, "transition mismatch", "transition mismatches") + ".",
        },
        if audit.is_current() {
            "The last posting matches current cash."
        } else {
            "The last posting differs from current cash."
        }
    ));
    let totals = paragraph(format!(
        "Opening: {} ({}). In: {} · Out: {} · Net posted: {} · Last recorded cash: {}.",
        money(audit.opening),
        if audit.is_inferred {
            "inferred from first posting"
        } else {
            "previous recorded balance"
        },
        money(audit.credits),
        money(audit.debits),
        money(audit.net),
        money(closing)
    ));
    let lines = audit.postings.iter().rev().map(|it| {
        let Posting {
            amount,
            reason,
            balance_after,
        } = it.posting;
        let warning = match it.expected {
            Some(expected) if it.is_wrong() => format!(" · Expected {}", money(expected)),
            _ => String::new(),
        };
        let line = format!(
            "{reason} · {} · Posted balance {}{warning}",
            money(*amount),
            money(*balance_after)
        );
        format!("<li>{}</li>", escape(&line))
    });
    let lines: String = lines.collect();
    format!(
        r#"{heading}{summary}{totals}<details><summary>Show recent postings</summary><ol reversed="" start="{}">{lines}</ol></details>"#,
        audit.total
    )
}

/// What a payment was for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Category {
    Operations,
    CapitalReceipts,
    CapitalWorks,
    Renewals,
    Borrowing,
    Reserve,
    Unclassified,
}

/// In the order of `Category`.
const CATEGORIES: [&str; 7] = [
    "Recurring operations",
    "Capital-purpose receipts",
    "Capital construction",
    "Maintenance and renewals",
    "Bonds and debt service",
    "Reserve fund",
    "Unclassified postings",
];

impl Category {
    fn of(posting: &Posting) -> Self {
        let reason = posting.reason.as_str();
        let (is_credit, is_debit) = (posting.amount >= 0.0, posting.amount <= 0.0);
        match reason {
            "Recurring tax revenue"
            | "Transit fare revenue"
            | "Road toll revenue"
            | "Water charges"
            | "Sewage charges"
            | "Room tax"
            | "Profit tax"
            | "Climate agreement"
            | FINES
            | EMISSION_TAX
            | POWER_SALES
            | RETURNED
            | public_homes::RENTS
            | TICKETS
            | stadium::TICKETS
                if is_credit =>
            {
                Self::Operations
            }
            "Operating costs"
            | CAMPAIGN
            | REFERENDUM
            | FESTIVAL
            | CONTINUANCE_POSTING
            | PATENT_FILING
            | CLINICAL_STUDY_POSTING
                if is_debit =>
            {
                Self::Operations
            }
            FROM_FUND if is_credit => Self::Reserve,
            INTO_FUND if is_debit => Self::Reserve,
            BOND_ISSUE | HELP if is_credit => Self::Borrowing,
            DEBT_SERVICE | EARLY_REPAYMENT | REFINANCING | REPAYMENT if is_debit => Self::Borrowing,
            "Regional starter roads grant" | FIRST_PART | SECOND_PART if is_credit => {
                Self::CapitalReceipts
            }
            PAID_BACK if is_debit => Self::CapitalReceipts,
            public_homes::CONSTRUCTION | COMPENSATION if is_debit => Self::CapitalWorks,
            _ if is_debit && is_construction(reason) => Self::CapitalWorks,
            _ if is_debit && is_renewal(reason) => Self::Renewals,
            _ => Self::Unclassified,
        }
    }
}

fn is_construction(reason: &str) -> bool {
    let Some(built) = reason.strip_prefix("Build ") else {
        return reason == "Terrain earthworks";
    };
    let road = built.strip_suffix(" road");
    matches!(built, "toll point" | "roundabout")
        || ROADS.iter().any(|it| road == Some(it.name()))
        || PARKS.iter().any(|it| built == it.definition().label)
        || HOTELS.iter().any(|it| built == it.definition().label)
        || built == stadium::LABEL
        || built == college::LABEL
        || built == libraries::LABEL
        || built == shelters::LABEL
        || funerals::KINDS
            .iter()
            .any(|it| built == it.definition().label)
        || built == heating::LABEL
        || UTILITIES.iter().any(|it| built == it.name())
        || ServiceKind::all().any(|it| built == it.label)
        || DEPOTS.iter().any(|&it| built == modes::depot(it).label)
        || STOPS.iter().any(|&it| built == modes::stop(it).label)
}

fn is_renewal(reason: &str) -> bool {
    let part = |before: &str, after: &str| reason.strip_prefix(before)?.strip_suffix(after);
    let is_utility = |what: &str| {
        let kind = reason.strip_prefix(what);
        UTILITIES.iter().any(|it| kind == Some(it.label()))
    };
    let service = part("Overhaul ", " building").or_else(|| part("Replace ", " fleet"));
    let park = reason.strip_prefix("Renewal of ");
    matches!(reason, "road resurfacing" | "Rebuild power station")
        || PARKS.iter().any(|it| park == Some(it.definition().label))
        || is_utility("Overhaul ")
        || is_utility("Rush repair of ")
        || ServiceKind::all().any(|it| service == Some(it.label))
}

/// What the city's money was for lately, and how well it pays its bills.
pub fn cash_statement(city: &City) -> String {
    let audit = city.treasury.audit();
    let mut rows = [(0.0, 0.0, 0.0, 0); 7];
    for it in &audit.postings {
        let amount = it.posting.amount;
        let (credits, debits, net, count) = &mut rows[Category::of(it.posting) as usize];
        if amount >= 0.0 {
            *credits += amount;
        } else {
            *debits -= amount;
        }
        *net += amount;
        *count += 1;
    }
    let rows = CATEGORIES.iter().zip(rows);
    let rows = rows.map(|(label, (credits, debits, net, count))| {
        format!(
            "<dt>{label}</dt><dd>In {} · Out {} · Net {} · {count} postings</dd>",
            money(credits),
            money(debits),
            money(net)
        )
    });
    let rows: String = rows.collect();
    let settlement = &city.conditions().settlement;
    let operating = paragraph(format!(
        "Latest operating settlement snapshot: due {} · paid {} · unpaid {}. This is a single settlement, not a sum across the cash window. Amounts are zero before the first settlement.",
        money(settlement.facility_operating_cost),
        money(settlement.paid_operating_cost),
        money(settlement.unpaid_operating_cost)
    ));
    let pensions = settlement.pension_cost;
    let pensions = (pensions > 0.0).then(|| {
        paragraph(format!(
            "{} of what was due are pensions of city staff and money set aside for them.",
            money(pensions)
        ))
    });
    let pensions = pensions.unwrap_or_default();
    let gone = settlement.unexplained_cost;
    let gone = (gone > 0.0).then(|| {
        paragraph(format!(
            "{} of what was due are costs that nobody can explain.",
            money(gone)
        ))
    });
    let gone = gone.unwrap_or_default();
    format!(
        "{}<dl>{rows}</dl>{operating}{pensions}{gone}{}{}{}{}{}{}{}{}{}{}",
        paragraph(window(&audit)),
        parks(city),
        hotels(city),
        club::accounts(city).map(paragraph).unwrap_or_default(),
        courses::accounts(city).map(paragraph).unwrap_or_default(),
        library::accounts(city).map(paragraph).unwrap_or_default(),
        shelter::accounts(city).map(paragraph).unwrap_or_default(),
        cemetery::accounts(city).map(paragraph).unwrap_or_default(),
        homes::accounts(city).map(paragraph).unwrap_or_default(),
        heritage::accounts(city).map(paragraph).unwrap_or_default(),
        paragraph(credit(city))
    )
}

/// What parks cost, if there are any.
fn parks(city: &City) -> String {
    let access = city.park_access();
    if access.list().is_empty() {
        return String::new();
    }
    paragraph(format!(
        "{}: {} upkeep each month, part of the operating bill. {} residents can walk to one.",
        plural(access.list().len(), "park", "parks"),
        money(city.parks().operating_cost()),
        grouped(access.served().round(), 0, 0)
    ))
}

/// What hotels earn, if there are any.
fn hotels(city: &City) -> String {
    let hotels = city.hotels();
    let count = hotels.list().count();
    if count == 0 {
        return String::new();
    }
    paragraph(format!(
        "{}: {} of {} guests. Room tax in the latest settlement: {}.",
        plural(count, "hotel", "hotels"),
        hotels.guests(),
        hotels.capacity(),
        money(city.last_settlement().room_tax_revenue)
    ))
}

/// Which payments were looked at.
fn window(audit: &CashAudit) -> String {
    if audit.postings.is_empty() {
        return "No posted activity to classify.".to_owned();
    }
    let is_right = audit.is_current() && audit.mistakes() == 0;
    format!(
        "Postings {}–{} of {}. {}{} This is a recent cash window, not separate fund balances or an adopted budget.",
        audit.total - audit.postings.len() + 1,
        audit.total,
        audit.total,
        if is_right {
            "Recorded transitions reconcile."
        } else {
            "Journal or current-cash mismatch; these are posted amounts only."
        },
        if audit.is_inferred {
            " Opening cash is inferred."
        } else {
            ""
        }
    )
}

fn credit(city: &City) -> String {
    let settlement = &city.conditions().settlement;
    let text = match operating_credit(settlement).grade {
        Grade::Unrated => "Unrated. No operating bill was due.".to_owned(),
        Grade::Distressed => {
            "Distressed. The city could not pay its full operating bill or its lenders.".to_owned()
        }
        Grade::Watch => format!(
            "Watch. Recurring income fell short by {}.",
            money(-settlement.net_recurring_balance)
        ),
        Grade::Stable => format!(
            "Stable. Set aside another {} to cover one full bill.",
            money(
                settlement.facility_operating_cost + settlement.debt_service_cost
                    - settlement.cash_balance
            )
        ),
        Grade::Strong => {
            "Strong. Recurring income covers costs and reserves cover another bill.".to_owned()
        }
        Grade::Invalid => "Unavailable. The settlement cannot be reconciled.".to_owned(),
    };
    format!("Municipal operating credit — {text}")
}

/// What buildings pay now, and what they would pay with the rates in `draft`. `None` if a
/// rate is invalid.
pub fn taxes(city: &City, draft: Option<ByZone>) -> Option<String> {
    let rates = draft.unwrap_or(*city.taxes().rates());
    let is_draft = draft.is_some();
    let taxes = city.compare_taxes(rates)?;
    let is_settled = city.tick >= ROUND_TICKS;
    let last = city.last_settlement().tax_revenue;
    let revenue = city.conditions().revenue;
    let by_use = Some(revenue).filter(|it| is_settled && adds_up(it, last));
    let uses = |it: &SavedRevenue| [it.residential, it.commercial, it.industrial];
    let (now, then) = (uses(&taxes.now), uses(&taxes.then));
    let by_use = by_use.as_ref().map(uses);
    let names = ["Residential", "Commercial", "Industrial"];
    let rows = names.iter().enumerate().map(|(at, name)| {
        let base = &taxes.bases[at];
        let mut row = format!(
            "<dt>{name}</dt><dd>{} occupied · Taxable base {} · Current {}",
            base.buildings,
            money(base.value),
            money(now[at])
        );
        if is_draft {
            row += &format!(" · Draft {}", money(then[at]));
        }
        if let Some(collected) = by_use {
            row += &format!(" · Last collected {}", money(collected[at]));
        }
        row + "</dd>"
    });
    let rows: String = rows.collect();
    let draft = if is_draft {
        format!(" · Draft assessment {}", money(taxes.then.total))
    } else {
        String::new()
    };
    let total = paragraph(format!(
        "At tick {}: Current assessment {}{draft}.",
        city.tick,
        money(taxes.now.total)
    ));
    let history = paragraph(if is_settled {
        let doubt = if by_use.is_some() {
            ""
        } else {
            " The prior breakdown by use does not reconcile and is omitted."
        };
        format!("Last recorded settlement collected {}.{doubt}", money(last))
    } else {
        "No recurring settlement recorded yet.".to_owned()
    });
    Some(format!("{total}<dl>{rows}</dl>{history}"))
}

/// Whether taxes by use are those that the city got in a round.
fn adds_up(revenue: &SavedRevenue, collected: f64) -> bool {
    let parts = [
        revenue.residential,
        revenue.commercial,
        revenue.industrial,
        revenue.total,
        collected,
    ];
    let tolerance = max(1e-8, collected.abs() * 1e-12);
    let sum = revenue.residential + revenue.commercial + revenue.industrial;
    parts.iter().all(|part| part.is_finite() && *part >= 0.0)
        && (sum - collected).abs() <= tolerance
        && (revenue.total - collected).abs() <= tolerance
}

/// Whether the buildings in use can be reached from other cities.
pub fn road_access(city: &City) -> String {
    let access = city.road_access();
    let width = city.world.terrain().grid.width;
    let alerts = access.alerts.iter().map(|(id, cell, has_road)| {
        let problem = if *has_road {
            "Different road component"
        } else {
            "No live frontage"
        };
        let (x, y) = (cell % width, cell / width);
        let id = escape(id);
        format!(
            r#"<li>{problem}: <button type="button" data-x="{x}" data-y="{y}">Center on {id}</button></li>"#
        )
    });
    let alerts: String = alerts.collect();
    let summary = status(format!(
        "Tick {} · {} live regional road connections. {} occupied parcels connected, {} in separate road components, {} without live recorded frontage, {} with frontage but no regional baseline.",
        city.tick,
        access.ways_out,
        access.connected,
        access.cut_off,
        access.without_road,
        access.unknown
    ));
    let coverage = paragraph(format!(
        "Showing {} of {} frontage alerts. {} occupied parcel references were not found in the cadastre.",
        access.alerts.len(),
        access.cut_off + access.without_road,
        access.missing_parcels
    ));
    let constraints = access.constraints;
    let constrained = paragraph(format!(
        "Of the connected parcels, {} have constrained access: {} rely on a single frontage road, {} front only local streets, and {} face a banned left turn at every junction in front of them. Showing {} of them.",
        constraints.constrained,
        constraints.single_frontage,
        constraints.local_only,
        constraints.turn_limited,
        access.constrained_alerts.len()
    ));
    let constrained_alerts = access.constrained_alerts.iter().map(|alert| {
        let mut reasons = Vec::new();
        if alert.constraints.single_frontage {
            reasons.push("Single frontage road");
        }
        if alert.constraints.local_only {
            reasons.push("Local streets only");
        }
        if alert.constraints.turn_limited {
            reasons.push("Left turns banned at every frontage junction");
        }
        let (x, y) = (alert.cell % width, alert.cell / width);
        let id = escape(&alert.id);
        let reasons = reasons.join("; ");
        format!(
            r#"<li>{reasons}: <button type="button" data-x="{x}" data-y="{y}">Center on {id}</button></li>"#
        )
    });
    let constrained_alerts: String = constrained_alerts.collect();
    format!(
        "{summary}<p>Sources: cadastral frontage, present roads and active regional gateways. Physical connectivity and frontage constraints only; no journey time or accessibility rating.</p>{coverage}<ul>{alerts}</ul>{constrained}<ul>{constrained_alerts}</ul>"
    )
}

/// The explicitly opened audit includes a gateway picker. Default panel snapshots remain unchanged.
pub fn road_access_with_shed(city: &City) -> String {
    let access = road_access(city);
    let width = city.world.terrain().grid.width;
    let gates = city.commuting_gateways();
    let choices: String = gates.iter().map(|&gate| {
        let (x, y) = (gate % width, gate / width);
        format!(r#"<li><button type="button" data-commuting-gate="{gate}">Sample gateway ({x}, {y})</button></li>"#)
    }).collect();
    let choice = if choices.is_empty() {
        "<p>No active road gateway is available.</p>".to_owned()
    } else {
        format!("<ul>{choices}</ul>")
    };
    format!(
        "{access}<h4>Potential regional commuting shed</h4><p>Choose one current road gateway to sample local accessibility.</p>{choice}<div data-commuting-shed-result></div>"
    )
}

pub fn commuting_shed(city: &City, gateway: usize) -> String {
    let Some(shed) = city.commuting_shed(gateway) else {
        return "<p data-commuting-heading tabindex=\"-1\">Gateway no longer available. Check road access again.</p>".to_owned();
    };
    let width = city.world.terrain().grid.width;
    let (x, y) = (gateway % width, gateway / width);
    let labels = [
        "Within 5 minutes",
        "Over 5 to 15 minutes",
        "Over 15 to 30 minutes",
        "Over 30 minutes or unreachable",
    ];
    let rows: String = labels
        .into_iter()
        .zip(shed.bands)
        .map(|(label, band)| {
            format!(
                "<tr><th scope=\"row\">{label}</th><td>{}</td><td>{}</td></tr>",
                grouped(band.residents, 0, 1),
                grouped(band.job_capacity, 0, 0)
            )
        })
        .collect();
    format!(
        "<h5 data-commuting-heading tabindex=\"-1\">Gateway ({x}, {y}) · tick {}</h5><p>Potential local access, not observed commutes or people outside the city. Each band uses the longer of the two static driving times at the same street entrance. Current road costs, closures and legal private-car turns count; parking, signal forecasts and off-map travel do not.</p><table><thead><tr><th scope=\"col\">One-way time band</th><th scope=\"col\">Local residents</th><th scope=\"col\">Open job capacity</th></tr></thead><tbody>{rows}</tbody></table>",
        city.tick
    )
}

#[cfg(test)]
mod continuance_tests {
    use super::*;

    #[test]
    fn continuance_is_an_operating_debit() {
        let posting = Posting {
            amount: -250.0,
            reason: CONTINUANCE_POSTING.to_owned(),
            balance_after: 750.0,
        };
        assert_eq!(Category::of(&posting), Category::Operations);
    }
}

#[cfg(test)]
mod patent_posting_tests {
    use super::*;

    #[test]
    fn patent_filing_is_an_operating_debit() {
        let posting = Posting {
            amount: -1500.0,
            reason: PATENT_FILING.to_owned(),
            balance_after: 750.0,
        };
        assert_eq!(Category::of(&posting), Category::Operations);
    }
}

#[cfg(test)]
mod clinical_posting_tests {
    use super::*;
    #[test]
    fn review_is_an_operating_debit() {
        let posting = Posting {
            amount: -1100.0,
            reason: CLINICAL_STUDY_POSTING.to_owned(),
            balance_after: 750.0,
        };
        assert_eq!(Category::of(&posting), Category::Operations);
    }
}
