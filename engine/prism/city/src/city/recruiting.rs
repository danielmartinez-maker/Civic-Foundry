//! Help for people with skills who move to the city.

use super::City;
use crate::college::COURSES;

/// What the city pays for each who comes: moving, papers and a room for the first weeks.
pub const PRICE: f64 = 600.0;
/// The share of the open jobs for them that such people hear of in a month.
const HEARD_OF: f64 = 0.25;
/// No more than this share of the workers with the skill below can come in a month.
const MOST: f64 = 0.02;

impl City {
    pub fn is_recruiting(&self) -> bool {
        self.training.is_recruiting()
    }

    /// Helps people with skills to move here from now on, or no longer.
    pub(super) fn do_recruit(&mut self, recruits: bool) {
        self.training.recruit(recruits);
    }

    /// How many people with a trade and with a degree would come in a month now, if the
    /// city helps them. They move into homes instead of others who have less skills.
    pub fn newcomers(&self) -> [f64; 2] {
        let Some(report) = self.economy.labor_report() else {
            return [0.0; 2];
        };
        let open = report.skill_shortage_vacancies;
        let open = [open.mid as f64, open.high as f64];
        let graduates = self.training.graduates();
        COURSES.map(|course| {
            let at = course as usize;
            let workers = self.workers_for(course).into_iter().map(|it| it.1);
            let workers = workers.fold(0.0, |sum, it| sum + it);
            let room = f64::max(0.0, workers - graduates[at]);
            (HEARD_OF * open[at]).min(MOST * workers).min(room)
        })
    }

    /// The end of a month. Returns what it cost.
    pub(super) fn settle_recruiting(&mut self) -> f64 {
        if !self.is_recruiting() {
            return 0.0;
        }
        let came = self.newcomers();
        self.training.welcome(came);
        PRICE * (came[0] + came[1])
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
    fn people_with_skills_come_for_open_jobs_and_the_city_pays() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 150);
        let mut other = city.clone();
        assert_eq!(city.training().graduates(), [0.0; 2]);
        city.recruit(true);
        pass(&mut city, 50);
        pass(&mut other, 50);
        let came = city.training().graduates();
        let count = came[0] + came[1];
        assert!(count > 0.0);
        let less = other.treasury.balance() - city.treasury.balance();
        assert!((less - PRICE * count).abs() < 1.0, "{less} for {count}");
        pass(&mut city, 1_000);
        assert!(city.training().graduates()[0] > came[0]);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        assert!(!save(&city).contains("\"training\""));
        city.recruit(true);
        assert!(save(&city).contains("\"recruits\":true"));
        pass(&mut city, 130);
        let mut loaded = City::load(save(&city).as_bytes()).unwrap();
        assert!(loaded.is_recruiting());
        pass(&mut city, 200);
        pass(&mut loaded, 200);
        assert_eq!(save(&loaded), save(&city));
        city.recruit(false);
        assert!(!save(&city).contains("\"recruits\""));
    }
}
