// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Draws with the graphics card, through the library `wgpu`.
//!
//! `gl.rs` only writes down what has to be drawn (see [`Command`]).  Once per frame, everything goes
//! to the card in one piece, and the card draws it directly in the window.  `raster.rs` can draw the
//! same thing without a card, which is what the recorded games compare.

use crate::graphics::raster::{
    Blend, Command, Far, Frame, Kind, Level, Paint, Point, ResidentState, ResidentVertex, Texture, View,
};
use std::collections::HashMap;
use std::future::Future;
use std::ops::Range;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

/// The colors are used as they are, without converting them.
const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth24PlusStencil8;
/// After this many errors, the others are only more of the same.
const MAX_ERRORS: u32 = 20;

// ---- the window's picture

/// The part of a window that the card draws on.
pub struct Screen {
    surface: wgpu::Surface<'static>,
    size: (usize, usize),
    gpu: Gpu,
}

impl Screen {
    pub fn new(window: impl Into<wgpu::SurfaceTarget<'static>>) -> Result<Screen, String> {
        let instance = instance();
        let surface = instance.create_surface(window).map_err(|e| e.to_string())?;
        let gpu = Gpu::new(&instance, Some(&surface))?;
        Ok(Screen { surface, size: (0, 0), gpu })
    }

    /// TRUE if the card forgot everything, for example because its driver was updated.  Only a new
    /// [`Screen`] helps then.
    pub fn is_lost(&self) -> bool {
        self.gpu.lost.load(Ordering::Relaxed)
    }

    /// Draws a frame and shows it.  Waits for the monitor if the last ones aren't visible yet.
    /// Returns FALSE if there's nothing to see, because the window is minimized.
    pub fn show(&mut self, frame: &Frame) -> bool {
        if frame.size.0 == 0 || frame.size.1 == 0 {
            return false;
        }
        if self.size != frame.size {
            self.resize(frame.size);
        }
        use wgpu::CurrentSurfaceTexture as Current;
        let mut current = self.surface.get_current_texture();
        if matches!(current, Current::Outdated | Current::Lost) {
            self.resize(frame.size);
            current = self.surface.get_current_texture();
        }
        let (Current::Success(picture) | Current::Suboptimal(picture)) = current else { return false };
        self.gpu.draw(frame, &picture.texture.create_view(&Default::default()));
        self.gpu.queue.present(picture);
        true
    }

    fn resize(&mut self, size: (usize, usize)) {
        let configuration = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: COLOR_FORMAT,
            color_space: wgpu::SurfaceColorSpace::default(),
            width: size.0 as u32,
            height: size.1 as u32,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
        };
        self.surface.configure(&self.gpu.device, &configuration);
        self.size = size;
    }
}

// ---- the card

fn instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::DX12,
        flags: wgpu::InstanceFlags::empty(),
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    })
}

/// Waits for an answer.  Those of the card are usually there at once.
fn wait<T>(future: impl Future<Output = T>) -> T {
    let mut future = std::pin::pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(answer) = future.as_mut().poll(&mut context) {
            return answer;
        }
        std::thread::yield_now();
    }
}

/// A graphics card, and everything that's on it.
pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    #[cfg(test)]
    profile_adapter: wgpu::AdapterInfo,
    lost: Arc<AtomicBool>,
    shader: wgpu::ShaderModule,
    image_layout: wgpu::BindGroupLayout,
    settings_layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    pipelines: HashMap<Look, wgpu::RenderPipeline>,
    samplers: HashMap<(bool, Far, [bool; 2]), wgpu::Sampler>,
    /// For what has no texture
    white: wgpu::BindGroup,
    /// By the address of the original, which can't be used for anything else while it's here
    textures: HashMap<*const Texture, (Arc<Texture>, wgpu::BindGroup)>,
    meshes: HashMap<*const Vec<ResidentVertex>, (Arc<Vec<ResidentVertex>>, wgpu::Buffer)>,
    points: wgpu::Buffer,
    settings: Settings,
    depth: Option<((usize, usize), wgpu::TextureView)>,
    list: List,
}

/// What `gpu.wgsl` knows about each mesh, and about each [`View`].  The first settings are for
/// everything that isn't a mesh, and only have the size of the picture.
struct Settings {
    meshes: wgpu::Buffer,
    views: wgpu::Buffer,
    group: wgpu::BindGroup,
}

/// How a pipeline draws.  There's one for each of these that the game uses.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Look {
    shape: Shape,
    blend: Option<Blend>,
    /// If it's behind something, it isn't drawn.  TRUE if it also hides others
    depth: Option<bool>,
    /// If there's a number to skip, and what is added
    stencil: Option<(bool, i8)>,
    color_write: bool,
    cut_out: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Shape {
    /// If only one side is visible: TRUE for the clockwise one
    Triangles {
        visible: Option<bool>,
    },
    Lines,
    /// Something that stays on the card
    Mesh {
        visible: Option<bool>,
    },
}

impl Look {
    fn new(shape: Shape, paint: &Paint) -> Look {
        Look {
            shape,
            blend: paint.blend,
            depth: paint.depth_test.then_some(paint.depth_write),
            stencil: paint.stencil.map(|stencil| (stencil.skip.is_some(), stencil.add.signum())),
            color_write: paint.color_write,
            cut_out: paint.alpha_above.is_some(),
        }
    }
}

