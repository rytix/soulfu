// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What there is to draw, and how to draw it in memory with all of the processor's cores.
//!
//! In the game, the graphics card draws (see `gpu.rs`).  The recorded games and the tests need a
//! picture that's the same on every computer, and that one comes from here.
//!
//! The picture is cut into bands of a few rows.  Everything that's drawn is only written down at
//! first, together with the bands that it touches.  Then [`Canvas::finish`] lets a few threads take
//! one band after the other, and draw what is in there, in the right order.  No two threads ever
//! need the same pixel, and the picture is the same no matter how many threads there are.

use crate::graphics::clip::Clipper;
use std::ops::Range;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

/// Rows in each band.
const BAND_ROWS: usize = 16;
/// Pixels that are drawn at once.
const N: usize = 8;
/// Corners are on a grid with this many steps per pixel.
pub const GRID: i32 = 256;
/// The farthest value in the depth buffer.
const MAX_DEPTH: u32 = (1 << 24) - 1;
/// More threads than this only get in each other's way.
const MAX_THREADS: usize = 16;
/// Width of a post-depth-pass summary tile, in pixels.
const DEPTH_TILE: usize = 16;

// ---- how things look

/// A picture that can be put on triangles.
#[derive(Clone, Default)]
pub struct Texture {
    /// The full size first, then smaller and smaller ones.  Not all textures have those.
    pub levels: Vec<Level>,
    /// How it looks from up close
    pub smooth: bool,
    /// How it looks from far away
    pub far: Far,
    /// FALSE if the picture repeats, for each direction
    pub clamp: [bool; 2],
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Far {
    #[default]
    Rough,
    Smooth,
    /// Mixes the smaller levels
    Mipmaps,
}

#[derive(Clone, Default)]
pub struct Level {
    w: i32,
    h: i32,
    /// Red is the lowest byte, alpha the highest
    pixels: Vec<u32>,
}

impl Level {
    /// Takes 3 (RGB) or 4 (RGBA) bytes per pixel.
    pub fn new(w: usize, h: usize, channels: usize, bytes: &[u8]) -> Level {
        let color = |color: &[u8]| {
            let alpha = color.get(3).copied().unwrap_or(255);
            u32::from_le_bytes([color[0], color[1], color[2], alpha])
        };
        let pixels: Vec<u32> = bytes.chunks_exact(channels).take(w * h).map(color).collect();
        assert_eq!(pixels.len(), w * h, "texture data too small");
        Level { w: w as i32, h: h as i32, pixels }
    }

    /// Gives the width and height.
    pub fn size(&self) -> (u32, u32) {
        (self.w as u32, self.h as u32)
    }

    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Blend {
    /// Covers what's behind it, as much as alpha says
    Mix,
    /// Adds light to it
    Add,
}

/// What to do with the numbers in the stencil buffer.
#[derive(Clone, Copy, PartialEq)]
pub struct Stencil {
    /// Pixels with this number stay as they are
    pub skip: Option<u8>,
    /// Goes up or down where something is drawn
    pub add: i8,
}

/// Everything about how to draw, except for the shape.
#[derive(Clone, Default)]
pub struct Paint {
    pub texture: Option<Arc<Texture>>,
    pub blend: Option<Blend>,
    pub depth_test: bool,
    pub depth_write: bool,
    pub stencil: Option<Stencil>,
    /// Only pixels with more alpha than this are drawn, from 0.0 to 1.0
    pub alpha_above: Option<f32>,
    /// FALSE if only the depth and the stencil change
    pub color_write: bool,
    /// The part of the picture to draw on: left, top, right, bottom
    pub area: [i32; 4],
}

impl PartialEq for Paint {
    fn eq(&self, other: &Paint) -> bool {
        let texture = match (&self.texture, &other.texture) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        texture
            && self.blend == other.blend
            && self.depth_test == other.depth_test
            && self.depth_write == other.depth_write
            && self.stencil == other.stencil
            && self.alpha_above == other.alpha_above
            && self.color_write == other.color_write
            && self.area == other.area
    }
}

/// A corner of a triangle, or an end of a line.
#[derive(Clone, Copy, Default)]
pub struct Corner {
    /// In steps of the [`GRID`], from the top left
    pub x: i32,
    pub y: i32,
    /// From 0.0 (near) to 1.0 (far)
    pub depth: f32,
    /// 1.0 divided by the distance.  The others are multiplied by this.
    pub over_w: f32,
    pub tex: [f32; 2],
    /// Red, green, blue, alpha, from 0.0 to 1.0
    pub color: [f32; 4],
}

/// Immutable vertices of a room material; the GPU keeps a resident vertex buffer.
#[derive(Clone, Copy)]
pub(crate) struct ResidentVertex {
    pub(crate) xyz: [f32; 3],
    pub(crate) normal: [f32; 3],
    pub(crate) uv: [f32; 2],
    pub(crate) color: [f32; 4],
    pub(crate) owner: u32,
}

/// How to draw a mesh that stays on the card.
#[derive(Clone, Copy)]
pub struct ResidentState {
    pub view: View,
    /// If only one side is visible: TRUE for the clockwise one
    pub visible: Option<bool>,
    /// One bit for each owner that isn't drawn
    pub hidden: [u32; 8],
    pub line_size: f32,
    pub outline: bool,
}

/// A corner where the game put it, in the coordinates of the room: its place, its place on the
/// texture, its color, and the number of its [`View`].  These are the bytes that the graphics card
/// gets, and that's why the `f32` are there as bits.
pub type Point = [u32; 7];
pub const POINT_COLOR: usize = 5;
const POINT_VIEW: usize = 6;

pub fn point([x, y, z]: [f32; 3], [s, t]: [f32; 2], color: [u8; 4], view: u32) -> Point {
    [x.to_bits(), y.to_bits(), z.to_bits(), s.to_bits(), t.to_bits(), u32::from_le_bytes(color), view]
}

/// Gives the place, the place on the texture, and the color.
pub fn unpacked(point: &Point) -> ([f32; 3], [f32; 2], [u8; 4]) {
    let [x, y, z, s, t] = [0, 1, 2, 3, 4].map(|i| f32::from_bits(point[i]));
    ([x, y, z], [s, t], point[POINT_COLOR].to_le_bytes())
}

/// How to look at the corners of the room.
#[derive(Clone, Copy, PartialEq)]
pub struct View {
    /// From the room to what's visible, which is between -w and w
    pub matrix: [f32; 16],
    /// The part of the picture that shows it: left, bottom, width, height
    pub viewport: [i32; 4],
    /// The nearest and the farthest value for the depth buffer
    pub depth_range: [f32; 2],
    /// The one of the [`Paint`]
    pub alpha_above: Option<f32>,
}

/// The game goes back to a view from before, but not farther than this.
const MANY_VIEWS: usize = 32;

/// What to do with the corners of a [`Command::Shape`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// If only one side is visible: TRUE for the clockwise one
    Triangles {
        visible: Option<bool>,
    },
    Lines,
}

/// Something to draw.  The paints are numbers in the list of the [`Frame`].
#[derive(Clone)]
pub(super) enum Command {
    Clear {
        color: Option<u32>,
        depth: bool,
        stencil: Option<u8>,
    },
    SummarizeDepth,
    /// The points from the first to the last number.  All of them have this view
    Shape {
        paint: u32,
        view: u32,
        kind: Kind,
        points: Range<u32>,
    },
    ResidentMesh {
        paint: u32,
        state: ResidentState,
        vertices: Arc<Vec<ResidentVertex>>,
    },
    /// Only for drawing in memory, which makes these two of the shapes and meshes
    Triangle {
        paint: u32,
        corners: [Corner; 3],
    },
    Line {
        paint: u32,
        ends: [Corner; 2],
    },
}

// ---- the picture

/// What has yet to be drawn on a picture, for the graphics card.
pub struct Frame<'a> {
    /// Width and height
    pub size: (usize, usize),
    pub(super) commands: &'a [Command],
    pub(super) paints: &'a [Paint],
    pub(super) views: &'a [View],
    pub(super) points: &'a [Point],
}

