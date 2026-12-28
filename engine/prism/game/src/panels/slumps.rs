//! What players read about bad years in the region.

use prism_city::city::City;

use super::rows::percent;
use super::weather::ticks;

/// What people know of the slump of now or the next one. `None` if there is nothing to say.
pub fn news(city: &City) -> Option<String> {
    if let Some(slump) = city.slump() {
        return Some(format!(
            "Bad times in the region for another {}: shops, hotels and exporters sell {} less. Subsidies can keep firms open.",
            ticks(slump.end - city.tick),
            percent(slump.depth)
        ));
    }
    let slump = city.coming_slump()?;
    Some(format!(
        "Bad times come to the region in {}: shops, hotels and exporters will sell {} less for {}. Save some money for it.",
        ticks(slump.start - city.tick),
        percent(slump.depth),
        ticks(slump.end - slump.start)
    ))
}

/// How it goes in the region.
pub fn status(city: &City) -> String {
    let usual = || "The region buys as much as usual.".to_owned();
    news(city).unwrap_or_else(usual)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_of_bad_times_before_and_while_they_last() {
        let mut city = City::living().ok().unwrap();
        assert_eq!(status(&city), "The region buys as much as usual.");
        while city.coming_slump().is_none() {
            city.tick += 1;
        }
        let slump = city.coming_slump().unwrap();
        let text = status(&city);
        assert!(text.contains("in 100 ticks: shops"), "{text}");
        city.tick = slump.end - 1;
        let text = news(&city).unwrap();
        assert!(text.contains("for another 1 tick: shops"), "{text}");
        city.tick = slump.end;
        assert_eq!(news(&city), None);
    }
}
