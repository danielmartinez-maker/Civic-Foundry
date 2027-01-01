//! Taking back what players did on the map and chose in the panels, and doing it again.
//!
//! The city from before each edit is kept the way it would be saved, so what follows from
//! there is the same as if the edit had never been made.

use std::collections::VecDeque;

use prism_city::city::City;
use prism_city::journal::Journal;

use crate::tools::{self, Tool, ToolSpec};

const TICKS_PER_MONTH: u64 = 50;
/// All that happened since the edit is lost, so an old one stays.
const LONGEST: u64 = 12 * TICKS_PER_MONTH;
const MOST_STEPS: usize = 10;
/// The usual map takes about 5 MB for each edit, and a big one more.
const MOST_BYTES: usize = 60_000_000;

const NOTHING: &str = "there is nothing to undo";
const NOTHING_UNDONE: &str = "there is nothing to redo";
const UNREADABLE: &str = "the city from then cannot be read";
const UNSAVED: &str = "the city as it is now cannot be kept for undo and redo";
const MISSING: &str = "that action history checkpoint is not available";

/// The city from before an edit, the way it would be saved, and what players did until then.
#[derive(Clone, Debug)]
pub struct Before {
    save: Vec<u8>,
    journal: Journal,
    tick: u64,
}

impl Before {
    pub fn of(city: &City) -> Option<Self> {
        Some(Self {
            save: city.save_file()?,
            journal: city.journal().clone(),
            tick: city.tick,
        })
    }

    /// It runs as fast as the one of now.
    fn open(&self, speed: f64) -> Result<City, &'static str> {
        let mut city = City::load(&self.save).map_err(|_| UNREADABLE)?;
        city.set_speed(speed);
        city.go_on_with(self.journal.clone());
        Ok(city)
    }
}

#[derive(Debug)]
struct Step {
    label: &'static str,
    tick: u64,
    before: Before,
    /// Whether it set a value, so that another one at the same moment takes its place.
    has_value: bool,
}

/// What a player chose outside of the map.
#[derive(Debug, Clone, Copy)]
pub struct Choice {
    pub label: &'static str,
    /// Whether it sets a value, like a tax, and does not add something, like a bond.
    pub has_value: bool,
}

/// The two directions in which a player can browse existing checkpoints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Undo,
    Redo,
}

/// A checkpoint's label, restored tick and the time discarded to reach it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HistoryEntry {
    pub label: &'static str,
    pub tick: u64,
    pub ticks_lost: u64,
}

impl HistoryEntry {
    /// Exact in-game months, given the clock's 50 ticks per month.
    pub fn play_lost(self) -> String {
        let months = self.ticks_lost / TICKS_PER_MONTH;
        let hundredths = self.ticks_lost % TICKS_PER_MONTH * 2;
        let amount = match hundredths {
            0 => months.to_string(),
            value if value.is_multiple_of(10) => format!("{months}.{}", value / 10),
            value => format!("{months}.{value:02}"),
        };
        let unit = if self.ticks_lost == TICKS_PER_MONTH {
            "month"
        } else {
            "months"
        };
        format!("{amount} {unit}")
    }
}

/// The last edits, with the newest at the end.
#[derive(Debug, Default)]
pub struct Undo {
    steps: VecDeque<Step>,
    /// Those that were taken back, with the last one at the end. They have the city from
    /// when that was done, and the tick to which it went back.
    undone: Vec<Step>,
}

