//! An arena store: slot vec + free list + generation vec. Iteration is in
//! slot order; lookup by ID is O(1); a stale ID resolves to `None`.

use super::id::Id;

pub struct Store<T, V> {
    slots: Vec<Option<V>>,
    generations: Vec<u32>,
    free: Vec<u32>,
    len: usize,
    marker: std::marker::PhantomData<fn() -> T>,
}

impl<T, V: Clone> Clone for Store<T, V> {
    fn clone(&self) -> Self {
        Self {
            slots: self.slots.clone(),
            generations: self.generations.clone(),
            free: self.free.clone(),
            len: self.len,
            marker: std::marker::PhantomData,
        }
    }
}

impl<T, V: std::fmt::Debug> std::fmt::Debug for Store<T, V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store")
            .field("slots", &self.slots)
            .field("generations", &self.generations)
            .field("free", &self.free)
            .finish()
    }
}

impl<T, V> Default for Store<T, V> {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            generations: Vec::new(),
            free: Vec::new(),
            len: 0,
            marker: std::marker::PhantomData,
        }
    }
}

impl<T, V> Store<T, V> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Inserts a value, reusing the most recently freed slot with its
    /// generation bumped. Returns `None` only if slot or generation space
    /// is exhausted; it never wraps.
    pub fn insert(&mut self, value: V) -> Option<Id<T>> {
        if let Some(&index) = self.free.last() {
            let generation = self.generations[index as usize].checked_add(1)?;
            self.free.pop();
            self.generations[index as usize] = generation;
            self.slots[index as usize] = Some(value);
            self.len += 1;
            return Some(Id::new(index, generation));
        }
        let index = u32::try_from(self.slots.len()).ok()?;
        self.slots.push(Some(value));
        self.generations.push(1);
        self.len += 1;
        Some(Id::new(index, 1))
    }

    /// Inserts into a parallel store under an ID minted by the primary
    /// store. Refuses stale IDs and occupied slots.
    pub fn insert_at(&mut self, id: Id<T>, value: V) -> bool {
        let index = id.index() as usize;
        if index >= self.slots.len() {
            // Grow to meet the primary store; grown slots are free at
            // generation 0 until first used through insert_at.
            self.slots.resize_with(index + 1, || None);
            self.generations.resize(index + 1, 0);
        }
        if self.slots[index].is_some() {
            return false;
        }
        if self.generations[index] == 0 {
            self.generations[index] = id.generation();
        }
        if self.generations[index] != id.generation() {
            return false;
        }
        self.free.retain(|&free| free != id.index());
        self.slots[index] = Some(value);
        self.len += 1;
        true
    }

    pub fn get(&self, id: Id<T>) -> Option<&V> {
        let index = id.index() as usize;
        if self.generations.get(index) != Some(&id.generation()) {
            return None;
        }
        self.slots.get(index)?.as_ref()
    }

    pub fn get_mut(&mut self, id: Id<T>) -> Option<&mut V> {
        let index = id.index() as usize;
        if self.generations.get(index) != Some(&id.generation()) {
            return None;
        }
        self.slots.get_mut(index)?.as_mut()
    }

    pub fn contains(&self, id: Id<T>) -> bool {
        self.get(id).is_some()
    }

    /// Removes and returns the value. The slot joins the free list; the
    /// removed ID is stale from this moment and never resolves again.
    pub fn remove(&mut self, id: Id<T>) -> Option<V> {
        let index = id.index() as usize;
        if self.generations.get(index) != Some(&id.generation()) {
            return None;
        }
        let value = self.slots.get_mut(index)?.take()?;
        self.free.push(id.index());
        self.len -= 1;
        Some(value)
    }

    /// Live entries in slot order.
    pub fn iter(&self) -> impl Iterator<Item = (Id<T>, &V)> {
        self.slots.iter().enumerate().filter_map(|(index, slot)| {
            slot.as_ref()
                .map(|value| (Id::new(index as u32, self.generations[index]), value))
        })
    }

    /// The identity state a save must keep so stale IDs stay stale across a
    /// reload: every slot's generation and the free list, in order.
    pub fn identity_state(&self) -> (Vec<u32>, Vec<u32>) {
        (self.generations.clone(), self.free.clone())
    }

    /// Rebuilds an empty store with saved identity state. Live values are
    /// then restored with `insert_at`. Refuses inconsistent state:
    /// generation zero on a non-free slot is impossible by construction, a
    /// free slot must be in range and listed once.
    pub fn from_identity_state(generations: Vec<u32>, free: Vec<u32>) -> Option<Self> {
        let mut seen = vec![false; generations.len()];
        for &index in &free {
            let slot = seen.get_mut(index as usize)?;
            if *slot {
                return None;
            }
            *slot = true;
        }
        Some(Self {
            slots: generations.iter().map(|_| None).collect(),
            generations,
            free,
            len: 0,
            marker: std::marker::PhantomData,
        })
    }
}

impl<T, V: PartialEq> PartialEq for Store<T, V> {
    fn eq(&self, other: &Self) -> bool {
        self.slots == other.slots
            && self.generations == other.generations
            && self.free == other.free
    }
}

#[cfg(test)]
mod tests {
    use super::super::id::Building;
    use super::*;

    #[test]
    fn stale_building_id_resolves_to_none() {
        let mut store: Store<Building, &str> = Store::new();
        let first = store.insert("home").unwrap();
        assert_eq!(store.remove(first), Some("home"));
        assert_eq!(store.get(first), None);
        let second = store.insert("shop").unwrap();
        assert_eq!(second.index(), first.index(), "slot is reused");
        assert_ne!(second, first, "generation separates the identities");
        assert_eq!(
            store.get(first),
            None,
            "stale ID never binds to the new entity"
        );
        assert_eq!(store.get(second), Some(&"shop"));
    }

    #[test]
    fn iteration_is_slot_order() {
        let mut store: Store<Building, u32> = Store::new();
        let ids: Vec<_> = (0..5).map(|n| store.insert(n).unwrap()).collect();
        store.remove(ids[2]);
        let seen: Vec<_> = store.iter().map(|(id, _)| id.index()).collect();
        assert_eq!(seen, vec![0, 1, 3, 4]);
    }
}
