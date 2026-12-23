//! Throwaway speed test of a 3D city.
mod place;
use bytemuck::{Pod, Zeroable, bytes_of, cast_slice};
use glam::{Mat4, Vec3, Vec4, vec2, vec3};
use place::{FINE, Place};
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::prelude::*;
use wgpu::util::DeviceExt;

#[repr(C)] #[derive(Clone, Copy, Pod, Zeroable)]
struct Globals { view_proj: Mat4, shadow: [Mat4; 3], eye: Vec4, sun: Vec4, sun_color: Vec4, sky: Vec4, horizon: Vec4, forward: Vec4, right: Vec4, up: Vec4, map: Vec4 }
#[repr(C)] #[derive(Clone, Copy, Pod, Zeroable)]
struct Look { place: Vec4, look: Vec4 }
struct Model { radius: f32, top: f32, lods: [(u32, u32); 4], is_tree: bool, is_car: bool }
struct Tile { low: Vec3, high: Vec3, range: std::ops::Range<usize> }
struct Chunk { low: Vec3, high: Vec3, base: i32, water: Option<(u32, u32)> }
const CHUNK: usize = 32;
struct Timer { set: wgpu::QuerySet, resolved: wgpu::Buffer, read: wgpu::Buffer, state: Rc<RefCell<(bool, f32)>>, period: f32 }

#[wasm_bindgen]
pub struct Proof {
    device: wgpu::Device, queue: wgpu::Queue, surface: wgpu::Surface<'static>, config: wgpu::SurfaceConfiguration,
    color: wgpu::TextureView, depth: wgpu::TextureView, shadows: [wgpu::TextureView; 3],
    globals: wgpu::Buffer, cascades: wgpu::Buffer, main: wgpu::BindGroup, casc: [wgpu::BindGroup; 3],
    pipes: [wgpu::RenderPipeline; 6],
    vb: wgpu::Buffer, ib: wgpu::Buffer, looks: wgpu::Buffer, room: usize,
    land_vb: wgpu::Buffer, land_ib: wgpu::Buffer, land_lods: [(u32, u32); 4], water_vb: wgpu::Buffer, water_ib: wgpu::Buffer,
    chunks: Vec<Chunk>, models: Vec<Model>, tiles: Vec<Tile>, place: Place,
    buckets: Vec<Vec<Look>>, all: Vec<Look>, timer: Option<Timer>, triangles: f64, draws: u32, memory: f64,
}
fn planes(m: &Mat4) -> [Vec4; 6] { let r = [m.row(0), m.row(1), m.row(2), m.row(3)]; [r[3] + r[0], r[3] - r[0], r[3] + r[1], r[3] - r[1], r[2], r[3] - r[2]] }
fn sees(p: &[Vec4; 6], low: Vec3, high: Vec3) -> bool { p.iter().all(|p| { let n = p.truncate(); let c = Vec3::select(n.cmpge(Vec3::ZERO), high, low); n.dot(c) + p.w >= 0.0 }) }

