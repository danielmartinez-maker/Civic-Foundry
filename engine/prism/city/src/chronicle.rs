//! What happened in a city and when. The chronicle only watches: nothing in the city
//! depends on it.

use crate::Invalid;
use std::collections::BTreeSet;

pub use prism_domain::chronicle::{Happening, SavedNote as Note, SavedYear as Year};
use prism_domain::chronicle::{SavedChronicle, SavedEvent};

/// The numbers of residents that are worth writing down.
pub const SIZES: [u32; 12] = [
    1, 100, 250, 500, 1_000, 2_500, 5_000, 10_000, 25_000, 50_000, 100_000, 250_000,
];
pub const TICKS_PER_YEAR: u64 = 600;
/// The oldest disasters and votes go if there are more events than this.
const MOST_EVENTS: usize = 300;
/// The oldest years go if there are more than this.
const MOST_YEARS: usize = 200;
/// Players cannot write more notes than this, as none of theirs is ever forgotten.
pub const MOST_NOTES: usize = 100;
/// The longest note, in characters.
pub const LONGEST_NOTE: usize = 200;

/// Why a note is not in the chronicle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteRefusal {
    Empty,
    TooLong,
    /// There are as many as there can be.
    Full,
    /// There is no note with this number.
    Unknown,
}

/// How a note is kept: in one line, without what nobody can see.
fn tidy(text: &str) -> String {
    let text: String = text
        .chars()
        .map(|it| if it.is_control() { ' ' } else { it })
        .collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_length(text: &str) -> bool {
    (1..=LONGEST_NOTE).contains(&text.chars().count())
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chronicle {
    events: BTreeSet<(u64, Happening)>,
    years: Vec<Year>,
    /// What the player wrote, the oldest first.
    notes: Vec<Note>,
}

/// Whether it can only happen once.
fn is_first(happening: Happening) -> bool {
    use Happening::{
        BondsUnpaid, CityHomes, College, Drought, Earthquake, ElectionLost, ElectionWon, Emergency,
        Flood, Hotel, Library, OpenSeatChange, OpenSeatContinuity, Residents, Shelter, Stadium,
        Storm, Transit, VoteFailed, VotePassed,
    };
    match happening {
        Residents { .. } | Transit | Library | Hotel | Shelter | CityHomes | College | Stadium => {
            true
        }
        ElectionWon | ElectionLost | OpenSeatContinuity | OpenSeatChange | VotePassed
        | VoteFailed | Storm | Flood | Drought | Earthquake | Emergency | BondsUnpaid => false,
    }
}

impl Chronicle {
    pub(crate) fn load(saved: Option<SavedChronicle>, now: u64) -> Result<Self, Invalid> {
        let Some(SavedChronicle {
            events,
            years,
            notes,
        }) = saved
        else {
            return Ok(Self::default());
        };
        let order = |it: &SavedEvent| (it.tick, it.happening);
        let firsts = events.iter().map(|it| it.happening);
        let firsts: Vec<_> = firsts.filter(|it| is_first(*it)).collect();
        let is_known = |it: &Happening| {
            let Happening::Residents { people } = it else {
                return true;
            };
            SIZES.contains(people)
        };
        let are_events = events.len() <= MOST_EVENTS
            && events.is_sorted_by(|a, b| order(a) < order(b))
            && events.last().is_none_or(|it| it.tick <= now)
            && firsts.iter().all(is_known)
            && firsts.iter().collect::<BTreeSet<_>>().len() == firsts.len();
        let is_year = |it: &Year| {
            it.tick > 0
                && it.tick <= now
                && it.tick.is_multiple_of(TICKS_PER_YEAR)
                && it.cash.is_finite()
                && it.approval.is_none_or(|it| (0.0..=1.0).contains(&it))
        };
        let are_years = years.len() <= MOST_YEARS
            && years.is_sorted_by(|a, b| a.tick < b.tick)
            && years.iter().all(is_year);
        let are_notes = notes.len() <= MOST_NOTES
            && notes.is_sorted_by(|a, b| a.tick <= b.tick)
            && notes.last().is_none_or(|it| it.tick <= now)
            && notes
                .iter()
                .all(|it| is_length(&it.text) && tidy(&it.text) == it.text);
        let is_empty = events.is_empty() && years.is_empty() && notes.is_empty();
        if !are_events || !are_years || !are_notes || is_empty {
            return Err(Invalid("chronicle"));
        }
        Ok(Self {
            events: events.iter().map(order).collect(),
            years,
            notes,
        })
    }

    pub(crate) fn saved(&self) -> Option<SavedChronicle> {
        let events = self.events.iter();
        let events = events.map(|&(tick, happening)| SavedEvent { tick, happening });
        (*self != Self::default()).then(|| SavedChronicle {
            events: events.collect(),
            years: self.years.clone(),
            notes: self.notes.clone(),
        })
    }

    /// The oldest first.
    pub fn events(&self) -> impl Iterator<Item = (u64, Happening)> {
        self.events.iter().copied()
    }

    /// The oldest first.
    pub fn years(&self) -> &[Year] {
        &self.years
    }

    /// What the player wrote, the oldest first.
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    /// Keeps what the player writes.
    pub(crate) fn write(&mut self, tick: u64, text: &str) -> Result<(), NoteRefusal> {
        let text = tidy(text);
        if text.is_empty() {
            return Err(NoteRefusal::Empty);
        }
        if !is_length(&text) {
            return Err(NoteRefusal::TooLong);
        }
        if self.notes.len() >= MOST_NOTES {
            return Err(NoteRefusal::Full);
        }
        self.notes.push(Note { tick, text });
        Ok(())
    }

    /// Takes out the note with this place among the others.
    pub(crate) fn remove(&mut self, number: usize) -> Result<Note, NoteRefusal> {
        if number < self.notes.len() {
            Ok(self.notes.remove(number))
        } else {
            Err(NoteRefusal::Unknown)
        }
    }

    fn has(&self, happening: Happening) -> bool {
        self.events.iter().any(|it| it.1 == happening)
    }

    /// Writes something down, unless it is there already.
    pub(crate) fn note(&mut self, tick: u64, happening: Happening) {
        if is_first(happening) && self.has(happening) {
            return;
        }
        self.events.insert((tick, happening));
        while self.events.len() > MOST_EVENTS {
            let oldest = self.events.iter().find(|it| !is_first(it.1)).copied();
            let Some(oldest) = oldest else { return };
            self.events.remove(&oldest);
        }
    }

    /// Writes down the size of the city if it never was that large. A city that grew past
    /// several sizes at once gets only the last.
    pub(crate) fn measure(&mut self, tick: u64, people: f64) {
        let known = self.events.iter().filter_map(|it| {
            let Happening::Residents { people } = it.1 else {
                return None;
            };
            Some(people)
        });
        let known = known.max().unwrap_or(0);
        let reached = SIZES.into_iter().rfind(|it| f64::from(*it) <= people);
        if let Some(people) = reached.filter(|it| *it > known) {
            self.note(tick, Happening::Residents { people });
        }
    }

    pub(crate) fn end_year(&mut self, year: Year) {
        self.years.push(year);
        let extra = self.years.len().saturating_sub(MOST_YEARS);
        self.years.drain(..extra);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn year(tick: u64) -> Year {
        Year {
            tick,
            people: 5,
            jobs: 2,
            cash: -3.5,
            approval: Some(0.5),
        }
    }

    fn sample() -> Chronicle {
        let mut chronicle = Chronicle::default();
        chronicle.measure(50, 120.0);
        chronicle.note(300, Happening::Storm);
        chronicle.note(300, Happening::ElectionWon);
        chronicle.end_year(year(600));
        chronicle.end_year(year(1200));
        chronicle.write(310, "A windy election.").unwrap();
        chronicle.write(310, "Trees fell on Elm Street.").unwrap();
        chronicle
    }

    #[test]
    fn sizes_and_firsts_are_told_once_and_the_rest_each_time() {
        let mut chronicle = sample();
        let size = |people| Happening::Residents { people };
        assert_eq!(chronicle.events().next(), Some((50, size(100))));
        for (tick, people) in [(350, 90.0), (400, 249.0), (450, 300.0), (500, 110.0)] {
            chronicle.measure(tick, people);
        }
        for tick in [500, 550] {
            chronicle.note(tick, Happening::Library);
            chronicle.note(tick, Happening::Storm);
        }
        // The same storm is still there.
        chronicle.note(550, Happening::Storm);
        let events: Vec<_> = chronicle.events().filter(|it| it.0 > 300).collect();
        let expected = [
            (450, size(250)),
            (500, Happening::Storm),
            (500, Happening::Library),
            (550, Happening::Storm),
        ];
        assert_eq!(events, expected);
    }

    #[test]
    fn players_write_tidy_notes_and_take_them_out() {
        let mut chronicle = Chronicle::default();
        for text in ["", "  \n\t "] {
            assert_eq!(chronicle.write(5, text), Err(NoteRefusal::Empty));
        }
        let long = "ñ".repeat(LONGEST_NOTE + 1);
        assert_eq!(chronicle.write(5, &long), Err(NoteRefusal::TooLong));
        assert_eq!(chronicle, Chronicle::default());
        chronicle.write(5, &long[2..]).unwrap();
        chronicle.write(7, " The  bridge\nis open.\u{7} ").unwrap();
        assert_eq!(chronicle.notes()[1].text, "The bridge is open.");
        assert_eq!(chronicle.remove(2), Err(NoteRefusal::Unknown));
        assert_eq!(chronicle.remove(0).unwrap().tick, 5);
        assert_eq!(chronicle.notes().len(), 1);
        for _ in 1..MOST_NOTES {
            chronicle.write(8, "Again").unwrap();
        }
        assert_eq!(chronicle.write(8, "Too many"), Err(NoteRefusal::Full));
        let saved = chronicle.saved();
        assert_eq!(Chronicle::load(saved, 8), Ok(chronicle));
    }

    #[test]
    fn long_chronicles_forget_old_disasters_first() {
        let mut chronicle = sample();
        for tick in 1_000..2_000 {
            chronicle.note(tick, Happening::Flood);
        }
        assert_eq!(chronicle.events().count(), MOST_EVENTS);
        assert!(chronicle.has(Happening::Residents { people: 100 }));
        assert!(!chronicle.has(Happening::Storm));
        for number in 3..=300 {
            chronicle.end_year(year(number * 600));
        }
        assert_eq!(chronicle.years().len(), MOST_YEARS);
        assert_eq!(chronicle.years().last().unwrap().tick, 180_000);
    }

    #[test]
    fn saves_only_have_what_can_be() {
        let load = |saved| Chronicle::load(Some(saved), 1_250);
        let good = sample().saved().unwrap();
        assert_eq!(load(good.clone()), Ok(sample()));
        assert_eq!(Chronicle::load(None, 0), Ok(Chronicle::default()));
        assert_eq!(Chronicle::default().saved(), None);
        let changes: [&dyn Fn(&mut SavedChronicle); 15] = [
            &|it| *it = SavedChronicle::default(),
            &|it| it.events.reverse(),
            &|it| it.events[2].tick = 1_300,
            &|it| it.events[0].happening = Happening::Residents { people: 7 },
            &|it| it.events[1] = it.events[2],
            &|it| {
                it.events[1].happening = Happening::Hotel;
                it.events[2] = SavedEvent {
                    tick: 400,
                    happening: Happening::Hotel,
                };
            },
            &|it| it.years.reverse(),
            &|it| it.years[0].tick = 610,
            &|it| it.years[0].cash = f64::NAN,
            &|it| it.years[1].approval = Some(1.5),
            &|it| it.notes[0].tick = 311,
            &|it| it.notes[1].tick = 1_300,
            &|it| it.notes[0].text.clear(),
            &|it| it.notes[0].text.push('\n'),
            &|it| it.notes[0].text = "a".repeat(LONGEST_NOTE + 1),
        ];
        for (index, change) in changes.into_iter().enumerate() {
            let mut bad = good.clone();
            change(&mut bad);
            assert_eq!(load(bad), Err(Invalid("chronicle")), "{index}");
        }
    }
}
