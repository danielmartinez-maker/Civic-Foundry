//! The game while it runs.

use std::cell::{self, RefCell};
use std::rc::Rc;

use prism_city::city::City;
use prism_domain::world::raster::TerrainRaster;
use prism_game::alerts;
use prism_game::overlays::{Layer, View};
use prism_game::pace::{Pace, Thread, Turn};
use prism_game::panels::housing::Sample;
use prism_game::panels::{
    appeals, apprentices, banks, brain_drain, clusters, economy, recruiting, sectors, specialties,
};
use prism_game::scene::camera::{Lay, Point};
use prism_game::scene::mesh::Mesh;
use prism_game::scene::palette::Colors;
use prism_game::scene::show::{Show, Wish};
use prism_game::search::Results;
use prism_game::tools::{TOOLS, ToolSpec};
use prism_game::undo::Undo;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    HtmlCanvasElement, HtmlDialogElement, HtmlElement, HtmlImageElement, MediaQueryList,
};

use crate::events;
use crate::gl::Painter;
use crate::hud::{BROKEN, Messages, Mood, THREAD_BROKEN};
use crate::inspector::Offers;
use crate::layers::{Drawn, Fabric};
use crate::map::{Cell, Gesture};
use crate::menu::{self, Guide, Visit};
use crate::page;
use crate::preview::Note;
use crate::reading::Reading;
use crate::slots::{self, Slots};
use crate::solid::Solid;
use crate::sound::Sound;
use crate::storage::{self, Storage};
use crate::ticks::{Landing, Shown, Ticker};

/// The longest time between two frames that the city catches up on.
const LONGEST_FRAME_MS: f64 = 250.0;
const TICKS_PER_ROUND: u64 = 10;

pub struct App {
    pub city: Shown,
    /// The thread for ticks, if there is one.
    pub ticker: Option<Ticker>,
    /// When ticks are played, and where.
    pub pace: Pace,
    pub show: Show,
    pub painter: Painter,
    pub canvas: HtmlCanvasElement,
    still: Option<MediaQueryList>,
    last_frame_ms: f64,
    /// Changes whenever the player changed the city.
    pub edits: u64,
    pub needs_frame: bool,
    /// The triangles of the last frame.
    mesh: Mesh,
    /// The round and the edit that the flat map knows of while the city shows in 3D.
    pub followed: Option<(u64, u64)>,
    pub is_always_day: bool,
    /// The colors of map layers.
    pub colors: Colors,
    pub sound: Sound,
    pub reading: Reading,
    pub bindings: prism_game::keys::bindings::Bindings,
    pub gamepad: crate::gamepad::Navigation,
    pub binding_language: crate::tutorial_language::Language,
    /// How often the map was drawn.
    pub frames: u64,
    /// The tick and the edit after which the page last read the city.
    read_at: Option<(u64, u64)>,
    /// How often the page read the city.
    pub readings: u64,
    /// After a tick failed, until the player opens another city.
    pub is_broken: bool,
    /// The last group of ticks after which the panels were written.
    pub round: Option<u64>,
    pub storage: Storage,
    pub has_started_city: bool,
    pub messages: Messages,
    /// What the player last searched for.
    pub results: Results,
    /// The panel that is open.
    pub panel: Option<String>,
    /// What the list of bonds shows.
    pub bond_list: String,
    /// The front pages that the panel shows.
    pub newspapers: String,
    /// What the help from the region shows.
    pub rescue: String,

    pub tool: &'static ToolSpec,
    /// The button that gets the focus back after a tool was used with the keyboard.
    pub tool_button: Option<HtmlElement>,
    pub gesture: Option<Gesture>,
    /// The cells that the map highlights.
    pub path: Vec<Cell>,
    pub selected: Option<Cell>,
    /// Origin of the read-only Inspector planning ruler, never saved.
    pub ruler_origin: Option<Cell>,
    /// Where the keyboard would use the tool.
    pub marked: Option<Cell>,
    /// Where the pointer is on the map, for the view in 3D, which marks that cell.
    pub pointed: Option<Point>,
    pub note: Note,
    pub offers: Offers,
    pub undo: Undo,
    pub history_dialog: HtmlDialogElement,
    pub slots: Slots,
    /// The moment at which the player last saved this city or opened it.
    pub kept_at: (u64, u64),
    /// A city from a file, while the player is asked whether to open it.
    pub opening: Option<City>,

