//! Things found by what they are called.

use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher, Hash};
use std::sync::Arc;

/// How many entries a part has on average before there are twice as many parts.
const FULL: usize = 16;

/// A map in small parts. A copy shares all of them, and a change copies only the one that it is
/// in. For maps of thousands of entries of which a few change in a tick. Others are better off
/// as a `HashMap` or in an `Arc`.
///
/// It goes through its entries in no order that means anything, so rules must not depend on it.
#[derive(Clone, Debug)]
pub struct Lookup<K, V> {
    /// None, or a power of two.
    parts: Vec<Arc<Vec<(K, V)>>>,
    count: usize,
}

impl<K, V> Default for Lookup<K, V> {
    fn default() -> Self {
        let parts = Vec::new();
        Self { parts, count: 0 }
    }
}

impl<K, V> Lookup<K, V> {
    pub fn count(&self) -> usize {
        self.count
    }

    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> + Clone {
        let entries = self.parts.iter().flat_map(|part| part.iter());
        entries.map(|(key, value)| (key, value))
    }

    pub fn keys(&self) -> impl Iterator<Item = &K> + Clone {
        self.iter().map(|(key, _)| key)
    }

    pub fn values(&self) -> impl Iterator<Item = &V> + Clone {
        self.iter().map(|(_, value)| value)
    }
}

impl<K: Eq + Hash, V> Lookup<K, V> {
    /// The part that a key belongs in. There must be one.
    fn part_of(&self, key: &K) -> usize {
        let hash = BuildHasherDefault::<DefaultHasher>::default().hash_one(key);
        hash as usize & (self.parts.len() - 1)
    }

    /// The part and the position in it. It is the same until something is removed, or more than a
    /// key that is there already is added.
    pub(crate) fn find(&self, key: &K) -> Option<(usize, usize)> {
        if self.count == 0 {
            return None;
        }
        let part = self.part_of(key);
        let at = self.parts[part].iter().position(|it| it.0 == *key)?;
        Some((part, at))
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        let (part, at) = self.find(key)?;
        Some(&self.parts[part][at].1)
    }

    pub(crate) fn at(&self, (part, at): (usize, usize)) -> &V {
        &self.parts[part][at].1
    }

    pub fn contains_key(&self, key: &K) -> bool {
        self.find(key).is_some()
    }
}

impl<K: Clone + Eq + Hash, V: Clone> Lookup<K, V> {
    /// For a change. Its part is copied, whatever is done with it.
    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        let (part, at) = self.find(key)?;
        Some(&mut Arc::make_mut(&mut self.parts[part])[at].1)
    }

    /// See `find`.
    pub(crate) fn at_mut(&mut self, (part, at): (usize, usize)) -> &mut V {
        &mut Arc::make_mut(&mut self.parts[part])[at].1
    }

    /// For a change of what is there, or of a default if nothing is.
    pub fn get_or_default(&mut self, key: K) -> &mut V
    where
        V: Default,
    {
        let (part, at) = self
            .find(&key)
            .unwrap_or_else(|| self.add(key, V::default()));
        &mut Arc::make_mut(&mut self.parts[part])[at].1
    }

    /// Returns what was there before.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        if let Some(there) = self.get_mut(&key) {
            return Some(std::mem::replace(there, value));
        }
        self.add(key, value);
        None
    }

    /// Adds an entry with a key that is not there yet, and returns where it is.
    fn add(&mut self, key: K, value: V) -> (usize, usize) {
        if self.count == self.parts.len() * FULL {
            self.grow();
        }
        self.count += 1;
        let part = self.part_of(&key);
        let entries = Arc::make_mut(&mut self.parts[part]);
        entries.push((key, value));
        (part, entries.len() - 1)
    }

    fn grow(&mut self) {
        let parts = (self.parts.len() * 2).max(1);
        let new = (0..parts).map(|_| Arc::default()).collect();
        for part in std::mem::replace(&mut self.parts, new) {
            for (key, value) in Arc::unwrap_or_clone(part) {
                let part = self.part_of(&key);
                Arc::make_mut(&mut self.parts[part]).push((key, value));
            }
        }
    }

    pub fn remove(&mut self, key: &K) -> Option<V> {
        let (part, at) = self.find(key)?;
        self.count -= 1;
        let (_, value) = Arc::make_mut(&mut self.parts[part]).swap_remove(at);
        Some(value)
    }

    /// Removes those for which this does not hold. Parts that lose nothing are not copied.
    pub fn retain(&mut self, mut stays: impl FnMut(&K, &V) -> bool) {
        for part in &mut self.parts {
            let entries = part.iter().enumerate();
            let gone = entries.filter(|(_, (key, value))| !stays(key, value));
            let gone: Vec<_> = gone.map(|(at, _)| at).collect();
            self.count -= gone.len();
            // From the end, as the last one takes the place of one that goes.
            for at in gone.into_iter().rev() {
                Arc::make_mut(part).swap_remove(at);
            }
        }
    }
}

