//! State that hardly ever changes.

use std::ops::{Deref, DerefMut};
use std::sync::Arc;

/// Copies share it until one of them is about to change it, which copies all of it. It is for
/// what stays the same in most ticks. What changes a little in each tick belongs in a `Column`
/// or a `Lookup`.
#[derive(Debug, Default)]
pub struct Shared<T>(Arc<T>);

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T> From<T> for Shared<T> {
    fn from(value: T) -> Self {
        Self(Arc::new(value))
    }
}

impl<T: FromIterator<I>, I> FromIterator<I> for Shared<T> {
    fn from_iter<A: IntoIterator<Item = I>>(items: A) -> Self {
        T::from_iter(items).into()
    }
}

impl<T> Deref for Shared<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

/// Copies it if others share it. So only those who are going to change something ask for it.
impl<T: Clone> DerefMut for Shared<T> {
    fn deref_mut(&mut self) -> &mut T {
        Arc::make_mut(&mut self.0)
    }
}

impl<T: PartialEq> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0 == other.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_share_it_until_one_changes() {
        let first = Shared::from(vec![1, 2, 3]);
        let mut second = first.clone();
        assert!(std::ptr::eq(&*first, &*second));
        second.push(4);
        assert_eq!((first.len(), second.len()), (3, 4));
        assert!(first != second);
        let before: *const Vec<i32> = &*second;
        second.push(5);
        assert!(std::ptr::eq(before, &*second));
    }
}