impl Gpu {
    /// Takes the fastest card.  Windows can also draw without any, so there's always one.
    fn new(instance: &wgpu::Instance, surface: Option<&wgpu::Surface>) -> Result<Gpu, String> {
        let options = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            ..Default::default()
        };
        let adapter = wait(instance.request_adapter(&options)).map_err(|e| e.to_string())?;
        crate::log!("INFO:     Graphics      == {}", adapter.get_info().name);
        let description = wgpu::DeviceDescriptor::default();
        let (device, queue) = wait(adapter.request_device(&description)).map_err(|e| e.to_string())?;
        let lost = Arc::new(AtomicBool::new(false));
        report_problems(&device, &lost);

        let shader = device.create_shader_module(wgpu::include_wgsl!("gpu.wgsl"));
        let image_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("image"),
            entries: &[
                layout_entry(
                    0,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                layout_entry(
                    1,
                    wgpu::ShaderStages::FRAGMENT,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let settings_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("settings"),
            entries: &[
                (wgpu::BufferBindingType::Uniform, true),
                (wgpu::BufferBindingType::Storage { read_only: true }, false),
            ]
            .map(|(ty, has_dynamic_offset)| {
                let binding = !has_dynamic_offset as u32;
                let ty = wgpu::BindingType::Buffer { ty, has_dynamic_offset, min_binding_size: None };
                layout_entry(binding, wgpu::ShaderStages::VERTEX, ty)
            }),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&image_layout), Some(&settings_layout)],
            immediate_size: 0,
        });
        let mut samplers = HashMap::new();
        let nothing = Texture { levels: vec![Level::new(1, 1, 3, &[255; 3])], ..Texture::default() };
        let white = upload_texture(&device, &queue, &image_layout, &mut samplers, &nothing);
        let points = vertex_buffer(&device, 1 << 20);
        let settings = Settings::new(&device, &settings_layout, 16, 16);
        Ok(Gpu {
            device,
            queue,
            #[cfg(test)]
            profile_adapter: adapter.get_info(),
            lost,
            shader,
            image_layout,
            settings_layout,
            pipeline_layout,
            pipelines: HashMap::new(),
            samplers,
            white,
            textures: HashMap::new(),
            meshes: HashMap::new(),
            points,
            settings,
            depth: None,
            list: List::default(),
        })
    }

    /// One that has nothing to do with a window.
    pub fn without_window() -> Result<Gpu, String> {
        Gpu::new(&instance(), None)
    }
}

/// Problems with the card go to the log.  Without this, they would end the game.
fn report_problems(device: &wgpu::Device, lost: &Arc<AtomicBool>) {
    let errors = AtomicU32::new(0);
    device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
        if errors.fetch_add(1, Ordering::Relaxed) < MAX_ERRORS {
            crate::log!("ERROR:  Graphics card:  {error}");
        }
    }));
    let lost = lost.clone();
    device.set_device_lost_callback(move |reason, message| {
        if reason != wgpu::DeviceLostReason::Destroyed {
            crate::log!("WARNING:  The graphics card was lost...  {message}");
            lost.store(true, Ordering::Relaxed);
        }
    });
}

fn layout_entry(binding: u32, visibility: wgpu::ShaderStages, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility, ty, count: None }
}

fn vertex_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("points"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

// ---- what stays on the card

impl Gpu {
    /// Sends the textures and meshes of a frame that aren't there yet, and throws away the ones that
    /// nobody has anymore.
    fn send_new_things(&mut self, frame: &Frame) {
        self.textures.retain(|_, (original, _)| Arc::strong_count(original) > 1);
        for texture in frame.paints.iter().filter_map(|paint| paint.texture.as_ref()) {
            if !texture.is_empty() && !self.textures.contains_key(&Arc::as_ptr(texture)) {
                let (device, queue) = (&self.device, &self.queue);
                let group = upload_texture(device, queue, &self.image_layout, &mut self.samplers, texture);
                self.textures.insert(Arc::as_ptr(texture), (texture.clone(), group));
            }
        }
        self.meshes.retain(|_, (original, _)| Arc::strong_count(original) > 1);
        for command in frame.commands {
            let Command::ResidentMesh { vertices, .. } = command else { continue };
            self.meshes.entry(Arc::as_ptr(vertices)).or_insert_with(|| {
                let numbers: Vec<_> = vertices.iter().map(mesh_vertex).collect();
                let bytes: &[u8] = bytemuck::cast_slice(&numbers);
                let buffer = vertex_buffer(&self.device, bytes.len() as u64);
                self.queue.write_buffer(&buffer, 0, bytes);
                (vertices.clone(), buffer)
            });
        }
    }

    fn image(&self, paint: &Paint) -> &wgpu::BindGroup {
        let texture = paint.texture.as_ref().and_then(|texture| self.textures.get(&Arc::as_ptr(texture)));
        texture.map_or(&self.white, |(_, group)| group)
    }
}

/// Puts a texture on the card, with the smaller levels if it uses them.
fn upload_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    samplers: &mut HashMap<(bool, Far, [bool; 2]), wgpu::Sampler>,
    texture: &Texture,
) -> wgpu::BindGroup {
    let (w, h) = texture.levels[0].size();
    let size = |level: usize| ((w >> level).max(1), (h >> level).max(1));
    let is_usable = |(i, level): &(usize, &Level)| level.size() == size(*i);
    let wanted = if texture.far == Far::Mipmaps { usize::MAX } else { 1 };
    let levels: Vec<_> = texture.levels.iter().enumerate().take_while(is_usable).take(wanted).collect();
    let image = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (i, level) in levels {
        let (width, height) = size(i);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { mip_level: i as u32, ..image.as_image_copy() },
            bytemuck::cast_slice(level.pixels()),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: None },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
    }
    let key = (texture.smooth, texture.far, texture.clamp);
    let sampler = samplers.entry(key).or_insert_with(|| new_sampler(device, texture));
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&image.create_view(&Default::default())),
            },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(sampler) },
        ],
    })
}

