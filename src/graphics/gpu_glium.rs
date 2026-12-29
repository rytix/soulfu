// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Native draw commands replayed through Glium's safe OpenGL interface.
//! No changes to the existing platform or software renderer are required.

use super::{Blend, Canvas, Command, Corner, Far, Paint, ResidentState, ResidentVertex, Texture, GRID};
use glium::backend::glutin::Display;
use glium::draw_parameters::{BlendingFunction, LinearBlendingFactor, Stencil, StencilOperation, StencilTest};
use glium::framebuffer::{DepthStencilRenderBuffer, SimpleFrameBuffer};
use glium::glutin::surface::WindowSurface;
use glium::index::{NoIndices, PrimitiveType};
use glium::texture::{DepthStencilFormat, MipmapsOption, RawImage2d, Texture2d, UncompressedFloatFormat};
use glium::uniforms::{MagnifySamplerFilter, MinifySamplerFilter, Sampler, SamplerBehavior, SamplerWrapFunction};
use glium::{implement_vertex, uniform, Depth, DepthTest, DrawParameters, Program, Rect, Surface, VertexBuffer};
use std::{collections::HashMap, ops::Range, sync::Arc};

const VERTEX: &str = "#version 330 core
in vec4 clip;
in vec2 uv;
in vec4 color;
in float cutoff;
out vec2 vertex_uv;
out vec4 vertex_color;
flat out float alpha_cutoff;
void main() {
    gl_Position=clip;
    vertex_uv=uv;
    vertex_color=color;
    alpha_cutoff=cutoff;
}";
const RESIDENT_VERTEX: &str = "#version 330 core
in vec3 xyz;
in vec3 normal;
in vec2 uv;
in vec4 color;
in uint owner;
uniform mat4 transform;
uniform vec4 viewport;
uniform vec2 image_size;
uniform float window_height;
uniform float grid_factor;
uniform float grid;
uniform float cutoff;
uniform float line_size;
uniform bool outline;
uniform uvec4 hidden0;
uniform uvec4 hidden1;
out vec2 vertex_uv;
out vec4 vertex_color;
flat out float alpha_cutoff;
void main() {
    uint mask=owner<128u?hidden0[owner>>5u]:hidden1[(owner-128u)>>5u];
    vertex_uv=uv;
    vec4 shade=outline?vec4(0.0,0.0,0.0,1.0):color;
    vertex_color=shade;
    alpha_cutoff=cutoff;
    if((mask & (1u << (owner & 31u)))!=0u) {
        gl_Position=vec4(2.0,2.0,2.0,1.0);
        return;
    }
    vec4 clip=transform*vec4(outline?xyz+normal*line_size:xyz,1.0);
    if(clip.w<=0.000001 || abs(clip.z)>clip.w) {
        gl_Position=clip;
        return;
    }
    float over_w=1.0/clip.w;
    float x=floor((viewport.x+(clip.x*over_w+1.0)*0.5*viewport.z)*grid_factor+0.5)/grid;
    float y=floor((window_height-viewport.y-(clip.y*over_w+1.0)*0.5*viewport.w)*grid_factor+0.5)/grid;
    float w=1.0/over_w;
    gl_Position=vec4((2.0*x/image_size.x-1.0)*w,(1.0-2.0*y/image_size.y)*w,(clip.z*over_w)*w,w);
    vertex_uv=(uv*over_w)*w;
    vertex_color=(shade*over_w)*w;
}";
const FRAGMENT: &str = "#version 330 core
uniform sampler2D image;
in vec2 vertex_uv;
in vec4 vertex_color;
flat in float alpha_cutoff;
out vec4 pixel;
void main(){
    vec4 color=texture(image,vertex_uv)*clamp(vertex_color,0.0,1.0);
    if(color.a<=alpha_cutoff) discard;
    pixel=color;
}";

#[derive(Clone, Copy)]
struct Vertex {
    clip: [f32; 4],
    uv: [f32; 2],
    color: [f32; 4],
    cutoff: f32,
}
implement_vertex!(Vertex, clip, uv, color, cutoff);
implement_vertex!(ResidentVertex, xyz, normal, uv, color, owner);

enum Draw {
    Indexed { paint: u32, indices: Range<usize> },
    Clear { color: Option<u32>, depth: bool, stencil: Option<u8> },
    Batch { paint: u32, line: bool, vertices: Range<usize> },
    Resident { paint: u32, state: ResidentState, key: usize },
}

pub(crate) struct GpuRenderer {
    color: Texture2d,
    depth: DepthStencilRenderBuffer,
    program: Program,
    resident_program: Program,
    resident_buffers: HashMap<usize, (Arc<Vec<ResidentVertex>>, VertexBuffer<ResidentVertex>)>,
    white: Texture2d,
    textures: HashMap<usize, (Arc<Texture>, Texture2d)>,
    buffer: Option<VertexBuffer<Vertex>>,
    index_buffer: Option<glium::IndexBuffer<u32>>,
    scratch_indices: Vec<u32>,
    resolution: (usize, usize),
    readback: Option<glium::texture::pixel_buffer::PixelBuffer<(u8, u8, u8, u8)>>,
    reuse_gpu_scratch: bool,
    scratch_vertices: Vec<Vertex>,
    scratch_draws: Vec<Draw>,
}

impl GpuRenderer {
    fn new(display: &Display<WindowSurface>, w: usize, h: usize) -> Result<Self, String> {
        let color = Texture2d::empty_with_format(
            display,
            UncompressedFloatFormat::U8U8U8U8,
            MipmapsOption::NoMipmap,
            w as u32,
            h as u32,
        )
        .map_err(|e| e.to_string())?;
        let depth = DepthStencilRenderBuffer::new(display, DepthStencilFormat::I24I8, w as u32, h as u32)
            .map_err(|e| e.to_string())?;
        // Fresh targets have unspecified contents, even for a loading screen.
        SimpleFrameBuffer::with_depth_stencil_buffer(display, &color, &depth).map_err(|e| e.to_string())?.clear(
            None,
            Some((0.0, 0.0, 0.0, 1.0)),
            false,
            Some(1.0),
            Some(0),
        );
        let program = Program::from_source(display, VERTEX, FRAGMENT, None).map_err(|e| e.to_string())?;
        let resident_program =
            Program::from_source(display, RESIDENT_VERTEX, FRAGMENT, None).map_err(|e| e.to_string())?;
        let white = Texture2d::with_format(
            display,
            RawImage2d::from_raw_rgba(vec![255u8; 4], (1, 1)),
            UncompressedFloatFormat::U8U8U8U8,
            MipmapsOption::NoMipmap,
        )
        .map_err(|e| e.to_string())?;
        let reuse_gpu_scratch = true;
        let readback = reuse_gpu_scratch.then(|| glium::texture::pixel_buffer::PixelBuffer::new_empty(display, w * h));
        Ok(Self {
            color,
            depth,
            program,
            resident_program,
            resident_buffers: HashMap::new(),
            white,
            textures: HashMap::new(),
            buffer: None,
            index_buffer: None,
            scratch_indices: Vec::new(),
            resolution: (w, h),
            readback,
            reuse_gpu_scratch,
            scratch_vertices: vec![],
            scratch_draws: vec![],
        })
    }

    fn prepare_textures(&mut self, display: &Display<WindowSurface>, paints: &[Paint]) -> Result<(), String> {
        self.textures.retain(|_, (source, _)| Arc::strong_count(source) > 1);
        for source in paints
            .iter()
            .filter_map(|p| p.texture.as_ref())
            .filter(|t| t.levels.first().is_some_and(|l| !l.pixels.is_empty()))
        {
            let key = Arc::as_ptr(source) as usize;
            if self.textures.contains_key(&key) {
                continue;
            }
            let level = &source.levels[0];
            let pixels = level.pixels.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<u8>>();
            let texture = Texture2d::with_format(
                display,
                RawImage2d::from_raw_rgba(pixels, (level.w as u32, level.h as u32)),
                UncompressedFloatFormat::U8U8U8U8,
                MipmapsOption::NoMipmap,
            )
            .map_err(|e| e.to_string())?;
            self.textures.insert(key, (source.clone(), texture));
        }
        Ok(())
    }

