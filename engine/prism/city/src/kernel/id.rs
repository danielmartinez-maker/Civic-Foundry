//! Typed generational identifiers, packed into one `u64`:
//! high 32 bits generation, low 32 bits slot index. Generation starts at 1
//! so a packed ID is never zero.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

/// Marker types keep IDs of different entity kinds unmixable.
pub struct Building;
pub struct Parcel;

pub type BuildingId = Id<Building>;
pub type ParcelId = Id<Parcel>;

pub struct Id<T> {
    packed: u64,
    marker: PhantomData<fn() -> T>,
}

impl<T> Id<T> {
    pub(crate) fn new(index: u32, generation: u32) -> Self {
        debug_assert!(generation > 0);
        Self {
            packed: (u64::from(generation) << 32) | u64::from(index),
            marker: PhantomData,
        }
    }

    /// The packed integer form stored in saves.
    pub fn packed(self) -> u64 {
        self.packed
    }

    /// Rebuilds an ID from its packed form. Zero is not an ID.
    pub fn from_packed(packed: u64) -> Option<Self> {
        (packed >> 32 > 0).then_some(Self {
            packed,
            marker: PhantomData,
        })
    }

    pub fn index(self) -> u32 {
        self.packed as u32
    }

    pub fn generation(self) -> u32 {
        (self.packed >> 32) as u32
    }
}

impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Id<T> {}
impl<T> PartialEq for Id<T> {
    fn eq(&self, other: &Self) -> bool {
        self.packed == other.packed
    }
}
impl<T> Eq for Id<T> {}
impl<T> PartialOrd for Id<T> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl<T> Ord for Id<T> {
    /// Numeric order: slot first, then generation, so iteration over a store
    /// in slot order is also ID order for live entities.
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.index(), self.generation()).cmp(&(other.index(), other.generation()))
    }
}
impl<T> Hash for Id<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.packed.hash(state);
    }
}
impl<T> fmt::Debug for Id<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Id({}#{})", self.index(), self.generation())
    }
}
