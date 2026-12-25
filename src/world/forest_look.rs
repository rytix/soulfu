// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What looks different in the rooms of the Forest.
//!
//! They have many more triangles than other rooms, so only those that can be seen are drawn.  Trees between
//! the camera and what it looks at are left out, the gates that lead nowhere are overgrown, and the edges of
//! stones have lines.
//!
//! `JNGOCCnn.DAT` has the trees of a room, and `JNGEDGnn.DAT` the edges.  Both have the numbers of vertices of
//! the room, so they have to change with it.

use crate::prelude::*;
use crate::world::character::WAY_OUT;

/// The rooms.  The place in this list is the number of their other files.
const ROOMS: [&str; 18] = [
    "ELFTWN0", "JUNGLE00", "JUNGLE01", "JUNGLE02", "JUNGLE03", "JUNGLE04", "JUNGLE05", "JUNGLE06", "JUNGLE07",
    "JUNGLE08", "JUNGLE09", "JUNGLE10", "JUNGLE11", "JUNGLE12", "JUNGBOS0", "JUNGBOS1", "JUNGSHRN", "JUNGCAV0",
];
pub const CITY: usize = 0;
/// These have green water.
const GREEN_WATER: [usize; 8] = [CITY, 3, 4, 5, 6, 9, 12, 16];

/// The city's gates are part of the room, so these walls have no model.
pub const CITY_GATES: [u16; 2] = [13, 55];

/// Bytes for a vertex of a room: its place comes first, and then its normal.
const VERTEX_SIZE: u32 = 26;

// ---- trees

/// A part of a tree, which is a cylinder.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Trunk {
    middle: [f32; 2],
    low: f32,
    high: f32,
    radius: f32,
}

/// Trees that are only close to the line are in the way too, so that players see what's around them.
const TRUNK_MARGIN: f32 = 3.0;
const TRUNK_END_MARGIN: f32 = 0.65;
/// What's next to the camera or to what it looks at isn't in the way.
const VIEW_PART: [f32; 2] = [0.015, 0.975];

impl Trunk {
    /// TRUE if it's between the camera and what it looks at.
    fn is_between(&self, camera: [f32; 3], target: [f32; 3]) -> bool {
        let way: [f32; 3] = std::array::from_fn(|i| target[i] - camera[i]);
        let [mut first, mut last] = VIEW_PART;

        // Seen from above, it's a circle
        let (x, y) = (camera[X] - self.middle[X], camera[Y] - self.middle[Y]);
        let a = way[X] * way[X] + way[Y] * way[Y];
        let b = x * way[X] + y * way[Y];
        let c = x * x + y * y - self.radius * self.radius;
        if a < 0.00001 {
            if c > 0.0 {
                return false;
            }
        } else {
            let square = b * b - a * c;
            if square < 0.0 {
                return false;
            }
            first = first.max((-b - sqrt(square)) / a);
            last = last.min((-b + sqrt(square)) / a);
        }

        if way[Z].abs() < 0.00001 {
            return first <= last && (self.low..=self.high).contains(&camera[Z]);
        }
        let [low, high] = [self.low, self.high].map(|height| (height - camera[Z]) / way[Z]);
        first.max(low.min(high)) <= last.min(low.max(high))
    }
}

/// The trees of a room.
#[derive(Debug, Default, PartialEq)]
struct Trees {
    trees: Vec<Vec<Trunk>>,
    /// Which tree each vertex belongs to.  0 is for none of them, and the first one has 1.
    owners: Vec<u8>,
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*bytes.get(at)?, *bytes.get(at + 1)?]))
}

