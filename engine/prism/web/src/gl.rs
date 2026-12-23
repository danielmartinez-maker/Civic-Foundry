//! Draws triangles with the graphics card.

use std::ops::Range;

use prism_game::scene::art::Sheet;
use prism_game::scene::camera::Camera;
use prism_game::scene::mesh::{Mesh, NO_SHEET, Vertex, sheet_number};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    HtmlCanvasElement, HtmlImageElement, WebGl2RenderingContext as Gl, WebGlContextAttributes,
    WebGlPowerPreference, WebGlProgram, WebGlTexture, WebGlUniformLocation,
};

/// Behind the map.
const BACKGROUND: [f32; 3] = [16.0 / 255.0, 31.0 / 255.0, 45.0 / 255.0];

const VERTEX: &str = r"#version 300 es
layout(location = 0) in vec2 at;
layout(location = 1) in vec2 on_sheet;
layout(location = 2) in float number;
layout(location = 3) in vec4 color;
uniform vec2 screen;
uniform vec2 pan;
uniform float zoom;
out vec2 point;
flat out float has_sheet;
out vec4 tint;
void main() {
    vec2 place = (at * zoom + pan) / screen;
    gl_Position = vec4(place.x * 2.0 - 1.0, 1.0 - place.y * 2.0, 0.0, 1.0);
    point = on_sheet;
    has_sheet = number < 0.0 ? 0.0 : 1.0;
    tint = vec4(color.rgb * color.a, color.a);
}";

/// Colors are multiplied by their opacity already. Plain shapes have no sheet, but look at
/// one anyway: how fast a point moves over it must be known before any choice.
const FRAGMENT: &str = r"#version 300 es
precision mediump float;
in highp vec2 point;
flat in float has_sheet;
in vec4 tint;
uniform sampler2D sheet;
out vec4 result;
void main() {
    vec4 found = texture(sheet, point / vec2(textureSize(sheet, 0)));
    result = mix(vec4(1.0), found, has_sheet) * tint;
}";

/// What is on the graphics card. It is lost with the context.
struct Card {
    program: WebGlProgram,
    pan: Option<WebGlUniformLocation>,
    sheet: Option<WebGlUniformLocation>,
    screen: Option<WebGlUniformLocation>,
    zoom: Option<WebGlUniformLocation>,
}

pub struct Painter {
    canvas: HtmlCanvasElement,
    gl: Gl,
    card: Card,
    /// To load them again if the context is lost.
    sheets: Vec<(Sheet, HtmlImageElement)>,
}

impl Painter {
    pub fn new(canvas: HtmlCanvasElement) -> Result<Self, JsValue> {
        let wishes = WebGlContextAttributes::new();
        wishes.set_alpha(false);
        wishes.set_antialias(true);
        wishes.set_power_preference(WebGlPowerPreference::HighPerformance);
        let context = canvas.get_context_with_context_options("webgl2", &wishes)?;
        let gl: Gl = context
            .ok_or("This browser cannot draw the map with WebGL 2.")?
            .dyn_into()?;
        let card = Card::new(&gl)?;
        Ok(Self {
            canvas,
            gl,
            card,
            sheets: Vec::new(),
        })
    }

    /// After the browser gave the context back.
    pub fn restore(&mut self) -> Result<(), JsValue> {
        self.card = Card::new(&self.gl)?;
        for (sheet, image) in &self.sheets {
            upload(&self.gl, *sheet, image)?;
        }
        Ok(())
    }

    pub fn sheet_count(&self) -> usize {
        self.sheets.len()
    }

    pub fn add_sheet(&mut self, sheet: Sheet, image: HtmlImageElement) -> Result<(), JsValue> {
        upload(&self.gl, sheet, &image)?;
        self.sheets.push((sheet, image));
        Ok(())
    }

    /// `size` is that of the map on the page, and `density` how many real pixels each of its
    /// pixels has.
    pub fn draw(&self, mesh: &Mesh, camera: &Camera, size: (f64, f64), density: f64) {
        let (width, height) = (
            (size.0 * density).round() as u32,
            (size.1 * density).round() as u32,
        );
        // Setting a size clears the canvas, even if it is the same.
        if (self.canvas.width(), self.canvas.height()) != (width, height) {
            self.canvas.set_width(width);
            self.canvas.set_height(height);
        }
        let gl = &self.gl;
        gl.viewport(0, 0, width as i32, height as i32);
        let [red, green, blue] = BACKGROUND;
        gl.clear_color(red, green, blue, 1.0);
        gl.clear(Gl::COLOR_BUFFER_BIT);
        gl.use_program(Some(&self.card.program));
        gl.uniform2f(self.card.screen.as_ref(), size.0 as f32, size.1 as f32);
        let pan = camera.pan();
        gl.uniform2f(self.card.pan.as_ref(), pan.x as f32, pan.y as f32);
        gl.uniform1f(self.card.zoom.as_ref(), camera.zoom() as f32);
        gl.buffer_data_with_u8_array(Gl::ARRAY_BUFFER, bytes(mesh), Gl::DYNAMIC_DRAW);
        for (sheet, corners) in runs(mesh) {
            gl.uniform1i(self.card.sheet.as_ref(), sheet);
            gl.draw_arrays(Gl::TRIANGLES, corners.start as i32, corners.len() as i32);
        }
    }
}