/// How to look at a texture from up close and from far away.
fn new_sampler(device: &wgpu::Device, texture: &Texture) -> wgpu::Sampler {
    use wgpu::{AddressMode, FilterMode, MipmapFilterMode};
    let wrap = |clamp| if clamp { AddressMode::ClampToEdge } else { AddressMode::Repeat };
    device.create_sampler(&wgpu::SamplerDescriptor {
        address_mode_u: wrap(texture.clamp[0]),
        address_mode_v: wrap(texture.clamp[1]),
        mag_filter: if texture.smooth { FilterMode::Linear } else { FilterMode::Nearest },
        min_filter: if texture.far == Far::Rough { FilterMode::Nearest } else { FilterMode::Linear },
        mipmap_filter: if texture.far == Far::Mipmaps { MipmapFilterMode::Linear } else { MipmapFilterMode::Nearest },
        ..Default::default()
    })
}

// ---- the order of a frame

/// The numbers of a [`Point`].
const POINT_ATTRIBUTES: [wgpu::VertexAttribute; 4] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Unorm8x4, 3 => Uint32];
/// The numbers of a [`ResidentVertex`]: place, normal, texture, color and owner.  Only the last one
/// isn't an `f32`.
type MeshNumbers = [u32; 13];
const MESH_ATTRIBUTES: [wgpu::VertexAttribute; 5] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x4, 4 => Uint32];
/// The card wants each of the settings to start at a multiple of 256 bytes.
type SettingsNumbers = [u32; 64];
const SETTINGS_SIZE: u32 = 256;
/// The numbers of a [`View`]: matrix, viewport, depth range, and the alpha it needs.
type ViewNumbers = [f32; 24];

fn mesh_vertex(vertex: &ResidentVertex) -> MeshNumbers {
    let ResidentVertex { xyz: [x, y, z], normal: [i, j, k], uv: [s, t], color: [r, g, b, a], owner } = *vertex;
    let mut numbers = [x, y, z, i, j, k, s, t, r, g, b, a, 0.0].map(f32::to_bits);
    numbers[12] = owner;
    numbers
}

/// In the order of the `View` in `gpu.wgsl`.
fn view_numbers(view: &View) -> ViewNumbers {
    let mut numbers = [0.0; 24];
    numbers[..16].copy_from_slice(&view.matrix);
    numbers[16..20].copy_from_slice(&view.viewport.map(|side| side as f32));
    numbers[20..22].copy_from_slice(&split_depth(view.depth_range).1);
    numbers[22] = view.alpha_above.unwrap_or(-1.0);
    numbers
}

/// Only the card can cut things off exactly at the near end, but changing its depth range between
/// thousands of small things is slow.  So the range of everything in the room is the same for it, and
/// the small differences between the layers are for `gpu.wgsl`.  Gives both ranges.
fn split_depth(range: [f32; 2]) -> ([f32; 2], [f32; 2]) {
    let [near, far] = range.map(|depth| depth.clamp(0.0, 1.0));
    if near >= 0.5 && far == 1.0 {
        ([0.5, 1.0], [(near - 0.5) * 2.0, 1.0])
    } else {
        ([near, far.max(near)], [0.0, 1.0])
    }
}

/// In the order of the `Settings` in `gpu.wgsl`.
fn settings_numbers(size: (usize, usize), mesh: Option<&ResidentState>) -> SettingsNumbers {
    let mut numbers = [0; 64];
    let mut set = |at: usize, values: &[f32]| {
        for (number, value) in numbers[at..].iter_mut().zip(values) {
            *number = value.to_bits();
        }
    };
    set(28, &[size.0 as f32, size.1 as f32]);
    if let Some(state) = mesh {
        let view = view_numbers(&state.view);
        set(0, &view[..20]);
        set(30, &[state.line_size, view[22]]);
        set(34, &view[20..22]);
        numbers[20..28].copy_from_slice(&state.hidden);
        numbers[32] = state.outline as u32;
    }
    numbers
}

/// Something that the card does with one call.
enum Step {
    Clear { color: Option<u32>, depth: bool, stencil: Option<u8> },
    Points { paint: usize, kind: Kind, depth_range: [f32; 2], range: Range<u32> },
    Mesh { paint: usize, visible: Option<bool>, depth_range: [f32; 2], key: *const Vec<ResidentVertex>, settings: u32 },
}

/// Everything that a frame needs.  It keeps its memory for the next one.
#[derive(Default)]
struct List {
    views: Vec<ViewNumbers>,
    settings: Vec<SettingsNumbers>,
    steps: Vec<Step>,
}

impl List {
    fn fill(&mut self, frame: &Frame) {
        self.views.clear();
        self.views.extend(frame.views.iter().map(view_numbers));
        self.steps.clear();
        self.settings.clear();
        self.settings.push(settings_numbers(frame.size, None));
        for command in frame.commands {
            match command {
                Command::SummarizeDepth => {}
                Command::Clear { color, depth, stencil } => {
                    self.steps.push(Step::Clear { color: *color, depth: *depth, stencil: *stencil });
                }
                Command::Shape { paint, view, kind, points } => {
                    let depth_range = split_depth(frame.views[*view as usize].depth_range).0;
                    self.add_points(*paint as usize, *kind, depth_range, points.clone());
                }
                Command::Triangle { .. } | Command::Line { .. } => unreachable!("those are only for drawing in memory"),
                Command::ResidentMesh { paint, state, vertices } => {
                    let paint = *paint as usize;
                    self.steps.push(Step::Mesh {
                        paint,
                        visible: state.visible,
                        depth_range: split_depth(state.view.depth_range).0,
                        key: Arc::as_ptr(vertices),
                        settings: self.settings.len() as u32,
                    });
                    self.settings.push(settings_numbers(frame.size, Some(state)));
                }
            }
        }
    }

