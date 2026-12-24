//! Draws triangles with the graphics card.

use std::collections::HashMap;
use std::ops::Range;

use prism_game::scene::art::Sheet;
use prism_game::scene::camera::Camera;
use prism_game::scene::daylight::Daylight;
use prism_game::scene::look::palette;
use prism_game::scene::mesh::{Mesh, NO_SHEET, Vertex, sheet_number};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    HtmlCanvasElement, HtmlImageElement, WebGl2RenderingContext as Gl, WebGlContextAttributes,
    WebGlPowerPreference, WebGlProgram, WebGlTexture, WebGlUniformLocation,
};

/// Behind the map.
const BACKGROUND: [f32; 3] = [16.0 / 255.0, 31.0 / 255.0, 45.0 / 255.0];

/// `COLORS` stands for the size of the palette.
const VERTEX: &str = r"#version 300 es
layout(location = 0) in vec2 at;
layout(location = 1) in vec2 on_sheet;
layout(location = 2) in float number;
layout(location = 3) in vec4 color;
layout(location = 4) in vec4 dyes;
uniform vec2 screen;
uniform vec2 pan;
uniform float zoom;
uniform vec3 palette[COLORS];
out vec2 point;
flat out float has_sheet;
out vec4 tint;
flat out mat3 paints;
flat out vec3 is_dyed;
flat out float night;
void main() {
    vec2 place = (at * zoom + pan) / screen;
    gl_Position = vec4(place.x * 2.0 - 1.0, 1.0 - place.y * 2.0, 0.0, 1.0);
    point = on_sheet;
    has_sheet = number < 0.0 ? 0.0 : 1.0;
    tint = vec4(color.rgb * color.a, color.a);
    paints = mat3(palette[int(dyes.x)], palette[int(dyes.y)], palette[int(dyes.z)]);
    is_dyed = step(0.5, dyes.xyz);
    night = dyes.w;
}";

/// Colors are multiplied by their opacity already. Plain shapes have no sheet, but look at
/// one anyway: how fast a point moves over it must be known before any choice. Dyed parts keep
/// how light they are and nothing else of their color.
///
/// White on a sheet of marks says that a lamp or a window shines after dark, and how light it
/// is says how late: lamps are white, windows are darker. What is left of the mark without
/// the white is a dye. By day, only dyes count.
const FRAGMENT: &str = r"#version 300 es
precision mediump float;
in highp vec2 point;
flat in float has_sheet;
in vec4 tint;
flat in mat3 paints;
flat in vec3 is_dyed;
flat in float night;
uniform vec3 ambient;
uniform float lamps;
uniform float late;
uniform sampler2D sheet;
uniform sampler2D marks;
out vec4 result;
void main() {
    if (night > 1.5) {
        float near = max(0.0, 1.0 - dot(point, point));
        vec3 light = tint.rgb * near * near * lamps;
        // It adds to what is there, but less where it is light already, as in a queue of cars.
        result = vec4(light, max(light.r, max(light.g, light.b)) * 1.25);
        return;
    }
    highp vec2 place = point / vec2(textureSize(sheet, 0));
    vec4 found = texture(sheet, place);
    vec3 mark = texture(marks, place).rgb;
    float shine = min(mark.r, min(mark.g, mark.b));
    mark = (mark - shine) / max(1.0 - shine, 0.01) * is_dyed;
    float light = dot(found.rgb, vec3(0.3, 0.59, 0.11));
    found.rgb = mix(found.rgb, min(paints[0] * light, found.a), mark.r);
    found.rgb = mix(found.rgb, min(paints[1] * light, found.a), mark.g);
    found.rgb = mix(found.rgb, min(paints[2] * light, found.a), mark.b);
    result = mix(vec4(1.0), found, has_sheet) * tint;
    vec3 window = mix(vec3(1.0, 0.66, 0.3), vec3(1.0, 0.86, 0.6), shine);
    // Lamps have a color of their own.
    window = mix(window, min(found.rgb * 1.5, 1.0), smoothstep(0.85, 0.95, shine));
    float lit = smoothstep(late, late + 0.1, shine) * lamps * has_sheet;
    vec3 dark = result.rgb * mix(ambient, vec3(1.0), night);
    result.rgb = mix(dark, window * result.a, lit);
}";

