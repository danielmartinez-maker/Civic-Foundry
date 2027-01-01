//! What the chronicle of a city writes down.

use super::City;
use crate::chronicle::{Chronicle, Happening, Note, NoteRefusal, TICKS_PER_YEAR, Year};
use crate::elections::is_won;
use crate::referendums::{day_of, has_passed};
use crate::rescue::EMERGENCY_MONTHS;

const TICKS_PER_MONTH: u64 = 50;

impl City {
    pub fn chronicle(&self) -> &Chronicle {
        &self.chronicle
    }

    /// Keeps a note of the player, with the date of now.
    pub(super) fn do_write_note(&mut self, text: &str) -> Result<(), NoteRefusal> {
        self.chronicle.write(self.tick, text)
    }

    pub(super) fn do_remove_note(&mut self, number: usize) -> Result<Note, NoteRefusal> {
        self.chronicle.remove(number)
    }

    /// Writes down what happened in a round, after all of it did.
    pub(super) fn write_chronicle(&mut self, tick: u64) {
        let disasters = [
            (self.storm().map(|it| it.start), Happening::Storm),
            (self.flood().map(|it| it.start), Happening::Flood),
            (self.drought().map(|it| it.start), Happening::Drought),
            (
                self.recent_earthquake().map(|it| it.tick),
                Happening::Earthquake,
            ),
            (self.rescue.defaulted(), Happening::BondsUnpaid),
        ];
        for (start, what) in disasters {
            if let Some(start) = start {
                self.chronicle.note(start, what);
            }
        }
        if tick.is_multiple_of(TICKS_PER_MONTH) {
            self.end_chronicle_month(tick);
        }
        if tick.is_multiple_of(TICKS_PER_YEAR) {
            let opinion = self.public_opinion().city;
            self.chronicle.end_year(Year {
                tick,
                people: self.population() as u32,
                jobs: self.economy.employment().employed as u32,
                cash: self.treasury.balance(),
                approval: opinion.map(|it| it.approval),
            });
        }
    }

    fn end_chronicle_month(&mut self, tick: u64) {
        self.chronicle.measure(tick, self.population());
        for election in self.elections.results() {
            let what = match (election.open_seat, is_won(election)) {
                (true, true) => Happening::OpenSeatContinuity,
                (true, false) => Happening::OpenSeatChange,
                (false, true) => Happening::ElectionWon,
                (false, false) => Happening::ElectionLost,
            };
            self.chronicle.note(election.tick, what);
        }
        for referendum in self.elections.referendums().list() {
            let Some(vote) = referendum.result else {
                continue;
            };
            let what = if has_passed(&vote) {
                Happening::VotePassed
            } else {
                Happening::VoteFailed
            };
            self.chronicle.note(day_of(referendum.tick), what);
        }
        // Later months are the same emergency.
        if self.rescue.short_months() == EMERGENCY_MONTHS {
            self.chronicle.note(tick, Happening::Emergency);
        }
        let firsts = [
            (!self.transit().lines().is_empty(), Happening::Transit),
            (self.libraries.list().next().is_some(), Happening::Library),
            (self.hotels.list().next().is_some(), Happening::Hotel),
            (self.shelters.list().next().is_some(), Happening::Shelter),
            (
                self.public_homes.list().next().is_some(),
                Happening::CityHomes,
            ),
            (self.training.college().is_some(), Happening::College),
            (self.stadium.is_some(), Happening::Stadium),
        ];
        for (is_there, what) in firsts {
            if is_there {
                self.chronicle.note(tick, what);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::city::CityError;
    use crate::elections::next_after;

    fn pass(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn when(city: &City, what: Happening) -> Vec<u64> {
        let events = city.chronicle().events().filter(|it| it.1 == what);
        events.map(|it| it.0).collect()
    }

    #[test]
    fn a_city_remembers_its_size_its_votes_and_its_years() {
        let empty = City::starter().ok().unwrap();
        assert_eq!(empty.chronicle(), &Chronicle::default());
        let mut city = City::living().ok().unwrap();
        assert_eq!(when(&city, Happening::Transit), [50]);
        let election = next_after(city.tick);
        let left = u64::max(election, 1_200) - city.tick;
        pass(&mut city, left);
        assert_eq!(when(&city, Happening::Residents { people: 100 }), [50]);
        let result = city.elections().results().last().unwrap();
        let what = if is_won(result) {
            Happening::ElectionWon
        } else {
            Happening::ElectionLost
        };
        assert!(when(&city, what).contains(&result.tick));
        let years = city.chronicle().years();
        assert_eq!(years[1].tick, 1_200);
        assert!(years[1].people > 100 && years[1].jobs > 0 && years[1].approval.is_some());
    }

    #[test]
    fn each_storm_is_told_once() {
        let mut city = City::living().ok().unwrap();
        let mut storms = Vec::new();
        for _ in 0..4_000 {
            pass(&mut city, 1);
            if let Some(storm) = city.storm().filter(|_| city.tick.is_multiple_of(10)) {
                storms.push(storm.start);
            }
        }
        storms.dedup();
        assert!(!storms.is_empty());
        assert_eq!(when(&city, Happening::Storm), storms);
    }

    #[test]
    fn a_loaded_city_goes_on_in_the_same_way() {
        let mut city = City::living().ok().unwrap();
        pass(&mut city, 700);
        city.write_note("We found a town.").unwrap();
        let save = |city: &City| serde_json::to_vec(&city.saved()).unwrap();
        let mut loaded = City::load(&save(&city)).unwrap();
        assert_eq!(loaded.chronicle(), city.chronicle());
        pass(&mut city, 600);
        pass(&mut loaded, 600);
        assert_eq!(save(&loaded), save(&city));
        let mut bad = serde_json::to_value(city.saved()).unwrap();
        bad["chronicle"]["years"][0]["tick"] = serde_json::json!(7);
        let refused = City::load(bad.to_string().as_bytes());
        assert_eq!(refused.err(), Some(CityError::Damaged("chronicle")));
    }
}