impl Trees {
    /// Reads the file: `JTO1`, the number of vertices, the number of trees, a byte that isn't used, 3 parts of
    /// 14 bytes for each tree, and then a byte for each vertex.
    ///
    /// The parts have 4 vertices around their middle, one at their lower end, one at their upper end, and then
    /// their radius in 1/256 feet.
    fn read(file: &[u8], place: &impl Fn(u16) -> Option<[f32; 3]>) -> Option<Trees> {
        let rest = file.strip_prefix(b"JTO1")?;
        let num_vertex = u16_at(rest, 0)? as usize;
        let num_tree = *rest.get(2)? as usize;
        let trunks = rest.get(4..4 + num_tree * 42)?;
        let owners = rest.get(4 + num_tree * 42..)?;
        if owners.len() != num_vertex || owners.iter().any(|owner| *owner as usize > num_tree) {
            return None;
        }
        let trunk = |bytes: &[u8]| {
            let vertex = |i: usize| place(u16_at(bytes, i * 2)?);
            let around = [vertex(0)?, vertex(1)?, vertex(2)?, vertex(3)?];
            Some(Trunk {
                middle: [X, Y].map(|axis| around.iter().map(|xyz| xyz[axis]).sum::<f32>() * 0.25),
                low: vertex(4)?[Z] - TRUNK_END_MARGIN,
                high: vertex(5)?[Z] + TRUNK_END_MARGIN,
                radius: u16_at(bytes, 12)? as f32 / 256.0,
            })
        };
        let trees = trunks.chunks(42).map(|tree| {
            let parts = tree.chunks(14).map(trunk).collect::<Option<Vec<Trunk>>>()?;
            let parts = parts.into_iter().filter(|part| part.radius > 0.0);
            Some(parts.map(|part| Trunk { radius: part.radius + TRUNK_MARGIN, ..part }).collect())
        });
        Some(Trees { trees: trees.collect::<Option<_>>()?, owners: owners.to_vec() })
    }

    /// Finds the vertices of the trees that are in the way.  Nothing if there aren't any.
    fn hidden_vertices(&self, camera: [f32; 3], target: [f32; 3]) -> Vec<bool> {
        let is_hidden = |tree: &Vec<Trunk>| tree.iter().any(|trunk| trunk.is_between(camera, target));
        let mut hidden = vec![false];
        hidden.extend(self.trees.iter().map(is_hidden));
        if !hidden.contains(&true) {
            return vec![];
        }
        self.owners.iter().map(|owner| hidden[*owner as usize]).collect()
    }
}

// ---- gates that lead nowhere

/// A triangle of the leaves, with a place and a place on the texture for each corner.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Leaf {
    color: [u8; 3],
    corners: [([f32; 3], [f32; 2]); 3],
}

/// The triangles of a gate in the file of its room, and the 9 of them that fill the hole.
const GATE_TRIANGLES: usize = 27;
const GATE_FILLING: usize = 16;
/// How far the leaves are in front of the hole.
const GATE_DEPTH: f32 = 0.09;
const FILLING_COLOR: [u8; 3] = [112, 130, 103];
/// How large the leaves are on the filling
const FILLING_SCALE: f32 = 0.32;
/// Wall and gate belong together if they aren't farther apart than this.
const GATE_DISTANCE: f32 = 5.0;

struct Gate {
    /// The middle, on the ground
    base: [f32; 3],
    /// Where it leads to, out of the room
    out: [f32; 2],
    half_width: f32,
    height: f32,
    filling: Vec<[[f32; 3]; 3]>,
}

/// The bushes in front of a gate: how far to the side, how far out, and how high the middle is, and then the
/// size to these sides.  Widths are for half a gate, and heights for the height of a gate.
const BUSHES: [([f32; 3], [f32; 3], i32); 5] = [
    ([-0.60, 0.35, 0.25], [0.50, 1.22, 0.29], 3),
    ([0.56, 0.40, 0.28], [0.51, 1.14, 0.32], 7),
    ([0.00, 0.52, 0.20], [0.54, 1.42, 0.24], 11),
    ([-0.31, 0.92, 0.61], [0.47, 0.86, 0.27], 13),
    ([0.34, 1.04, 0.65], [0.46, 0.87, 0.29], 17),
];
const BUSH_SIDES: i32 = 7;