    /// The city in 3D, after the player asked for it once.
    pub solid: Option<Solid>,
    pub is_solid_starting: bool,
    pub wants_solid: bool,
    /// Whether the page shows it now, instead of the flat map.
    pub is_solid: bool,

    /// What the map shows on top of the city.
    pub view: Option<View>,
    pub fabric: Option<Fabric>,
    /// The parcel that the map outlines with a layer for the division of land.
    pub parcel: Option<String>,
    /// When the legend was written, and after how many edits.
    pub legend_key: (u64, u64),
    /// What the picture of homes was drawn from.
    pub homes: Option<Drawn>,
    pub baseline: Option<Sample>,

    /// Which outside connection comes next.
    pub next_connection: usize,
    /// Which one of each kind on the streets comes next.
    pub found: [usize; 6],
    pub raster: Option<TerrainRaster>,
    /// Counts files with ground, so that an earlier one that takes longer changes nothing.
    pub imports: u32,
    pub guide: Guide,
    /// Whether the page itself opened the comparison of taxes just now.
    pub has_opened_taxes: bool,
}

pub type Shared = Rc<RefCell<App>>;

/// Opens a city on the page and lets it run.
pub fn start(city: City) -> Result<(), JsValue> {
    let canvas: HtmlCanvasElement = page::find("#world").ok_or("no map on the page")?;
    let app = App {
        city: Shown::new(city),
        ticker: Ticker::start(),
        pace: Pace::default(),
        show: Show::rich(),
        painter: Painter::new(canvas.clone())?,
        canvas,
        still: page::window().match_media("(prefers-reduced-motion: reduce)")?,
        last_frame_ms: now(),
        edits: 0,
        needs_frame: true,
        mesh: Mesh::default(),
        followed: None,
        is_always_day: storage::is_always_day(),
        colors: storage::colors(),
        sound: Sound::new(
            storage::volume(),
            storage::sound_levels(),
            storage::sound_captions(),
        ),
        reading: Reading::kept(),
        bindings: storage::bindings(),
        gamepad: crate::gamepad::Navigation::new(storage::gamepad_navigation()),
        binding_language: storage::binding_language(),
        frames: 0,
        read_at: None,
        readings: 0,
        is_broken: false,
        round: None,
        storage: Storage::default(),
        has_started_city: false,
        messages: Messages::new(storage::muted_news()),
        results: Results::default(),
        panel: None,
        bond_list: String::new(),
        newspapers: String::new(),
        rescue: String::new(),
        tool: &TOOLS[0],
        tool_button: None,
        gesture: None,
        path: Vec::new(),
        selected: None,
        ruler_origin: None,
        marked: None,
        pointed: None,
        note: Note::default(),
        offers: Offers::default(),
        undo: Undo::default(),
        history_dialog: page::find("#action-history").ok_or("no action history on the page")?,
        slots: Slots::default(),
        kept_at: (0, 0),
        opening: None,
        solid: None,
        is_solid_starting: false,
        wants_solid: false,
        is_solid: false,
        view: None,
        fabric: None,
        parcel: None,
        legend_key: (0, 0),
        homes: None,
        baseline: None,
        next_connection: 0,
        found: [0; 6],
        raster: None,
        imports: 0,
        guide: Guide::kept(),
        has_opened_taxes: false,
    };
    let app = Rc::new(RefCell::new(app));
    app.borrow_mut().show.expect_sheets();
    app.borrow_mut().show_all();
    events::wire(&app)?;
    watch_context(&app)?;
    crate::hooks::expose(&app)?;
    slots::refresh(&app);
    run(app)
}

pub fn now() -> f64 {
    page::window().performance().map_or(0.0, |it| it.now())
}

type Step = Closure<dyn FnMut(f64)>;

/// Calls the app for each frame.
fn run(app: Shared) -> Result<(), JsValue> {
    let next: Rc<RefCell<Option<Step>>> = Rc::default();
    let this = next.clone();
    let step = move |time| {
        // First, so that the game goes on if this frame fails.
        if let Some(step) = this.borrow().as_ref() {
            request(step);
        }
        app.borrow_mut().frame(time);
        if let Err(error) = load_sheets(&app) {
            web_sys::console::error_1(&error);
        }
        slots::autosave(&app);
    };
    let step = next
        .borrow_mut()
        .insert(Closure::new(step))
        .as_ref()
        .clone();
    page::window().request_animation_frame(step.unchecked_ref())?;
    Ok(())
}

