//! What the city has set aside for bad times.

use prism_city::city::City;
use prism_city::reserve_fund::INTEREST;

use super::rows::{money, percent};
use crate::numbers::fixed;

/// How many months of costs the fund is meant to hold, as the page has it.
pub fn choice(city: &City) -> String {
    city.reserve_fund().months().to_string()
}

fn months(count: u32) -> String {
    match count {
        1 => "1 month".to_owned(),
        _ => format!("{count} months"),
    }
}

pub fn status(city: &City) -> String {
    let fund = city.reserve_fund();
    let costs = city.monthly_costs();
    let month = format!("A month costs {} now.", money(costs));
    if fund.months() == 0 {
        return format!(
            "No reserve fund. {month} One would earn {} a year and make new bonds cheaper.",
            percent(INTEREST)
        );
    }
    let mut text = format!(
        "The fund holds {} of {}",
        money(fund.balance()),
        money(fund.target(costs))
    );
    if fund.balance() > 0.0 && costs > 0.0 {
        text += &format!(
            ", which pays for {} months. It earns {} a month and takes {} points off the rate of new bonds.",
            fixed(fund.covered(costs), 1),
            money(fund.interest()),
            fixed(fund.discount(costs) * 100.0, 2)
        );
    } else {
        text += ".";
    }
    let settlement = city.last_settlement();
    let cash = city.treasury.balance();
    let next = fund.wants(settlement, cash);
    text += &if next > 0.0 {
        format!(
            " After a month like the last one, {} more goes into it.",
            money(next)
        )
    } else if fund.balance() >= fund.target(costs) && costs > 0.0 {
        " It is full.".to_owned()
    } else {
        " Nothing was left over last month, so nothing goes into it.".to_owned()
    };
    format!("{text} {month}")
}

/// What the player reads after a choice that gave this much money back.
pub fn chosen(city: &City, freed: f64) -> String {
    let text = match city.reserve_fund().months() {
        0 => "The city has no reserve fund any more.".to_owned(),
        count => format!(
            "The reserve fund grows until it holds {} of costs.",
            months(count)
        ),
    };
    if freed > 0.0 {
        format!("{text} {} came back.", money(freed))
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_the_fund_holds_and_does() {
        let mut city = City::living().ok().unwrap();
        assert!(status(&city).starts_with("No reserve fund."));
        city.set_reserve_fund(1).ok().unwrap();
        assert_eq!(
            chosen(&city, 0.0),
            "The reserve fund grows until it holds 1 month of costs."
        );
        for _ in 0..150 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(text.starts_with("The fund holds $"), "{text}");
        assert_eq!(choice(&city), "1");
        let freed = city.set_reserve_fund(0).ok().unwrap();
        assert!(chosen(&city, freed).starts_with("The city has no reserve fund"));
    }
}
