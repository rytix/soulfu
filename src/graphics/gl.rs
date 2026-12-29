// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The drawing functions that the renderer uses.  They have the names and the behavior of OpenGL
//! 1.x, which the original game was made for, but there's no OpenGL behind them: this keeps the
//! state and moves the corners of the triangles to where they belong, and `raster.rs` draws them.
//!
//! Only what the game needs is here.

use crate::graphics::raster::{double_size, Blend, Canvas, Corner, Far, Level, Paint, Stencil, Texture, GRID};
use crate::playtest::{self, drawing};
use std::cell::RefCell;
use std::sync::Arc;

macro_rules! constants {
    ($($name:ident = $value:expr;)*) => { $(pub const $name: u32 = $value;)* };
}

constants! {
    LINES = 0x0001; LINE_LOOP = 0x0002; TRIANGLES = 0x0004; TRIANGLE_STRIP = 0x0005; TRIANGLE_FAN = 0x0006; QUADS = 0x0007;
    LEQUAL = 0x0203; GREATER = 0x0204; NOTEQUAL = 0x0205; ALWAYS = 0x0207;
    ONE = 1; SRC_ALPHA = 0x0302; ONE_MINUS_SRC_ALPHA = 0x0303;
    CW = 0x0900; CCW = 0x0901;
    CULL_FACE = 0x0B44; LIGHTING = 0x0B50; DEPTH_TEST = 0x0B71; STENCIL_TEST = 0x0B90; ALPHA_TEST = 0x0BC0; BLEND = 0x0BE2; TEXTURE_2D = 0x0DE1;
    MODELVIEW_MATRIX = 0x0BA6; PROJECTION_MATRIX = 0x0BA7;
    MODELVIEW = 0x1700; PROJECTION = 0x1701; TEXTURE = 0x1702;
    FLAT = 0x1D00; SMOOTH = 0x1D01;
    KEEP = 0x1E00; INCR = 0x1E02; DECR = 0x1E03;
    NEAREST = 0x2600; LINEAR = 0x2601; LINEAR_MIPMAP_LINEAR = 0x2703;
    TEXTURE_MAG_FILTER = 0x2800; TEXTURE_MIN_FILTER = 0x2801; TEXTURE_WRAP_S = 0x2802; TEXTURE_WRAP_T = 0x2803; CLAMP = 0x2900;
    DEPTH_BUFFER_BIT = 0x0100; STENCIL_BUFFER_BIT = 0x0400; COLOR_BUFFER_BIT = 0x4000;
}

#[path = "projected.rs"]
mod projected;
pub(super) use projected::layer;

type Matrix = [f32; 16];
const IDENTITY: Matrix = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

/// A corner that's in front of the camera, but not on the picture yet.
#[derive(Clone, Copy, Default)]
struct Vertex {
    /// What's visible is between -w and w
    place: [f32; 4],
    tex: [f32; 2],
    color: [f32; 4],
}

struct Gl {
    canvas: Option<Canvas>,
    /// 1, or 2 if each pixel of the picture is for 2 by 2 pixels of the window
    zoom: i32,
    /// FALSE if nobody will look at this frame
    visible: bool,

    /// For the model view, the projection and textures.  The last one isn't used for drawing,
    /// because the game never changes it.
    stacks: [Vec<Matrix>; 3],
    mode: usize,
    /// The projection times the model view, unless one of them changed
    combined: Option<Matrix>,
    viewport: [i32; 4],
    depth_range: [f32; 2],

    texture_on: bool,
    blend_on: bool,
    depth_on: bool,
    stencil_on: bool,
    alpha_on: bool,
    cull_on: bool,
    blend: Blend,
    depth_write: bool,
    color_write: bool,
    alpha_above: f32,
    stencil: Stencil,
    /// TRUE if clockwise triangles are the visible ones
    clockwise: bool,
    smooth: bool,
    clear_color: u32,
    clear_stencil: u8,

    /// The first one has number 1
    textures: Vec<Option<Arc<Texture>>>,
    texture: usize,

    /// The shape that's being made
    shape: u32,
    vertices: Vec<Vertex>,
    tex: [f32; 2],
    color: [f32; 4],
}

thread_local! {
    static GL: RefCell<Gl> = RefCell::new(Gl {
        canvas: None,
        zoom: 1,
        visible: true,
        stacks: std::array::from_fn(|_| vec![IDENTITY]),
        mode: 0,
        combined: None,
        viewport: [0; 4],
        depth_range: [0.0, 1.0],
        texture_on: false,
        blend_on: false,
        depth_on: false,
        stencil_on: false,
        alpha_on: false,
        cull_on: false,
        blend: Blend::Mix,
        depth_write: true,
        color_write: true,
        alpha_above: 0.0,
        stencil: Stencil { skip: None, add: 0 },
        clockwise: false,
        smooth: true,
        clear_color: 0xFF000000,
        clear_stencil: 0,
        textures: vec![],
        texture: 0,
        shape: LINES,
        vertices: vec![],
        tex: [0.0; 2],
        color: [1.0; 4],
    });
}

fn with<T>(f: impl FnOnce(&mut Gl) -> T) -> T {
    GL.with_borrow_mut(f)
}

// ---- the picture

/// Windows with more pixels than this get a picture that has half of the width and height.
const MANY_PIXELS: u32 = 5_000_000;

/// Starts with a new picture, for a window of this size.  Gives the number of threads that will draw
/// it.
pub fn resize(w: u32, h: u32) -> usize {
    with(|gl| {
        let canvas = gl.canvas.get_or_insert_with(|| Canvas::new(0, 0));
        gl.zoom = if w * h > MANY_PIXELS { 2 } else { 1 };
        let smaller = |size: u32| size.div_ceil(gl.zoom as u32) as usize;
        canvas.resize(smaller(w), smaller(h));
        canvas.threads()
    })
}

/// Gives the width and height of the picture.
pub fn size() -> (usize, usize) {
    with(|gl| gl.canvas.as_ref().map_or((0, 0), Canvas::size))
}