    pub(crate) fn render(
        &mut self,
        display: &Display<WindowSurface>,
        frame: &GpuFrame,
    ) -> Result<(usize, usize), String> {
        let picture = frame;
        let (w, h) = self.resolution;
        if (picture.width, picture.height) != (w, h) {
            return Err("GPU target size changed".into());
        }
        self.prepare_textures(display, &picture.paints)?;
        self.resident_buffers.retain(|_, (source, _)| Arc::strong_count(source) > 1);
        for command in &picture.commands {
            if let Command::ResidentMesh { vertices, .. } = command {
                let key = Arc::as_ptr(vertices) as usize;
                if let std::collections::hash_map::Entry::Vacant(entry) = self.resident_buffers.entry(key) {
                    let buffer = VertexBuffer::immutable(display, vertices.as_slice()).map_err(|e| e.to_string())?;
                    entry.insert((vertices.clone(), buffer));
                }
            }
        }
        let mut vertices = std::mem::take(&mut self.scratch_vertices);
        let mut indices = std::mem::take(&mut self.scratch_indices);
        let mut draws = std::mem::take(&mut self.scratch_draws);
        for command in &picture.commands {
            let (paint, line, corners): (u32, bool, &[Corner]) = match command {
                Command::SummarizeDepth => continue,
                Command::Indexed { paint, mesh } => {
                    let offset = u32::try_from(vertices.len()).map_err(|_| "vertex offset overflow")?;
                    let cutoff = picture.paints[*paint as usize].alpha_above.unwrap_or(-1.0);
                    for corner in &mesh.corners {
                        vertices.push(to_vertex(*corner, w, h, cutoff)?);
                    }
                    if vertices.len() > u32::MAX as usize {
                        return Err("vertex range overflow".into());
                    }
                    let first = indices.len();
                    indices.extend(mesh.indices.iter().map(|i| offset + i));
                    match draws.last_mut() {
                        Some(Draw::Indexed { paint: prior, indices: range }) if prior == paint => {
                            range.end = indices.len()
                        }
                        _ => draws.push(Draw::Indexed { paint: *paint, indices: first..indices.len() }),
                    }
                    continue;
                }
                Command::Clear { color, depth, stencil } => {
                    draws.push(Draw::Clear { color: *color, depth: *depth, stencil: *stencil });
                    continue;
                }
                Command::ResidentMesh { paint, state, vertices: resident } => {
                    draws.push(Draw::Resident { paint: *paint, state: *state, key: Arc::as_ptr(resident) as usize });
                    continue;
                }
                Command::Triangle { paint, corners } => (*paint, false, corners),
                Command::Line { paint, ends } => (*paint, true, ends),
            };
            let first = vertices.len();
            let cutoff = picture.paints[paint as usize].alpha_above.unwrap_or(-1.0);
            for corner in corners {
                vertices.push(to_vertex(*corner, w, h, cutoff)?);
            }
            let last = vertices.len();
            match draws.last_mut() {
                Some(Draw::Batch { paint: previous, line: was_line, vertices: range })
                    if *previous == paint && *was_line == line =>
                {
                    range.end = last
                }
                _ => draws.push(Draw::Batch { paint, line, vertices: first..last }),
            }
        }
        if self.buffer.as_ref().is_none_or(|b| b.len() < vertices.len()) {
            self.buffer = Some(
                VertexBuffer::empty_dynamic(display, vertices.len().max(1).next_power_of_two())
                    .map_err(|e| e.to_string())?,
            );
        }
        let vertex_buffer = self.buffer.as_ref().expect("vertex buffer allocated");
        if !vertices.is_empty() {
            vertex_buffer.slice(..vertices.len()).ok_or("invalid vertex range")?.write(&vertices);
        }
        if !indices.is_empty() {
            if self.index_buffer.as_ref().is_none_or(|b| b.len() < indices.len()) {
                self.index_buffer = Some(
                    glium::IndexBuffer::empty_dynamic(
                        display,
                        PrimitiveType::TrianglesList,
                        indices.len().next_power_of_two(),
                    )
                    .map_err(|e| e.to_string())?,
                );
            }
            let buffer = self.index_buffer.as_ref().ok_or("missing index buffer")?;
            buffer.slice(..indices.len()).ok_or("invalid index range")?.write(&indices);
        }
        let mut target = SimpleFrameBuffer::with_depth_stencil_buffer(display, &self.color, &self.depth)
            .map_err(|e| e.to_string())?;
        let mut batches = 0;
        for draw in draws.drain(..) {
            let indexed = matches!(&draw, Draw::Indexed { .. });
            let line = matches!(&draw, Draw::Batch { line: true, .. });
            match draw {
                Draw::Clear { color, depth, stencil } => {
                    let color = color.map(|c| {
                        let [r, g, b, a] = c.to_le_bytes().map(|v| f32::from(v) / 255.0);
                        (r, g, b, a)
                    });
                    target.clear(None, color, false, depth.then_some(1.0), stencil.map(i32::from));
                }
                Draw::Resident { paint, state, key } => {
                    let paint = &picture.paints[paint as usize];
                    let [left, top, right, bottom] = paint.area;
                    let (left, right) = (left.clamp(0, w as i32), right.clamp(0, w as i32));
                    let (top, bottom) = (top.clamp(0, h as i32), bottom.clamp(0, h as i32));
                    if left >= right || top >= bottom {
                        continue;
                    }
                    let mut params = draw_parameters(
                        paint,
                        Rect {
                            left: left as u32,
                            bottom: h as u32 - bottom as u32,
                            width: (right - left) as u32,
                            height: (bottom - top) as u32,
                        },
                    );
                    let r = state.raster;
                    params.depth.range = (r.depth_range[0].clamp(0.0, 1.0), r.depth_range[1].clamp(0.0, 1.0));
                    if r.cull_on {
                        params.backface_culling = if r.clockwise {
                            glium::BackfaceCullingMode::CullCounterClockwise
                        } else {
                            glium::BackfaceCullingMode::CullClockwise
                        };
                    }
                    let transform: [[f32; 4]; 4] =
                        std::array::from_fn(|i| std::array::from_fn(|j| state.matrix[i * 4 + j]));
                    let hidden0: [u32; 4] = state.hidden[..4].try_into().unwrap();
                    let hidden1: [u32; 4] = state.hidden[4..].try_into().unwrap();
                    let sampler = self.sampler(paint);
                    let buffer = &self.resident_buffers[&key].1;
                    target.draw(buffer,NoIndices(PrimitiveType::TrianglesList),&self.resident_program,
                        &uniform! {image:sampler,transform:transform,viewport:r.viewport,image_size:[w as f32,h as f32],
                            window_height:r.window_height,grid_factor:(GRID/r.zoom) as f32,grid:GRID as f32,
                            hidden0:hidden0,hidden1:hidden1,line_size:state.line_size,outline:state.outline,cutoff:paint.alpha_above.unwrap_or(-1.0)},&params).map_err(|e|e.to_string())?;
                    batches += 1;
                }
                Draw::Indexed { paint, indices: vertices } | Draw::Batch { paint, vertices, .. } => {
                    let paint = &picture.paints[paint as usize];
                    let [left, top, right, bottom] = paint.area;
                    let (left, right) = (left.clamp(0, w as i32), right.clamp(0, w as i32));
                    let (top, bottom) = (top.clamp(0, h as i32), bottom.clamp(0, h as i32));
                    if left >= right || top >= bottom {
                        continue;
                    }
                    let params = draw_parameters(
                        paint,
                        Rect {
                            left: left as u32,
                            bottom: h as u32 - bottom as u32,
                            width: (right - left) as u32,
                            height: (bottom - top) as u32,
                        },
                    );
                    let sampler = self.sampler(paint);
                    if indexed {
                        let slice =
                            self.index_buffer.as_ref().and_then(|b| b.slice(vertices)).ok_or("invalid index slice")?;
                        target
                            .draw(vertex_buffer, &slice, &self.program, &uniform! {image:sampler}, &params)
                            .map_err(|e| e.to_string())?;
                        batches += 1;
                        continue;
                    }
                    let range = vertex_buffer.slice(vertices).ok_or("invalid batch range")?;
                    let primitive =
                        NoIndices(if line { PrimitiveType::LinesList } else { PrimitiveType::TrianglesList });
                    target
                        .draw(range, primitive, &self.program, &uniform! {image:sampler}, &params)
                        .map_err(|e| e.to_string())?;
                    batches += 1;
                }
            }
        }
        let count = vertices.len();
        if self.reuse_gpu_scratch {
            indices.clear();
            self.scratch_indices = indices;
            vertices.clear();
            self.scratch_vertices = vertices;
            self.scratch_draws = draws;
        }
        Ok((count, batches))
    }

    fn sampler(&self, paint: &Paint) -> Sampler<'_, Texture2d> {
        let Some(source) = paint.texture.as_ref().filter(|t| t.levels.first().is_some_and(|l| !l.pixels.is_empty()))
        else {
            return Sampler(&self.white, SamplerBehavior::default());
        };
        let texture = &self.textures[&(Arc::as_ptr(source) as usize)].1;
        let wrap = |clamp| if clamp { SamplerWrapFunction::Clamp } else { SamplerWrapFunction::Repeat };
        Sampler(
            texture,
            SamplerBehavior {
                wrap_function: (wrap(source.clamp[0]), wrap(source.clamp[1]), SamplerWrapFunction::Clamp),
                minify_filter: if source.far == Far::Rough {
                    MinifySamplerFilter::Nearest
                } else {
                    MinifySamplerFilter::Linear
                },
                magnify_filter: if source.smooth {
                    MagnifySamplerFilter::Linear
                } else {
                    MagnifySamplerFilter::Nearest
                },
                ..Default::default()
            },
        )
    }

    fn read(&mut self) -> Vec<u8> {
        if let Some(buffer) = &mut self.readback {
            let (w, h) = self.resolution;
            self.color
                .main_level()
                .first_layer()
                .into_image(None)
                .unwrap()
                .raw_read_to_pixel_buffer(&Rect { left: 0, bottom: 0, width: w as u32, height: h as u32 }, buffer);
            let pixels = buffer.map();
            return reversed_rgba(&pixels, w);
        }
        let data = self.color.read_to_pixel_buffer().read().expect("GPU pixel buffer");
        let mut output = Vec::with_capacity(data.len() * 4);
        for row in data.chunks_exact(self.resolution.0).rev() {
            for &(r, g, b, a) in row {
                output.extend_from_slice(&[r, g, b, a]);
            }
        }
        output
    }
}

fn reversed_rgba(data: &[(u8, u8, u8, u8)], w: usize) -> Vec<u8> {
    let mut output = vec![0; data.len() * 4];
    for (dest, source) in output.chunks_exact_mut(w * 4).zip(data.chunks_exact(w).rev()) {
        for (p, &(r, g, b, a)) in dest.as_chunks_mut::<4>().0.iter_mut().zip(source) {
            *p = [r, g, b, a];
        }
    }
    output
}

fn draw_parameters(paint: &Paint, scissor: Rect) -> DrawParameters<'static> {
    let stencil = if let Some(s) = paint.stencil {
        let test = if s.skip.is_some() { StencilTest::IfNotEqual { mask: 255 } } else { StencilTest::AlwaysPass };
        let op = if s.add > 0 {
            StencilOperation::Increment
        } else if s.add < 0 {
            StencilOperation::Decrement
        } else {
            StencilOperation::Keep
        };
        Stencil {
            test_clockwise: test,
            test_counter_clockwise: test,
            reference_value_clockwise: s.skip.unwrap_or(0) as i32,
            reference_value_counter_clockwise: s.skip.unwrap_or(0) as i32,
            depth_pass_operation_clockwise: op,
            depth_pass_operation_counter_clockwise: op,
            ..Default::default()
        }
    } else {
        Stencil::default()
    };
    let blend = match paint.blend {
        None => glium::Blend::default(),
        Some(Blend::Mix) => glium::Blend::alpha_blending(),
        Some(Blend::Add) => glium::Blend {
            color: BlendingFunction::Addition {
                source: LinearBlendingFactor::SourceAlpha,
                destination: LinearBlendingFactor::One,
            },
            ..Default::default()
        },
    };
    DrawParameters {
        depth: Depth {
            test: if paint.depth_test { DepthTest::IfLessOrEqual } else { DepthTest::Overwrite },
            write: paint.depth_test && paint.depth_write,
            ..Default::default()
        },
        stencil,
        blend,
        scissor: Some(scissor),
        color_mask: (paint.color_write, paint.color_write, paint.color_write, paint.color_write),
        ..Default::default()
    }
}

