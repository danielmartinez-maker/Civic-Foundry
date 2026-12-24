//! What the page of the 3D view can do with a city.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use glam::Vec2;
use js_sys::Promise;
use js_sys::futures::JsFuture;
use prism_city::city::City;
use prism_game::scene::daylight::hour;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::{JsError, JsValue};
use web_sys::HtmlCanvasElement;

use crate::painter::{Painter, Work};
use crate::sun::Light;
use crate::view::View;

type Result<T> = std::result::Result<T, JsError>;

/// The largest picture that is drawn, to either side.
const LARGEST: u32 = 8192;

#[wasm_bindgen]
pub struct CityView {
    city: City,
    view: View,
    painter: Painter,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    card: String,
    /// Instead of the clock of the city.
    hour: Option<f32>,
    work: Work,
    is_lost: Arc<AtomicBool>,
}

fn failed(error: impl std::fmt::Display) -> JsError {
    JsError::new(&error.to_string())
}

#[wasm_bindgen(wasm_bindgen_futures = js_sys::futures)]
impl CityView {
    /// Opens the starting city on a canvas.
    pub async fn start(canvas: HtmlCanvasElement) -> Result<CityView> {
        std::panic::set_hook(Box::new(|panic| {
            web_sys::console::error_1(&panic.to_string().into());
        }));
        let (width, height) = (canvas.width().max(1), canvas.height().max(1));
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let target = wgpu::SurfaceTarget::Canvas(canvas);
        let surface = instance.create_surface(target).map_err(failed)?;
        let wish = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        };
        let adapter = instance.request_adapter(&wish).await.map_err(failed)?;
        let most = adapter.limits();
        let limits = wgpu::Limits {
            // Large cities need more than every card has.
            max_buffer_size: most.max_buffer_size,
            ..Default::default()
        };
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_limits: limits,
                ..Default::default()
            })
            .await
            .map_err(failed)?;
        device.on_uncaptured_error(Arc::new(|error: wgpu::Error| {
            web_sys::console::error_1(&error.to_string().into());
        }));
        let is_lost = Arc::new(AtomicBool::new(false));
        let lost = Arc::clone(&is_lost);
        device.set_device_lost_callback(move |_, reason| {
            web_sys::console::warn_1(&reason.into());
            lost.store(true, Ordering::Relaxed);
        });
        let mut config = surface
            .get_default_config(&adapter, width, height)
            .ok_or_else(|| JsError::new("The graphics card cannot show the canvas."))?;
        // The shader already makes colors for the screen.
        config.format = config.format.remove_srgb_suffix();
        surface.configure(&device, &config);
        let city = City::starter().map_err(|error| JsError::new(&error.0))?;
        let mut painter = Painter::new(device, queue, config.format);
        let view = View::new(&city);
        painter.open(&view);
        Ok(Self {
            card: adapter.get_info().name,
            city,
            view,
            painter,
            surface,
            config,
            hour: None,
            work: Work::default(),
            is_lost,
        })
    }

    pub fn open_starter(&mut self) -> Result<()> {
        let city = City::starter().map_err(|error| JsError::new(&error.0))?;
        self.open(city);
        Ok(())
    }

    pub fn open_valley(&mut self) -> Result<()> {
        let city = City::mountain_valley();
        self.open(city.map_err(|error| JsError::new(&error.0))?);
        Ok(())
    }

    /// Opens a saved city. If it is damaged, the city from before stays.
    pub fn open_save(&mut self, save: &str) -> Result<()> {
        let city = City::load(save.as_bytes());
        self.open(city.map_err(|error| failed(format!("This save cannot be opened: {error:?}")))?);
        Ok(())
    }

    /// Lets the city live for some ticks.
    pub fn run(&mut self, ticks: u32) -> Result<()> {
        for _ in 0..ticks {
            let step = self.city.step();
            step.map_err(|error| failed(format!("A tick failed: {error:?}")))?;
        }
        let changes = self.view.show(&self.city);
        self.painter.load(&self.view, changes);
        Ok(())
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width.clamp(1, LARGEST);
        self.config.height = height.clamp(1, LARGEST);
        self.surface.configure(self.painter.device(), &self.config);
    }

    /// Draws the city. `seconds` moves waves and clouds.
    pub fn draw(&mut self, seconds: f32) {
        use wgpu::CurrentSurfaceTexture::{Lost, Outdated, Suboptimal, Success};
        let screen = match self.surface.get_current_texture() {
            Success(screen) | Suboptimal(screen) => screen,
            Lost | Outdated => {
                self.surface.configure(self.painter.device(), &self.config);
                return;
            }
            _ => return,
        };
        let light = self.light();
        self.work = self
            .painter
            .draw(&self.view, &light, seconds, &screen.texture);
        self.painter.queue().present(screen);
    }

    /// The same as pixels of red, green, blue and opacity, row by row.
    /// Nothing else may be called until it is there, so tests open the page with `?still`.
    pub async fn picture(&mut self, seconds: f32) -> Result<Vec<u8>> {
        let (width, height) = (self.config.width, self.config.height);
        let sheet = self.painter.sheet(width, height);
        let light = self.light();
        self.work = self.painter.draw(&self.view, &light, seconds, &sheet);
        let (buffer, row) = self.painter.read(&sheet);
        let mut ready = |done: js_sys::Function, failed: js_sys::Function| {
            buffer.map_async(wgpu::MapMode::Read, .., move |it| {
                let then = if it.is_ok() { done } else { failed };
                // It cannot fail, as these are functions of the browser.
                let _ = then.call0(&JsValue::NULL);
            });
        };
        let ready = JsFuture::from(Promise::new(&mut ready)).await;
        ready.map_err(|_| JsError::new("The picture could not be read."))?;
        let pixels = buffer.get_mapped_range(..).map_err(failed)?.to_vec();
        buffer.destroy();
        sheet.destroy();
        let is_blue_first = matches!(self.config.format, wgpu::TextureFormat::Bgra8Unorm);
        let mut out = Vec::with_capacity((width * height * 4) as usize);
        for line in pixels.chunks(row as usize) {
            for pixel in line[..width as usize * 4].chunks(4) {
                let [a, green, b] = [pixel[0], pixel[1], pixel[2]];
                let (red, blue) = if is_blue_first { (b, a) } else { (a, b) };
                out.extend([red, green, blue, 255]);
            }
        }
        Ok(out)
    }

    /// Places in the picture are from -1 on the left and at the bottom to 1.
    pub fn zoom(&mut self, factor: f32, x: f32, y: f32) {
        let aspect = self.aspect();
        let land = &self.view.land;
        self.view.camera.zoom(factor, Vec2::new(x, y), aspect, land);
    }

    pub fn drag(&mut self, from_x: f32, from_y: f32, to_x: f32, to_y: f32) {
        let (from, to) = (Vec2::new(from_x, from_y), Vec2::new(to_x, to_y));
        let aspect = self.aspect();
        self.view.camera.drag(from, to, aspect, &self.view.land);
    }

    /// In radians, counterclockwise and toward a look straight down.
    pub fn turn(&mut self, turn: f32, tilt: f32) {
        self.view.camera.turn_by(turn);
        self.view.camera.tilt_by(tilt);
    }

    pub fn go(&mut self, right: f32, ahead: f32) {
        self.view.camera.go(right, ahead, &self.view.land);
    }

    pub fn home(&mut self) {
        self.view.look_at_city(&self.city);
    }

    pub fn look_at(&mut self, column: f64, row: f64) {
        let place = crate::on_ground(column, row);
        self.view.camera.look_at(place, &self.view.land);
    }

    /// The column and the row of what is seen there, or nothing.
    pub fn pick(&self, x: f32, y: f32) -> Option<Vec<u32>> {
        let (column, row) = self.view.pick(Vec2::new(x, y), self.aspect())?;
        Some(vec![column as u32, row as u32])
    }

    /// Where the middle of a cell is in the picture, or nothing behind the camera.
    pub fn find(&self, column: f64, row: f64) -> Option<Vec<f32>> {
        let at = crate::on_ground(column, row);
        let at = at.extend(self.view.land.height(at));
        let eye = self.view.camera.eye(&self.view.land, self.aspect());
        eye.project(at).map(|it| it.to_array().to_vec())
    }

    /// Without a value, the clock of the city.
    pub fn set_hour(&mut self, hour: Option<f32>) {
        self.hour = hour.filter(|it| it.is_finite());
    }

    pub fn hour(&self) -> f32 {
        self.hour.unwrap_or_else(|| hour(self.city.tick) as f32)
    }

    /// Whether the graphics card stopped working, as after an update of its driver.
    pub fn is_lost(&self) -> bool {
        self.is_lost.load(Ordering::Relaxed)
    }

    pub fn card(&self) -> String {
        self.card.clone()
    }

    /// Things that stand, vehicles, models, thousands of triangles, draws and the tick.
    pub fn numbers(&self) -> Vec<u32> {
        let (standing, moving) = self.view.counts();
        vec![
            standing as u32,
            moving as u32,
            self.view.models() as u32,
            (self.work.triangles / 1000) as u32,
            self.work.draws,
            self.city.tick as u32,
        ]
    }
}

impl CityView {
    fn open(&mut self, city: City) {
        self.view = View::new(&city);
        self.city = city;
        self.painter.open(&self.view);
    }

    fn aspect(&self) -> f32 {
        self.config.width as f32 / self.config.height as f32
    }

    fn light(&self) -> Light {
        Light::at(self.hour())
    }
}
