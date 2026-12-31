//! When visitors like to come, and the market that brings some in winter.

use prism_world::climate::Season;

pub const SEASONS: [Season; 4] = [
    Season::Winter,
    Season::Spring,
    Season::Summer,
    Season::Autumn,
];
/// What the market costs in each month of winter.
pub const MARKET_PRICE: f64 = 1_200.0;
const TICKS_PER_SEASON: u64 = 150;

/// Private weekly rate per occupied bed in simulation dollars, before the public room tax.
pub const STANDARD_ROOM_PRICE: u32 = 100;

/// A fixed summer premium and winter discount; shoulders keep the standard rate.
pub fn room_price(season: Season, seasonal: bool) -> u32 {
    match (seasonal, season) {
        (true, Season::Winter) => 80,
        (true, Season::Summer) => 120,
        _ => STANDARD_ROOM_PRICE,
    }
}

/// Unit demand elasticity near the standard rate: a 20% higher quote deters 20% of
/// prospective new guests. Existing occupants stay, and scarce rooms still cap arrivals.
pub(crate) fn price_appeal(price: u32) -> f64 {
    f64::from((2 * STANDARD_ROOM_PRICE).saturating_sub(price)) / f64::from(STANDARD_ROOM_PRICE)
}

/// The season of a tick.
pub fn season_at(tick: u64) -> Season {
    SEASONS[(tick / TICKS_PER_SEASON % 4) as usize]
}

/// How many want to come compared with the whole year, for which it is 1.
pub fn appeal(season: Season, has_market: bool) -> f64 {
    match season {
        Season::Winter if has_market => 1.1,
        Season::Winter => 0.65,
        Season::Spring | Season::Autumn => 1.0,
        Season::Summer => 1.35,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_year_has_as_many_visitors_as_before_there_were_seasons() {
        let year: f64 = (0..600).map(|it| appeal(season_at(it), false)).sum();
        assert!((year / 600.0 - 1.0).abs() < 1e-9);
        assert_eq!([0, 149, 150, 599, 600].map(season_at), {
            use Season::{Autumn, Spring, Winter};
            [Winter, Winter, Spring, Autumn, Winter]
        });
        assert!(appeal(Season::Winter, true) > appeal(Season::Winter, false));
        for season in [Season::Spring, Season::Summer, Season::Autumn] {
            assert_eq!(appeal(season, true), appeal(season, false));
        }
    }
}
