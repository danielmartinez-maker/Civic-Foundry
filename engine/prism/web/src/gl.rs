//! Draws triangles with the graphics card.

use std::cell::Cell;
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

/// WebGL 2 guarantees at least 16 fragment texture units. Each atlas uses a
/// picture and a dye sheet. Keep each original texture and its mipmaps.
const ATLAS_SLOTS: usize = 8;
const SHEET_COUNT: usize = Sheet::ALL.len();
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
#ifdef MULTI_ATLAS
uniform int slots[SHEET_COUNT];
#endif
out vec2 point;
flat out float has_sheet;
#ifdef MULTI_ATLAS
flat out highp int atlas_slot;
#endif
out vec4 tint;
flat out mat3 paints;
flat out vec3 is_dyed;
flat out float night;
void main() {
    vec2 place = (at * zoom + pan) / screen;
    gl_Position = vec4(place.x * 2.0 - 1.0, 1.0 - place.y * 2.0, 0.0, 1.0);
    point = on_sheet;
    has_sheet = number < 0.0 ? 0.0 : 1.0;
#ifdef MULTI_ATLAS
    atlas_slot = number < 0.0 ? -1 : slots[int(number)];
#endif
    tint = vec4(color.rgb * color.a, color.a);
    paints = mat3(palette[int(dyes.x)], palette[int(dyes.y)], palette[int(dyes.z)]);
    is_dyed = step(0.5, dyes.xyz);
    night = dyes.w;
}";

/// Colors are multiplied by their opacity already. Gradients are taken before
/// selecting an atlas; plain shapes need no texture sample. Dyed parts keep
/// how light they are and nothing else of their color.
///
/// White on a sheet of marks says that a lamp or a window shines after dark, and how light it
/// is says how late: lamps are white, windows are darker. What is left of the mark without
/// the white is a dye. By day, only dyes count.
const FRAGMENT: &str = r"#version 300 es
precision mediump float;
in highp vec2 point;
flat in float has_sheet;
#ifdef MULTI_ATLAS
flat in highp int atlas_slot;
#endif
in vec4 tint;
flat in mat3 paints;
flat in vec3 is_dyed;
flat in float night;
uniform vec3 ambient;
uniform float lamps;
uniform float late;
#ifdef MULTI_ATLAS
uniform sampler2D sheets[ATLAS_SLOTS];
uniform sampler2D masks[ATLAS_SLOTS];
#else
uniform sampler2D sheet;
uniform sampler2D marks;
#endif
out vec4 result;
#ifdef MULTI_ATLAS
void readAtlas(sampler2D sheet, sampler2D marks, highp vec2 dx, highp vec2 dy,
               out vec4 found, out vec3 mark) {
    highp vec2 size = vec2(textureSize(sheet, 0));
    highp vec2 place = point / size;
    found = textureGrad(sheet, place, dx / size, dy / size);
    mark = textureGrad(marks, place, dx / size, dy / size).rgb;
}
#endif
void main() {
#ifdef MULTI_ATLAS
    // Take derivatives before any per-primitive branch. The sampler in each
    // branch is a constant index (required by GLSL ES 3.00).
    highp vec2 dx = dFdx(point);
    highp vec2 dy = dFdy(point);
#endif
    if (night > 1.5) {
        float near = max(0.0, 1.0 - dot(point, point));
        vec3 light = tint.rgb * near * near * lamps;
        // It adds to what is there, but less where it is light already, as in a queue of cars.
        result = vec4(light, max(light.r, max(light.g, light.b)) * 1.25);
        return;
    }
#ifdef MULTI_ATLAS
    vec4 found = vec4(1.0);
    vec3 mark = vec3(0.0);
    switch (atlas_slot) {
READ_ATLASES
        default: break;
    }
#else
    highp vec2 place = point / vec2(textureSize(sheet, 0));
    vec4 found = texture(sheet, place);
    vec3 mark = texture(marks, place).rgb;
#endif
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
struct Program {
    program: WebGlProgram,
    pan: Option<WebGlUniformLocation>,
    screen: Option<WebGlUniformLocation>,
    zoom: Option<WebGlUniformLocation>,
    ambient: Option<WebGlUniformLocation>,
    lamps: Option<WebGlUniformLocation>,
    late: Option<WebGlUniformLocation>,
    slots: Option<WebGlUniformLocation>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Pending,
    Legacy,
    Batched,
}

type DrawRun = (Option<i32>, Range<usize>);

struct Card {
    /// Exact contents of this context's array buffer. A restored card starts empty.
    vertices: VertexUploads,
    runs: Vec<DrawRun>,
    batches: Vec<Batch>,
    legacy: Program,
    batched: Option<Program>,
    mode: Cell<Mode>,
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
        let card = Card::new(&gl, canvas.get_attribute("data-atlas-mode").as_deref())?;
        Ok(Self {
            canvas,
            gl,
            card,
            sheets: Vec::new(),
        })
    }

    /// After the browser gave the context back.
    pub fn restore(&mut self) -> Result<(), JsValue> {
        self.card = Card::new(
            &self.gl,
            self.canvas.get_attribute("data-atlas-mode").as_deref(),
        )?;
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
        &mut self,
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
        let data = bytes(mesh);
        let budget = MAX_RENDER_CACHE.saturating_sub(self.card.range_capacity());
        let change = self.card.vertices.next_in_budget(data, budget);
        let prefix = change.unchanged_vertices(mesh);
        match change {
            Upload::Replace => {
                gl.buffer_data_with_u8_array(Gl::ARRAY_BUFFER, data, Gl::DYNAMIC_DRAW)
            }
            Upload::Update(range) => {
                gl.buffer_sub_data_with_i32_and_u8_array(
                    Gl::ARRAY_BUFFER,
                    range.start as i32,
                    &data[range],
                );
            }
            Upload::Keep => {}
        }
        if self.card.mode.get() == Mode::Batched {
            if self.card.runs.capacity() != 0 {
                // The calibration can switch modes once; the old list is no
                // longer needed after it committed to batching.
                self.card.runs = Vec::new();
            }
            update_batches(&mut self.card.batches, mesh, prefix);
        } else {
            update_runs(&mut self.card.runs, mesh, prefix);
        }
        self.card
            .draw(gl, mesh, camera, daylight, size, (width, height));
        self.card.bound_cache();
    }
}

