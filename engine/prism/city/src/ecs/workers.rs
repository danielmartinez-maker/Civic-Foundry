//! Work on several cores.
//!
//! A job is cut into numbered parts in the same way whatever the number of workers, and the
//! results come back in the order of the parts. So a city is the same with any number of them.
//! Who does the work is passed in: `game` and tests use threads of the system, and the page
//! uses Web Workers. See `docs/adr/0010-entity-component-system.md`.

use std::fmt;
use std::panic::resume_unwind;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

/// Those who help the thread that has a job.
pub trait Crew: fmt::Debug + Send + Sync {
    /// Calls `work` on this thread, and at the same time on as many others as are free. Returns
    /// when all of these calls are over. It must panic, and not wait forever, if one of them
    /// does.
    fn work(&self, work: &(dyn Fn() + Sync));
}

/// Threads of the system, which start with a job and end with it.
#[derive(Clone, Copy, Debug)]
pub struct Threads {
    /// How many others there are.
    pub helpers: usize,
}

impl Crew for Threads {
    fn work(&self, work: &(dyn Fn() + Sync)) {
        thread::scope(|scope| {
            let helpers: Vec<_> = (0..self.helpers).map(|_| scope.spawn(work)).collect();
            work();
            for helper in helpers {
                if let Err(panic) = helper.join() {
                    resume_unwind(panic);
                }
            }
        });
    }
}

/// Runs the parts of jobs, on one thread or several.
#[derive(Clone, Debug, Default)]
pub struct Workers {
    crew: Option<Arc<dyn Crew>>,
}

impl Workers {
    pub fn new(crew: Arc<dyn Crew>) -> Self {
        Self { crew: Some(crew) }
    }

    /// This many threads of the system.
    pub fn threads(count: usize) -> Self {
        match count {
            0 | 1 => Self::default(),
            _ => Self::new(Arc::new(Threads { helpers: count - 1 })),
        }
    }

    /// The results of all parts, in their order. Each worker calls `begin` once, for what it
    /// needs again and again, like the board of a search. A result must not depend on what that
    /// was used for before.
    pub(crate) fn map<S, T: Send>(
        &self,
        parts: usize,
        begin: impl Fn() -> S + Sync,
        part: impl Fn(&mut S, usize) -> T + Sync,
    ) -> Vec<T> {
        let Some(crew) = self.crew.as_ref().filter(|_| parts > 1) else {
            let mut own = begin();
            return (0..parts).map(|at| part(&mut own, at)).collect();
        };
        let next = AtomicUsize::new(0);
        let done = Mutex::new(Vec::with_capacity(parts));
        crew.work(&|| {
            let mut own = None;
            let mut results = Vec::new();
            loop {
                let at = next.fetch_add(1, Ordering::Relaxed);
                if at >= parts {
                    break;
                }
                results.push((at, part(own.get_or_insert_with(&begin), at)));
            }
            // Nobody panics while they hold this.
            let mut done = done.lock().unwrap_or_else(PoisonError::into_inner);
            done.append(&mut results);
        });
        let mut done = done.into_inner().unwrap_or_else(PoisonError::into_inner);
        done.sort_unstable_by_key(|it| it.0);
        done.into_iter().map(|it| it.1).collect()
    }
}

/// Nobody panics while they hold one of these.
fn take<T>(from: &Mutex<Option<T>>) -> Option<T> {
    from.lock().unwrap_or_else(PoisonError::into_inner).take()
}

/// The result of one of two parts.
enum Either<A, B> {
    First(A),
    Second(B),
}

impl Workers {
    /// Two results that do not need each other.
    pub(crate) fn both<A: Send, B: Send>(
        &self,
        first: impl FnOnce() -> A + Send,
        second: impl FnOnce() -> B + Send,
    ) -> (A, B) {
        let (first, second) = (Mutex::new(Some(first)), Mutex::new(Some(second)));
        let part = |(): &mut (), at| match at {
            0 => take(&first).map(|it| Either::First(it())),
            _ => take(&second).map(|it| Either::Second(it())),
        };
        let mut found = self.map(2, || (), part).into_iter().flatten();
        match (found.next(), found.next()) {
            (Some(Either::First(first)), Some(Either::Second(second))) => (first, second),
            _ => unreachable!("each part is done once, and they come in order"),
        }
    }
}

/// How many of many small things make a part.
const CHUNK: usize = 64;
/// And how many of those that are done in no time.
const MANY: usize = 512;

/// All of them one after another.
fn joined<T>(parts: Vec<Vec<T>>) -> Vec<T> {
    let mut all = Vec::with_capacity(parts.iter().map(Vec::len).sum());
    for mut part in parts {
        all.append(&mut part);
    }
    all
}

