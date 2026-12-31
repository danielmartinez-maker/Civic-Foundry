//! Lists and totals that are kept up to date from what changed.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use super::changes::{Changes, Mark};

/// Something that follows from the entries of `S`, one by one.
pub trait Keep<S>: Clone + Default {
    /// All changes that matter for it.
    fn changes(source: &S) -> Vec<&Changes>;

    /// How many entries there are.
    fn entries(source: &S) -> usize;

    /// Takes in how an entry is now. It may know the entry from before, or not.
    fn renew(&mut self, source: &S, entry: usize);

    /// All entries that changed were taken in. For what is counted once for many of them.
    fn finish(&mut self, _source: &S) {}
}

/// Copies share it until one of them changes it. It must always read the same source, or a copy
/// of it: another one has other changes.
#[derive(Clone, Debug, Default)]
pub struct Kept<V> {
    value: Arc<V>,
    seen: Vec<Mark>,
}

impl<V> Kept<V> {
    /// How it is now. This looks only at entries that changed since it was last asked for, if
    /// that is still known.
    pub fn of<S>(&mut self, source: &S) -> &V
    where
        V: Keep<S>,
    {
        let changes = V::changes(source);
        let changed = (self.seen.len() == changes.len())
            .then(|| {
                let parts = changes.iter().zip(&self.seen);
                let parts: Option<Vec<_>> = parts.map(|(it, &seen)| it.since(seen)).collect();
                parts.map(|it| it.concat())
            })
            .flatten();
        match changed {
            Some(entries) if entries.is_empty() => {}
            Some(mut entries) => {
                entries.sort_unstable();
                entries.dedup();
                let value = Arc::make_mut(&mut self.value);
                for entry in entries {
                    value.renew(source, entry as usize);
                }
                value.finish(source);
            }
            None => {
                let mut value = V::default();
                for entry in 0..V::entries(source) {
                    value.renew(source, entry);
                }
                value.finish(source);
                self.value = Arc::new(value);
            }
        }
        self.seen = changes.iter().map(|it| it.now()).collect();
        &self.value
    }
}

/// A kept value for owners who are asked while nobody may change them. They have to say when they
/// change.
#[derive(Clone, Debug, Default)]
pub struct Shown<V> {
    before: Kept<V>,
    now: OnceLock<Kept<V>>,
}

impl<V> Shown<V> {
    /// The source changed, or will before anyone asks again.
    pub fn outdate(&mut self) {
        if let Some(it) = self.now.take() {
            self.before = it;
        }
    }

    pub fn of<S>(&self, source: &S) -> &V
    where
        V: Keep<S>,
    {
        let now = self.now.get_or_init(|| {
            let mut now = self.before.clone();
            now.of(source);
            now
        });
        &now.value
    }
}

/// Which entries are in which group. Each is in one, or in none.
#[derive(Clone, Debug, PartialEq)]
pub struct Groups<G> {
    /// Without empty ones. The entries are in order.
    members: BTreeMap<G, Arc<Vec<u32>>>,
    group_of: Vec<Option<G>>,
}

impl<G> Default for Groups<G> {
    fn default() -> Self {
        Self {
            members: BTreeMap::new(),
            group_of: Vec::new(),
        }
    }
}

impl<G: Clone + Ord> Groups<G> {
    /// Moves an entry to a group, or out of all of them.
    pub fn put(&mut self, entry: usize, group: Option<G>) {
        if self.group_of.len() <= entry {
            self.group_of.resize(entry + 1, None);
        }
        if self.group_of[entry] == group {
            return;
        }
        let number = entry as u32;
        if let Some(old) = &self.group_of[entry]
            && let Some(members) = self.members.get_mut(old)
        {
            if let Ok(at) = members.binary_search(&number) {
                Arc::make_mut(members).remove(at);
            }
            if members.is_empty() {
                self.members.remove(old);
            }
        }
        if let Some(new) = &group {
            let members = self.members.entry(new.clone()).or_default();
            if let Err(at) = members.binary_search(&number) {
                Arc::make_mut(members).insert(at, number);
            }
        }
        self.group_of[entry] = group;
    }

    /// The entries in a group, in order.
    pub fn members(&self, group: &G) -> &[u32] {
        self.members.get(group).map_or(&[], |it| it.as_slice())
    }