impl<K: Eq + Hash, V: PartialEq> PartialEq for Lookup<K, V> {
    fn eq(&self, other: &Self) -> bool {
        let mut entries = self.iter();
        self.count == other.count && entries.all(|(key, value)| other.get(key) == Some(value))
    }
}

impl<K: Clone + Eq + Hash, V: Clone> Extend<(K, V)> for Lookup<K, V> {
    fn extend<I: IntoIterator<Item = (K, V)>>(&mut self, entries: I) {
        for (key, value) in entries {
            self.insert(key, value);
        }
    }
}

impl<K: Clone + Eq + Hash, V: Clone> FromIterator<(K, V)> for Lookup<K, V> {
    fn from_iter<I: IntoIterator<Item = (K, V)>>(entries: I) -> Self {
        let mut lookup = Self::default();
        lookup.extend(entries);
        lookup
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use prism_world::random::SeededRandom;

    use super::*;

    fn shared<K, V>(a: &Lookup<K, V>, b: &Lookup<K, V>) -> usize {
        let pairs = a.parts.iter().zip(&b.parts);
        pairs.filter(|(a, b)| Arc::ptr_eq(a, b)).count()
    }

    #[test]
    fn it_is_like_a_map() {
        let mut random = SeededRandom::new(5);
        let mut below = |most: u32| (random.next_f64() * f64::from(most)) as u32;
        let (mut lookup, mut map) = (Lookup::default(), HashMap::new());
        for step in 0..20_000 {
            let key = below(900).to_string();
            match below(8) {
                0..4 => assert_eq!(lookup.insert(key.clone(), step), map.insert(key, step)),
                4..6 => assert_eq!(lookup.remove(&key), map.remove(&key)),
                6 if step % 2 == 0 => assert_eq!(lookup.get_mut(&key), map.get_mut(&key)),
                6 => {
                    *lookup.get_or_default(key.clone()) += 1;
                    *map.entry(key).or_default() += 1;
                }
                _ if step % 50 == 0 => {
                    let stays = |value: u32| value % 9 != step % 9;
                    lookup.retain(|_, value| stays(*value));
                    map.retain(|_, value| stays(*value));
                }
                _ => assert_eq!(lookup.contains_key(&key), map.contains_key(&key)),
            }
            assert_eq!(
                (lookup.count(), lookup.get(&"7".into())),
                (map.len(), map.get("7"))
            );
        }
        assert!(map.len() > 300);
        assert_eq!(
            lookup.iter().collect::<HashMap<_, _>>(),
            map.iter().collect()
        );
        assert_eq!(lookup.keys().count(), lookup.values().count());
    }

    #[test]
    fn a_change_copies_one_part() {
        let first: Lookup<u32, u32> = (0..1_000).map(|it| (it, it)).collect();
        let parts = first.parts.len();
        assert_eq!(parts, 64);
        let mut second = first.clone();
        assert_eq!(second.get_mut(&5_000), None);
        assert_eq!(second.remove(&5_000), None);
        second.retain(|_, _| true);
        assert_eq!(shared(&first, &second), parts);
        *second.get_mut(&3).unwrap() = 9;
        assert_eq!(shared(&first, &second), parts - 1);
        assert_eq!((first.get(&3), second.get(&3)), (Some(&3), Some(&9)));
        second.retain(|&key, _| key != 70);
        assert!(shared(&first, &second) >= parts - 2);
        assert!(first.contains_key(&70) && !second.contains_key(&70));
    }

    #[test]
    fn how_it_came_to_be_makes_no_difference() {
        let first: Lookup<u32, u32> = (0..300).map(|it| (it, it)).collect();
        let mut second: Lookup<u32, u32> = (0..3_000).rev().map(|it| (it, it)).collect();
        assert!(first != second);
        second.retain(|&key, _| key < 300);
        assert!(first == second && second == first);
        second.insert(7, 8);
        assert!(first != second);
        assert!(Lookup::<u32, u32>::default() == Lookup::default());
    }
}
