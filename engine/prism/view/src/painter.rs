//! Draws a [`View`] with a graphics card.

use glam::{Mat4, Vec2, Vec3, Vec4};
use prism_game::scene::look::palette;
use prism_models::Vertex;
use wgpu::util::DeviceExt;

use crate::grass::{Grass, PATCH_SIZE, Patch};
use crate::lists::{Plot, Sight};
use crate::overlay::POINT_SIZE;
use crate::stage::Thing;
use crate::sun::{Light, SHADOW_SIZE, SHADOWS};
use crate::surface::{CORNER_SIZE, CORNERS, Surface, Triangles};
use crate::view::{Changes, Frame, Stock, View};

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// How often each edge of the picture is looked at.
const SAMPLES: u32 = 4;
/// Matrices for shadows start at multiples of this.
const STRIDE: u64 = 256;
const THING_SIZE: usize = 32;

/// Everything on the graphics card.
pub struct Painter {
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    pipes: Pipes,
    layout: wgpu::BindGroupLayout,
    group: Option<wgpu::BindGroup>,
    /// The covers of cells, the relief and the colors of a layer.
    covers: Option<[wgpu::TextureView; 3]>,
    suns: [wgpu::BindGroup; SHADOWS],
    globals: wgpu::Buffer,
    matrices: wgpu::Buffer,
    dyes: wgpu::Buffer,
    shadows: [wgpu::TextureView; SHADOWS],
    all_shadows: wgpu::TextureView,
    /// For shadows and for pictures.
    samplers: [wgpu::Sampler; 2],
    vertices: wgpu::Buffer,
    corners: wgpu::Buffer,
    /// Bytes of vertices and corners that are there.
    loaded: [usize; 2],
    things: wgpu::Buffer,
    /// The ground and the water of the map, and beyond it.
    surfaces: [[wgpu::Buffer; 2]; 2],
    /// Bridges, and how many corners they have.
    bridges: (wgpu::Buffer, u32),
    plot: wgpu::Buffer,
    /// Lines and symbols of a layer, and how many corners they have.
    lines: (wgpu::Buffer, u32),
    grass: Grass,
    /// The cells with grass in this picture.
    patches: wgpu::Buffer,
    triangles: Triangles,
    canvas: Option<Canvas>,
}

struct Pipes {
    thing: wgpu::RenderPipeline,
    /// Near the camera, and where it has fewer details.
    ground: [wgpu::RenderPipeline; 2],
    water: wgpu::RenderPipeline,
    bridge: wgpu::RenderPipeline,
    sky: wgpu::RenderPipeline,
    grass: wgpu::RenderPipeline,
    /// Where something hides them, and where nothing does.
    lines: [wgpu::RenderPipeline; 2],
    thing_shadow: wgpu::RenderPipeline,
    ground_shadow: wgpu::RenderPipeline,
}

/// What a picture is drawn on before it is shown.
struct Canvas {
    size: (u32, u32),
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
}

/// How much one picture took.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Work {
    pub triangles: u64,
    pub draws: u32,
}

fn bytes(values: impl IntoIterator<Item = f32>) -> Vec<u8> {
    values.into_iter().flat_map(f32::to_le_bytes).collect()
}

fn extent(width: u32, height: u32, layers: u32) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: layers,
    }
}

fn texture(
    device: &wgpu::Device,
    size: wgpu::Extent3d,
    (format, samples): (wgpu::TextureFormat, u32),
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: samples,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// Not filled while it is made: that would stop the game where the memory of the card is full.
fn buffer(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    contents: &[u8],
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    let mut contents = contents.to_vec();
    contents.resize(contents.len().next_multiple_of(4).max(4), 0);
    let made = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: contents.len() as u64,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.write_buffer(&made, 0, &contents);
    made
}

fn room(device: &wgpu::Device, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Browsers free the memory of a card late unless they are told that it is not needed.
fn swap(old: &mut wgpu::Buffer, new: wgpu::Buffer) {
    std::mem::replace(old, new).destroy();
}

fn thing_bytes(thing: &Thing) -> [u8; THING_SIZE] {
    let mut all = [0; THING_SIZE];
    let [x, y, z] = thing.at.to_array();
    let [a, b, c] = thing.dyes;
    let words = [x, y, z, thing.turn, thing.size, thing.seed].map(f32::to_le_bytes);
    let last = [[a, b, c, 0], thing.tint.to_le_bytes()];
    for (to, from) in all.chunks_mut(4).zip(words.iter().chain(&last)) {
        to.copy_from_slice(from);
    }
    all
}

const THING: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x2, 5 => Uint32x2];
const CORNER: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Snorm16x4, 1 => Snorm8x4, 2 => Unorm8x4];
const PATCH: [wgpu::VertexAttribute; 9] = wgpu::vertex_attr_array![0 => Sint32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4];
/// What makes blades of grass, which have no back.
const BLADE: &str = "blade";
const LINE: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Unorm8x4];
/// What paints the parts of lines that something hides.
const HIDDEN: &str = "paint_hidden_line";
const GROUND: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x3, 1 => Snorm8x4];

