//! A session as a file: the city from before the first edit, what the player did since, and
//! a mark of what came of it. Whoever gets one can play it again and see the same.

use crate::city::City;
use crate::journal::Entry;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

/// Of the file. Edits only get a new meaning with a new number.
const FORMAT: u32 = 1;
/// More would take hours.
const MOST_TICKS: u64 = 100_000;

#[derive(Debug, PartialEq, Eq)]
pub enum Broken {
    /// Not a recording, or from a newer version.
    File,
    /// The city at the start cannot be opened.
    Start,
    /// The edits are not in order, or too many ticks are missing.
    Ticks,
    /// An edit is refused, which was not when it was recorded.
    Refused { number: usize, tick: u64 },
    /// A tick that was possible is not any more.
    Tick { tick: u64, system: &'static str },
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recording {
    recording: u32,
    start: Box<RawValue>,
    edits: Vec<Entry>,
    /// The tick at which it ends.
    end: u64,
    /// The mark of the city at the end.
    mark: String,
}

/// FNV-1a with 64 bits of the city as it is saved, whatever its speed.
pub fn mark(city: &City) -> Option<String> {
    let mut city = city.clone();
    city.set_speed(0.0);
    let hash = city
        .save_file()?
        .iter()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
        });
    Some(format!("{hash:016x}"))
}

impl Recording {
    /// The session of a city so far. `None` if nobody changed anything yet.
    pub fn of(city: &City) -> Option<Self> {
        let journal = city.journal();
        if journal.entries().is_empty() {
            return None;
        }
        let start = String::from_utf8(journal.first_save()?.to_vec()).ok()?;
        Some(Self {
            recording: FORMAT,
            start: RawValue::from_string(start).ok()?,
            edits: journal.entries().to_vec(),
            end: city.tick,
            mark: mark(city)?,
        })
    }

    pub fn file(&self) -> Option<Vec<u8>> {
        serde_json::to_vec(self).ok()
    }

    pub fn open(file: &[u8]) -> Result<Self, Broken> {
        let recording: Self = serde_json::from_slice(file).map_err(|_| Broken::File)?;
        if recording.recording != FORMAT {
            return Err(Broken::File);
        }
        Ok(recording)
    }

    pub fn edits(&self) -> &[Entry] {
        &self.edits
    }

    /// The mark that the city had when this was recorded.
    pub fn mark(&self) -> &str {
        &self.mark
    }

    /// Plays all of it again. `look` sees the city after each tick.
    pub fn play(&self, mut look: impl FnMut(&City)) -> Result<City, Broken> {
        let mut city = City::load(self.start.get().as_bytes()).map_err(|_| Broken::Start)?;
        let ticks = self.edits.iter().map(|it| it.tick);
        let is_in_order = ticks.clone().is_sorted()
            && ticks.clone().all(|it| (city.tick..=self.end).contains(&it));
        let length = self.end.checked_sub(city.tick);
        if !is_in_order || length.is_none_or(|it| it > MOST_TICKS) {
            return Err(Broken::Ticks);
        }
        let mut edits = self.edits.iter().zip(1..).peekable();
        loop {
            while let Some((entry, number)) = edits.next_if(|(it, _)| it.tick == city.tick) {
                if !city.redo(&entry.edit) {
                    let tick = entry.tick;
                    return Err(Broken::Refused { number, tick });
                }
            }
            if city.tick >= self.end {
                return Ok(city);
            }
            let tick = city.tick + 1;
            city.step().map_err(|error| Broken::Tick {
                tick,
                system: error.system,
            })?;
            look(&city);
        }
    }

    /// The first tick after which the cities of two recordings differ. Slow, as it compares
    /// all that they save.
    pub fn first_difference(&self, other: &Self) -> Result<Option<u64>, Broken> {
        let mut marks = Vec::new();
        self.play(|city| marks.push((city.tick, mark(city))))?;
        let mut expected = marks.into_iter();
        let mut first = None;
        other.play(|city| {
            let now = (city.tick, mark(city));
            if first.is_none() && expected.next() != Some(now) {
                first = Some(city.tick);
            }
        })?;
        Ok(first.or(expected.next().map(|(tick, _)| tick)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn played() -> City {
        let mut city = City::living().ok().unwrap();
        for tick in 0..60 {
            match tick {
                5 => city.set_water_price(1.0).unwrap(),
                20 => city.publish_books(true),
                _ => {}
            }
            city.step().unwrap();
        }
        city
    }

    #[test]
    fn nothing_to_record_without_an_edit() {
        let mut city = City::living().ok().unwrap();
        city.step().unwrap();
        assert!(Recording::of(&city).is_none());
        // Nor with one that is refused.
        assert!(city.set_water_price(-1.0).is_err());
        assert!(Recording::of(&city).is_none());
    }

    #[test]
    fn a_file_plays_the_same_session_again() {
        let mut city = played();
        let file = Recording::of(&city).unwrap().file().unwrap();
        let recording = Recording::open(&file).unwrap();
        let mut again = recording.play(|_| {}).unwrap();
        assert_eq!(mark(&again).as_deref(), Some(recording.mark()));
        for city in [&mut city, &mut again] {
            city.set_speed(1.0);
        }
        assert!(again.save_file() == city.save_file());
        // Its journal is the same too, so it can be recorded again.
        assert_eq!(again.journal().entries(), city.journal().entries());
    }

    #[test]
    fn flipped_command_is_detected_at_first_differing_tick() {
        let recording = Recording::of(&played()).unwrap();
        assert_eq!(recording.first_difference(&recording), Ok(None));
        let text = String::from_utf8(recording.file().unwrap()).unwrap();
        let flipped = text.replace(r#""isPublic":true"#, r#""isPublic":false"#);
        assert_ne!(text, flipped);
        let flipped = Recording::open(flipped.as_bytes()).unwrap();
        let tick = recording.edits()[1].tick + 1;
        assert_eq!(recording.first_difference(&flipped), Ok(Some(tick)));
        assert_ne!(
            mark(&flipped.play(|_| {}).unwrap()).unwrap(),
            flipped.mark()
        );
    }

    #[test]
    fn broken_recordings_are_refused() {
        let recording = Recording::of(&played()).unwrap();
        let text = String::from_utf8(recording.file().unwrap()).unwrap();
        let first = recording.edits()[0].tick;
        let opened = |from: &str, to: &str| {
            assert!(text.contains(from), "{from}");
            Recording::open(text.replace(from, to).as_bytes())
        };
        let played = |from: &str, to: &str| opened(from, to).unwrap().play(|_| {}).unwrap_err();
        assert_eq!(Recording::open(b"{}").unwrap_err(), Broken::File);
        let newer = opened(r#""recording":1,"#, r#""recording":2,"#);
        assert_eq!(newer.unwrap_err(), Broken::File);
        let end = format!(r#""end":{},"#, recording.end);
        assert_eq!(played(&end, r#""end":1,"#), Broken::Ticks);
        assert_eq!(played(&end, r#""end":9000000,"#), Broken::Ticks);
        let refused = Broken::Refused {
            number: 1,
            tick: first,
        };
        assert_eq!(played(r#""price":1.0"#, r#""price":-1.0"#), refused);
    }
}