fn to_vertex(c: Corner, width: usize, height: usize, cutoff: f32) -> Result<Vertex, String> {
    if c.over_w <= 0.0 || !c.over_w.is_finite() {
        return Err("invalid projective corner".into());
    }
    let w = 1.0 / c.over_w;
    let x = c.x as f32 / GRID as f32;
    let y = c.y as f32 / GRID as f32;
    Ok(Vertex {
        clip: [(2.0 * x / width as f32 - 1.0) * w, (1.0 - 2.0 * y / height as f32) * w, (2.0 * c.depth - 1.0) * w, w],
        uv: c.tex.map(|v| v * w),
        color: c.color.map(|v| v * w),
        cutoff,
    })
}

pub(crate) struct GpuFrame {
    width: usize,
    height: usize,
    commands: Vec<Command>,
    paints: Vec<Paint>,
}

impl GpuFrame {
    pub(crate) fn from_canvas(canvas: &Canvas) -> Self {
        Self {
            width: canvas.picture.w,
            height: canvas.picture.h,
            commands: canvas.picture.commands.clone(),
            paints: canvas.picture.paints.clone(),
        }
    }
    pub(crate) fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }
}

pub(crate) struct GpuImage {
    pub(crate) size: (usize, usize),
    pub(crate) pixels: Vec<u8>,
}

enum Work {
    Frame(GpuFrame),
    Stop,
}

/// The offscreen graphics context lives on its own thread. The game's original
/// window and input system remain independent of it.
pub(crate) struct GpuWorker {
    send: std::sync::mpsc::SyncSender<Work>,
    receive: std::sync::mpsc::Receiver<Result<GpuImage, String>>,
    join: Option<std::thread::JoinHandle<()>>,
    pending: bool,
}

impl GpuWorker {
    pub(crate) fn new() -> Result<Self, String> {
        use std::sync::mpsc::{channel, sync_channel};
        let (send, jobs) = sync_channel(1);
        let (results, receive) = channel();
        let (ready_tx, ready_rx) = sync_channel(1);
        let join = std::thread::Builder::new()
            .name("SoulFu GPU".into())
            .spawn(move || {
                let result = std::panic::catch_unwind(|| {
                    let (_events, _window, display) = hidden_display();
                    let renderer = display.get_opengl_renderer_string().to_owned();
                    if ready_tx.send(renderer).is_err() {
                        return;
                    }
                    let mut gpu: Option<GpuRenderer> = None;
                    while let Ok(work) = jobs.recv() {
                        match work {
                            Work::Stop => break,
                            Work::Frame(frame) => {
                                let size = frame.size();
                                let result = (|| {
                                    if gpu.as_ref().is_none_or(|g| g.resolution != size) {
                                        gpu = Some(GpuRenderer::new(&display, size.0, size.1)?);
                                    }
                                    let gpu = gpu.as_mut().expect("GPU initialized");
                                    gpu.render(&display, &frame)?;
                                    Ok(GpuImage { size, pixels: gpu.read() })
                                })();
                                let failed = result.is_err();
                                if results.send(result).is_err() || failed {
                                    break;
                                }
                            }
                        }
                    }
                });
                if result.is_err() {
                    let _ = results.send(Err("GPU worker stopped".into()));
                }
            })
            .map_err(|e| e.to_string())?;
        let renderer = ready_rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .map_err(|e| format!("GPU initialization: {e}"))?;
        crate::log!("GPU renderer: {renderer}");
        Ok(Self { send, receive, join: Some(join), pending: false })
    }

    pub(crate) fn pending(&self) -> bool {
        self.pending
    }
    pub(crate) fn submit(&mut self, frame: GpuFrame) -> Result<(), String> {
        if self.pending {
            return Err("GPU frame is already queued".into());
        }
        self.send.send(Work::Frame(frame)).map_err(|e| e.to_string())?;
        self.pending = true;
        Ok(())
    }
    pub(crate) fn receive(&mut self) -> Result<GpuImage, String> {
        if !self.pending {
            return Err("no GPU frame is queued".into());
        }
        self.pending = false;
        self.receive.recv_timeout(std::time::Duration::from_secs(3)).map_err(|e| e.to_string())?
    }
}

impl Drop for GpuWorker {
    fn drop(&mut self) {
        let _ = self.send.try_send(Work::Stop);
        if self.join.as_ref().is_some_and(|thread| thread.is_finished()) {
            let _ = self.join.take().unwrap().join();
        }
    }
}

fn hidden_display() -> (glium::winit::event_loop::EventLoop<()>, glium::winit::window::Window, Display<WindowSurface>) {
    use glium::winit::{event_loop::EventLoop, platform::windows::EventLoopBuilderExtWindows, window::Window};
    let events = EventLoop::builder().with_any_thread(true).build().expect("GPU event loop");
    let (window, display) = glium::backend::glutin::SimpleWindowBuilder::new()
        .set_window_builder(Window::default_attributes().with_visible(false).with_title("Offscreen SoulFu graphics"))
        .with_inner_size(16, 16)
        .build(&events);
    assert_ne!(window.is_visible(), Some(true));
    (events, window, display)
}

#[cfg(test)]
#[test]
#[ignore = "explicit hardware-only resident buffer and software fallback regression"]
fn resident_buffer_lifetime_and_fallback() {
    use crate::graphics::gl;
    const SIZE: usize = 128;
    let (_events, _window, display) = hidden_display();
    let mut renderer = GpuRenderer::new(&display, SIZE, SIZE).unwrap();
    gl::resize(SIZE as u32, SIZE as u32);
    let mesh = |offset: f32| {
        Arc::new(
            [[10., 10., 0.], [50., 10., 0.], [30., 55., 0.], [70., 10., 0.], [110., 10., 0.], [90., 55., 0.]]
                .into_iter()
                .enumerate()
                .map(|(i, xyz)| ResidentVertex {
                    xyz: [xyz[0] + offset, xyz[1], xyz[2]],
                    normal: [0.; 3],
                    uv: [0.; 2],
                    color: if i < 3 { [1., 0., 0., 1.] } else { [0., 1., 0., 1.] },
                    owner: if i < 3 { 1 } else { 2 },
                })
                .collect::<Vec<_>>(),
        )
    };
    let draw = |mesh: Arc<Vec<ResidentVertex>>, hidden| {
        gl::skip(false);
        gl::viewport(0, 0, SIZE as i32, SIZE as i32);
        gl::matrix_mode(gl::PROJECTION);
        gl::load_identity();
        gl::ortho(0., SIZE as f64, 0., SIZE as f64, -1., 1.);
        gl::matrix_mode(gl::MODELVIEW);
        gl::load_identity();
        gl::clear_color(0., 0., 0., 1.);
        gl::clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
        gl::disable(gl::TEXTURE_2D);
        gl::disable(gl::BLEND);
        gl::disable(gl::CULL_FACE);
        gl::enable(gl::DEPTH_TEST);
        gl::depth_mask(true);
        gl::depth_range(0.5005, 1.0);
        gl::shade_model(gl::SMOOTH);
        gl::resident_triangles(mesh, hidden, 0., false, false);
        gl::gpu_frame().unwrap()
    };
    let first = mesh(0.);
    let key = Arc::as_ptr(&first) as usize;
    for hidden in [[0; 8], [2, 0, 0, 0, 0, 0, 0, 0]] {
        let frame = draw(first.clone(), hidden);
        renderer.render(&display, &frame).unwrap();
        assert_eq!(renderer.resident_buffers.len(), 1);
        assert!(renderer.resident_buffers.contains_key(&key));
        let pixels = renderer.read();
        let mut software = Vec::new();
        gl::show::<()>(|_, colors| {
            software.extend(colors.iter().flat_map(|color| color.to_le_bytes()));
            Ok(())
        })
        .unwrap();
        for (x, y) in [(30, 100), (90, 100), (64, 64)] {
            let at = (y * SIZE + x) * 4;
            assert_eq!(pixels[at..at + 4], software[at..at + 4], "pixel {x},{y}");
        }
        let red = (100 * SIZE + 30) * 4;
        assert_eq!(&pixels[red..red + 3], if hidden[0] == 0 { &[255, 0, 0] } else { &[0, 0, 0] });
    }
    gl::skip(false);
    drop(first);
    let second = mesh(1.);
    let frame = draw(second.clone(), [0; 8]);
    renderer.render(&display, &frame).unwrap();
    assert_eq!(renderer.resident_buffers.len(), 1);
    assert!(!renderer.resident_buffers.contains_key(&key));
    assert!(renderer.resident_buffers.contains_key(&(Arc::as_ptr(&second) as usize)));
}