    /// Shapes that look the same are drawn together, even if their views are different.
    fn add_points(&mut self, paint: usize, kind: Kind, depth_range: [f32; 2], points: Range<u32>) {
        match self.steps.last_mut() {
            Some(Step::Points { paint: old_paint, kind: old_kind, depth_range: old_depth, range })
                if (*old_paint, *old_kind, *old_depth) == (paint, kind, depth_range) && range.end == points.start =>
            {
                range.end = points.end;
            }
            _ => self.steps.push(Step::Points { paint, kind, depth_range, range: points }),
        }
    }
}

impl Settings {
    /// Has space for this many meshes and views.
    fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, meshes: u64, views: u64) -> Settings {
        let new_buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let meshes = new_buffer("meshes", meshes * SETTINGS_SIZE as u64, wgpu::BufferUsages::UNIFORM);
        let views = new_buffer("views", views * size_of::<ViewNumbers>() as u64, wgpu::BufferUsages::STORAGE);
        let one = wgpu::BufferBinding { buffer: &meshes, offset: 0, size: wgpu::BufferSize::new(SETTINGS_SIZE as u64) };
        let entries = [
            wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::Buffer(one) },
            wgpu::BindGroupEntry { binding: 1, resource: views.as_entire_binding() },
        ];
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout, entries: &entries });
        Settings { meshes, views, group }
    }
}

// ---- drawing

impl Gpu {
    /// Draws a frame on something with the same size.
    fn draw(&mut self, frame: &Frame, picture: &wgpu::TextureView) {
        self.send_new_things(frame);
        let mut list = std::mem::take(&mut self.list);
        list.fill(frame);
        self.send_list(frame.points, &list);
        self.make_pipelines(frame, &list);
        self.make_depth(frame.size);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.draw_list(frame, &list, picture, &mut encoder);
        self.queue.submit([encoder.finish()]);
        self.list = list;
    }

    fn send_list(&mut self, points: &[Point], list: &List) {
        let points: &[u8] = bytemuck::cast_slice(points);
        if self.points.size() < points.len() as u64 {
            self.points = vertex_buffer(&self.device, points.len().next_power_of_two() as u64);
        }
        self.queue.write_buffer(&self.points, 0, points);
        let (meshes, views): (&[u8], &[u8]) = (bytemuck::cast_slice(&list.settings), bytemuck::cast_slice(&list.views));
        if self.settings.meshes.size() < meshes.len() as u64 || self.settings.views.size() < views.len() as u64 {
            let [meshes, views] = [list.settings.len(), list.views.len()].map(|count| count.next_power_of_two() as u64);
            self.settings = Settings::new(&self.device, &self.settings_layout, meshes, views);
        }
        self.queue.write_buffer(&self.settings.meshes, 0, meshes);
        self.queue.write_buffer(&self.settings.views, 0, views);
    }

    fn make_depth(&mut self, size: (usize, usize)) {
        if self.depth.as_ref().is_some_and(|(old, _)| *old == size) {
            return;
        }
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("depth"),
            size: wgpu::Extent3d { width: size.0 as u32, height: size.1 as u32, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.depth = Some((size, texture.create_view(&Default::default())));
    }

    fn make_pipelines(&mut self, frame: &Frame, list: &List) {
        for look in list.steps.iter().filter_map(|step| step.look(frame)) {
            if !self.pipelines.contains_key(&look) {
                self.pipelines.insert(look, self.new_pipeline(look));
            }
        }
    }

    fn draw_list(&self, frame: &Frame, list: &List, picture: &wgpu::TextureView, encoder: &mut wgpu::CommandEncoder) {
        let depth = &self.depth.as_ref().expect("it was made for this frame").1;
        // What was on the picture before is gone
        let mut clear = Step::Clear { color: Some(0xFF000000), depth: true, stencil: None };
        let mut steps = list.steps.iter().peekable();
        if let Some(Step::Clear { color: Some(color), depth: true, stencil }) = steps.peek() {
            clear = Step::Clear { color: Some(*color), depth: true, stencil: *stencil };
            steps.next();
        }
        let mut clear = Some(&clear);
        while let Some(start) = clear.take() {
            let mut pass = Pass::new(self, frame, begin_pass(encoder, picture, depth, start));
            for step in steps.by_ref() {
                if matches!(step, Step::Clear { .. }) {
                    // Only a new pass can do that
                    clear = Some(step);
                    break;
                }
                pass.draw(step);
            }
        }
    }
}

fn begin_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    picture: &wgpu::TextureView,
    depth: &wgpu::TextureView,
    start: &Step,
) -> wgpu::RenderPass<'a> {
    let Step::Clear { color, depth: clear_depth, stencil } = start else { unreachable!("a pass starts by clearing") };
    fn operations<T>(clear: Option<T>) -> wgpu::Operations<T> {
        wgpu::Operations { load: clear.map_or(wgpu::LoadOp::Load, wgpu::LoadOp::Clear), store: wgpu::StoreOp::Store }
    }
    let color = color.map(|color| {
        let [r, g, b, a] = color.to_le_bytes().map(|part| part as f64 / 255.0);
        wgpu::Color { r, g, b, a }
    });
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: picture,
            depth_slice: None,
            resolve_target: None,
            ops: operations(color),
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(operations(clear_depth.then_some(1.0))),
            stencil_ops: Some(operations(stencil.map(u32::from))),
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