impl Frame<'_> {
    /// How many things there are to draw.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.commands.len()
    }
}

/// A picture, and what has yet to be drawn on it.
#[derive(Default)]
pub struct Canvas {
    picture: Arc<Picture>,
    /// Nobody, until it's needed
    crew: Option<Crew>,
}

#[derive(Default)]
struct Picture {
    w: usize,
    h: usize,
    /// None, until they're needed
    bands: Vec<Mutex<Band>>,
    commands: Vec<Command>,
    paints: Vec<Paint>,
    views: Vec<View>,
    points: Vec<Point>,
    /// The commands for each band
    lists: Vec<Vec<u32>>,
    /// The next band that nobody works on yet
    next: AtomicUsize,
}

struct Band {
    /// The first row
    top: usize,
    color: Vec<u32>,
    depth: Vec<u32>,
    stencil: Vec<u8>,
    depth_summary: Vec<u32>,
}

impl Canvas {
    fn picture(&mut self) -> &mut Picture {
        Arc::get_mut(&mut self.picture).expect("somebody is still drawing")
    }

    /// Starts over with a black picture.
    pub fn resize(&mut self, w: usize, h: usize) {
        *self.picture() = Picture { w, h, ..Picture::default() };
    }

    /// Capture the current nearest depth once before drawing expensive opaque colors.
    pub fn summarize_depth(&mut self) {
        #[cfg(test)]
        if std::env::var_os("RASTER_DEPTH_SUMMARY_OFF").is_some() {
            return;
        }
        let picture = self.picture();
        picture.add(Command::SummarizeDepth, 0..picture.h as i32);
    }

    pub fn clear(&mut self, color: Option<u32>, depth: bool, stencil: Option<u8>) {
        let picture = self.picture();
        let rows = 0..picture.h as i32;
        picture.add(Command::Clear { color, depth, stencil }, rows);
    }

    /// Changes how everything after this looks.
    pub fn set_paint(&mut self, paint: Paint) {
        let paints = &mut self.picture().paints;
        if paints.last() != Some(&paint) {
            paints.push(paint);
        }
    }

    /// Gives the number of a view, for the next points.
    pub fn view(&mut self, view: View) -> u32 {
        let views = &mut self.picture().views;
        if let Some(number) = views.iter().rposition(|old| *old == view).filter(|i| i + MANY_VIEWS >= views.len()) {
            return number as u32;
        }
        views.push(view);
        views.len() as u32 - 1
    }

    /// Draws triangles whose corners all have the same view.
    pub fn triangles(&mut self, visible: Option<bool>, triangles: impl Iterator<Item = [Point; 3]>) {
        self.shape(Kind::Triangles { visible }, triangles);
    }

    pub fn lines(&mut self, lines: impl Iterator<Item = [Point; 2]>) {
        self.shape(Kind::Lines, lines);
    }

    fn shape<const N: usize>(&mut self, kind: Kind, parts: impl Iterator<Item = [Point; N]>) {
        let picture = self.picture();
        let first = picture.points.len();
        picture.points.extend(parts.flatten());
        let last = picture.points.len() as u32;
        let Some(point) = picture.points.get(first) else { return };
        let (paint, view) = (picture.paints.len() as u32 - 1, point[POINT_VIEW]);
        // Shapes that only have other corners are drawn together
        if let Some(Command::Shape { paint: old_paint, view: old_view, kind: old_kind, points }) =
            picture.commands.last_mut()
        {
            if (*old_paint, *old_view, *old_kind) == (paint, view, kind) {
                points.end = last;
                return;
            }
        }
        picture.commands.push(Command::Shape { paint, view, kind, points: first as u32..last });
    }