impl Card {
    fn new(gl: &Gl) -> Result<Self, JsValue> {
        let program = gl.create_program().ok_or("no program")?;
        for (kind, source) in [(Gl::VERTEX_SHADER, VERTEX), (Gl::FRAGMENT_SHADER, FRAGMENT)] {
            let shader = gl.create_shader(kind).ok_or("no shader")?;
            gl.shader_source(&shader, source);
            gl.compile_shader(&shader);
            gl.attach_shader(&program, &shader);
            if let Some(log) = gl.get_shader_info_log(&shader).filter(|it| !it.is_empty()) {
                web_sys::console::warn_1(&log.into());
            }
        }
        gl.link_program(&program);
        let is_linked = gl.get_program_parameter(&program, Gl::LINK_STATUS);
        // A lost context links nothing, and is given back later.
        if !is_linked.is_truthy() && !gl.is_context_lost() {
            let log = gl.get_program_info_log(&program);
            return Err(log.unwrap_or_default().into());
        }
        gl.use_program(Some(&program));
        gl.bind_buffer(Gl::ARRAY_BUFFER, gl.create_buffer().as_ref());
        let stride = size_of::<Vertex>() as i32;
        let mut offset = 0;
        for (place, (count, kind)) in [
            (2, Gl::FLOAT),
            (2, Gl::FLOAT),
            (1, Gl::FLOAT),
            (4, Gl::UNSIGNED_BYTE),
        ]
        .into_iter()
        .enumerate()
        {
            let place = place as u32;
            let is_color = kind == Gl::UNSIGNED_BYTE;
            gl.enable_vertex_attrib_array(place);
            gl.vertex_attrib_pointer_with_i32(place, count, kind, is_color, stride, offset);
            offset += if is_color { count } else { count * 4 };
        }
        gl.enable(Gl::BLEND);
        gl.blend_func(Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA);
        Ok(Self {
            pan: gl.get_uniform_location(&program, "pan"),
            sheet: gl.get_uniform_location(&program, "sheet"),
            screen: gl.get_uniform_location(&program, "screen"),
            zoom: gl.get_uniform_location(&program, "zoom"),
            program,
        })
    }
}

/// Corners one after another that need no more than one sheet.
fn runs(mesh: &Mesh) -> Vec<(i32, Range<usize>)> {
    let mut runs: Vec<(Option<f32>, Range<usize>)> = Vec::new();
    for (at, corner) in mesh.0.iter().enumerate() {
        let sheet = Some(corner.sheet).filter(|&it| it != NO_SHEET);
        match runs.last_mut() {
            Some((own, corners)) if sheet.is_none() || own.is_none() || *own == sheet => {
                *own = own.or(sheet);
                corners.end = at + 1;
            }
            _ => runs.push((sheet, at..at + 1)),
        }
    }
    let runs = runs.into_iter();
    runs.map(|(sheet, corners)| (sheet.unwrap_or(0.0) as i32, corners))
        .collect()
}

fn upload(gl: &Gl, sheet: Sheet, image: &HtmlImageElement) -> Result<(), JsValue> {
    let texture: Option<WebGlTexture> = gl.create_texture();
    gl.active_texture(Gl::TEXTURE0 + sheet_number(sheet) as u32);
    gl.bind_texture(Gl::TEXTURE_2D, texture.as_ref());
    gl.pixel_storei(Gl::UNPACK_PREMULTIPLY_ALPHA_WEBGL, 1);
    gl.tex_image_2d_with_u32_and_u32_and_html_image_element(
        Gl::TEXTURE_2D,
        0,
        Gl::RGBA as i32,
        Gl::RGBA,
        Gl::UNSIGNED_BYTE,
        image,
    )?;
    gl.generate_mipmap(Gl::TEXTURE_2D);
    for (setting, value) in [
        (Gl::TEXTURE_MIN_FILTER, Gl::LINEAR_MIPMAP_LINEAR),
        (Gl::TEXTURE_MAG_FILTER, Gl::LINEAR),
        (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
        (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
    ] {
        gl.tex_parameteri(Gl::TEXTURE_2D, setting, value as i32);
    }
    Ok(())
}

fn bytes(mesh: &Mesh) -> &[u8] {
    let corners = mesh.0.as_slice();
    // SAFETY: a `Vertex` has no padding and no pointers, and the bytes live as long.
    unsafe { std::slice::from_raw_parts(corners.as_ptr().cast(), size_of_val(corners)) }
}