#[cfg(test)]
/// Compare the hardware backend to the same queued geometry in software.
/// No game window, no changed saves, and no simulation state is published.
#[test]
#[ignore = "explicit hardware-only native room benchmark"]
fn native_glium_renderer() {
    use crate::graphics::{camera::Camera, gl};
    use crate::prelude::*;
    use crate::world::test_room::TestRoom;
    use std::{path::Path, time::Instant};

    let mut room = TestRoom::new();
    let output = Path::new("target/glium-native-preview");
    std::fs::create_dir_all(output).unwrap();
    let inputs = output.join("inputs.txt");
    let frames = output.join("frames.txt");
    std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
    crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    assert!(crate::playtest::active(), "GPU scene probe must run with debug assertions and headless playtest");
    const WIDTH: usize = 1920;
    const HEIGHT: usize = 1080;
    assert!(room.display_setup((WIDTH as u16, HEIGHT as u16), false));
    room.display_load_all_textures();
    for index in 0..32 {
        let wave = room.file(&format!("MPWAWA{index:02}"), SDF_FILE_IS_RGB);
        let shimmer = room.file(&format!("MPSHIM{index:02}"), SDF_FILE_IS_RGB);
        room.water.texture_water[index] = room.mem.u32(wave + 2);
        room.water.texture_shimmer[index] = room.mem.u32(shimmer + 2);
    }
    crate::playtest::stop_recording_for_benchmark();
    assert_eq!(gl::size(), (WIDTH, HEIGHT));
    use glium::winit::{event_loop::EventLoop, platform::windows::EventLoopBuilderExtWindows, window::Window};
    let event_loop = EventLoop::builder().with_any_thread(true).build().unwrap();
    let (window, display) = glium::backend::glutin::SimpleWindowBuilder::new()
        .set_window_builder(Window::default_attributes().with_visible(false).with_title("Offscreen GPU test"))
        .with_inner_size(16, 16)
        .build(&event_loop);
    assert_ne!(window.is_visible(), Some(true));
    println!("GPU: {}", display.get_opengl_renderer_string());
    let mut gpu = GpuRenderer::new(&display, WIDTH, HEIGHT).unwrap();
    room.platform.set_test_gpu_renderer(true);

    room.display.line_mode = 3;
    room.display.volumetric_shadows_on = true;
    room.call("MAPGEN.SETUP", &[]);
    let player = room.spawn_player([0.0, 0.0], 0);
    let mut csv = String::from("room,direct_fps,mae_rgb,pixels_diff_gt16\n");
    let battle = true;
    for name in ["TOWN000", "CAVESTN0", "MINESTN0", "ELFTWN0"] {
        let srf = room.file(name, SDF_FILE_IS_SRF);
        let city = (0..room.map.num_map_room as i32)
            .find(|number| room.map_get(*number, MAP_ROOM_SRF) == Some(srf as i32))
            .unwrap();
        let map = MAP_ROOM_DATA + city as u32 * 40;
        let from =
            (0..5).map(|i| room.mem.u16(map + 14 + i * 2) as i32).find(|n| *n < room.map.num_map_room as i32).unwrap();
        room.call("MAPGEN.SETCURRENTROOM", &[from]);
        room.call("CDOOR.CHANGEROOM", &[city, 0]);
        assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(city));
        // Choose a genuine native waypoint with enough connected, walkable surroundings.
        // This avoids measuring from an entrance marker outside the heightmap.
        let room_ptr = room.common.roombuffer;
        let waypoint_ptr = room_ptr + room.mem.u32(room_ptr + SRF_WAYPOINT_OFFSET);
        let count = room.mem[waypoint_ptr] as u32;
        let mut centers = (0..count)
            .map(|i| {
                let at = waypoint_ptr + 2 + i * 8;
                [room.mem.f32(at), room.mem.f32(at + 4)]
            })
            .collect::<Vec<_>>();
        // Some early towns have no waypoints. Sample floor candidates as a fallback.
        centers.extend((-10..=10).flat_map(|i| (-10..=10).map(move |j| [i as f32 * 4.0, j as f32 * 4.0])));
        println!("{name}: {count} native waypoints");
        centers.sort_by(|a, b| a[0].hypot(a[1]).total_cmp(&b[0].hypot(b[1])));
        let mut selected: Option<([f32; 3], Vec<[f32; 2]>)> = None;
        for [x, y] in centers {
            let z = room.room_heightmap_height(room_ptr, x, y);
            if z.abs() >= 79.9 {
                continue;
            }
            let mut positions: Vec<[f32; 2]> = Vec::new();
            for radius in [3.5f32, 6.0, 9.0, 13.0, 17.0, 21.0, 25.0, 30.0] {
                for direction in 0..24 {
                    let angle = direction as f32 * std::f32::consts::TAU / 24.0;
                    let [sx, sy] = [x + radius * angle.cos(), y + radius * angle.sin()];
                    let mut previous = z;
                    let walkable = (1..=16).all(|step| {
                        let t = step as f32 / 16.0;
                        let floor = room.room_heightmap_height(room_ptr, x + (sx - x) * t, y + (sy - y) * t);
                        let okay = floor.abs() < 79.9 && (floor - previous).abs() < 1.75;
                        previous = floor;
                        okay
                    });
                    if walkable && positions.iter().all(|[px, py]| (sx - px).hypot(sy - py) > 2.0) {
                        positions.push([sx, sy]);
                    }
                    if positions.len() == 12 {
                        break;
                    }
                }
                if positions.len() == 12 {
                    break;
                }
            }
            let full = positions.len() == 12;
            if selected.as_ref().is_none_or(|(_, best)| positions.len() > best.len()) {
                selected = Some(([x, y, z], positions));
            }
            if full {
                break;
            }
        }
        let ([x, y, z], positions) =
            selected.unwrap_or_else(|| panic!("{name} lacks sufficiently open native waypoint"));
        println!("{name} combat court at {x:.2}, {y:.2}, {z:.2}: {} walkable enemy positions", positions.len());
        room.mem.set_floats(player.ptr(), &[x, y, z]);
        room.mem.set(player.floor_z(), z);
        room.run(2);
        if battle {
            assert!(!positions.is_empty(), "{name} has no valid combat spawn");
            assert_eq!(positions.len(), 12);
            for (i, [sx, sy]) in positions.into_iter().enumerate() {
                let foe = room.spawn(if i % 3 == 0 { "CWUFF" } else { "CPORC" }, [sx, sy], TEAM_MONSTER, 0);
                let floor = room.room_heightmap_height(room.common.roombuffer, sx, sy);
                room.mem.set(foe.z(), floor);
                room.mem.set(foe.floor_z(), floor);
            }
            room.run(12);
        }
        room.character_bone_frame_all();
        let mut elapsed = 0.0f64;
        let mut submissions = Vec::new();
        let mut renders = Vec::new();
        let mut reads = Vec::new();

        for frame in 0..24u16 {
            gl::skip(false);
            let started = Instant::now();
            room.run(1);
            room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[44, 65, 34]);
            display_zbuffer_write_on();
            room.display_clear_buffers();
            room.display_look_from(&Camera {
                turn: [frame.wrapping_mul(2730).wrapping_add(30000), 8000],
                turn_add: [0; 2],
                distance: 35.0,
                wanted_distance: 35.0,
                target: [x, y, z + 2.0],
            });
            display_texture_off();
            display_blend_off();
            display_shade_off();
            display_zbuffer_on();
            display_cull_on();
            room.draw_world();

            let submit_ms = started.elapsed().as_secs_f64() * 1000.0;
            let gpu_started = Instant::now();
            let result = gl::draw_gpu_glium(&display, &mut gpu).expect("GPU native frame");

            let render_ms = gpu_started.elapsed().as_secs_f64() * 1000.0;
            let read_started = Instant::now();
            let gpu_pixels = gpu.read();
            if frame >= 4 && frame != 12 {
                submissions.push(submit_ms);
                renders.push(render_ms);
                reads.push(read_started.elapsed().as_secs_f64() * 1000.0);
            }
            if frame >= 4 && frame != 12 {
                elapsed += started.elapsed().as_secs_f64();
            }
            if frame == 12 {
                let mut cpu = vec![0u8; WIDTH * HEIGHT * 4];
                gl::show::<()>(|top, colors| {
                    for (byte, color) in cpu[top * WIDTH * 4..].as_chunks_mut::<4>().0.iter_mut().zip(colors) {
                        byte.copy_from_slice(&color.to_le_bytes());
                    }
                    Ok(())
                })
                .unwrap();
                let mut sum = 0u64;
                let mut changed = 0usize;
                for (a, b) in cpu.as_chunks::<4>().0.iter().zip(gpu_pixels.as_chunks::<4>().0.iter()) {
                    let max = (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap();
                    if max > 16 {
                        changed += 1;
                    }
                    sum += (0..3).map(|i| u64::from(a[i].abs_diff(b[i]))).sum::<u64>();
                }
                let mae = sum as f64 / (WIDTH * HEIGHT * 3) as f64;
                let percent = changed as f64 * 100.0 / (WIDTH * HEIGHT) as f64;
                println!(
                    "{name}: vertices {}, batches {}, MAE RGB {mae:.3}/255, >16 diff {percent:.2}%",
                    result.0, result.1
                );
                save_bmp(&output.join(format!("{name}-cpu.bmp")), WIDTH, HEIGHT, &cpu).unwrap();
                save_bmp(&output.join(format!("{name}-gpu.bmp")), WIDTH, HEIGHT, &gpu_pixels).unwrap();
                assert!(mae < 1.0 && percent < 1.0, "{name}: GPU image differs excessively, must investigate");
                csv.push_str(&format!("{name},{{SUBMIT}},{{CPU}},{{GPU}},{mae:.4},{percent:.3}\n"));
            }
        }
        let sync = Instant::now();
        let _ = gpu.read();
        elapsed += sync.elapsed().as_secs_f64();
        let fps = 19.0 / elapsed;
        let median = |v: &mut Vec<f64>| {
            v.sort_by(f64::total_cmp);
            v[v.len() / 2]
        };
        println!(
            "{name}: submit {:.2} ms, render {:.2} ms, read {:.2} ms",
            median(&mut submissions),
            median(&mut renders),
            median(&mut reads)
        );
        println!(
            "{name}: Glium GPU incl. readback with 12 enemies: {fps:.1} FPS (19 frames, final synchronization included)"
        );
        csv = csv.replace("{SUBMIT},{CPU},{GPU}", &format!("{fps:.3}"));
    }
    std::fs::write(output.join("comparison.csv"), csv).unwrap();
}

#[cfg(test)]
fn save_bmp(path: &std::path::Path, width: usize, height: usize, pixels: &[u8]) -> std::io::Result<()> {
    use std::io::{BufWriter, Write};
    let mut file = BufWriter::new(std::fs::File::create(path)?);
    let size = (width * height * 4) as u32;
    file.write_all(b"BM")?;
    for number in
        [54 + size, 0, 54, 40, width as u32, (height as i32).wrapping_neg() as u32, 32 << 16 | 1, 0, size, 0, 0, 0, 0]
    {
        file.write_all(&number.to_le_bytes())?;
    }
    for pixel in pixels.as_chunks::<4>().0.iter() {
        file.write_all(&[pixel[2], pixel[1], pixel[0], 255])?;
    }
    Ok(())
}