impl Program {
    fn prepare(&self, gl: &Gl, camera: &Camera, daylight: Daylight, size: (f64, f64)) {
        let [red, green, blue] = BACKGROUND;
        gl.clear_color(red, green, blue, 1.0);
        gl.clear(Gl::COLOR_BUFFER_BIT);
        gl.use_program(Some(&self.program));
        gl.uniform2f(self.screen.as_ref(), size.0 as f32, size.1 as f32);
        let pan = camera.pan();
        gl.uniform2f(self.pan.as_ref(), pan.x as f32, pan.y as f32);
        gl.uniform1f(self.zoom.as_ref(), camera.zoom() as f32);
        let Daylight {
            ambient: [red, green, blue],
            lamps,
            late,
        } = daylight;
        gl.uniform3f(self.ambient.as_ref(), red, green, blue);
        gl.uniform1f(self.lamps.as_ref(), lamps);
        gl.uniform1f(self.late.as_ref(), late);
    }

    fn new(gl: &Gl, multi: bool) -> Result<Self, JsValue> {
        let program = gl.create_program().ok_or("no program")?;
        let palette: Vec<_> = palette().iter().flat_map(|it| it.factor()).collect();
        let define = |source: String| {
            if multi {
                source.replacen("#version 300 es", "#version 300 es\n#define MULTI_ATLAS", 1)
            } else {
                source
            }
        };
        let vertex = define(
            VERTEX
                .replace("COLORS", &(palette.len() / 3).to_string())
                .replace("SHEET_COUNT", &SHEET_COUNT.to_string()),
        );
        let cases: String = (0..ATLAS_SLOTS)
            .map(|slot| format!("        case {slot}: readAtlas(sheets[{slot}], masks[{slot}], dx, dy, found, mark); break;\n"))
            .collect();
        let fragment = define(
            FRAGMENT
                .replace("ATLAS_SLOTS", &ATLAS_SLOTS.to_string())
                .replace("READ_ATLASES", &cases),
        );
        for (kind, source) in [
            (Gl::VERTEX_SHADER, &*vertex),
            (Gl::FRAGMENT_SHADER, &*fragment),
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
        let find = |name| gl.get_uniform_location(&program, name);
        gl.uniform3fv_with_f32_array(find("palette").as_ref(), &palette);
        if multi {
            let pictures: [i32; ATLAS_SLOTS] = std::array::from_fn(|slot| (2 * slot) as i32);
            let masks = pictures.map(|it| it + 1);
            gl.uniform1iv_with_i32_array(find("sheets[0]").as_ref(), &pictures);
            gl.uniform1iv_with_i32_array(find("masks[0]").as_ref(), &masks);
        } else {
            gl.uniform1i(find("sheet").as_ref(), 0);
            gl.uniform1i(find("marks").as_ref(), 1);
        }
        Ok(Self {
            ambient: gl.get_uniform_location(&program, "ambient"),
            lamps: gl.get_uniform_location(&program, "lamps"),
            late: gl.get_uniform_location(&program, "late"),
            slots: find("slots[0]"),
            pan: gl.get_uniform_location(&program, "pan"),
            screen: gl.get_uniform_location(&program, "screen"),
            zoom: gl.get_uniform_location(&program, "zoom"),
            program,
        })
    }
}

impl Card {
    fn range_capacity(&self) -> usize {
        self.runs.capacity() * size_of::<DrawRun>()
            + self.batches.capacity() * (size_of::<Batch>() + ATLAS_SLOTS * size_of::<i32>())
    }

