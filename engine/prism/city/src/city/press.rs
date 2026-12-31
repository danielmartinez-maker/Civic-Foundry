//! Newspapers of a city, and what they find out.

use prism_domain::press::{Event, Trouble};

use super::City;
use crate::droughts::Drought;
use crate::earthquakes::Earthquake;
use crate::elections::{FEWEST_ADULTS, is_won};
use crate::floods::Flood;
use crate::heat_waves::HeatWave;
use crate::opinion::PublicOpinion;
use crate::press::{Facts, LUCK, Press, price};
use crate::storms::Storm;
use crate::weather::hash_unit;

pub(super) const TICKS_PER_MONTH: u64 = 50;
/// Plants in a worse condition than this are news.
const WORN: f64 = 40.0;
/// So many people on the street are news.
const MANY: f64 = 10.0;
/// So much waste that nobody collected is news.
const DIRTY: f64 = 25.0;
/// So many people with the flu are news.
const SICK: f64 = 0.02;

impl City {
    pub fn press(&self) -> &Press {
        &self.press
    }

    /// Decides whether everyone can read the books of the city.
    pub(super) fn do_publish_books(&mut self, is_public: bool) {
        self.press.publish_books(is_public, self.tick);
    }

    /// What it costs each month to publish the books.
    pub fn books_price(&self) -> f64 {
        price(self.population())
    }

    /// The same, if the city does that.
    pub(crate) fn books_cost(&self) -> f64 {
        if self.press.is_public() {
            self.books_price()
        } else {
            0.0
        }
    }

    /// What everyone would think if nobody read newspapers.
    pub fn opinion_without_press(&self) -> PublicOpinion {
        self.opinion_reading(&Press::default())
    }

    /// Trouble that there is now, the most important first.
    pub fn troubles(&self) -> Vec<Trouble> {
        let plants = self.utilities.list().iter();
        let on_the_street = self.households.homeless() - self.sheltered();
        let all = [
            (Trouble::Bills, self.rescue.short_months() > 0),
            (Trouble::Homeless, on_the_street >= MANY),
            (Trouble::Waste, self.conditions.waste.backlog > DIRTY),
            (
                Trouble::Plants,
                plants.into_iter().any(|it| it.health.condition < WORN),
            ),
        ];
        let there = all.into_iter().filter(|it| it.1);
        there.map(|it| it.0).collect()
    }

    /// What happened in the month that ends now, the most important first. A vote on this day
    /// is for the next issue.
    fn events(&self, tick: u64) -> Vec<Event> {
        let results = self.elections.results().last();
        let election = results
            .filter(|it| it.tick + TICKS_PER_MONTH == tick)
            .map(|it| match (it.open_seat, is_won(it)) {
                (true, true) => Event::OpenSeatContinuity,
                (true, false) => Event::OpenSeatChange,
                (false, true) => Event::Elected,
                (false, false) => Event::Defeated,
            });
        let fate = self.fate();
        let was = |is_so: &dyn Fn(u64) -> bool| {
            (tick.saturating_sub(TICKS_PER_MONTH - 1)..=tick).any(is_so)
        };
        let is_sick = self.flu.is_there() && self.flu_report().sick > SICK * self.population();
        let others = [
            (Event::Fraud, self.has_new_scandal(tick)),
            (Event::Hurt, self.has_many_hurt(tick)),
            (
                Event::Earthquake,
                was(&|it| Earthquake::at(fate, it).is_some()),
            ),
            (
                Event::Flood,
                self.is_by_water() && was(&|it| Flood::at(fate, it).is_some()),
            ),
            (Event::Storm, was(&|it| Storm::at(fate, it).is_some())),
            (Event::HeatWave, was(&|it| HeatWave::at(fate, it).is_some())),
            (Event::Drought, was(&|it| Drought::at(fate, it).is_some())),
            (Event::Protest, self.has_new_march(tick)),
            (Event::Opponent, self.has_new_opponent(tick)),
            (Event::Reversal, self.has_new_reversal(tick)),
            (Event::Flu, is_sick),
        ];
        let others = others.into_iter().filter(|it| it.1).map(|it| it.0);
        election.into_iter().chain(others).collect()
    }

