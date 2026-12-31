//! Plays ticks on a thread that shares memory with the page, so that they do not hold up the
//! picture. `prism_game::pace` decides when.
//!
//! The thread works on a copy of the city on show, which nobody else sees until it is done.
//! See `docs/adr/0007-background-ticks.md`.

use std::cell::RefCell;
use std::mem;
use std::ops::{Deref, DerefMut};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use crate::crew::Helpers;
use crate::page;
use js_sys::{Array, Date};
use prism_city::city::City;
use prism_city::ecs::{Crew, Workers};
use prism_game::pace::{Order, Thread};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{ErrorEvent, MessageEvent, Worker, WorkerOptions, WorkerType};

const SCRIPT: &str = "./game/ticks.js";
/// What the script says once it can play.
const READY: &str = "ready";
/// More than this would mostly wait for each other.
const MOST_HELPERS: usize = 7;
/// Processors that helpers leave to the page and the thread itself.
const TAKEN: usize = 2;

/// The city that the page shows. Whoever takes it to change it makes a job that is under way
/// useless, also if nothing changes in the end.
pub struct Shown {
    city: Arc<City>,
    changes: u64,
}

impl Shown {
    pub fn new(city: City) -> Self {
        Self {
            city: Arc::new(city),
            changes: 0,
        }
    }

    pub fn replace(&mut self, city: City) {
        self.city = Arc::new(city);
        self.changes += 1;
    }

    /// The city never reads its speed, so this does not make a job useless.
    pub fn set_speed(&mut self, speed: f64) {
        Arc::make_mut(&mut self.city).set_speed(speed);
    }
}

impl Deref for Shown {
    type Target = City;

    fn deref(&self) -> &City {
        &self.city
    }
}

impl DerefMut for Shown {
    /// Makes a copy if the thread is still making its own.
    fn deref_mut(&mut self) -> &mut City {
        self.changes += 1;
        Arc::make_mut(&mut self.city)
    }
}

/// How a test lets a tick fail on the thread.
#[derive(Clone, Copy, Debug)]
pub enum Fault {
    Error,
    Panic,
    /// Of one that helps the thread.
    Helper,
}

/// What goes to the thread and comes back.
struct Job {
    order: Order,
    /// Of the city from which it starts.
    changes: u64,
    from: Option<Arc<City>>,
    /// A city that nobody needs any more. It takes a while to clear away.
    old: Option<Arc<City>>,
    played: u32,
    fault: Option<Fault>,
    helpers: Arc<Helpers>,
    result: Result<Option<City>, String>,
}

impl Job {
    fn play(&mut self) {
        let start = Date::now();
        self.old = None;
        let Some(from) = self.from.take() else { return };
        let mut city = City::clone(&from);
        // From here on the page can change its city without a copy.
        drop(from);
        match self.fault {
            None => {}
            Some(Fault::Error) => {
                self.result = Err("a test".into());
                return;
            }
            Some(Fault::Panic) => panic!("a test"),
            Some(Fault::Helper) => break_helper(&self.helpers),
        }
        city.set_workers(Workers::new(self.helpers.clone()));
        while self.played < self.order.ticks {
            if let Err(error) = city.step() {
                self.result = Err(format!("{error:?}"));
                return;
            }
            self.played += 1;
            if Date::now() - start >= self.order.limit_ms {
                break;
            }
        }
        // The page must not wait for others, so there it works alone.
        city.set_workers(Workers::default());
        self.result = Ok(Some(city));
    }

    /// Gives the job away as a number, which must go to [`Job::receive`] once.
    fn send(self: Box<Self>) -> u32 {
        Box::into_raw(self) as usize as u32
    }

    /// # Safety
    ///
    /// The number must come from [`Job::send`], and nobody else may use it from now on.
    unsafe fn receive(number: u32) -> Box<Self> {
        // SAFETY: `send` made it from a box, and by contract this is the only one who has it.
        unsafe { Box::from_raw(number as usize as *mut Self) }
    }
}

