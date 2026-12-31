//! An arena store: slots, their generations and a free list. Iteration is in the order of
//! the slots, lookup by ID is O(1), and a stale ID resolves to `None`.

use super::id::Id;

/// Entities of the kind `K`, each with the value `V`.
#[derive(Clone, Debug, PartialEq)]
pub struct Store<K, V> {
    slots: Vec<Option<V>>,
    /// How often each slot was given out.
    generations: Vec<u32>,
    /// Slots without a value. The last one is given out next. Those that were given out
    /// as often as an ID can count are not among them and stay empty.
    free: Vec<u32>,
    kind: std::marker::PhantomData<fn() -> K>,
}

impl<K, V> Default for Store<K, V> {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            generations: Vec::new(),
            free: Vec::new(),
            kind: std::marker::PhantomData,
        }
    }
}

impl<K, V> Store<K, V> {
    /// Gives a new identity, in the slot that was freed last if there is one.
    pub fn insert(&mut self, value: V) -> Id<K> {
        if let Some(index) = self.free.pop() {
            let slot = index as usize;
            self.generations[slot] += 1;
            self.slots[slot] = Some(value);
            return Id::new(index, self.generations[slot]);
        }
        let index = u32::try_from(self.slots.len()).expect("fewer than 2^32 entities");
        self.slots.push(Some(value));
        self.generations.push(1);
        Id::new(index, 1)
    }

    pub fn get(&self, id: Id<K>) -> Option<&V> {
        let index = id.index() as usize;
        if self.generations.get(index) != Some(&id.generation()) {
            return None;
        }
        self.slots[index].as_ref()
    }

    /// Removes and returns the value. Its ID names nothing from now on.
    pub fn remove(&mut self, id: Id<K>) -> Option<V> {
        let index = id.index() as usize;
        if self.generations.get(index) != Some(&id.generation()) {
            return None;
        }
        let value = self.slots[index].take()?;
        if id.generation() < u32::MAX {
            self.free.push(id.index());
        }
        Some(value)
    }

    /// All values, in the order of their slots.
    pub fn iter(&self) -> impl Iterator<Item = (Id<K>, &V)> {
        let slots = self.slots.iter().zip(&self.generations);
        (0..).zip(slots).filter_map(|(index, (slot, &generation))| {
            slot.as_ref()
                .map(|value| (Id::new(index, generation), value))
        })
    }

    /// How many slots there are, with and without a value.
    pub fn slots(&self) -> usize {
        self.slots.len()
    }

    /// The ID of what is in a slot, if something is.
    pub fn id_at(&self, slot: usize) -> Option<Id<K>> {
        self.slots.get(slot)?.as_ref()?;
        Some(Id::new(slot as u32, self.generations[slot]))
    }

    /// The generations of all slots, and the free ones. A save keeps them, so that stale
    /// IDs stay stale.
    pub fn identity_state(&self) -> (&[u32], &[u32]) {
        (&self.generations, &self.free)
    }

    /// The store with this `identity_state` and these values. `None` if they contradict
    /// each other: each slot has either a value or a place in the free list, or was given
    /// out as often as possible.
    pub fn restore(
        generations: Vec<u32>,
        free: Vec<u32>,
        values: impl IntoIterator<Item = (Id<K>, V)>,
    ) -> Option<Self> {
        let mut slots: Vec<Option<V>> = generations.iter().map(|_| None).collect();
        for (id, value) in values {
            let index = id.index() as usize;
            if generations.get(index) != Some(&id.generation()) {
                return None;
            }
            if slots[index].replace(value).is_some() {
                return None;
            }
        }
        let mut is_known: Vec<bool> = slots.iter().map(Option::is_some).collect();
        for &index in &free {
            let is_known = is_known.get_mut(index as usize)?;
            if *is_known || generations[index as usize] == u32::MAX {
                return None;
            }
            *is_known = true;
        }
        let is_valid = |(&is_known, &generation): (&bool, &u32)| {
            generation > 0 && (is_known || generation == u32::MAX)
        };
        is_known
            .iter()
            .zip(&generations)
            .all(is_valid)
            .then_some(Self {
                slots,
                generations,
                free,
                kind: std::marker::PhantomData,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    struct Kind;
    type Names = Store<Kind, &'static str>;

    #[test]
    fn stale_building_id_resolves_to_none() {
        let mut store = Names::default();
        let first = store.insert("home");
        assert_eq!(store.remove(first), Some("home"));
        assert_eq!(store.get(first), None);
        let second = store.insert("shop");
        assert_eq!(second.index(), first.index(), "slot is reused");
        assert_eq!(store.get(first), None, "it never names the new entity");
        assert_eq!(store.remove(first), None);
        assert_eq!(store.get(second), Some(&"shop"));
    }

    #[test]
    fn iteration_is_slot_order() {
        let mut store = Names::default();
        let ids = ["a", "b", "c", "d"].map(|name| store.insert(name));
        store.remove(ids[2]);
        store.remove(ids[0]);
        store.insert("e");
        let seen: Vec<_> = store.iter().map(|(_, name)| *name).collect();
        assert_eq!(seen, ["e", "b", "d"]);
        assert!(store.iter().all(|(id, name)| store.get(id) == Some(name)));
    }

    #[test]
    fn a_slot_that_was_given_out_as_often_as_possible_is_not_used_again() {
        let last = Id::new(0, u32::MAX);
        let mut store = Names::restore(vec![u32::MAX], Vec::new(), [(last, "home")]).unwrap();
        assert_eq!(store.remove(last), Some("home"));
        let next = store.insert("shop");
        assert_eq!(next.index(), 1);
        assert_eq!(store.get(last), None);

        let (generations, free) = store.identity_state();
        let again = Names::restore(generations.to_vec(), free.to_vec(), [(next, "shop")]);
        assert_eq!(again, Some(store));
    }
}