    pub(super) fn resident_mesh(&mut self, state: ResidentState, vertices: Arc<Vec<ResidentVertex>>) {
        if vertices.is_empty() {
            return;
        }
        let picture = self.picture();
        let paint = picture.paints.len() as u32 - 1;
        let height = picture.h as i32;
        picture.add(Command::ResidentMesh { paint, state, vertices }, 0..height);
    }

    /// Everything that was asked for.
    pub fn frame(&self) -> Frame<'_> {
        let Picture { w, h, commands, paints, views, points, .. } = &*self.picture;
        Frame { size: (*w, *h), commands, paints, views, points }
    }

    /// Draws everything that was asked for.
    pub fn finish(&mut self) {
        let picture = self.picture();
        picture.make_bands();
        picture.make_triangles();
        picture.index_commands();
        self.crew.get_or_insert_with(Crew::new).work(&self.picture);
        self.picture().next = AtomicUsize::new(0);
        self.forget();
    }

    /// Forgets about everything that wasn't drawn yet.
    pub fn forget(&mut self) {
        let picture = self.picture();
        picture.commands.clear();
        picture.paints.clear();
        picture.views.clear();
        picture.points.clear();
        picture.lists.iter_mut().for_each(Vec::clear);
    }

    /// Gives the width and height of the picture.
    pub fn size(&self) -> (usize, usize) {
        (self.picture.w, self.picture.h)
    }

    /// Shows the finished picture, from top to bottom.  The function gets the number of the first
    /// row, and the colors of a few rows.
    pub fn show<E>(&mut self, mut function: impl FnMut(usize, &[u32]) -> Result<(), E>) -> Result<(), E> {
        self.picture().bands.iter_mut().try_for_each(|band| {
            let band = band.get_mut().expect("drawing failed");
            function(band.top, &band.color)
        })
    }
}

/// Twice the size of a triangle.  It's negative if its corners are in counterclockwise order.
pub fn double_size([a, b, c]: &[Corner; 3]) -> i64 {
    let (x1, y1) = ((b.x - a.x) as i64, (b.y - a.y) as i64);
    let (x2, y2) = ((c.x - a.x) as i64, (c.y - a.y) as i64);
    x1 * y2 - y1 * x2
}

/// The first row or column whose center isn't before a place on the grid.
fn first_center(place: i32) -> i32 {
    (place + GRID / 2 - 1).div_euclid(GRID)
}

// ---- the threads

/// The threads that draw.  They sleep between frames.
struct Crew {
    jobs: Vec<Sender<Arc<Picture>>>,
    /// TRUE for each thread that finished, FALSE if something went wrong
    finished: Receiver<bool>,
}

impl Crew {
    fn new() -> Crew {
        let threads = std::thread::available_parallelism().map_or(1, |threads| threads.get()).min(MAX_THREADS);
        let (finish, finished) = channel();
        // The thread that asks for the picture helps too
        let jobs = (1..threads).filter_map(|_| {
            let (job, jobs) = channel::<Arc<Picture>>();
            let finish = finish.clone();
            let work = move || {
                for picture in jobs {
                    let result = catch_unwind(AssertUnwindSafe(|| picture.draw_bands()));
                    drop(picture);
                    if finish.send(result.is_ok()).is_err() {
                        break;
                    }
                }
            };
            std::thread::Builder::new().name("drawing".into()).spawn(work).ok().map(|_| job)
        });
        Crew { jobs: jobs.collect(), finished }
    }

    fn work(&self, picture: &Arc<Picture>) {
        for job in &self.jobs {
            job.send(picture.clone()).expect("a drawing thread is gone");
        }
        picture.draw_bands();
        let results = self.jobs.iter().map(|_| self.finished.recv());
        // Wait for all of them, even if there was a problem
        let failures = results.filter(|result| *result != Ok(true)).count();
        assert_eq!(failures, 0, "drawing failed");
    }
}

impl Picture {
    /// Starts with a black picture, if there's none yet.
    fn make_bands(&mut self) {
        if !self.bands.is_empty() {
            return;
        }
        let (w, h) = (self.w, self.h);
        let bands = (0..h).step_by(BAND_ROWS).map(|top| {
            let pixels = w * BAND_ROWS.min(h - top);
            let (color, depth) = (vec![0xFF000000; pixels], vec![MAX_DEPTH; pixels]);
            Mutex::new(Band { top, color, depth, stencil: vec![0; pixels], depth_summary: Vec::new() })
        });
        self.bands = bands.collect();
        self.lists = self.bands.iter().map(|_| vec![]).collect();
    }

    /// Writes down a command, unless its rows aren't on the picture.
    fn add(&mut self, command: Command, rows: Range<i32>) {
        if rows.start.max(0) < rows.end.min(self.h as i32) {
            self.commands.push(command);
        }
    }