#[cfg(test)]
/// Compare the hardware backend to the same queued geometry in software.
/// No game window, no changed saves, and no simulation state is published.
#[test]
#[ignore = "explicit hardware-only native room benchmark"]
fn native_glium_worker() {
    use crate::graphics::{camera::Camera, gl};
    use crate::prelude::*;
    use crate::world::test_room::TestRoom;
    use std::{path::Path, time::Instant};

    let mut room = TestRoom::new();
    let output = Path::new("target/glium-worker-preview");
    std::fs::create_dir_all(output).unwrap();
    let inputs = output.join("inputs.txt");
    let frames = output.join("frames.txt");
    std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
    crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    assert!(crate::playtest::active(), "GPU scene probe must run with debug assertions and headless playtest");
    const WIDTH: usize = 1920;
    const HEIGHT: usize = 1080;
    assert!(room.display_setup((WIDTH as u16, HEIGHT as u16), false));
    room.display_load_all_textures();
    for index in 0..32 {
        let wave = room.file(&format!("MPWAWA{index:02}"), SDF_FILE_IS_RGB);
        let shimmer = room.file(&format!("MPSHIM{index:02}"), SDF_FILE_IS_RGB);
        room.water.texture_water[index] = room.mem.u32(wave + 2);
        room.water.texture_shimmer[index] = room.mem.u32(shimmer + 2);
    }
    crate::playtest::stop_recording_for_benchmark();
    assert_eq!(gl::size(), (WIDTH, HEIGHT));
    use nadir_core::{IRect, IVec2, UVec2};
    use nadir_gfx::{BlendMode, Device, PipelineDesc, Sampler, ShaderSource, TextureDesc, TextureFormat, Topology};
    let mut worker = GpuWorker::new().unwrap();
    room.platform.set_test_gpu_renderer(true);
    let mut device = Device::new_headless().unwrap();
    let size = UVec2::new(WIDTH as u32, HEIGHT as u32);
    let picture = device
        .create_texture(&TextureDesc { label: "GPU worker picture", size, format: TextureFormat::Rgba8Srgb }, None)
        .unwrap();
    let output_target = device.create_render_target(size, TextureFormat::Rgba8Srgb).unwrap();
    let pipeline=device.create_pipeline(&PipelineDesc{label:"Show GPU worker frame",shader:ShaderSource{glsl_vs:"#version 330 core\nout vec2 uv;void main(){vec2 corner=vec2(gl_VertexID==1?2.0:0.0,gl_VertexID==2?2.0:0.0);uv=vec2(corner.x,1.0-corner.y);gl_Position=vec4(corner*2.0-1.0,0,1);}",glsl_fs:"#version 330 core\nuniform sampler2D image;in vec2 uv;out vec4 color;void main(){color=vec4(texture(image,uv).rgb,1);}",msl:""},vertex_layouts:&[],uniform_blocks:&[],textures:&["image"],blend:BlendMode::Opaque,topology:Topology::Triangles,target_format:TextureFormat::Rgba8Srgb}).unwrap();
    room.display.line_mode = 3;
    room.display.volumetric_shadows_on = true;
    room.call("MAPGEN.SETUP", &[]);
    let player = room.spawn_player([0.0, 0.0], 0);
    let mut csv = String::from("room,worker_fps\n");
    let battle = true;
    for name in ["TOWN000", "CAVESTN0", "MINESTN0", "ELFTWN0"] {
        let srf = room.file(name, SDF_FILE_IS_SRF);
        let city = (0..room.map.num_map_room as i32)
            .find(|number| room.map_get(*number, MAP_ROOM_SRF) == Some(srf as i32))
            .unwrap();
        let map = MAP_ROOM_DATA + city as u32 * 40;
        let from =
            (0..5).map(|i| room.mem.u16(map + 14 + i * 2) as i32).find(|n| *n < room.map.num_map_room as i32).unwrap();
        room.call("MAPGEN.SETCURRENTROOM", &[from]);
        room.call("CDOOR.CHANGEROOM", &[city, 0]);
        assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(city));
        // Choose a genuine native waypoint with enough connected, walkable surroundings.
        // This avoids measuring from an entrance marker outside the heightmap.
        let room_ptr = room.common.roombuffer;
        let waypoint_ptr = room_ptr + room.mem.u32(room_ptr + SRF_WAYPOINT_OFFSET);
        let count = room.mem[waypoint_ptr] as u32;
        let mut centers = (0..count)
            .map(|i| {
                let at = waypoint_ptr + 2 + i * 8;
                [room.mem.f32(at), room.mem.f32(at + 4)]
            })
            .collect::<Vec<_>>();
        // Some early towns have no waypoints. Sample floor candidates as a fallback.
        centers.extend((-10..=10).flat_map(|i| (-10..=10).map(move |j| [i as f32 * 4.0, j as f32 * 4.0])));
        println!("{name}: {count} native waypoints");
        centers.sort_by(|a, b| a[0].hypot(a[1]).total_cmp(&b[0].hypot(b[1])));
        let mut selected: Option<([f32; 3], Vec<[f32; 2]>)> = None;
        for [x, y] in centers {
            let z = room.room_heightmap_height(room_ptr, x, y);
            if z.abs() >= 79.9 {
                continue;
            }
            let mut positions: Vec<[f32; 2]> = Vec::new();
            for radius in [3.5f32, 6.0, 9.0, 13.0, 17.0, 21.0, 25.0, 30.0] {
                for direction in 0..24 {
                    let angle = direction as f32 * std::f32::consts::TAU / 24.0;
                    let [sx, sy] = [x + radius * angle.cos(), y + radius * angle.sin()];
                    let mut previous = z;
                    let walkable = (1..=16).all(|step| {
                        let t = step as f32 / 16.0;
                        let floor = room.room_heightmap_height(room_ptr, x + (sx - x) * t, y + (sy - y) * t);
                        let okay = floor.abs() < 79.9 && (floor - previous).abs() < 1.75;
                        previous = floor;
                        okay
                    });
                    if walkable && positions.iter().all(|[px, py]| (sx - px).hypot(sy - py) > 2.0) {
                        positions.push([sx, sy]);
                    }
                    if positions.len() == 12 {
                        break;
                    }
                }
                if positions.len() == 12 {
                    break;
                }
            }
            let full = positions.len() == 12;
            if selected.as_ref().is_none_or(|(_, best)| positions.len() > best.len()) {
                selected = Some(([x, y, z], positions));
            }
            if full {
                break;
            }
        }
        let ([x, y, z], positions) =
            selected.unwrap_or_else(|| panic!("{name} lacks sufficiently open native waypoint"));
        println!("{name} combat court at {x:.2}, {y:.2}, {z:.2}: {} walkable enemy positions", positions.len());
        room.mem.set_floats(player.ptr(), &[x, y, z]);
        room.mem.set(player.floor_z(), z);
        room.run(2);
        if battle {
            assert!(!positions.is_empty(), "{name} has no valid combat spawn");
            assert_eq!(positions.len(), 12);
            for (i, [sx, sy]) in positions.into_iter().enumerate() {
                let foe = room.spawn(if i % 3 == 0 { "CWUFF" } else { "CPORC" }, [sx, sy], TEAM_MONSTER, 0);
                let floor = room.room_heightmap_height(room.common.roombuffer, sx, sy);
                room.mem.set(foe.z(), floor);
                room.mem.set(foe.floor_z(), floor);
            }
            room.run(12);
        }
        room.character_bone_frame_all();
        if worker.pending() {
            let _ = worker.receive().unwrap();
        }
        let mut elapsed = 0.0f64;
        let mut presented = 0usize;
        for frame in 0..48u16 {
            gl::skip(false);
            let started = Instant::now();
            room.run(1);
            room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[44, 65, 34]);
            display_zbuffer_write_on();
            room.display_clear_buffers();
            room.display_look_from(&Camera {
                turn: [frame.wrapping_mul(2730).wrapping_add(30000), 8000],
                turn_add: [0; 2],
                distance: 35.0,
                wanted_distance: 35.0,
                target: [x, y, z + 2.0],
            });
            display_texture_off();
            display_blend_off();
            display_shade_off();
            display_zbuffer_on();
            display_cull_on();
            room.draw_world();

            let previous = worker.pending().then(|| worker.receive().unwrap());
            worker.submit(gl::gpu_frame().unwrap()).unwrap();
            if let Some(image) = previous {
                assert_eq!(image.size, (WIDTH, HEIGHT));
                device
                    .update_texture(
                        picture,
                        IRect::from_min_size(IVec2::new(0, 0), IVec2::new(WIDTH as i32, HEIGHT as i32)),
                        &image.pixels,
                    )
                    .unwrap();
                device.begin_offscreen_frame().unwrap();
                {
                    let mut pass = device.begin_pass(output_target.into(), None).unwrap();
                    pass.set_pipeline(pipeline).unwrap();
                    pass.set_texture(0, picture, Sampler::NearestClamp).unwrap();
                    pass.draw(0..3, 0..1).unwrap();
                }
                device.end_offscreen_frame().unwrap();
                if frame >= 8 {
                    elapsed += started.elapsed().as_secs_f64();
                    presented += 1;
                }
            }
        }
        let sync = Instant::now();
        let last = worker.receive().unwrap();
        let presented_pixels = device.read_pixels(output_target).unwrap();
        assert_eq!(presented_pixels.len(), last.pixels.len());
        elapsed += sync.elapsed().as_secs_f64();
        let fps = presented as f64 / elapsed;
        println!("{name}: worker GPU with all transfers and 12 enemies: {fps:.1} FPS ({presented} frames)");
        csv.push_str(&format!("{name},{fps:.3}\n"));
    }
    std::fs::write(output.join("comparison.csv"), csv).unwrap();
}

