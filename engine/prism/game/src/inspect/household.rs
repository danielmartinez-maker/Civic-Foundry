//! How a household gets through a month.

use prism_city::city::City;
use prism_city::city::persons::{Occupation, Person};
use prism_city::homes::Tenure;
use prism_city::households::HouseholdMonth;
use prism_city::people::Household;

use crate::numbers::whole;
use crate::panels::escape;
use crate::panels::rows::household_name;

/// More households than this are only counted.
const MOST_HOUSEHOLDS: usize = 25;

fn money(cents: i64) -> String {
    let sign = if cents < 0 { "−" } else { "" };
    format!("{sign}${}", whole((cents.abs() as f64) / 100.0))
}

fn title(household: &Household, people: &[Person], month: &HouseholdMonth) -> String {
    let left = month.left();
    let end = if left < 0 {
        format!("lacks {} a month", money(-left))
    } else {
        format!("has {} left a month", money(left))
    };
    let name = people.first().map_or("Nobody", |it| it.last_name);
    let kind = household_name(household.kind);
    format!("{name} · {kind} of {} · {end}", people.len())
}

/// What a household gets and pays, in the order in which it does.
pub fn lines(household: &Household, people: &[Person], month: &HouseholdMonth) -> Vec<String> {
    let has_job = |it: &&Person| matches!(it.occupation, Occupation::Employed(_));
    let working = people.iter().filter(has_job).count();
    let looking = people
        .iter()
        .filter(|it| it.occupation == Occupation::Unemployed);
    let looking = looking.count();
    let mut lines = Vec::new();
    let mut add = |what: &str, cents: i64| {
        if cents != 0 {
            lines.push(format!("{what}: {}", money(cents)));
        }
    };
    add(&format!("Wages of {working} at work"), month.wages);
    let support = if looking > 0 {
        "Support for those without work"
    } else {
        "Pensions and grants"
    };
    add(support, month.support);
    add("Allowance for children", month.allowance);
    add("Interest on savings", month.interest);
    add("Food, clothes and the like", -month.living);
    let home = match month.home.tenure {
        Tenure::Renter => "Rent",
        Tenure::Owner => "Costs of the home",
    };
    add(home, -month.home_cost);
    add("Tax on cars", -month.car_tax);
    add("Tax on wages", -month.wage_tax);
    let left = month.left();
    lines.push(match left {
        0.. if household.debt > 0 => format!(
            "{} left, of which {} pays off debts",
            money(left),
            money(left.min(household.debt))
        ),
        0.. => format!("{} left, which they save", money(left)),
        _ if household.savings >= -left => format!("{} come from savings", money(-left)),
        _ => format!(
            "{} come from savings, and {} from the bank",
            money(household.savings),
            money(-left - household.savings)
        ),
    });
    lines.push(format!(
        "Savings {} · debts {}",
        money(household.savings),
        money(household.debt)
    ));
    lines
}

/// The households in a building, each with its month. Empty where nobody lives.
pub fn html(city: &City, cell: usize) -> String {
    let households = city.households_in(cell);
    let count = households.len();
    let shown = households.iter().take(MOST_HOUSEHOLDS);
    let shown = shown.filter_map(|(household, people)| {
        let month = city.household_month(household.number)?;
        let lines = lines(household, people, &month);
        let lines = lines.iter().map(|it| format!("<li>{}</li>", escape(it)));
        let lines: String = lines.collect();
        let title = escape(&title(household, people, &month));
        let number = household.number;
        Some(format!(
            r#"<details data-household="{number}"><summary>{title}</summary><ul>{lines}</ul></details>"#
        ))
    });
    let shown: String = shown.collect();
    if shown.is_empty() {
        return shown;
    }
    let more = if count > MOST_HOUSEHOLDS {
        format!("<p>and {} more households</p>", count - MOST_HOUSEHOLDS)
    } else {
        String::new()
    };
    format!(
        r#"<details data-testid="household-months"><summary>A month of each household</summary>{shown}{more}</details>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONTH: u64 = 50;

    /// What a household has less what it owes, by its number.
    fn wealth(city: &City, number: u32) -> i64 {
        let household = city.households().find(number).unwrap();
        household.savings - household.debt
    }

    #[test]
    fn agent_inspector_traces_a_household_month() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..6 * MONTH {
            city.step().unwrap();
        }
        let all = city.households().all().map(|it| it.number);
        let months: Vec<_> = all
            .filter_map(|number| {
                let month = city.household_month(number)?;
                Some((number, wealth(&city, number), month))
            })
            .collect();
        assert!(months.len() > 20, "{}", months.len());
        city.settle_households(city.tick);
        for (number, before, month) in months {
            assert_eq!(wealth(&city, number) - before, month.left(), "{number}");
        }
    }

    #[test]
    fn the_inspector_shows_where_the_money_goes() {
        let city = City::living().ok().unwrap();
        let homes = city.homes();
        let texts: String = homes
            .iter()
            .map(|it| html(&city, it.address.cell))
            .collect();
        for text in [
            "A month of each household",
            "Wages of ",
            "Food, clothes and the like: −$",
            "Rent: −$",
            "Savings $",
        ] {
            assert!(texts.contains(text), "{text}");
        }
    }
}
