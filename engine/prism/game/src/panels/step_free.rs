//! Ramps and lifts, and who gets to work because of them.

use prism_city::city::City;

use super::rows::{money, percent};
use crate::numbers::fixed;

fn share(value: f64) -> String {
    format!("{}%", fixed(value * 100.0, 1))
}

pub fn status(city: &City) -> String {
    let ways = city.step_free();
    let [without, with] = city.ways_to_work().map(share);
    let price = money(city.step_free_cost());
    let now = share(city.way_to_work());
    let left = fixed(ways.months_left(), 0);
    let done = percent(ways.done());
    if ways.is_built() && ways.done() >= 1.0 {
        format!(
            "All of the city has ramps and lifts. {now} of the workers can get to work, not {without}. Repairs cost {price} a month."
        )
    } else if ways.is_built() {
        format!(
            "{done} of the city has ramps and lifts, and all of it in {left} months. {now} of the workers can get to work, and {with} in the end. It costs {price} a month now."
        )
    } else if ways.done() > 0.0 {
        format!(
            "{done} of the city has ramps and lifts, but nobody repairs them. {now} of the workers can get to work. Building on would cost {price} a month."
        )
    } else {
        format!(
            "{without} of the workers can get to work. With ramps and lifts everywhere it would be {with}. That takes {left} months and costs {price} a month at first."
        )
    }
}

/// What the player reads after a choice.
pub fn chosen(is_built: bool) -> &'static str {
    if is_built {
        "The city builds ramps and lifts."
    } else {
        "The city no longer builds or repairs ramps and lifts."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_who_gets_to_work_and_what_it_costs() {
        let mut city = City::living().ok().unwrap();
        let text = status(&city);
        assert!(text.contains("That takes 40 months and costs $"), "{text}");
        city.build_step_free(true);
        for _ in 0..60 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(
            text.contains(" has ramps and lifts, and all of it in "),
            "{text}"
        );
        city.build_step_free(false);
        let text = status(&city);
        assert!(text.contains("nobody repairs them"), "{text}");
        assert_ne!(chosen(true), chosen(false));
    }
}
