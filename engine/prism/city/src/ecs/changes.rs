//! What changed since somebody last looked.

/// At least so many changes are remembered, or one for each four entries if that is more.
const FEWEST_REMEMBERED: usize = 64;

/// A moment between two changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mark(u64);

/// Which entries changed, in the order in which they did. It forgets the oldest changes when
/// it would be as quick to look at everything.
#[derive(Clone, Debug)]
pub struct Changes {
    /// How many changes there were before `recent`.
    forgotten: u64,
    recent: Vec<u32>,
}

impl Default for Changes {
    /// Nobody has looked yet, so the first who does looks at everything.
    fn default() -> Self {
        Self {
            forgotten: 1,
            recent: Vec::new(),
        }
    }
}

impl Changes {
    /// An entry changed, one of `all`.
    pub fn note(&mut self, entry: usize, all: usize) {
        if self.recent.len() >= FEWEST_REMEMBERED.max(all / 4) {
            self.note_all();
        }
        self.recent.push(entry as u32);
    }

    /// Everything may have changed.
    pub fn note_all(&mut self) {
        self.forgotten += self.recent.len() as u64 + 1;
        self.recent.clear();
    }

    pub fn now(&self) -> Mark {
        Mark(self.forgotten + self.recent.len() as u64)
    }

    /// The entries that changed since then, some of them more than once. `None` if that is
    /// forgotten, and anything may have changed.
    pub fn since(&self, mark: Mark) -> Option<&[u32]> {
        let seen = mark.0.checked_sub(self.forgotten)?;
        self.recent.get(seen as usize..)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_reader_sees_every_change_once() {
        let mut changes = Changes::default();
        assert_eq!(changes.since(Mark::default()), None);
        let first = changes.now();
        changes.note(3, 10);
        let second = changes.now();
        // The same again, after somebody looked, is a change that they have not seen.
        changes.note(3, 10);
        changes.note(7, 10);
        assert_eq!(changes.since(first), Some(&[3, 3, 7][..]));
        assert_eq!(changes.since(second), Some(&[3, 7][..]));
        assert_eq!(changes.since(changes.now()), Some(&[][..]));
    }

    #[test]
    fn who_waited_too_long_looks_at_everything() {
        let mut changes = Changes::default();
        let early = changes.now();
        for entry in 0..1_000 {
            let before = changes.now();
            changes.note(entry, 400);
            // Who looks each time is told, or looks at everything. Nothing is missed.
            assert!(changes.since(before).is_none_or(|it| it == [entry as u32]));
        }
        assert_eq!(changes.since(early), None);
        assert!(changes.recent.len() <= 100);

        let before = changes.now();
        changes.note_all();
        assert_eq!(changes.since(before), None);
        assert_eq!(changes.since(changes.now()), Some(&[][..]));
    }
}
