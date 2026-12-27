//! The rating of the city, and what it changes.

use prism_city::city::City;

use super::elections::months;
use super::rows::percent;
use crate::numbers::fixed;

const TICKS_PER_MONTH: u64 = 50;

fn span(count: u32) -> String {
    months(u64::from(count) * TICKS_PER_MONTH)
}

pub fn status(city: &City) -> String {
    let history = city.credit_history();
    let mut text = format!("Rating: {}.", history.rating());
    let paid = history.paid_months();
    if paid > 0 {
        text += &format!(" The city has paid all its bills for {}.", span(paid));
    }
    if let Some((better, count)) = history.next_rating() {
        text += &format!(
            " It gets {better} after {} without an unpaid bill.",
            span(count)
        );
    }
    let premium = history.premium();
    let limit = history.limit() - 1.0;
    let points = fixed(premium.abs() * 100.0, 2);
    if premium < 0.0 {
        text += &format!(
            " Lenders trust it: new bonds cost {points} points less each year, and it can owe {} more.",
            percent(limit)
        );
    } else if premium > 0.0 {
        text += &format!(
            " Lenders are careful: new bonds cost {points} points more each year, and it can owe {} less.",
            percent(-limit)
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_the_rating_and_how_to_get_a_better_one() {
        let empty = City::starter().ok().unwrap();
        assert!(status(&empty).starts_with("Rating: BBB. It gets A after 12 months"));
        let mut city = City::living().ok().unwrap();
        for _ in 0..1_000 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(text.contains("has paid all its bills for "), "{text}");
        assert!(
            text.contains("Lenders trust it: new bonds cost 0."),
            "{text}"
        );
    }
}
