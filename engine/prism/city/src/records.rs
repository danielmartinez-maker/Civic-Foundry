//! Things with numbered names that are open for a while. The game keeps them as
//! history afterwards, in blocks that copies of a city share.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::sync::Arc;

use prism_domain::cadastre::id_order::{compare_ids, id_key};
use prism_domain::js_math::MAX_SAFE_INTEGER;

use crate::ecs::{Column, Lookup};

pub(crate) trait Record {
    /// Before the number in every name.
    const PREFIX: &'static str;

    fn name(&self) -> &str;

    fn is_open(&self) -> bool;
}

/// Two records share a name, or have one that is still to be given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct InvalidRecords;

/// The name of a record. Names that the game made take no memory of their own. They are in the
/// order of their texts.
pub(crate) struct Name<T> {
    text: Text,
    of: PhantomData<fn() -> T>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Text {
    /// After the prefix.
    Number(u64),
    /// Only old saves have others.
    Other(Arc<str>),
}

impl<T: Record> Name<T> {
    pub fn new(text: &str) -> Self {
        let number =
            given_number(T::PREFIX, text).and_then(|_| text[T::PREFIX.len()..].parse().ok());
        let text = number.map_or_else(|| Text::Other(text.into()), Text::Number);
        let of = PhantomData;
        Self { text, of }
    }

    fn numbered(number: u64) -> Self {
        let text = Text::Number(number);
        let of = PhantomData;
        Self { text, of }
    }

    pub fn text(&self) -> String {
        match &self.text {
            Text::Number(number) => format!("{}{number}", T::PREFIX),
            Text::Other(text) => text.to_string(),
        }
    }
}

impl<T> Clone for Name<T> {
    fn clone(&self) -> Self {
        let text = self.text.clone();
        Self { text, of: self.of }
    }
}

impl<T> std::fmt::Debug for Name<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.text.fmt(f)
    }
}

impl<T> PartialEq for Name<T> {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
    }
}

impl<T> Eq for Name<T> {}

impl<T> Hash for Name<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.text.hash(state);
    }
}

impl<T: Record> Ord for Name<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        if let (Text::Number(a), Text::Number(b)) = (&self.text, &other.text) {
            return compare_digits(*a, *b);
        }
        let [a, b] = [self, other].map(Self::text);
        // Some texts that differ have the same place in the order of the game.
        compare_ids(&a, &b).then_with(|| a.cmp(&b))
    }
}

impl<T: Record> PartialOrd for Name<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Texts put 10 before 2.
fn compare_digits(a: u64, b: u64) -> Ordering {
    let digits = |number: u64| number.checked_ilog10().unwrap_or_default();
    let longest = digits(a).max(digits(b));
    let aligned = |number: u64| u128::from(number) * 10_u128.pow(longest - digits(number));
    aligned(a).cmp(&aligned(b)).then_with(|| a.cmp(&b))
}

/// Copies share what has not changed since, also all that is over.
#[derive(Clone, Debug)]
pub(crate) struct Records<T> {
    entries: Column<Option<T>>,
    /// Entries without a record.
    free: Vec<u32>,
    by_name: Lookup<Name<T>, u32>,
    open: BTreeMap<Name<T>, u32>,
    next_number: u64,
}

impl<T: Record + Clone> Records<T> {
    pub fn load(
        saved: impl IntoIterator<Item = T>,
        next_number: u64,
    ) -> Result<Self, InvalidRecords> {
        if !(1..=MAX_SAFE_INTEGER as u64).contains(&next_number) {
            return Err(InvalidRecords);
        }
        let mut records = Self {
            entries: Column::default(),
            free: Vec::new(),
            by_name: Lookup::default(),
            open: BTreeMap::new(),
            next_number,
        };
        for record in saved {
            let is_reused = given_number(T::PREFIX, record.name())
                .is_some_and(|number| number >= next_number as f64);
            let name = Name::new(record.name());
            if is_reused || records.by_name.contains_key(&name) {
                return Err(InvalidRecords);
            }
            records.insert(name, record);
        }
        Ok(records)
    }

