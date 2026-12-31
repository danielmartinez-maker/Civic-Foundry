//! Things with numbered names that are open for a while. The game keeps them as
//! history afterwards.

use std::collections::{BTreeSet, HashMap};

use prism_domain::cadastre::id_order::{IdKey, id_key};
use prism_domain::js_math::MAX_SAFE_INTEGER;

pub(crate) trait Record {
    /// Before the number in every name.
    const PREFIX: &'static str;

    fn name(&self) -> &str;

    fn is_open(&self) -> bool;
}

/// Two records share a name, or have one that is still to be given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct InvalidRecords;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Records<T> {
    all: HashMap<String, T>,
    /// The names in their order, which takes long to work out.
    open: BTreeSet<(IdKey, String)>,
    next_number: u64,
}

impl<T: Record> Records<T> {
    pub fn load(
        saved: impl IntoIterator<Item = T>,
        next_number: u64,
    ) -> Result<Self, InvalidRecords> {
        if !(1..=MAX_SAFE_INTEGER as u64).contains(&next_number) {
            return Err(InvalidRecords);
        }
        let mut records = Self {
            all: HashMap::new(),
            open: BTreeSet::new(),
            next_number,
        };
        for record in saved {
            let is_reused = given_number(T::PREFIX, record.name())
                .is_some_and(|number| number >= next_number as f64);
            if is_reused || records.all.contains_key(record.name()) {
                return Err(InvalidRecords);
            }
            records.insert(record);
        }
        Ok(records)
    }

    fn insert(&mut self, record: T) {
        let name = record.name().to_owned();
        if record.is_open() {
            self.open.insert(keyed(&name));
        }
        self.all.insert(name, record);
    }

    pub fn next_number(&self) -> u64 {
        self.next_number
    }

    /// Adds a record under the next name, and returns that.
    pub fn add(&mut self, record: impl FnOnce(String) -> T) -> String {
        let name = format!("{}{}", T::PREFIX, self.next_number);
        self.next_number += 1;
        self.insert(record(name.clone()));
        name
    }

    pub fn get(&self, name: &str) -> Option<&T> {
        self.all.get(name)
    }

    /// Changes a record, which may close it. Closed ones stay closed.
    pub fn change<R>(&mut self, name: &str, change: impl FnOnce(&mut T) -> R) -> Option<R> {
        let record = self.all.get_mut(name)?;
        let result = change(record);
        if !record.is_open() {
            self.open.remove(&keyed(name));
        }
        Some(result)
    }

    /// Changes all records, without closing any.
    pub fn change_all(&mut self, change: impl FnMut(&mut T)) {
        self.all.values_mut().for_each(change);
    }

    /// In no order that means anything.
    pub fn all(&self) -> impl Iterator<Item = &T> {
        self.all.values()
    }

    /// In the order of their names.
    pub fn open(&self) -> impl Iterator<Item = &T> {
        self.open.iter().map(|(_, name)| &self.all[name])
    }

    pub fn open_by_name(&self) -> Vec<&T> {
        self.open().collect()
    }

    /// Those for which this holds, in the order of their names.
    pub fn open_if(&self, mut holds: impl FnMut(&T) -> bool) -> Vec<&T> {
        self.open().filter(|record| holds(record)).collect()
    }

    pub fn all_by_name(&self) -> Vec<&T> {
        by_name(self.all())
    }

    /// Returns the names of those removed, in their order.
    pub fn remove_if(&mut self, mut is_removed: impl FnMut(&T) -> bool) -> Vec<String> {
        let removed = self.all.extract_if(|_, record| is_removed(record));
        let mut names: Vec<_> = removed.map(|(name, _)| name).collect();
        for name in &names {
            self.open.remove(&keyed(name));
        }
        names.sort_by_cached_key(|name| id_key(name));
        names
    }
}

fn keyed(name: &str) -> (IdKey, String) {
    (id_key(name), name.to_owned())
}

fn by_name<'a, T: Record>(records: impl Iterator<Item = &'a T>) -> Vec<&'a T> {
    let mut records: Vec<_> = records.collect();
    records.sort_by_cached_key(|record| id_key(record.name()));
    records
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
