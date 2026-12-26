//! When the ticks of the city are played, how many at once, and where.
//!
//! The page plays them itself or hands them to a thread that works on a copy of the city.
//! What a tick does never depends on this.

use std::mem;

/// At normal speed.
const TICKS_PER_MS: f64 = 0.01;
/// How long a job on the thread may take, unless frames take longer.
const LIMIT_MS: f64 = 100.0;
/// How many ticks can wait for a thread at normal speed. More if the city runs faster.
const MOST_DUE: f64 = 4.0;
/// After so many jobs in a row were lost to edits, the page plays a tick.
const MOST_LOST: u32 = 2;

/// Whether there is a thread for ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thread {
    None,
    Busy,
    Free,
}

/// What a thread should do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Order {
    pub ticks: u32,
    /// After this it starts no further tick.
    pub limit_ms: f64,
}

/// What happens to the ticks that are due.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turn {
    Wait,
    Send(Order),
    /// The page plays one tick.
    Here,
}

#[derive(Debug, Default)]
pub struct Pace {
    /// Ticks that passed but were not played or sent yet.
    due: f64,
    /// Ticks of the job that is under way.
    sent: u32,
    /// Jobs in a row that came back to a city that the player had changed.
    lost: u32,
    /// How far the picture is on the way to the next tick.
    share: f64,
}

impl Pace {
    /// Time goes by. Must not be called while the city is paused.
    pub fn pass(&mut self, passed_ms: f64, speed: f64, thread: Thread) {
        let ticks = passed_ms * TICKS_PER_MS * speed;
        self.due += ticks;
        if thread == Thread::None {
            self.share = self.due;
        } else {
            self.due = self.due.min(MOST_DUE * speed.max(1.0));
            self.share += ticks;
        }
    }

    /// What to do now. Ticks that it hands out are not due any more.
    pub fn next(&mut self, thread: Thread, last_frame_ms: f64) -> Turn {
        if self.due < 1.0 || thread == Thread::Busy {
            return Turn::Wait;
        }
        if thread == Thread::None || self.lost >= MOST_LOST {
            self.due -= 1.0;
            self.lost = 0;
            self.share = if thread == Thread::None {
                self.due
            } else {
                0.0
            };
            return Turn::Here;
        }
        let ticks = if self.lost > 0 { 1.0 } else { self.due.floor() };
        self.due -= ticks;
        self.sent = ticks as u32;
        Turn::Send(Order {
            ticks: self.sent,
            limit_ms: last_frame_ms.max(LIMIT_MS),
        })
    }

    /// The page shows the city that came back.
    pub fn landed(&mut self, played: u32) {
        self.due += f64::from(mem::take(&mut self.sent) - played);
        self.lost = 0;
        self.share = 0.0;
    }

    /// The city that came back was of no use, because the player edited or paused the one
    /// on show. A job for a city from before [`Pace::restart`] does not count.
    pub fn refused(&mut self, was_edited: bool) {
        let sent = mem::take(&mut self.sent);
        self.due += f64::from(sent);
        self.lost += u32::from(was_edited && sent > 0);
    }

    /// For another city.
    pub fn restart(&mut self) {
        *self = Self::default();
    }

