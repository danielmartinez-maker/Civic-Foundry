//! One thing that is known about each entity of a kind.

use std::ops::Index;
use std::sync::{Arc, Mutex, PoisonError};

use super::changes::Changes;
use super::workers::Workers;

/// How many entries are copied together.
pub const BLOCK: usize = 256;

/// A list in blocks. A copy shares all blocks, and a change copies only the one that it is in.
#[derive(Clone, Debug)]
pub struct Column<T> {
    /// All of them are full but the last.
    blocks: Vec<Arc<Vec<T>>>,
    changes: Changes,
}

impl<T> Default for Column<T> {
    fn default() -> Self {
        Self {
            blocks: Vec::new(),
            changes: Changes::default(),
        }
    }
}

impl<T> Column<T> {
    pub fn len(&self) -> usize {
        self.blocks
            .last()
            .map_or(0, |last| (self.blocks.len() - 1) * BLOCK + last.len())
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    pub fn get(&self, entry: usize) -> Option<&T> {
        self.blocks.get(entry / BLOCK)?.get(entry % BLOCK)
    }

    pub fn last(&self) -> Option<&T> {
        self.blocks.last()?.last()
    }

    /// The last ones, or all if there are fewer.
    pub fn tail(&self, count: usize) -> impl ExactSizeIterator<Item = &T> {
        let len = self.len();
        (len.saturating_sub(count)..len).map(|entry| &self[entry])
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> + Clone {
        self.blocks.iter().flat_map(|block| block.iter())
    }

    /// To go through several columns or on several threads. Each has `BLOCK` entries but the
    /// last.
    pub fn blocks(&self) -> impl ExactSizeIterator<Item = &[T]> {
        self.blocks.iter().map(|block| block.as_slice())
    }

    pub fn changes(&self) -> &Changes {
        &self.changes
    }

    /// How many blocks two copies still share.
    pub fn shared_blocks(&self, other: &Self) -> usize {
        let pairs = self.blocks.iter().zip(&other.blocks);
        pairs.filter(|(a, b)| Arc::ptr_eq(a, b)).count()
    }
}

impl<T: Clone> Column<T> {
    /// Adds an entry after the last.
    pub fn push(&mut self, value: T) {
        self.put(self.len(), value);
    }

    /// Sets an entry, or adds it if it is the one after the last.
    ///
    /// # Panics
    ///
    /// If it is farther away than that.
    pub fn put(&mut self, entry: usize, value: T) {
        let len = self.len();
        assert!(entry <= len, "entry {entry} of {len}");
        if entry < len {
            *self.edit(entry) = value;
            return;
        }
        if entry.is_multiple_of(BLOCK) {
            self.blocks.push(Arc::default());
        }
        let last = self.blocks.last_mut().expect("a block was added");
        Arc::make_mut(last).push(value);
        self.changes.note(entry, len + 1);
    }

    /// For a change of an entry. It counts as changed, whatever is done with it.
    ///
    /// # Panics
    ///
    /// If there is no such entry, as with a slice.
    pub fn edit(&mut self, entry: usize) -> &mut T {
        self.changes.note(entry, self.len());
        &mut Arc::make_mut(&mut self.blocks[entry / BLOCK])[entry % BLOCK]
    }

    /// For changes of most entries. All of them count as changed, and all blocks are copied.
    pub fn edit_all(&mut self) -> impl Iterator<Item = &mut T> {
        self.changes.note_all();
        let blocks = self.blocks.iter_mut();
        blocks.flat_map(|block| Arc::make_mut(block).iter_mut())
    }

    /// The same on several cores. Each block is a part of the work, with a sum of its own that
    /// starts with the default. Returns these sums, in the order of the blocks.
    pub(crate) fn edit_blocks<S: Default + Send>(
        &mut self,
        workers: &Workers,
        edit: impl Fn(&mut S, &mut T) + Sync,
    ) -> Vec<S>
    where
        T: Send + Sync,
    {
        self.changes.note_all();
        let blocks: Vec<_> = self.blocks.iter_mut().map(Mutex::new).collect();
        workers.map(
            blocks.len(),
            || (),
            |(), at| {
                // Nobody else has this block, so the lock is only to say so.
                let mut block = blocks[at].lock().unwrap_or_else(PoisonError::into_inner);
                let mut sum = S::default();
                for it in Arc::make_mut(*block) {
                    edit(&mut sum, it);
                }
                sum
            },
        )
    }
}

/// What changed when makes no difference.
impl<T: PartialEq> PartialEq for Column<T> {
    fn eq(&self, other: &Self) -> bool {
        self.iter().eq(other.iter())
    }
}

impl<T> Index<usize> for Column<T> {
    type Output = T;

    fn index(&self, entry: usize) -> &T {
        &self.blocks[entry / BLOCK][entry % BLOCK]
    }
}

/// A new column. Kept lists of another one must not read it, as marks do not say of which column
/// they are.
impl<T> FromIterator<T> for Column<T> {
    fn from_iter<I: IntoIterator<Item = T>>(values: I) -> Self {
        let mut values = values.into_iter();
        let next = || {
            let block: Vec<T> = values.by_ref().take(BLOCK).collect();
            (!block.is_empty()).then(|| Arc::new(block))
        };
        Self {
            blocks: std::iter::from_fn(next).collect(),
            changes: Changes::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use prism_world::random::SeededRandom;

    use super::*;

    #[test]
    fn a_change_copies_one_block() {
        let first: Column<u32> = (0..1_000).collect();
        let mut second = first.clone();
        assert_eq!(first.shared_blocks(&second), 4);
        *second.edit(300) = 7;
        assert_eq!(first.shared_blocks(&second), 3);
        assert_eq!((first[300], second[300]), (300, 7));
        *second.edit(301) = 8;
        assert_eq!(first.shared_blocks(&second), 3);
        second.put(1_000, 9);
        assert_eq!(first.shared_blocks(&second), 2);
        assert!(first.iter().copied().eq(0..1_000));
    }

    #[test]
    fn it_is_like_a_list() {
        let mut random = SeededRandom::new(3);
        let mut below = |most: usize| (random.next_f64() * most as f64) as usize;
        let (mut column, mut list) = (Column::default(), Vec::new());
        for step in 0..3_000 {
            let entry = below(list.len() + 1);
            if below(3) == 0 || entry == list.len() {
                column.put(list.len(), step);
                list.push(step);
            } else {
                *column.edit(entry) += 1;
                list[entry] += 1;
            }
            assert_eq!(column.len(), list.len());
        }
        assert!(list.len() > BLOCK * 3);
        assert!(column.iter().eq(&list));
        assert!(column.blocks().flatten().eq(&list));
        assert_eq!(column.get(list.len()), None);
        assert_eq!(column.last(), list.last());
        assert!(column.tail(300).eq(&list[list.len() - 300..]));
        assert_eq!(column.tail(list.len() + 9).len(), list.len());
        column.edit_all().for_each(|it| *it += 1);
        assert!(column.iter().copied().eq(list.iter().map(|it| it + 1)));
    }

    #[test]
    fn exactly_full_blocks_have_no_empty_one_after_them() {
        let column: Column<usize> = (0..BLOCK * 2).collect();
        assert_eq!((column.len(), column.blocks().len()), (BLOCK * 2, 2));
        let empty = Column::<usize>::default();
        assert!(empty.is_empty() && empty.get(0).is_none());
    }

    #[test]
    fn several_workers_edit_blocks_as_one_does() {
        let column: Column<u64> = (0..1_000).collect();
        let edited = [1, 4].map(|count| {
            let mut copy = column.clone();
            let mark = copy.changes().now();
            let sums = copy.edit_blocks(&Workers::threads(count), |sum: &mut u64, it| {
                *it += 1;
                *sum += *it;
            });
            assert_eq!(copy.changes().since(mark), None);
            assert_eq!(sums.len(), 4);
            assert_eq!(sums.iter().sum::<u64>(), copy.iter().sum::<u64>());
            (sums, copy.iter().copied().collect::<Vec<_>>())
        });
        assert_eq!(edited[0], edited[1]);
        assert_eq!(edited[0].1, (1..=1_000).collect::<Vec<_>>());
        assert_eq!(column[0], 0, "a copy that changes leaves others alone");
    }

    #[test]
    fn edits_and_additions_are_noted() {
        let mut column: Column<u32> = (0..10).collect();
        let mark = column.changes().now();
        let _ = (column[1], column.get(2), column.iter().count());
        assert_eq!(column.changes().since(mark), Some(&[][..]));
        *column.edit(4) = 1;
        column.put(5, 1);
        column.put(10, 1);
        assert_eq!(column.changes().since(mark), Some(&[4, 5, 10][..]));
        column.edit_all().for_each(drop);
        assert_eq!(column.changes().since(mark), None);
    }
}
