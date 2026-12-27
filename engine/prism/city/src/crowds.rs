//! When visitors are too many for a city.

/// Nobody minds so many guests for each resident.
pub const FINE: f64 = 0.1;
/// From so many on, it cannot get worse.
const FULL: f64 = 0.5;
/// The share of residents near hotels who then no longer vote for the mayor.
const MOST_ANNOYED: f64 = 0.12;

/// Guests for each resident.
pub fn crowding(guests: u32, residents: f64) -> f64 {
    f64::from(guests) / f64::max(1.0, residents)
}

/// The share of residents near hotels who mind so much that they no longer vote for
/// the mayor.
pub fn annoyance(crowding: f64) -> f64 {
    MOST_ANNOYED * ((crowding - FINE) / (FULL - FINE)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_few_visitors_bother_nobody_and_many_do() {
        assert_eq!(annoyance(crowding(10, 100.0)), 0.0);
        assert!((annoyance(crowding(30, 100.0)) - 0.06).abs() < 1e-12);
        assert!((annoyance(crowding(500, 100.0)) - 0.12).abs() < 1e-12);
        assert_eq!(annoyance(crowding(0, 0.0)), 0.0);
    }
}
