//! Tunnels for crews below power stations and water plants.

use prism_city::breakdowns::REPAIR_TICKS;
use prism_city::city::City;
use prism_city::service_tunnels::{GAIN, SAVED};

use super::rows::{money, percent};
use super::weather::ticks;

pub fn status(city: &City) -> String {
    let (tunnels, price) = (city.service_tunnels(), money(city.service_tunnels_price()));
    if tunnels.dug() <= 0.0 && !tunnels.are_kept() {
        return format!(
            "Crews have to dig before they repair anything. Tunnels would cost {price} a month. Each month {} of them would be ready, until repairs take {} less time.",
            percent(GAIN),
            percent(SAVED)
        );
    }
    let now = format!(
        "{} of the tunnels are ready. The crews of the city need {} for a repair, not {}.",
        percent(tunnels.dug()),
        ticks(tunnels.repair_ticks(REPAIR_TICKS)),
        REPAIR_TICKS
    );
    if tunnels.are_kept() {
        format!("{now} They cost {price} a month.")
    } else {
        format!("{now} Nobody looks after them, so they fall in.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_read_how_long_repairs_take() {
        let mut city = City::living().ok().unwrap();
        assert!(status(&city).starts_with("Crews have to dig before"));
        city.keep_service_tunnels(true);
        for _ in 0..110 {
            city.step().ok().unwrap();
        }
        let text = status(&city);
        assert!(text.starts_with("20% of the tunnels are ready."), "{text}");
        assert!(
            text.contains("need 110 ticks for a repair, not 120."),
            "{text}"
        );
        city.keep_service_tunnels(false);
        assert!(status(&city).ends_with("so they fall in."));
    }
}
