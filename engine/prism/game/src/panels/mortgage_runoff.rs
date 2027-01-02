//! On-demand contractual mortgage schedule; never writes the loan book.
use prism_city::city::City;
use prism_city::property::mortgages::runoff::{HORIZON, RunoffMonth};

use super::collateral::cash;
use super::rows::{Row, rows_html};

fn group(key: &str, months: &[RunoffMonth; HORIZON]) -> String {
    let mut text = format!("<div data-runoff-band=\"{key}\">");
    for (index, month) in months.iter().enumerate() {
        let number = index + 1;
        let rows = [
            Row::new("Opening principal", cash(month.opening)),
            Row::new("Scheduled principal", cash(month.principal)),
            Row::new("Scheduled interest", cash(month.interest)),
            Row::new("Cash due", cash(month.cash())),
            Row::new("Remaining principal", cash(month.closing)),
            Row::new("Loans paid off", month.maturities.to_string()),
        ];
        text.push_str(&format!(
            "<div data-runoff-month=\"{number}\" data-opening=\"{}\" data-principal=\"{}\" data-interest=\"{}\" data-cash=\"{}\" data-closing=\"{}\" data-maturities=\"{}\"><h4>Month {number}</h4>{}</div>",
            month.opening,
            month.principal,
            month.interest,
            month.cash(),
            month.closing,
            month.maturities,
            rows_html(&rows)
        ));
    }
    text.push_str("</div>");
    text
}

pub fn html(city: &City) -> String {
    let runoff = city.property().mortgages.contractual_runoff();
    let mut text = format!(
        "<p>Snapshot at tick {}. Refresh after the city changes. No refinancing or early repayment; assumes existing ownership and contract terms remain unchanged. No defaults, new loans or predicted payments beyond those contracts.</p>",
        city.tick
    );
    if runoff.total[0].opening == 0 {
        text.push_str("<p>No outstanding residential mortgages.</p>");
        return text;
    }
    text.push_str("<h4>Citywide pooled lender schedule</h4>");
    text.push_str(&group("total", &runoff.total));
    for ((key, label), months) in [
        ("lower", "Lower-income borrowers"),
        ("middle", "Middle-income borrowers"),
        ("upper", "Upper-income borrowers"),
    ]
    .into_iter()
    .zip(&runoff.bands)
    {
        text.push_str(&format!("<details><summary>{label}</summary>"));
        text.push_str(&group(key, months));
        text.push_str("</details>");
    }
    text
}
