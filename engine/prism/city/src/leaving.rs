//! People who leave the city because most in their building are under stress for long.

use crate::Invalid;
use std::collections::BTreeMap;

pub use prism_domain::leaving::{SavedLeaving, SavedLeft as Left, SavedStrained, Strain};

/// If more than this share of the households in a building are under stress ...
pub const MANY: f64 = 0.5;
/// ... for so many months in a row ...
pub const LONG: u32 = 6;
/// ... this share of the people under stress there leaves each month.
pub const LEAVE: f64 = 0.02;

const TICKS_PER_MONTH: u64 = 50;
/// For how long the city counts those who left.
const YEAR: u64 = 12 * TICKS_PER_MONTH;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Leaving {
    /// For how many months most in a building are under stress, at most `LONG`.
    buildings: BTreeMap<usize, u32>,
    /// The part of a person who will leave next, as only whole people do.
    due: f64,
    left: Vec<Left>,
    stress_relocation: bool,
}

impl Leaving {
    /// `cells` is how many the map has.
    pub(crate) fn load(
        saved: Option<SavedLeaving>,
        now: u64,
        cells: usize,
    ) -> Result<Self, Invalid> {
        let Some(SavedLeaving {
            buildings,
            due,
            left,
            stress_relocation,
        }) = saved
        else {
            return Ok(Self::default());
        };
        let is_sorted = buildings.is_sorted_by(|a, b| a.cell < b.cell)
            && left.is_sorted_by(|a, b| a.tick < b.tick);
        let are_buildings = buildings
            .iter()
            .all(|it| it.cell < cells && (1..=LONG).contains(&it.months));
        let have_left = left.iter().all(|it| {
            let is_recent = it.tick <= now && it.tick.saturating_add(YEAR) > now;
            is_recent && it.tick > 0 && it.tick.is_multiple_of(TICKS_PER_MONTH) && it.people > 0
        });
        let is_empty = buildings.is_empty() && left.is_empty() && due == 0.0 && !stress_relocation;
        if !is_sorted || !are_buildings || !have_left || !(0.0..1.0).contains(&due) || is_empty {
            return Err(Invalid("leaving"));
        }
        Ok(Self {
            buildings: buildings.iter().map(|it| (it.cell, it.months)).collect(),
            due,
            left,
            stress_relocation,
        })
    }

    pub(crate) fn saved(&self, now: u64) -> Option<SavedLeaving> {
        let buildings = self.buildings.iter();
        let buildings = buildings.map(|(&cell, &months)| SavedStrained { cell, months });
        let saved = SavedLeaving {
            buildings: buildings.collect(),
            due: self.due,
            left: self.last_year(now).copied().collect(),
            stress_relocation: self.stress_relocation,
        };
        (saved != SavedLeaving::default()).then_some(saved)
    }

    pub fn stress_relocation(&self) -> bool {
        self.stress_relocation
    }

    pub(crate) fn choose_stress_relocation(&mut self, enabled: bool) {
        self.stress_relocation = enabled;
    }

    /// Who left in the year up to a tick, the first month first.
    pub fn last_year(&self, now: u64) -> impl Iterator<Item = &Left> {
        self.left.iter().filter(move |it| it.tick + YEAR > now)
    }

    /// Whether most people in a building are under stress for so long that some leave.
    pub fn is_leaving(&self, cell: usize) -> bool {
        self.buildings.get(&cell).is_some_and(|&it| it >= LONG)
    }

    /// In how many buildings that is so.
    pub fn buildings(&self) -> usize {
        self.buildings.values().filter(|it| **it >= LONG).count()
    }

    /// Counts a month for the buildings in which most are under stress now.
    pub(crate) fn follow(&mut self, strained: impl Iterator<Item = usize>) {
        self.buildings = strained
            .map(|cell| {
                let months = self.buildings.get(&cell).copied().unwrap_or(0);
                (cell, u32::min(LONG, months + 1))
            })
            .collect();
    }