#[cfg(test)]
#[test]
#[ignore = "explicit hardware-only castle gate capture"]
fn native_castle_gate_camera() {
    use crate::graphics::{camera::Camera, gl};
    use crate::prelude::*;
    use crate::world::test_room::TestRoom;
    use std::path::Path;

    let mut room = TestRoom::new();
    let output = Path::new("target/castle-gates");
    std::fs::create_dir_all(output).unwrap();
    let inputs = output.join("inputs.txt");
    let frames = output.join("frames.txt");
    std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
    crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    assert!(crate::playtest::active());
    const WIDTH: usize = 1920;
    const HEIGHT: usize = 1080;
    assert!(room.display_setup((WIDTH as u16, HEIGHT as u16), false));
    room.display_load_all_textures();
    for index in 0..32 {
        let wave = room.file(&format!("MPWAWA{index:02}"), SDF_FILE_IS_RGB);
        let shimmer = room.file(&format!("MPSHIM{index:02}"), SDF_FILE_IS_RGB);
        room.water.texture_water[index] = room.mem.u32(wave + 2);
        room.water.texture_shimmer[index] = room.mem.u32(shimmer + 2);
    }
    crate::playtest::stop_recording_for_benchmark();
    let mut worker = GpuWorker::new().unwrap();
    room.display.line_mode = 3;
    room.display.volumetric_shadows_on = true;
    room.call("MAPGEN.SETUP", &[]);
    let player = room.spawn_player([0., 0.], 2);
    let city_file = room.file("TOWN000", SDF_FILE_IS_SRF);
    let city =
        (0..room.map.num_map_room as i32).find(|n| room.map_get(*n, MAP_ROOM_SRF) == Some(city_file as i32)).unwrap();
    let map = MAP_ROOM_DATA + city as u32 * 40;
    let neighbors = (0..5)
        .map(|i| room.mem.u16(map + 14 + i * 2) as i32)
        .filter(|n| *n < room.map.num_map_room as i32)
        .collect::<Vec<_>>();
    assert_eq!(neighbors.len(), 2);
    for from in neighbors {
        room.call("MAPGEN.SETCURRENTROOM", &[from]);
        room.call("CDOOR.CHANGEROOM", &[city, 0]);
        room.run(75);
        let [x, y] = room.place(player);
        let z = room.mem.get(player.z());
        println!("gate {from}: arrival {x:.2},{y:.2},{z:.2}");
        for frame in 0..64u16 {
            gl::skip(false);
            room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[44, 65, 34]);
            display_zbuffer_write_on();
            room.display_clear_buffers();
            let distance = [18.0, 25.0, 35.0, 60.0][frame as usize % 4];
            room.display_look_from(&Camera {
                turn: [frame.wrapping_mul(4051), [6000, 8000, 11000, 2000][(frame / 4) as usize % 4]],
                turn_add: [0; 2],
                distance,
                wanted_distance: distance,
                target: [x, y, z + 2.0],
            });
            display_texture_off();
            display_blend_off();
            display_shade_off();
            display_zbuffer_on();
            display_cull_on();
            room.draw_world();
            worker.submit(gl::gpu_frame().unwrap()).unwrap();
            let image = worker.receive().unwrap();
            if [2u16, 10, 18, 26, 34, 42, 50, 58].contains(&frame) {
                save_bmp(&output.join(format!("gate-{from}-{frame:02}.bmp")), WIDTH, HEIGHT, &image.pixels).unwrap();
            }
        }
    }
    println!("128 native GPU gate views at different angles and zoom levels without renderer failure");
}

#[cfg(test)]
#[test]
#[ignore = "explicit hardware-only Gnome depth policy image comparison"]
fn native_gnome_depth_policy() {
    use crate::graphics::{camera::Camera, gl};
    use crate::prelude::*;
    use crate::world::test_room::TestRoom;
    use std::path::Path;

    let mut room = TestRoom::new();
    let output = Path::new("target/gnome-depth-policy");
    std::fs::create_dir_all(output).unwrap();
    let inputs = output.join("inputs.txt");
    let frames = output.join("frames.txt");
    std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
    crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    assert!(crate::playtest::active());
    assert!(std::env::var_os("DENSE_NO_DEPTH_PASS").is_none(), "comparison needs both depth policies");
    const WIDTH: usize = 1920;
    const HEIGHT: usize = 1080;
    assert!(room.display_setup((WIDTH as u16, HEIGHT as u16), false));
    room.display_load_all_textures();
    for index in 0..32 {
        let wave = room.file(&format!("MPWAWA{index:02}"), SDF_FILE_IS_RGB);
        let shimmer = room.file(&format!("MPSHIM{index:02}"), SDF_FILE_IS_RGB);
        room.water.texture_water[index] = room.mem.u32(wave + 2);
        room.water.texture_shimmer[index] = room.mem.u32(shimmer + 2);
    }
    crate::playtest::stop_recording_for_benchmark();
    let (_events, _window, display) = hidden_display();
    let mut gpu = GpuRenderer::new(&display, WIDTH, HEIGHT).unwrap();

    room.display.line_mode = 3;
    room.display.volumetric_shadows_on = true;
    room.call("MAPGEN.SETUP", &[]);
    let player = room.spawn_player([0.0, 0.0], 0);
    let srf = room.file("CAVESTN0", SDF_FILE_IS_SRF);
    let city = (0..room.map.num_map_room as i32)
        .find(|number| room.map_get(*number, MAP_ROOM_SRF) == Some(srf as i32))
        .unwrap();
    let map = MAP_ROOM_DATA + city as u32 * 40;
    let from = (0..5)
        .map(|i| room.mem.u16(map + 14 + i * 2) as i32)
        .find(|number| *number < room.map.num_map_room as i32)
        .unwrap();
    room.call("MAPGEN.SETCURRENTROOM", &[from]);
    room.call("CDOOR.CHANGEROOM", &[city, 0]);
    assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(city));
    let z = room.room_heightmap_height(room.common.roombuffer, 0.0, 0.0);
    room.mem.set_floats(player.ptr(), &[0.0, 0.0, z]);
    room.mem.set(player.floor_z(), z);
    room.run(15);
    let markers = room.particles("PSHOP");
    assert_eq!(markers.len(), 4);
    let shop = markers[0];
    let shop_target = [room.mem.get(shop.x()), room.mem.get(shop.y())];
    for (view, target) in [[0.0, 0.0], shop_target].into_iter().enumerate() {
        let floor = room.room_heightmap_height(room.common.roombuffer, target[0], target[1]);
        for direction in 0..4 {
            let camera = Camera {
                turn: [(direction * 16384) as u16, 8000],
                turn_add: [0; 2],
                distance: 35.0,
                wanted_distance: 35.0,
                target: [target[0], target[1], floor + 2.0],
            };
            // The same frozen scene is drawn under the old software policy and the new GPU policy.
            let mut draw = |active| {
                room.platform.set_test_gpu_renderer(active);
                gl::skip(false);
                room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[44, 65, 34]);
                display_zbuffer_write_on();
                room.display_clear_buffers();
                room.display_look_from(&camera);
                display_texture_off();
                display_blend_off();
                display_shade_off();
                display_zbuffer_on();
                display_cull_on();
                room.draw_world();
                let (vertices, _) = gl::draw_gpu_glium(&display, &mut gpu).unwrap();
                let pixels = gpu.read();
                let mut cpu = vec![0u8; WIDTH * HEIGHT * 4];
                gl::show::<()>(|top, colors| {
                    for (byte, color) in cpu[top * WIDTH * 4..].as_chunks_mut::<4>().0.iter_mut().zip(colors) {
                        byte.copy_from_slice(&color.to_le_bytes());
                    }
                    Ok(())
                })
                .unwrap();
                (vertices, pixels, cpu)
            };
            // Let the first draw settle frame-dependent display state before comparing.
            let _ = draw(false);
            let before = draw(false);
            let after = draw(true);
            let fallback = draw(false);
            assert!(before.0 > after.0, "GPU policy must omit the depth mesh");
            assert_eq!(before.0, fallback.0, "software fallback must restore prepass");
            let rgb_difference = |a: &[u8], b: &[u8]| {
                let mut sum = 0u64;
                let mut changed = 0;
                for (a, b) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0) {
                    let diff = (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap();
                    if diff != 0 {
                        changed += 1;
                    }
                    sum += (0..3).map(|i| u64::from(a[i].abs_diff(b[i]))).sum::<u64>();
                }
                (sum as f64 / (WIDTH * HEIGHT * 3) as f64, changed)
            };
            let gpu_diff = rgb_difference(&before.1, &after.1);
            let cpu_diff = rgb_difference(&before.2, &after.2);
            let fallback_diff = rgb_difference(&before.2, &fallback.2);
            println!(
                "Gnome view {view}/{direction}: GPU vertices {} -> {}; GPU RGB MAE {:.6}, {} changed pixels; software MAE {:.6}, {} changed pixels; fallback MAE {:.6}, {} changed pixels",
                before.0, after.0, gpu_diff.0, gpu_diff.1, cpu_diff.0, cpu_diff.1, fallback_diff.0, fallback_diff.1
            );
            if direction == 0 || gpu_diff.1 > 0 || cpu_diff.1 > 0 {
                save_bmp(&output.join(format!("{view}-{direction}-with-depth.bmp")), WIDTH, HEIGHT, &before.1).unwrap();
                save_bmp(&output.join(format!("{view}-{direction}-without-depth.bmp")), WIDTH, HEIGHT, &after.1)
                    .unwrap();
            }
            assert_eq!(gpu_diff.1, 0, "GPU depth policy changed image");
            assert_eq!(cpu_diff.1, 0, "depth policy changed software reference");
            assert_eq!(fallback_diff.1, 0, "software fallback changed image");
        }
    }
}

#[cfg(test)]
#[path = "desert_campaign_probe.rs"]
mod desert_campaign_probe;

#[cfg(test)]
#[path = "tower_campaign_probe.rs"]
mod tower_campaign_probe;

