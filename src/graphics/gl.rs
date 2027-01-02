// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The drawing functions that the renderer uses.  They have the names and the behavior of OpenGL
//! 1.x, which the original game was made for, but there's no OpenGL behind them: this keeps the
//! state, and writes down the corners of the triangles together with it.  `gpu.rs` draws them in the
//! window, and `raster.rs` in memory.
//!
//! Only what the game needs is here.

use crate::graphics::raster::{
    point, Blend, Canvas, Far, Frame, Level, Paint, Point, ResidentState, ResidentVertex, Stencil, Texture, View,
    POINT_COLOR,
};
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

type Matrix = [f32; 16];
const IDENTITY: Matrix = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

struct Gl {
    canvas: Option<Canvas>,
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
    points: Vec<Point>,
    tex: [f32; 2],
    /// Red, green, blue, alpha
    color: [u8; 4],
    /// The number of the current [`View`], unless something in it changed
    view: Option<u32>,
}

thread_local! {
    static GL: RefCell<Gl> = RefCell::new(Gl {
        canvas: None,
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
        points: vec![],
        tex: [0.0; 2],
        color: [255; 4],
        view: None,
    });
}

fn with<T>(f: impl FnOnce(&mut Gl) -> T) -> T {
    GL.with_borrow_mut(f)
}

// ---- the picture

/// Starts with a new picture, for a window of this size.
pub fn resize(w: u32, h: u32) {
    with(|gl| {
        gl.canvas.get_or_insert_default().resize(w as usize, h as usize);
        gl.view = None;
    });
}

/// Gives the width and height of the picture.
pub fn size() -> (usize, usize) {
    with(|gl| gl.canvas.as_ref().map_or((0, 0), Canvas::size))
}

/// Lets the graphics card see what has to be drawn.  It stays there until [`skip`] or [`show`].
pub(crate) fn frame<T>(function: impl FnOnce(&Frame) -> T) -> Option<T> {
    with(|gl| gl.canvas.as_ref().map(|canvas| function(&canvas.frame())))
}

/// Finishes the picture in memory, and shows it from top to bottom.  The function gets the number of the
/// first row, and the colors of a few rows, with red in the lowest byte.
pub fn show<E>(function: impl FnMut(usize, &[u32]) -> Result<(), E>) -> Result<(), E> {
    with(|gl| {
        gl.view = None;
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
        gl.view = None;
        if let Some(canvas) = &mut gl.canvas {
            canvas.forget();
        }
    });
}

/// Render a non-colliding opaque doorway fill with exactly scoped state.
/// Restores state via the ordinary calls so software, GPU and replay draws
/// see the same transitions, regardless of the preceding particle pass.
pub(crate) fn draw_black_portal(opening: [[f32; 3]; 19]) {
    let (settings, depth_write, smooth, color) = with(|g| (
        [(TEXTURE_2D, g.texture_on), (BLEND, g.blend_on), (DEPTH_TEST, g.depth_on),
         (CULL_FACE, g.cull_on), (ALPHA_TEST, g.alpha_on), (STENCIL_TEST, g.stencil_on)],
        g.depth_write, g.smooth, g.color,
    ));
    for (cap, _) in settings {
        if cap == DEPTH_TEST { enable(cap); } else { disable(cap); }
    }
    depth_mask(true);
    shade_model(FLAT);
    color4ub(0, 0, 0, 255);
    begin(TRIANGLE_FAN);
    for [x, y, z] in opening {
        vertex3f(x, y, z);
    }
    end();
    for (cap, on) in settings {
        if on { enable(cap); } else { disable(cap); }
    }
    depth_mask(depth_write);
    shade_model(if smooth { SMOOTH } else { FLAT });
    color4ub(color[0], color[1], color[2], color[3]);
}

