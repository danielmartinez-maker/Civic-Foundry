//! Until when shops and bars are open, and what that does.

use prism_city::city::City;
use prism_city::nightlife::{HOURS, OpeningHours, nights};

use super::rows::percent;

pub fn name(hours: OpeningHours) -> &'static str {
    match hours {
        OpeningHours::Usual => "usual-hours",
        OpeningHours::Late => "late",
        OpeningHours::AllNight => "all-night",
    }
}

/// The hours with this name on the page.
pub fn choice(value: &str) -> Option<OpeningHours> {
    HOURS.into_iter().find(|&it| name(it) == value)
}

fn effect(city: &City, hours: OpeningHours) -> String {
    let nights = nights(hours);
    format!(
        "{} more spent in shops, {} more visitors who want to come, {} more crimes, and {} of the households under stress",
        percent(nights.sales),
        percent(nights.visitors),
        percent(nights.crime),
        percent(city.stress_at(hours))
    )
}

pub fn status(city: &City) -> String {
    let hours = city.opening_hours();
    let near = percent(city.people_near_shops());
    let usual = percent(city.stress_at(OpeningHours::Usual));
    if hours == OpeningHours::Usual {
        return format!(
            "Shops close in the evening, and {usual} of the households are under stress. Until midnight: {}. All night: {}. {near} of the residents live close enough to hear them.",
            effect(city, OpeningHours::Late),
            effect(city, OpeningHours::AllNight)
        );
    }
    format!(
        "Compared with usual hours: {} instead of {usual}. {near} of the residents hear the shops at night.",
        effect(city, hours)
    )
}

/// What the player reads after a choice.
pub fn chosen(hours: OpeningHours) -> &'static str {
    match hours {
        OpeningHours::Usual => "Shops and bars close in the evening again.",
        OpeningHours::Late => "Shops and bars may stay open until midnight.",
        OpeningHours::AllNight => "Shops and bars may stay open all night.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_later_hours_do() {
        let mut city = City::living().ok().unwrap();
        for _ in 0..100 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(text.contains("Until midnight: 6% more spent"), "{text}");
        for hours in HOURS {
            assert_eq!(choice(name(hours)), Some(hours));
        }
        assert_eq!(choice("always"), None);
        city.set_opening_hours(OpeningHours::AllNight);
        let text = status(&city);
        assert!(
            text.contains("10% more spent") && text.contains("15% more crimes"),
            "{text}"
        );
        assert_ne!(chosen(OpeningHours::Late), chosen(OpeningHours::AllNight));
    }
}
