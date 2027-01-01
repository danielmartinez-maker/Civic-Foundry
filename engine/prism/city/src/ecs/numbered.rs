//! Entities whose numbers are never used again, and that are gone through in that order.

use std::fmt::Debug;

use super::changes::Changes;
use super::column::Column;
use super::workers::Workers;

/// Holes are closed once there are so many of them, and they are one entry in `HOLES`.
const FEWEST_HOLES: usize = 64;
const HOLES: usize = 4;

/// Each has a higher number than the one before. Who goes away leaves a hole, so the others
/// stay where they are until `tidy`.
#[derive(Clone, Debug)]
pub struct Numbered<T, N = u32> {
    /// The numbers of all entries, also of holes.
    numbers: Column<N>,
    rows: Column<Option<T>>,
    count: usize,
}

impl<T, N> Default for Numbered<T, N> {
    fn default() -> Self {
        Self {
            numbers: Column::default(),
            rows: Column::default(),
            count: 0,
        }
    }
}

impl<T, N: Copy + Ord + Into<u64>> Numbered<T, N> {
    /// How many there are, without holes.
    pub fn count(&self) -> usize {
        self.count
    }

    /// How many entries there are, with holes.
    pub fn entries(&self) -> usize {
        self.rows.len()
    }

    /// Which entries changed. `tidy` makes this another list, for new readers.
    pub fn changes(&self) -> &Changes {
        self.rows.changes()
    }

    pub fn get(&self, entry: usize) -> Option<&T> {
        self.rows.get(entry)?.as_ref()
    }

    /// Where the one with this number is.
    pub fn entry_of(&self, number: N) -> Option<usize> {
        let len = self.numbers.len();
        let numbers = [self.numbers.get(0)?, self.numbers.get(len - 1)?];
        // Each number is higher than the one before, so few are possible, and only one if none
        // was left out.
        let [below, above] = numbers.map(|&it| it.into());
        let wanted = number.into();
        let most = wanted.checked_sub(below)?.min(len as u64 - 1) as usize;
        let after = above.checked_sub(wanted)?.min(len as u64 - 1) as usize;
        let (mut first, mut end) = (len - 1 - after, most + 1);
        while first < end {
            let middle = first.midpoint(end);
            if self.numbers[middle] < number {
                first = middle + 1;
            } else {
                end = middle;
            }
        }
        let is_there = self.numbers.get(first) == Some(&number) && self.rows[first].is_some();
        is_there.then_some(first)
    }

    /// In the order of the numbers.
    pub fn iter(&self) -> impl Iterator<Item = &T> + Clone {
        self.rows.iter().flatten()
    }

    /// The same, with where they are.
    pub fn enumerate(&self) -> impl Iterator<Item = (usize, &T)> + Clone {
        let rows = self.rows.iter().enumerate();
        rows.filter_map(|(entry, it)| Some((entry, it.as_ref()?)))
    }
}

impl<T: Clone, N: Copy + Debug + Ord + Into<u64>> Numbered<T, N> {
    /// Adds one after all others, and returns where it is.
    ///
    /// # Panics
    ///
    /// If its number is not the highest yet.
    pub fn push(&mut self, number: N, value: T) -> usize {
        let is_next = self.numbers.last().is_none_or(|&last| last < number);
        assert!(is_next, "number {number:?} was used before");
        self.numbers.push(number);
        self.rows.push(Some(value));
        self.count += 1;
        self.rows.len() - 1
    }

    /// For a change of one of them.
    pub fn edit(&mut self, entry: usize) -> Option<&mut T> {
        self.get(entry)?;
        self.rows.edit(entry).as_mut()
    }

    /// For changes of most of them.
    pub fn edit_all(&mut self) -> impl Iterator<Item = (usize, &mut T)> {
        let rows = self.rows.edit_all().enumerate();
        rows.filter_map(|(entry, it)| Some((entry, it.as_mut()?)))
    }

    /// See `Column::edit_blocks`.
    pub(crate) fn edit_blocks<S: Default + Send>(
        &mut self,
        workers: &Workers,
        edit: impl Fn(&mut S, &mut T) + Sync,
    ) -> Vec<S>
    where
        T: Send + Sync,
    {
        let edit = |sum: &mut S, it: &mut Option<T>| {
            if let Some(it) = it {
                edit(sum, it);
            }
        };
        self.rows.edit_blocks(workers, edit)
    }

    pub fn remove(&mut self, entry: usize) -> Option<T> {
        self.get(entry)?;
        self.count -= 1;
        self.rows.edit(entry).take()
    }

    /// Closes the holes if there are many. Returns whether it did, and the others may be
    /// elsewhere now.
    pub fn tidy(&mut self) -> bool {
        let holes = self.entries() - self.count;
        if holes < FEWEST_HOLES || holes * HOLES < self.entries() {
            return false;
        }
        let there = self.numbers.iter().zip(self.rows.iter());
        let there = there.filter(|(_, it)| it.is_some());
        let (numbers, rows): (Vec<N>, Vec<Option<T>>) =
            there.map(|(&number, it)| (number, it.clone())).unzip();
        self.numbers = numbers.into_iter().collect();
        self.rows = rows.into_iter().collect();
        true
    }
}

/// Where the holes are makes no difference.
impl<T: PartialEq, N: Copy + Ord + Into<u64>> PartialEq for Numbered<T, N> {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    #[test]
    fn a_numbered_list_is_the_same_as_a_map() {
        let mut list = Numbered::<_>::default();
        let mut map = BTreeMap::new();
        let mut tidied = 0;
        for step in 0..5_000_u32 {
            // Every third number is not used.
            let number = step + step / 2;
            list.push(number, step);
            map.insert(number, step);
            let old = step * 7 % (number + 1);
            let entry = list.entry_of(old);
            assert_eq!(entry.is_some(), map.contains_key(&old));
            if let Some(entry) = entry {
                if step % 8 == 0 {
                    *list.edit(entry).unwrap() += 1;
                    *map.get_mut(&old).unwrap() += 1;
                } else {
                    assert_eq!(list.remove(entry), map.remove(&old));
                    assert_eq!(list.get(entry), None);
                    assert_eq!(list.edit(entry), None);
                }
                tidied += u32::from(list.tidy());
            }
        }
        assert!(tidied > 3 && map.len() > 500);
        assert!(list.entries() < map.len() * 2);
        assert_eq!(list.count(), map.len());
        assert!(list.iter().eq(map.values()));
        for (number, value) in &map {
            assert_eq!(list.get(list.entry_of(*number).unwrap()), Some(value));
        }
        for (entry, value) in list.edit_all() {
            *value += entry as u32;
        }
        let sum: usize = list.enumerate().map(|(entry, _)| entry).sum();
        let before: u32 = map.values().sum();
        assert_eq!(list.iter().sum::<u32>(), before + sum as u32);
    }

    #[test]
    #[should_panic(expected = "used before")]
    fn a_number_is_used_only_once() {
        let mut list = Numbered::<_>::default();
        let entry = list.push(4, ());
        list.remove(entry);
        list.push(4, ());
    }
}