impl Undo {
    /// Uses a tool like [`tools::drag`], and remembers the city from before if that worked.
    pub fn use_tool(
        &mut self,
        city: &mut City,
        spec: &ToolSpec,
        cells: [usize; 2],
    ) -> Result<String, &'static str> {
        if matches!(spec.tool, Tool::Inspect) {
            return tools::drag(city, spec, cells);
        }
        let before = Before::of(city);
        let told = tools::drag(city, spec, cells)?;
        self.undone.clear();
        match before {
            Some(before) => self.remember(spec.label, city.tick, before, false),
            // Going back to an earlier edit instead would surprise.
            None => self.steps.clear(),
        }
        Ok(told)
    }

    /// Remembers the city from before a choice, if the choice changed anything.
    pub fn chose(&mut self, city: &City, choice: Choice, before: Option<Before>) {
        let Some(before) = before else {
            self.undone.clear();
            self.steps.clear();
            return;
        };
        let now = city.save_file();
        if now.as_ref() == Some(&before.save) {
            return;
        }
        self.undone.clear();
        // Those who try out values want to go back to the one from before all of them.
        let is_next = |it: &&Step| {
            it.has_value && choice.has_value && it.label == choice.label && it.tick == city.tick
        };
        if let Some(last) = self.steps.back().filter(is_next) {
            if now.as_ref() == Some(&last.before.save) {
                self.steps.pop_back();
            }
            return;
        }
        self.remember(choice.label, city.tick, before, choice.has_value);
    }

    fn remember(&mut self, label: &'static str, tick: u64, before: Before, has_value: bool) {
        self.steps.push_back(Step {
            label,
            tick,
            before,
            has_value,
        });
        let mut bytes: usize = self.steps.iter().map(|it| it.before.save.len()).sum();
        while self.steps.len() > MOST_STEPS || (self.steps.len() > 1 && bytes > MOST_BYTES) {
            bytes -= self.steps.pop_front().map_or(0, |it| it.before.save.len());
        }
    }

    /// Visit real checkpoints in order of use. Time discarded accumulates at each
    /// fork, including when a redo would replace play along a temporary timeline.
    fn checkpoints(&self, direction: Direction, tick: u64) -> impl Iterator<Item = (&Step, u64)> {
        let mut undo = self.steps.iter().rev();
        let mut redo = self.undone.iter().rev();
        let mut from = tick;
        let mut lost = 0_u64;
        std::iter::from_fn(move || {
            let step = match direction {
                Direction::Undo => undo.next(),
                Direction::Redo => redo.next(),
            }?;
            lost = lost.saturating_add(from.saturating_sub(step.tick));
            from = step.before.tick;
            (lost <= LONGEST).then_some((step, lost))
        })
        .fuse()
    }

    /// The prefix reachable without discarding more than twelve months of play.
    pub fn history(&self, direction: Direction, tick: u64) -> Vec<HistoryEntry> {
        self.checkpoints(direction, tick)
            .map(|(step, ticks_lost)| HistoryEntry {
                label: step.label,
                tick: step.before.tick,
                ticks_lost,
            })
            .collect()
    }

    /// What the player would take back now, and how much time with it.
    pub fn offer(&self, tick: u64) -> Option<String> {
        let (last, lost) = self.checkpoints(Direction::Undo, tick).next()?;
        let past = match lost.div_ceil(TICKS_PER_MONTH) {
            0 => String::new(),
            1 => ", and go back 1 month".to_owned(),
            months => format!(", and go back {months} months"),
        };
        Some(format!("Undo {}{past}", last.label))
    }

    /// The city from before the last edit, and what to tell the player.
    pub fn take_back(&mut self, city: &City) -> Result<(City, String), &'static str> {
        self.restore(city, Direction::Undo, 1)
    }

    /// What the player would do again now, and how much play since then would go.
    pub fn offer_redo(&self, tick: u64) -> Option<String> {
        let (next, lost) = self.checkpoints(Direction::Redo, tick).next()?;
        let past = match lost.div_ceil(TICKS_PER_MONTH) {
            0 => String::new(),
            1 => ", and lose 1 month since then".to_owned(),
            months => format!(", and lose {months} months since then"),
        };
        Some(format!("Redo {}{past}", next.label))
    }

    /// The city as it was when the last edit was undone, and what to tell the player.
    pub fn do_again(&mut self, city: &City) -> Result<(City, String), &'static str> {
        self.restore(city, Direction::Redo, 1)
    }

    /// Restore the chosen step, counted from one in the chosen direction. Validate
    /// availability and both city snapshots before moving any history. We transfer
    /// intermediate snapshot ownership rather than loading or replaying each one.
    pub fn restore(
        &mut self,
        city: &City,
        direction: Direction,
        depth: usize,
    ) -> Result<(City, String), &'static str> {
        let unavailable = match (direction, depth) {
            (Direction::Undo, 1) => NOTHING,
            (Direction::Redo, 1) => NOTHING_UNDONE,
            _ => MISSING,
        };
        let index = depth.checked_sub(1).ok_or(unavailable)?;
        let (step, _) = self
            .checkpoints(direction, city.tick)
            .nth(index)
            .ok_or(unavailable)?;
        let label = step.label;
        let result = step.before.open(city.speed())?;
        let mut prior = Before::of(city).ok_or(UNSAVED)?;

        match direction {
            Direction::Undo => {
                for mut step in self.steps.drain(self.steps.len() - depth..).rev() {
                    std::mem::swap(&mut step.before, &mut prior);
                    self.undone.push(step);
                }
            }
            Direction::Redo => {
                let picked = self.undone.split_off(self.undone.len() - depth);
                for step in picked.into_iter().rev() {
                    let before = std::mem::replace(&mut prior, step.before);
                    self.remember(step.label, before.tick, before, false);
                }
            }
        }

        let told = match (direction, depth) {
            (Direction::Undo, 1) => format!("{label} undone."),
            (Direction::Redo, 1) => format!("{label} done again."),
            (Direction::Undo, _) => format!("Took back {depth} edits through {label}."),
            (Direction::Redo, _) => format!("Redid {depth} edits through {label}."),
        };
        Ok((result, told))
    }
}