/// Lets a helper fail in the middle of a job.
fn break_helper(helpers: &Helpers) {
    assert!(helpers.count() > 0, "there are no helpers");
    let own = thread::current().id();
    let has_joined = AtomicBool::new(false);
    helpers.work(&|| {
        if thread::current().id() != own {
            has_joined.store(true, Ordering::SeqCst);
            panic!("a test");
        }
        while !has_joined.load(Ordering::SeqCst) {
            std::hint::spin_loop();
        }
    });
}

/// Gives a helper what it needs to find the others.
fn invite(helpers: &Arc<Helpers>) -> u32 {
    Arc::into_raw(helpers.clone()) as usize as u32
}

/// # Safety
///
/// The number must come from [`invite`]. That one is never taken back, so the helpers are there
/// as long as the page.
unsafe fn invited(number: u32) -> &'static Helpers {
    // SAFETY: by contract.
    unsafe { &*(number as usize as *const Helpers) }
}

/// What a helper does until the page needs it no more.
#[wasm_bindgen]
pub fn help(helpers: u32) {
    // SAFETY: only `ticks.js` calls this, with the number that `Ticker::open` sent.
    unsafe { invited(helpers) }.help();
}

/// What a helper that broke says at last.
#[wasm_bindgen(js_name = failToHelp)]
pub fn fail_to_help(helpers: u32) {
    // SAFETY: as in `help`.
    unsafe { invited(helpers) }.fail();
}

/// What the thread does with a job from the page. It must give back the answer.
#[wasm_bindgen]
pub fn play(job: u32) -> u32 {
    // SAFETY: only `ticks.js` calls this, with each number that `Ticker::begin` sent, once. The
    // page does not touch the job until the number comes back.
    let mut job = unsafe { Job::receive(job) };
    job.play();
    job.send()
}

/// What came from the thread since the last frame.
#[derive(Default)]
struct Mail {
    is_ready: bool,
    job: Option<Box<Job>>,
    error: Option<String>,
}

/// What became of a job.
pub enum Landing {
    Played { played: u32 },
    Refused { was_edited: bool },
}

/// The thread, as the page knows it.
pub struct Ticker {
    worker: Worker,
    helpers: Arc<Helpers>,
    mail: Rc<RefCell<Mail>>,
    has_job: bool,
    old: Option<Arc<City>>,
    pub counts: Counts,
    /// For the next job.
    pub fault: Option<Fault>,
}

/// For tests and measurements.
#[derive(Clone, Copy, Debug, Default)]
pub struct Counts {
    pub jobs: u32,
    pub answers: u32,
    pub thrown_away: u32,
    /// The most ticks that one job played.
    pub longest_job: u32,
}

impl Ticker {
    /// `None` if this module or the browser cannot share memory with a thread.
    pub fn start() -> Option<Self> {
        if !cfg!(target_feature = "atomics") {
            return None;
        }
        let ticker = Self::open();
        let ticker = ticker.inspect_err(web_sys::console::warn_1);
        ticker.ok()
    }