    /// Finds out where on the picture everything is that the graphics card would have to find.
    fn make_triangles(&mut self) {
        let (views, points) = (std::mem::take(&mut self.views), std::mem::take(&mut self.points));
        let height = self.h as f32;
        for command in std::mem::take(&mut self.commands) {
            match command {
                Command::Shape { paint, view, kind: Kind::Triangles { visible }, points: range } => {
                    let clipper = Clipper { view: &views[view as usize], height, visible };
                    for triangle in points[range.start as usize..range.end as usize].as_chunks::<3>().0 {
                        clipper.triangle(triangle, |corners| self.add_triangle(paint, corners));
                    }
                }
                Command::Shape { paint, view, kind: Kind::Lines, points: range } => {
                    let clipper = Clipper { view: &views[view as usize], height, visible: None };
                    for line in points[range.start as usize..range.end as usize].as_chunks::<2>().0 {
                        if let Some(ends) = clipper.line(line) {
                            self.add_line(paint, ends);
                        }
                    }
                }
                Command::ResidentMesh { paint, state, vertices } => {
                    let clipper = Clipper { view: &state.view, height, visible: state.visible };
                    clipper.mesh(&state, &vertices, |corners| self.add_triangle(paint, corners));
                }
                other => self.commands.push(other),
            }
        }
        // Keeps the memory for the next one
        (self.views, self.points) = (views, points);
    }

    fn add_triangle(&mut self, paint: u32, mut corners: [Corner; 3]) {
        let size = double_size(&corners);
        if size == 0 {
            return;
        }
        if size < 0 {
            corners.swap(1, 2);
        }
        let [a, b, c] = corners.map(|corner| corner.y);
        let rows = first_center(a.min(b).min(c))..first_center(a.max(b).max(c));
        self.add(Command::Triangle { paint, corners }, rows);
    }

    fn add_line(&mut self, paint: u32, ends: [Corner; 2]) {
        let [a, b] = ends.map(|end| end.y.div_euclid(GRID));
        self.add(Command::Line { paint, ends }, a.min(b)..a.max(b) + 1);
    }

    /// Finds out which bands each command touches.
    fn index_commands(&mut self) {
        for (index, command) in self.commands.iter().enumerate() {
            let rows = match command {
                Command::Triangle { corners, .. } => {
                    let [a, b, c] = corners.map(|corner| corner.y);
                    first_center(a.min(b).min(c))..first_center(a.max(b).max(c))
                }
                Command::Line { ends, .. } => {
                    let [a, b] = ends.map(|corner| corner.y.div_euclid(GRID));
                    a.min(b)..a.max(b) + 1
                }
                _ => 0..self.h as i32,
            };
            let (first, last) = (rows.start.max(0) as usize, rows.end.clamp(0, self.h as i32) as usize);
            if first < last {
                for list in &mut self.lists[first / BAND_ROWS..=(last - 1) / BAND_ROWS] {
                    list.push(index as u32);
                }
            }
        }
    }

    /// Draws bands until there are none left.
    fn draw_bands(&self) {
        while let Some(band) = self.bands.get(self.next.fetch_add(1, Ordering::Relaxed)) {
            let mut band = band.lock().expect("drawing failed");
            let list = &self.lists[band.top / BAND_ROWS];
            for command in list {
                self.draw(&mut band, &self.commands[*command as usize]);
            }
        }
    }

    fn draw(&self, band: &mut Band, command: &Command) {
        match command {
            Command::Clear { color, depth, stencil } => {
                if let Some(color) = color {
                    band.color.fill(*color);
                }
                if *depth {
                    band.depth.fill(MAX_DEPTH);
                    band.depth_summary.clear();
                }
                if let Some(stencil) = stencil {
                    band.stencil.fill(*stencil);
                }
            }
            Command::SummarizeDepth => {
                // Depth-tested writes only lower a depth; the maximum is still
                // an upper bound until the next depth clear.
                band.depth_summary.resize(self.w.div_ceil(DEPTH_TILE), 0);
                band.depth_summary.fill(0);
                if self.w > 0 {
                    for row in band.depth.chunks(self.w) {
                        for (maximum, tile) in band.depth_summary.iter_mut().zip(row.chunks(DEPTH_TILE)) {
                            *maximum = (*maximum).max(tile.iter().copied().max().unwrap_or(0));
                        }
                    }
                }
            }
            Command::Triangle { paint, corners } => {
                Brush::new(self.w, band, &self.paints[*paint as usize]).triangle(corners);
            }
            Command::Line { paint, ends } => {
                Brush::new(self.w, band, &self.paints[*paint as usize]).line(ends);
            }
            Command::Shape { .. } | Command::ResidentMesh { .. } => unreachable!("they are triangles by now"),
        }
    }
}

// ---- shapes

/// Something that changes evenly over a triangle.
#[derive(Clone, Copy, Default)]
struct Slope {
    start: f32,
    /// How much it changes for each pixel to the right
    right: f32,
    /// How much it changes for each row down
    down: f32,
}

/// Like [`Slope`], for the depth, which has to be exact.  In steps of 1 / 2^24.
#[derive(Clone, Copy, Default)]
struct DepthSlope {
    start: i64,
    right: i64,
    down: i64,
}

#[derive(Clone, Copy, Default)]
struct Slopes {
    depth: DepthSlope,
    over_w: Slope,
    tex: [Slope; 2],
    color: [Slope; 4],
    /// TRUE if the color is the same everywhere
    flat: bool,
}

