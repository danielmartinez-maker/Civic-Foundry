//! Web Workers that help the thread for ticks. They wait in the memory that all share until
//! there is a job, and `prism_city::ecs::Workers` cuts jobs so that the result is the same for
//! any number of them.

use std::fmt;
use std::hint::spin_loop;
use std::ptr::from_ref;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError, TryLockError};

use prism_city::ecs::Crew;

/// The work of a job that is under way, without saying how long it lives.
#[derive(Clone, Copy)]
struct Work(*const (dyn Fn() + Sync));

// SAFETY: what it points to is `Sync`, and `Posted` sees to it that it lives long enough.
unsafe impl Send for Work {}

#[derive(Default)]
struct State {
    /// Where helpers may still join.
    work: Option<Work>,
    /// Goes up with each job, so that a helper joins none twice.
    jobs: u64,
    /// Those who wait for work or have it.
    helpers: usize,
    /// Those who have work.
    busy: usize,
    /// One of them failed, and what it was doing is lost.
    is_broken: bool,
    /// They are no longer needed.
    is_over: bool,
}

/// The helpers of one thread for ticks, and where they meet.
#[derive(Default)]
pub struct Helpers {
    state: Mutex<State>,
    has_news: Condvar,
    is_done: Condvar,
}

impl Helpers {
    /// Nobody fails while they hold this, so what is in it is right in any case.
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The same for the page, which must not sleep. It goes round in circles while another has
    /// the state, which is short.
    fn state_for_page(&self) -> MutexGuard<'_, State> {
        loop {
            match self.state.try_lock() {
                Ok(state) => return state,
                Err(TryLockError::Poisoned(state)) => return state.into_inner(),
                Err(TryLockError::WouldBlock) => spin_loop(),
            }
        }
    }

    pub fn count(&self) -> usize {
        self.state_for_page().helpers
    }

    /// Helps with one job after the other, until [`Helpers::dismiss`].
    pub fn help(&self) {
        let mut state = self.state();
        state.helpers += 1;
        let mut last = state.jobs;
        while !state.is_over {
            let job = state.work.filter(|_| state.jobs != last);
            let Some(Work(work)) = job else {
                let woken = self.has_news.wait(state);
                state = woken.unwrap_or_else(PoisonError::into_inner);
                continue;
            };
            last = state.jobs;
            state.busy += 1;
            drop(state);
            // SAFETY: `Posted` waits until this helper is no longer busy before the work goes
            // away.
            unsafe { (*work)() };
            state = self.state();
            state.busy -= 1;
            if state.busy == 0 {
                self.is_done.notify_all();
            }
        }
        state.helpers -= 1;
    }

    /// A helper failed in the middle of its work. Its job cannot be finished.
    pub fn fail(&self) {
        let mut state = self.state();
        state.is_broken = true;
        state.busy = state.busy.saturating_sub(1);
        state.helpers -= 1;
        drop(state);
        self.is_done.notify_all();
    }

    /// Lets all of them go once they have finished what they do.
    pub fn dismiss(&self) {
        self.state_for_page().is_over = true;
        self.has_news.notify_all();
    }
}

impl fmt::Debug for Helpers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Helpers")
    }
}

/// A job that helpers can join while this exists.
struct Posted<'a>(&'a Helpers);

impl Drop for Posted<'_> {
    /// Waits for those who joined, also if this thread failed.
    fn drop(&mut self) {
        let mut state = self.0.state();
        state.work = None;
        while state.busy > 0 {
            let woken = self.0.is_done.wait(state);
            state = woken.unwrap_or_else(PoisonError::into_inner);
        }
    }
}

impl Crew for Helpers {
    fn work(&self, work: &(dyn Fn() + Sync)) {
        let mut state = self.state();
        // Work inside other work is done by whoever has it.
        let is_free = state.work.is_none() && state.busy == 0;
        if state.helpers == 0 || !is_free {
            drop(state);
            work();
            return;
        }
        // SAFETY: this only forgets how long the work lives. `Posted` is dropped before that is
        // over, and then nobody has it any more. A helper that broke does not go on.
        let work_for_all = unsafe {
            std::mem::transmute::<*const (dyn Fn() + Sync + '_), *const (dyn Fn() + Sync)>(
                from_ref(work),
            )
        };
        state.work = Some(Work(work_for_all));
        state.jobs += 1;
        drop(state);
        self.has_news.notify_all();
        let posted = Posted(self);
        work();
        drop(posted);
        assert!(!self.state().is_broken, "A helper failed.");
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::thread;

    use super::*;

    /// Runs `test` while this many help.
    fn with_helpers(count: usize, test: impl FnOnce(&Helpers)) {
        let helpers = Helpers::default();
        thread::scope(|scope| {
            for _ in 0..count {
                scope.spawn(|| helpers.help());
            }
            while helpers.count() < count {
                thread::yield_now();
            }
            test(&helpers);
            helpers.dismiss();
        });
        assert_eq!(helpers.count(), 0, "all of them went");
    }

    /// Takes numbers up to `parts` and adds them up.
    fn sum(helpers: &Helpers, parts: usize) -> usize {
        let (next, sum) = (AtomicUsize::new(0), AtomicUsize::new(0));
        helpers.work(&|| {
            loop {
                let at = next.fetch_add(1, Ordering::Relaxed);
                if at >= parts {
                    break;
                }
                sum.fetch_add(at, Ordering::Relaxed);
            }
        });
        sum.into_inner()
    }

    #[test]
    fn jobs_are_whole_with_any_number_of_helpers() {
        let jobs = if cfg!(miri) { 20 } else { 2_000 };
        for count in [0, 1, 3] {
            with_helpers(count, |helpers| {
                for job in 0..jobs {
                    let parts = job % 50;
                    assert_eq!(sum(helpers, parts), (0..parts).sum::<usize>());
                }
            });
        }
    }

    #[test]
    fn helpers_work_at_the_same_time() {
        with_helpers(2, |helpers| {
            let here = AtomicUsize::new(0);
            // Ends only when all three are in it.
            helpers.work(&|| {
                here.fetch_add(1, Ordering::SeqCst);
                while here.load(Ordering::SeqCst) < 3 {
                    thread::yield_now();
                }
            });
            assert_eq!(here.into_inner(), 3);
        });
    }

    #[test]
    fn work_inside_other_work_is_done() {
        with_helpers(2, |helpers| {
            let sums = AtomicUsize::new(0);
            let calls = AtomicUsize::new(0);
            helpers.work(&|| {
                sums.fetch_add(sum(helpers, 10), Ordering::Relaxed);
                calls.fetch_add(1, Ordering::Relaxed);
            });
            assert_eq!(sums.into_inner(), 45 * calls.into_inner());
        });
    }

    #[test]
    fn a_job_with_a_helper_that_broke_fails() {
        let helpers = Helpers::default();
        let has_joined = AtomicBool::new(false);
        let own = thread::current().id();
        thread::scope(|scope| {
            // As the script of a helper does it.
            scope.spawn(|| {
                let end = std::panic::AssertUnwindSafe(|| helpers.help());
                std::panic::catch_unwind(end).expect_err("it broke");
                helpers.fail();
            });
            while helpers.count() < 1 {
                thread::yield_now();
            }
            let job = std::panic::AssertUnwindSafe(|| {
                helpers.work(&|| {
                    if thread::current().id() != own {
                        has_joined.store(true, Ordering::SeqCst);
                        panic!("a test");
                    }
                    while !has_joined.load(Ordering::SeqCst) {
                        thread::yield_now();
                    }
                });
            });
            std::panic::catch_unwind(job).expect_err("it is not whole");
        });
    }
}
