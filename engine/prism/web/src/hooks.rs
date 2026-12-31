//! What tests and the desktop app reach the game through, as `window.__civicApp`.

use std::cell::RefMut;

use prism_city::city::City;
use prism_game::pace::Thread;
use prism_game::scene::art::Catalog;
use prism_game::scene::camera::Point;
use prism_game::scene::daylight::hour;
use prism_game::tools::TOOLS;
use prism_world::terrain_generator::Preset;
use prism_world::world::World;
use serde_json::json;
use wasm_bindgen::JsValue;
use wasm_bindgen::prelude::wasm_bindgen;

use crate::app::{App, Shared};
use crate::page;
use crate::ticks::{Fault, Ticker};

const METERS_PER_CELL: f64 = 30.0;

#[wasm_bindgen]
pub struct Handle(Shared);

/// Makes the game reachable for tests.
pub fn expose(app: &Shared) -> Result<(), JsValue> {
    let handle = JsValue::from(Handle(app.clone()));
    js_sys::Reflect::set(&page::window(), &"__civicApp".into(), &handle)?;
    Ok(())
}

fn text(error: impl std::fmt::Debug) -> JsValue {
    js_sys::Error::new(&format!("{error:?}")).into()
}

impl Handle {
    fn app(&self) -> Result<RefMut<'_, App>, JsValue> {
        self.0.try_borrow_mut().map_err(text)
    }
}

#[wasm_bindgen]
impl Handle {
    /// What the page is showing, as JSON.
    pub fn state(&self) -> Result<String, JsValue> {
        let app = self.app()?;
        let grid = &app.city.world.terrain().grid;
        let counts = app.ticker.as_ref().map(|it| it.counts).unwrap_or_default();
        let state = json!({
            "tick": app.city.tick,
            "hour": hour(app.city.tick),
            "isAlwaysDay": app.is_always_day,
            "speed": app.city.speed(),
            "funds": app.city.treasury.balance(),
            "width": grid.width,
            "height": grid.height,
            "tool": app.tool.id,
            "selected": app.selected.map(|(x, y)| json!({ "x": x, "y": y })),
            "marked": app.marked,
            "parcel": app.parcel,
            "zoom": app.show.camera.zoom(),
            "turn": app.show.camera.turn(),
            "frames": app.frames,
            "readings": app.readings,
            "hasThread": app.thread() != Thread::None,
            "helpers": app.ticker.as_ref().map_or(0, Ticker::helpers),
            "jobs": counts.jobs,
            "answers": counts.answers,
            "thrownAway": counts.thrown_away,
            "longestJob": counts.longest_job,
            "isSolid": app.is_solid,
            "wantsSolid": app.wants_solid,
            "solid": app.solid.as_ref().map(crate::solid::Solid::numbers),
            "sheets": app.painter.sheet_count(),
            "isLoading": app.show.is_waiting(),
            // In 3D nothing bounces, and the flat map waits.
            "isChanging": !app.is_solid && app.show.is_changing(),
            "isBroken": app.is_broken,
            "sound": app.sound.numbers(),
        });
        Ok(state.to_string())
    }

    /// All pictures and where they are on their sheets, as JSON.
    pub fn pictures(&self) -> String {
        let catalog = Catalog::rich();
        let pictures = catalog.entries().iter().map(|it| {
            let sheet = it.picture.sheet;
            let (layout, (x, y)) = (sheet.layout(), it.picture.corner());
            json!({
                "name": it.name,
                "sheet": sheet.name(),
                "x": x,
                "y": y,
                "width": layout.width,
                "height": layout.height,
            })
        });
        json!(pictures.collect::<Vec<_>>()).to_string()
    }

    /// Runs the city at once, also when it is paused.
    pub fn step(&self, ticks: u32) -> Result<(), JsValue> {
        let mut app = self.app()?;
        for _ in 0..ticks {
            app.city.step().map_err(text)?;
        }
        app.needs_frame = true;
        Ok(())
    }

    /// The next picture brings an autosave, if anything happened to the city.
    #[wasm_bindgen(js_name = hurryAutosave)]
    pub fn hurry_autosave(&self) -> Result<(), JsValue> {
        self.app()?.hurry_autosave();
        Ok(())
    }

    /// Lets the next job of the thread end in an `error`, a `panic` or
    /// one of a `helper`.
    #[wasm_bindgen(js_name = breakThread)]
    pub fn break_thread(&self, how: &str) -> Result<(), JsValue> {
        let mut app = self.app()?;
        let ticker = app.ticker.as_mut().ok_or("there is no thread")?;
        ticker.fault = Some(match how {
            "error" => Fault::Error,
            "panic" => Fault::Panic,
            "helper" => Fault::Helper,
            _ => return Err("no such fault".into()),
        });
        Ok(())
    }

    #[wasm_bindgen(js_name = setSpeed)]
    pub fn set_speed(&self, speed: f64) -> Result<(), JsValue> {
        self.app()?.set_speed(speed);
        Ok(())
    }

    pub fn save(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.app()?.city.saved()).map_err(text)
    }

    pub fn load(&self, save: &str) -> Result<(), JsValue> {
        let city = City::load(save.as_bytes()).map_err(text)?;
        self.app()?.open_city(city);
        Ok(())
    }

    /// Opens an empty city on a plain, paused.
    #[wasm_bindgen(js_name = openPlain)]
    pub fn open_plain(
        &self,
        width: usize,
        height: usize,
        seed: u32,
        funds: f64,
    ) -> Result<(), JsValue> {
        let world = World::generate(seed, width, height, METERS_PER_CELL, Preset::Plain);
        let mut city = City::found(&world.map_err(text)?, funds).map_err(text)?;
        city.set_speed(0.0);
        self.app()?.open_city(city);
        Ok(())
    }

    /// Drags a tool from one cell to another, without the pointer.
    #[wasm_bindgen(js_name = useTool)]
    pub fn use_tool(&self, id: &str, from: &[usize], to: &[usize]) -> Result<String, JsValue> {
        let spec = TOOLS.iter().find(|it| it.id == id).ok_or("no such tool")?;
        let mut app = self.app()?;
        let grid = &app.city.world.terrain().grid;
        let (width, height) = (grid.width, grid.height);
        let index = |cell: &[usize]| match *cell {
            [x, y] if x < width && y < height => Ok(y * width + x),
            _ => Err("no such cell"),
        };
        let cells = [index(from)?, index(to)?];
        let App { city, undo, .. } = &mut *app;
        let result = undo.use_tool(city, spec, cells);
        if result.is_ok() {
            app.edited();
        }
        app.show_undo();
        Ok(result?)
    }

    /// Shows a cell in the Inspector.
    pub fn inspect(&self, x: usize, y: usize) -> Result<(), JsValue> {
        self.app()?.inspect((x, y));
        Ok(())
    }

    #[wasm_bindgen(js_name = lookAt)]
    pub fn look_at(&self, x: usize, y: usize) -> Result<(), JsValue> {
        self.app()?.look_at((x, y), false);
        Ok(())
    }

    /// The middle of a cell, in pixels from the corner of the map.
    pub fn point(&self, x: usize, y: usize) -> Result<Vec<f64>, JsValue> {
        let app = self.app()?;
        let Point { x, y } = app.point_of((x, y)).ok_or("not in the picture")?;
        Ok(vec![x, y])
    }
}