    fn bound_cache(&mut self) {
        // A large draw may require a temporary list, just like the full
        // legacy path. Do not keep any of it past the current frame if the
        // combined vertex and range backing allocations exceed the budget.
        if self.range_capacity() + self.vertices.mirror.capacity() > MAX_RENDER_CACHE {
            self.vertices = VertexUploads::default();
            self.runs = Vec::new();
            self.batches = Vec::new();
        }
    }

    fn new(gl: &Gl, requested: Option<&str>) -> Result<Self, JsValue> {
        // Emulated graphics cards were measurably slower with the wider shader.
        // Don't compile or calibrate that shader on a known software renderer.
        let requested = requested.or_else(|| software_card(gl).then_some("legacy"));
        let legacy = Program::new(gl, false)?;
        // If a particular graphics driver rejects the larger shader, the original
        // program remains available. Both programs use the same vertex buffer and textures.
        let batched = (requested != Some("legacy"))
            .then(|| {
                Program::new(gl, true)
                    .inspect_err(web_sys::console::warn_1)
                    .ok()
            })
            .flatten();
        // The canvas attribute is an explicit diagnostic override for reproducible
        // tests and profiling. The shipped page leaves it unset (automatic).
        let mode = match (batched.is_some(), requested) {
            (false, _) => Mode::Legacy,
            (true, Some("batched")) => Mode::Batched,
            _ => Mode::Pending,
        };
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
        // Unused sampler units still need complete textures. Bind the shared
        // one-pixel texture to them, including after context restoration.
        for unit in 0..(ATLAS_SLOTS * 2) as u32 {
            gl.active_texture(Gl::TEXTURE0 + unit);
            gl.bind_texture(Gl::TEXTURE_2D, no_marks.as_ref());
        }
        Ok(Self {
            vertices: VertexUploads::default(),
            runs: Vec::new(),
            batches: Vec::new(),
            legacy,
            batched,
            mode: Cell::new(mode),
            textures: HashMap::new(),
            no_marks,
        })
    }

    fn bind(&self, gl: &Gl, slot: usize, sheet: i32) {
        let textures = self
            .textures
            .get(&sheet)
            .map_or([&self.no_marks; 2], |it| [&it[0], &it[1]]);
        for (offset, texture) in textures.into_iter().enumerate() {
            gl.active_texture(Gl::TEXTURE0 + (slot * 2 + offset) as u32);
            gl.bind_texture(Gl::TEXTURE_2D, texture.as_ref());
        }
    }

    fn draw_legacy(
        &self,
        gl: &Gl,
        camera: &Camera,
        light: Daylight,
        size: (f64, f64),
        runs: &[DrawRun],
    ) {
        self.legacy.prepare(gl, camera, light, size);
        for (sheet, corners) in runs {
            if let Some(sheet) = sheet {
                self.bind(gl, 0, *sheet);
            }
            gl.draw_arrays(Gl::TRIANGLES, corners.start as i32, corners.len() as i32);
        }
    }

    fn draw_batched(
        &self,
        gl: &Gl,
        program: &Program,
        camera: &Camera,
        light: Daylight,
        size: (f64, f64),
        batch: &[Batch],
    ) {
        program.prepare(gl, camera, light, size);
        for batch in batch {
            gl.uniform1iv_with_i32_array(program.slots.as_ref(), &batch.slots);
            for (slot, &sheet) in batch.sheets.iter().enumerate() {
                self.bind(gl, slot, sheet);
            }
            let corners = &batch.corners;
            gl.draw_arrays(Gl::TRIANGLES, corners.start as i32, corners.len() as i32);
        }
    }