#[cfg(test)]
mod tests {
    use prism_city::recording::{Recording, mark};

    use super::*;
    use crate::tools::TOOLS;

    fn spec(id: &str) -> &'static ToolSpec {
        TOOLS.iter().find(|it| it.id == id).unwrap()
    }

    fn save(city: &City) -> String {
        serde_json::to_string(&city.saved()).unwrap()
    }

    fn play(city: &mut City, ticks: u64) {
        for _ in 0..ticks {
            city.step().unwrap();
        }
    }

    fn set_tax(undo: &mut Undo, city: &mut City, rate: f64) {
        let before = Before::of(city);
        let mut rates = *city.taxes().rates();
        rates.residential = rate;
        city.set_taxes(rates).unwrap();
        let choice = Choice {
            label: "Tax on homes",
            has_value: true,
        };
        undo.chose(city, choice, before);
    }

    #[test]
    fn a_failed_restore_does_not_remove_history() {
        let mut city = City::starter().ok().unwrap();
        let mut undo = Undo::default();
        assert_eq!(zone(&mut undo, &mut city, 1), 1);
        let edited = save(&city);
        undo.steps.back_mut().unwrap().before.save.clear();

        assert_eq!(undo.take_back(&city).err(), Some(UNREADABLE));
        assert_eq!(
            undo.offer(city.tick).as_deref(),
            Some("Undo Residential zone")
        );
        assert!(undo.offer_redo(city.tick).is_none());
        assert_eq!(save(&city), edited);
    }

    #[test]
    fn jump_restores_the_whole_checkpoint_and_keeps_intermediate_steps() {
        let mut city = City::starter().ok().unwrap();
        city.set_speed(0.0);
        let mut undo = Undo::default();
        let start = save(&city);
        assert_eq!(zone(&mut undo, &mut city, 1), 1);
        play(&mut city, 51);
        let zoned = save(&city);
        set_tax(&mut undo, &mut city, 0.2);
        play(&mut city, 9);
        let changed = save(&city);
        let journal = city.journal().clone();
        city.set_speed(2.0);

        let entries = undo.history(Direction::Undo, city.tick);
        assert_eq!(
            entries,
            [
                HistoryEntry {
                    label: "Tax on homes",
                    tick: 51,
                    ticks_lost: 9,
                },
                HistoryEntry {
                    label: "Residential zone",
                    tick: 0,
                    ticks_lost: 60,
                },
            ]
        );
        assert_eq!(entries[1].play_lost(), "1.2 months");
        city = undo.restore(&city, Direction::Undo, 2).unwrap().0;
        assert_eq!(city.speed(), 2.0);
        city.set_speed(0.0);
        assert_eq!(save(&city), start);
        assert!(city.journal().entries().is_empty());
        assert!(undo.offer(city.tick).is_none());
        city = undo.do_again(&city).unwrap().0;
        assert_eq!(save(&city), zoned);
        city = undo.do_again(&city).unwrap().0;
        assert_eq!(save(&city), changed);
        assert_eq!(*city.journal(), journal);
    }

    #[test]
    fn redo_history_accounts_for_play_that_it_replaces_along_each_branch() {
        let mut city = City::starter().ok().unwrap();
        let mut undo = Undo::default();
        assert_eq!(zone(&mut undo, &mut city, 1), 1);
        play(&mut city, 60);
        set_tax(&mut undo, &mut city, 0.2);
        play(&mut city, 10);
        let original = save(&city);

        city = undo.take_back(&city).unwrap().0;
        play(&mut city, 5);
        let temporary = save(&city);
        city = undo.take_back(&city).unwrap().0;
        play(&mut city, 12);
        let before_redo = save(&city);
        let entries = undo.history(Direction::Redo, city.tick);
        assert_eq!(
            entries
                .iter()
                .map(|it| (it.tick, it.ticks_lost))
                .collect::<Vec<_>>(),
            [(65, 12), (70, 17)]
        );
        city = undo.restore(&city, Direction::Redo, 2).unwrap().0;
        assert_eq!(save(&city), original);
        city = undo.take_back(&city).unwrap().0;
        assert_eq!(save(&city), temporary);
        city = undo.take_back(&city).unwrap().0;
        assert_eq!(save(&city), before_redo);
    }

    #[test]
    fn history_omits_unreachable_steps_and_rejects_out_of_range_selection() {
        let mut city = City::starter().ok().unwrap();
        let mut undo = Undo::default();
        assert_eq!(zone(&mut undo, &mut city, 1), 1);
        play(&mut city, 1);
        set_tax(&mut undo, &mut city, 0.2);

        assert_eq!(undo.history(Direction::Undo, LONGEST).len(), 2);
        assert_eq!(undo.history(Direction::Undo, LONGEST + 1).len(), 1);
        assert!(undo.history(Direction::Undo, LONGEST + 2).is_empty());
        for depth in [0, 3, usize::MAX] {
            assert_eq!(
                undo.restore(&city, Direction::Undo, depth).err(),
                Some(MISSING)
            );
        }
        assert_eq!(undo.history(Direction::Undo, city.tick).len(), 2);
        assert!(undo.history(Direction::Redo, city.tick).is_empty());
    }

    #[test]
    fn a_choice_is_a_step_between_edits_on_the_map() {
        let mut city = City::starter().ok().unwrap();
        let mut undo = Undo::default();
        zone(&mut undo, &mut city, 1);
        let before = save(&city);
        set_tax(&mut undo, &mut city, 0.2);
        let after = save(&city);
        let tick = city.tick;
        play(&mut city, 60);

        let offer = undo.offer(city.tick).unwrap();
        assert_eq!(offer, "Undo Tax on homes, and go back 2 months");
        city = undo.take_back(&city).unwrap().0;
        assert_eq!(save(&city), before);
        assert!(undo.offer(city.tick).unwrap().contains("zone"));
        assert_eq!(undo.offer_redo(city.tick).unwrap(), "Redo Tax on homes");
        city = undo.do_again(&city).unwrap().0;
        assert_eq!(city.tick, tick + 60);
        assert_ne!(save(&city), after);
    }

    #[test]
    fn undo_truncates_journal_and_restores_prior_state() {
        let mut city = City::starter().ok().unwrap();
        let mut undo = Undo::default();
        set_tax(&mut undo, &mut city, 0.2);
        play(&mut city, 3);
        let first = city.journal().clone();
        zone(&mut undo, &mut city, 1);
        assert_eq!(city.journal().entries().len(), 2);
        play(&mut city, 3);
        let both = city.journal().clone();

        city = undo.take_back(&city).unwrap().0;
        assert_eq!(*city.journal(), first);
        play(&mut city, 5);
        let recording = Recording::of(&city).unwrap();
        assert_eq!(mark(&recording.play(|_| {}).unwrap()), mark(&city));
        city = undo.do_again(&city).unwrap().0;
        assert_eq!(*city.journal(), both);
    }

    #[test]
    fn values_that_are_tried_out_at_one_moment_are_one_step() {
        let mut city = City::starter().ok().unwrap();
        let mut undo = Undo::default();
        let before = save(&city);
        for rate in [0.15, 0.2, 0.05] {
            set_tax(&mut undo, &mut city, rate);
        }
        assert_eq!(undo.steps.len(), 1);
        play(&mut city, 1);
        set_tax(&mut undo, &mut city, 0.1);
        assert_eq!(undo.steps.len(), 2);
        city = undo.take_back(&city).unwrap().0;
        city = undo.take_back(&city).unwrap().0;
        assert_eq!(save(&city), before);
    }

    #[test]
    fn a_choice_that_changes_nothing_is_no_step() {
        let mut city = City::starter().ok().unwrap();
        let mut undo = Undo::default();
        let usual = city.taxes().rates().residential;
        set_tax(&mut undo, &mut city, usual);
        assert!(undo.offer(city.tick).is_none());
        // Nor is a value that is put back at once.
        set_tax(&mut undo, &mut city, 0.2);
        set_tax(&mut undo, &mut city, usual);
        assert!(undo.offer(city.tick).is_none());
    }

    #[test]
    fn the_same_deed_twice_is_two_steps() {
        let mut city = City::starter().ok().unwrap();
        let mut undo = Undo::default();
        let deed = Choice {
            label: "New line",
            has_value: false,
        };
        for _ in 0..2 {
            let before = Before::of(&city);
            let kind = prism_domain::transit::TransitMode::Bus;
            city.create_line(kind, "Line");
            undo.chose(&city, deed, before);
        }
        assert_eq!(undo.steps.len(), 2);
        city = undo.take_back(&city).unwrap().0;
        assert_eq!(city.transit().lines().len(), 1);
    }

    /// Where no other road can be built, as there is one.
    fn old_road(city: &City) -> usize {
        let mut roads = city.roads().cells().iter();
        roads.position(Option::is_some).unwrap()
    }

    /// Zones one free cell after another, and returns how often that worked.
    fn zone(undo: &mut Undo, city: &mut City, count: usize) -> usize {
        let cells = 0..city.world.terrain().grid.width * city.world.terrain().grid.height;
        let tool = spec("zone-residential");
        cells
            .filter(|&cell| undo.use_tool(city, tool, [cell, cell]).is_ok())
            .take(count)
            .count()
    }

    #[test]
    fn a_city_goes_on_as_if_the_edit_was_never_made() {
        let mut city = City::starter().ok().unwrap();
        play(&mut city, 30);
        let before = save(&city);
        let mut undo = Undo::default();
        assert_eq!(zone(&mut undo, &mut city, 1), 1);
        play(&mut city, 120);

        let (mut back, _) = undo.take_back(&city).unwrap();
        assert_eq!(save(&back), before);
        let mut other = City::starter().ok().unwrap();
        play(&mut other, 30);
        play(&mut back, 120);
        play(&mut other, 120);
        assert_eq!(save(&back), save(&other));
    }

    #[test]
    fn edits_are_taken_back_one_after_another() {
        let mut city = City::starter().ok().unwrap();
        let start = save(&city);
        let mut undo = Undo::default();
        zone(&mut undo, &mut city, 1);
        let one = save(&city);
        zone(&mut undo, &mut city, 1);

        city = undo.take_back(&city).unwrap().0;
        assert_eq!(save(&city), one);
        city = undo.take_back(&city).unwrap().0;
        assert_eq!(save(&city), start);
        assert_eq!(undo.take_back(&city).err(), Some(NOTHING));
    }

    #[test]
    fn only_edits_that_worked_can_be_taken_back() {
        let mut city = City::starter().ok().unwrap();
        let mut undo = Undo::default();
        zone(&mut undo, &mut city, 1);
        let zoned = save(&city);
        undo.use_tool(&mut city, spec("inspect"), [0, 0]).unwrap();
        let old = old_road(&city);
        let road = undo.use_tool(&mut city, spec("road-arterial"), [old; 2]);
        assert!(road.is_err());
        assert_eq!(save(&city), zoned);

        city = undo.take_back(&city).unwrap().0;
        assert_ne!(save(&city), zoned);
        assert_eq!(undo.take_back(&city).err(), Some(NOTHING));
    }

    #[test]
    fn players_see_what_goes_back_and_how_far() {
        let mut city = City::starter().ok().unwrap();
        let mut undo = Undo::default();
        assert_eq!(undo.offer(city.tick), None);
        zone(&mut undo, &mut city, 1);
        let start = city.tick;
        let offer = |ticks| undo.offer(start + ticks);
        assert_eq!(offer(0).as_deref(), Some("Undo Residential zone"));
        assert_eq!(
            offer(1).as_deref(),
            Some("Undo Residential zone, and go back 1 month")
        );
        assert_eq!(
            offer(120).as_deref(),
            Some("Undo Residential zone, and go back 3 months")
        );
        assert!(offer(LONGEST).is_some());
        assert_eq!(offer(LONGEST + 1), None);
    }

    #[test]
    fn an_old_edit_stays() {
        let mut city = City::starter().ok().unwrap();
        let mut undo = Undo::default();
        zone(&mut undo, &mut city, 1);
        play(&mut city, LONGEST + 1);
        assert_eq!(undo.take_back(&city).err(), Some(NOTHING));
    }

    #[test]
    fn the_speed_stays_and_only_the_last_edits_are_kept() {
        let mut city = City::starter().ok().unwrap();
        let mut undo = Undo::default();
        city.set_speed(1.0);
        assert_eq!(zone(&mut undo, &mut city, MOST_STEPS + 3), MOST_STEPS + 3);
        city.set_speed(0.0);
        let mut count = 0;
        while let Ok((back, _)) = undo.take_back(&city) {
            assert_eq!(back.speed(), 0.0);
            city = back;
            count += 1;
        }
        assert_eq!(count, MOST_STEPS);
    }

    #[test]
    fn what_was_undone_can_be_done_again() {
        let mut city = City::starter().ok().unwrap();
        let mut undo = Undo::default();
        assert_eq!(undo.offer_redo(city.tick), None);
        zone(&mut undo, &mut city, 1);
        play(&mut city, 60);
        let one = save(&city);
        zone(&mut undo, &mut city, 1);
        play(&mut city, 70);
        let two = save(&city);

        for _ in 0..2 {
            city = undo.take_back(&city).unwrap().0;
            city = undo.take_back(&city).unwrap().0;
            let offer = undo.offer_redo(city.tick);
            assert_eq!(offer.as_deref(), Some("Redo Residential zone"));
            city = undo.do_again(&city).unwrap().0;
            assert_eq!(save(&city), one);
            let (again, told) = undo.do_again(&city).unwrap();
            assert_eq!(told, "Residential zone done again.");
            city = again;
            assert_eq!(save(&city), two);
            assert_eq!(undo.do_again(&city).err(), Some(NOTHING_UNDONE));
        }
        // It goes on as it would have.
        let mut other = City::load(two.as_bytes()).unwrap();
        play(&mut other, 60);
        play(&mut city, 60);
        assert_eq!(save(&city), save(&other));
    }

    #[test]
    fn undo_brings_back_what_a_redo_replaced() {
        let mut city = City::starter().ok().unwrap();
        let mut undo = Undo::default();
        zone(&mut undo, &mut city, 1);
        city = undo.take_back(&city).unwrap().0;
        play(&mut city, 60);
        let played = save(&city);
        let offer = undo.offer_redo(city.tick);
        let text = "Redo Residential zone, and lose 2 months since then";
        assert_eq!(offer.as_deref(), Some(text));
        city.set_speed(1.0);
        city = undo.do_again(&city).unwrap().0;
        assert_eq!(city.speed(), 1.0);
        city.set_speed(0.0);
        city = undo.take_back(&city).unwrap().0;
        let mut before = City::load(played.as_bytes()).unwrap();
        before.set_speed(0.0);
        assert_eq!(save(&city), save(&before));
        play(&mut city, LONGEST);
        assert!(undo.offer_redo(city.tick).is_some());
        play(&mut city, 1);
        assert_eq!(undo.offer_redo(city.tick), None);
    }

    #[test]
    fn another_edit_ends_what_can_be_done_again() {
        let mut city = City::starter().ok().unwrap();
        let mut undo = Undo::default();
        zone(&mut undo, &mut city, 1);
        city = undo.take_back(&city).unwrap().0;
        // One that is refused does not.
        let old = old_road(&city);
        let road = undo.use_tool(&mut city, spec("road-arterial"), [old; 2]);
        assert!(road.is_err());
        assert!(undo.offer_redo(city.tick).is_some());
        zone(&mut undo, &mut city, 1);
        assert_eq!(undo.offer_redo(city.tick), None);
        assert_eq!(undo.do_again(&city).err(), Some(NOTHING_UNDONE));
    }

    #[test]
    fn undo_and_redo_keep_no_more_cities_than_before() {
        let mut city = City::starter().ok().unwrap();
        let mut undo = Undo::default();
        zone(&mut undo, &mut city, MOST_STEPS + 2);
        for _ in 0..3 {
            while let Ok((back, _)) = undo.take_back(&city) {
                city = back;
                assert_eq!(undo.steps.len() + undo.undone.len(), MOST_STEPS);
            }
            while let Ok((again, _)) = undo.do_again(&city) {
                city = again;
                assert_eq!(undo.steps.len() + undo.undone.len(), MOST_STEPS);
            }
        }
    }
}