/// Finishes the picture, and shows it from top to bottom.  The function gets the number of the
/// first row, and the colors of a few rows, with red in the lowest byte.
pub fn show<E>(function: impl FnMut(usize, &[u32]) -> Result<(), E>) -> Result<(), E> {
    with(|gl| {
        let Some(canvas) = &mut gl.canvas else { return Ok(()) };
        canvas.finish();
        canvas.show(function)
    })
}

/// Throws away what was drawn since the last time.  If the next picture won't be needed either, then
/// drawing it doesn't take any time.
pub fn skip(next_too: bool) {
    with(|gl| {
        gl.visible = !next_too;
        if let Some(canvas) = &mut gl.canvas {
            canvas.forget();
        }
    });
}

// ---- functions

macro_rules! functions {
    ($($(#[$doc:meta])* $name:ident $original:ident ($($arg:ident: $ty:ty),*) |$gl:ident| $body:expr;)*) => {
        $($(#[$doc])* pub fn $name($($arg: $ty),*) {
            if playtest::active() {
                drawing::call(stringify!($original), &[$($arg.into()),*]);
            }
            with(|$gl| $body);
        })*
    };
}

functions! {
    matrix_mode glMatrixMode(mode: u32) |gl| gl.mode = (mode - MODELVIEW) as usize;
    load_identity glLoadIdentity() |gl| *gl.matrix() = IDENTITY;
    push_matrix glPushMatrix() |gl| {
        let matrix = *gl.matrix();
        gl.stacks[gl.mode].push(matrix);
    };
    pop_matrix glPopMatrix() |gl| {
        gl.combined = None;
        if gl.stacks[gl.mode].len() > 1 {
            gl.stacks[gl.mode].pop();
        }
    };
    scalef glScalef(x: f32, y: f32, z: f32) |gl| {
        let mut by = IDENTITY;
        (by[0], by[5], by[10]) = (x, y, z);
        gl.multiply(by);
    };
    translatef glTranslatef(x: f32, y: f32, z: f32) |gl| {
        let mut by = IDENTITY;
        (by[12], by[13], by[14]) = (x, y, z);
        gl.multiply(by);
    };
    rotatef glRotatef(angle: f32, x: f32, y: f32, z: f32) |gl| gl.multiply(rotation(angle, [x, y, z]));
    ortho glOrtho(left: f64, right: f64, bottom: f64, top: f64, near: f64, far: f64) |gl| {
        let mut by = IDENTITY;
        by[0] = (2.0 / (right - left)) as f32;
        by[5] = (2.0 / (top - bottom)) as f32;
        by[10] = (-2.0 / (far - near)) as f32;
        by[12] = (-(right + left) / (right - left)) as f32;
        by[13] = (-(top + bottom) / (top - bottom)) as f32;
        by[14] = (-(far + near) / (far - near)) as f32;
        gl.multiply(by);
    };
    frustum glFrustum(left: f64, right: f64, bottom: f64, top: f64, near: f64, far: f64) |gl| {
        let mut by = [0.0; 16];
        by[0] = (2.0 * near / (right - left)) as f32;
        by[5] = (2.0 * near / (top - bottom)) as f32;
        by[8] = ((right + left) / (right - left)) as f32;
        by[9] = ((top + bottom) / (top - bottom)) as f32;
        by[10] = (-(far + near) / (far - near)) as f32;
        by[11] = -1.0;
        by[14] = (-2.0 * far * near / (far - near)) as f32;
        gl.multiply(by);
    };
    viewport glViewport(x: i32, y: i32, w: i32, h: i32) |gl| gl.viewport = [x, y, w, h];
    depth_range glDepthRange(near: f64, far: f64) |gl| gl.depth_range = [near as f32, far as f32];

    enable glEnable(what: u32) |gl| gl.turn(what, true);
    disable glDisable(what: u32) |gl| gl.turn(what, false);
    begin glBegin(shape: u32) |gl| {
        gl.shape = shape;
        gl.vertices.clear();
    };
    end glEnd() |gl| gl.draw_shape();
    vertex2f glVertex2f(x: f32, y: f32) |gl| gl.vertex([x, y, 0.0]);
    vertex3f glVertex3f(x: f32, y: f32, z: f32) |gl| gl.vertex([x, y, z]);
    tex_coord2f glTexCoord2f(s: f32, t: f32) |gl| gl.tex = [s, t];
    color3ub glColor3ub(r: u8, g: u8, b: u8) |gl| gl.color = [r, g, b, 255].map(|part| part as f32 / 255.0);
    color4ub glColor4ub(r: u8, g: u8, b: u8, a: u8) |gl| gl.color = [r, g, b, a].map(|part| part as f32 / 255.0);

    clear glClear(what: u32) |gl| gl.clear(what);
    clear_color glClearColor(r: f32, g: f32, b: f32, a: f32) |gl| {
        gl.clear_color = u32::from_le_bytes([r, g, b, a].map(|part| (part * 255.0 + 0.5) as u8));
    };
    clear_stencil glClearStencil(value: i32) |gl| gl.clear_stencil = value as u8;
    depth_mask glDepthMask(on: bool) |gl| gl.depth_write = on;
    /// All or nothing.
    color_mask glColorMask(r: bool, g: bool, b: bool, a: bool) |gl| gl.color_write = r && g && b && a;
    depth_func glDepthFunc(func: u32) |_gl| assert_eq!(func, LEQUAL);
    blend_func glBlendFunc(new: u32, old: u32) |gl| {
        gl.blend = match (new, old) {
            (SRC_ALPHA, ONE) => Blend::Add,
            (SRC_ALPHA, ONE_MINUS_SRC_ALPHA) => Blend::Mix,
            _ => unimplemented!("glBlendFunc({new}, {old})"),
        };
    };
    alpha_func glAlphaFunc(func: u32, limit: f32) |gl| {
        assert_eq!(func, GREATER);
        gl.alpha_above = limit;
    };
    stencil_op glStencilOp(fail: u32, zfail: u32, zpass: u32) |gl| {
        assert_eq!((fail, zfail), (KEEP, KEEP));
        gl.stencil.add = match zpass {
            INCR => 1,
            DECR => -1,
            _ => 0,
        };
    };
    stencil_func glStencilFunc(func: u32, value: i32, mask: u32) |gl| {
        assert_eq!(mask, 255);
        gl.stencil.skip = match func {
            ALWAYS => None,
            NOTEQUAL => Some(value as u8),
            _ => unimplemented!("glStencilFunc({func})"),
        };
    };
    stencil_mask glStencilMask(mask: u32) |_gl| assert_eq!(mask, 255);
    front_face glFrontFace(mode: u32) |gl| gl.clockwise = mode == CW;
    shade_model glShadeModel(mode: u32) |gl| gl.smooth = mode == SMOOTH;

    bind_texture glBindTexture(_target: u32, texture: u32) |gl| gl.texture = texture as usize;
    delete_texture glDeleteTextures(texture: u32) |gl| {
        if let Some(texture) = gl.textures.get_mut((texture as usize).wrapping_sub(1)) {
            *texture = None;
        }
    };
    tex_parameteri glTexParameteri(_target: u32, name: u32, value: i32) |gl| {
        let Some(texture) = gl.bound_texture() else { return };
        let value = value as u32;
        match name {
            TEXTURE_MAG_FILTER => texture.smooth = value == LINEAR,
            TEXTURE_MIN_FILTER => {
                texture.far = match value {
                    NEAREST => Far::Rough,
                    LINEAR => Far::Smooth,
                    _ => Far::Mipmaps,
                };
            }
            TEXTURE_WRAP_S => texture.clamp[0] = value == CLAMP,
            TEXTURE_WRAP_T => texture.clamp[1] = value == CLAMP,
            _ => unimplemented!("glTexParameteri({name})"),
        }
    };
}

/// Submits a complete textured corner with one renderer-state borrow.
/// In playtests, retain the original recorded calls and their exact order.
pub(crate) fn colored_tex_vertex(xyz: [f32; 3], uv: [f32; 2], rgb: [u8; 3]) {
    if playtest::active() {
        color3ub(rgb[0], rgb[1], rgb[2]);
        tex_coord2f(uv[0], uv[1]);
        vertex3f(xyz[0], xyz[1], xyz[2]);
        return;
    }
    with(|gl| {
        gl.color = [rgb[0], rgb[1], rgb[2], 255].map(|part| part as f32 / 255.0);
        gl.tex = uv;
        gl.vertex(xyz);
    });
}

/// Cached screen positions are only shared within one camera, layer and viewport.
/// Clipped triangles keep the existing polygon path, including its positive w guard.
pub(crate) struct MeshProjection(Vec<Option<([f32; 4], Option<Corner>)>>);

impl MeshProjection {
    pub(crate) fn new(vertices: usize) -> Self {
        Self(vec![None; vertices])
    }
}

#[derive(Clone, Copy)]
pub(crate) struct MeshCorner {
    pub(crate) id: u16,
    pub(crate) xyz: [f32; 3],
    pub(crate) uv: [f32; 2],
    /// None for outlines, whose current state is left untouched.
    pub(crate) rgb: Option<[u8; 3]>,
}

pub(crate) fn projected_triangles(cache: &mut MeshProjection, triangles: impl Iterator<Item = [MeshCorner; 3]>) {
    with(|gl| {
        if !gl.visible {
            return;
        }
        let Some(canvas) = gl.canvas.as_ref() else { return };
        let paint = gl.paint(canvas.size().1 as i32 * gl.zoom);
        gl.canvas.as_mut().unwrap().set_paint(paint);
        let matrix = *gl.combined.get_or_insert_with(|| {
            let [model_view, projection, _] = &gl.stacks;
            multiplied(projection.last().unwrap(), model_view.last().unwrap())
        });
        for triangle in triangles {
            let mut vertices = [Vertex::default(); 3];
            let mut mapped = [None; 3];
            for (i, corner) in triangle.into_iter().enumerate() {
                if let Some(rgb) = corner.rgb {
                    gl.color = [rgb[0], rgb[1], rgb[2], 255].map(|v| v as f32 / 255.0);
                    gl.tex = corner.uv;
                }
                let (place, screen) = if let Some(entry) = cache.0[corner.id as usize] {
                    entry
                } else {
                    let [x, y, z] = corner.xyz;
                    let place =
                        std::array::from_fn(|i| matrix[i] * x + matrix[i + 4] * y + matrix[i + 8] * z + matrix[i + 12]);
                    let vertex = Vertex { place, tex: [0.0; 2], color: [0.0; 4] };
                    let mapped = (vertex.projectable() && vertex.is_near()).then(|| gl.corner(&vertex));
                    let entry = (place, mapped);
                    cache.0[corner.id as usize] = Some(entry);
                    entry
                };
                vertices[i] = Vertex { place, tex: gl.tex, color: gl.color };
                mapped[i] = screen;
            }
            if let [Some(a), Some(b), Some(c)] = mapped {
                let color = vertices[2].color;
                let screens = [a, b, c];
                let corners = std::array::from_fn(|i| {
                    let mut corner = screens[i];
                    let vertex = vertices[i];
                    corner.tex = vertex.tex.map(|v| v * corner.over_w);
                    let rgb = if gl.smooth { vertex.color } else { color };
                    corner.color = rgb.map(|v| v * corner.over_w);
                    corner
                });
                let size = double_size(&corners);
                if size != 0 && (!gl.cull_on || (size > 0) == gl.clockwise) {
                    gl.canvas.as_mut().unwrap().triangle(corners);
                }
            } else {
                gl.triangle(vertices, vertices[2].color);
            }
        }
    });
}

/// Queue the static resident room geometry; only camera and visibility change per frame.
pub(crate) fn resident_triangles(
    vertices: Arc<Vec<super::raster::ResidentVertex>>,
    hidden: [u32; 8],
    line_size: f32,
    outline: bool,
    preserve_state: bool,
) {
    use super::raster::{RawMeshState, ResidentState};
    with(|gl| {
        if !gl.visible {
            return;
        }
        let Some(canvas) = gl.canvas.as_ref() else { return };
        let height = canvas.size().1 as i32 * gl.zoom;
        let paint = gl.paint(height);
        gl.canvas.as_mut().unwrap().set_paint(paint);
        let matrix = *gl.combined.get_or_insert_with(|| {
            let [model_view, projection, _] = &gl.stacks;
            multiplied(projection.last().unwrap(), model_view.last().unwrap())
        });
        let raster = RawMeshState {
            viewport: gl.viewport.map(|v| v as f32),
            depth_range: gl.depth_range,
            window_height: height as f32,
            zoom: gl.zoom,
            cull_on: gl.cull_on,
            clockwise: gl.clockwise,
        };
        if let Some(last) = vertices
            .iter()
            .rev()
            .find(|v| !outline && !preserve_state && hidden[v.owner as usize / 32] & (1 << (v.owner % 32)) == 0)
        {
            gl.color = last.color;
            gl.tex = last.uv;
        }
        gl.canvas
            .as_mut()
            .unwrap()
            .resident_mesh(ResidentState { raster, matrix, hidden, line_size, outline }, vertices);
    });
}

/// CPU fallback uses the exact original clipping rules on resident geometry.
pub(super) fn resident_fallback(
    state: super::raster::ResidentState,
    vertices: &[super::raster::ResidentVertex],
) -> Vec<[Corner; 3]> {
    use super::raster::RawMeshVertex;
    let mut output = Vec::new();
    let mut polygon = Vec::with_capacity(12);
    let mut inside = Vec::with_capacity(12);
    for triangle in vertices.as_chunks::<3>().0 {
        let owner = triangle[0].owner as usize;
        if state.hidden[owner / 32] & (1u32 << (owner % 32)) != 0 {
            continue;
        }
        let m = state.matrix;
        let corners = triangle.map(|p| {
            let [x, y, z] =
                if state.outline { std::array::from_fn(|i| p.xyz[i] + p.normal[i] * state.line_size) } else { p.xyz };
            Vertex {
                place: std::array::from_fn(|i| m[i] * x + m[i + 4] * y + m[i + 8] * z + m[i + 12]),
                tex: p.uv,
                color: if state.outline { [0., 0., 0., 1.] } else { p.color },
            }
        });
        if corners.iter().any(|v| !v.place.iter().all(|x| x.is_finite())) {
            continue;
        }
        if (0..SIDES).any(|side| corners.iter().all(|v| v.distance(side) < 0.0)) {
            continue;
        }
        polygon.clear();
        polygon.extend(corners);
        for side in 0..SIDES {
            if polygon.iter().all(|v| v.distance(side) >= 0.0) {
                continue;
            }
            inside.clear();
            let mut previous = polygon.last().unwrap();
            let mut outside = previous.distance(side) < 0.0;
            for v in &polygon {
                let distance = v.distance(side);
                if outside != (distance < 0.0) {
                    inside.push(previous.cut(v, side));
                }
                if distance >= 0.0 {
                    inside.push(*v);
                }
                previous = v;
                outside = distance < 0.0;
            }
            std::mem::swap(&mut polygon, &mut inside);
            if polygon.len() < 3 {
                break;
            }
        }
        if polygon.len() < 3 || polygon.iter().any(|v| !v.projectable()) {
            continue;
        }
        let corner = |v: &Vertex| state.raster.corner(RawMeshVertex { clip: v.place, uv: v.tex, color: v.color });
        let first = corner(&polygon[0]);
        let mut before = corner(&polygon[1]);
        for v in &polygon[2..] {
            let next = corner(v);
            output.push([first, before, next]);
            before = next;
        }
    }
    output
}

/// Submit already cached native room corners without reborrowing renderer state for each corner.
/// The caller uses this only outside recorded playtests.
pub(crate) fn colored_tex_vertices(corners: impl Iterator<Item = ([f32; 3], [f32; 2], [u8; 3])>) {
    with(|gl| {
        for (xyz, uv, rgb) in corners {
            gl.color = [rgb[0], rgb[1], rgb[2], 255].map(|part| part as f32 / 255.0);
            gl.tex = uv;
            gl.vertex(xyz);
        }
    });
}

pub(crate) fn vertex_positions(corners: impl Iterator<Item = [f32; 3]>) {
    with(|gl| {
        for xyz in corners {
            gl.vertex(xyz);
        }
    });
}

pub(crate) fn summarize_depth() {
    with(|gl| {
        if let Some(canvas) = gl.canvas.as_mut() {
            canvas.summarize_depth();
        }
    });
}

pub fn load_matrix(matrix: &[f32; 16]) {
    if playtest::active() {
        drawing::call("glLoadMatrixf", &matrix.map(Into::into));
    }
    with(|gl| *gl.matrix() = *matrix);
}

pub fn mult_matrix(matrix: &[f32; 16]) {
    if playtest::active() {
        drawing::call("glMultMatrixf", &matrix.map(Into::into));
    }
    with(|gl| gl.multiply(*matrix));
}

/// Gives [`MODELVIEW_MATRIX`] or [`PROJECTION_MATRIX`].
pub fn get_matrix(name: u32) -> [f32; 16] {
    with(|gl| *gl.stacks[(name - MODELVIEW_MATRIX) as usize].last().unwrap())
}

pub fn get_depth_range() -> [f32; 2] {
    with(|gl| gl.depth_range)
}

pub fn get_viewport() -> [i32; 4] {
    with(|gl| gl.viewport)
}

/// Gives the number of a new texture.
pub fn gen_texture() -> u32 {
    if playtest::active() {
        drawing::call("glGenTextures", &[]);
    }
    with(|gl| {
        gl.textures.push(Some(Arc::default()));
        gl.textures.len() as u32
    })
}

/// Sets the picture of a texture.  It has 3 (RGB) or 4 (RGBA) bytes per pixel, with nothing between the rows
/// (the real OpenGL expects each row to start at a multiple of 4 bytes).
pub fn tex_image(level: i32, channels: u32, w: i32, h: i32, pixels: &[u8]) {
    if playtest::active() {
        drawing::tex_image(level, channels, w, h, pixels);
    }
    let picture = Level::new(w.max(0) as usize, h.max(0) as usize, channels as usize, pixels);
    with(|gl| {
        let Some(texture) = gl.bound_texture() else { return };
        let level = level as usize;
        if texture.levels.len() <= level {
            texture.levels.resize_with(level + 1, Level::default);
        }
        texture.levels[level] = picture;
    });
}

// ---- how it works

fn rotation(angle: f32, axis: [f32; 3]) -> Matrix {
    let length = axis.iter().fold(0.0, |sum, v| sum + v * v) as f64;
    let [x, y, z] = axis.map(|v| v / length.sqrt() as f32);
    let angle = angle as f64 * std::f64::consts::PI / 180.0;
    let (c, s) = (angle.cos() as f32, angle.sin() as f32);
    let d = 1.0 - c;
    [
        x * x * d + c,
        y * x * d + z * s,
        x * z * d - y * s,
        0.0,
        x * y * d - z * s,
        y * y * d + c,
        y * z * d + x * s,
        0.0,
        x * z * d + y * s,
        y * z * d - x * s,
        z * z * d + c,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
    ]
}

/// The first matrix is what happens last.
fn multiplied(last: &Matrix, first: &Matrix) -> Matrix {
    std::array::from_fn(|i| {
        let (column, row) = (i / 4, i % 4);
        (0..4).fold(0.0, |sum, k| sum + last[k * 4 + row] * first[column * 4 + k])
    })
}

impl Gl {
    /// The one that changes now.
    fn matrix(&mut self) -> &mut Matrix {
        self.combined = None;
        self.stacks[self.mode].last_mut().unwrap()
    }

    fn multiply(&mut self, by: Matrix) {
        let matrix = self.matrix();
        *matrix = multiplied(matrix, &by);
    }

    fn turn(&mut self, what: u32, on: bool) {
        match what {
            TEXTURE_2D => self.texture_on = on,
            BLEND => self.blend_on = on,
            DEPTH_TEST => self.depth_on = on,
            STENCIL_TEST => self.stencil_on = on,
            ALPHA_TEST => self.alpha_on = on,
            CULL_FACE => self.cull_on = on,
            LIGHTING if !on => {}
            _ => unimplemented!("glEnable({what})"),
        }
    }

    fn bound_texture(&mut self) -> Option<&mut Texture> {
        // If it was used in this frame, then that keeps the old one
        self.textures.get_mut(self.texture.wrapping_sub(1))?.as_mut().map(Arc::make_mut)
    }

    fn clear(&mut self, what: u32) {
        if let Some(canvas) = self.canvas.as_mut().filter(|_| self.visible) {
            canvas.clear(
                (what & COLOR_BUFFER_BIT != 0 && self.color_write).then_some(self.clear_color),
                what & DEPTH_BUFFER_BIT != 0 && self.depth_write,
                (what & STENCIL_BUFFER_BIT != 0).then_some(self.clear_stencil),
            );
        }
    }

    /// Everything that was turned on.
    fn paint(&self, height: i32) -> Paint {
        let texture = self.textures.get(self.texture.wrapping_sub(1)).cloned().flatten();
        let [x, y, w, h] = self.viewport;
        Paint {
            texture: texture.filter(|_| self.texture_on),
            blend: self.blend_on.then_some(self.blend),
            depth_test: self.depth_on,
            depth_write: self.depth_write,
            stencil: self.stencil_on.then_some(self.stencil),
            alpha_above: self.alpha_on.then_some(self.alpha_above),
            color_write: self.color_write,
            // The viewport counts from the bottom, in pixels of the window
            area: [x, height - y - h, x + w, height - y].map(|edge| edge / self.zoom),
        }
    }

    fn vertex(&mut self, [x, y, z]: [f32; 3]) {
        if !self.visible {
            return;
        }
        let m = self.combined.get_or_insert_with(|| {
            let [model_view, projection, _] = &self.stacks;
            multiplied(projection.last().unwrap(), model_view.last().unwrap())
        });
        let place = std::array::from_fn(|i| m[i] * x + m[i + 4] * y + m[i + 8] * z + m[i + 12]);
        self.vertices.push(Vertex { place, tex: self.tex, color: self.color });
    }

    fn draw_shape(&mut self) {
        let Some(canvas) = self.canvas.as_ref().filter(|_| self.visible) else { return };
        let paint = self.paint(canvas.size().1 as i32 * self.zoom);
        self.canvas.as_mut().unwrap().set_paint(paint);
        let vertices = std::mem::take(&mut self.vertices);
        let count = vertices.len();
        match self.shape {
            // If it's flat, then the last corner of each triangle decides about the color
            TRIANGLES => {
                for triangle in vertices.as_chunks::<3>().0 {
                    self.triangle(*triangle, triangle[2].color);
                }
            }
            TRIANGLE_STRIP => {
                for i in 2..count {
                    // Every other one is the other way around
                    let (a, b) = (i - 2 + i % 2, i - 1 - i % 2);
                    self.triangle([vertices[a], vertices[b], vertices[i]], vertices[i].color);
                }
            }
            TRIANGLE_FAN => {
                for i in 2..count {
                    self.triangle([vertices[0], vertices[i - 1], vertices[i]], vertices[i].color);
                }
            }
            QUADS => {
                for quad in vertices.as_chunks::<4>().0 {
                    self.triangle([quad[0], quad[1], quad[2]], quad[3].color);
                    self.triangle([quad[0], quad[2], quad[3]], quad[3].color);
                }
            }
            LINES => {
                for ends in vertices.as_chunks::<2>().0 {
                    self.line(*ends);
                }
            }
            LINE_LOOP => {
                for i in 0..count {
                    self.line([vertices[i], vertices[(i + 1) % count]]);
                }
            }
            shape => unimplemented!("glBegin({shape})"),
        }
        // Keeps the memory for the next one
        self.vertices = vertices;
        self.vertices.clear();
    }

    fn triangle(&mut self, mut corners: [Vertex; 3], color: [f32; 4]) {
        if corners.iter().any(|vertex| !vertex.place.iter().all(|part| part.is_finite())) {
            return;
        }
        if !self.smooth {
            corners.iter_mut().for_each(|corner| corner.color = color);
        }
        if corners.iter().all(Vertex::is_near) {
            return self.fan(&corners);
        }
        // A shared outside plane proves that the whole triangle is invisible.
        // Avoid allocating and clipping the polygon when no part can be drawn.
        if (0..SIDES).any(|side| corners.iter().all(|corner| corner.distance(side) < 0.0)) {
            return;
        }
        self.clip_reusing_buffers(corners);
    }

    fn clip_reusing_buffers(&mut self, corners: [Vertex; 3]) {
        let mut polygon = Vec::with_capacity(12);
        polygon.extend(corners);
        let mut inside = Vec::with_capacity(12);
        for side in 0..SIDES {
            if polygon.iter().all(|corner| corner.distance(side) >= 0.0) {
                continue;
            }
            inside.clear();
            let mut before = polygon.last().unwrap();
            let mut before_outside = before.distance(side) < 0.0;
            for corner in &polygon {
                let distance = corner.distance(side);
                let outside = distance < 0.0;
                if before_outside != outside {
                    inside.push(before.cut(corner, side));
                }
                if distance >= 0.0 {
                    inside.push(*corner);
                }
                before = corner;
                before_outside = outside;
            }
            std::mem::swap(&mut polygon, &mut inside);
            if polygon.len() < 3 {
                return;
            }
        }
        self.fan(&polygon);
    }

    /// Draws a polygon that can be seen, if it's turned the right way.
    fn fan(&mut self, polygon: &[Vertex]) {
        // Clipped polygons must have a finite, positive projective divisor.
        if polygon.iter().any(|vertex| !vertex.projectable()) {
            return;
        }
        let first = self.corner(&polygon[0]);
        let mut before = self.corner(&polygon[1]);
        for vertex in &polygon[2..] {
            let next = self.corner(vertex);
            let corners = [first, before, next];
            before = next;
            let size = double_size(&corners);
            // Only the front is visible
            if size == 0 || self.cull_on && (size > 0) != self.clockwise {
                continue;
            }
            self.canvas.as_mut().unwrap().triangle(corners);
        }
    }

    fn line(&mut self, mut ends: [Vertex; 2]) {
        if ends.iter().any(|vertex| !vertex.place.iter().all(|part| part.is_finite())) {
            return;
        }
        if !self.smooth {
            ends[0].color = ends[1].color;
        }
        for side in 0..SIDES {
            match ends.map(|end| end.distance(side) < 0.0) {
                [true, true] => return,
                [true, false] => ends[0] = ends[0].cut(&ends[1], side),
                [false, true] => ends[1] = ends[0].cut(&ends[1], side),
                [false, false] => {}
            }
        }
        if ends.iter().any(|vertex| !vertex.projectable()) {
            return;
        }
        let ends = ends.map(|end| self.corner(&end));
        self.canvas.as_mut().unwrap().line(ends);
    }

    /// Finds out where on the picture a corner is.
    fn corner(&self, vertex: &Vertex) -> Corner {
        let [x, y, z, w] = vertex.place;
        let over_w = 1.0 / w;
        let [left, bottom, width, height] = self.viewport.map(|value| value as f32);
        let window_height = (self.canvas.as_ref().map_or(0, |canvas| canvas.size().1) as i32 * self.zoom) as f32;
        let grid = |pixels: f32| (pixels * (GRID / self.zoom) as f32 + 0.5).floor() as i32;
        let [near, far] = self.depth_range;
        Corner {
            x: grid(left + (x * over_w + 1.0) * 0.5 * width),
            y: grid(window_height - bottom - (y * over_w + 1.0) * 0.5 * height),
            depth: near + (z * over_w + 1.0) * 0.5 * (far - near),
            over_w,
            tex: vertex.tex.map(|value| value * over_w),
            color: vertex.color.map(|value| value * over_w),
        }
    }
}

/// Things are cut off at the near and far ends of what's visible.  On the other sides there's some
/// room, because everything outside of the picture is left out anyway.
const SIDES: usize = 7;
const ROOM: f32 = 4.0;
const MIN_PROJECTIVE_W: f32 = 1.0e-6;

impl Vertex {
    /// The projected coordinates must have a finite positive divisor.
    fn projectable(&self) -> bool {
        let w = self.place[3];
        w > 0.0 && w.recip().is_finite() && self.place.iter().all(|part| part.is_finite())
    }
    /// How far inside of a side it is.  Negative if it's outside.
    fn distance(&self, side: usize) -> f32 {
        let [x, y, z, w] = self.place;
        match side {
            // Nothing can be divided by zero
            0 => w - MIN_PROJECTIVE_W,
            1 => w + z,
            2 => w - z,
            3 => w * ROOM + x,
            4 => w * ROOM - x,
            5 => w * ROOM + y,
            _ => w * ROOM - y,
        }
    }

    /// TRUE if nothing has to be cut off.
    fn is_near(&self) -> bool {
        (0..SIDES).all(|side| self.distance(side) >= 0.0)
    }

    /// The place between two corners where a side is.
    fn cut(&self, other: &Vertex, side: usize) -> Vertex {
        // Always from the inside to the outside, so that triangles next to each other fit together
        let (inside, outside) = if self.distance(side) < 0.0 { (other, self) } else { (self, other) };
        let (a, b) = (inside.distance(side), outside.distance(side));
        let part = a / (a - b);
        let between = |a: f32, b: f32| a + (b - a) * part;
        let mut place = std::array::from_fn(|i| between(inside.place[i], outside.place[i]));
        // Interpolating large, opposite-sign distances can round the positive
        // camera-plane boundary down to zero. The intersection is on that plane.
        if side == 0 {
            place[3] = MIN_PROJECTIVE_W;
        }
        Vertex {
            place,
            tex: std::array::from_fn(|i| between(inside.tex[i], outside.tex[i])),
            color: std::array::from_fn(|i| between(inside.color[i], outside.color[i])),
        }
    }
}

#[cfg(all(test, feature = "gpu-renderer"))]
pub(crate) fn draw_gpu_glium(
    display: &glium::backend::glutin::Display<glium::glutin::surface::WindowSurface>,
    renderer: &mut super::raster::gpu_glium::GpuRenderer,
) -> Result<(usize, usize), String> {
    with(|gl| {
        renderer.render(
            display,
            &super::raster::gpu_glium::GpuFrame::from_canvas(gl.canvas.as_ref().expect("display must be initialized")),
        )
    })
}
#[cfg(feature = "gpu-renderer")]
pub(crate) fn gpu_frame() -> Option<super::raster::gpu_glium::GpuFrame> {
    with(|gl| gl.canvas.as_ref().map(super::raster::gpu_glium::GpuFrame::from_canvas))
}
#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: i32 = 100;

    #[test]
    fn resident_mesh_keeps_clipping_winding_and_depth() {
        let points = [
            [-0.8, -0.8, -2.0],
            [0.8, -0.8, -2.0],
            [0.0, 0.8, -2.0],
            [0.4, 0.4, -0.4],
            [100.0, 0.0, -2.0],
            [-100.0, 0.0, -2.0],
        ];
        let mesh = || {
            let ids = [[0, 1, 2], [1, 3, 2], [0, 4, 2], [5, 0, 2]];
            (0..800)
                .flat_map(|_| ids)
                .map(|face| {
                    face.map(|id| MeshCorner {
                        id: id as u16,
                        xyz: points[id],
                        uv: [id as f32 / 6.0, 0.0],
                        rgb: Some([40 + id as u8 * 25, id as u8 * 20, 200]),
                    })
                })
                .collect::<Vec<_>>()
        };
        for smooth in [true, false] {
            let draw = |mode| {
                start();
                disable(BLEND);
                disable(TEXTURE_2D);
                enable(DEPTH_TEST);
                depth_mask(true);
                disable(CULL_FACE);
                shade_model(if smooth { SMOOTH } else { FLAT });
                matrix_mode(PROJECTION);
                load_identity();
                frustum(-1.0, 1.0, -1.0, 1.0, 1.0, 100.0);
                let triangles = mesh();
                if mode == 1 {
                    let vertices = triangles
                        .into_iter()
                        .flatten()
                        .map(|corner| {
                            let rgb = corner.rgb.unwrap();
                            super::super::raster::ResidentVertex {
                                xyz: corner.xyz,
                                normal: [0.; 3],
                                uv: corner.uv,
                                color: [rgb[0], rgb[1], rgb[2], 255].map(|v| v as f32 / 255.0),
                                owner: 0,
                            }
                        })
                        .collect::<Vec<_>>();
                    resident_triangles(Arc::new(vertices), [0; 8], 0., false, false);
                } else {
                    begin(TRIANGLES);
                    for corner in triangles.into_iter().flatten() {
                        colored_tex_vertex(corner.xyz, corner.uv, corner.rgb.unwrap());
                    }
                    end();
                }
                let mut pixels = Vec::new();
                show::<()>(|_, colors| {
                    pixels.extend_from_slice(colors);
                    Ok(())
                })
                .unwrap();
                pixels
            };
            let baseline = draw(0);
            if smooth {
                assert_eq!(baseline, draw(1));
            }
        }
    }

    #[test]
    fn camera_plane_keeps_a_positive_projective_divisor() {
        let a = Vertex { place: [0.0, 0.0, 0.0, 32768.0], tex: [0.0; 2], color: [1.0; 4] };
        let b = Vertex { place: [0.0, 0.0, 0.0, -32768.0], tex: [0.0; 2], color: [1.0; 4] };
        let cut = a.cut(&b, 0);
        assert_eq!(cut.place[3], MIN_PROJECTIVE_W);
        assert!(cut.place[3].recip().is_finite());
        assert_eq!(b.cut(&a, 0).place, cut.place);
    }

    /// Starts with a black picture that goes from 0 to 100, with y up.
    fn start() {
        resize(SIZE as u32, SIZE as u32);
        viewport(0, 0, SIZE, SIZE);
        matrix_mode(PROJECTION);
        load_identity();
        ortho(0.0, SIZE as f64, 0.0, SIZE as f64, -1.0, 1.0);
        matrix_mode(MODELVIEW);
        load_identity();
        clear_color(0.0, 0.0, 0.0, 1.0);
        clear(COLOR_BUFFER_BIT | DEPTH_BUFFER_BIT | STENCIL_BUFFER_BIT);
    }

    /// The red part of each pixel, from top to bottom.
    fn picture() -> Vec<u8> {
        let mut picture = vec![];
        let result: Result<(), ()> = show(|_, colors| {
            picture.extend(colors.iter().map(|color| *color as u8));
            Ok(())
        });
        assert_eq!((result, picture.len()), (Ok(()), (SIZE * SIZE) as usize));
        picture
    }

    fn square(from: f32, to: f32, z: f32) {
        begin(QUADS);
        for (x, y) in [(from, from), (to, from), (to, to), (from, to)] {
            vertex3f(x, y, z);
        }
        end();
    }

    #[test]
    fn indexed_fallback_preserves_pixels_depth_and_clipping() {
        let points = [
            [-0.8, -0.8, -2.],
            [0.8, -0.8, -2.],
            [0., 0.8, -2.],
            [0.3, 0.1, -0.3],
            [120., 0., -2.],
            [-0.2, 0.7, -2.2],
            [f32::NAN, 0., -2.],
        ];
        let draw = |indexed: bool, cull: bool| {
            start();
            disable(TEXTURE_2D);
            enable(DEPTH_TEST);
            depth_mask(true);
            enable(BLEND);
            blend_func(SRC_ALPHA, ONE_MINUS_SRC_ALPHA);
            if cull {
                enable(CULL_FACE);
            } else {
                disable(CULL_FACE);
            }
            matrix_mode(PROJECTION);
            load_identity();
            frustum(-1., 1., -1., 1., 1., 100.);
            for pass in [0, 1] {
                color4ub(180, 50 + pass * 30, 210, 117);
                let tris = [[0, 1, 2], [0, 2, 2], [0, 1, 3], [4, 1, 2], [2, 5, 0], [6, 1, 0], [2, 1, 0]];
                if indexed {
                    layer(points.len(), |layer| {
                        for (k, tri) in tris.iter().enumerate() {
                            let ids = tri.map(|v| layer.vertex(v, || points[v], Some([k as f32, v as f32])));
                            layer.triangle(ids);
                        }
                    });
                } else {
                    begin(TRIANGLES);
                    for (k, tri) in tris.iter().enumerate() {
                        for &v in tri {
                            tex_coord2f(k as f32, v as f32);
                            let [x, y, z] = points[v];
                            vertex3f(x, y, z);
                        }
                    }
                    end();
                }
                begin(LINES);
                vertex3f(-1., 0., -3.);
                vertex3f(1., 0., -3.);
                end();
            }
            let mut pixels = Vec::new();
            show(|_, colors| {
                pixels.extend_from_slice(colors);
                Ok::<(), ()>(())
            })
            .unwrap();
            assert!(pixels.iter().any(|p| p & 255 != 0));
            pixels
        };
        for cull in [false, true] {
            assert_eq!(draw(false, cull), draw(true, cull));
        }
    }

    #[test]
    fn neighbors_have_no_gaps_and_no_overlap() {
        for middle in [[50.0, 50.0], [33.3, 71.9], [0.51, 99.2], [12.625, 12.125]] {
            start();
            enable(BLEND);
            blend_func(SRC_ALPHA, ONE);
            color4ub(10, 10, 10, 255);
            begin(TRIANGLE_FAN);
            vertex2f(middle[0], middle[1]);
            // Around the edge of the picture, and a bit outside
            for i in 0..=36 {
                let (y, x) = (i as f32 * 10.0).to_radians().sin_cos();
                vertex2f(50.0 + x * 80.0, 50.0 + y * 80.0);
            }
            end();
            assert!(picture().iter().all(|color| *color == 10), "{middle:?}");
        }
    }

    #[test]
    fn the_floor_goes_on_behind_the_camera() {
        start();
        matrix_mode(PROJECTION);
        load_identity();
        frustum(-1.0, 1.0, -1.0, 1.0, 1.0, 1.0e6);
        color3ub(200, 0, 0);
        begin(QUADS);
        for (x, z) in [(-1.0e5, 1.0e5), (1.0e5, 1.0e5), (1.0e5, -1.0e5), (-1.0e5, -1.0e5)] {
            vertex3f(x, -10.0, z);
        }
        end();
        let picture = picture();
        let (sky, floor) = picture.split_at(picture.len() / 2);
        assert!(sky.iter().all(|color| *color == 0));
        assert!(floor.iter().all(|color| *color == 200));
    }

    #[test]
    fn only_the_nearest_thing_is_visible() {
        start();
        enable(DEPTH_TEST);
        color3ub(100, 0, 0);
        square(20.0, 80.0, 0.5);
        color3ub(200, 0, 0);
        square(0.0, 100.0, 0.0);
        // Its back is turned to us
        enable(CULL_FACE);
        front_face(CW);
        color3ub(255, 0, 0);
        square(0.0, 100.0, 0.9);
        let picture = picture();
        let at = |x: usize, y: usize| picture[y * SIZE as usize + x];
        assert_eq!([at(19, 50), at(20, 50), at(79, 50), at(80, 50)], [200, 100, 100, 200]);
        assert_eq!([at(50, 19), at(50, 20), at(50, 79), at(50, 80)], [200, 100, 100, 200]);
    }

    #[test]
    fn small_textures_arent_skewed() {
        start();
        enable(TEXTURE_2D);
        bind_texture(TEXTURE_2D, gen_texture());
        tex_parameteri(TEXTURE_2D, TEXTURE_MAG_FILTER, NEAREST as i32);
        tex_parameteri(TEXTURE_2D, TEXTURE_MIN_FILTER, NEAREST as i32);
        // Only the red part of each texel is looked at
        tex_image(0, 3, 2, 2, &[10, 1, 2, 60, 3, 4, 110, 5, 6, 160, 7, 8]);
        color3ub(255, 255, 255);
        begin(QUADS);
        for (x, y) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            tex_coord2f(x, y);
            vertex2f(x * 100.0, y * 100.0);
        }
        end();
        let picture = picture();
        let at = |x: usize, y: usize| picture[y * SIZE as usize + x];
        assert_eq!([at(25, 75), at(75, 75), at(25, 25), at(75, 25)], [10, 60, 110, 160]);
    }

    #[test]
    fn shadows_darken_only_once() {
        start();
        // Count something without showing it
        enable(STENCIL_TEST);
        color_mask(false, false, false, false);
        stencil_op(KEEP, KEEP, INCR);
        stencil_func(ALWAYS, 0, 255);
        square(10.0, 60.0, 0.0);
        square(40.0, 90.0, 0.0);
        color_mask(true, true, true, true);
        stencil_op(KEEP, KEEP, KEEP);
        stencil_func(NOTEQUAL, 0, 255);
        color3ub(50, 0, 0);
        square(0.0, 100.0, 0.0);
        let picture = picture();
        let marked = picture.iter().filter(|color| **color == 50).count();
        assert_eq!(marked, 50 * 50 * 2 - 20 * 20);
        assert_eq!(picture.iter().filter(|color| **color == 0).count(), 100 * 100 - marked);
    }
}