    // The CPU submission savings depend on the GPU: a larger fragment shader can
    // cost more time than drawing separate atlases. Compare the same frame once.
    // The blocking GPU measurements are bounded to a modest, atlas-heavy scene,
    // never repeated after a decision, and never part of ordinary rendering.
    fn draw(
        &self,
        gl: &Gl,
        mesh: &Mesh,
        camera: &Camera,
        light: Daylight,
        size: (f64, f64),
        physical: (u32, u32),
    ) {
        let Some(program) = self
            .batched
            .as_ref()
            .filter(|_| self.mode.get() != Mode::Legacy)
        else {
            self.draw_legacy(gl, camera, light, size, &self.runs);
            return;
        };
        if self.mode.get() == Mode::Batched {
            self.draw_batched(gl, program, camera, light, size, &self.batches);
            return;
        }
        let old = &self.runs;
        if !calibration_scene(old.len(), mesh.0.len(), physical.0, physical.1) {
            self.draw_legacy(gl, camera, light, size, old);
            return;
        }
        let Some(clock) = web_sys::window().and_then(|it| it.performance()) else {
            self.mode.set(Mode::Legacy);
            self.draw_legacy(gl, camera, light, size, old);
            return;
        };
        let grouped = batches(mesh);
        if grouped.len().saturating_mul(4) > old.len() {
            self.draw_legacy(gl, camera, light, size, old);
            return;
        }
        // A busy or lost GPU should not leave a queue of calibration frames.
        gl.finish();
        let old_draw = || self.draw_legacy(gl, camera, light, size, old);
        let new_draw = || self.draw_batched(gl, program, camera, light, size, &grouped);
        let time = |draw: &dyn Fn()| {
            let start = clock.now();
            draw();
            gl.finish();
            clock.now() - start
        };
        let previous = time(&old_draw);
        if previous > 80.0 || gl.is_context_lost() {
            self.mode.set(Mode::Legacy);
            return;
        }
        let next = time(&new_draw);
        let first = best_mode(previous, next);
        let mut mode = Mode::Legacy;
        if first == Mode::Batched && !gl.is_context_lost() {
            // Reverse the second pair to reject changes due merely to warm-up
            // or order. Choose batching only if both pairs agree.
            let second_batch = time(&new_draw);
            let second_old = time(&old_draw);
            mode = best_mode(second_old, second_batch);
            if mode == Mode::Batched {
                new_draw();
            }
        } else {
            old_draw();
        }
        web_sys::console::info_1(
            &format!("Atlas renderer: {mode:?} (first pair: {previous:.2} ms legacy, {next:.2} ms batched)").into(),
        );
        self.mode.set(mode);
    }
}

fn software_card(gl: &Gl) -> bool {
    const UNMASKED_RENDERER_WEBGL: u32 = 0x9246;
    let unmasked = gl
        .get_extension("WEBGL_debug_renderer_info")
        .ok()
        .flatten()
        .and_then(|_| gl.get_parameter(UNMASKED_RENDERER_WEBGL).ok())
        .and_then(|it| it.as_string());
    let name = unmasked.or_else(|| {
        gl.get_parameter(Gl::RENDERER)
            .ok()
            .and_then(|it| it.as_string())
    });
    name.is_some_and(|it| software_name(&it))
}

fn software_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    [
        "swiftshader",
        "llvmpipe",
        "softpipe",
        "software rasterizer",
        "basic render driver",
    ]
    .iter()
    .any(|it| name.contains(it))
}

fn calibration_scene(runs: usize, vertices: usize, width: u32, height: u32) -> bool {
    runs >= 300 && vertices <= 200_000 && u64::from(width) * u64::from(height) <= 4_000_000
}

fn best_mode(single: f64, batch: f64) -> Mode {
    if single.is_finite()
        && batch.is_finite()
        && batch > 0.0
        && batch <= single * 0.85
        && single - batch >= 0.2
    {
        Mode::Batched
    } else {
        Mode::Legacy
    }
}