    /// The papers write about the month, if enough people live here to read them.
    pub(super) fn print_newspapers(&mut self, tick: u64) {
        let opinion = self.public_opinion().city;
        let Some(opinion) = opinion.filter(|it| it.adults >= FEWEST_ADULTS) else {
            return;
        };
        let facts = Facts {
            residents: self.population(),
            events: self.events(tick),
            troubles: self.troubles(),
            is_lucky: hash_unit(self.fate().seed, tick, "reporter") < LUCK,
        };
        self.press.print(tick, &opinion, facts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::opinion::Opinion;
    use crate::press::{PAPERS, SECRET};
    use prism_domain::compat::city_save::ByZone;
    use prism_domain::press::{SavedPress, SavedReport};

    fn save(city: &City) -> Vec<u8> {
        serde_json::to_vec(&city.saved()).unwrap()
    }

    fn after(months: u64) -> City {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, months);
        city
    }

    fn pass(city: &mut City, months: u64) {
        for _ in 0..50 * months {
            city.step().unwrap();
        }
    }

    fn support(opinion: Opinion) -> f64 {
        opinion.votes_for / (opinion.votes_for + opinion.votes_against)
    }

    #[test]
    fn papers_write_each_month_about_what_people_think() {
        let mut city = after(6);
        let issues = city.press.issues().len();
        assert!(issues >= 4, "{issues}");
        let before = city.press.clone();
        // Others move in soon after the papers were printed.
        while city.press.issues().len() == issues {
            city.step().unwrap();
        }
        let issue = city.press.issues().last().unwrap();
        assert_eq!(
            (issue.tick / 50, issue.residents),
            (city.tick / 50, city.population())
        );
        assert_eq!(city.press.issues().len(), before.issues().len() + 1);
        let leads: Vec<_> = PAPERS.iter().filter_map(|it| it.lead(issue)).collect();
        assert!(!leads.is_empty());
    }

    #[test]
    fn small_places_have_no_papers() {
        let mut city = City::starter().ok().unwrap();
        pass(&mut city, 3);
        assert_eq!(city.press, Press::default());
    }

    #[test]
    fn what_papers_write_about_matters_more() {
        let city = after(8);
        let salience = city.press.salience(city.tick);
        let with = city.public_opinion().city.unwrap();
        let without = city.opinion_without_press().city.unwrap();
        let most = (0..10)
            .max_by(|&a, &b| salience[a].total_cmp(&salience[b]))
            .unwrap();
        assert!(salience[most] > 1.0);
        let importance = |it: &Opinion| it.judgments[most].importance;
        assert!(importance(&with) > importance(&without));
        assert_eq!(with.adults, without.adults);
    }

    #[test]
    fn a_report_costs_votes() {
        let mut city = after(6);
        let before = support(city.public_opinion().city.unwrap());
        let mut press = city.press.saved().unwrap();
        press.issues.last_mut().unwrap().report = Some(SavedReport {
            trouble: Trouble::Plants,
            was_public: false,
        });
        city.press = Press::load(Some(press), city.tick).unwrap();
        let after = support(city.public_opinion().city.unwrap());
        assert!(after < before - SECRET / 2.0, "{before} {after}");
    }

    #[test]
    fn reporters_find_unpaid_bills() {
        let mut city = after(3);
        assert!(city.troubles().is_empty(), "{:?}", city.troubles());
        city.set_taxes(ByZone::default()).unwrap();
        let cash = city.treasury.balance();
        city.treasury.try_debit(cash, "Test".into()).unwrap();
        pass(&mut city, 1);
        assert_eq!(city.troubles().first(), Some(&Trouble::Bills));
        pass(&mut city, 20);
        let reports = city.press.issues().iter().filter_map(|it| it.report);
        let bills = reports.filter(|it| it.trouble == Trouble::Bills).count();
        assert_eq!(bills, 1);
    }

    #[test]
    fn public_books_cost_money_each_month() {
        let mut city = after(3);
        let mut open = City::load(&save(&city)).ok().unwrap();
        open.publish_books(true);
        pass(&mut city, 1);
        pass(&mut open, 1);
        let bill = |city: &City| city.last_settlement().service_operating_cost;
        let more = bill(&open) - bill(&city);
        assert!((90.0..200.0).contains(&more), "{more}");
        open.publish_books(false);
        assert_eq!(open.books_cost(), 0.0);
    }

    #[test]
    fn a_loaded_city_reads_the_same_papers() {
        let mut city = after(5);
        city.publish_books(true);
        pass(&mut city, 1);
        let mut loaded = City::load(&save(&city)).ok().unwrap();
        assert_eq!(save(&loaded), save(&city));
        pass(&mut city, 4);
        pass(&mut loaded, 4);
        assert_eq!(save(&loaded), save(&city));
    }

    #[test]
    fn impossible_papers_are_refused() {
        let city = after(6);
        let loads = |change: &dyn Fn(&mut SavedPress)| {
            let mut save = city.saved();
            change(save.city.press.as_mut().unwrap());
            City::load(&serde_json::to_vec(&save).unwrap()).is_ok()
        };
        let later = city.tick + 1;
        assert!(loads(&|_| ()));
        assert!(!loads(&|it| it.public_since = Some(later)));
        assert!(!loads(&|it| it.issues[0].tick = 51));
        assert!(!loads(&|it| it.issues[0].tick = later.next_multiple_of(50)));
        assert!(!loads(&|it| it.issues[1].tick = it.issues[0].tick));
        assert!(!loads(&|it| it.issues[0].residents = -1.0));
        assert!(!loads(&|it| {
            let issue = it.issues.last_mut().unwrap();
            (issue.courier, issue.ledger) = (issue.ledger, issue.courier);
        }));
        assert!(!loads(&|it| {
            let issue = it.issues.last_mut().unwrap();
            for lead in [&mut issue.courier, &mut issue.ledger]
                .into_iter()
                .flatten()
            {
                lead.satisfaction = 1.5;
            }
        }));
        assert!(!loads(&|it| {
            let first = it.issues[0];
            it.issues = vec![first; 25];
        }));
    }
}