    /// How many leave now if so many want to. The rest waits for the next month.
    pub(crate) fn take(&mut self, people: f64) -> u32 {
        self.due += people;
        let whole = self.due.floor();
        self.due -= whole;
        whole as u32
    }

    pub(crate) fn note(&mut self, left: Left) {
        self.left.retain(|it| it.tick + YEAR > left.tick);
        match self.left.last_mut() {
            // A save from when people left in the tick that ends a month.
            Some(last) if last.tick == left.tick => last.people += left.people,
            _ => self.left.push(left),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_buildings_with_long_stress_lose_people() {
        let mut leaving = Leaving::default();
        for month in 1..=LONG {
            assert!(!leaving.is_leaving(3), "{month}");
            leaving.follow([3, 5].into_iter());
        }
        assert!(leaving.is_leaving(3) && !leaving.is_leaving(4));
        assert_eq!(leaving.buildings(), 2);
        // One better month is enough to start again.
        leaving.follow([5].into_iter());
        leaving.follow([3, 5].into_iter());
        assert!(!leaving.is_leaving(3) && leaving.is_leaving(5));
    }

    #[test]
    fn only_whole_people_leave_and_nobody_is_forgotten() {
        let mut leaving = Leaving::default();
        let left: Vec<u32> = (0..8).map(|_| leaving.take(0.375)).collect();
        assert_eq!(left, [0, 0, 1, 0, 0, 1, 0, 1]);
        assert_eq!(leaving.due, 0.0);
    }

    fn sample() -> Leaving {
        let mut leaving = Leaving::default();
        leaving.follow([3, 5].into_iter());
        leaving.take(0.5);
        for tick in [50, 100, 650] {
            leaving.note(Left {
                tick,
                people: 2,
                cause: Strain::Work,
            });
        }
        leaving
    }

    #[test]
    fn a_month_is_written_down_once() {
        // Saves can be from when people left in the tick that ends a month.
        let mut leaving = sample();
        let again = Left {
            tick: 650,
            people: 3,
            cause: Strain::Work,
        };
        leaving.note(again);
        let months = leaving.last_year(650).map(|it| (it.tick, it.people));
        assert_eq!(months.collect::<Vec<_>>(), [(100, 2), (650, 5)]);
    }

    #[test]
    fn a_year_later_those_who_left_do_not_count() {
        let leaving = sample();
        let ticks = |now| leaving.last_year(now).map(|it| it.tick).collect::<Vec<_>>();
        assert_eq!(ticks(650), [100, 650]);
        assert_eq!(ticks(700), [650]);
        assert_eq!(leaving.saved(700).unwrap().left.len(), 1);
    }

    #[test]
    fn saves_only_have_what_can_be() {
        let load = |saved| Leaving::load(Some(saved), 660, 10);
        let good = sample().saved(660).unwrap();
        assert_eq!(load(good.clone()), Ok(sample()));
        assert_eq!(Leaving::load(None, 660, 10), Ok(Leaving::default()));
        assert_eq!(Leaving::default().saved(660), None);
        let changes: [&dyn Fn(&mut SavedLeaving); 11] = [
            &|it| *it = SavedLeaving::default(),
            &|it| it.buildings.reverse(),
            &|it| it.buildings[1].cell = 10,
            &|it| it.buildings[0].months = 0,
            &|it| it.buildings[0].months = LONG + 1,
            &|it| it.due = 1.0,
            &|it| it.due = f64::NAN,
            &|it| it.left.reverse(),
            &|it| it.left[0].tick = 50,
            &|it| it.left[1].tick = 700,
            &|it| it.left[1].people = 0,
        ];
        for (index, change) in changes.into_iter().enumerate() {
            let mut bad = good.clone();
            change(&mut bad);
            assert_eq!(load(bad), Err(Invalid("leaving")), "{index}");
        }
    }
}