#[cfg(test)]
#[test]
#[ignore = "explicit 1080p character R1 preset 0 versus preset 1 GPU performance benchmark"]
fn native_avatar_r1_gpu_comparison() {
    use crate::graphics::{camera::Camera, gl};
    use crate::prelude::*;
    use crate::world::test_room::TestRoom;
    use nadir_core::{IRect, IVec2, UVec2};
    use nadir_gfx::{BlendMode, Device, PipelineDesc, Sampler, ShaderSource, TextureDesc, TextureFormat, Topology};
    use std::{path::Path, time::Instant};

    let output = Path::new("target/avatar-r1-gpu");
    std::fs::create_dir_all(output).unwrap();
    let inputs = output.join("inputs.txt");
    std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
    crate::playtest::start(inputs.to_str().unwrap(), output.join("frames.txt").to_str().unwrap()).unwrap();
    assert!(crate::playtest::active());
    let mut room = TestRoom::new();
    const WIDTH: usize = 1920;
    const HEIGHT: usize = 1080;
    assert!(room.display_setup((WIDTH as u16, HEIGHT as u16), false));
    room.display_load_all_textures();
    crate::playtest::stop_recording_for_benchmark();
    room.platform.set_test_gpu_renderer(true);
    room.display.line_mode = 3;
    room.display.volumetric_shadows_on = true;
    let mut worker = GpuWorker::new().unwrap();
    let mut device = Device::new_headless().unwrap();
    let size = UVec2::new(WIDTH as u32, HEIGHT as u32);
    let picture = device
        .create_texture(&TextureDesc { label: "Avatar R1 render", size, format: TextureFormat::Rgba8Srgb }, None)
        .unwrap();
    let target = device.create_render_target(size, TextureFormat::Rgba8Srgb).unwrap();
    let pipeline = device.create_pipeline(&PipelineDesc {label:"Present avatar R1 render",shader:ShaderSource{glsl_vs:"#version 330 core\nout vec2 uv;void main(){vec2 corner=vec2(gl_VertexID==1?2.0:0.0,gl_VertexID==2?2.0:0.0);uv=vec2(corner.x,1.0-corner.y);gl_Position=vec4(corner*2.0-1.0,0,1);}",glsl_fs:"#version 330 core\nuniform sampler2D image;in vec2 uv;out vec4 color;void main(){color=vec4(texture(image,uv).rgb,1);}",msl:""},vertex_layouts:&[],uniform_blocks:&[],textures:&["image"],blend:BlendMode::Opaque,topology:Topology::Triangles,target_format:TextureFormat::Rgba8Srgb}).unwrap();
    let classes = [7u8, 6, 2, 5]; // Upper triangle-count group, measured conservatively.
    let mut heroes = Vec::new();
    let positions = [[-3., -3.], [3., -3.], [-3., 3.], [3., 3.]];
    for i in 0..12 {
        let a = i as f32 * std::f32::consts::TAU / 12.;
        room.spawn(if i % 3 == 0 { "CWUFF" } else { "CPORC" }, [a.cos() * 12., a.sin() * 12.], TEAM_MONSTER, 0);
    }
    let mut csv = String::from("players,style,average_fps,p95_ms,max_ms,frames_le_16_67ms,total_frames\n");
    for count in [1usize, 2, 4] {
        while heroes.len() < count {
            let i = heroes.len();
            let h = room.spawn_player(positions[i], classes[i]);
            for field in [h.helmet(), h.body_armor(), h.leg_armor()] {
                room.mem.set_item(field, 0);
            }
            room.mem.set(h.spin(), 16384);
            heroes.push(h);
        }
        room.run(20);
        // Fixed populated snapshot, same hero pose, enemies and camera sequence for both styles.
        // Do not run AI between A and B, so the differences measure only the avatar rendering cost.
        for (style, variant) in [("preset1", 1u8), ("r1", 0u8)] {
            for (i, &h) in heroes.iter().enumerate() {
                assert_eq!(room.call_for(h, "RVPLAYER.DEFAULTLOOK", &[classes[i] as i32]), 1);
                room.mem[h.equip_colors(0)] |= variant << 4;
                room.run_function(h, FAST_FUNCTION_MODELSETUP);
            }
            room.character_bone_frame_all();
            let mut times = Vec::new();
            let mut elapsed = 0.;
            for frame in 0..48u16 {
                let start = Instant::now();
                gl::skip(false);
                room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[44, 65, 34]);
                display_zbuffer_write_on();
                room.display_clear_buffers();
                room.display_look_from(&Camera {
                    turn: [frame.wrapping_mul(2730).wrapping_add(30000), 8000],
                    turn_add: [0; 2],
                    distance: 35.,
                    wanted_distance: 35.,
                    target: [0., 0., 2.],
                });
                display_texture_off();
                display_blend_off();
                display_shade_off();
                display_zbuffer_on();
                display_cull_on();
                room.draw_world();
                let previous = worker.pending().then(|| worker.receive().unwrap());
                worker.submit(gl::gpu_frame().unwrap()).unwrap();
                if let Some(image) = previous {
                    assert_eq!(image.size, (WIDTH, HEIGHT));
                    device
                        .update_texture(
                            picture,
                            IRect::from_min_size(IVec2::new(0, 0), IVec2::new(WIDTH as i32, HEIGHT as i32)),
                            &image.pixels,
                        )
                        .unwrap();
                    device.begin_offscreen_frame().unwrap();
                    {
                        let mut pass = device.begin_pass(target.into(), None).unwrap();
                        pass.set_pipeline(pipeline).unwrap();
                        pass.set_texture(0, picture, Sampler::NearestClamp).unwrap();
                        pass.draw(0..3, 0..1).unwrap();
                    }
                    device.end_offscreen_frame().unwrap();
                    if frame >= 8 {
                        let sec = start.elapsed().as_secs_f64();
                        elapsed += sec;
                        times.push(sec * 1000.);
                    }
                }
            }
            let sync = Instant::now();
            let last = worker.receive().unwrap();
            assert_eq!(device.read_pixels(target).unwrap().len(), last.pixels.len());
            elapsed += sync.elapsed().as_secs_f64();
            times.sort_by(f64::total_cmp);
            let p95 = times[((times.len() as f64 * 0.95).ceil() as usize) - 1];
            let max = *times.last().unwrap();
            let fps = times.len() as f64 / elapsed;
            let timely = times.iter().filter(|&&t| t <= 1000. / 60.).count();
            println!("avatars {count} {style}: {fps:.2} FPS p95 {p95:.3} ms max {max:.3} ms {timely}/{} <=16.67ms; real GPU, 12 legacy enemies, fixed populated render",times.len());
            csv.push_str(&format!("{count},{style},{fps:.3},{p95:.3},{max:.3},{timely},{}\n", times.len()));
        }
    }
    std::fs::write(output.join("comparison.csv"), csv).unwrap();
}


