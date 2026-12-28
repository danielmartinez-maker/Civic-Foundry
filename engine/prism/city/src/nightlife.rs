//! What shops, bars and restaurants that are open at night change.

pub use prism_domain::nightlife::OpeningHours;

pub const HOURS: [OpeningHours; 3] = [
    OpeningHours::Usual,
    OpeningHours::Late,
    OpeningHours::AllNight,
];

/// How much more there is of each at night. All are shares of the usual.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nights {
    /// What people spend in shops.
    pub sales: f64,
    /// Visitors who want to come.
    pub visitors: f64,
    /// Crimes in the whole city.
    pub crime: f64,
    /// How loud it is at home with many shops nearby, compared to the loudest street.
    pub noise: f64,
}

/// People hear shops this many cells away, and more than `MANY` are not louder.
pub(crate) const HEARD: usize = 2;
const MANY: f64 = 3.0;

pub fn nights(hours: OpeningHours) -> Nights {
    let [sales, visitors, crime, noise] = match hours {
        OpeningHours::Usual => [0.0; 4],
        OpeningHours::Late => [0.06, 0.1, 0.05, 0.3],
        OpeningHours::AllNight => [0.1, 0.2, 0.15, 0.6],
    };
    Nights {
        sales,
        visitors,
        crime,
        noise,
    }
}

impl Nights {
    /// How loud it is at home with so many shops nearby, from 0 to 1.
    pub(crate) fn noise_with(&self, shops: u32) -> f64 {
        self.noise * f64::min(1.0, f64::from(shops) / MANY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn later_hours_change_more_and_usual_ones_nothing() {
        let all = HOURS.map(nights);
        assert_eq!(
            [all[0].sales, all[0].visitors, all[0].crime, all[0].noise],
            [0.0; 4]
        );
        for pair in all.windows(2) {
            assert!(pair[0].sales < pair[1].sales && pair[0].visitors < pair[1].visitors);
            assert!(pair[0].crime < pair[1].crime && pair[0].noise < pair[1].noise);
        }
        let late = all[1];
        assert_eq!(late.noise_with(0), 0.0);
        assert!(late.noise_with(1) < late.noise_with(3));
        assert_eq!(late.noise_with(3), late.noise_with(30));
    }
}