/// Scoped world-space UI pass, restoring the native renderer for each viewport.
pub(crate) fn with_world_overlay(textured: bool, depth_test: bool, draw: impl FnOnce()) {
    let (settings, depth_write, blend, color, texture, tex) = with(|g| (
        [(TEXTURE_2D, g.texture_on), (BLEND, g.blend_on), (DEPTH_TEST, g.depth_on),
         (CULL_FACE, g.cull_on), (ALPHA_TEST, g.alpha_on), (STENCIL_TEST, g.stencil_on)],
        g.depth_write, g.blend, g.color, g.texture, g.tex,
    ));
    for (cap, _) in settings {
        if cap == BLEND || (cap == TEXTURE_2D && textured) || (cap == DEPTH_TEST && depth_test) {
            enable(cap);
        } else { disable(cap); }
    }
    blend_func(SRC_ALPHA, ONE_MINUS_SRC_ALPHA);
    depth_mask(false);
    draw();
    for (cap, on) in settings {
        if on { enable(cap); } else { disable(cap); }
    }
    blend_func(SRC_ALPHA, match blend { Blend::Mix => ONE_MINUS_SRC_ALPHA, Blend::Add => ONE });
    depth_mask(depth_write);
    color4ub(color[0], color[1], color[2], color[3]);
    bind_texture(TEXTURE_2D, texture as u32);
    tex_coord2f(tex[0], tex[1]);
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
        gl.matrix();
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
    viewport glViewport(x: i32, y: i32, w: i32, h: i32) |gl| {
        gl.viewport = [x, y, w, h];
        gl.view = None;
    };
    depth_range glDepthRange(near: f64, far: f64) |gl| {
        gl.depth_range = [near as f32, far as f32];
        gl.view = None;
    };

    enable glEnable(what: u32) |gl| gl.turn(what, true);
    disable glDisable(what: u32) |gl| gl.turn(what, false);
    begin glBegin(shape: u32) |gl| {
        gl.shape = shape;
        gl.points.clear();
    };
    end glEnd() |gl| gl.draw_shape();
    vertex2f glVertex2f(x: f32, y: f32) |gl| gl.vertex([x, y, 0.0]);
    vertex3f glVertex3f(x: f32, y: f32, z: f32) |gl| gl.vertex([x, y, z]);
    tex_coord2f glTexCoord2f(s: f32, t: f32) |gl| gl.tex = [s, t];
    color3ub glColor3ub(r: u8, g: u8, b: u8) |gl| gl.color = [r, g, b, 255];
    color4ub glColor4ub(r: u8, g: u8, b: u8, a: u8) |gl| gl.color = [r, g, b, a];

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
        gl.view = None;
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
    colored_tex_vertices(std::iter::once((xyz, uv, rgb)));
}

/// Queue the static resident room geometry; only camera and visibility change per frame.
pub(crate) fn resident_triangles(
    vertices: Arc<Vec<ResidentVertex>>,
    hidden: [u32; 8],
    line_size: f32,
    outline: bool,
    preserve_state: bool,
) {
    with(|gl| {
        if !gl.visible || vertices.is_empty() {
            return;
        }
        let Some(canvas) = gl.canvas.as_ref() else { return };
        let height = canvas.size().1 as i32;
        let paint = gl.paint(height);
        gl.canvas.as_mut().unwrap().set_paint(paint);
        let (view, visible) = (gl.current_view(), gl.cull_on.then_some(gl.clockwise));
        if let Some(last) = vertices
            .iter()
            .rev()
            .find(|v| !outline && !preserve_state && hidden[v.owner as usize / 32] & (1 << (v.owner % 32)) == 0)
        {
            gl.color = last.color.map(|part| (part * 255.0).round() as u8);
            gl.tex = last.uv;
        }
        gl.canvas
            .as_mut()
            .unwrap()
            .resident_mesh(ResidentState { view, visible, hidden, line_size, outline }, vertices);
    });
}

/// Submit already cached native room corners without reborrowing renderer state for each corner.
/// The caller uses this only outside recorded playtests.
pub(crate) fn colored_tex_vertices(corners: impl Iterator<Item = ([f32; 3], [f32; 2], [u8; 3])>) {
    with(|gl| {
        for (xyz, uv, rgb) in corners {
            gl.color = [rgb[0], rgb[1], rgb[2], 255];
            gl.tex = uv;
            gl.vertex(xyz);
        }
    });
}