/// Up to where the ground has all details, in cells, as in the shader.
const DETAILED: f32 = 14.0;
/// What paints ground that is farther away.
const FAR_GROUND: [(&str, f64); 1] = [("is_near", 0.0)];

struct PipeMaker<'a> {
    device: &'a wgpu::Device,
    module: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    shadow_layout: wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
}

impl PipeMaker<'_> {
    fn make(
        &self,
        name: &str,
        buffers: &[Option<wgpu::VertexBufferLayout>],
        paint: Option<(&str, bool)>,
    ) -> wgpu::RenderPipeline {
        self.make_with(name, buffers, paint, &[])
    }

    /// `constants` are other values for what the shader says can have some.
    fn make_with(
        &self,
        name: &str,
        buffers: &[Option<wgpu::VertexBufferLayout>],
        paint: Option<(&str, bool)>,
        constants: &[(&str, f64)],
    ) -> wgpu::RenderPipeline {
        let is_solid = paint.is_none_or(|(_, is_solid)| is_solid);
        let targets = [Some(wgpu::ColorTargetState {
            format: self.format,
            blend: (!is_solid).then_some(wgpu::BlendState::ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        })];
        let bias = wgpu::DepthBiasState {
            constant: 2,
            slope_scale: 2.0,
            clamp: 0.0,
        };
        let fragment = paint.map(|(entry, _)| wgpu::FragmentState {
            module: &self.module,
            entry_point: Some(entry),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants,
                ..Default::default()
            },
            targets: &targets,
        });
        let is_shadow = paint.is_none();
        let is_hidden = paint.is_some_and(|(entry, _)| entry == HIDDEN);
        self.device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(if is_shadow {
                    &self.shadow_layout
                } else {
                    &self.layout
                }),
                vertex: wgpu::VertexState {
                    module: &self.module,
                    entry_point: Some(name),
                    compilation_options: Default::default(),
                    buffers,
                },
                primitive: wgpu::PrimitiveState {
                    cull_mode: (is_solid && !is_shadow && name != BLADE)
                        .then_some(wgpu::Face::Back),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(is_solid),
                    depth_compare: Some(if is_shadow || is_hidden {
                        wgpu::CompareFunction::Less
                    } else {
                        // Near is 1.
                        wgpu::CompareFunction::GreaterEqual
                    }),
                    stencil: Default::default(),
                    bias: if is_shadow { bias } else { Default::default() },
                }),
                multisample: wgpu::MultisampleState {
                    count: if is_shadow { 1 } else { SAMPLES },
                    ..Default::default()
                },
                fragment,
                multiview_mask: None,
                cache: None,
            })
    }
}

fn layouts(device: &wgpu::Device) -> [wgpu::BindGroupLayout; 2] {
    use wgpu::{BindingType, ShaderStages, TextureSampleType, TextureViewDimension};
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    };
    let uniform = BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let picture = |sample_type, view_dimension| BindingType::Texture {
        sample_type,
        view_dimension,
        multisampled: false,
    };
    let (both, paint) = (ShaderStages::VERTEX_FRAGMENT, ShaderStages::FRAGMENT);
    let soft = TextureSampleType::Float { filterable: true };
    let make = |entries: &[wgpu::BindGroupLayoutEntry]| {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries,
        })
    };
    let main = make(&[
        entry(0, both, uniform),
        entry(
            1,
            paint,
            picture(TextureSampleType::Depth, TextureViewDimension::D2Array),
        ),
        entry(
            2,
            paint,
            BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
        ),
        entry(
            3,
            both,
            picture(TextureSampleType::Uint, TextureViewDimension::D2),
        ),
        entry(4, both, picture(soft, TextureViewDimension::D2)),
        entry(
            5,
            both,
            BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        ),
        entry(6, ShaderStages::VERTEX, uniform),
        entry(7, paint, picture(soft, TextureViewDimension::D2)),
    ]);
    [main, make(&[entry(0, ShaderStages::VERTEX, uniform)])]
}