/// Original one-atlas draw path. A run crossing the edited boundary can
/// owe its sheet to a changed triangle, so rebuild from that run's start.
fn update_runs(result: &mut Vec<DrawRun>, mesh: &Mesh, prefix: usize) {
    result.truncate(result.partition_point(|(_, range)| range.end <= prefix));
    let resume = result.last().map_or(0, |(_, range)| range.end);
    for (i, triangle) in mesh.0[resume..].as_chunks::<3>().0.iter().enumerate() {
        let start = resume + i * 3;
        let sheet = (triangle[0].sheet != NO_SHEET).then_some(triangle[0].sheet as i32);
        match result.last_mut() {
            Some((own, corners)) if sheet.is_none() || own.is_none() || *own == sheet => {
                *own = own.or(sheet);
                corners.end = start + 3;
            }
            _ => result.push((sheet, start..start + 3)),
        }
    }
}

/// A consecutive run of triangles whose atlases fit in the texture units.
#[derive(Debug, PartialEq, Eq)]
struct Batch {
    corners: Range<usize>,
    sheets: Vec<i32>,
    slots: [i32; SHEET_COUNT],
}

impl Batch {
    fn new(start: usize) -> Self {
        Self {
            corners: start..start,
            sheets: Vec::with_capacity(ATLAS_SLOTS),
            slots: [-1; SHEET_COUNT],
        }
    }

    fn add(&mut self, sheet: usize) {
        self.slots[sheet] = self.sheets.len() as i32;
        self.sheets.push(sheet as i32);
    }
}

fn batches(mesh: &Mesh) -> Vec<Batch> {
    let mut result = Vec::new();
    update_batches(&mut result, mesh, 0);
    result
}