/// A sheet of pictures, with what says how they can be dyed.
struct Loaded {
    sheet: Sheet,
    image: HtmlImageElement,
    marks: Option<HtmlImageElement>,
}

/// What is on the graphics card. It is lost with the context.
struct Card {
    program: WebGlProgram,
    pan: Option<WebGlUniformLocation>,
    screen: Option<WebGlUniformLocation>,
    zoom: Option<WebGlUniformLocation>,
    ambient: Option<WebGlUniformLocation>,
    lamps: Option<WebGlUniformLocation>,
    late: Option<WebGlUniformLocation>,
    /// The pictures of each sheet and their marks.
    textures: HashMap<i32, [Option<WebGlTexture>; 2]>,
    /// For sheets without marks.
    no_marks: Option<WebGlTexture>,
}

pub struct Painter {
    canvas: HtmlCanvasElement,
    gl: Gl,
    card: Card,
    /// To load them again if the context is lost.
    sheets: Vec<Loaded>,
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
        for loaded in &self.sheets {
            self.card.upload(&self.gl, loaded)?;
        }
        Ok(())
    }

    pub fn sheet_count(&self) -> usize {
        self.sheets.len()
    }

    pub fn add_sheet(
        &mut self,
        sheet: Sheet,
        image: HtmlImageElement,
        marks: Option<HtmlImageElement>,
    ) -> Result<(), JsValue> {
        let loaded = Loaded {
            sheet,
            image,
            marks,
        };
        self.card.upload(&self.gl, &loaded)?;
        self.sheets.push(loaded);
        Ok(())
    }

    /// `size` is that of the map on the page, and `density` how many real pixels each of its
    /// pixels has.
    pub fn draw(
        &self,
        mesh: &Mesh,
        camera: &Camera,
        daylight: Daylight,
        size: (f64, f64),
        density: f64,
    ) {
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
        let Daylight {
            ambient: [red, green, blue],
            lamps,
            late,
        } = daylight;
        gl.uniform3f(self.card.ambient.as_ref(), red, green, blue);
        gl.uniform1f(self.card.lamps.as_ref(), lamps);
        gl.uniform1f(self.card.late.as_ref(), late);
        gl.buffer_data_with_u8_array(Gl::ARRAY_BUFFER, bytes(mesh), Gl::DYNAMIC_DRAW);
        for (sheet, corners) in runs(mesh) {
            if let Some(textures) = sheet.and_then(|it| self.card.textures.get(&it)) {
                for (unit, texture) in (0..).zip(textures) {
                    gl.active_texture(Gl::TEXTURE0 + unit);
                    gl.bind_texture(Gl::TEXTURE_2D, texture.as_ref());
                }
            }
            gl.draw_arrays(Gl::TRIANGLES, corners.start as i32, corners.len() as i32);
        }
    }
}