impl Step {
    fn look(&self, frame: &Frame) -> Option<Look> {
        match self {
            Step::Clear { .. } => None,
            Step::Points { paint, kind: Kind::Triangles { visible }, .. } => {
                Some(Look::new(Shape::Triangles { visible: *visible }, &frame.paints[*paint]))
            }
            Step::Points { paint, kind: Kind::Lines, .. } => Some(Look::new(Shape::Lines, &frame.paints[*paint])),
            Step::Mesh { paint, visible, .. } => {
                Some(Look::new(Shape::Mesh { visible: *visible }, &frame.paints[*paint]))
            }
        }
    }
}

/// Draws one thing after the other.  It remembers how the last one was, and only changes what's
/// different.
struct Pass<'a> {
    gpu: &'a Gpu,
    frame: &'a Frame<'a>,
    pass: wgpu::RenderPass<'a>,
    look: Option<Look>,
    paint: Option<usize>,
    depth_range: [f32; 2],
    /// Something else than the points of this frame
    mesh: Option<(*const Vec<ResidentVertex>, u32)>,
}

impl<'a> Pass<'a> {
    fn new(gpu: &'a Gpu, frame: &'a Frame<'a>, mut pass: wgpu::RenderPass<'a>) -> Pass<'a> {
        pass.set_vertex_buffer(0, gpu.points.slice(..));
        pass.set_bind_group(1, &gpu.settings.group, &[0]);
        Pass { gpu, frame, pass, look: None, paint: None, depth_range: [0.0, 1.0], mesh: None }
    }

    fn draw(&mut self, step: &Step) {
        let Some(look) = step.look(self.frame) else { return };
        let (number, depth_range, mesh) = match step {
            Step::Points { paint, depth_range, .. } => (*paint, *depth_range, None),
            Step::Mesh { paint, depth_range, key, settings, .. } => (*paint, *depth_range, Some((*key, *settings))),
            Step::Clear { .. } => return,
        };
        let paint = &self.frame.paints[number];
        let Some([left, top, right, bottom]) = visible_area(self.frame, paint) else { return };
        if self.look != Some(look) {
            self.pass.set_pipeline(&self.gpu.pipelines[&look]);
            self.look = Some(look);
        }
        if self.paint != Some(number) {
            self.pass.set_bind_group(0, self.gpu.image(paint), &[]);
            self.pass.set_scissor_rect(left, top, right - left, bottom - top);
            if let Some(skip) = paint.stencil.and_then(|stencil| stencil.skip) {
                self.pass.set_stencil_reference(skip as u32);
            }
            self.paint = Some(number);
        }
        if self.depth_range != depth_range {
            let (w, h) = self.frame.size;
            let [near, far] = depth_range;
            self.pass.set_viewport(0.0, 0.0, w as f32, h as f32, near, far);
            self.depth_range = depth_range;
        }
        if self.mesh != mesh {
            let (buffer, settings) = match mesh {
                Some((key, settings)) => (&self.gpu.meshes[&key].1, settings),
                None => (&self.gpu.points, 0),
            };
            self.pass.set_vertex_buffer(0, buffer.slice(..));
            self.pass.set_bind_group(1, &self.gpu.settings.group, &[settings * SETTINGS_SIZE]);
            self.mesh = mesh;
        }
        let range = match step {
            Step::Points { range, .. } => range.clone(),
            _ => mesh.map_or(0..0, |(key, _)| 0..self.gpu.meshes[&key].0.len() as u32),
        };
        self.pass.draw(range, 0..1);
    }
}

/// The part of a paint's area that's on the picture: left, top, right, bottom.
fn visible_area(frame: &Frame, paint: &Paint) -> Option<[u32; 4]> {
    let (w, h) = (frame.size.0 as i32, frame.size.1 as i32);
    let [left, top, right, bottom] = paint.area;
    let area = [left.clamp(0, w), top.clamp(0, h), right.clamp(0, w), bottom.clamp(0, h)];
    (area[0] < area[2] && area[1] < area[3]).then(|| area.map(|edge| edge as u32))
}

// ---- pipelines

