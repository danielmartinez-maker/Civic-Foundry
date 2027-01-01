//! What people pay on their wages, and how many it keeps away.

use prism_city::city::City;
use prism_city::wage_tax::{share, still_come};
use prism_domain::wage_tax::WageRate;

use super::rows::{money, percent};

pub fn status(city: &City) -> String {
    let wages = city.households().books().month.wages as f64 / 100.0;
    let line = |rate| {
        format!(
            "{} of all wages brings {} a month, and {} fewer people move in",
            percent(share(rate)),
            money(wages * share(rate)),
            percent(1.0 - still_come(rate))
        )
    };
    match city.wage_tax().rate() {
        WageRate::None => format!(
            "People here earned {} in the last month. {}. {}.",
            money(wages),
            line(WageRate::Low),
            line(WageRate::High)
        ),
        rate => format!("{}.", line(rate)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_a_tax_brings() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..60 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(
            text.contains("1% of all wages brings $") && text.contains("15% fewer people move in."),
            "{text}"
        );
        city.tax_wages(WageRate::Low);
        let text = status(&city);
        assert!(text.starts_with("1% of all wages brings $"), "{text}");
        assert!(text.ends_with("5% fewer people move in."), "{text}");
    }
}