impl Card {
    fn new(gl: &Gl) -> Result<Self, JsValue> {
        let program = gl.create_program().ok_or("no program")?;
        let palette: Vec<_> = palette().iter().flat_map(|it| it.factor()).collect();
        let vertex = VERTEX.replace("COLORS", &(palette.len() / 3).to_string());
        for (kind, source) in [
            (Gl::VERTEX_SHADER, &*vertex),
            (Gl::FRAGMENT_SHADER, FRAGMENT),
        ] {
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
            (4, Gl::UNSIGNED_BYTE),
        ]
        .into_iter()
        .enumerate()
        {
            let place = place as u32;
            let is_small = kind == Gl::UNSIGNED_BYTE;
            // Dyes are whole numbers.
            let is_share = is_small && place == 3;
            gl.enable_vertex_attrib_array(place);
            gl.vertex_attrib_pointer_with_i32(place, count, kind, is_share, stride, offset);
            offset += if is_small { count } else { count * 4 };
        }
        gl.enable(Gl::BLEND);
        gl.blend_func(Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA);
        let find = |name| gl.get_uniform_location(&program, name);
        gl.uniform3fv_with_f32_array(find("palette").as_ref(), &palette);
        gl.uniform1i(find("sheet").as_ref(), 0);
        gl.uniform1i(find("marks").as_ref(), 1);
        let no_marks = gl.create_texture();
        gl.active_texture(Gl::TEXTURE1);
        gl.bind_texture(Gl::TEXTURE_2D, no_marks.as_ref());
        gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            Gl::TEXTURE_2D,
            0,
            Gl::RGBA as i32,
            1,
            1,
            0,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            Some(&[0; 4]),
        )?;
        smooth(gl);
        Ok(Self {
            ambient: gl.get_uniform_location(&program, "ambient"),
            lamps: gl.get_uniform_location(&program, "lamps"),
            late: gl.get_uniform_location(&program, "late"),
            pan: gl.get_uniform_location(&program, "pan"),
            textures: HashMap::new(),
            no_marks,
            screen: gl.get_uniform_location(&program, "screen"),
            zoom: gl.get_uniform_location(&program, "zoom"),
            program,
        })
    }
}

/// Corners one after another that need no more than one sheet.
fn runs(mesh: &Mesh) -> Vec<(Option<i32>, Range<usize>)> {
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
    runs.map(|(sheet, corners)| (sheet.map(|it| it as i32), corners))
        .collect()
}

impl Card {
    fn upload(&mut self, gl: &Gl, loaded: &Loaded) -> Result<(), JsValue> {
        let image = Some(texture(
            gl,
            &loaded.image,
            [Gl::RGBA, Gl::RGBA, Gl::UNSIGNED_BYTE],
        )?);
        let marks = match &loaded.marks {
            // They need only a few colors.
            Some(marks) => {
                let kind = [Gl::RGB565, Gl::RGB, Gl::UNSIGNED_SHORT_5_6_5];
                Some(texture(gl, marks, kind)?)
            }
            None => self.no_marks.clone(),
        };
        let number = sheet_number(loaded.sheet) as i32;
        self.textures.insert(number, [image, marks]);
        Ok(())
    }
}

fn texture(
    gl: &Gl,
    image: &HtmlImageElement,
    [inside, format, kind]: [u32; 3],
) -> Result<WebGlTexture, JsValue> {
    let texture = gl.create_texture().ok_or("no texture")?;
    gl.active_texture(Gl::TEXTURE0);
    gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
    gl.pixel_storei(Gl::UNPACK_PREMULTIPLY_ALPHA_WEBGL, 1);
    gl.tex_image_2d_with_u32_and_u32_and_html_image_element(
        Gl::TEXTURE_2D,
        0,
        inside as i32,
        format,
        kind,
        image,
    )?;
    smooth(gl);
    Ok(texture)
}

/// Lets the texture that was made last look fine at any size.
fn smooth(gl: &Gl) {
    gl.generate_mipmap(Gl::TEXTURE_2D);
    for (setting, value) in [
        (Gl::TEXTURE_MIN_FILTER, Gl::LINEAR_MIPMAP_LINEAR),
        (Gl::TEXTURE_MAG_FILTER, Gl::LINEAR),
        (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
        (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
    ] {
        gl.tex_parameteri(Gl::TEXTURE_2D, setting, value as i32);
    }
}

fn bytes(mesh: &Mesh) -> &[u8] {
    let corners = mesh.0.as_slice();
    // SAFETY: a `Vertex` has no padding and no pointers, and the bytes live as long.
    unsafe { std::slice::from_raw_parts(corners.as_ptr().cast(), size_of_val(corners)) }
}
