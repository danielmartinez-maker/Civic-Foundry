//! Licences for what the college found out.

use prism_city::city::City;
use prism_city::research_licences::MOST;

use super::rows::money;
use crate::numbers::fixed;

pub fn status(city: &City) -> String {
    let licences = city.research_licences();
    let knowledge = city.research().knowledge();
    let gain = fixed((city.research_boost() - 1.0) * 100.0, 1);
    if licences.are_sold() {
        return format!(
            "Firms in other cities paid {} last month. Factories here make {gain}% more because of research, half of what they could.",
            money(licences.earned())
        );
    }
    if knowledge <= 0.0 {
        return "The city has found out nothing that others would pay for. Research at a college changes that.".to_owned();
    }
    format!(
        "Factories here make {gain}% more because of research. Firms in other cities would pay {} a month to know the same, and factories here would gain half as much.",
        money(MOST * knowledge)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_others_would_pay() {
        let mut city = City::living().ok().unwrap();
        assert!(status(&city).starts_with("The city has found out nothing"));
        city.sell_licences(true);
        assert!(status(&city).contains("paid $0 last month"));
    }
}