/// Submit one native textured primitive with a single renderer-state borrow.
/// Preserve its current paint and full RGBA (including translucent actors);
/// only UV and position change, exactly like tex_coord2f + vertex3f.
pub(crate) fn texture_vertices(corners: impl Iterator<Item = ([f32; 3], [f32; 2])>) {
    with(|gl| {
        for (xyz, uv) in corners {
            gl.tex = uv;
            gl.vertex(xyz);
        }
    });
}
/// Draws things with four corners.
pub(crate) fn quads<'a>(quads: impl Iterator<Item = &'a [[f32; 3]; 4]>) {
    if playtest::active() {
        for quad in quads {
            begin(TRIANGLE_FAN);
            quad.iter().for_each(|&[x, y, z]| vertex3f(x, y, z));
            end();
        }
        return;
    }
    begin(QUADS);
    vertex_positions(quads.flatten().copied());
    end();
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
        (self.combined, self.view) = (None, None);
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
            ALPHA_TEST => (self.alpha_on, self.view) = (on, None),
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

    /// From the room to the picture.
    fn combined(&mut self) -> Matrix {
        *self.combined.get_or_insert_with(|| {
            let [model_view, projection, _] = &self.stacks;
            multiplied(projection.last().unwrap(), model_view.last().unwrap())
        })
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
            // The viewport counts from the bottom
            area: [x, height - y - h, x + w, height - y],
        }
    }

    fn current_view(&mut self) -> View {
        View {
            matrix: self.combined(),
            viewport: self.viewport,
            depth_range: self.depth_range,
            alpha_above: self.alpha_on.then_some(self.alpha_above),
        }
    }

    /// The number of the current view.  Whoever asks makes sure that there's a canvas.
    fn view(&mut self) -> u32 {
        if let Some(view) = self.view {
            return view;
        }
        let view = self.current_view();
        let number = self.canvas.as_mut().map_or(0, |canvas| canvas.view(view));
        self.view = Some(number);
        number
    }

    fn vertex(&mut self, xyz: [f32; 3]) {
        if self.visible {
            let view = self.view();
            self.points.push(point(xyz, self.tex, self.color, view));
        }
    }

    /// Writes down the triangles or lines of the shape that was made.
    fn draw_shape(&mut self) {
        let Some(canvas) = self.canvas.as_ref().filter(|_| self.visible) else { return };
        let paint = self.paint(canvas.size().1 as i32);
        let visible = self.cull_on.then_some(self.clockwise);
        let canvas = self.canvas.as_mut().unwrap();
        canvas.set_paint(paint);
        let (points, count) = (&self.points, self.points.len());
        // If it's flat, then the last corner of each triangle decides about the color
        let is_flat = !self.smooth;
        match self.shape {
            TRIANGLES if !is_flat => canvas.triangles(visible, points.as_chunks::<3>().0.iter().copied()),
            TRIANGLES => canvas.triangles(visible, points.as_chunks::<3>().0.iter().map(|triangle| flat(*triangle, 2))),
            TRIANGLE_STRIP => {
                let triangle = |i: usize| {
                    // Every other one is the other way around
                    let triangle = [points[i - 2 + i % 2], points[i - 1 - i % 2], points[i]];
                    if is_flat {
                        flat(triangle, 2)
                    } else {
                        triangle
                    }
                };
                canvas.triangles(visible, (2..count).map(triangle));
            }
            TRIANGLE_FAN => {
                let triangle = |i: usize| {
                    let triangle = [points[0], points[i - 1], points[i]];
                    if is_flat {
                        flat(triangle, 2)
                    } else {
                        triangle
                    }
                };
                canvas.triangles(visible, (2..count).map(triangle));
            }
            QUADS => {
                let halves = |quad: &[Point; 4]| {
                    let quad = if is_flat { flat(*quad, 3) } else { *quad };
                    [[quad[0], quad[1], quad[2]], [quad[0], quad[2], quad[3]]]
                };
                canvas.triangles(visible, points.as_chunks::<4>().0.iter().flat_map(halves));
            }
            LINES | LINE_LOOP => {
                let line =
                    |[a, b]: [usize; 2]| if is_flat { flat([points[a], points[b]], 1) } else { [points[a], points[b]] };
                if self.shape == LINES {
                    canvas.lines((0..count / 2).map(|i| line([i * 2, i * 2 + 1])));
                } else {
                    canvas.lines((0..count).map(|i| line([i, (i + 1) % count])));
                }
            }
            shape => unimplemented!("glBegin({shape})"),
        }
        self.points.clear();
    }
}

/// Gives all corners the color of one of them.
fn flat<const N: usize>(mut points: [Point; N], from: usize) -> [Point; N] {
    let color = points[from][POINT_COLOR];
    points.iter_mut().for_each(|point| point[POINT_COLOR] = color);
    points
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
                    face.map(|id| (points[id], [id as f32 / 6.0, 0.0], [40 + id as u8 * 25, id as u8 * 20, 200]))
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
                        .map(|(xyz, uv, [r, g, b])| ResidentVertex {
                            xyz,
                            normal: [0.; 3],
                            uv,
                            color: [r, g, b, 255].map(|v| v as f32 / 255.0),
                            owner: 0,
                        })
                        .collect::<Vec<_>>();
                    resident_triangles(Arc::new(vertices), [0; 8], 0., false, false);
                } else {
                    begin(TRIANGLES);
                    for (xyz, uv, rgb) in triangles.into_iter().flatten() {
                        colored_tex_vertex(xyz, uv, rgb);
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
    fn talk_companion_overlay_over_wall_and_restore_depth() {
        start();
        disable(TEXTURE_2D); disable(BLEND); disable(CULL_FACE);
        enable(DEPTH_TEST); depth_mask(true);
        color4ub(80,0,0,255); square(10.,90.,0.5);
        // Marker behind a real depth occluder must remain hidden.
        with_world_overlay(false,true,||{color4ub(180,0,0,255);square(20.,80.,0.0);});
        // Speech is UI, so its glyph can cover the occluder.
        with_world_overlay(false,false,||{color4ub(240,0,0,255);square(40.,60.,0.0);});
        // Subsequent world drawing must still respect the wall.
        color4ub(120,0,0,255);square(0.,100.,0.0);
        let out=picture();
        assert_eq!(out[50*SIZE as usize+50],240);
        assert_eq!(out[30*SIZE as usize+30],80);
        assert_eq!(out[0],120);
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