    fn insert(&mut self, name: Name<T>, record: T) {
        let entry = self.free.pop().unwrap_or(self.entries.len() as u32);
        if record.is_open() {
            self.open.insert(name.clone(), entry);
        }
        self.by_name.insert(name, entry);
        self.entries.put(entry as usize, Some(record));
    }

    pub fn next_number(&self) -> u64 {
        self.next_number
    }

    /// Adds a record under the next name, and returns that.
    pub fn add(&mut self, record: impl FnOnce(String) -> T) -> Name<T> {
        let name = Name::numbered(self.next_number);
        self.next_number += 1;
        self.insert(name.clone(), record(name.text()));
        name
    }

    pub fn get(&self, name: &str) -> Option<&T> {
        self.named(&Name::new(name))
    }

    pub fn named(&self, name: &Name<T>) -> Option<&T> {
        self.entries[*self.by_name.get(name)? as usize].as_ref()
    }

    /// Changes a record, which may close it. Closed ones stay closed.
    pub fn change<R>(&mut self, name: &str, change: impl FnOnce(&mut T) -> R) -> Option<R> {
        let name = Name::new(name);
        let entry = *self.by_name.get(&name)?;
        let record = self.entries.edit(entry as usize).as_mut()?;
        let result = change(record);
        if !record.is_open() {
            self.open.remove(&name);
        }
        Some(result)
    }

    /// Changes all records, without closing any.
    pub fn change_all(&mut self, change: impl FnMut(&mut T)) {
        self.entries.edit_all().flatten().for_each(change);
    }

    /// In no order that means anything.
    pub fn all(&self) -> impl Iterator<Item = &T> {
        self.entries.iter().flatten()
    }

    /// In the order of their names.
    pub fn open(&self) -> impl Iterator<Item = &T> {
        let entries = self.open.values();
        entries.filter_map(|&entry| self.entries[entry as usize].as_ref())
    }

    pub fn open_by_name(&self) -> Vec<&T> {
        self.open().collect()
    }

    /// Those for which this holds, in the order of their names.
    pub fn open_if(&self, mut holds: impl FnMut(&T) -> bool) -> Vec<&T> {
        self.open().filter(|record| holds(record)).collect()
    }

    pub fn all_by_name(&self) -> Vec<&T> {
        let mut records: Vec<_> = self.all().collect();
        records.sort_by_cached_key(|record| id_key(record.name()));
        records
    }

    /// Returns the names of those removed, in their order.
    pub fn remove_if(&mut self, mut is_removed: impl FnMut(&T) -> bool) -> Vec<String> {
        let entries = self.entries.iter().enumerate();
        let removed = entries.filter(|(_, it)| it.as_ref().is_some_and(&mut is_removed));
        let removed: Vec<_> = removed.map(|(entry, _)| entry).collect();
        let mut names = Vec::with_capacity(removed.len());
        for entry in removed {
            if let Some(record) = self.entries.edit(entry).take() {
                let name = Name::new(record.name());
                self.open.remove(&name);
                self.by_name.remove(&name);
                self.free.push(entry as u32);
                names.push(name);
            }
        }
        names.sort_unstable();
        names.iter().map(Name::text).collect()
    }
}

/// Where a record is kept makes no difference.
impl<T: Record + Clone + PartialEq> PartialEq for Records<T> {
    fn eq(&self, other: &Self) -> bool {
        let mut names = self.by_name.keys();
        self.next_number == other.next_number
            && self.by_name.count() == other.by_name.count()
            && names.all(|name| self.named(name) == other.named(name))
            && self.open.keys().eq(other.open.keys())
    }
}

