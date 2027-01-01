//! Help with debts of households.

use prism_city::city::City;
use prism_city::debt_advice::MOST;

use super::budget::plural;
use super::rows::money;

pub fn status(city: &City) -> String {
    let all = city.households().summary();
    let count = plural(
        all.households_in_debt as usize,
        "household has",
        "households have",
    );
    let now = format!("{count} debts of {} in all.", money(all.total_debt));
    let most = money(MOST as f64 / 100.0);
    if !city.debt_advice().is_offered() {
        return format!(
            "{now} With plans, the city would add a dollar to each that a household pays back, up to {most} a month."
        );
    }
    let paid = city.households().books().month.debt_help;
    format!(
        "{now} The city added {} to what they paid back last month.",
        money(paid as f64 / 100.0)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_how_much_people_owe() {
        let mut city = City::living().ok().unwrap();
        assert!(status(&city).contains("up to $60 a month"));
        city.offer_debt_advice(true);
        assert!(status(&city).contains("The city added $0"));
    }
}