#[wasm_bindgen]
impl Proof {
    pub async fn start(canvas: web_sys::HtmlCanvasElement, data: Vec<u8>) -> Result<Proof, JsValue> {
        std::panic::set_hook(Box::new(|i| web_sys::console::error_1(&i.to_string().into())));
        let fail = |e: String| JsValue::from_str(&e);
        let (width, height) = (canvas.width().max(1), canvas.height().max(1));
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance.create_surface(wgpu::SurfaceTarget::Canvas(canvas)).map_err(|e| fail(e.to_string()))?;
        let adapter = instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, compatible_surface: Some(&surface), ..Default::default() }).await.map_err(|e| fail(e.to_string()))?;
        let timed = adapter.features() & wgpu::Features::TIMESTAMP_QUERY;
        let (device, queue) = adapter.request_device(&wgpu::DeviceDescriptor { required_features: timed, required_limits: wgpu::Limits::default(), ..Default::default() }).await.map_err(|e| fail(e.to_string()))?;
        device.on_uncaptured_error(std::sync::Arc::new(|e: wgpu::Error| web_sys::console::error_1(&e.to_string().into())));
        let format = surface.get_capabilities(&adapter).formats[0];
        let mut config = surface.get_default_config(&adapter, width, height).ok_or_else(|| fail("no surface".into()))?;
        config.format = format; surface.configure(&device, &config);

        let word = |i: usize| u32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().unwrap());
        let [n_models, n_verts, n_index, rw, rh] = [0, 1, 2, 3, 4].map(|i| word(i) as usize);
        let mut models = vec![]; let mut kinds_of = vec![];
        for m in 0..n_models { let b = 5 + m * 11; let k = word(b); kinds_of.push(k); models.push(Model { radius: f32::from_bits(word(b + 1)), top: f32::from_bits(word(b + 2)), lods: [0, 1, 2, 3].map(|l| (word(b + 3 + l * 2), word(b + 4 + l * 2))), is_tree: k == 5, is_car: k == 6 }); }
        let v0 = (5 + n_models * 11) * 4; let i0 = v0 + n_verts * 16; let r0 = i0 + n_index * 4;
        let make = |bytes: &[u8], usage| device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytes, usage });
        let vb = make(&data[v0..i0], wgpu::BufferUsages::VERTEX); let ib = make(&data[i0..r0], wgpu::BufferUsages::INDEX);
        let raster: Vec<[f32; 2]> = data[r0..].chunks_exact(8).map(|c| [f32::from_le_bytes(c[..4].try_into().unwrap()), f32::from_le_bytes(c[4..].try_into().unwrap())]).collect();
        drop(data);
        let tops: Vec<f32> = models.iter().map(|m| m.top).collect();
        let mut place = Place::new(rw, rh, &raster, &kinds_of, &tops);
        let (w, h) = (place.w, place.h);

        // Things, by tiles of the map.
        let tile = |p: Vec3| (p.y as usize / 8) * (w / 8 + 1) + p.x as usize / 8;
        place.statics.sort_by_key(|s| tile(s.at));
        let mut tiles: Vec<Tile> = vec![]; let mut last = usize::MAX;
        for (i, s) in place.statics.iter().enumerate() {
            let m = &models[s.model]; let r = m.radius * s.scale; let (low, high) = (s.at - vec3(r, r, 0.1), s.at + vec3(r, r, m.top * s.scale));
            if tile(s.at) != last { last = tile(s.at); tiles.push(Tile { low, high, range: i..i }); }
            let t = tiles.last_mut().unwrap(); t.low = t.low.min(low); t.high = t.high.max(high); t.range.end = i + 1;
        }
        // Land.
        let n = w * FINE + 1; let (cx, cy) = (w * FINE / CHUNK, h * FINE / CHUNK); let side = CHUNK + 1;
        let point = |v: &[f32], i: usize, j: usize| v[j.min(h * FINE) * n + i.min(w * FINE)];
        let vertex = |v: &[f32], i: usize, j: usize, down: f32| -> [u32; 4] {
            let e = 1.0 / FINE as f32; let (a, b) = (i.max(1) - 1, j.max(1) - 1);
            let nrm = vec3((point(v, a, j) - point(v, i + 1, j)) / (2.0 * e), (point(v, i, b) - point(v, i, j + 1)) / (2.0 * e), 1.0).normalize() * 127.0;
            let q = [nrm.x as i8 as u8, nrm.y as i8 as u8, nrm.z as i8 as u8, 0];
            [(i as f32 * e).to_bits(), (j as f32 * e).to_bits(), (point(v, i, j) - down).to_bits(), u32::from_le_bytes(q)]
        };
        let (mut lv, mut wv, mut wi, mut chunks) = (Vec::<[u32; 4]>::new(), Vec::<[u32; 4]>::new(), Vec::<u32>::new(), vec![]);
        for y in 0..cy { for x in 0..cx {
            let base = lv.len() as i32; let (mut lo, mut hi) = (f32::MAX, f32::MIN); let mut has_water = false;
            for j in 0..side { for i in 0..side { let (a, b) = (x * CHUNK + i, y * CHUNK + j); let z = point(&place.heights, a, b); lo = lo.min(z); hi = hi.max(z); has_water |= point(&place.wet, a, b) > 0.3; lv.push(vertex(&place.heights, a, b, 0.0)); } }
            for (k, e) in (0..4).flat_map(|k| (0..side).map(move |e| (k, e))) { let (i, j) = [(e, 0), (e, CHUNK), (0, e), (CHUNK, e)][k]; lv.push(vertex(&place.heights, x * CHUNK + i, y * CHUNK + j, 1.2)); }
            let water = has_water.then(|| { let first = wi.len() as u32; let b0 = wv.len() as u32;
                for j in 0..side { for i in 0..side { wv.push(vertex(&place.surface, x * CHUNK + i, y * CHUNK + j, 0.0)); } }
                for j in 0..CHUNK { for i in 0..CHUNK { let (a, b) = (x * CHUNK + i, y * CHUNK + j); if [(0, 0), (1, 0), (0, 1), (1, 1)].iter().all(|(p, q)| point(&place.wet, a + p, b + q) < 0.3) { continue; } let k = b0 + (j * side + i) as u32; let s = side as u32; wi.extend([k, k + 1, k + s, k + s, k + 1, k + s + 1]); } }
                (first, wi.len() as u32 - first) });
            let o = (CHUNK / FINE) as f32; chunks.push(Chunk { low: vec3(x as f32 * o, y as f32 * o, lo - 1.2), high: vec3((x + 1) as f32 * o, (y + 1) as f32 * o, hi), base, water });
        } }
        let mut li = Vec::<u16>::new(); let mut land_lods = [(0, 0); 4];
        for (l, out) in land_lods.iter_mut().enumerate() { let s = 1 << l; let first = li.len() as u32; let at = |i: usize, j: usize| (j * side + i) as u16; let skirt = |k: usize, e: usize| (side * side + k * side + e) as u16;
            for j in (0..CHUNK).step_by(s) { for i in (0..CHUNK).step_by(s) { li.extend([at(i, j), at(i + s, j), at(i, j + s), at(i, j + s), at(i + s, j), at(i + s, j + s)]); } }
            for e in (0..CHUNK).step_by(s) { let f = e + s;
                li.extend([at(f, 0), at(e, 0), skirt(0, e), at(f, 0), skirt(0, e), skirt(0, f)]); li.extend([at(e, CHUNK), at(f, CHUNK), skirt(1, e), skirt(1, e), at(f, CHUNK), skirt(1, f)]);
                li.extend([at(0, e), at(0, f), skirt(2, e), skirt(2, e), at(0, f), skirt(2, f)]); li.extend([at(CHUNK, f), at(CHUNK, e), skirt(3, e), at(CHUNK, f), skirt(3, e), skirt(3, f)]); }
            *out = (first, li.len() as u32 - first); }
        if li.len() % 2 == 1 { li.push(0); }
        let land_vb = make(cast_slice(&lv), wgpu::BufferUsages::VERTEX); let land_ib = make(cast_slice(&li), wgpu::BufferUsages::INDEX);
        let water_vb = make(cast_slice(&wv), wgpu::BufferUsages::VERTEX); let water_ib = make(cast_slice(&wi), wgpu::BufferUsages::INDEX);
        let picture = |w: usize, h: usize, format, bytes: &[u8]| device.create_texture_with_data(&queue, &wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[], texture_binding_view_dimension: None }, Default::default(), bytes).create_view(&Default::default());
        let kinds = picture(w, h, wgpu::TextureFormat::R8Uint, &place.kinds);
        let wet: Vec<u8> = place.wet.iter().map(|v| (v * 255.0) as u8).collect(); let wet = picture(n, h * FINE + 1, wgpu::TextureFormat::R8Unorm, &wet);
        let map = device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: 2048, height: 2048, depth_or_array_layers: 3 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: wgpu::TextureFormat::Depth32Float, usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[], texture_binding_view_dimension: None });
        let shadows = [0, 1, 2].map(|l| map.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2), base_array_layer: l, array_layer_count: Some(1), ..Default::default() }));
        let map_view = map.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let globals = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: size_of::<Globals>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let cascades = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 768, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT; let frag = wgpu::ShaderStages::FRAGMENT;
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None };
        let uniform = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
        let tex = |sample_type, view_dimension| wgpu::BindingType::Texture { sample_type, view_dimension, multisampled: false };
        let gl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[entry(0, both, uniform), entry(1, frag, tex(wgpu::TextureSampleType::Depth, wgpu::TextureViewDimension::D2Array)), entry(2, frag, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison)), entry(3, frag, tex(wgpu::TextureSampleType::Uint, wgpu::TextureViewDimension::D2)), entry(4, frag, tex(wgpu::TextureSampleType::Float { filterable: true }, wgpu::TextureViewDimension::D2)), entry(5, frag, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering))] });
        let cl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[entry(0, wgpu::ShaderStages::VERTEX, uniform)] });
        let linear = |compare| device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, compare, ..Default::default() });
        let (near, soft) = (linear(Some(wgpu::CompareFunction::LessEqual)), linear(None));
        let e = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let main = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &gl, entries: &[e(0, globals.as_entire_binding()), e(1, wgpu::BindingResource::TextureView(&map_view)), e(2, wgpu::BindingResource::Sampler(&near)), e(3, wgpu::BindingResource::TextureView(&kinds)), e(4, wgpu::BindingResource::TextureView(&wet)), e(5, wgpu::BindingResource::Sampler(&soft))] });
        let casc = [0u64, 1, 2].map(|k| device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &cl, entries: &[e(0, wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &cascades, offset: k * 256, size: std::num::NonZeroU64::new(64) }))] }));
        // The empty first group lets shadows leave out the map of shadows that they draw.
        let el = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[] });
        let layout = |groups: &[Option<&wgpu::BindGroupLayout>]| device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: groups, immediate_size: 0 });
        let (ml, sl) = (layout(&[Some(&gl)]), layout(&[Some(&el), Some(&cl)]));
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()) });
        let pa = wgpu::vertex_attr_array![0 => Snorm16x4, 1 => Snorm8x4, 2 => Unorm8x4]; let la = wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4]; let ga = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4];
        let pieces = [Some(wgpu::VertexBufferLayout { array_stride: 16, step_mode: wgpu::VertexStepMode::Vertex, attributes: &pa }), Some(wgpu::VertexBufferLayout { array_stride: 32, step_mode: wgpu::VertexStepMode::Instance, attributes: &la })];
        let lands = [Some(wgpu::VertexBufferLayout { array_stride: 16, step_mode: wgpu::VertexStepMode::Vertex, attributes: &ga })];
        let pipe = |vs: &str, buffers: &[Option<wgpu::VertexBufferLayout>]| {
            let (is_shadow, write, cull) = (true, true, None);
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor { label: Some(vs), layout: Some(if is_shadow { &sl } else { &ml }), vertex: wgpu::VertexState { module: &module, entry_point: Some(vs), compilation_options: Default::default(), buffers },
                primitive: wgpu::PrimitiveState { cull_mode: cull, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(write), depth_compare: Some(if is_shadow { wgpu::CompareFunction::Less } else { wgpu::CompareFunction::GreaterEqual }), stencil: Default::default(), bias: if is_shadow { wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 } } else { Default::default() } }),
                multisample: wgpu::MultisampleState { count: if is_shadow { 1 } else { 4 }, ..Default::default() },
                fragment: None, multiview_mask: None, cache: None }) };
        // Fragment stages need their target, so those pipelines are made in full.
        let target = |blend| [Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })];
        let full = |vs: &str, fs: &str, buffers: &[Option<wgpu::VertexBufferLayout>], write: bool, blend: Option<wgpu::BlendState>, cull: Option<wgpu::Face>| device.create_render_pipeline(&wgpu::RenderPipelineDescriptor { label: Some(vs), layout: Some(&ml), vertex: wgpu::VertexState { module: &module, entry_point: Some(vs), compilation_options: Default::default(), buffers }, primitive: wgpu::PrimitiveState { cull_mode: cull, ..Default::default() }, depth_stencil: Some(wgpu::DepthStencilState { format: wgpu::TextureFormat::Depth32Float, depth_write_enabled: Some(write), depth_compare: Some(wgpu::CompareFunction::GreaterEqual), stencil: Default::default(), bias: Default::default() }), multisample: wgpu::MultisampleState { count: 4, ..Default::default() }, fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some(fs), compilation_options: Default::default(), targets: &target(blend) }), multiview_mask: None, cache: None });
        let back = Some(wgpu::Face::Back);
        let pipes = [full("piece", "piece_paint", &pieces, true, None, back), full("land", "land_paint", &lands, true, None, back), full("river", "river_paint", &lands, false, Some(wgpu::BlendState::ALPHA_BLENDING), None), full("sky", "sky_paint", &[], false, None, None), pipe("piece_shadow", &pieces), pipe("land_shadow", &lands)];
        let room = 400_000; let looks = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: room as u64 * 32, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let timer = (!timed.is_empty()).then(|| { let b = |usage| device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 16, usage, mapped_at_creation: false }); Timer { set: device.create_query_set(&wgpu::QuerySetDescriptor { label: None, ty: wgpu::QueryType::Timestamp, count: 2 }), resolved: b(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC), read: b(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST), state: Rc::new(RefCell::new((false, -1.0))), period: queue.get_timestamp_period() } });
        let (color, depth) = targets(&device, &config);
        let memory = [&vb, &ib, &land_vb, &land_ib, &water_vb, &water_ib, &looks].iter().map(|b| b.size() as f64).sum::<f64>() + 3.0 * 2048.0 * 2048.0 * 4.0;
        let buckets = vec![vec![]; models.len() * 4];
        Ok(Proof { device, queue, surface, config, color, depth, shadows, globals, cascades, main, casc, pipes, vb, ib, looks, room, land_vb, land_ib, land_lods, water_vb, water_ib, chunks, models, tiles, place, buckets, all: vec![], timer, triangles: 0.0, draws: 0, memory })
    }
    pub fn resize(&mut self, w: u32, h: u32) { self.config.width = w.clamp(1, 8192); self.config.height = h.clamp(1, 8192); self.surface.configure(&self.device, &self.config); (self.color, self.depth) = targets(&self.device, &self.config); }
    pub fn height(&self, x: f32, y: f32) -> f32 { self.place.height(vec2(x, y)) }
    pub fn center(&self) -> Vec<f32> { vec![self.place.center.x, self.place.center.y, self.place.w as f32, self.place.h as f32] }
    /// Buildings, trees, cars.
    pub fn counts(&self) -> Vec<u32> { vec![self.place.buildings as u32, (self.place.statics.len() - self.place.buildings) as u32, self.place.cars.len() as u32] }
    pub fn triangles(&self) -> f64 { self.triangles }
    pub fn draws(&self) -> u32 { self.draws }
    pub fn memory(&self) -> f64 { self.memory + f64::from(self.config.width * self.config.height) * 36.0 }
    /// Of the last frame that was measured, or below 0.
    pub fn gpu_ms(&self) -> f32 { self.timer.as_ref().map_or(-1.0, |t| t.state.borrow().1) }
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, x: f32, y: f32, dist: f32, yaw: f32, tilt: f32, hour: f32, time: f32, bias: f32) {
        let frame = match self.surface.get_current_texture() { wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t, _ => return };
        self.draw(&frame.texture, x, y, dist, yaw, tilt, hour, time, bias);
        self.queue.present(frame);
    }
    /// For machines that cannot show the canvas. As the bytes of an image.
    #[allow(clippy::too_many_arguments)]
    pub async fn picture(&mut self, x: f32, y: f32, dist: f32, yaw: f32, tilt: f32, hour: f32, time: f32) -> Vec<u8> {
        let (w, h) = (self.config.width, self.config.height); let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }; let row = (w * 4).div_ceil(256) * 256;
        let t = self.device.create_texture(&wgpu::TextureDescriptor { label: None, size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: self.config.format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[], texture_binding_view_dimension: None });
        self.draw(&t, x, y, dist, yaw, tilt, hour, time, 1.0);
        let b = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: u64::from(row * h), usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        let mut e = self.device.create_command_encoder(&Default::default());
        e.copy_texture_to_buffer(t.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &b, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, size);
        self.queue.submit([e.finish()]);
        let done = js_sys::Promise::new(&mut |ok, _| b.map_async(wgpu::MapMode::Read, .., move |_| { let _ = ok.call0(&JsValue::NULL); }));
        let _ = wasm_bindgen_futures::JsFuture::from(done).await;
        let v = b.get_mapped_range(..).unwrap().to_vec(); let swap = format!("{:?}", self.config.format).starts_with("Bgra");
        v.chunks(row as usize).flat_map(|r| r[..w as usize * 4].chunks(4).flat_map(|p| if swap { [p[2], p[1], p[0], 255] } else { [p[0], p[1], p[2], 255] })).collect()
    }
}
impl Proof {
    #[allow(clippy::too_many_arguments)]
    fn draw(&mut self, screen: &wgpu::Texture, x: f32, y: f32, dist: f32, yaw: f32, tilt: f32, hour: f32, time: f32, bias: f32) {
        let (w, h) = (self.config.width as f32, self.config.height as f32);
        let focus = vec3(x, y, self.place.height(vec2(x, y)) + 0.3);
        let away = vec3(yaw.sin() * tilt.cos(), -yaw.cos() * tilt.cos(), tilt.sin());
        let mut eye = focus + away * dist;
        eye.z = eye.z.max(self.place.height(eye.truncate()) + 0.14);
        let forward = (focus - eye).normalize(); let right = forward.cross(Vec3::Z).normalize_or(Vec3::X); let up = right.cross(forward);
        let half = (46f32.to_radians() / 2.0).tan(); let near = (dist * 0.02).clamp(0.02, 1.0);
        let view = look(eye, forward, up); let view_proj = perspective(46f32.to_radians(), w / h, near) * view;
        // Light.
        let a = (hour - 6.0) / 12.0 * std::f32::consts::PI; let day = a.sin();
        let sun = vec3(-a.cos() * 0.85, -0.5, day.abs().max(0.12)).normalize();
        let s = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) };
        let is_day = s(-0.05, 0.3, day); let night = 1.0 - s(-0.12, 0.12, day); let gold = 1.0 - s(0.1, 0.6, day);
        let sun_color = vec3(3.1, 2.85 - gold * 1.0, 2.5 - gold * 1.75) * is_day + vec3(0.11, 0.15, 0.24) * night;
        let sky = vec3(0.24, 0.38, 0.68) * is_day + vec3(0.02, 0.03, 0.06) * night + vec3(0.12, 0.1, 0.16) * (1.0 - is_day - night).max(0.0);
        let horizon = vec3(0.52, 0.65, 0.82).lerp(vec3(0.95, 0.55, 0.3), gold * 0.75) * is_day + vec3(0.03, 0.045, 0.08) * night + vec3(0.6, 0.3, 0.2) * (1.0 - is_day - night).max(0.0);
        // Shadows, around what the camera looks at.
        let sizes = [(dist * 0.55).max(4.0), (dist * 1.7).max(14.0), (dist * 5.0).clamp(60.0, 260.0)];
        let shadow = [0, 1, 2].map(|k| { let r: f32 = sizes[k]; let mid = eye + forward * (dist.min(r * 1.0)) * if k == 0 { 1.0 } else { 0.9 };
            let v = look(Vec3::ZERO, -sun, Vec3::Z); let texel = 2.0 * r / 2048.0; let c = v.transform_point3(mid); let c = vec3((c.x / texel).floor() * texel, (c.y / texel).floor() * texel, c.z);
            ortho(c.x - r, c.x + r, c.y - r, c.y + r, -c.z - 160.0, -c.z + 160.0) * v });
        let globals = Globals { view_proj, shadow, eye: eye.extend(time), sun: sun.extend(night), sun_color: sun_color.extend(0.0), sky: sky.extend(h), horizon: horizon.extend(0.0010), forward: forward.extend(half * w / h), right: right.extend(half), up: up.extend(0.0), map: Vec4::new(self.place.w as f32, self.place.h as f32, 0.0, 0.0) };
        self.queue.write_buffer(&self.globals, 0, bytes_of(&globals));
        for (k, m) in shadow.iter().enumerate() { self.queue.write_buffer(&self.cascades, k as u64 * 256, bytes_of(m)); }
        // What each pass draws.
        let focal = h / (2.0 * half) * bias; self.all.clear(); self.triangles = 0.0; self.draws = 0;
        let mut lists: Vec<Vec<(u32, u32, u32, u32)>> = vec![]; let mut land: Vec<Vec<(usize, usize)>> = vec![];
        let cars: Vec<(usize, Look, Vec3)> = self.place.cars.iter().map(|c| { let len = c.to - c.from; let run = (c.start + time * c.speed).rem_euclid(len); let x = if c.lane > 0.0 { c.from + run } else { c.to - run }; let y = c.row - c.lane * 0.14; let at = vec3(x, y, self.place.height(vec2(x, y)) + 0.005);
            (c.model, Look { place: at.extend(if c.lane > 0.0 { 0.0 } else { std::f32::consts::PI }), look: Vec4::new(1.0, c.seed, 0.0, 0.0) }, at) }).collect();
        for pass in 0..4usize {
            let p = if pass == 0 { let mut p = planes(&view_proj); p[4] = Vec4::W; p } else { let mut p = planes(&shadow[pass - 1]); p[4] = Vec4::W; p };
            for b in &mut self.buckets { b.clear(); }
            let level = |m: &Model, at: Vec3, scale: f32| -> usize { let ppu = focal * scale / (at - eye).length().max(0.1); let s = if m.is_tree { [130.0, 42.0, 13.0] } else if m.is_car { [90.0, 40.0, 14.0] } else { [70.0, 26.0, 8.0] };
                let l = if ppu > s[0] { 0 } else if ppu > s[1] { 1 } else if ppu > s[2] { 2 } else { 3 }; if pass == 0 { l } else { (l + 1).min(3).max(if pass == 3 { 2 } else { 1 }) } };
            for t in &self.tiles { if !sees(&p, t.low, t.high) { continue; } for s in &self.place.statics[t.range.clone()] { let m = &self.models[s.model]; let r = m.radius * s.scale; if !sees(&p, s.at - vec3(r, r, 0.0), s.at + vec3(r, r, m.top * s.scale)) { continue; }
                self.buckets[s.model * 4 + level(m, s.at, s.scale)].push(Look { place: s.at.extend(s.turn), look: Vec4::new(s.scale, s.seed, 0.0, 0.0) }); } }
            if pass < 3 { for (model, look, at) in &cars { let m = &self.models[*model]; if focal / (*at - eye).length() < 5.0 || !sees(&p, *at - 0.25, *at + 0.25) { continue; } self.buckets[model * 4 + level(m, *at, 1.0)].push(*look); } }
            let mut list = vec![];
            for (k, b) in self.buckets.iter().enumerate() { if b.is_empty() { continue; } let (first, count) = self.models[k / 4].lods[k % 4]; let from = self.all.len() as u32; self.all.extend_from_slice(b); list.push((first, count, from, self.all.len() as u32)); self.triangles += f64::from(count / 3) * b.len() as f64; }
            lists.push(list);
            land.push(self.chunks.iter().enumerate().filter(|(_, c)| sees(&p, c.low, c.high)).map(|(i, c)| { let d = (eye.clamp(c.low, c.high) - eye).length(); let l = if d < 60.0 * bias { 0 } else if d < 130.0 * bias { 1 } else if d < 260.0 * bias { 2 } else { 3 }; let l = if pass > 1 { (l + 1).min(3) } else { l }; self.triangles += f64::from(self.land_lods[l].1 / 3); (i, l) }).collect());
        }
        self.all.truncate(self.room); let room = self.all.len() as u32;
        self.queue.write_buffer(&self.looks, 0, cast_slice(&self.all));
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let timer = self.timer.as_ref().filter(|t| !t.state.borrow().0);
        for pass in [1usize, 2, 3, 0] {
            let stamp = |a: Option<u32>, b: Option<u32>| timer.map(|t| wgpu::RenderPassTimestampWrites { query_set: &t.set, beginning_of_pass_write_index: a, end_of_pass_write_index: b });
            let screen = screen.create_view(&Default::default()); let is_main = pass == 0;
            let colors = [Some(wgpu::RenderPassColorAttachment { view: &self.color, depth_slice: None, resolve_target: Some(&screen), ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Discard } })];
            let mut r = encoder.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: if is_main { &colors } else { &[] }, depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: if is_main { &self.depth } else { &self.shadows[pass - 1] }, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(if is_main { 0.0 } else { 1.0 }), store: if is_main { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store } }), stencil_ops: None }), timestamp_writes: if pass == 1 { stamp(Some(0), None) } else if is_main { stamp(None, Some(1)) } else { None }, occlusion_query_set: None, multiview_mask: None });
            if is_main { r.set_bind_group(0, &self.main, &[]); } else { r.set_bind_group(0, None, &[]); r.set_bind_group(1, &self.casc[pass - 1], &[]); }
            r.set_pipeline(&self.pipes[if is_main { 0 } else { 4 }]); r.set_vertex_buffer(0, self.vb.slice(..)); r.set_vertex_buffer(1, self.looks.slice(..)); r.set_index_buffer(self.ib.slice(..), wgpu::IndexFormat::Uint32);
            for &(first, count, from, to) in &lists[pass] { if to <= room { r.draw_indexed(first..first + count, 0, from..to); self.draws += 1; } }
            r.set_pipeline(&self.pipes[if is_main { 1 } else { 5 }]); r.set_vertex_buffer(0, self.land_vb.slice(..)); r.set_index_buffer(self.land_ib.slice(..), wgpu::IndexFormat::Uint16);
            for &(i, l) in &land[pass] { let (first, count) = self.land_lods[l]; r.draw_indexed(first..first + count, self.chunks[i].base, 0..1); self.draws += 1; }
            if is_main {
                r.set_pipeline(&self.pipes[3]); r.draw(0..3, 0..1);
                r.set_pipeline(&self.pipes[2]); r.set_vertex_buffer(0, self.water_vb.slice(..)); r.set_index_buffer(self.water_ib.slice(..), wgpu::IndexFormat::Uint32);
                for &(i, _) in &land[0] { if let Some((first, count)) = self.chunks[i].water { r.draw_indexed(first..first + count, 0, 0..1); self.draws += 1; } }
            }
        }
        if let Some(t) = timer { encoder.resolve_query_set(&t.set, 0..2, &t.resolved, 0); encoder.copy_buffer_to_buffer(&t.resolved, 0, &t.read, 0, 16); }
        self.queue.submit([encoder.finish()]);
        if let Some(t) = timer { t.state.borrow_mut().0 = true; let (state, read, period) = (t.state.clone(), t.read.clone(), t.period);
            t.read.map_async(wgpu::MapMode::Read, .., move |ok| { let mut ms = -1.0; if ok.is_ok() { if let Ok(v) = read.get_mapped_range(..) { let v: Vec<u8> = v.to_vec(); let q = |i: usize| u64::from_le_bytes(v[i..i + 8].try_into().unwrap()); ms = q(8).wrapping_sub(q(0)) as f32 * period / 1e6; } read.unmap(); } *state.borrow_mut() = (false, ms); }); }
    }
}
fn targets(device: &wgpu::Device, c: &wgpu::SurfaceConfiguration) -> (wgpu::TextureView, wgpu::TextureView) {
    let t = |format| device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: c.width, height: c.height, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 4, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[], texture_binding_view_dimension: None }).create_view(&Default::default());
    (t(c.format), t(wgpu::TextureFormat::Depth32Float))
}