impl Slopes {
    /// Everything has the values at the center of pixel (0, 0) as its start.
    fn new(corners: &[Corner; 3]) -> Slopes {
        let [a, b, c] = corners;
        let pixels = |steps: i32| steps as f64 / GRID as f64;
        let (x1, y1) = (pixels(b.x - a.x), pixels(b.y - a.y));
        let (x2, y2) = (pixels(c.x - a.x), pixels(c.y - a.y));
        let scale = 1.0 / (x1 * y2 - y1 * x2);
        let (x, y) = (0.5 - pixels(a.x), 0.5 - pixels(a.y));
        let exact = |a: f32, b: f32, c: f32| {
            let (b, c) = (b as f64 - a as f64, c as f64 - a as f64);
            let right = (b * y2 - c * y1) * scale;
            let down = (c * x1 - b * x2) * scale;
            (a as f64 + right * x + down * y, right, down)
        };
        let slope = |value: fn(&Corner) -> f32| {
            let (start, right, down) = exact(value(a), value(b), value(c));
            Slope { start: start as f32, right: right as f32, down: down as f32 }
        };
        let (start, right, down) = exact(a.depth, b.depth, c.depth);
        let steps = |depth: f64| (depth * (MAX_DEPTH as f64 * (1 << 24) as f64)) as i64;
        let color = |corner: &Corner| corner.color.map(|color| color / corner.over_w);
        Slopes {
            depth: DepthSlope { start: steps(start), right: steps(right), down: steps(down) },
            over_w: slope(|corner| corner.over_w),
            tex: [slope(|corner| corner.tex[0]), slope(|corner| corner.tex[1])],
            color: [
                slope(|corner| corner.color[0]),
                slope(|corner| corner.color[1]),
                slope(|corner| corner.color[2]),
                slope(|corner| corner.color[3]),
            ],
            flat: same_color(color(a), color(b)) && same_color(color(a), color(c)),
        }
    }
}

/// TRUE if two colors are too close to tell the difference.
fn same_color(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1.0 / 4096.0)
}

/// Draws with some paint on a band.
struct Brush<'a> {
    w: usize,
    band: &'a mut Band,
    paint: &'a Paint,
}

impl<'a> Brush<'a> {
    fn new(w: usize, band: &'a mut Band, paint: &'a Paint) -> Brush<'a> {
        Brush { w, band, paint }
    }

    /// The part of the band that may be drawn on: left, top, right, bottom.
    fn area(&self) -> [i32; 4] {
        let [left, top, right, bottom] = self.paint.area;
        let rows = self.band.color.len() / self.w.max(1);
        let band_top = self.band.top as i32;
        [left.max(0), top.max(band_top), right.min(self.w as i32), bottom.min(band_top + rows as i32)]
    }

    /// The corners are in clockwise order.  A pixel belongs to the triangle if its center is inside.
    /// If it's exactly on an edge, then only top and left edges count, so that triangles next to each
    /// other don't share pixels.
    fn triangle(&mut self, corners: &[Corner; 3]) {
        let [left, top, right, bottom] = self.area();
        let [a, b, c] = corners;
        let top = top.max(first_center(a.y.min(b.y).min(c.y)));
        let bottom = bottom.min(first_center(a.y.max(b.y).max(c.y)));
        if top >= bottom {
            return;
        }
        let slopes = Slopes::new(corners);
        if self.paint.depth_test && !self.band.depth_summary.is_empty() {
            // A rectangle that covers every candidate pixel in this band.
            // Its affine fixed-point depth reaches its minimum at one corner.
            let first = (a.x.min(b.x).min(c.x).div_euclid(GRID) - 1).max(left).max(0) as usize;
            let end = (a.x.max(b.x).max(c.x).div_euclid(GRID) + 2).min(right).max(0) as usize;
            if first < end {
                let depth = slopes.depth;
                let x = if depth.right >= 0 { first } else { end - 1 };
                let y = if depth.down >= 0 { top } else { bottom - 1 };
                let near = depth
                    .right
                    .checked_mul(x as i64)
                    .and_then(|x| depth.start.checked_add(x))
                    .and_then(|start| depth.down.checked_mul(y as i64).and_then(|y| start.checked_add(y)))
                    .map(|minimum| (minimum >> 24).clamp(0, MAX_DEPTH as i64) as u32);
                if near.is_some_and(|near| {
                    self.band
                        .depth_summary
                        .get(first / DEPTH_TILE..=(end - 1) / DEPTH_TILE)
                        .is_some_and(|tiles| tiles.iter().all(|&depth| depth < near))
                }) {
                    return;
                }
            }
        }
        let grid = GRID as i64;
        let edges = [(a, b), (b, c), (c, a)].map(|(from, to)| {
            let (x, y) = ((to.x - from.x) as i64, (to.y - from.y) as i64);
            let ours = y < 0 || y == 0 && x > 0;
            // A place is inside if y * place.x <= start + x * place.y
            (x, y, y * from.x as i64 - x * from.y as i64 - !ours as i64)
        });
        for row in top..bottom {
            let place_y = row as i64 * grid + grid / 2;
            let (mut first, mut last) = (left as i64, right as i64 - 1);
            for (x, y, start) in edges {
                let limit = start + x * place_y;
                if y > 0 {
                    last = last.min((limit.div_euclid(y) - grid / 2).div_euclid(grid));
                } else if y < 0 {
                    let place_x = -limit.div_euclid(-y);
                    first = first.max((place_x + grid / 2 - 1).div_euclid(grid));
                } else if limit < 0 {
                    last = -1;
                }
            }
            if first <= last {
                self.row(row as usize, first as usize, last as usize + 1, &slopes);
            }
        }
    }

    /// Lines are always one pixel wide.
    fn line(&mut self, [a, b]: &[Corner; 2]) {
        let [left, top, right, bottom] = self.area();
        let (x, y) = (b.x - a.x, b.y - a.y);
        let wide = x.abs() >= y.abs();
        let (from, length) = if wide { (a.x, x) } else { (a.y, y) };
        if length == 0 {
            return;
        }
        let (first, last) = (first_center(from.min(from + length)), first_center(from.max(from + length)));
        let (low, high) = if wide { (left, right) } else { (top, bottom) };
        for step in first.max(low)..last.min(high) {
            let part = (step * GRID + GRID / 2 - from) as f32 / length as f32;
            let between = |a: f32, b: f32| a + (b - a) * part;
            let across = if wide { between(a.y as f32, b.y as f32) } else { between(a.x as f32, b.x as f32) };
            let across = (across as i32).div_euclid(GRID);
            let (column, row) = if wide { (step, across) } else { (across, step) };
            if !(left..right).contains(&column) || !(top..bottom).contains(&row) {
                continue;
            }
            // It's a very small triangle
            let mut here = Corner {
                x: column * GRID + GRID / 2,
                y: row * GRID + GRID / 2,
                depth: between(a.depth, b.depth),
                over_w: between(a.over_w, b.over_w),
                ..Corner::default()
            };
            here.tex = std::array::from_fn(|i| between(a.tex[i], b.tex[i]));
            here.color = std::array::from_fn(|i| between(a.color[i], b.color[i]));
            let slopes = Slopes::new(&[here, Corner { x: here.x + GRID, ..here }, Corner { y: here.y + GRID, ..here }]);
            self.row(row as usize, column as usize, column as usize + 1, &slopes);
        }
    }
}

