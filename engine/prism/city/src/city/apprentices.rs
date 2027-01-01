//! Apprentices: people without skills who learn a trade in firms.

use super::City;
use crate::college::Course;

/// What the city pays firms for each apprentice in a month.
pub const PRICE: f64 = 120.0;
/// How many skilled workers it takes to teach one apprentice.
const TEACHERS: f64 = 10.0;
/// The share of people without skills who want to learn: of those without work, and of
/// those with a job.
const WILLING: [f64; 2] = [0.4, 0.1];
/// How long they learn.
const MONTHS: f64 = 6.0;

impl City {
    pub fn has_apprentices(&self) -> bool {
        self.training.has_apprentices()
    }

    /// Pays firms that take apprentices from now on, or no longer.
    pub(super) fn do_pay_for_apprentices(&mut self, are_paid: bool) {
        self.training.pay_for_apprentices(are_paid);
    }

    /// How many would learn in firms now, if the city pays for them.
    pub fn apprentices(&self) -> f64 {
        self.apprentices_with(self.apprentice_wages().wish())
    }

    /// The same if so many times as many as usual want to.
    pub(super) fn apprentices_with(&self, wish: f64) -> f64 {
        let Some(report) = self.economy.labor_report() else {
            return 0.0;
        };
        let idle = report.supply.low.saturating_sub(report.employed.low) as f64;
        let willing = WILLING[0] * idle + WILLING[1] * report.employed.low as f64;
        let places = report.filled.mid as f64 / TEACHERS;
        let workers = self.workers_for(Course::Trades).into_iter();
        let workers = workers.fold(0.0, |sum, it| sum + it.1);
        let learned = self.training.graduates()[Course::Trades as usize];
        let room = f64::max(0.0, workers - learned);
        (wish * willing).min(places).min(room)
    }

    /// The end of a month. Returns what it cost.
    pub(super) fn settle_apprentices(&mut self) -> f64 {
        if !self.has_apprentices() {
            return 0.0;
        }
        let apprentices = self.apprentices();
        self.training.welcome([apprentices / MONTHS, 0.0]);
        PRICE * apprentices
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn save(city: &City) -> String {
        serde_json::to_string(&city.saved()).unwrap()
    }

    #[test]
    fn people_without_skills_learn_a_trade_and_the_city_pays() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 150);
        let count = city.apprentices();
        assert!(count > 0.0);
        let mut other = city.clone();
        city.pay_for_apprentices(true);
        let paid = city.settle_apprentices();
        assert_eq!(paid, PRICE * count);
        assert_eq!(city.training().graduates(), [count / MONTHS, 0.0]);
        assert_eq!(other.settle_apprentices(), 0.0);
        assert_eq!(other.training().graduates(), [0.0; 2]);
    }

    #[test]
    fn a_city_without_firms_teaches_nobody() {
        let mut city = City::starter().ok().unwrap();
        city.pay_for_apprentices(true);
        assert_eq!(city.apprentices(), 0.0);
        assert_eq!(city.settle_apprentices(), 0.0);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        assert!(!save(&city).contains("\"training\""));
        city.pay_for_apprentices(true);
        assert!(save(&city).contains("\"apprentices\":true"));
        pass(&mut city, 230);
        assert!(city.training().graduates()[0] > 0.0);
        let mut loaded = City::load(save(&city).as_bytes()).unwrap();
        assert!(loaded.has_apprentices());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        city.pay_for_apprentices(false);
        assert!(!save(&city).contains("\"apprentices\""));
    }
}