    /// How much of a tick the picture is ahead of the city, from 0 to 1.
    pub fn share(&self) -> f64 {
        self.share.min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME_MS: f64 = 16.0;

    fn after(passed_ms: f64, speed: f64) -> Pace {
        let mut pace = Pace::default();
        pace.pass(passed_ms, speed, Thread::Free);
        pace
    }

    fn sent(turn: Turn) -> u32 {
        match turn {
            Turn::Send(order) => order.ticks,
            other => panic!("no job but {other:?}"),
        }
    }

    #[test]
    fn normal_speed_is_ten_ticks_a_second() {
        let mut pace = Pace::default();
        let mut ticks = 0;
        for _ in 0..100 {
            pace.pass(10.0, 1.0, Thread::Free);
            if let Turn::Send(order) = pace.next(Thread::Free, 10.0) {
                ticks += order.ticks;
                pace.landed(order.ticks);
            }
        }
        assert!((9..=10).contains(&ticks), "{ticks}");
    }

    #[test]
    fn ticks_of_another_city_are_not_due_here() {
        let mut pace = Pace::default();
        pace.pass(400.0, 1.0, Thread::Free);
        assert!(matches!(pace.next(Thread::Free, 16.0), Turn::Send(_)));
        pace.restart();
        pace.refused(true);
        assert_eq!(pace.next(Thread::Free, 16.0), Turn::Wait);
        pace.pass(400.0, 1.0, Thread::Free);
        let Turn::Send(order) = pace.next(Thread::Free, 16.0) else {
            panic!("time stands still");
        };
        assert_eq!(order.ticks, 4, "the lost job was not for this city");
    }

    #[test]
    fn at_most_four_ticks_are_due_and_more_at_higher_speeds() {
        for (speed, most) in [(0.1, 4), (1.0, 4), (2.0, 8), (4.0, 16)] {
            let mut pace = after(60_000.0, speed);
            assert_eq!(sent(pace.next(Thread::Free, FRAME_MS)), most);
        }
    }

    #[test]
    fn a_busy_thread_gets_nothing() {
        let mut pace = after(250.0, 1.0);
        assert_eq!(pace.next(Thread::Busy, FRAME_MS), Turn::Wait);
        assert_eq!(sent(pace.next(Thread::Free, FRAME_MS)), 2);
    }

    #[test]
    fn nothing_is_sent_before_a_tick_is_due() {
        let mut pace = after(90.0, 1.0);
        assert_eq!(pace.next(Thread::Free, FRAME_MS), Turn::Wait);
        assert_eq!(pace.next(Thread::None, FRAME_MS), Turn::Wait);
    }

    #[test]
    fn a_long_frame_gives_a_long_limit() {
        for (frame_ms, limit_ms) in [(16.0, 100.0), (700.0, 700.0)] {
            let turn = after(100.0, 1.0).next(Thread::Free, frame_ms);
            assert_eq!(turn, Turn::Send(Order { ticks: 1, limit_ms }));
        }
    }

    #[test]
    fn what_was_not_played_is_due_again() {
        let mut pace = after(400.0, 1.0);
        assert_eq!(sent(pace.next(Thread::Free, FRAME_MS)), 4);
        pace.landed(1);
        assert_eq!(sent(pace.next(Thread::Free, FRAME_MS)), 3);
    }

    #[test]
    fn after_an_edit_the_next_job_has_one_tick() {
        let mut pace = after(400.0, 1.0);
        pace.next(Thread::Free, FRAME_MS);
        pace.refused(true);
        assert_eq!(sent(pace.next(Thread::Free, FRAME_MS)), 1);
        pace.landed(1);
        assert_eq!(sent(pace.next(Thread::Free, FRAME_MS)), 3);
    }

    #[test]
    fn after_two_edits_the_page_plays_one_tick_and_then_the_thread_again() {
        let mut pace = after(400.0, 1.0);
        pace.next(Thread::Free, FRAME_MS);
        pace.refused(true);
        pace.next(Thread::Free, FRAME_MS);
        pace.refused(true);
        assert_eq!(pace.next(Thread::Free, FRAME_MS), Turn::Here);
        assert_eq!(sent(pace.next(Thread::Free, FRAME_MS)), 3);
    }

    #[test]
    fn a_pause_does_not_count_as_an_edit() {
        let mut pace = after(400.0, 1.0);
        for _ in 0..5 {
            assert_eq!(sent(pace.next(Thread::Free, FRAME_MS)), 4);
            pace.refused(false);
        }
    }

    #[test]
    fn the_clock_of_the_picture_never_runs_backwards() {
        let mut pace = Pace::default();
        let (mut tick, mut last, mut job) = (0, 0.0, None);
        for frame in 0..2_000 {
            pace.pass(FRAME_MS, 1.0, Thread::Free);
            // Jobs take from one frame to twelve, and some are lost.
            if let Some((ticks, done)) = job
                && frame >= done
            {
                job = None;
                if frame % 5 == 0 {
                    pace.refused(true);
                } else {
                    pace.landed(ticks);
                    tick += ticks;
                }
            }
            let thread = if job.is_some() {
                Thread::Busy
            } else {
                Thread::Free
            };
            match pace.next(thread, FRAME_MS) {
                Turn::Send(order) => job = Some((order.ticks, frame + 1 + frame % 12)),
                Turn::Here => tick += 1,
                Turn::Wait => {}
            }
            let clock = f64::from(tick) + pace.share();
            assert!((0.0..=1.0).contains(&pace.share()));
            assert!(clock >= last, "{clock} after {last} in frame {frame}");
            last = clock;
        }
        assert!(tick > 250, "{tick}");
    }

    #[test]
    fn without_a_thread_the_page_plays_all_that_is_due() {
        let mut pace = Pace::default();
        pace.pass(250.0, 4.0, Thread::None);
        for _ in 0..10 {
            assert_eq!(pace.next(Thread::None, FRAME_MS), Turn::Here);
        }
        assert_eq!(pace.next(Thread::None, FRAME_MS), Turn::Wait);
        pace.pass(12.5, 4.0, Thread::None);
        assert_eq!(pace.share(), 0.5);
    }

    #[test]
    fn another_city_starts_with_nothing_due() {
        let mut pace = after(400.0, 1.0);
        pace.restart();
        assert_eq!(pace.next(Thread::Free, FRAME_MS), Turn::Wait);
        assert_eq!(pace.share(), 0.0);
    }
}