// ---- pixels

impl Brush<'_> {
    /// Draws a part of a row.
    fn row(&mut self, row: usize, first: usize, end: usize, slopes: &Slopes) {
        let offset = (row - self.band.top) * self.w;
        let mut column = first;
        while column < end {
            let count = N.min(end - column);
            self.pixels(offset + column, row, column, count, slopes);
            column += count;
        }
    }

    /// Draws up to [`N`] pixels.  `at` is where they are in the band.
    fn pixels(&mut self, at: usize, row: usize, column: usize, count: usize, slopes: &Slopes) {
        let paint = self.paint;
        let mut draw = [false; N];
        draw[..count].fill(true);

        // Is there something in front of it?
        let slope = slopes.depth;
        let start = slope.start + slope.right * column as i64 + slope.down * row as i64;
        let depth: [u32; N] =
            std::array::from_fn(|i| ((start + slope.right * i as i64) >> 24).clamp(0, MAX_DEPTH as i64) as u32);
        if paint.depth_test {
            for ((draw, depth), old) in draw.iter_mut().zip(depth).zip(&self.band.depth[at..at + count]) {
                *draw &= depth <= *old;
            }
        }
        if let Some(Stencil { skip: Some(skip), .. }) = paint.stencil {
            for (draw, stencil) in draw.iter_mut().zip(&self.band.stencil[at..at + count]) {
                *draw &= *stencil != skip;
            }
        }
        if draw == [false; N] {
            return;
        }

        // What color is it?
        let colors = (paint.color_write || paint.alpha_above.is_some()).then(|| {
            let colors = if paint.blend.is_some() || paint.alpha_above.is_some() {
                self.colors::<true>(row, column, slopes, &draw)
            } else {
                self.colors::<false>(row, column, slopes, &draw)
            };
            if let Some(limit) = paint.alpha_above {
                for (draw, alpha) in draw.iter_mut().zip(colors[3]) {
                    *draw &= alpha > limit * 255.0;
                }
            }
            colors
        });

        if paint.depth_test && paint.depth_write {
            for ((draw, depth), old) in draw.iter().zip(depth).zip(&mut self.band.depth[at..at + count]) {
                *old = if *draw { depth } else { *old };
            }
        }
        if let Some(Stencil { add, .. }) = paint.stencil.filter(|stencil| stencil.add != 0) {
            for (draw, stencil) in draw.iter().zip(&mut self.band.stencil[at..at + count]) {
                if *draw {
                    *stencil = stencil.saturating_add_signed(add);
                }
            }
        }
        if let Some(colors) = colors.filter(|_| paint.color_write) {
            let picture = &mut self.band.color[at..at + count];
            let new = if paint.blend.is_none() {
                // Opaque colors never depend on what is behind or on alpha.
                std::array::from_fn(|i| {
                    0xFF000000
                        | ((colors[0][i] + 0.5) as i32 as u32)
                        | (((colors[1][i] + 0.5) as i32 as u32) << 8)
                        | (((colors[2][i] + 0.5) as i32 as u32) << 16)
                })
            } else {
                let mut behind = [0; N];
                behind[..count].copy_from_slice(picture);
                blend(&colors, &behind, paint.blend)
            };
            for ((draw, new), color) in draw.iter().zip(new).zip(picture) {
                *color = if *draw { new } else { *color };
            }
        }
    }

    /// Gives red, green, blue and alpha, from 0.0 to 255.0.
    fn colors<const ALPHA: bool>(&self, row: usize, column: usize, slopes: &Slopes, draw: &[bool; N]) -> [[f32; N]; 4] {
        let (x, y) = (column as f32, row as f32);
        let values = |slope: &Slope| -> [f32; N] {
            let start = slope.start + slope.right * x + slope.down * y;
            std::array::from_fn(|i| start + slope.right * i as f32)
        };
        let w = values(&slopes.over_w).map(|over_w| 1.0 / over_w);
        let channels = if ALPHA { 4 } else { 3 };
        let mut colors = [[0.0; N]; 4];
        for (color, slope) in colors[..channels].iter_mut().zip(&slopes.color) {
            *color = if slopes.flat {
                let color = (slope.start + slope.right * x + slope.down * y) * w[0];
                [color.max(0.0).min(1.0); N]
            } else {
                let values = values(slope);
                std::array::from_fn(|i| (values[i] * w[i]).max(0.0).min(1.0))
            };
        }
        match &paint_texture(self.paint) {
            None => colors[..channels].iter_mut().flatten().for_each(|color| *color *= 255.0),
            Some(texture) => {
                let [s, t] = slopes.tex.map(|slope| {
                    let values = values(&slope);
                    std::array::from_fn(|i| values[i] * w[i])
                });
                let shrinking = shrinking(slopes, &texture.levels[0], s[N / 2], t[N / 2], w[N / 2]);
                // The depth and stencil have already rejected some lanes. The
                // mipmap derivative still uses the original eight-pixel block.
                let texels = if *draw != [true; N] {
                    texture.look_up::<true>(&s, &t, shrinking, draw)
                } else {
                    texture.look_up::<false>(&s, &t, shrinking, draw)
                };
                for (channel, colors) in colors[..channels].iter_mut().enumerate() {
                    for (color, texel) in colors.iter_mut().zip(texels) {
                        *color *= (texel >> (channel * 8) & 255) as i32 as f32;
                    }
                }
            }
        }
        colors
    }
}