/// The number in a name that the game made, however large.
pub(crate) fn given_number(prefix: &str, name: &str) -> Option<f64> {
    let digits = name.strip_prefix(prefix)?;
    let is_number = digits.bytes().all(|byte| byte.is_ascii_digit());
    if !is_number || digits.starts_with('0') {
        return None;
    }
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use prism_world::random::SeededRandom;

    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    struct Task {
        name: String,
        work: u32,
        is_open: bool,
    }

    impl Record for Task {
        const PREFIX: &'static str = "Task:";

        fn name(&self) -> &str {
            &self.name
        }

        fn is_open(&self) -> bool {
            self.is_open
        }
    }

    fn task(name: String, work: u32) -> Task {
        let is_open = !work.is_multiple_of(3);
        Task {
            name,
            work,
            is_open,
        }
    }

    fn records(saved: &[&str], next: u64) -> Result<Records<Task>, InvalidRecords> {
        Records::load(saved.iter().map(|it| task((*it).into(), 1)), next)
    }

    #[test]
    fn names_are_in_the_order_of_their_texts() {
        let numbers = (1..130_u64).chain([999, 1_000, 9_007_199_254_740_991]);
        let mut texts: Vec<_> = numbers.map(|it| format!("Task:{it}")).collect();
        let others = [
            "Task:05", "Task:0", "Task:", "Task:1a", "a", "zebra", "task:7", "Task:+7",
        ];
        texts.extend(others.map(String::from));
        texts.push(format!("Task:1{}", "0".repeat(30)));
        texts.reverse();
        let mut names: Vec<_> = texts.iter().map(|it| Name::<Task>::new(it)).collect();
        names.sort();
        texts.sort_by_cached_key(|it| id_key(it));
        assert!(names.iter().map(Name::text).eq(texts));
    }

    #[test]
    fn it_keeps_what_a_plain_list_would() {
        let mut random = SeededRandom::new(9);
        let mut below = |most: usize| (random.next_f64() * most as f64) as usize;
        let mut records = records(&["Task:3", "odd", "Task:12"], 20).unwrap();
        let mut list: Vec<Task> = ["Task:3", "odd", "Task:12"]
            .map(|it| task(it.into(), 1))
            .into();
        for step in 0..2_000 {
            match below(10) {
                0..6 => {
                    let name = records.add(|name| task(name, step)).text();
                    list.push(task(name, step));
                }
                6..9 if !list.is_empty() => {
                    let at = below(list.len());
                    let change = |task: &mut Task| {
                        task.work += 1;
                        task.is_open &= !task.work.is_multiple_of(4);
                    };
                    records.change(&list[at].name, change).unwrap();
                    change(&mut list[at]);
                }
                _ => {
                    let is_gone = |task: &Task| (task.work + step).is_multiple_of(97);
                    let gone = list.extract_if(.., |it| is_gone(it));
                    let mut gone: Vec<_> = gone.map(|it| it.name).collect();
                    gone.sort_by_cached_key(|name| id_key(name));
                    assert_eq!(records.remove_if(is_gone), gone);
                    assert!(gone.iter().all(|name| records.get(name).is_none()));
                }
            }
        }
        assert!(list.len() > 300);
        list.sort_by_cached_key(|it| id_key(&it.name));
        let list: Vec<_> = list.iter().collect();
        assert_eq!(records.all_by_name(), list);
        let open: Vec<_> = list.into_iter().filter(|it| it.is_open).collect();
        assert_eq!(records.open_by_name(), open);

        // The same after a save, where all are kept in another place.
        let saved = records.all_by_name().into_iter().cloned();
        let again = Records::load(saved, records.next_number()).unwrap();
        assert_eq!(again, records);
        let first = open[0].name.clone();
        records.change(&first, |it| it.work += 1);
        assert_ne!(again, records);
    }

    #[test]
    fn copies_share_all_but_what_changed() {
        let mut records = records(&[], 1).unwrap();
        for work in 0..2_000 {
            records.add(|name| task(name, work));
        }
        let copy = records.clone();
        records.change("Task:700", |it| it.work = 5);
        let blocks = records.entries.blocks().len();
        assert_eq!(records.entries.shared_blocks(&copy.entries), blocks - 1);
        assert_eq!(copy.get("Task:700").unwrap().work, 699);
    }

    #[test]
    fn names_are_unique_and_not_still_to_be_given() {
        assert!(records(&["Task:4", "Task:5"], 6).is_ok());
        assert!(records(&["Task:4", "Task:4"], 6).is_err());
        assert!(records(&["Task:6"], 6).is_err());
        assert!(records(&[], 0).is_err());
        assert!(records(&["odd", "odd"], 6).is_err());
    }
}
