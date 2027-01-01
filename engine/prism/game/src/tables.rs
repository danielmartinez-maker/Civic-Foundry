//! Numbers of a city as tables for other programs, one row in a line and with commas between
//! columns. The same city always gives the same bytes.

use prism_city::city::City;
use prism_city::household_months::month_number;

/// A table that players can download.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Table {
    /// How all households were at the end of the last months.
    Months,
    /// All that came into the treasury or left it, as far as the city remembers.
    Cash,
}

impl Table {
    /// What the file is called.
    pub fn file(self, tick: u64) -> String {
        let name = match self {
            Self::Months => "months",
            Self::Cash => "cash",
        };
        format!("civic-foundry-{name}-tick-{tick}.csv")
    }

    /// `None` if there is nothing to write yet.
    pub fn of(self, city: &City) -> Option<String> {
        let rows = match self {
            Self::Months => months(city),
            Self::Cash => cash(city),
        };
        // The first is the heading.
        (rows.len() > 1).then(|| {
            let lines = rows.into_iter().map(|row| row.join(",") + "\r\n");
            lines.collect()
        })
    }
}

/// What the player reads if there is nothing to write yet.
pub const NOTHING: &str = "There are no numbers yet. Let some time pass first.";

fn heading(columns: &[&str]) -> Vec<String> {
    columns.iter().map(|it| (*it).to_owned()).collect()
}

/// Exact, from whole cents.
fn dollars(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let cents = cents.unsigned_abs();
    format!("{sign}{}.{:02}", cents / 100, cents % 100)
}

/// A text in a table. Programs for tables would run one that begins like a formula.
fn text(words: &str) -> String {
    let starts_formula = words.starts_with(['=', '+', '-', '@', '\t', '\r']);
    let quote = if starts_formula { "'" } else { "" };
    format!("\"{quote}{}\"", words.replace('"', "\"\""))
}

fn months(city: &City) -> Vec<Vec<String>> {
    let columns = [
        "month",
        "people",
        "households",
        "employed",
        "unemployed",
        "income",
        "spending",
        "savings",
        "debt",
    ];
    let months = city.households().months().all().iter();
    let rows = months.map(|it| {
        vec![
            month_number(it.tick).to_string(),
            it.people.to_string(),
            it.households.to_string(),
            it.employed.to_string(),
            it.unemployed.to_string(),
            dollars(it.income),
            dollars(it.spending),
            dollars(it.savings),
            dollars(it.debt),
        ]
    });
    std::iter::once(heading(&columns)).chain(rows).collect()
}

fn cash(city: &City) -> Vec<Vec<String>> {
    let postings = city.treasury.postings().iter().enumerate();
    let rows = postings.map(|(at, it)| {
        vec![
            (at + 1).to_string(),
            text(&it.reason),
            it.amount.to_string(),
            it.balance_after.to_string(),
        ]
    });
    let heading = heading(&["number", "reason", "amount", "balance"]);
    std::iter::once(heading).chain(rows).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(ticks: u64) -> City {
        let mut city = City::living().ok().unwrap();
        for _ in 0..ticks {
            city.step().ok().unwrap();
        }
        city
    }

    #[test]
    fn the_table_of_months_has_a_row_for_each() {
        assert_eq!(Table::Months.of(&City::starter().ok().unwrap()), None);
        let city = after(170);
        let table = Table::Months.of(&city).unwrap();
        let lines: Vec<_> = table.split_terminator("\r\n").collect();
        assert!(lines[0].starts_with("month,people,households,"));
        let months = city.households().months().all();
        assert_eq!(lines.len(), months.len() + 1);
        for (line, month) in lines[1..].iter().zip(months) {
            let cells: Vec<_> = line.split(',').collect();
            assert_eq!(cells.len(), 9, "{line}");
            assert_eq!(cells[1], month.people.to_string());
            let savings: f64 = cells[7].parse().unwrap();
            assert_eq!((savings * 100.0).round() as i64, month.savings);
        }
    }

    #[test]
    fn the_table_of_cash_adds_up() {
        let city = after(120);
        let table = Table::Cash.of(&city).unwrap();
        let rows = table.split_terminator("\r\n").skip(1);
        let numbers = rows.map(|row| {
            let (rest, balance) = row.rsplit_once(',').unwrap();
            let (_, amount) = rest.rsplit_once(',').unwrap();
            (
                amount.parse::<f64>().unwrap(),
                balance.parse::<f64>().unwrap(),
            )
        });
        let numbers: Vec<_> = numbers.collect();
        assert_eq!(numbers.len(), city.treasury.postings().len());
        assert!(numbers.len() > 2);
        for pair in numbers.windows(2) {
            assert!((pair[0].1 + pair[1].0 - pair[1].1).abs() < 1e-6, "{pair:?}");
        }
        assert_eq!(numbers.last().unwrap().1, city.treasury.balance());
    }

    #[test]
    fn the_same_city_gives_the_same_files() {
        let city = after(120);
        let loaded = City::load(&city.save_file().unwrap()).ok().unwrap();
        for table in [Table::Months, Table::Cash] {
            assert_eq!(table.of(&loaded), table.of(&city));
            assert_eq!(table.of(&after(120)), table.of(&city));
        }
        assert_eq!(Table::Cash.file(70), "civic-foundry-cash-tick-70.csv");
    }

    #[test]
    fn texts_and_money_are_exact_and_harmless() {
        assert_eq!(dollars(-1_205), "-12.05");
        assert_eq!(dollars(7), "0.07");
        assert_eq!(text("Roads, \"new\""), "\"Roads, \"\"new\"\"\"");
        assert_eq!(text("=1+1"), "\"'=1+1\"");
    }
}