fn request(step: &Step) {
    let step = step.as_ref().unchecked_ref();
    if let Err(error) = page::window().request_animation_frame(step) {
        web_sys::console::error_1(&error);
    }
}

/// Loads the sheets that the map needs now and did not need before.
fn load_sheets(app: &Shared) -> Result<(), JsValue> {
    let wanted = app.borrow_mut().show.wanted();
    for sheet in wanted {
        let image = HtmlImageElement::new()?;
        let marks = sheet.dyes().map(|_| HtmlImageElement::new()).transpose()?;
        // The pictures have to wait for what says how they are dyed.
        let left = Rc::new(cell::Cell::new(1 + u32::from(marks.is_some())));
        let load = |target: &HtmlImageElement, name: &str| {
            let (own, left) = (app.clone(), left.clone());
            let (image, marks) = (image.clone(), marks.clone());
            let done = Closure::once_into_js(move || {
                left.set(left.get() - 1);
                if left.get() > 0 {
                    return;
                }
                let mut app = own.borrow_mut();
                match app.painter.add_sheet(sheet, image, marks) {
                    Ok(()) => app.show.add_sheet(sheet),
                    Err(error) => {
                        web_sys::console::error_1(&error);
                        app.show.give_up(sheet);
                    }
                }
            });
            let own = app.clone();
            let failed = Closure::once_into_js(move || own.borrow_mut().show.give_up(sheet));
            target.set_onload(Some(done.unchecked_ref()));
            target.set_onerror(Some(failed.unchecked_ref()));
            target.set_src(&format!("./assets/atlases/{name}.png"));
        };
        load(&image, sheet.name());
        if let (Some(marks), Some(name)) = (&marks, sheet.dyes()) {
            load(marks, name);
        }
    }
    Ok(())
}

fn watch_context(app: &Shared) -> Result<(), JsValue> {
    let canvas = app.borrow().canvas.clone();
    // Otherwise the browser never gives it back.
    let lost = Closure::<dyn Fn(web_sys::Event)>::new(|event: web_sys::Event| {
        event.prevent_default();
    });
    let app = app.clone();
    let restored = Closure::<dyn Fn()>::new(move || {
        let mut app = app.borrow_mut();
        if let Err(error) = app.painter.restore() {
            web_sys::console::error_1(&error);
        }
        app.needs_frame = true;
    });
    let lost = lost.into_js_value();
    let restored = restored.into_js_value();
    canvas.add_event_listener_with_callback("webglcontextlost", lost.unchecked_ref())?;
    canvas.add_event_listener_with_callback("webglcontextrestored", restored.unchecked_ref())
}

impl App {
    /// Fills the page for the first time.
    fn show_all(&mut self) {
        self.pick_tool("inspect");
        self.look_at_middle(false);
        self.show_rates();
        self.show_lines(None);
        self.show_policy();
        self.show_inspector();
        self.show_legend();
        if self.is_always_day {
            page::set_value("#daylight", storage::ALWAYS_DAY);
        }
        if self.colors == Colors::Clear {
            page::set_value("#layer-colors", storage::CLEAR_COLORS);
        }
        self.show_binding_hints();
        self.reading.show_choices();
        self.sound.show_choices();
        // Otherwise a menu that stays open replaces the last one with an untouched city.
        self.restart_autosave();
        self.open_menu(Visit::First);
    }

    /// Must be called after each change of the city by the player.
    pub fn edited(&mut self) {
        self.edits += 1;
        self.needs_frame = true;
    }

    /// Whether the player prefers that things do not move.
    pub fn is_still(&self) -> bool {
        self.still.as_ref().is_some_and(MediaQueryList::matches)
    }

    pub fn lay(&self) -> Lay {
        let grid = &self.city.world.terrain().grid;
        Lay {
            width: grid.width,
            height: grid.height,
            turn: self.show.camera.turn(),
        }
    }

    fn frame(&mut self, time: f64) {
        let last_frame_ms = time - self.last_frame_ms;
        self.last_frame_ms = time;
        self.play_sounds(time);
        if self.is_broken {
            return;
        }
        self.poll_gamepad();
        let is_running = self.is_running();
        if is_running {
            let passed = last_frame_ms.clamp(0.0, LONGEST_FRAME_MS);
            self.pace.pass(passed, self.city.speed(), self.thread());
        }
        self.take_ticks(is_running);
        if is_running && !self.run_ticks(last_frame_ms) {
            return;
        }
        self.choose_map();
        self.draw(time);
        self.show_passersby();
        self.show_round();
        self.refresh_legend();
        self.read_city();
        self.show_bonds();
        self.tell_of_trouble();
        self.show_news();
        self.show_preview(time);
    }