impl Gate {
    /// Makes one from its triangles.  Nothing if it doesn't look like a gate.
    fn new(triangles: &[[[f32; 3]; 3]; GATE_TRIANGLES]) -> Option<Gate> {
        let middle = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| (a[i] + b[i]) * 0.5) };
        let [left, left_out, _] = triangles[0];
        let [_, right_out, right] = triangles[GATE_FILLING - 1];
        let (base, outside) = (middle(left, right), middle(left_out, right_out));
        let out = [outside[X] - base[X], outside[Y] - base[Y]];
        let length = out[X].hypot(out[Y]);
        if length < 0.5 {
            return None;
        }
        let out = out.map(|i| i / length);
        let forward = |[x, y, z]: [f32; 3]| [x - GATE_DEPTH * out[X], y - GATE_DEPTH * out[Y], z];
        let filling: Vec<_> = triangles[GATE_FILLING..][..9].iter().map(|corners| corners.map(forward)).collect();
        let height = filling.iter().flatten().map(|corner| corner[Z] - base[Z]).fold(0.0, f32::max);
        let half_width = (right[X] - left[X]).hypot(right[Y] - left[Y]) * 0.5;
        (half_width > 1.5 && height > 2.0).then_some(Gate { base, out, half_width, height, filling })
    }

    /// The place that's so far to the side, out and up.
    fn place(&self, [aside, out, up]: [f32; 3]) -> [f32; 3] {
        let [x, y] = self.out;
        [self.base[X] - y * aside + x * out, self.base[Y] + x * aside + y * out, self.base[Z] + up]
    }

    /// Fills it with leaves.  Each gate looks a bit different.
    fn overgrown(&self, number: i32) -> Vec<Leaf> {
        let on_texture = |[x, y, z]: [f32; 3]| {
            let aside = (y - self.base[Y]) * self.out[X] - (x - self.base[X]) * self.out[Y];
            [aside * FILLING_SCALE, (z - self.base[Z]) * FILLING_SCALE]
        };
        let filling = self
            .filling
            .iter()
            .map(|corners| Leaf { color: FILLING_COLOR, corners: corners.map(|corner| (corner, on_texture(corner))) });
        let bushes = BUSHES.iter().flat_map(|(middle, size, shape)| {
            let scale = |[aside, out, up]: [f32; 3]| [aside * self.half_width, out, up * self.height];
            self.bush(scale(*middle), scale(*size), shape + number)
        });
        filling.chain(bushes).collect()
    }

    /// A bush with a point at the top and at the bottom.
    fn bush(&self, [aside, out, up]: [f32; 3], [wide, deep, high]: [f32; 3], shape: i32) -> Vec<Leaf> {
        let side = |i: i32| {
            let angle = (i as f32 + shape as f32 * 0.21) * 2.0 * PI / BUSH_SIDES as f32;
            let size = 1.0 + 0.09 * sin((i + shape) as f32 * 2.36);
            let place = [
                aside + wide * cos(angle) * size,
                out + deep * sin(angle) * size,
                up + 0.10 * high * sin(i as f32 * 1.9 + shape as f32),
            ];
            (angle, self.place(place))
        };
        let top = self.place([aside + 0.12 * wide, out, up + high]);
        let bottom = self.place([aside, out, up - high]);
        let mut leaves = vec![];
        for i in 0..BUSH_SIDES {
            let ((angle, a), (_, b)) = (side(i), side(i + 1));
            let light = 185.0 + 25.0 * sin(angle + 0.8);
            let color = |[r, g, b]: [f32; 3]| [r, g, b].map(|part| (light * part) as u8);
            let (a, b) = ((a, [0.0, 0.5]), (b, [1.0, 0.5]));
            leaves.push(Leaf { color: color([1.0, 1.0, 0.94]), corners: [(top, [0.5, 1.0]), a, b] });
            leaves.push(Leaf { color: color([0.75, 0.75, 0.67]), corners: [(bottom, [0.5, 0.0]), b, a] });
        }
        leaves
    }
}

// ---- the room

pub struct ForestLook {
    number: usize,
    trees: Trees,
    edges: Vec<[u16; 2]>,
    /// In the gates that lead nowhere
    leaves: Vec<Leaf>,
}

/// How much of a strip of triangles is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shown {
    All,
    /// Only those that aren't hidden
    Some,
    Nothing,
}

/// What can be seen of the room from one camera.
pub struct ForestView {
    is_city: bool,
    /// The sides of the screen that each vertex is out of, one bit for each
    outside: Vec<u8>,
    /// Vertices of the trees that are in the way.  Empty if there's none.
    hidden: Vec<bool>,
}

/// Outlines are a bit outside of the triangles, so there's some space around the screen.
const SCREEN_MARGIN: f32 = 1.1;

/// Finds the sides of the screen that something is out of.
fn sides_outside(matrix: &[f32; 16], [x, y, z]: [f32; 3]) -> u8 {
    let [across, up, w] = [0, 1, 3].map(|i| matrix[i] * x + matrix[i + 4] * y + matrix[i + 8] * z + matrix[i + 12]);
    let end = w * SCREEN_MARGIN;
    let sides = [across < -end, across > end, up < -end, up > end, w < 0.0];
    sides.iter().rev().fold(0, |bits, side| bits << 1 | *side as u8)
}

