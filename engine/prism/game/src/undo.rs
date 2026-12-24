//! Taking back what players did with tools on the map.
//!
//! The city from before each edit is kept the way it would be saved, so what follows from
//! there is the same as if the edit had never been made.

use std::collections::VecDeque;

use prism_city::city::City;

use crate::tools::{self, Tool, ToolSpec};

const TICKS_PER_MONTH: u64 = 50;
/// All that happened since the edit is lost, so an old one stays.
const LONGEST: u64 = 12 * TICKS_PER_MONTH;
const MOST_STEPS: usize = 10;
/// The usual map takes about 5 MB for each edit, and a big one more.
const MOST_BYTES: usize = 60_000_000;

const NOTHING: &str = "there is nothing to undo";
const UNREADABLE: &str = "the city from before that edit cannot be read";

#[derive(Debug)]
struct Step {
    label: &'static str,
    tick: u64,
    before: Vec<u8>,
}

/// The last edits, with the newest at the end.
#[derive(Debug, Default)]
pub struct Undo {
    steps: VecDeque<Step>,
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
        let before = city.save_file();
        let told = tools::drag(city, spec, cells)?;
        match before {
            Some(before) => self.remember(spec.label, city.tick, before),
            // Going back to an earlier edit instead would surprise.
            None => self.steps.clear(),
        }
        Ok(told)
    }

    fn remember(&mut self, label: &'static str, tick: u64, before: Vec<u8>) {
        self.steps.push_back(Step {
            label,
            tick,
            before,
        });
        let mut bytes: usize = self.steps.iter().map(|it| it.before.len()).sum();
        while self.steps.len() > MOST_STEPS || (self.steps.len() > 1 && bytes > MOST_BYTES) {
            bytes -= self.steps.pop_front().map_or(0, |it| it.before.len());
        }
    }

    /// The last edit, if it is not too old.
    fn last(&self, tick: u64) -> Option<&Step> {
        let last = self.steps.back()?;
        (tick.saturating_sub(last.tick) <= LONGEST).then_some(last)
    }

    /// What the player would take back now, and how much time with it.
    pub fn offer(&self, tick: u64) -> Option<String> {
        let last = self.last(tick)?;
        let past = match tick.saturating_sub(last.tick).div_ceil(TICKS_PER_MONTH) {
            0 => String::new(),
            1 => ", and go back 1 month".to_owned(),
            months => format!(", and go back {months} months"),
        };
        Some(format!("Undo {}{past}", last.label))
    }

    /// The city from before the last edit, and what to tell the player. It runs as fast as
    /// the one of now.
    pub fn take_back(&mut self, city: &City) -> Result<(City, String), &'static str> {
        let label = self.last(city.tick).ok_or(NOTHING)?.label;
        let step = self.steps.pop_back().ok_or(NOTHING)?;
        let mut before = City::load(&step.before).map_err(|_| UNREADABLE)?;
        before.set_speed(city.speed());
        Ok((before, format!("{label} undone.")))
    }
}

#[cfg(test)]
mod tests {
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
        // A road from corner to corner costs more than there is.
        let last = city.world.terrain().grid.width * city.world.terrain().grid.height - 1;
        let road = undo.use_tool(&mut city, spec("road-arterial"), [0, last]);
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
}