    fn show_receiving_status(&self) {
        page::write(
            "[data-receiving-status]",
            &economy::receiving_status(&self.city),
        );
    }

    fn is_running(&self) -> bool {
        self.city.speed() > 0.0 && !menu::is_menu_open() && !self.history_dialog.open()
    }

    /// Writes what follows from the city alone. Ticks and edits are all that change it, and
    /// there are many frames between them.
    fn read_city(&mut self) {
        let now = Some((self.city.tick, self.edits));
        if self.read_at == now {
            return;
        }
        let changed_by_edit = self.read_at.is_none_or(|(_, edits)| edits != self.edits);
        self.read_at = now;
        self.readings += 1;
        if changed_by_edit {
            self.follow_patents();
            self.follow_clinical_study();
        }
        self.show_hud();
        if self.panel.as_deref() == Some("economy") {
            // The clock can cross a receiving boundary between full Economy refreshes.
            self.show_receiving_status();
        } else if self.panel.as_deref() == Some("housing") {
            // Crew bookings can release on this tick, or a paused edit can cancel one.
            self.refresh_crew_dispatch();
        } else if self.panel.as_deref() == Some("city")
            && self.city.goals().custom_challenge().is_some()
        {
            // The authored challenge's review can land between full City panel refreshes.
            self.refresh_custom_challenge_status();
        }
        page::write(r#"[data-debug="traffic"]"#, &alerts::traffic(&self.city));
        page::write("[data-toll-status]", &alerts::tolls(&self.city));
        self.tell_of_goals();
        self.look_for_trouble();
        self.show_undo();
    }

    /// Shows what the thread made since the last frame.
    fn take_ticks(&mut self, is_running: bool) {
        let Some(ticker) = &mut self.ticker else {
            return;
        };
        let has_job = ticker.has_job();
        match ticker.take(&mut self.city, is_running) {
            Ok(None) => {}
            Ok(Some(Landing::Refused { was_edited })) => {
                self.pace.refused(was_edited);
            }
            Ok(Some(Landing::Played { played })) => {
                self.pace.landed(played);
                self.follow_ticks();
            }
            Err(error) => {
                web_sys::console::error_1(&format!("The thread for ticks: {error}").into());
                self.ticker = None;
                self.pace.restart();
                // Otherwise nothing is lost, and the page goes on alone.
                if has_job {
                    self.set_speed(0.0);
                    self.say(THREAD_BROKEN, Mood::Bad);
                }
            }
        }
    }

    /// Plays the ticks that are due, or lets the thread do it. Whether all went well.
    fn run_ticks(&mut self, last_frame_ms: f64) -> bool {
        let mut has_played = false;
        loop {
            match self.pace.next(self.thread(), last_frame_ms) {
                Turn::Wait => break,
                Turn::Send(order) => {
                    let Some(ticker) = &mut self.ticker else {
                        break;
                    };
                    if let Err(error) = ticker.begin(&self.city, order) {
                        web_sys::console::error_1(&error);
                        self.ticker = None;
                    }
                }
                Turn::Here => {
                    if let Err(error) = self.city.step() {
                        web_sys::console::error_1(&format!("A tick failed: {error:?}").into());
                        self.is_broken = true;
                        self.pace.restart();
                        self.set_speed(0.0);
                        self.say(BROKEN, Mood::Bad);
                        return false;
                    }
                    has_played = true;
                }
            }
        }
        if has_played {
            self.follow_ticks();
        }
        true
    }

    pub fn thread(&self) -> Thread {
        self.ticker.as_ref().map_or(Thread::None, Ticker::thread)
    }

    fn follow_ticks(&mut self) {
        self.tell_of_crashes();
        self.follow_works();
    }

    /// Writes the panel that follows the city, but not with every tick.
    fn show_round(&mut self) {
        let round = Some(self.city.tick / TICKS_PER_ROUND);
        if self.round == round {
            return;
        }
        self.round = round;
        self.show_panel();
        self.follow_equipment();
        self.follow_rental_covenant();
        self.follow_assessment();
        self.follow_patents();
        self.follow_clinical_study();
    }

    /// Writes what the open panel tells of the city. Closed ones wait until they open: in a
    /// large city, all of them together take longer than many frames.
    pub fn show_panel(&mut self) {
        match self.panel.as_deref() {
            Some("city") => {
                self.show_street_counts();
                self.show_mood();
            }
            Some("news") => self.show_newspapers(),
            Some("transit") => self.show_service(),
            Some("economy") => {
                page::write_html("[data-economy-summary]", &economy::html(&self.city));
                self.show_receiving_status();
                page::write(
                    "[data-loading-overflow-status]",
                    economy::loading_overflow_status(&self.city),
                );
                page::write(
                    "[data-freight-dispatch-status]",
                    &economy::dispatch_status(&self.city),
                );
                page::write(
                    "[data-freight-expansion-status]",
                    &economy::freight_expansion_status(&self.city),
                );
                let offer = self.city.quote_freight_expansion().ok();
                let buy = r#"[data-action="expand-freight-slots"]"#;
                page::set_disabled(
                    buy,
                    !offer.is_some_and(|quote| self.city.can_pay(quote.cost)),
                );
                if let Some(button) = page::find::<web_sys::Element>(buy) {
                    let expected = offer.map_or_else(String::new, |quote| quote.before.to_string());
                    page::set_attribute(&button, "data-before", &expected);
                }
                page::write("[data-appeals]", &appeals::status(&self.city));
                let continuance = self.city.appeal_continuance_offer();
                page::write(
                    "[data-appeal-continuance-status]",
                    &appeals::continuance_offer(&self.city, continuance),
                );
                page::set_disabled(r#"[data-action="continue-appeal"]"#, continuance.is_err());
                page::write("[data-firm-trust]", &appeals::trust(&self.city));
                let can_answer = appeals::can_answer(&self.city);
                page::set_hidden("[data-appeal-answers]", !can_answer);
                page::write_html("[data-specialties]", &specialties::html(&self.city));
                page::write("[data-promoted-status]", &specialties::status(&self.city));
                page::write(
                    "[data-stay-grants-status]",
                    &brain_drain::status(&self.city),
                );
                page::write("[data-recruiting-status]", &recruiting::status(&self.city));
                page::write(
                    "[data-apprentices-status]",
                    &apprentices::status(&self.city),
                );
                page::write_html("[data-clusters]", &clusters::html(&self.city));
                page::write_html("[data-banks]", &banks::html(&self.city));
                page::write_html("[data-sectors]", &sectors::html(&self.city));
            }
            Some("housing") => self.show_housing(),
            _ => {}
        }
    }

    fn draw(&mut self, time: f64) {
        let place = self.canvas.get_bounding_client_rect();
        let (width, height) = (place.width(), place.height());
        if width <= 0.0 || height <= 0.0 {
            return;
        }
        if self.is_solid {
            self.draw_solid(time, (width, height));
            self.draw_homes(self.lay(), (width, height));
            // The flat map also knows who is on the streets, but nobody has to see it move.
            let key = Some((self.city.tick / TICKS_PER_ROUND, self.edits));
            if self.followed == key {
                return;
            }
            self.followed = key;
        }
        let wish = Wish {
            // Homes have a picture of their own.
            overlay: self.view.filter(|it| it.layer() != Layer::Housing),
            colors: self.colors,
            parcel: self.parcel.as_deref().zip(self.fabric),
            selected: self.selected,
            path: &self.path,
            speed: self.city.speed(),
            tick_share: self.pace.share(),
            now_ms: time,
            is_still: self.is_still(),
            screen: Point::new(width, height),
            edits: self.edits,
        };
        // Colors that mean something must look the same at any time.
        let has_layer = self.view.is_some() || self.fabric.is_some();
        self.show.has_nights = !self.is_always_day && !has_layer;
        let is_new = self.show.update(&self.city, &wish);
        if !self.is_solid {
            self.draw_homes(self.lay(), (width, height));
        }
        if self.is_solid || (!is_new && !self.needs_frame) {
            return;
        }
        self.needs_frame = false;
        self.frames += 1;
        // Keeps its room, because the next frame needs about as much.
        let mut mesh = std::mem::take(&mut self.mesh);
        mesh.0.clear();
        for part in self.show.frame() {
            mesh.add(part, &self.show.camera);
        }
        let density = page::window().device_pixel_ratio().max(1.0);
        let camera = &self.show.camera;
        let daylight = self.show.daylight();
        self.painter
            .draw(&mesh, camera, daylight, (width, height), density);
        self.mesh = mesh;
    }
}