/// A texture without a picture is the same as none.
fn paint_texture(paint: &Paint) -> Option<&Texture> {
    paint.texture.as_deref().filter(|texture| !texture.is_empty())
}

/// Puts new colors on what's behind them.
fn blend(colors: &[[f32; N]; 4], behind: &[u32; N], blend: Option<Blend>) -> [u32; N] {
    let mut result = [0xFF000000; N];
    let alpha = colors[3].map(|alpha| alpha / 255.0);
    for (channel, colors) in colors.iter().enumerate().take(3) {
        for i in 0..N {
            let old = (behind[i] >> (channel * 8) & 255) as i32 as f32;
            let new = match blend {
                None => colors[i],
                Some(Blend::Mix) => colors[i] * alpha[i] + old * (1.0 - alpha[i]),
                Some(Blend::Add) => (colors[i] * alpha[i] + old).min(255.0),
            };
            result[i] |= ((new + 0.5) as i32 as u32) << (channel * 8);
        }
    }
    result
}

// ---- textures

/// How often a level of a texture would have to be cut in half to have one texel for each pixel.
/// It's negative if the texture is seen from up close.
fn shrinking(slopes: &Slopes, level: &Level, s: f32, t: f32, w: f32) -> f32 {
    let texels = |change: fn(&Slope) -> f32| {
        let step =
            |place: f32, slope: &Slope, size: i32| (change(slope) - place * change(&slopes.over_w)) * w * size as f32;
        let (x, y) = (step(s, &slopes.tex[0], level.w), step(t, &slopes.tex[1], level.h));
        x * x + y * y
    };
    0.5 * log2(texels(|slope| slope.right).max(texels(|slope| slope.down)))
}

/// Close enough to a base 2 logarithm, and the same on every computer.
fn log2(value: f32) -> f32 {
    let bits = value.to_bits();
    let whole = (bits >> 23 & 255) as i32 - 128;
    let part = f32::from_bits(bits & 0x007FFFFF | 0x3F800000);
    whole as f32 + (-0.34484843 * part + 2.02466578) * part - 0.67487759
}

fn floor(value: f32) -> i32 {
    let whole = value as i32;
    whole - (whole as f32 > value) as i32
}

/// Makes room for calculating with all four channels at once.
fn spread(color: u32) -> u64 {
    (color & 0x00FF00FF) as u64 | ((color & 0xFF00FF00) as u64) << 24
}

fn unspread(color: u64) -> u32 {
    color as u32 & 0x00FF00FF | (color >> 24) as u32 & 0xFF00FF00
}

/// Mixes two spread colors.  Part goes from 0 (only a) to 256 (only b).
fn mix(a: u64, b: u64, part: u32) -> u64 {
    (a * (256 - part as u64) + b * part as u64 + 0x0080008000800080) >> 8 & 0x00FF00FF00FF00FF
}

impl Texture {
    /// TRUE if it has no picture yet.
    pub fn is_empty(&self) -> bool {
        self.levels.first().is_none_or(|level| level.pixels.is_empty())
    }

    /// Gives the colors at some places.  The whole picture goes from 0.0 to 1.0.
    fn look_up<const MASK: bool>(&self, s: &[f32; N], t: &[f32; N], shrinking: f32, draw: &[bool; N]) -> [u32; N] {
        let look_up = |level: usize, smooth: bool| self.levels[level].look_up::<MASK>(s, t, smooth, self.clamp, draw);
        if shrinking <= 0.0 {
            return look_up(0, self.smooth);
        }
        match self.far {
            Far::Rough => look_up(0, false),
            Far::Smooth => look_up(0, true),
            Far::Mipmaps => {
                let last = self.levels.len() - 1;
                let shrinking = shrinking.min(last as f32);
                let level = shrinking as usize;
                let part = ((shrinking - level as f32) * 256.0) as u32;
                let near = look_up(level, true);
                if part == 0 {
                    return near;
                }
                let far = look_up(level + 1, true);
                std::array::from_fn(|i| unspread(mix(spread(near[i]), spread(far[i]), part)))
            }
        }
    }
}