fn update_batches(result: &mut Vec<Batch>, mesh: &Mesh, prefix: usize) {
    result.truncate(result.partition_point(|batch| batch.corners.end <= prefix));
    let resume = result.last().map_or(0, |batch| batch.corners.end);
    if resume == mesh.0.len() {
        return;
    }
    // Continue the last complete batch. The new suffix may still fit in it.
    let mut batch = result.pop().unwrap_or_else(|| Batch::new(0));
    // Every triangle has a single atlas ID; plain colors and glows have none.
    for (triangle, corners) in mesh.0[resume..].as_chunks::<3>().0.iter().enumerate() {
        let first = resume + triangle * 3;
        let sheet = corners[0].sheet;
        if sheet != NO_SHEET {
            let sheet = sheet as usize;
            if batch.slots[sheet] == -1 {
                if batch.sheets.len() == ATLAS_SLOTS {
                    result.push(batch);
                    batch = Batch::new(first);
                }
                batch.add(sheet);
            }
        }
        batch.corners.end = first + 3;
    }
    if !batch.corners.is_empty() {
        result.push(batch);
    }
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

/// One contiguous update avoids a WebGL call for each moving object.
#[derive(Debug, PartialEq, Eq)]
enum Upload {
    Replace,
    Update(Range<usize>),
    Keep,
}

impl Upload {
    fn unchanged_vertices(&self, mesh: &Mesh) -> usize {
        match self {
            Self::Keep => mesh.0.len(),
            Self::Replace => 0,
            Self::Update(range) => range.start / size_of::<Vertex>(),
        }
    }
}

const UPLOAD_BLOCK: usize = 4096;
const MAX_RENDER_CACHE: usize = 64 * 1024 * 1024;
const DENSE_MIN_BYTES: usize = 8 * UPLOAD_BLOCK;
const DENSE_BYPASS: u8 = 7;

/// Only an advisory signal for re-enabling the mirror. Even a false match
/// results in a full upload; draw data is never retained based on sampling.
#[derive(Clone, Copy, PartialEq, Eq)]
struct UploadProbe {
    length: usize,
    samples: [u64; 4],
}

impl UploadProbe {
    fn new(frame: &[u8]) -> Self {
        let last = frame.len() - size_of::<u64>();
        Self {
            length: frame.len(),
            samples: std::array::from_fn(|i| {
                let at = i * last / 3;
                u64::from_ne_bytes(*frame[at..].first_chunk().expect("sample fits"))
            }),
        }
    }
}

#[derive(Default)]
struct VertexUploads {
    /// Exact contents of the GPU buffer when nonempty, including the unused tail.
    mirror: Vec<u8>,
    /// After a dense edit, use the original full-upload path briefly without
    /// comparing or copying bytes. Re-seed once to recover on a stable frame.
    bypass: u8,
    observed: Option<UploadProbe>,
}

impl VertexUploads {
    #[cfg(test)]
    fn next(&mut self, frame: &[u8]) -> Upload {
        self.next_in_budget(frame, MAX_RENDER_CACHE)
    }

    fn next_in_budget(&mut self, frame: &[u8], budget: usize) -> Upload {
        if frame.len() > budget {
            *self = Self::default();
            return Upload::Replace;
        }
        if self.mirror.capacity() > budget {
            *self = Self::default();
        }
        if self.bypass != 0 {
            self.bypass -= 1;
            if frame.len() >= DENSE_MIN_BYTES {
                let observed = UploadProbe::new(frame);
                if self.observed.replace(observed) != Some(observed) {
                    return Upload::Replace;
                }
            }
            self.bypass = 0;
            self.observed = None;
        }
        if frame.len() > self.mirror.len() {
            self.mirror = frame.to_vec();
            return Upload::Replace;
        }
        // Compare blocks so a change near either end is cheap to find. Exact
        // bytes also cover tint, UV and floating-point position changes.
        let mut blocks = self.mirror[..frame.len()]
            .chunks(UPLOAD_BLOCK)
            .zip(frame.chunks(UPLOAD_BLOCK));
        let Some(first) = blocks.position(|(old, new)| different(old, new)) else {
            return Upload::Keep;
        };
        let last = blocks
            .rposition(|(old, new)| different(old, new))
            .map_or(first, |i| first + 1 + i);
        let changed = first * UPLOAD_BLOCK..((last + 1) * UPLOAD_BLOCK).min(frame.len());
        if frame.len() >= DENSE_MIN_BYTES && changed.len() >= frame.len() - frame.len() / 4 {
            // A nearly full bufferSubData plus a CPU shadow copy is usually
            // worse than replacing the buffer. Retire the stale mirror before
            // any draw so no prefix or range can survive this full upload.
            self.mirror = Vec::new();
            self.bypass = DENSE_BYPASS;
            self.observed = Some(UploadProbe::new(frame));
            return Upload::Replace;
        }
        self.mirror[changed.clone()].copy_from_slice(&frame[changed.clone()]);
        if changed.len() == self.mirror.len() {
            Upload::Replace
        } else {
            Upload::Update(changed)
        }
    }
}

/// The WebAssembly byte comparison can take longer than a full upload.
/// Compare four unaligned words at a time, then the short tail.
fn different(old: &[u8], new: &[u8]) -> bool {
    debug_assert_eq!(old.len(), new.len());
    let (a, last_a) = old.as_chunks::<32>();
    let (b, last_b) = new.as_chunks::<32>();
    a.iter().zip(b).any(|(x, y)| {
        let x = x.as_chunks::<8>().0;
        let y = y.as_chunks::<8>().0;
        (0..4).fold(0, |bits, i| {
            bits | (u64::from_ne_bytes(x[i]) ^ u64::from_ne_bytes(y[i]))
        }) != 0
    }) || last_a != last_b
}

fn bytes(mesh: &Mesh) -> &[u8] {
    let corners = mesh.0.as_slice();
    // SAFETY: a `Vertex` has no padding and no pointers, and the bytes live as long.
    unsafe { std::slice::from_raw_parts(corners.as_ptr().cast(), size_of_val(corners)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redraws_only_transfer_changed_vertices_and_survive_buffer_reuse() {
        let mut previous = VertexUploads::default();
        let mut gpu = Vec::new();
        let mut submit = |frame: &[u8]| {
            let sent = match previous.next(frame) {
                Upload::Replace => {
                    gpu = frame.to_vec();
                    frame.len()
                }
                Upload::Update(range) => {
                    gpu[range.clone()].copy_from_slice(&frame[range.clone()]);
                    range.len()
                }
                Upload::Keep => 0,
            };
            assert_eq!(&gpu[..frame.len()], frame);
            sent
        };
        let mut frame = vec![3; 84 * 2_000];
        assert_eq!(submit(&frame), frame.len());
        assert_eq!(submit(&frame), 0);
        frame[84 * 1_000 + 7] = 4;
        assert!(submit(&frame) < frame.len() / 10);
        assert_eq!(submit(&frame[..84]), 0);
        assert_eq!(submit(&[]), 0);
        frame[0] = 11;
        submit(&frame[..84]);
        frame[84 * 1_999 + 83] = 12;
        submit(&frame);
        frame.extend([7; 84]);
        submit(&frame);
        assert_eq!(submit(&frame), 0);
    }

    #[test]
    fn dense_changes_use_a_full_upload_without_retaining_the_changed_bytes() {
        let old = vec![0; 4096 * 8];
        let mut previous = VertexUploads::default();
        assert_eq!(previous.next(&old), Upload::Replace);
        let mut frame = old;
        frame[4096..4096 * 7].fill(42);
        assert_eq!(previous.next(&frame), Upload::Replace);
        assert!(previous.mirror.is_empty());
        assert_eq!(previous.mirror.capacity(), 0);
        for _ in 0..DENSE_BYPASS {
            frame[0] ^= 1;
            assert_eq!(previous.next(&frame), Upload::Replace);
            assert!(previous.mirror.is_empty());
        }
        assert_eq!(previous.next(&frame), Upload::Replace);
        assert_eq!(previous.next(&frame), Upload::Keep);
    }

    #[test]
    fn a_dense_jump_recovers_on_the_next_stable_frame() {
        let mut previous = VertexUploads::default();
        let old = vec![0; 4096 * 8];
        let frame = vec![42; old.len()];
        assert_eq!(previous.next(&old), Upload::Replace);
        assert_eq!(previous.next(&frame), Upload::Replace);
        assert!(previous.mirror.is_empty());
        assert_eq!(previous.next(&frame), Upload::Replace);
        assert_eq!(previous.next(&frame), Upload::Keep);
    }

    #[test]
    fn very_large_frames_do_not_leave_a_cpu_upload_mirror() {
        let mut previous = VertexUploads::default();
        assert_eq!(previous.next(&[42; 4096]), Upload::Replace);
        let frame = vec![0; 64 * 1024 * 1024 + 1];
        assert_eq!(previous.next(&frame), Upload::Replace);
        assert!(previous.mirror.is_empty());
        assert_eq!(previous.mirror.capacity(), 0);
    }

    #[test]
    fn occupied_range_budget_retires_the_mirror_before_reuse() {
        let mut previous = VertexUploads::default();
        let frame = vec![42; 4096];
        assert_eq!(previous.next(&frame), Upload::Replace);
        assert_eq!(previous.next_in_budget(&frame, 4095), Upload::Replace);
        assert_eq!(previous.mirror.capacity(), 0);
        assert_eq!(previous.next_in_budget(&frame, 4096), Upload::Replace);
        assert_eq!(previous.next_in_budget(&frame, 4096), Upload::Keep);
    }

    #[test]
    fn a_restored_context_needs_all_the_vertices_again() {
        let mut previous = VertexUploads::default();
        let frame = [1; 84];
        assert_eq!(previous.next(&frame), Upload::Replace);
        assert_eq!(previous.next(&frame), Upload::Keep);
        previous = VertexUploads::default();
        assert_eq!(previous.next(&frame), Upload::Replace);
    }

    fn mesh(sheets: impl IntoIterator<Item = i32>) -> Mesh {
        Mesh(
            sheets
                .into_iter()
                .flat_map(|sheet| {
                    [Vertex {
                        at: [0.0; 2],
                        on_sheet: [0.0; 2],
                        sheet: sheet as f32,
                        color: [255; 4],
                        dyes: [0; 4],
                    }; 3]
                })
                .collect(),
        )
    }

    fn runs(mesh: &Mesh) -> Vec<DrawRun> {
        let mut result = Vec::new();
        update_runs(&mut result, mesh, 0);
        result
    }

    #[test]
    fn reused_draw_ranges_match_a_fresh_pass_after_edits_and_resizing() {
        let mut previous = VertexUploads::default();
        let mut single = Vec::new();
        let mut grouped = Vec::new();
        let mut data = mesh((0..1300).map(|i| i % 12 - 1));
        for (index, sheet, len) in [
            (0, -1, 1300),
            (900, 1, 1300),
            (123, -1, 1299),
            (400, 3, 451),
            (401, 7, 451),
            (401, 7, 451),
            (500, 2, 520),
            (1100, -1, 1300),
            (0, -1, 0),
            (0, 3, 1300),
        ] {
            for vertex in &mut data.0[index * 3..][..3] {
                vertex.sheet = sheet as f32;
            }
            let frame = Mesh(data.0[..len * 3].to_vec());
            let prefix = previous.next(bytes(&frame)).unchanged_vertices(&frame);
            update_runs(&mut single, &frame, prefix);
            update_batches(&mut grouped, &frame, prefix);
            assert_eq!(single, runs(&frame));
            assert_eq!(grouped, batches(&frame));
        }
    }

    #[test]
    fn a_change_in_any_byte_of_a_block_is_visible() {
        let mut frame = vec![0; 4096 + 84];
        let mut previous = VertexUploads::default();
        assert_eq!(previous.next(&frame), Upload::Replace);
        for i in 0..frame.len() {
            frame[i] = 1;
            assert_ne!(previous.next(&frame), Upload::Keep);
            assert_eq!(previous.mirror, frame);
        }
    }

    fn check(original: &Mesh, expected_batches: usize) {
        let result = batches(original);
        assert_eq!(result.len(), expected_batches);
        let mut next = 0;
        for batch in result {
            assert_eq!(batch.corners.start, next);
            assert!(batch.sheets.len() <= ATLAS_SLOTS);
            assert!(batch.corners.len().is_multiple_of(3));
            for corner in &original.0[batch.corners.clone()] {
                if corner.sheet == NO_SHEET {
                    continue;
                }
                let sheet = corner.sheet as usize;
                let slot = batch.slots[sheet] as usize;
                assert_eq!(batch.sheets[slot], sheet as i32);
            }
            next = batch.corners.end;
        }
        assert_eq!(next, original.0.len());
    }

    #[test]
    fn software_renderer_detection_is_conservative() {
        assert!(software_name(
            "ANGLE (Google, SwiftShader Device (Subzero))"
        ));
        assert!(software_name("llvmpipe (LLVM)"));
        assert!(software_name("Microsoft Basic Render Driver"));
        assert!(!software_name("ANGLE (NVIDIA GeForce RTX 4050 Laptop GPU)"));
        assert!(!software_name("ANGLE (Intel Iris Xe Graphics)"));
        assert!(!software_name("WebKit WebGL"));
    }

    #[test]
    fn calibration_is_bounded_and_rejects_slow_or_uncertain_results() {
        assert!(calibration_scene(300, 200_000, 2000, 2000));
        assert!(!calibration_scene(299, 200_000, 2000, 2000));
        assert!(!calibration_scene(300, 200_001, 2000, 2000));
        assert!(!calibration_scene(300, 200_000, 2000, 2001));
        assert_eq!(best_mode(4.0, 2.0), Mode::Batched);
        assert_eq!(best_mode(4.0, 3.8), Mode::Legacy);
        assert_eq!(best_mode(4.0, 8.0), Mode::Legacy);
        assert_eq!(best_mode(f64::NAN, 0.1), Mode::Legacy);
        assert_eq!(best_mode(0.1, 0.01), Mode::Legacy);
        assert_eq!(best_mode(4.0, 0.0), Mode::Legacy);
    }

    #[test]
    fn legacy_still_groups_plain_triangles_with_the_adjacent_atlas() {
        let data = mesh([-1, 2, -1, 2, 1, -1, 2]);
        assert_eq!(
            runs(&data),
            vec![(Some(2), 0..12), (Some(1), 12..18), (Some(2), 18..21)]
        );
    }

    #[test]
    fn plain_and_empty_meshes_do_not_need_atlases() {
        check(&mesh([]), 0);
        let plain = mesh([-1; 100]);
        check(&plain, 1);
        assert!(batches(&plain)[0].sheets.is_empty());
    }

    #[test]
    fn overlapping_atlases_and_plain_triangles_share_one_ordered_submission() {
        let order = (0..1024).flat_map(|i| [i % 8, -1, (i + 3) % 8]);
        check(&mesh(order), 1);
    }

    #[test]
    fn ninth_atlas_splits_only_on_a_triangle_boundary() {
        let order = (0..8).chain([-1, 0, 7, -1, 8, 0, 8, -1]);
        let original = mesh(order);
        check(&original, 2);
        let result = batches(&original);
        assert_eq!(result[0].corners, 0..36);
        assert_eq!(result[1].corners.start, 36);
        assert_eq!(result[1].sheets, vec![8, 0]);
        assert_eq!(result[1].slots[7], -1);
    }

    #[test]
    fn no_sheet_can_be_reordered_or_dropped_across_many_batches() {
        let order = (0..1024).flat_map(|i| [i % SHEET_COUNT as i32, -1]);
        check(&mesh(order), 128);
    }
}