impl Pipes {
    fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        [main, sun]: &[wgpu::BindGroupLayout; 2],
    ) -> Self {
        let layout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        // Shadows leave out the map of shadows that they draw.
        let empty = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[],
        });
        let maker = PipeMaker {
            device,
            module: device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: None,
                source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
            }),
            layout: layout(&[Some(main)]),
            shadow_layout: layout(&[Some(&empty), Some(sun)]),
            format,
        };
        let things = [
            Some(wgpu::VertexBufferLayout {
                array_stride: Vertex::SIZE as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &CORNER,
            }),
            Some(wgpu::VertexBufferLayout {
                array_stride: THING_SIZE as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &THING,
            }),
        ];
        let ground = [Some(wgpu::VertexBufferLayout {
            array_stride: CORNER_SIZE as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &GROUND,
        })];
        let lines = [Some(wgpu::VertexBufferLayout {
            array_stride: POINT_SIZE as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &LINE,
        })];
        let patches = [Some(wgpu::VertexBufferLayout {
            array_stride: PATCH_SIZE as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &PATCH,
        })];
        Self {
            grass: maker.make(BLADE, &patches, Some(("paint_blade", true))),
            lines: [HIDDEN, "paint_line"].map(|it| maker.make("line", &lines, Some((it, false)))),
            thing: maker.make("thing", &things, Some(("paint_thing", true))),
            ground: [&[][..], &FAR_GROUND].map(|constants| {
                let paint = Some(("paint_ground", true));
                maker.make_with("ground", &ground, paint, constants)
            }),
            water: maker.make("ground", &ground, Some(("paint_water", false))),
            bridge: maker.make("ground", &ground, Some(("paint_bridge", true))),
            sky: maker.make("sky", &[], Some(("paint_sky", false))),
            thing_shadow: maker.make("thing_shadow", &things, None),
            ground_shadow: maker.make("ground_shadow", &ground, None),
        }
    }
}