impl ForestView {
    fn is_tree(&self, texture: u8) -> bool {
        match self.is_city {
            true => matches!(texture, 8..=13 | 23),
            false => matches!(texture, 11..=17),
        }
    }

    pub fn is_hidden(&self, vertex: u16) -> bool {
        self.hidden.get(vertex as usize).is_some_and(|hidden| *hidden)
    }

    pub fn shown(&self, texture: u8, strip: impl Iterator<Item = u16> + Clone) -> Shown {
        let outside = |vertex: u16| self.outside.get(vertex as usize).copied().unwrap_or(0);
        if strip.clone().fold(u8::MAX, |sides, vertex| sides & outside(vertex)) != 0 {
            return Shown::Nothing;
        }
        if self.hidden.is_empty() || !self.is_tree(texture) {
            return Shown::All;
        }
        let mut strip = strip.map(|vertex| self.is_hidden(vertex));
        match (strip.clone().any(|hidden| hidden), strip.all(|hidden| hidden)) {
            (false, _) => Shown::All,
            (_, false) => Shown::Some,
            (_, true) => Shown::Nothing,
        }
    }
}

impl ForestLook {
    pub fn is_city(&self) -> bool {
        self.number == CITY
    }

    /// How far characters go into a gate before they leave the room.
    pub fn way_out(&self) -> f32 {
        // There's not much ground behind the gates of the city
        if self.is_city() {
            2.5
        } else {
            WAY_OUT
        }
    }

    /// The colors of the lower and the upper layer of the water, if it isn't blue.
    pub fn water(&self) -> Option<[[u8; 3]; 2]> {
        GREEN_WATER.contains(&self.number).then_some([[11, 85, 63], [20, 124, 91]])
    }

    /// The texture of the leaves in the gates.
    fn leaf_texture(&self) -> u8 {
        if self.is_city() {
            11
        } else {
            14
        }
    }

    /// The texture that has the triangles of the gates.
    fn gate_texture(number: usize) -> u8 {
        if number == CITY {
            28
        } else {
            25
        }
    }
}

/// How wide the lines at the edges are, for a height of 1.0 of the screen.
const EDGE_WIDTH: f32 = 0.0042;
/// How far they are in front of the edge, so that they aren't half inside of it
const EDGE_FORWARD: f32 = 0.009;

