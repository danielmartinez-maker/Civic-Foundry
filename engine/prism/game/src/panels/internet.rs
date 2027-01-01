//! Fast internet, and what it costs and brings.

use prism_city::city::City;
use prism_city::internet::{DAYS_AT_HOME, MOST, OFFICES_EARN, PACE};

use super::rows::{fine_percent, money, percent};

pub fn status(city: &City) -> String {
    let internet = city.internet();
    let share = internet.share();
    let [growth, upkeep] = city.internet_costs(share);
    let [_, in_the_end] = city.internet_costs(MOST);
    let [days, week] = DAYS_AT_HOME;
    if share <= 0.0 && !internet.is_growing() {
        return format!(
            "Nobody has fast internet. A network would reach {} more of the residents each month for {} a month, up to {}, and then cost {} a month. Office workers who have it stay at home on {days} of {week} days, and offices earn up to {} more.",
            percent(PACE),
            money(growth),
            percent(MOST),
            money(in_the_end),
            percent(OFFICES_EARN)
        );
    }
    let now = format!(
        "{} of the residents have fast internet. Offices earn {} more. The network costs {} a month",
        percent(share),
        fine_percent(internet.office_gain()),
        money(upkeep)
    );
    if internet.is_growing() && share < MOST {
        format!(
            "{now}, and connecting {} more of them each month {}.",
            percent(PACE),
            money(growth)
        )
    } else {
        now + "."
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_it_costs_and_brings() {
        let mut city = City::living().ok().unwrap();
        let text = status(&city);
        assert!(text.starts_with("Nobody has fast internet."), "{text}");
        assert!(text.contains("2 of 5 days"), "{text}");
        city.build_internet(true);
        for _ in 0..100 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(text.contains("connecting 4% more"), "{text}");
        city.build_internet(false);
        let text = status(&city);
        assert!(text.contains("have fast internet") && !text.contains("connecting"));
    }
}