fn look(eye: Vec3, forward: Vec3, up: Vec3) -> Mat4 {
    let f = forward.normalize(); let s = f.cross(up).normalize(); let u = s.cross(f);
    Mat4::from_cols(Vec4::new(s.x, u.x, -f.x, 0.0), Vec4::new(s.y, u.y, -f.y, 0.0), Vec4::new(s.z, u.z, -f.z, 0.0), Vec4::new(-eye.dot(s), -eye.dot(u), eye.dot(f), 1.0))
}
/// Near is 1 and infinitely far is 0.
fn perspective(angle: f32, aspect: f32, near: f32) -> Mat4 {
    let f = 1.0 / (angle / 2.0).tan();
    Mat4::from_cols(Vec4::new(f / aspect, 0.0, 0.0, 0.0), Vec4::new(0.0, f, 0.0, 0.0), Vec4::new(0.0, 0.0, 0.0, -1.0), Vec4::new(0.0, 0.0, near, 0.0))
}
fn ortho(l: f32, r: f32, b: f32, t: f32, n: f32, f: f32) -> Mat4 {
    Mat4::from_cols(Vec4::new(2.0 / (r - l), 0.0, 0.0, 0.0), Vec4::new(0.0, 2.0 / (t - b), 0.0, 0.0), Vec4::new(0.0, 0.0, 1.0 / (n - f), 0.0), Vec4::new((l + r) / (l - r), (b + t) / (b - t), n / (n - f), 1.0))
}
