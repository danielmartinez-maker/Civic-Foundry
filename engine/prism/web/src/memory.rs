//! Memory for two threads. All of it comes from one allocator that lets in one thread at a time,
//! and ticks and pictures both ask for many small pieces. So each thread keeps free pieces of its
//! own, and gets and gives them in batches.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::UnsafeCell;
use std::hint::spin_loop;
use std::mem::swap;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};

/// Pieces come in multiples of this, and lie at multiples of [`ALIGN`].
const STEP: usize = 16;
const ALIGN: usize = 8;
/// Anything larger goes straight to the allocator of the system.
const LARGEST: usize = 1024;
const SIZES: usize = LARGEST / STEP;
/// How many pieces go from one thread to another at once.
const BATCH: usize = 64;

/// A free piece. The first of a batch that nobody has also leads to the next batch.
struct Piece {
    next: *mut Piece,
    batch: *mut Piece,
}

const _: () = assert!(size_of::<Piece>() <= STEP && align_of::<Piece>() <= ALIGN);

/// Up to [`BATCH`] free pieces of one size.
#[derive(Clone, Copy)]
struct Stack {
    top: *mut Piece,
    count: usize,
}

const EMPTY: Stack = Stack {
    top: null_mut(),
    count: 0,
};

/// What a thread has of one size. Two stacks, so that a thread that takes and gives by turns does
/// not go to the others each time.
#[derive(Clone, Copy)]
struct Own {
    now: Stack,
    /// Empty or full.
    spare: Stack,
}

const NONE: Own = Own {
    now: EMPTY,
    spare: EMPTY,
};

/// What a thread has of all sizes. The last one is not in use.
type Pieces = [Own; SIZES + 1];

// Before a thread has its variables, it asks for the memory for them. That must be a large piece,
// or `OWN` would be used before it is there.
const _: () = assert!(size_of::<Pieces>() > LARGEST);

thread_local! {
    static OWN: UnsafeCell<Pieces> = const { UnsafeCell::new([NONE; SIZES + 1]) };
}

/// Full batches of each size that no thread has.
pub struct Memory {
    is_taken: AtomicBool,
    batches: UnsafeCell<[*mut Piece; SIZES]>,
}

// SAFETY: `batches` is only used in `with_batches`, by one thread at a time.
unsafe impl Sync for Memory {}

impl Memory {
    pub const fn new() -> Self {
        Self {
            is_taken: AtomicBool::new(false),
            batches: UnsafeCell::new([null_mut(); SIZES]),
        }
    }

    /// The page must not sleep, so a thread that has to wait goes round in circles. What happens
    /// in between takes a few instructions.
    fn with_batches<T>(&self, work: impl FnOnce(&mut [*mut Piece; SIZES]) -> T) -> T {
        while self.is_taken.swap(true, Ordering::Acquire) {
            spin_loop();
        }
        // SAFETY: nobody else is between here and the store below.
        let done = work(unsafe { &mut *self.batches.get() });
        self.is_taken.store(false, Ordering::Release);
        done
    }

    /// A full batch, or an empty one if the system has no more memory.
    fn fetch(&self, size: usize) -> Stack {
        let top = self.with_batches(|batches| {
            let top = batches[size];
            if !top.is_null() {
                // SAFETY: only whole batches of free pieces are in the list.
                batches[size] = unsafe { (*top).batch };
            }
            top
        });
        if !top.is_null() {
            return Stack { top, count: BATCH };
        }
        let bytes = (size + 1) * STEP;
        // SAFETY: the size is not zero.
        let start =
            unsafe { System.alloc(Layout::from_size_align_unchecked(bytes * BATCH, ALIGN)) };
        if start.is_null() {
            return EMPTY;
        }
        let mut top = null_mut();
        for number in (0..BATCH).rev() {
            // SAFETY: the piece lies in the memory from above, which has room and is aligned for it.
            unsafe {
                let piece = start.add(number * bytes).cast::<Piece>();
                (*piece).next = top;
                top = piece;
            }
        }
        Stack { top, count: BATCH }
    }

    fn give_back(&self, size: usize, full: Stack) {
        self.with_batches(|batches| {
            // SAFETY: the piece is free, and the thread that calls gives it away.
            unsafe { (*full.top).batch = batches[size] };
            batches[size] = full.top;
        });
    }
}