    fn open() -> Result<Self, JsValue> {
        let options = WorkerOptions::new();
        options.set_type(WorkerType::Module);
        let worker = Worker::new_with_options(SCRIPT, &options)?;
        let mail = Rc::<RefCell<Mail>>::default();

        let own = mail.clone();
        let heard = Closure::<dyn Fn(MessageEvent)>::new(move |event: MessageEvent| {
            let mut mail = own.borrow_mut();
            let data = event.data();
            if let Some(number) = data.as_f64() {
                // SAFETY: the thread answers each job once and then forgets it. Its message
                // also makes everything visible here that the thread wrote before.
                mail.job = Some(unsafe { Job::receive(number as u32) });
                return;
            }
            match data.as_string() {
                Some(word) if word == READY => mail.is_ready = true,
                word => mail.error = Some(word.unwrap_or_default()),
            }
        });
        worker.set_onmessage(Some(heard.into_js_value().unchecked_ref()));

        let own = mail.clone();
        let failed = Closure::<dyn Fn(ErrorEvent)>::new(move |event: ErrorEvent| {
            // A script that is missing has no message.
            let text = event.message();
            own.borrow_mut().error = Some(if text.is_empty() {
                "The thread did not start.".into()
            } else {
                text
            });
        });
        worker.set_onerror(Some(failed.into_js_value().unchecked_ref()));

        let parts = Array::of2(&wasm_bindgen::module(), &wasm_bindgen::memory());
        worker.post_message(&parts)?;
        let helpers = Arc::<Helpers>::default();
        let processors = page::window().navigator().hardware_concurrency() as usize;
        for _ in 0..processors.saturating_sub(TAKEN).min(MOST_HELPERS) {
            // Those that do not start are not missed: the others do their part.
            let helper = Worker::new_with_options(SCRIPT, &options)?;
            let parts = Array::of3(
                &wasm_bindgen::module(),
                &wasm_bindgen::memory(),
                &invite(&helpers).into(),
            );
            helper.post_message(&parts)?;
        }
        Ok(Self {
            worker,
            helpers,
            mail,
            has_job: false,
            old: None,
            counts: Counts::default(),
            fault: None,
        })
    }

    /// How many help the thread by now.
    pub fn helpers(&self) -> usize {
        self.helpers.count()
    }

    pub fn thread(&self) -> Thread {
        match self.has_job {
            _ if !self.mail.borrow().is_ready => Thread::None,
            true => Thread::Busy,
            false => Thread::Free,
        }
    }

    /// Must only be called while the thread is free.
    pub fn begin(&mut self, city: &Shown, order: Order) -> Result<(), JsValue> {
        let job = Box::new(Job {
            order,
            changes: city.changes,
            from: Some(city.city.clone()),
            old: self.old.take(),
            played: 0,
            fault: self.fault.take(),
            helpers: self.helpers.clone(),
            result: Ok(None),
        });
        self.has_job = true;
        self.counts.jobs += 1;
        self.worker.post_message(&job.send().into())
    }

    /// Puts the city that came back in the place of the one on show, unless that changed or
    /// time stands still. An error means that the thread is of no more use. The city on show
    /// is whole in any case.
    pub fn take(&mut self, city: &mut Shown, is_running: bool) -> Result<Option<Landing>, String> {
        let mail = mem::take(&mut *self.mail.borrow_mut());
        self.mail.borrow_mut().is_ready = mail.is_ready;
        if let Some(error) = mail.error {
            return Err(error);
        }
        let Some(job) = mail.job else {
            return Ok(None);
        };
        self.has_job = false;
        self.counts.answers += 1;
        let was_edited = job.changes != city.changes;
        if was_edited || !is_running {
            self.counts.thrown_away += 1;
            self.old = job.result.ok().flatten().map(Arc::new);
            return Ok(Some(Landing::Refused {
                was_edited: was_edited && is_running,
            }));
        }
        let Some(mut next) = job.result? else {
            return Err("The thread gave back no city.".into());
        };
        next.set_speed(city.speed());
        self.old = Some(mem::replace(&mut city.city, Arc::new(next)));
        self.counts.longest_job = self.counts.longest_job.max(job.played);
        Ok(Some(Landing::Played { played: job.played }))
    }

    /// Whether the player waits for something that will never come.
    pub fn has_job(&self) -> bool {
        self.has_job
    }
}

impl Drop for Ticker {
    /// Must not happen while a tick is under way: a thread that ends with a lock on the memory
    /// keeps the page waiting forever. So this is only for one that broke or never started.
    fn drop(&mut self) {
        self.worker.terminate();
        // They may have a lock on the memory too, so they go by themselves.
        self.helpers.dismiss();
    }
}
