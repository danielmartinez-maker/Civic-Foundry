//! What people, firms and owners have in the bank, what they owe it, and what loans cost.

use prism_city::banks::Customers;
use prism_city::city::City;
use prism_city::economy::banks::{INTEREST, loss};

use super::economy::sector_name;
use super::rows::{Row, money, rows_html};
use crate::numbers::fixed;

fn dollars(cents: i64) -> String {
    money(cents as f64 / 100.0)
}

fn percent(share: f64) -> String {
    fixed(share * 100.0, 1) + "%"
}

fn customers(name: &str, it: &Customers) -> Row {
    Row::new(
        name.to_owned(),
        format!(
            "{} saved · {} owed",
            dollars(it.deposits),
            dollars(it.loans)
        ),
    )
}

/// The books of all banks, and what they ask of each sector with debts.
pub fn html(city: &City) -> String {
    let banks = city.banks();
    let mut rows = vec![
        customers("Households", &banks.households),
        customers("Buyers of homes", &banks.home_buyers),
        customers("Owners and developers", &banks.owners),
        customers("Firms", &banks.firms),
        customers("Together", &banks.total()),
    ];
    let outside = banks.from_outside();
    rows.push(if outside >= 0 {
        Row::new("Lent from outside the city", dollars(outside))
    } else {
        Row::new("Kept outside the city", dollars(-outside))
    });
    let mut risks: Vec<_> = city
        .economy()
        .sectors()
        .iter()
        .map(|(&sector, book)| (sector, loss(book)))
        .filter(|it| it.1 > 0.0)
        .collect();
    risks.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let risks: Vec<_> = risks
        .iter()
        .map(|&(sector, loss)| {
            let asked = city.economy().interest_in(sector);
            Row::new(
                sector_name(sector),
                format!(
                    "{} of loans never repaid · interest {}",
                    percent(loss),
                    percent(asked)
                ),
            )
        })
        .collect();
    let usual = percent(INTEREST);
    let note = if risks.is_empty() {
        format!(
            "Every 5 months, firms pay {usual} of what they owe as interest. Banks ask more in sectors where firms closed and did not repay their loans."
        )
    } else {
        format!(
            "Every 5 months, firms pay {usual} of what they owe as interest, and more in these sectors, as firms closed there lately and did not repay their loans."
        )
    };
    format!(
        r#"{}<p class="legend">{note}</p>{}"#,
        rows_html(&rows),
        rows_html(&risks)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_who_owes_what_and_where_loans_cost_more() {
        let mut city = City::living().ok().unwrap();
        let before = html(&city);
        assert!(
            before.contains("Every 5 months, firms pay 2.0% of"),
            "{before}"
        );
        let text = loop {
            city.step().unwrap();
            assert!(city.tick < 3_000, "all firms repaid their loans");
            let text = html(&city);
            if text.contains("never repaid") {
                break text;
            }
        };
        assert!(text.contains("and more in these sectors"), "{text}");
        let owed = city.banks().households.loans;
        assert!(text.contains(&format!("{} owed", dollars(owed))), "{text}");
    }
}