/// Which size of pieces fits, if any.
fn size_of_pieces(layout: Layout) -> Option<usize> {
    let is_small = layout.size() <= LARGEST && layout.align() <= ALIGN;
    is_small.then(|| layout.size().max(1).div_ceil(STEP) - 1)
}

// SAFETY: each piece is in one stack or batch, or in use. The larger ones are those of `System`,
// and whether one is large follows from its layout alone.
unsafe impl GlobalAlloc for Memory {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let Some(size) = size_of_pieces(layout) else {
            // SAFETY: the same contract.
            return unsafe { System.alloc(layout) };
        };
        OWN.with(|own| {
            // SAFETY: only this thread has it, and nothing below allocates with `self`.
            let own = unsafe { &mut (&mut *own.get())[size] };
            if own.now.count == 0 {
                swap(&mut own.now, &mut own.spare);
            }
            if own.now.count == 0 {
                own.now = self.fetch(size);
            }
            let top = own.now.top;
            if !top.is_null() {
                own.now.count -= 1;
                // SAFETY: it is a free piece of this thread.
                own.now.top = unsafe { (*top).next };
            }
            top.cast()
        })
    }

    unsafe fn dealloc(&self, start: *mut u8, layout: Layout) {
        let Some(size) = size_of_pieces(layout) else {
            // SAFETY: the same contract, and `alloc` got it from there.
            return unsafe { System.dealloc(start, layout) };
        };
        OWN.with(|own| {
            // SAFETY: as in `alloc`.
            let own = unsafe { &mut (&mut *own.get())[size] };
            if own.now.count == BATCH {
                swap(&mut own.now, &mut own.spare);
                if own.now.count == BATCH {
                    self.give_back(size, own.now);
                    own.now = EMPTY;
                }
            }
            let piece = start.cast::<Piece>();
            // SAFETY: nobody uses it any more, and it has room for this.
            unsafe { (*piece).next = own.now.top };
            own.now.top = piece;
            own.now.count += 1;
        });
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if size_of_pieces(layout).is_none() {
            // SAFETY: the same contract.
            return unsafe { System.alloc_zeroed(layout) };
        }
        // SAFETY: the same contract, and there is room for as many zeros.
        unsafe {
            let start = self.alloc(layout);
            if !start.is_null() {
                start.write_bytes(0, layout.size());
            }
            start
        }
    }

    unsafe fn realloc(&self, start: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: the caller keeps to this.
        let wanted = unsafe { Layout::from_size_align_unchecked(size, layout.align()) };
        match (size_of_pieces(layout), size_of_pieces(wanted)) {
            // SAFETY: the same contract.
            (None, None) => unsafe { System.realloc(start, layout, size) },
            (Some(before), Some(after)) if before == after => start,
            // SAFETY: both have room for what is copied, and they are not the same.
            _ => unsafe {
                let next = self.alloc(wanted);
                if !next.is_null() {
                    next.copy_from_nonoverlapping(start, size.min(layout.size()));
                    self.dealloc(start, layout);
                }
                next
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{HashSet, VecDeque};
    use std::sync::mpsc::channel;
    use std::thread;

    use super::*;

    static MEMORY: Memory = Memory::new();

    /// Memory that is full of one number, so that a second owner would show.
    struct Filled {
        start: *mut u8,
        layout: Layout,
        number: u8,
    }

    // SAFETY: the memory belongs to whoever has this.
    unsafe impl Send for Filled {}

    impl Filled {
        fn new(bytes: usize, align: usize, number: u8) -> Self {
            let layout = Layout::from_size_align(bytes, align).unwrap();
            // SAFETY: there is at least one byte, and room for all.
            let start = unsafe { MEMORY.alloc(layout) };
            assert!(!start.is_null() && start.addr().is_multiple_of(align));
            // SAFETY: as above.
            unsafe { start.write_bytes(number, bytes) };
            Self {
                start,
                layout,
                number,
            }
        }

        fn check(&self, bytes: usize) {
            // SAFETY: all of it was written.
            let all = unsafe { std::slice::from_raw_parts(self.start, bytes) };
            assert!(
                all.iter().all(|it| *it == self.number),
                "somebody else wrote"
            );
        }

        fn resize(mut self, bytes: usize) -> Self {
            // SAFETY: it comes from there with this layout.
            self.start = unsafe { MEMORY.realloc(self.start, self.layout, bytes) };
            let kept = bytes.min(self.layout.size());
            self.check(kept);
            // SAFETY: there is room for that many.
            unsafe { self.start.write_bytes(self.number, bytes) };
            self.layout = Layout::from_size_align(bytes, self.layout.align()).unwrap();
            self
        }

        fn free(self) {
            self.check(self.layout.size());
            // SAFETY: it comes from there with this layout, and goes away here.
            unsafe { MEMORY.dealloc(self.start, self.layout) };
        }
    }

    #[test]
    fn no_piece_has_two_owners() {
        let threads = if cfg!(miri) { 2 } else { 4 };
        let steps = if cfg!(miri) { 2_000 } else { 100_000 };
        let (senders, receivers): (Vec<_>, Vec<_>) = (0..threads).map(|_| channel()).unzip();
        thread::scope(|scope| {
            for (number, inbox) in receivers.into_iter().enumerate() {
                let next = senders[(number + 1) % threads].clone();
                scope.spawn(move || {
                    let mut dice = number as u32 + 1;
                    let mut roll = |sides: usize| {
                        dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        (dice >> 8) as usize % sides
                    };
                    let mut held = VecDeque::new();
                    for step in 0..steps {
                        let bytes = match roll(20) {
                            0 => 1 + roll(5_000),
                            1 => LARGEST + roll(3) - 1,
                            _ => 1 + roll(200),
                        };
                        held.push_back(Filled::new(bytes, 1 << roll(6), step as u8));
                        if roll(4) == 0 {
                            let it: Filled = held.pop_back().unwrap();
                            held.push_back(it.resize(1 + roll(1_500)));
                        }
                        if held.len() > 300 {
                            let it = held.pop_front().unwrap();
                            if roll(2) == 0 {
                                // The other thread may be done already.
                                let _ = next.send(it).map_err(|it| it.0.free());
                            } else {
                                it.free();
                            }
                        }
                        if let Ok(it) = inbox.try_recv() {
                            it.free();
                        }
                    }
                    held.into_iter().for_each(Filled::free);
                });
            }
        });
    }

    /// Each round takes and gives whole batches, all of the same size.
    #[test]
    fn threads_can_change_batches_at_once() {
        const BYTES: usize = 700;
        let rounds = if cfg!(miri) { 3 } else { 3_000 };
        thread::scope(|scope| {
            for number in 1..=4 {
                scope.spawn(move || {
                    for _ in 0..rounds {
                        let all: Vec<_> = (0..5 * BATCH)
                            .map(|_| Filled::new(BYTES, 8, number))
                            .collect();
                        all.into_iter().for_each(Filled::free);
                    }
                });
            }
        });
    }

    /// The thread makes cities and the page gets them, or the other way round.
    #[test]
    fn what_one_thread_gives_back_serves_the_other() {
        // No other test uses this size.
        const BYTES: usize = 900;
        let (send, receive) = channel::<Vec<Filled>>();
        let (say, hear) = channel();
        let other = thread::spawn(move || {
            for all in receive {
                all.into_iter().for_each(Filled::free);
                say.send(()).unwrap();
            }
        });
        let mut places = HashSet::new();
        for _ in 0..if cfg!(miri) { 4 } else { 20 } {
            let all: Vec<_> = (0..1_000).map(|_| Filled::new(BYTES, 8, 7)).collect();
            places.extend(all.iter().map(|it| it.start.addr()));
            send.send(all).unwrap();
            hear.recv().unwrap();
        }
        drop(send);
        other.join().unwrap();
        assert!(places.len() < 2_000, "{} pieces for 1000", places.len());
    }

    #[test]
    fn zeros_are_zeros_where_something_was_before() {
        for bytes in [24, 5_000] {
            Filled::new(bytes, 8, 9).free();
            let layout = Layout::from_size_align(bytes, 8).unwrap();
            // SAFETY: there is at least one byte.
            let start = unsafe { MEMORY.alloc_zeroed(layout) };
            let zeros = Filled {
                start,
                layout,
                number: 0,
            };
            zeros.free();
        }
    }
}