impl Gpu {
    fn new_pipeline(&self, look: Look) -> wgpu::RenderPipeline {
        let is_mesh = matches!(look.shape, Shape::Mesh { .. });
        let (size, attributes): (usize, &[_]) = match is_mesh {
            true => (size_of::<MeshNumbers>(), &MESH_ATTRIBUTES),
            false => (size_of::<Point>(), &POINT_ATTRIBUTES),
        };
        let visible = match look.shape {
            Shape::Triangles { visible } | Shape::Mesh { visible } => visible,
            Shape::Lines => None,
        };
        self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&self.pipeline_layout),
            vertex: wgpu::VertexState {
                module: &self.shader,
                entry_point: Some(if is_mesh { "mesh" } else { "shape" }),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes,
                })],
            },
            primitive: wgpu::PrimitiveState {
                topology: match look.shape {
                    Shape::Lines => wgpu::PrimitiveTopology::LineList,
                    _ => wgpu::PrimitiveTopology::TriangleList,
                },
                front_face: if visible == Some(true) { wgpu::FrontFace::Cw } else { wgpu::FrontFace::Ccw },
                cull_mode: visible.map(|_| wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(look.depth == Some(true)),
                depth_compare: Some(match look.depth {
                    Some(_) => wgpu::CompareFunction::LessEqual,
                    None => wgpu::CompareFunction::Always,
                }),
                stencil: stencil_state(look.stencil),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &self.shader,
                entry_point: Some(if look.cut_out { "cut_out" } else { "solid" }),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: COLOR_FORMAT,
                    blend: look.blend.map(blend_state),
                    write_mask: if look.color_write { wgpu::ColorWrites::ALL } else { wgpu::ColorWrites::empty() },
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

fn stencil_state(stencil: Option<(bool, i8)>) -> wgpu::StencilState {
    use wgpu::{CompareFunction, StencilOperation};
    let Some((skips, add)) = stencil else { return Default::default() };
    let face = wgpu::StencilFaceState {
        compare: if skips { CompareFunction::NotEqual } else { CompareFunction::Always },
        fail_op: StencilOperation::Keep,
        depth_fail_op: StencilOperation::Keep,
        pass_op: match add {
            1 => StencilOperation::IncrementClamp,
            -1 => StencilOperation::DecrementClamp,
            _ => StencilOperation::Keep,
        },
    };
    wgpu::StencilState { front: face, back: face, read_mask: 255, write_mask: 255 }
}

fn blend_state(blend: Blend) -> wgpu::BlendState {
    let color = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::SrcAlpha,
        dst_factor: match blend {
            Blend::Mix => wgpu::BlendFactor::OneMinusSrcAlpha,
            Blend::Add => wgpu::BlendFactor::One,
        },
        operation: wgpu::BlendOperation::Add,
    };
    wgpu::BlendState { color, alpha: wgpu::BlendComponent::OVER }
}


// Diagnostic-only access to the actual adapter and submission counts.
// The normal renderer and its fresh offscreen capture are unchanged.
#[cfg(test)]
pub(super) struct ProfileFrame {
    pub commands: usize,
    pub paints: usize,
    pub corners: usize,
    pub steps: usize,
    pub resident_commands: usize,
    pub resident_vertices: usize,
}

#[cfg(test)]
impl Gpu {
    pub(super) fn profile_adapter(&self) -> &wgpu::AdapterInfo {
        &self.profile_adapter
    }

    pub(super) fn profile_counts(&self, frame: &Frame) -> ProfileFrame {
        let mut resident_commands = 0;
        let mut resident_vertices = 0;
        for command in frame.commands {
            if let Command::ResidentMesh { vertices, .. } = command {
                resident_commands += 1;
                resident_vertices += vertices.len();
            }
        }
        ProfileFrame {
            commands: frame.commands.len(),
            paints: frame.paints.len(),
            // Keep the historic CSV column; it now measures submitted world-space points.
            corners: frame.points.len(),
            steps: self.list.steps.len(),
            resident_commands,
            resident_vertices,
        }
    }

    /// Exactly the same format and usage as draw_unseen, but allocated once
    /// for the benchmark rather than each frame. Keep the texture and its
    /// view alive to resemble a preallocated swapchain image.
    pub(super) fn profile_color_target(&self, size: (usize, usize)) -> (wgpu::Texture, wgpu::TextureView) {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("profile reused picture"),
            size: wgpu::Extent3d { width: size.0 as u32, height: size.1 as u32, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COLOR_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        (texture, view)
    }

    pub(super) fn profile_draw_reused(&mut self, frame: &Frame, texture: &wgpu::Texture, view: &wgpu::TextureView) {
        assert_eq!(frame.size, (texture.width() as usize, texture.height() as usize));
        self.draw(frame, view);
    }
}

// ---- without a window

impl Gpu {
    /// Draws a frame where nobody sees it.
    pub fn draw_unseen(&mut self, frame: &Frame) -> wgpu::Texture {
        let (w, h) = (frame.size.0 as u32, frame.size.1 as u32);
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COLOR_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.draw(frame, &texture.create_view(&Default::default()));
        texture
    }

    /// Waits until the card is done with everything.
    pub fn wait(&self) {
        self.device.poll(wgpu::PollType::wait_indefinitely()).expect("the card doesn't answer");
    }

    /// Draws a frame, and gives its colors from top to bottom, with red in the lowest byte.  It's slow,
    /// because the picture has to come back from the card.
    pub fn picture(&mut self, frame: &Frame) -> Vec<u32> {
        let texture = self.draw_unseen(frame);
        let (w, h) = (texture.width(), texture.height());

        // Each row has to start at a multiple of 256 bytes
        let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("picture"),
            size: (row * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None };
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &buffer, layout },
            texture.size(),
        );
        self.queue.submit([encoder.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |result| result.expect("the picture can't be read"));
        self.wait();
        let bytes = buffer.slice(..).get_mapped_range().expect("it was just mapped").to_vec();
        let rows = bytes.chunks_exact(row as usize).flat_map(|row| row[..w as usize * 4].as_chunks::<4>().0);
        rows.map(|[b, g, r, a]| u32::from_le_bytes([*r, *g, *b, *a])).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::gl;
    use crate::playtest::drawing;

    const SIZE: i32 = 128;

    /// Draws the same thing with the card and in memory, starting with a black picture that goes from
    /// 0 to [`SIZE`], with y up.
    fn both(card: &mut Gpu, draw: impl Fn()) -> [Vec<u32>; 2] {
        gl::skip(false);
        gl::resize(SIZE as u32, SIZE as u32);
        gl::viewport(0, 0, SIZE, SIZE);
        gl::matrix_mode(gl::PROJECTION);
        gl::load_identity();
        gl::ortho(0.0, SIZE as f64, 0.0, SIZE as f64, -1.0, 1.0);
        gl::matrix_mode(gl::MODELVIEW);
        gl::load_identity();
        gl::depth_range(0.0, 1.0);
        for setting in [gl::BLEND, gl::TEXTURE_2D, gl::CULL_FACE, gl::DEPTH_TEST, gl::STENCIL_TEST, gl::ALPHA_TEST] {
            gl::disable(setting);
        }
        gl::color4ub(255, 255, 255, 255);
        gl::clear_color(0.0, 0.0, 0.0, 1.0);
        gl::clear_stencil(0);
        gl::clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT | gl::STENCIL_BUFFER_BIT);
        draw();
        let from_card = gl::frame(|frame| card.picture(frame)).unwrap();
        let mut from_memory = vec![];
        gl::show::<()>(|_, colors| {
            from_memory.extend_from_slice(colors);
            Ok(())
        })
        .unwrap();
        [from_card, from_memory]
    }

    /// The colors may be off by one, because both round in different ways.
    fn assert_same(what: &str, [card, memory]: &[Vec<u32>; 2]) {
        assert!(memory.iter().any(|color| *color != memory[0]), "{what}: there's nothing to see");
        for (i, (card, memory)) in card.iter().zip(memory).enumerate() {
            let [a, b] = [card, memory].map(|color| color.to_le_bytes());
            let place = [i % SIZE as usize, i / SIZE as usize];
            assert!((0..3).all(|i| a[i].abs_diff(b[i]) <= 1), "{what} at {place:?}: {a:?} on the card, but {b:?}");
        }
    }

    fn square(from: f32, to: f32, z: f32) {
        gl::begin(gl::QUADS);
        for (x, y) in [(from, from), (to, from), (to, to), (from, to)] {
            gl::tex_coord2f((x - from) / (to - from), (y - from) / (to - from));
            gl::vertex3f(x, y, z);
        }
        gl::end();
    }

    /// A texture of 4 by 4 texels, whose columns are more and more transparent.
    fn texture(near: u32, far: u32) {
        gl::bind_texture(gl::TEXTURE_2D, gl::gen_texture());
        gl::tex_parameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, near as i32);
        gl::tex_parameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, far as i32);
        let texel = |i: u8| [i * 16, 255 - i * 16, i % 3 * 100, 255 - i % 4 * 80];
        gl::tex_image(0, 4, 4, 4, &(0..16).flat_map(texel).collect::<Vec<u8>>());
        gl::enable(gl::TEXTURE_2D);
    }

    #[test]
    fn the_card_draws_the_same_as_the_memory() {
        let mut card = Gpu::without_window().unwrap();
        let shapes: [(&str, fn()); 9] = [
            ("the nearest thing is visible", || {
                gl::enable(gl::DEPTH_TEST);
                gl::color3ub(100, 20, 3);
                square(20.0, 80.0, 0.5);
                gl::color3ub(200, 30, 40);
                square(0.0, 100.0, 0.0);
            }),
            ("what's turned away isn't visible", || {
                gl::enable(gl::CULL_FACE);
                gl::front_face(gl::CCW);
                square(10.0, 40.0, 0.0);
                gl::front_face(gl::CW);
                square(60.0, 90.0, 0.0);
            }),
            ("colors are mixed and added", || {
                gl::color4ub(200, 100, 50, 255);
                square(0.0, 80.0, 0.0);
                gl::enable(gl::BLEND);
                gl::blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
                gl::color4ub(20, 200, 250, 100);
                square(40.0, 100.0, 0.0);
                gl::blend_func(gl::SRC_ALPHA, gl::ONE);
                gl::color4ub(90, 90, 90, 200);
                square(60.0, 120.0, 0.0);
            }),
            ("a color between other colors", || {
                gl::begin(gl::TRIANGLES);
                for (x, y, color) in [(3.0, 5.0, [255, 0, 0]), (120.0, 20.0, [0, 255, 0]), (50.0, 125.0, [0, 0, 255])] {
                    gl::color3ub(color[0], color[1], color[2]);
                    gl::vertex2f(x, y);
                }
                gl::end();
            }),
            ("shadows darken only once", || {
                gl::enable(gl::STENCIL_TEST);
                gl::color_mask(false, false, false, false);
                gl::stencil_op(gl::KEEP, gl::KEEP, gl::INCR);
                gl::stencil_func(gl::ALWAYS, 0, 255);
                square(10.0, 60.0, 0.0);
                square(40.0, 90.0, 0.0);
                gl::stencil_op(gl::KEEP, gl::KEEP, gl::DECR);
                square(45.0, 55.0, 0.0);
                square(45.0, 55.0, 0.0);
                gl::color_mask(true, true, true, true);
                gl::stencil_op(gl::KEEP, gl::KEEP, gl::KEEP);
                gl::stencil_func(gl::NOTEQUAL, 0, 255);
                square(0.0, 100.0, 0.0);
            }),
            ("only a part of the picture", || {
                gl::viewport(20, 30, 50, 60);
                square(-50.0, 300.0, 0.0);
                gl::viewport(0, 0, SIZE, SIZE);
            }),
            ("rough textures without their transparent parts", || {
                gl::enable(gl::ALPHA_TEST);
                gl::alpha_func(gl::GREATER, 0.5);
                texture(gl::NEAREST, gl::NEAREST);
                square(0.0, 128.0, 0.0);
            }),
            ("smooth textures", || {
                texture(gl::LINEAR, gl::LINEAR);
                square(0.0, 128.0, 0.0);
            }),
            ("a new depth in the middle", || {
                gl::enable(gl::DEPTH_TEST);
                gl::color3ub(9, 200, 30);
                square(20.0, 80.0, 0.5);
                gl::clear(gl::DEPTH_BUFFER_BIT);
                gl::color3ub(200, 30, 40);
                square(50.0, 100.0, 0.0);
            }),
        ];
        for (what, draw) in shapes {
            assert_same(what, &both(&mut card, draw));
        }
    }

    #[test]
    fn floors_look_the_same_far_away() {
        let mut card = Gpu::without_window().unwrap();
        let picture = |card: &mut Gpu, far| {
            both(card, || {
                gl::matrix_mode(gl::PROJECTION);
                gl::load_identity();
                gl::frustum(-1.0, 1.0, -1.0, 1.0, 1.0, 1000.0);
                texture(gl::LINEAR, far);
                for (level, size) in [(1, 2), (2, 1)] {
                    let gray = [90u8, 160][level as usize - 1];
                    gl::tex_image(level, 3, size, size, &vec![gray; (size * size * 3) as usize]);
                }
                gl::begin(gl::QUADS);
                // It goes on behind the camera
                for (x, z) in [(-900.0, 100.0), (900.0, 100.0), (900.0, -900.0), (-900.0, -900.0)] {
                    gl::tex_coord2f(x / 20.0, z / 20.0);
                    gl::vertex3f(x, -10.0, z);
                }
                gl::end();
            })
        };
        // Cards have their own way to choose between the levels, and to round
        let [mipmaps, only_one] = [gl::LINEAR_MIPMAP_LINEAR, gl::LINEAR].map(|far| picture(&mut card, far));
        let [average, percent] = drawing::difference(&mipmaps[0], &mipmaps[1]);
        assert!(average < 1.0 && percent < 3.0, "mipmaps: {average:.2} of 255, {percent:.2}%");
        let [average, percent] = drawing::difference(&only_one[0], &only_one[1]);
        assert!(average < 1.0 && percent < 3.0, "without them: {average:.2} of 255, {percent:.2}%");
        let [average, _] = drawing::difference(&mipmaps[0], &only_one[0]);
        assert!(average > 4.0, "the smaller levels aren't used: {average:.2}");
    }

    fn mesh(offset: f32) -> Arc<Vec<ResidentVertex>> {
        let corners = [[10.0, 10.0], [50.0, 10.0], [30.0, 55.0], [70.0, 10.0], [110.0, 10.0], [90.0, 55.0]];
        let corner = |(i, [x, y]): (usize, [f32; 2])| ResidentVertex {
            xyz: [x + offset, y, 0.0],
            normal: [0.0, 1.0, 0.0],
            uv: [0.0; 2],
            color: if i < 3 { [1.0, 0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0, 1.0] },
            // In different words of the list of hidden ones
            owner: if i < 3 { 1 } else { 200 },
        };
        Arc::new(corners.into_iter().enumerate().map(corner).collect())
    }

    #[test]
    fn meshes_stay_on_the_card_as_long_as_somebody_has_them() {
        let mut card = Gpu::without_window().unwrap();
        let draw = |card: &mut Gpu, mesh: &Arc<Vec<ResidentVertex>>, hidden, outline| {
            both(card, || {
                gl::enable(gl::DEPTH_TEST);
                gl::depth_range(0.5005, 1.0);
                if outline {
                    gl::clear_color(0.5, 0.5, 0.5, 1.0);
                    gl::clear(gl::COLOR_BUFFER_BIT);
                }
                gl::resident_triangles(mesh.clone(), hidden, 3.0, outline, false);
            })
        };
        let first = mesh(0.0);
        let mut second_hidden = [0; 8];
        second_hidden[200 / 32] = 1 << (200 % 32);
        for (hidden, outline) in
            [([0; 8], false), ([2, 0, 0, 0, 0, 0, 0, 0], false), (second_hidden, false), ([0; 8], true)]
        {
            assert_same(&format!("{hidden:?} {outline}"), &draw(&mut card, &first, hidden, outline));
            assert_eq!(card.meshes.len(), 1);
        }
        gl::skip(false);
        drop(first);
        let second = mesh(1.0);
        assert_same("another one", &draw(&mut card, &second, [0; 8], false));
        assert_eq!(card.meshes.keys().collect::<Vec<_>>(), [&Arc::as_ptr(&second)]);
        drop(second);
        both(&mut card, || gl::resident_triangles(Arc::default(), [0; 8], 0.0, false, false));
        assert!(card.meshes.is_empty(), "there's nothing to send");
    }

    #[test]
    fn meshes_behind_the_camera_and_in_a_corner_of_the_screen() {
        let mut card = Gpu::without_window().unwrap();
        for viewport in [[0, 0, SIZE, SIZE], [30, 10, 70, 90]] {
            let pictures = both(&mut card, || {
                let [x, y, w, h] = viewport;
                gl::viewport(x, y, w, h);
                gl::matrix_mode(gl::PROJECTION);
                gl::load_identity();
                gl::frustum(-1.0, 1.0, -1.0, 1.0, 1.0, 1000.0);
                gl::enable(gl::DEPTH_TEST);
                let floor = [
                    [-900.0, 100.0],
                    [900.0, 100.0],
                    [900.0, -900.0],
                    [-900.0, 100.0],
                    [900.0, -900.0],
                    [-900.0, -900.0],
                ];
                let corner = |[x, z]: [f32; 2]| ResidentVertex {
                    xyz: [x, -10.0, z],
                    normal: [0.0; 3],
                    uv: [0.0; 2],
                    color: [0.8, 0.4, 0.2, 1.0],
                    owner: 0,
                };
                let floor = Arc::new(floor.map(corner).to_vec());
                gl::resident_triangles(floor, [0; 8], 0.0, false, false);
            });
            assert_same(&format!("{viewport:?}"), &pictures);
        }
    }
}
