//! Fire crews of other towns, and what they cost.

use prism_city::city::City;
use prism_city::fire_aid::{ARRIVAL, FEE, PRICE};

use super::rows::money;

pub fn status(city: &City) -> String {
    let aid = city.fire_aid();
    let (fee, price) = (money(FEE), money(PRICE));
    if !aid.is_agreed() {
        return format!(
            "Nobody comes if the city has no fire engine to send. With an agreement, crews of other towns would come {ARRIVAL} ticks after a fire broke out. It would cost {fee} a month, and {price} for each fire they come to."
        );
    }
    if !city.has_way_in() {
        return format!(
            "Crews of other towns cannot come, as no street leaves the city. The agreement costs {fee} a month."
        );
    }
    let now = match aid.calls().len() {
        0 => String::new(),
        fires => format!(" They fight {} now.", counted(fires)),
    };
    let came = counted(aid.came() as usize);
    let bill = money(FEE + f64::from(aid.came()) * PRICE);
    format!(
        "Crews of other towns come {ARRIVAL} ticks after a fire broke out, if the city has sent nobody.{now} They came to {came} this month, so the city pays {bill}."
    )
}

fn counted(fires: usize) -> String {
    format!("{fires} {}", if fires == 1 { "fire" } else { "fires" })
}

/// What the player reads after a choice.
pub fn chosen(is_agreed: bool) -> &'static str {
    if is_agreed {
        "Fire crews of other towns come if the city has nobody to send."
    } else {
        "Fire crews of other towns no longer come."
    }
}

#[cfg(test)]
mod tests {
    use prism_world::terrain_generator::Preset;
    use prism_world::world::World;

    use super::*;

    #[test]
    fn players_read_what_an_agreement_does_and_costs() {
        let mut city = City::living().ok().unwrap();
        let text = status(&city);
        assert!(
            text.contains("$40 a month, and $350 for each fire"),
            "{text}"
        );
        city.agree_on_fire_aid(true);
        let text = status(&city);
        assert!(text.contains("They came to 0 fires this month"), "{text}");
        assert!(text.contains("pays $40."), "{text}");
        let world = World::generate(5, 48, 36, 30.0, Preset::RiverValley);
        let mut empty = City::found(&world.ok().unwrap(), 1e6).ok().unwrap();
        empty.agree_on_fire_aid(true);
        assert!(status(&empty).contains("no street leaves the city"));
        assert_ne!(chosen(true), chosen(false));
    }
}