    /// All groups that have members, in order.
    pub fn iter(&self) -> impl Iterator<Item = (&G, &[u32])> {
        self.members
            .iter()
            .map(|(group, it)| (group, it.as_slice()))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use prism_world::random::SeededRandom;

    use super::super::Column;
    use super::*;
    use crate::kernel::{Id, Store};

    #[derive(Clone, Debug, PartialEq)]
    struct Animal;

    /// A kind of entity: identities, what changed about them, and columns.
    #[derive(Clone, Debug, Default)]
    struct Animals {
        identities: Store<Animal, ()>,
        lives: Changes,
        place: Column<Option<u32>>,
        name: Column<String>,
    }

    impl Animals {
        fn insert(&mut self, name: &str, place: Option<u32>) -> Id<Animal> {
            let id = self.identities.insert(());
            let entry = id.index() as usize;
            self.place.put(entry, place);
            self.name.put(entry, name.to_owned());
            self.lives.note(entry, self.identities.slots());
            id
        }

        fn remove(&mut self, id: Id<Animal>) {
            if self.identities.remove(id).is_some() {
                let entry = id.index() as usize;
                self.lives.note(entry, self.identities.slots());
            }
        }

        fn there(&self) -> Vec<Id<Animal>> {
            self.identities.iter().map(|it| it.0).collect()
        }
    }

    thread_local! {
        static VISITS: Cell<usize> = const { Cell::new(0) };
    }

    /// The animals of each place.
    #[derive(Clone, Debug, Default, PartialEq)]
    struct ByPlace(Groups<u32>);

    impl Keep<Animals> for ByPlace {
        fn changes(animals: &Animals) -> Vec<&Changes> {
            vec![&animals.lives, animals.place.changes()]
        }

        fn entries(animals: &Animals) -> usize {
            animals.identities.slots()
        }

        fn renew(&mut self, animals: &Animals, entry: usize) {
            VISITS.set(VISITS.get() + 1);
            let is_there = animals.identities.id_at(entry).is_some();
            let place = animals.place[entry].filter(|_| is_there);
            self.0.put(entry, place);
        }
    }

    fn members(kept: &mut Kept<ByPlace>, animals: &Animals, place: u32) -> Vec<u32> {
        kept.of(animals).0.members(&place).to_vec()
    }

    #[test]
    fn kept_groups_equal_new_ones() {
        let mut random = SeededRandom::new(11);
        let mut below = |most: usize| (random.next_f64() * most as f64) as usize;
        let (mut animals, mut kept) = (Animals::default(), Kept::<ByPlace>::default());
        let mut copy = (animals.clone(), kept.clone());
        for step in 0..3_000 {
            let there = animals.there();
            let place = Some(below(12) as u32).filter(|it| *it < 10);
            match below(5) {
                0 | 1 => drop(animals.insert("x", place)),
                2 if !there.is_empty() => animals.remove(there[below(there.len())]),
                _ if !there.is_empty() => {
                    let entry = there[below(there.len())].index() as usize;
                    *animals.place.edit(entry) = place;
                }
                _ => {}
            }
            if step % 10 == 0 {
                let new = Kept::<ByPlace>::default().of(&animals).clone();
                assert_eq!(kept.of(&animals), &new, "step {step}");
            }
            if step == 1_500 {
                copy = (animals.clone(), kept.clone());
            }
        }
        assert!(animals.identities.slots() > 500);
        // The copy from before does not know what happened since then.
        let (animals, mut kept) = copy;
        assert_eq!(
            kept.of(&animals),
            &Kept::<ByPlace>::default().of(&animals).clone()
        );
    }

    #[test]
    fn a_reused_slot_moves_to_its_new_group() {
        let (mut animals, mut kept) = (Animals::default(), Kept::<ByPlace>::default());
        let cat = animals.insert("cat", Some(1));
        let dog = animals.insert("dog", Some(1));
        assert_eq!(members(&mut kept, &animals, 1), [0, 1]);
        animals.remove(cat);
        animals.insert("owl", Some(2));
        assert_eq!(members(&mut kept, &animals, 1), [1]);
        assert_eq!(members(&mut kept, &animals, 2), [0]);
        animals.remove(dog);
        assert_eq!(kept.of(&animals).0.iter().count(), 1);
    }

    #[test]
    fn it_looks_only_at_what_changed() {
        let (mut animals, mut kept) = (Animals::default(), Kept::<ByPlace>::default());
        for place in 0..1_000 {
            animals.insert("x", Some(place % 7));
        }
        let visits = |kept: &mut Kept<ByPlace>, animals: &Animals| {
            let before = VISITS.get();
            kept.of(animals);
            VISITS.get() - before
        };
        assert_eq!(visits(&mut kept, &animals), 1_000);
        assert_eq!(visits(&mut kept, &animals), 0);
        *animals.place.edit(5) = Some(2);
        *animals.place.edit(5) = Some(3);
        animals.name.edit(6).push('y');
        assert_eq!(visits(&mut kept, &animals), 1);
        let copy = kept.clone();
        assert!(Arc::ptr_eq(&copy.value, &kept.value));
    }
}
