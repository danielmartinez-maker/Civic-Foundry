//! Where the city advertises, and who has heard of it.

use prism_city::advertising::{REACHES, Reach, in_the_end, price};
use prism_city::city::City;

use super::economy::sector_name;
use super::rows::{money, percent};

/// The value of a choice in the page.
pub fn name(reach: Reach) -> &'static str {
    match reach {
        Reach::None => "none",
        Reach::Region => "region",
        Reach::Country => "country",
    }
}

pub fn choice(value: &str) -> Option<Reach> {
    REACHES.into_iter().find(|&it| name(it) == value)
}

/// What there is to say about the city.
fn subject(city: &City) -> String {
    let known = city.specialties().known();
    match known.first() {
        Some(&(sector, _)) => format!(
            "The advertising shows what the city is known for: {}.",
            sector_name(sector).to_lowercase()
        ),
        None => "The city is known for nothing yet, so there is little to show.".to_owned(),
    }
}

pub fn status(city: &City) -> String {
    let advertising = city.advertising();
    let (reach, heard) = (advertising.reach(), advertising.heard());
    let now = if heard > 0.0 {
        format!(
            " {} of the people outside have heard of it, and {} more want to visit.",
            percent(heard),
            percent(city.advertised(heard))
        )
    } else {
        String::new()
    };
    let subject = subject(city);
    if reach == Reach::None {
        let [near, far] = [Reach::Region, Reach::Country].map(|it| {
            format!(
                "{} a month and brings up to {} more visitors",
                money(price(it)),
                percent(city.advertised(in_the_end(it)))
            )
        });
        return format!(
            "{subject}{now} In the region it costs {near}, in the whole country {far}. It takes about 2 years."
        );
    }
    format!(
        "{subject}{now} It costs {} a month and brings up to {} more visitors in the end.",
        money(price(reach)),
        percent(city.advertised(in_the_end(reach)))
    )
}

/// What the player reads after a choice.
pub fn chosen(reach: Reach) -> &'static str {
    match reach {
        Reach::None => "The city no longer advertises.",
        Reach::Region => "The city advertises in the region.",
        Reach::Country => "The city advertises in the whole country.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_what_advertising_costs_and_brings() {
        let mut empty = City::starter().ok().unwrap();
        let text = status(&empty);
        assert!(
            text.starts_with("The city is known for nothing yet"),
            "{text}"
        );
        assert!(text.contains("$1,000 a month") && text.contains("$2,800 a month"));
        empty.advertise(Reach::Country);
        assert!(status(&empty).contains("It costs $2,800 a month and brings up to 6% more"));
        let mut city = City::living().ok().unwrap();
        city.advertise(Reach::Region);
        while city.advertising().heard() < 0.1 {
            city.step().ok().unwrap();
        }
        assert!(status(&city).contains("of the people outside have heard of it"));
        for reach in REACHES {
            assert_eq!(choice(name(reach)), Some(reach));
        }
        assert_eq!(choice("moon"), None);
    }
}
