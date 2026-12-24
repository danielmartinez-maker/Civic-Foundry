//! A canvas on a page that a graphics card draws on.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use web_sys::HtmlCanvasElement;

use crate::painter::{Painter, Work};
use crate::sun::Light;
use crate::view::View;

/// The largest picture that is drawn, to either side.
pub const LARGEST: u32 = 8192;

pub struct Screen {
    pub painter: Painter,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    is_lost: Arc<AtomicBool>,
}

fn failed(error: impl std::fmt::Display) -> String {
    error.to_string()
}

#[cfg(target_arch = "wasm32")]
fn target_of(canvas: HtmlCanvasElement) -> Result<wgpu::SurfaceTarget<'static>, String> {
    Ok(wgpu::SurfaceTarget::Canvas(canvas))
}

/// The page also compiles without a browser, for checks.
#[cfg(not(target_arch = "wasm32"))]
fn target_of(_: HtmlCanvasElement) -> Result<wgpu::SurfaceTarget<'static>, String> {
    Err("Only browsers have a canvas.".into())
}

impl Screen {
    /// Fails where there is no WebGPU, and says why.
    pub async fn start(canvas: HtmlCanvasElement) -> Result<Self, String> {
        let (width, height) = (canvas.width().max(1), canvas.height().max(1));
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let target = target_of(canvas)?;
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
            .ok_or("The graphics card cannot show the canvas.")?;
        // The shader already makes colors for the screen.
        config.format = config.format.remove_srgb_suffix();
        surface.configure(&device, &config);
        Ok(Self {
            painter: Painter::new(device, queue, config.format),
            surface,
            config,
            is_lost,
        })
    }

    /// Whether the graphics card stopped working, as after an update of its driver.
    pub fn is_lost(&self) -> bool {
        self.is_lost.load(Ordering::Relaxed)
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    pub fn aspect(&self) -> f32 {
        self.config.width as f32 / self.config.height as f32
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.config.width = width.clamp(1, LARGEST);
        self.config.height = height.clamp(1, LARGEST);
        self.surface.configure(self.painter.device(), &self.config);
    }

    /// `seconds` moves waves and clouds. Returns nothing if the screen was not ready.
    pub fn draw(&mut self, view: &View, light: &Light, seconds: f32) -> Option<Work> {
        use wgpu::CurrentSurfaceTexture::{Lost, Outdated, Suboptimal, Success};
        let screen = match self.surface.get_current_texture() {
            Success(screen) | Suboptimal(screen) => screen,
            Lost | Outdated => {
                self.surface.configure(self.painter.device(), &self.config);
                return None;
            }
            _ => return None,
        };
        let work = self.painter.draw(view, light, seconds, &screen.texture);
        self.painter.queue().present(screen);
        Some(work)
    }
}
