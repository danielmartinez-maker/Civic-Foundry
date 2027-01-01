//! Graduates who find no job for what they know and move to other cities.

use super::City;
use crate::college::COURSES;

/// What the city pays each month to a graduate without a fitting job, if it wants them to stay.
pub const PRICE: f64 = 50.0;
/// The share of those without a fitting job who leave in a month.
const RESTLESS: f64 = 0.1;
/// How many of them still do if the city pays.
const STILL_LEAVE: f64 = 0.25;

/// The share of the workers with a skill who have no job that needs it.
fn without_fitting_job(workers: u64, jobs: u64) -> f64 {
    if workers == 0 {
        return 0.0;
    }
    workers.saturating_sub(jobs) as f64 / workers as f64
}

impl City {
    pub fn pays_to_stay(&self) -> bool {
        self.training.pays_to_stay()
    }

    /// Pays graduates without a fitting job from now on, or no longer.
    pub(super) fn do_pay_to_stay(&mut self, are_paid: bool) {
        self.training.pay_to_stay(are_paid);
    }

    /// How many people with a trade and with a degree have no job that needs it.
    pub fn graduates_without_fitting_jobs(&self) -> [f64; 2] {
        let Some(report) = self.economy.labor_report() else {
            return [0.0; 2];
        };
        let (workers, jobs) = (report.supply, report.jobs);
        let shares = [
            without_fitting_job(workers.mid, jobs.mid),
            without_fitting_job(workers.high, jobs.high),
        ];
        let graduates = self.training.graduates();
        COURSES.map(|course| shares[course as usize] * graduates[course as usize])
    }

    /// How many of them would leave in a month now. People with less skills take their homes.
    pub fn graduates_leaving(&self, are_paid: bool) -> [f64; 2] {
        let share = RESTLESS * if are_paid { STILL_LEAVE } else { 1.0 };
        self.graduates_without_fitting_jobs().map(|it| it * share)
    }

    /// The end of a month. Returns what it cost.
    pub(super) fn settle_leaving(&mut self) -> f64 {
        let are_paid = self.pays_to_stay();
        let [trades, degrees] = self.graduates_without_fitting_jobs();
        self.training.say_goodbye(self.graduates_leaving(are_paid));
        if are_paid {
            PRICE * (trades + degrees)
        } else {
            0.0
        }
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

    /// A city whose first firms closed, with so many graduates whom the market knows of.
    fn with_graduates(graduates: [f64; 2]) -> City {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 1_200);
        city.training.welcome(graduates);
        pass(&mut city, 50);
        city
    }

    #[test]
    fn only_workers_beyond_the_jobs_have_no_fitting_one() {
        assert_eq!(without_fitting_job(0, 5), 0.0);
        assert_eq!(without_fitting_job(10, 12), 0.0);
        assert_eq!(without_fitting_job(10, 10), 0.0);
        assert_eq!(without_fitting_job(10, 4), 0.6);
    }

    #[test]
    fn graduates_leave_where_few_jobs_need_them() {
        let mut city = with_graduates([0.0, 8.0]);
        let report = *city.economy().labor_report().unwrap();
        assert!(report.supply.high > report.jobs.high, "{report:?}");
        let before = city.training().graduates()[1];
        let idle = city.graduates_without_fitting_jobs();
        assert_eq!(idle[0], 0.0);
        assert!(idle[1] > 0.0 && idle[1] <= before);

        let mut paying = city.clone();
        assert_eq!(city.settle_leaving(), 0.0);
        let gone = before - city.training().graduates()[1];
        assert!((gone - 0.1 * idle[1]).abs() < 1e-9);

        paying.pay_to_stay(true);
        assert!((paying.settle_leaving() - PRICE * idle[1]).abs() < 1e-9);
        let still = before - paying.training().graduates()[1];
        assert!((still - gone / 4.0).abs() < 1e-9);
    }

    #[test]
    fn nobody_leaves_a_city_without_graduates_or_with_enough_jobs() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 250);
        city.pay_to_stay(true);
        assert_eq!(city.settle_leaving(), 0.0);
        assert_eq!(city.training().graduates(), [0.0; 2]);
        // Firms are new and look for more people than there are.
        let report = city.economy().labor_report().unwrap();
        assert!(report.jobs.mid > report.supply.mid && report.jobs.high > report.supply.high);
        city.training.welcome([3.0, 2.0]);
        assert_eq!(city.settle_leaving(), 0.0);
        assert_eq!(city.training().graduates(), [3.0, 2.0]);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = with_graduates([4.0, 8.0]);
        assert!(!save(&city).contains("\"stayGrants\""));
        city.pay_to_stay(true);
        assert!(save(&city).contains("\"stayGrants\":true"));
        let mut loaded = City::load(save(&city).as_bytes()).unwrap();
        assert!(loaded.pays_to_stay());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        city.pay_to_stay(false);
        assert!(!save(&city).contains("\"stayGrants\""));
    }
}