impl Workers {
    /// What `find` says of each of these, in their order.
    pub(crate) fn each<I: Sync, T: Send>(
        &self,
        items: &[I],
        find: impl Fn(&I) -> T + Sync,
    ) -> Vec<T> {
        let part = |(): &mut (), at: usize| {
            let chunk = &items[at * CHUNK..items.len().min((at + 1) * CHUNK)];
            chunk.iter().map(&find).collect::<Vec<_>>()
        };
        joined(self.map(items.len().div_ceil(CHUNK), || (), part))
    }

    /// What `find` says of each number below `count`, in their order. For what takes little time.
    pub(crate) fn numbers<T: Send>(
        &self,
        count: usize,
        find: impl Fn(usize) -> T + Sync,
    ) -> Vec<T> {
        let part = |(): &mut (), at: usize| {
            let chunk = at * MANY..count.min((at + 1) * MANY);
            chunk.map(&find).collect::<Vec<_>>()
        };
        joined(self.map(count.div_ceil(MANY), || (), part))
    }

    /// Changes each of these, given its position. Returns what `change` has to say, in their
    /// order.
    pub(crate) fn change<I: Send, T: Send>(
        &self,
        items: &mut [I],
        change: impl Fn(usize, &mut I) -> Option<T> + Sync,
    ) -> Vec<T> {
        let parts: Vec<_> = items.chunks_mut(MANY).map(Mutex::new).collect();
        let part = |(): &mut (), at: usize| {
            // Nobody else has this part, so the lock is only to say so.
            let mut chunk = parts[at].lock().unwrap_or_else(PoisonError::into_inner);
            let items = (at * MANY..).zip(chunk.iter_mut());
            let said = items.filter_map(|(at, it)| change(at, it));
            said.collect::<Vec<_>>()
        };
        joined(self.map(parts.len(), || (), part))
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::sync::Barrier;

    use super::*;

    #[test]
    fn results_come_in_the_order_of_the_parts() {
        for count in [0, 1, 2, 4, 8] {
            let workers = Workers::threads(count);
            for parts in [0, 1, 3, 1_000] {
                let results = workers.map(parts, || 0, |_, at| at * at);
                let expected: Vec<_> = (0..parts).map(|at| at * at).collect();
                assert_eq!(results, expected, "{count} {parts}");
            }
        }
    }

    #[test]
    fn each_thing_gets_its_answer() {
        for count in [0, 1, CHUNK, CHUNK + 1, 1_000] {
            let items: Vec<_> = (0..count).collect();
            let answers = Workers::threads(3).each(&items, |it| it + 1);
            assert_eq!(answers, (1..=count).collect::<Vec<_>>());
        }
    }

    #[test]
    fn many_things_are_found_and_changed_in_their_order() {
        for count in [0, 1, MANY, 3 * MANY + 7] {
            let workers = Workers::threads(3);
            let mut items = workers.numbers(count, |at| at * 2);
            assert_eq!(items, (0..count).map(|at| at * 2).collect::<Vec<_>>());
            let odd = workers.change(&mut items, |at, it| {
                *it += at;
                (*it % 2 == 1).then_some(at)
            });
            assert_eq!(items, (0..count).map(|at| at * 3).collect::<Vec<_>>());
            assert_eq!(odd, (0..count).filter(|at| at % 2 == 1).collect::<Vec<_>>());
        }
    }

    #[test]
    fn two_things_come_back_in_their_places() {
        for count in [1, 2, 4] {
            let both = Workers::threads(count).both(|| 1, || "two");
            assert_eq!(both, (1, "two"));
        }
    }

    #[test]
    fn several_parts_are_done_at_once() {
        // Each waits for the other, so one worker would never end.
        let both = Barrier::new(2);
        let leaders = Workers::threads(2).map(2, || (), |(), _| both.wait().is_leader());
        assert_eq!(leaders.iter().filter(|&&it| it).count(), 1);
    }

    #[test]
    fn each_worker_begins_once() {
        let begun = AtomicUsize::new(0);
        let begin = || begun.fetch_add(1, Ordering::Relaxed);
        Workers::threads(4).map(1_000, begin, |_, at| at);
        assert!((1..=4).contains(&begun.into_inner()));
    }

    #[test]
    fn a_panic_ends_the_job_for_everyone() {
        for count in [1, 2, 4] {
            let fail = || {
                Workers::threads(count).map(
                    100,
                    || (),
                    |(), at| {
                        assert_ne!(at, 50);
                    },
                )
            };
            assert!(catch_unwind(AssertUnwindSafe(fail)).is_err(), "{count}");
        }
    }
}