impl Level {
    fn look_up<const MASK: bool>(
        &self,
        s: &[f32; N],
        t: &[f32; N],
        smooth: bool,
        clamp: [bool; 2],
        draw: &[bool; N],
    ) -> [u32; N] {
        // In steps of 1 / 256 texels.  Smooth textures have their colors at the center of the texels.
        let steps = |places: &[f32; N], size: i32, clamp: bool| -> [i32; N] {
            let scale = size as f32 * 256.0;
            let center = if smooth { 127.5 } else { 0.0 };
            std::array::from_fn(|i| {
                let place = if clamp { places[i].max(0.0).min(1.0) } else { places[i] };
                floor(place * scale - center)
            })
        };
        let (x, y) = (steps(s, self.w, clamp[0]), steps(t, self.h, clamp[1]));

        let texel = |x: i32, y: i32| self.pixels.get((y * self.w + x) as usize).copied().unwrap_or(0);
        let (mask_x, mask_y) = (self.w - 1, self.h - 1);
        if clamp == [false; 2] && self.w & mask_x == 0 && self.h & mask_y == 0 {
            // Almost all textures are like this
            return std::array::from_fn(|i| {
                if MASK && !draw[i] {
                    return 0;
                }
                let (left, top) = (x[i] >> 8 & mask_x, y[i] >> 8 & mask_y);
                if !smooth {
                    return texel(left, top);
                }
                let (right, bottom) = ((left + 1) & mask_x, (top + 1) & mask_y);
                let part = x[i] as u32 & 255;
                let above = mix(spread(texel(left, top)), spread(texel(right, top)), part);
                let below = mix(spread(texel(left, bottom)), spread(texel(right, bottom)), part);
                unspread(mix(above, below, y[i] as u32 & 255))
            });
        }

        // Texels outside of a texture that doesn't repeat are transparent
        let wrap = |place: i32, size: i32, clamp: bool| match clamp {
            true => Some(place).filter(|place| (0..size).contains(place)),
            false => Some(place.rem_euclid(size)),
        };
        let texel = |x: i32, y: i32| match (wrap(x, self.w, clamp[0]), wrap(y, self.h, clamp[1])) {
            (Some(x), Some(y)) => texel(x, y),
            _ => 0,
        };
        std::array::from_fn(|i| {
            if MASK && !draw[i] {
                return 0;
            }
            let (left, top) = (x[i] >> 8, y[i] >> 8);
            if !smooth {
                // The very end still belongs to the last one
                return texel(
                    if clamp[0] { left.min(mask_x) } else { left },
                    if clamp[1] { top.min(mask_y) } else { top },
                );
            }
            let part = x[i] as u32 & 255;
            let above = mix(spread(texel(left, top)), spread(texel(left + 1, top)), part);
            let below = mix(spread(texel(left, top + 1)), spread(texel(left + 1, top + 1)), part);
            unspread(mix(above, below, y[i] as u32 & 255))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masked_samples_keep_the_visible_texels() {
        let s = [-0.25, 0.0, 0.13, 0.43, 0.73, 1.0, 1.28, 1.95];
        let t = [1.2, 0.68, 0.97, -0.13, 0.0, 1.0, 0.32, 0.51];
        let draw = [true, false, true, true, false, true, false, true];
        for (w, h) in [(4, 4), (3, 5)] {
            let pixels = (0..w * h).map(|i| 0x80402010u32.wrapping_add(i as u32 * 0x05201304)).collect();
            let levels = vec![Level { w, h, pixels }, Level { w: 1, h: 1, pixels: vec![0xf0f07040] }];
            for clamp in [[false, false], [true, false], [false, true], [true, true]] {
                for far in [Far::Rough, Far::Smooth, Far::Mipmaps] {
                    for smooth in [false, true] {
                        let texture = Texture { levels: levels.clone(), clamp, far, smooth };
                        for shrinking in [-1.0, 0.0, 0.35, 1.0, 1.8] {
                            let full = texture.look_up::<false>(&s, &t, shrinking, &draw);
                            let masked = texture.look_up::<true>(&s, &t, shrinking, &draw);
                            for i in 0..N {
                                assert_eq!(masked[i], if draw[i] { full[i] } else { 0 });
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn depth_summary_preserves_equal_and_intersecting_pixels() {
        fn triangle(canvas: &mut Canvas, corners: [Corner; 3]) {
            let picture = canvas.picture();
            picture.add_triangle(picture.paints.len() as u32 - 1, corners);
        }
        fn picture(summary: bool) -> Vec<u32> {
            let mut canvas = Canvas::default();
            canvas.resize(64, 48);
            canvas.clear(Some(0xff000000), true, None);
            let corner = |x: i32, y: i32, depth: f32, color: [f32; 4]| Corner {
                x: x * GRID,
                y: y * GRID,
                depth,
                over_w: 1.0,
                color,
                ..Corner::default()
            };
            let mut paint = Paint {
                depth_test: true,
                depth_write: true,
                color_write: false,
                area: [0, 0, 64, 48],
                ..Paint::default()
            };
            canvas.set_paint(paint.clone());
            let a = corner(0, 0, 0.2, [1., 0., 0., 1.]);
            let b = corner(64, 0, 0.2, [1., 0., 0., 1.]);
            let c = corner(64, 48, 0.2, [1., 0., 0., 1.]);
            let d = corner(0, 48, 0.2, [1., 0., 0., 1.]);
            triangle(&mut canvas, [a, b, c]);
            triangle(&mut canvas, [a, c, d]);
            if summary {
                canvas.summarize_depth();
            }
            paint.color_write = true;
            canvas.set_paint(paint.clone());
            triangle(&mut canvas, [a, b, c]);
            triangle(&mut canvas, [a, c, d]);
            triangle(
                &mut canvas,
                [
                    corner(1, 1, 0.9, [0., 1., 0., 1.]),
                    corner(63, 5, 0.8, [0., 1., 0., 1.]),
                    corner(29, 47, 0.7, [0., 1., 0., 1.]),
                ],
            );
            triangle(
                &mut canvas,
                [
                    corner(5, 7, 0.1, [0., 0., 1., 1.]),
                    corner(59, 9, 0.5, [0., 0., 1., 1.]),
                    corner(31, 42, 0.1, [0., 0., 1., 1.]),
                ],
            );
            canvas.clear(None, true, None);
            triangle(
                &mut canvas,
                [
                    corner(0, 0, 0.8, [1., 1., 0., 1.]),
                    corner(7, 2, 0.8, [1., 1., 0., 1.]),
                    corner(2, 14, 0.8, [1., 1., 0., 1.]),
                ],
            );
            canvas.finish();
            let mut result = Vec::new();
            let show: Result<(), ()> = canvas.show(|_, pixels| {
                result.extend_from_slice(pixels);
                Ok(())
            });
            show.unwrap();
            result
        }
        assert_eq!(picture(false), picture(true));
    }
}