#[cfg(test)]
#[test]
#[ignore = "explicit hardware-only actual independent split-screen Cellar benchmark"]
fn native_cellar_split_indexed_ab() {
    use crate::graphics::gl;
    use crate::prelude::*;
    use crate::world::test_room::TestRoom;
    use std::time::Instant;

    let mut room = TestRoom::new();
    let count=std::env::var("SOULFU_SPLIT_BENCH_PLAYERS").ok().and_then(|v|v.parse::<usize>().ok()).unwrap_or(2);
    assert!(matches!(count,2|4));
    let mode=std::env::var("SOULFU_INDEXED").unwrap_or_else(|_|"0".into());
    let root=std::path::PathBuf::from(format!("target/cellar-split-r2-{count}p-indexed{mode}"));
    let output=root.as_path();
    std::fs::create_dir_all(output).unwrap();
    let inputs = output.join("inputs.txt");
    let frames = output.join("frames.txt");
    std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
    crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    assert!(crate::playtest::active(), "GPU scene probe must run with debug assertions and headless playtest");
    const WIDTH: usize = 1920;
    const HEIGHT: usize = 1080;
    assert!(room.display_setup((WIDTH as u16, HEIGHT as u16), false));
    room.display_load_all_textures();
    for index in 0..32 {
        let wave = room.file(&format!("MPWAWA{index:02}"), SDF_FILE_IS_RGB);
        let shimmer = room.file(&format!("MPSHIM{index:02}"), SDF_FILE_IS_RGB);
        room.water.texture_water[index] = room.mem.u32(wave + 2);
        room.water.texture_shimmer[index] = room.mem.u32(shimmer + 2);
    }
    crate::playtest::stop_recording_for_benchmark();
    assert_eq!(gl::size(), (WIDTH, HEIGHT));
    use nadir_core::{IRect, IVec2, UVec2};
    use nadir_gfx::{BlendMode, Device, PipelineDesc, Sampler, ShaderSource, TextureDesc, TextureFormat, Topology};
    let mut worker = GpuWorker::new().unwrap();
    room.platform.set_test_gpu_renderer(true);
    let mut device = Device::new_headless().unwrap();
    let size = UVec2::new(WIDTH as u32, HEIGHT as u32);
    let picture = device
        .create_texture(&TextureDesc { label: "GPU worker picture", size, format: TextureFormat::Rgba8Srgb }, None)
        .unwrap();
    let output_target = device.create_render_target(size, TextureFormat::Rgba8Srgb).unwrap();
    let pipeline=device.create_pipeline(&PipelineDesc{label:"Show GPU worker frame",shader:ShaderSource{glsl_vs:"#version 330 core\nout vec2 uv;void main(){vec2 corner=vec2(gl_VertexID==1?2.0:0.0,gl_VertexID==2?2.0:0.0);uv=vec2(corner.x,1.0-corner.y);gl_Position=vec4(corner*2.0-1.0,0,1);}",glsl_fs:"#version 330 core\nuniform sampler2D image;in vec2 uv;out vec4 color;void main(){color=vec4(texture(image,uv).rgb,1);}",msl:""},vertex_layouts:&[],uniform_blocks:&[],textures:&["image"],blend:BlendMode::Opaque,topology:Topology::Triangles,target_format:TextureFormat::Rgba8Srgb}).unwrap();
    room.display.line_mode = 3;
    room.display.volumetric_shadows_on = true;
    room.call("MAPGEN.SETUP", &[]);
    let heroes:Vec<_>=(0..count).map(|i|room.spawn_player([i as f32*2.,0.],0)).collect();
    for (i,h) in heroes.iter().enumerate(){
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER+i as u32*2,h.number());
        room.input.player_device_type[i]=PLAYER_DEVICE_KEYBOARD+i as u8;
        room.mem[h.hits_max()]=200;
        room.mem[h.hits()]=200;
    }
    let player=heroes[0];
    room.engine.play_game_active=true;
    room.split.is_wanted=true;
    room.split_update();
    assert_eq!(room.view_get(1 /* VIEW_IS_SPLIT */),1,"independent split must be active");
    let mut csv = String::from("room,players,indexed,worker_fps,median_ms,p95_ms,worst_ms,over_16_67,frames\n");
    let battle = true;
    for name in ["CELLRBS0","CELLRBS1"] {
        let srf = room.file(name, SDF_FILE_IS_SRF);
        let city = (0..room.map.num_map_room as i32)
            .find(|number| room.map_get(*number, MAP_ROOM_SRF) == Some(srf as i32))
            .unwrap();
        let map = MAP_ROOM_DATA + city as u32 * 40;
        let from =
            (0..5).map(|i| room.mem.u16(map + 14 + i * 2) as i32).find(|n| *n < room.map.num_map_room as i32).unwrap();
        room.call("MAPGEN.SETCURRENTROOM", &[from]);
        room.call("CDOOR.CHANGEROOM", &[city, 0]);
        assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(city));
        // Controlled native battle: leave the real geometry/doors and local
        // heroes intact, replace horde controllers/foes with the same twelve
        // accepted Cellar R3 models for every mode and camera count.
        let original_enemies:Vec<_>=(0..MAX_CHARACTER as u32).map(Character::nth)
            .filter(|&ch|room.is_alive(ch)&&matches!(room.mem[ch.team()],TEAM_MONSTER|TEAM_EVIL)).collect();
        for ch in original_enemies {room.obj_destroy(ch.ptr());}
        for script in ["PTRAP"] {
            for part in room.particles(script) { room.obj_destroy(part.ptr()); }
        }
        let door_file=room.file("CDOOR",SDF_FILE_IS_RUN);
        let doors:Vec<_>=(0..MAX_CHARACTER as u32).map(Character::nth)
            .filter(|&ch|room.is_alive(ch)&&room.object.main_character_script_start[ch.number() as usize]==door_file)
            .map(|ch|room.place(ch)).collect();
        // Choose a genuine native waypoint with enough connected, walkable surroundings.
        // This avoids measuring from an entrance marker outside the heightmap.
        let room_ptr = room.common.roombuffer;
        let waypoint_ptr = room_ptr + room.mem.u32(room_ptr + SRF_WAYPOINT_OFFSET);
        let waypoint_count = room.mem[waypoint_ptr] as u32;
        let mut centers = (0..waypoint_count)
            .map(|i| {
                let at = waypoint_ptr + 2 + i * 8;
                [room.mem.f32(at), room.mem.f32(at + 4)]
            })
            .collect::<Vec<_>>();
        // Some early towns have no waypoints. Sample floor candidates as a fallback.
        centers.extend((-10..=10).flat_map(|i| (-10..=10).map(move |j| [i as f32 * 4.0, j as f32 * 4.0])));
        println!("{name}: {waypoint_count} native waypoints");
        centers.sort_by(|a, b| a[0].hypot(a[1]).total_cmp(&b[0].hypot(b[1])));
        let mut selected: Option<([f32; 3], Vec<[f32; 2]>)> = None;
        for [x, y] in centers {
            let z = room.room_heightmap_height(room_ptr, x, y);
            if z.abs() >= 79.9 || doors.iter().any(|&[dx,dy]|(x-dx).hypot(y-dy)<12.) {
                continue;
            }
            let mut positions: Vec<[f32; 2]> = Vec::new();
            for radius in [3.5f32, 6.0, 9.0, 13.0, 17.0, 21.0, 25.0, 30.0] {
                for direction in 0..24 {
                    let angle = direction as f32 * std::f32::consts::TAU / 24.0;
                    let [sx, sy] = [x + radius * angle.cos(), y + radius * angle.sin()];
                    let mut previous = z;
                    let walkable = (1..=16).all(|step| {
                        let t = step as f32 / 16.0;
                        let floor = room.room_heightmap_height(room_ptr, x + (sx - x) * t, y + (sy - y) * t);
                        let okay = floor.abs() < 79.9 && (floor - previous).abs() < 1.75;
                        previous = floor;
                        okay
                    });
                    if walkable && doors.iter().all(|&[dx,dy]|(sx-dx).hypot(sy-dy)>4.) && positions.iter().all(|[px, py]| (sx - px).hypot(sy - py) > 2.0) {
                        positions.push([sx, sy]);
                    }
                    if positions.len() == 12 {
                        break;
                    }
                }
                if positions.len() == 12 {
                    break;
                }
            }
            let full = positions.len() == 12;
            if selected.as_ref().is_none_or(|(_, best)| positions.len() > best.len()) {
                selected = Some(([x, y, z], positions));
            }
            if full {
                break;
            }
        }
        let ([x, y, z], positions) =
            selected.unwrap_or_else(|| panic!("{name} lacks sufficiently open native waypoint"));
        println!("{name} combat court at {x:.2}, {y:.2}, {z:.2}: {} walkable enemy positions", positions.len());
        for (i,h) in heroes.iter().enumerate() {
            let hx=x+(i%2) as f32*1.6-0.8;
            let hy=y+(i/2) as f32*1.6-0.8;
            let hz=room.room_heightmap_height(room_ptr,hx,hy);
            room.mem.set_floats(h.ptr(),&[hx,hy,hz,hx,hy]);
            room.mem.set(h.floor_z(),hz);
            room.mem.set_floats(h.velocity_x().ptr(),&[0.;3]);
        }
        assert!(room.is_alive(player));
        room.split_update();
        for i in 0..count{
            room.change_camera(Some(i),|camera| {
                camera.target=[x,y,z+2.0];camera.turn=[30000u16.wrapping_add((i as u16).wrapping_mul(16384)),8000];
                camera.distance=35.0;camera.wanted_distance=35.0;
            });
        }
        room.run(2);
        if battle {
            assert!(!positions.is_empty(), "{name} has no valid combat spawn");
            assert_eq!(positions.len(), 12);
            for (i, [sx, sy]) in positions.into_iter().enumerate() {
                let (script,subtype,model,slot)=[
                    ("CRAT",0,"K3RAT",0),("CRAT",64,"K3LAB",0),("CRAT",128,"K3PLAG",0),
                    ("CSLIMETT",0,"K3ETTE",0),("CSLIMETT",64,"K3OZET",0),
                    ("CLUMPKIN",0,"K3LUMP",2),("CLUMPKIN",64,"K3GOB",2),
                    ("CSLIME",0,"K3SLIM",0),("CSLIME",64,"K3OOZE",0),("CTRANCH",0,"K3TRAN",0),
                    ("CROACHIE",0,"K3ROAC",0),("CWRAITHE",0,"K3GHST",0)
                ][i];
                let foe=room.spawn(script,[sx,sy],TEAM_MONSTER,subtype);
                assert_eq!(room.model_slot_get_ptr(foe.model(slot).ptr()),room.file(model,SDF_FILE_IS_RDY),"exact native approved creature");
                let floor = room.room_heightmap_height(room.common.roombuffer, sx, sy);
                room.mem.set(foe.z(), floor);
                room.mem.set(foe.floor_z(), floor);
            }
            room.run(12);
        }
        room.character_bone_frame_all();
        if worker.pending() {
            let _ = worker.receive().unwrap();
        }
        let mut elapsed = 0.0f64;
        let mut samples:Vec<f64>=vec![];
        let mut presented = 0usize;
        for frame in 0..60u16 {
            gl::skip(false);
            let started = Instant::now();
            room.run(1);
            room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[44, 65, 34]);
            display_zbuffer_write_on();
            room.display_clear_buffers();
            // The actual game split path, with independent views—not two
            // copies of the same camera and not a shared-camera fallback.
            room.split_update();
            for i in 0..count {
                room.change_camera(Some(i),|camera|{
                    camera.turn=[frame.wrapping_mul(1092).wrapping_add(30000).wrapping_add((i as u16).wrapping_mul(16384)),8000];
                    camera.target=[x+(i%2) as f32*1.6-0.8,y+(i/2) as f32*1.6-0.8,z+2.0];
                    camera.distance=35.0;camera.wanted_distance=35.0;
                });
            }
            room.draw_views();

            let previous = worker.pending().then(|| worker.receive().unwrap());
            worker.submit(gl::gpu_frame().unwrap()).unwrap();
            if let Some(image) = previous {
                assert_eq!(image.size, (WIDTH, HEIGHT));
                device
                    .update_texture(
                        picture,
                        IRect::from_min_size(IVec2::new(0, 0), IVec2::new(WIDTH as i32, HEIGHT as i32)),
                        &image.pixels,
                    )
                    .unwrap();
                device.begin_offscreen_frame().unwrap();
                {
                    let mut pass = device.begin_pass(output_target.into(), None).unwrap();
                    pass.set_pipeline(pipeline).unwrap();
                    pass.set_texture(0, picture, Sampler::NearestClamp).unwrap();
                    pass.draw(0..3, 0..1).unwrap();
                }
                device.end_offscreen_frame().unwrap();
                if frame >= 12 {
                    let seconds=started.elapsed().as_secs_f64();
                    elapsed += seconds;
                    samples.push(seconds*1000.0);
                    presented += 1;
                }
            }
        }
        let sync = Instant::now();
        let last = worker.receive().unwrap();
        let presented_pixels = device.read_pixels(output_target).unwrap();
        assert_eq!(presented_pixels.len(), last.pixels.len());
        elapsed += sync.elapsed().as_secs_f64();
        let fps = presented as f64 / elapsed;
        assert_eq!(samples.len(),presented);
        samples.sort_by(f64::total_cmp);
        let median=samples[samples.len()/2];
        let p95=samples[((samples.len()-1) as f64*0.95).ceil() as usize];
        let worst=*samples.last().unwrap();
        let over=samples.iter().filter(|&&ms|ms>16.667).count();
        println!("{name}: {count} independent views, indexed={mode}, {fps:.1} FPS; median={median:.2}ms p95={p95:.2}ms worst={worst:.2}ms over-budget={over}/{presented}");
        csv.push_str(&format!("{name},{count},{mode},{fps:.3},{median:.3},{p95:.3},{worst:.3},{over},{presented}\n"));
    }
    std::fs::write(output.join("comparison.csv"), csv).unwrap();
}