impl Painter {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        use wgpu::BufferUsages as Use;
        let layouts = layouts(&device);
        let pipes = Pipes::new(&device, format, &layouts);
        let map = texture(
            &device,
            extent(SHADOW_SIZE, SHADOW_SIZE, SHADOWS as u32),
            (DEPTH, 1),
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let view = |dimension, first, count| {
            map.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(dimension),
                base_array_layer: first,
                array_layer_count: Some(count),
                ..Default::default()
            })
        };
        let shadows = std::array::from_fn(|at| view(wgpu::TextureViewDimension::D2, at as u32, 1));
        let all_shadows = view(wgpu::TextureViewDimension::D2Array, 0, SHADOWS as u32);
        let sampler = |compare| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                compare,
                ..Default::default()
            })
        };
        let matrices = room(&device, STRIDE * SHADOWS as u64, Use::UNIFORM);
        let suns = std::array::from_fn(|at| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &layouts[1],
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &matrices,
                        offset: at as u64 * STRIDE,
                        size: std::num::NonZeroU64::new(64),
                    }),
                }],
            })
        });
        let mut colors: Vec<_> = palette()
            .iter()
            .flat_map(|it| {
                let [red, green, blue] = it.factor();
                [red, green, blue, 0.0]
            })
            .collect();
        colors.resize(256 * 4, 1.0);
        let triangles = Triangles::new();
        let mut plot: Vec<_> = triangles
            .corners
            .iter()
            .flat_map(|it| it.to_le_bytes())
            .collect();
        plot.resize(plot.len().next_multiple_of(4), 0);
        let [layout, _] = layouts;
        Self {
            samplers: [
                sampler(Some(wgpu::CompareFunction::LessEqual)),
                sampler(None),
            ],
            globals: room(&device, GLOBALS as u64, Use::UNIFORM),
            dyes: buffer((&device, &queue), &bytes(colors), Use::UNIFORM),
            vertices: buffer((&device, &queue), &[], Use::VERTEX),
            corners: buffer((&device, &queue), &[], Use::INDEX),
            things: room(&device, 1 << 16, Use::VERTEX),
            grass: Grass::default(),
            patches: room(&device, 1 << 16, Use::VERTEX),
            surfaces: [(); 2]
                .map(|()| [(); 2].map(|()| buffer((&device, &queue), &[], Use::VERTEX))),
            bridges: (buffer((&device, &queue), &[], Use::VERTEX), 0),
            plot: buffer((&device, &queue), &plot, Use::INDEX),
            lines: (buffer((&device, &queue), &[], Use::VERTEX), 0),
            group: None,
            covers: None,
            loaded: [0; 2],
            canvas: None,
            device,
            queue,
            format,
            pipes,
            layout,
            suns,
            matrices,
            shadows,
            all_shadows,
            triangles,
        }
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// Takes over another view.
    pub fn open(&mut self, view: &View) {
        self.grass.clear();
        self.load_models(&view.stock, true);
        self.load_land(view);
        self.load_surface(1, &view.land.beyond.surface);
        self.load_overlay(view);
    }

    /// Takes over what is new in the same view.
    pub fn load(&mut self, view: &View, changes: Changes) {
        if changes.land || changes.beyond {
            self.grass.clear();
        }
        if changes.models {
            self.load_models(&view.stock, false);
        }
        if changes.beyond {
            self.load_surface(1, &view.land.beyond.surface);
        }
        if changes.land {
            self.load_land(view);
        } else if changes.cells {
            self.load_cells(view);
        }
        if changes.overlay {
            self.load_overlay(view);
        }
    }

    fn load_land(&mut self, view: &View) {
        self.load_surface(0, &Surface::of(&view.land, &view.plots));
        let bridges = &view.land.bridges.surface;
        let usage = wgpu::BufferUsages::VERTEX;
        let new = buffer((&self.device, &self.queue), bridges, usage);
        swap(&mut self.bridges.0, new);
        self.bridges.1 = (bridges.len() / CORNER_SIZE) as u32;
        self.load_covers(view);
    }

    fn load_surface(&mut self, which: usize, surface: &Surface) {
        let card = (&self.device, &self.queue);
        let olds = self.surfaces[which].iter_mut();
        for (old, bytes) in olds.zip([&surface.ground, &surface.water]) {
            swap(old, buffer(card, bytes, wgpu::BufferUsages::VERTEX));
        }
    }

    /// Only what marks the cells of the same land.
    pub fn load_cells(&self, view: &View) {
        if let Some([cells, ..]) = &self.covers {
            self.write(cells, &view.cells, 1, view);
        }
    }

    /// What a layer shows of the same land.
    pub fn load_overlay(&mut self, view: &View) {
        if let Some([_, _, colors]) = &self.covers {
            self.write(colors, &view.overlay.cells, 4, view);
        }
        self.lines.1 = view.overlay.count() as u32;
        let points = &view.overlay.points;
        if points.len() as u64 > self.lines.0.size() {
            let largest = self.device.limits().max_buffer_size;
            let size = (points.len() as u64).next_power_of_two().min(largest);
            let lines = room(&self.device, size, wgpu::BufferUsages::VERTEX);
            swap(&mut self.lines.0, lines);
        }
        if !points.is_empty() {
            self.queue.write_buffer(&self.lines.0, 0, points);
        }
    }

    /// Fills a picture of all cells, each with some bytes.
    fn write(&self, to: &wgpu::TextureView, cells: &[u8], bytes: u32, view: &View) {
        let (width, height) = view.land.size();
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(width as u32 * bytes),
            rows_per_image: None,
        };
        let size = extent(width as u32, height as u32, 1);
        let to = to.texture().as_image_copy();
        self.queue.write_texture(to, cells, layout, size);
    }

    /// Stocks only grow while a city is shown, so what is there already stays.
    fn load_models(&mut self, stock: &Stock, is_other: bool) {
        if is_other {
            self.loaded = [0; 2];
        }
        let corners = &stock.corners[self.loaded[1] / 4..];
        let corners: Vec<_> = corners.iter().flat_map(|it| it.to_le_bytes()).collect();
        let sizes = [stock.vertices.len(), stock.corners.len() * 4];
        let fits = [&self.vertices, &self.corners]
            .iter()
            .zip(sizes)
            .all(|(buffer, size)| size as u64 <= buffer.size());
        if !fits && self.loaded != [0; 2] {
            return self.load_models(stock, true);
        }
        if !fits {
            // Some more room, so that the next models only add to it.
            let largest = self.device.limits().max_buffer_size;
            let [vertices, corners] = sizes.map(|it| {
                let size = (it as u64 * 3 / 2).min(largest).max(it as u64);
                size.next_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT)
            });
            let vertices = room(&self.device, vertices, wgpu::BufferUsages::VERTEX);
            swap(&mut self.vertices, vertices);
            let corners = room(&self.device, corners, wgpu::BufferUsages::INDEX);
            swap(&mut self.corners, corners);
        }
        let [first, second] = self.loaded.map(|it| it as u64);
        let vertices = &stock.vertices[self.loaded[0]..];
        self.queue.write_buffer(&self.vertices, first, vertices);
        self.queue.write_buffer(&self.corners, second, &corners);
        self.loaded = sizes;
    }

    fn load_covers(&mut self, view: &View) {
        let land = &view.land;
        let picture = |(width, height): (usize, usize), format, bytes: &[u8]| {
            let picture = self.device.create_texture_with_data(
                &self.queue,
                &wgpu::TextureDescriptor {
                    label: None,
                    size: extent(width as u32, height as u32, 1),
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                },
                Default::default(),
                bytes,
            );
            picture.create_view(&Default::default())
        };
        let covers = picture(land.size(), wgpu::TextureFormat::R8Uint, &view.cells);
        let colors = wgpu::TextureFormat::Rgba8Unorm;
        let wet = picture(land.steps(), colors, &land.relief());
        let colors = picture(land.size(), colors, &view.overlay.cells);
        let resources = [
            self.globals.as_entire_binding(),
            wgpu::BindingResource::TextureView(&self.all_shadows),
            wgpu::BindingResource::Sampler(&self.samplers[0]),
            wgpu::BindingResource::TextureView(&covers),
            wgpu::BindingResource::TextureView(&wet),
            wgpu::BindingResource::Sampler(&self.samplers[1]),
            self.dyes.as_entire_binding(),
            wgpu::BindingResource::TextureView(&colors),
        ];
        let entries = (0..).zip(resources);
        let entries: Vec<_> = entries
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        self.group = Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &entries,
        }));
        for old in self.covers.replace([covers, wet, colors]).iter().flatten() {
            old.texture().destroy();
        }
    }

    /// Fills what is new for each picture, in a larger place if it does not fit.
    fn refill(&self, to: &wgpu::Buffer, bytes: &[u8]) -> Option<wgpu::Buffer> {
        let mut larger = None;
        if bytes.len() as u64 > to.size() {
            let size = (bytes.len() as u64).next_power_of_two();
            let largest = self.device.limits().max_buffer_size;
            let new = room(&self.device, size.min(largest), wgpu::BufferUsages::VERTEX);
            larger = Some(new);
        }
        if !bytes.is_empty() {
            let to = larger.as_ref().unwrap_or(to);
            self.queue.write_buffer(to, 0, bytes);
        }
        larger
    }

    fn load_things(&mut self, things: &[Thing], patches: &[Patch]) {
        let bytes: Vec<_> = things.iter().flat_map(thing_bytes).collect();
        if let Some(larger) = self.refill(&self.things, &bytes) {
            swap(&mut self.things, larger);
        }
        let bytes: Vec<_> = patches.iter().flat_map(Patch::bytes).collect();
        if let Some(larger) = self.refill(&self.patches, &bytes) {
            swap(&mut self.patches, larger);
        }
    }

    /// Draws a picture. `seconds` moves waves and clouds.
    pub fn draw(&mut self, view: &View, light: &Light, seconds: f32, to: &wgpu::Texture) -> Work {
        let (width, height) = (to.width(), to.height());
        let size = Vec2::new(width as f32, height as f32);
        let frame = view.frame(light, size);
        let eye = view.camera.eye(&view.land, size.x / size.y);
        let sight = Sight::of(&eye.matrix());
        let patches = self.grass.patches(&view.land, &view.pads, eye.at, &sight);
        self.load_things(&frame.things, &patches);
        let shadows = light.shadows(&eye);
        for (at, matrix) in (0..).zip(&shadows) {
            let matrix = bytes(matrix.to_cols_array());
            self.queue
                .write_buffer(&self.matrices, at * STRIDE, &matrix);
        }
        let spans = shadows.map(|it| 1.0 / it.row(0).truncate().length());
        let (columns, rows) = view.land.size();
        let (low, high) = view.land.ends();
        let vectors = [
            eye.at.extend(seconds),
            light.way.extend(light.night),
            light.color.extend(0.0),
            light.sky.extend(0.0),
            light.horizon.extend(0.0016),
            eye.forward.extend(eye.reach.x),
            eye.right.extend(eye.reach.y),
            eye.up.extend(0.0),
            Vec4::new(
                columns as f32,
                rows as f32,
                f32::from(u8::from(view.has_grid)),
                low,
            ),
            Vec3::from(spans).extend(high - low),
            light.sun.extend(0.0),
        ];
        let globals = globals(&eye.matrix(), &shadows, &vectors);
        self.queue.write_buffer(&self.globals, 0, &globals);
        if self
            .canvas
            .as_ref()
            .is_none_or(|it| it.size != (width, height))
        {
            let make = |format| {
                let size = extent(width, height, 1);
                let usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
                let texture = texture(&self.device, size, (format, SAMPLES), usage);
                texture.create_view(&Default::default())
            };
            let canvas = Canvas {
                size: (width, height),
                color: make(self.format),
                depth: make(DEPTH),
            };
            if let Some(old) = self.canvas.replace(canvas) {
                old.color.texture().destroy();
                old.depth.texture().destroy();
            }
        }
        self.record(
            view,
            (&frame, &patches),
            eye.at,
            &to.create_view(&Default::default()),
        )
    }

    fn record(
        &self,
        view: &View,
        (frame, patches): (&Frame, &[Patch]),
        eye: Vec3,
        to: &wgpu::TextureView,
    ) -> Work {
        let mut work = Work::default();
        let (Some(group), Some(canvas)) = (&self.group, &self.canvas) else {
            return work;
        };
        let mut encoder = self.device.create_command_encoder(&Default::default());
        for (at, pass) in frame.passes.iter().enumerate() {
            let shadow = self.shadows.get(at);
            let colors = [Some(wgpu::RenderPassColorAttachment {
                view: &canvas.color,
                depth_slice: None,
                resolve_target: Some(to),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Discard,
                },
            })];
            let depth = wgpu::RenderPassDepthStencilAttachment {
                view: shadow.unwrap_or(&canvas.depth),
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(if shadow.is_some() { 1.0 } else { 0.0 }),
                    store: if shadow.is_some() {
                        wgpu::StoreOp::Store
                    } else {
                        wgpu::StoreOp::Discard
                    },
                }),
                stencil_ops: None,
            };
            let mut on = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: if shadow.is_some() { &[] } else { &colors },
                depth_stencil_attachment: Some(depth),
                ..Default::default()
            });
            let mut draw = |on: &mut wgpu::RenderPass, (from, to): (u32, u32), base, things| {
                let things: std::ops::Range<u32> = things;
                work.triangles += u64::from((to - from) / 3) * things.len() as u64;
                work.draws += 1;
                on.draw_indexed(from..to, base, things);
            };
            if shadow.is_some() {
                on.set_bind_group(0, None, &[]);
                on.set_bind_group(1, &self.suns[at], &[]);
                on.set_pipeline(&self.pipes.thing_shadow);
            } else {
                on.set_bind_group(0, group, &[]);
                on.set_pipeline(&self.pipes.thing);
            }
            on.set_vertex_buffer(0, self.vertices.slice(..));
            on.set_vertex_buffer(1, self.things.slice(..));
            on.set_index_buffer(self.corners.slice(..), wgpu::IndexFormat::Uint32);
            for batch in &pass.batches {
                if let Some(levels) = &view.stock.models[batch.model] {
                    draw(&mut on, levels[batch.level], 0, batch.things.clone());
                }
            }
            // Before the ground, most of which it hides.
            if shadow.is_none() {
                on.set_pipeline(&self.pipes.grass);
                on.set_vertex_buffer(0, self.patches.slice(..));
                for (at, patch) in (0..).zip(patches) {
                    on.draw(0..patch.count(), at..at + 1);
                }
            }
            let [[ground, water], [ground_beyond, water_beyond]] = &self.surfaces;
            on.set_index_buffer(self.plot.slice(..), wgpu::IndexFormat::Uint16);
            let base = |plot: usize| (plot * CORNERS) as i32;
            let mut draw_ground = |pipe, is_drawn: &dyn Fn(&Plot) -> bool| {
                on.set_pipeline(pipe);
                for (surface, seen, all) in [
                    (ground, &pass.plots, &view.plots),
                    (ground_beyond, &pass.beyond, &view.land.beyond.plots),
                ] {
                    on.set_vertex_buffer(0, surface.slice(..));
                    for &(plot, level) in seen.iter().filter(|it| is_drawn(&all[it.0])) {
                        draw(&mut on, self.triangles.levels[level], base(plot), 0..1);
                    }
                }
            };
            if shadow.is_some() {
                draw_ground(&self.pipes.ground_shadow, &|_| true);
            } else {
                let [detailed, simple] = &self.pipes.ground;
                let is_near = |it: &Plot| it.away(eye) < DETAILED;
                draw_ground(detailed, &is_near);
                draw_ground(simple, &|it| !is_near(it));
            }
            if self.bridges.1 > 0 {
                if shadow.is_none() {
                    on.set_pipeline(&self.pipes.bridge);
                }
                on.set_vertex_buffer(0, self.bridges.0.slice(..));
                on.draw(0..self.bridges.1, 0..1);
            }
            if shadow.is_none() {
                on.set_pipeline(&self.pipes.sky);
                on.draw(0..3, 0..1);
                on.set_pipeline(&self.pipes.water);
                for (surface, seen, all) in [
                    (water, &pass.plots, &view.plots),
                    (water_beyond, &pass.beyond, &view.land.beyond.plots),
                ] {
                    on.set_vertex_buffer(0, surface.slice(..));
                    for &(plot, _) in seen.iter().filter(|(plot, _)| all[*plot].has_water) {
                        draw(&mut on, self.triangles.flat, base(plot), 0..1);
                    }
                }
                if self.lines.1 > 0 {
                    on.set_vertex_buffer(0, self.lines.0.slice(..));
                    for pipe in &self.pipes.lines {
                        on.set_pipeline(pipe);
                        on.draw(0..self.lines.1, 0..1);
                        work.triangles += u64::from(self.lines.1 / 3);
                        work.draws += 1;
                    }
                }
            }
        }
        work.triangles += u64::from(self.bridges.1 / 3) * frame.passes.len() as u64;
        let blades = patches.iter().map(|it| u64::from(it.count() / 3));
        work.triangles += blades.sum::<u64>();
        work.draws += patches.len() as u32;
        self.queue.submit([encoder.finish()]);
        work
    }

    /// Starts to read a picture back. It is there once the buffer is mapped, row by row, each
    /// as long as the second value says.
    pub fn read(&self, picture: &wgpu::Texture) -> (wgpu::Buffer, u32) {
        let (width, height) = (picture.width(), picture.height());
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let size = u64::from(row) * u64::from(height);
        let to = room(&self.device, size, wgpu::BufferUsages::MAP_READ);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            picture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &to,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            extent(width, height, 1),
        );
        self.queue.submit([encoder.finish()]);
        (to, row)
    }

    /// A picture that is not on the screen.
    pub fn sheet(&self, width: u32, height: u32) -> wgpu::Texture {
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        texture(
            &self.device,
            extent(width, height, 1),
            (self.format, 1),
            usage,
        )
    }
}

/// Bytes of what all parts of the shader share.
const GLOBALS: usize = 4 * 16 * (1 + SHADOWS) + 16 * 11;

fn globals(view: &Mat4, shadows: &[Mat4; SHADOWS], vectors: &[Vec4; 11]) -> Vec<u8> {
    let matrices = std::iter::once(view).chain(shadows);
    let matrices = matrices.flat_map(|it| it.to_cols_array());
    let all = bytes(matrices.chain(vectors.iter().flat_map(|it| it.to_array())));
    debug_assert_eq!(all.len(), GLOBALS);
    all
}