fn minus(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

/// The corners of a line that's turned to the camera, with a width for a distance of 1.0.
fn edge_corners(edge: [[f32; 3]; 2], camera: [f32; 3], width: f32) -> [[f32; 3]; 4] {
    let length = |[x, y, z]: [f32; 3]| sqrt(x * x + y * y + z * z) + 0.0001;
    let [[ax, ay, az], [bx, by, bz]] = [minus(edge[1], edge[0]), minus(camera, edge[0])];
    let aside = [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx];
    let aside = aside.map(|i| i / length(aside));
    let [[a, b], [c, d]] = edge.map(|end| {
        let to_camera = minus(camera, end);
        let distance = length(to_camera);
        let place = |side: f32| {
            let far = side * width * distance * 0.5;
            std::array::from_fn(|i| end[i] + to_camera[i] * EDGE_FORWARD / distance + aside[i] * far)
        };
        [place(-1.0), place(1.0)]
    });
    [a, b, d, c]
}

/// The first matrix is what happens last.
fn multiplied(last: &[f32; 16], first: &[f32; 16]) -> [f32; 16] {
    std::array::from_fn(|i| (0..4).map(|k| last[k * 4 + i % 4] * first[i / 4 * 4 + k]).sum())
}

impl Game {
    /// Which room of the Forest it is, if it's one.
    pub fn forest_room_number(&self, srf_file: Ptr) -> Option<usize> {
        let index = self.sdf_find_index_by_data(srf_file) as u32;
        if index >= self.datafile.sdf_num_files as u32 {
            return None;
        }
        let name = self.mem.slice(self.datafile.sdf_index + index * 16 + 8, 8);
        ROOMS.iter().position(|room| name.starts_with(room.as_bytes()) && name[room.len()..].iter().all(|i| *i == 0))
    }

    /// Prepares everything while the room is built.  It needs the final places of the vertices, and the
    /// triangles of the file.
    pub fn forest_look_new(
        &self,
        number: usize,
        srf_file: Ptr,
        door_walls: Ptr,
        vertices: Ptr,
        num_vertex: u16,
    ) -> ForestLook {
        let place =
            |vertex: u16| (vertex < num_vertex).then(|| self.mem.floats::<3>(vertices + vertex as u32 * VERTEX_SIZE));
        let trees = self.forest_file("JNGOCC", number).and_then(|file| {
            let trees = Trees::read(file, &place);
            if trees.is_none() {
                log!("ERROR:  JNGOCC{number:02}.DAT doesn't fit to {}.SRF", ROOMS[number]);
            }
            trees
        });
        // Not every room has edges
        let edges = self.forest_file("JNGEDG", number).map_or(vec![], |file| {
            let edge = |[a, b, c, d]: &[u8; 4]| [u16::from_be_bytes([*a, *b]), u16::from_be_bytes([*c, *d])];
            let edges = file.get(2..).unwrap_or(&[]).as_chunks().0.iter().map(edge);
            edges.filter(|edge| edge.iter().all(|vertex| *vertex < num_vertex)).collect()
        });
        let gates = self.forest_closed_gates(number, srf_file, door_walls, &place);
        let leaves = (0..).zip(&gates).flat_map(|(i, gate)| gate.overgrown(i)).collect();
        ForestLook { number, trees: trees.unwrap_or_default(), edges, leaves }
    }

    fn forest_file(&self, name: &str, number: usize) -> Option<&[u8]> {
        let index = self.sdf_find_filetype(&*format!("{name}{number:02}"), SDF_FILE_IS_DAT);
        if index == NULL {
            return None;
        }
        let size = self.sdf_read_unsigned_int(index + 4) & 0x00FFFFFF;
        Some(self.mem.slice(self.sdf_index_get_data(index), size))
    }

    /// The gates that aren't next to one of the walls with a door.  All of them are open if nobody knows which
    /// ones have doors.
    fn forest_closed_gates(
        &self,
        number: usize,
        srf_file: Ptr,
        door_walls: Ptr,
        place: &impl Fn(u16) -> Option<[f32; 3]>,
    ) -> Vec<Gate> {
        if door_walls == NULL {
            return vec![];
        }
        let mut read = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_TRIANGLE_OFFSET);
        for _ in 0..ForestLook::gate_texture(number) {
            read += 2 + self.sdf_read_unsigned_short(read) as u32 * 12;
        }
        let count = self.sdf_read_unsigned_short(read) as u32;
        let corner = |at: u32| place(self.sdf_read_unsigned_short(at)).unwrap_or_default();
        let triangles: Vec<_> =
            (0..count).map(|i| [0, 4, 8].map(|corner_at| corner(read + 2 + i * 12 + corner_at))).collect();

        let doors = self.forest_doors(srf_file, place);
        let used = self.mem.slice(door_walls, 5);
        let is_closed = |gate: &Gate| {
            let distance = |door: &(u8, [f32; 2])| (door.1[X] - gate.base[X]).hypot(door.1[Y] - gate.base[Y]);
            let nearest = doors.iter().min_by(|a, b| distance(a).total_cmp(&distance(b)));
            nearest.is_some_and(|door| distance(door) <= GATE_DISTANCE && !used.contains(&door.0))
        };
        triangles.as_chunks().0.iter().filter_map(Gate::new).filter(is_closed).collect()
    }

    /// The numbers of the walls that can have a door, and their middles.
    fn forest_doors(&self, srf_file: Ptr, place: &impl Fn(u16) -> Option<[f32; 3]>) -> Vec<(u8, [f32; 2])> {
        let walls = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_EXTERIOR_WALL_OFFSET);
        let count = self.sdf_read_unsigned_short(walls) as u32;
        let end = |wall: u32| place(self.sdf_read_unsigned_short(walls + 2 + wall * 3));
        let door = |wall: u32| {
            if self.mem[walls + 4 + wall * 3] & 15 < ROOM_WALL_FLAG_LOW_DOOR {
                return None;
            }
            let (from, to) = (end((wall + count - 1) % count)?, end(wall)?);
            Some((wall as u8, [X, Y].map(|axis| (from[axis] + to[axis]) * 0.5)))
        };
        (0..count.min(255)).filter_map(door).collect()
    }

    /// Finds out what the current camera sees.
    pub fn forest_view(&self, look: &ForestLook, vertices: Ptr, num_vertex: u16) -> ForestView {
        let matrix = multiplied(&gl::get_matrix(gl::PROJECTION_MATRIX), &gl::get_matrix(gl::MODELVIEW_MATRIX));
        let place = |i: u16| self.mem.floats::<3>(vertices + i as u32 * VERTEX_SIZE);
        ForestView {
            is_city: look.is_city(),
            outside: (0..num_vertex).map(|i| sides_outside(&matrix, place(i))).collect(),
            hidden: look.trees.hidden_vertices(self.mem.floats(CAMERA_XYZ), self.mem.floats(TARGET_XYZ)),
        }
    }

    /// Draws the leaves in the gates that lead nowhere.
    pub fn forest_draw_gates(&mut self, look: &ForestLook, texture_data: Ptr) {
        if look.leaves.is_empty() {
            return;
        }
        display_cull_off();
        display_pick_texture(self.mem.u32(texture_data + look.leaf_texture() as u32 * 8));
        for leaf in &look.leaves {
            let [r, g, b] = leaf.color;
            gl::color3ub(r, g, b);
            display_start_fan();
            for ([x, y, z], [s, t]) in leaf.corners {
                display_texpos_xy(s, t);
                display_vertex_xyz(x, y, z);
            }
            display_end();
        }
        display_cull_on();
    }

    /// Draws black lines at the edges.
    pub fn forest_draw_edges(&mut self, look: &ForestLook, view: &ForestView, vertices: Ptr) {
        let camera = self.mem.floats(CAMERA_XYZ);
        let width = EDGE_WIDTH * 2.0 * self.display.screen_frustum_y / ZNEAR;
        display_cull_off();
        display_zbuffer_write_off();
        gl::color3ub(0, 0, 0);
        gl::begin(gl::QUADS);
        for edge in &look.edges {
            // They count as stones
            if view.shown(u8::MAX, edge.iter().copied()) == Shown::Nothing {
                continue;
            }
            let edge = edge.map(|vertex| self.mem.floats(vertices + vertex as u32 * VERTEX_SIZE));
            for [x, y, z] in edge_corners(edge, camera, width) {
                display_vertex_xyz(x, y, z);
            }
        }
        display_end();
        display_zbuffer_write_on();
        display_cull_on();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::test_room::TestRoom;

    const TRUNK: Trunk = Trunk { middle: [10.0, 0.0], low: 0.0, high: 20.0, radius: 2.0 };

    #[test]
    fn trees_between_the_camera_and_its_target_are_hidden() {
        assert!(TRUNK.is_between([0.0, 0.0, 10.0], [20.0, 0.0, 0.0]));
        // Beside it, above it, and behind both ends
        assert!(!TRUNK.is_between([0.0, 5.0, 10.0], [20.0, 5.0, 0.0]));
        assert!(!TRUNK.is_between([0.0, 0.0, 50.0], [20.0, 0.0, 40.0]));
        assert!(!TRUNK.is_between([0.0, 0.0, 10.0], [7.0, 0.0, 0.0]));
        assert!(!TRUNK.is_between([13.0, 0.0, 10.0], [30.0, 0.0, 0.0]));
        // From straight above
        assert!(TRUNK.is_between([10.0, 1.0, 50.0], [10.0, 1.0, 1.0]));
        assert!(!TRUNK.is_between([10.0, 3.0, 50.0], [10.0, 3.0, 1.0]));
        // Without a change in height
        assert!(TRUNK.is_between([0.0, 0.0, 5.0], [20.0, 0.0, 5.0]));
        assert!(!TRUNK.is_between([0.0, 0.0, 25.0], [20.0, 0.0, 25.0]));
    }

    #[test]
    fn files_of_trees_have_to_fit() {
        let place = |vertex: u16| (vertex < 6).then_some([vertex as f32, 0.0, vertex as f32 * 10.0]);
        let mut file = b"JTO1\x00\x03\x01\x00".to_vec();
        for radius in [256u16, 0, 0] {
            for number in [0, 1, 2, 3, 4, 5, radius] {
                file.extend(number.to_be_bytes());
            }
        }
        file.extend([0, 1, 1]);
        let trees = Trees::read(&file, &place).unwrap();
        assert_eq!(trees.owners, [0, 1, 1]);
        assert_eq!(trees.trees, [[Trunk { middle: [1.5, 0.0], low: 39.35, high: 50.65, radius: 1.0 + TRUNK_MARGIN }]]);
        assert_eq!(trees.hidden_vertices([-10.0, 0.0, 45.0], [10.0, 0.0, 45.0]), [false, true, true]);
        assert_eq!(trees.hidden_vertices([-10.0, 0.0, 5.0], [10.0, 0.0, 5.0]), [false; 0]);

        assert_eq!(Trees::read(&file[..file.len() - 1], &place), None);
        assert_eq!(Trees::read(b"", &place), None);
        *file.last_mut().unwrap() = 2;
        assert_eq!(Trees::read(&file, &place), None);
    }

    #[test]
    fn only_what_can_be_seen_is_drawn() {
        let view =
            ForestView { is_city: false, outside: vec![0, 1, 1, 3, 2], hidden: vec![false, true, true, true, false] };
        let shown = |texture: u8, strip: &[u16]| view.shown(texture, strip.iter().copied());
        assert_eq!(shown(0, &[1, 2, 3]), Shown::Nothing);
        assert_eq!(shown(0, &[1, 2, 4]), Shown::All);
        assert_eq!(shown(11, &[0, 1, 4]), Shown::Some);
        // The ground stays, even if it has the same vertices
        assert_eq!(shown(7, &[0, 1, 4]), Shown::All);
        let view = ForestView { outside: vec![0; 5], ..view };
        assert_eq!(view.shown(11, [1, 2, 3].into_iter()), Shown::Nothing);
    }

    #[test]
    fn the_sides_of_the_screen_are_known() {
        let mut matrix = [0.0; 16];
        (matrix[0], matrix[5], matrix[15]) = (1.0, 1.0, 1.0);
        assert_eq!(sides_outside(&matrix, [0.0, 0.0, 0.0]), 0);
        assert_eq!(sides_outside(&matrix, [-2.0, 0.0, 0.0]), 1);
        assert_eq!(sides_outside(&matrix, [2.0, 2.0, 0.0]), 2 | 8);
        assert_eq!(sides_outside(&matrix, [0.0, -2.0, 0.0]), 4);
    }

    #[test]
    fn edges_are_turned_to_the_camera() {
        let corners = edge_corners([[0.0, 0.0, 0.0], [0.0, 0.0, 10.0]], [0.0, -10.0, 0.0], 0.1);
        assert!(corners.iter().all(|[_, y, _]| *y < 0.0 && *y > -0.1));
        assert!((corners[0][X] - corners[1][X]).abs() > 0.9 && (corners[2][X] - corners[3][X]).abs() > 0.9);
        assert_eq!(corners.map(|[_, _, z]| z > 5.0), [false, false, true, true]);
    }

    /// Every room, with its first door wall used by a door, or none of them.
    #[test]
    fn all_rooms_have_their_files() {
        let mut room = TestRoom::new();
        let walls = room.file("WALLSET0", SDF_FILE_IS_RDY);
        for (number, name) in ROOMS.iter().enumerate() {
            let srf = room.file(name, SDF_FILE_IS_SRF);
            assert_eq!(room.forest_room_number(srf), Some(number));
            let vertices = srf + room.sdf_read_unsigned_int(srf + SRF_VERTEX_OFFSET) + 2;
            let place = |vertex: u16| Some(room.srf_xyz(vertices + vertex as u32 * 6));
            let doors = room.forest_doors(srf, &place);
            assert!(doors.len() > 1, "{name}");

            room.map_clear();
            assert!(room.map_add_room(srf, 0.0, 0.0, 9000, 0, 0, 3, MAP_ROOM_FLAG_OUTSIDE, 0, 11, 65535, 0));
            room.map_enter_room(srf, walls, 0);
            let closed = room.room.forest.as_ref().unwrap().leaves.len();
            assert!(!room.room.forest.as_ref().unwrap().trees.trees.is_empty(), "{name}");
            room.mem[MAP_ROOM_DATA + 24] = doors[0].0;
            room.map_enter_room(srf, walls, 0);
            let one_open = room.room.forest.as_ref().unwrap().leaves.len();
            assert_eq!(one_open / (doors.len() - 1), closed / doors.len(), "{name}: {closed} {one_open}");
            assert!(one_open < closed && one_open > 0);
        }
        let arena = room.file("ARENA000", SDF_FILE_IS_SRF);
        room.map_enter_room(arena, walls, -1);
        assert!(room.room.forest.is_none());
    }
}
