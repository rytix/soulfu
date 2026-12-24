// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Makes stairs, fences, ledges and the like along the selected vertices.
//!
//! The selected vertices are the path.  First, some new vertices are made around each of them, and they
//! come after those of the path in the list of what's selected.  Then triangles are put between them,
//! and at the end the vertices of the path are removed.

use crate::prelude::*;

pub const HARDPLOPPER_FENCE: u8 = 0;
pub const HARDPLOPPER_STAIRS: u8 = 1;
pub const HARDPLOPPER_LEDGE: u8 = 2;
pub const HARDPLOPPER_LEDGE_LOOP: u8 = 3;
pub const HARDPLOPPER_DECAL: u8 = 4;
pub const HARDPLOPPER_PAVEMENT: u8 = 5;
pub const HARDPLOPPER_BORDER: u8 = 6;
pub const HARDPLOPPER_MINE: u8 = 7;

/// What the room editor asks for.
#[derive(Clone, Copy)]
pub struct HardPlopper {
    /// `HARDPLOPPER_FENCE` and the others
    pub kind: u8,
    /// 64 is the normal one of stairs.  For a decal it's the number of its picture.
    pub width: u8,
    /// Moves the vertices of the path, so that they're all 2 feet apart
    pub normalize: bool,
    /// Ledges get another edge, near the floor
    pub has_ledge_base: bool,
    pub is_ledge_random: bool,
    /// For a border it's the number of its texture, plus 2.
    pub ledge_height: u8,
}

/// The work that's being done.
#[derive(Clone, Copy)]
struct Plop {
    srf_file: Ptr,
    what: HardPlopper,
    /// How wide it is, from the middle to the sides
    scale: f32,
    num_segment: usize,
    /// The first of the new vertices in the list of what's selected.  The ones before are the path.
    first: usize,
}

/// A vertex of the path.
struct Corner {
    index: usize,
    xyz: [f32; 3],
    /// Direction of the path
    forward: [f32; 2],
    /// From the middle to the right side
    side: [f32; 2],
}

/// Texture coordinates of the 4 corners: bottom left, top left, top right and bottom right.
fn texture_box(left: f32, right: f32, top: f32, bottom: f32) -> [[f32; 2]; 4] {
    [[left, bottom], [left, top], [right, top], [right, bottom]]
}

/// Makes the vector 1 long, if it isn't 0.
fn normalized([x, y]: [f32; 2]) -> [f32; 2] {
    let length = sqrt(x * x + y * y);
    if length > 0.0 {
        [x / length, y / length]
    } else {
        [x, y]
    }
}

impl Game {
    /// This function plops a hard coded model type o' thing into an SRF file...  Used for making
    /// stairs and fences in the room editor.  A list of control vertices should be selected to
    /// show what path the stair/fence should take.
    pub fn room_srf_hardplopper(&mut self, srf_file: Ptr, what: HardPlopper) {
        let num_path = self.room.room_select_num as usize;
        if num_path < 2 && what.kind != HARDPLOPPER_DECAL {
            return;
        }
        let plop = Plop {
            srf_file,
            what,
            scale: what.width as f32 * 0.01953125,
            num_segment: num_path.saturating_sub(1),
            first: num_path,
        };

        self.plopper_prepare_path(plop);
        let worked = if what.kind == HARDPLOPPER_DECAL {
            self.plopper_add_decal_corners(plop)
        } else {
            self.plopper_add_corners(plop)
        };
        if worked {
            match what.kind {
                HARDPLOPPER_FENCE => self.plopper_make_fence(plop),
                HARDPLOPPER_STAIRS => self.plopper_make_stairs(plop),
                HARDPLOPPER_LEDGE | HARDPLOPPER_LEDGE_LOOP => self.plopper_make_ledge(plop),
                HARDPLOPPER_DECAL => self.plopper_make_decals(plop),
                HARDPLOPPER_PAVEMENT => self.plopper_make_pavement(plop),
                HARDPLOPPER_BORDER => self.plopper_make_border(plop),
                HARDPLOPPER_MINE => self.plopper_make_mine_track(plop),
                _ => {}
            }
        }

        // Only the path is selected now, and it isn't needed anymore
        self.room.room_select_num = num_path as u16;
        for vertex in (0..50000).rev() {
            if self.room_select_inlist(vertex) {
                self.room_srf_delete_vertex(srf_file, vertex);
            }
        }
        self.room.room_select_num = 0;
        self.room_srf_autotexture(srf_file);
    }

    /// Position of something that's selected.
    fn plopper_xyz(&self, index: usize) -> [f32; 3] {
        self.mem.floats(ROOM_SELECT_XYZ + index as u32 * 12)
    }

    fn plopper_set_xyz(&mut self, index: usize, xyz: [f32; 3]) {
        self.mem.set_floats(ROOM_SELECT_XYZ + index as u32 * 12, &xyz);
    }

    fn plopper_way(&self, from: usize, to: usize) -> [f32; 3] {
        let (from, to) = (self.plopper_xyz(from), self.plopper_xyz(to));
        [X, Y, Z].map(|i| to[i] - from[i])
    }

    fn plopper_distance(&self, from: usize, to: usize) -> f32 {
        let [x, y, z] = self.plopper_way(from, to);
        sqrt(x * x + y * y + z * z)
    }

    /// The distance on the map, without the height.
    fn plopper_flat_distance(&self, from: usize, to: usize) -> f32 {
        let [x, y, _] = self.plopper_way(from, to);
        sqrt(x * x + y * y)
    }
}

// ---- vertices

impl Game {
    fn plopper_prepare_path(&mut self, plop: Plop) {
        if plop.what.normalize {
            for i in 0..plop.num_segment {
                let half = self.plopper_flat_distance(i, i + 1) * 0.5;
                if half > 0.0 {
                    let [x, y, _] = self.plopper_way(i, i + 1);
                    let [move_x, move_y] = [x / half - x, y / half - y];
                    for j in i + 1..=plop.num_segment {
                        let [x, y, z] = self.plopper_xyz(j);
                        self.plopper_set_xyz(j, [x + move_x, y + move_y, z]);
                    }
                }
            }
        }

        let [_, _, start_z] = self.plopper_xyz(0);
        for i in 0..plop.first {
            let [x, y, mut z] = self.plopper_xyz(i);
            if plop.what.kind == HARDPLOPPER_STAIRS && i > 0 {
                z = start_z + i as f32;
            }
            // Leaves some room above the floor for the cartoon lines
            self.plopper_set_xyz(i, [x, y, z + 0.30]);
        }
    }

    /// Makes the vertices around each vertex of the path.  Returns whether there was room for them.
    fn plopper_add_corners(&mut self, plop: Plop) -> bool {
        let is_loop = plop.what.kind == HARDPLOPPER_LEDGE_LOOP;
        let last = plop.num_segment;
        let mut worked = true;
        let mut last_forward = [0.0; 2];
        for i in 0..last {
            if self.plopper_flat_distance(i, i + 1) > 0.0 {
                let forward = self.plopper_forward(i, i + 1);
                if i == 0 {
                    last_forward = if is_loop { self.plopper_forward(last, 0) } else { forward };
                }
                worked &= self.plopper_add_corner(plop, i, last_forward, forward);
                last_forward = forward;

                if i + 1 == last {
                    let next_forward = if is_loop { self.plopper_forward(last, 0) } else { forward };
                    worked &= self.plopper_add_corner(plop, last, forward, next_forward);
                }
            }
        }
        worked
    }

    fn plopper_forward(&self, from: usize, to: usize) -> [f32; 2] {
        let [x, y, _] = self.plopper_way(from, to);
        normalized([x, y])
    }

    /// The side is between those of the segments before and after it.
    fn plopper_add_corner(&mut self, plop: Plop, index: usize, before: [f32; 2], after: [f32; 2]) -> bool {
        let corner = Corner {
            index,
            xyz: self.plopper_xyz(index),
            forward: if index == plop.num_segment { before } else { after },
            side: [(before[Y] + after[Y]) * -plop.scale, (before[X] + after[X]) * plop.scale],
        };
        let vertices = match plop.what.kind {
            HARDPLOPPER_FENCE => Self::plopper_fence_corner(plop, corner),
            HARDPLOPPER_STAIRS => self.plopper_stairs_corner(plop, corner),
            HARDPLOPPER_LEDGE | HARDPLOPPER_LEDGE_LOOP => self.plopper_ledge_corner(plop, corner),
            HARDPLOPPER_PAVEMENT | HARDPLOPPER_BORDER => corner.profile(&[(-1.0, 0.0), (1.0, 0.0)]),
            HARDPLOPPER_MINE => corner.profile(&[
                // Left rail
                (-1.25, 0.3),
                (-1.25, 0.8),
                (-1.0, 0.8),
                (-1.0, 0.3),
                // Right rail
                (1.0, 0.3),
                (1.0, 0.8),
                (1.25, 0.8),
                (1.25, 0.3),
                // Wooden tie
                (-1.75, 0.0),
                (1.75, 0.0),
            ]),
            _ => vec![],
        };
        self.plopper_add_vertices(plop, &vertices)
    }

    fn plopper_add_vertices(&mut self, plop: Plop, vertices: &[[f32; 3]]) -> bool {
        let mut worked = true;
        for [x, y, z] in vertices {
            worked &= self.room_srf_add_vertex(plop.srf_file, *x, *y, *z, 1);
        }
        worked
    }

    /// A post, with the ends of the rails that come from the last post and go to the next one.
    fn plopper_fence_corner(plop: Plop, corner: Corner) -> Vec<[f32; 3]> {
        let [x, y, z] = corner.xyz;
        let [side_x, side_y] = corner.side;
        let [post_x, post_y] = normalized([side_x - side_y, side_y + side_x]).map(|i| i * plop.scale);
        let post = [[post_x, post_y], [-post_y, post_x], [-post_x, -post_y], [post_y, -post_x]];

        let mut vertices = vec![];
        let add_rails = |vertices: &mut Vec<[f32; 3]>, a: [f32; 2], b: [f32; 2], away: f32| {
            let [away_x, away_y] = corner.forward.map(|i| i * away);
            for z in [z + 1.25, z + 3.5] {
                let middle = [X, Y].map(|i| (a[i] + b[i]) * 0.5);
                for (offset, z) in [(a, z), (b, z), (middle, z - 0.75)] {
                    vertices.push([x + offset[X] + away_x, y + offset[Y] + away_y, z]);
                }
            }
        };
        if corner.index > 0 {
            add_rails(&mut vertices, post[0], post[1], -0.22);
        }
        for z in [z, z + 4.0] {
            vertices.extend(post.map(|offset| [x + offset[X], y + offset[Y], z]));
        }
        if corner.index < plop.num_segment {
            add_rails(&mut vertices, post[2], post[3], 0.22);
        }
        vertices
    }

    /// The low and the high end of a step, and the floor below it.  The first one is on the floor
    /// already, and there's no step after the last one.
    fn plopper_stairs_corner(&self, plop: Plop, corner: Corner) -> Vec<[f32; 3]> {
        let [x, y, z] = corner.xyz;
        let [side_x, side_y] = corner.side;
        let [_, _, floor_z] = self.plopper_xyz(0);
        let mut heights = vec![z];
        if corner.index < plop.num_segment {
            heights.push(z + 1.0);
        }
        if corner.index > 0 {
            heights.push(floor_z);
        }
        heights.into_iter().flat_map(|z| [[x - side_x, y - side_y, z], [x + side_x, y + side_y, z]]).collect()
    }

    fn plopper_ledge_corner(&mut self, plop: Plop, corner: Corner) -> Vec<[f32; 3]> {
        let [x, y, z] = corner.xyz;
        let [side_x, side_y] = corner.side;
        let top_z = z + plop.what.ledge_height as f32;
        if plop.what.has_ledge_base {
            let base = self.plopper_ledge_offset(plop, &corner);
            let edge = self.plopper_ledge_offset(plop, &corner);
            let back = self.plopper_ledge_offset(plop, &corner);
            vec![
                [x, y, z],
                [x - side_x * 0.5, y - side_y * 0.5, z],
                [x, y, z + 1.0 + base[Z] * 0.5],
                [x - edge[X], y - edge[Y], top_z + edge[Z]],
                [x + side_x - back[X], y + side_y - back[Y], top_z + back[Z]],
            ]
        } else {
            let edge = self.plopper_ledge_offset(plop, &corner);
            let back = self.plopper_ledge_offset(plop, &corner);
            vec![
                [x + side_x * 0.5, y + side_y * 0.5, z],
                [x, y, z],
                [x - edge[X], y - edge[Y], top_z + edge[Z] - 1.0],
                [x + side_x - back[X], y + side_y - back[Y], top_z + back[Z] - 1.0],
            ]
        }
    }

    /// Makes a ledge look less even.
    fn plopper_ledge_offset(&mut self, plop: Plop, corner: &Corner) -> [f32; 3] {
        if !plop.what.is_ledge_random {
            return [0.0; 3];
        }
        let out = self.random_number() as f32 * (ONE_OVER_256 * 0.5);
        let up = self.random_number() as f32 * ONE_OVER_256;
        [out * corner.side[X], out * corner.side[Y], up - 0.5]
    }

    /// There's a decal on each vertex of the path.
    fn plopper_add_decal_corners(&mut self, plop: Plop) -> bool {
        let mut worked = true;
        for i in 0..plop.first {
            let [x, y, z] = self.plopper_xyz(i);
            let corners = [[-2.0, 2.0], [-2.0, -2.0], [2.0, -2.0], [2.0, 2.0]];
            worked &= self.plopper_add_vertices(plop, &corners.map(|offset| [x + offset[X], y + offset[Y], z]));
        }
        worked
    }
}

impl Corner {
    /// Vertices beside the path: how many times the width to the right, and how high.
    fn profile(&self, places: &[(f32, f32)]) -> Vec<[f32; 3]> {
        let [x, y, z] = self.xyz;
        places.iter().map(|(right, up)| [x + self.side[X] * right, y + self.side[Y] * right, z + up]).collect()
    }
}

// ---- triangles

impl Game {
    /// The vertices are numbers in the list of what's selected.
    fn plopper_add_triangle(&mut self, plop: Plop, texture: u8, vertices: [usize; 3], texture_xy: [[f32; 2]; 3]) {
        let vertices = vertices.map(|i| self.room.room_select_list[i]);
        self.room_srf_add_texture_triangle(plop.srf_file, texture, vertices, texture_xy);
    }

    /// Two triangles: a, b, c and a, c, d.
    fn plopper_add_quad(&mut self, plop: Plop, texture: u8, vertices: [usize; 4], texture_xy: [[f32; 2]; 4]) {
        for corners in [[0, 1, 2], [0, 2, 3]] {
            self.plopper_add_triangle(plop, texture, corners.map(|i| vertices[i]), corners.map(|i| texture_xy[i]));
        }
    }

    /// The same, but split the other way: a, b, d and b, c, d.
    fn plopper_add_quad_bd(&mut self, plop: Plop, texture: u8, vertices: [usize; 4], texture_xy: [[f32; 2]; 4]) {
        for corners in [[0, 1, 3], [1, 2, 3]] {
            self.plopper_add_triangle(plop, texture, corners.map(|i| vertices[i]), corners.map(|i| texture_xy[i]));
        }
    }

    fn plopper_make_fence(&mut self, plop: Plop) {
        //  s+4    s+5     s+12    s+11                s+17    s+18
        //  s+7    s+6         s+13                        s+19
        //  s+0    s+1
        //  s+3    s+2
        let end = texture_box(0.8125, 0.96875, 0.53125, 0.9375);
        let side = texture_box(0.0625, 0.8125, 0.53125, 0.9375);
        for i in 0..=plop.num_segment {
            let s = plop.first + i * 20;
            self.plopper_add_quad(plop, 16, [s + 4, s + 5, s + 6, s + 7], end);
            self.plopper_add_triangle(plop, 16, [s + 2, s + 1, s], [end[2], end[1], end[0]]);
            self.plopper_add_triangle(plop, 16, [s + 3, s + 2, s], [end[3], end[2], end[0]]);

            self.plopper_add_quad(plop, 16, [s + 7, s + 6, s + 2, s + 3], side);
            self.plopper_add_quad(plop, 16, [s + 4, s + 7, s + 3, s], side);
            self.plopper_add_quad(plop, 16, [s + 5, s + 4, s, s + 1], side);
            self.plopper_add_quad(plop, 16, [s + 6, s + 5, s + 1, s + 2], side);

            if i < plop.num_segment {
                let length = self.plopper_flat_distance(s + 8, s + 14);
                let [a, b, c, d] = texture_box(0.0, length * 0.15, 0.0625, 0.4375);
                // The bottom rail, and then the top one
                for s in [s, s + 3] {
                    self.plopper_add_triangle(plop, 16, [s + 8, s + 9, s + 10], [a, b, c]);
                    self.plopper_add_triangle(plop, 16, [s + 14, s + 15, s + 16], [a, c, d]);
                    self.plopper_add_quad(plop, 16, [s + 8, s + 15, s + 14, s + 9], [b, c, d, a]);
                    self.plopper_add_quad(plop, 16, [s + 15, s + 8, s + 10, s + 16], [b, c, d, a]);
                    self.plopper_add_quad(plop, 16, [s + 9, s + 14, s + 16, s + 10], [b, c, d, a]);
                }
            }
        }
    }

    fn plopper_make_stairs(&mut self, plop: Plop) {
        let mut left_length = 4.0;
        let mut right_length = 0.5;
        let mut s = plop.first;
        for i in 0..plop.num_segment {
            // s+2    s+3       next     next+1
            // s+0    s+1
            // floor  floor+1   next_floor
            let (next, floor) = if i > 0 { (s + 6, s + 4) } else { (s + 4, s) };
            // The last one doesn't have a high end
            let next_floor = next + if i + 1 < plop.num_segment { 4 } else { 2 };

            // Riser, and the part to walk on
            let left = (self.rand() & 255) as f32 * ONE_OVER_256;
            let right = left + plop.scale * WALL_TEXTURE_SCALE * 4.0;
            self.plopper_add_quad_bd(
                plop,
                6,
                [s, s + 2, s + 3, s + 1],
                texture_box(left, right, 0.0, WALL_TEXTURE_SCALE),
            );
            self.plopper_add_quad_bd(plop, 5, [s + 2, next, next + 1, s + 3], texture_box(left, right, 0.05, 0.95));

            // Right wall
            let wall_y = |game: &Self, index: usize| 1.0 - game.plopper_xyz(index)[Z] * WALL_TEXTURE_SCALE;
            let length = self.plopper_flat_distance(s + 3, next + 1);
            let left = right_length * WALL_TEXTURE_SCALE;
            let right = (right_length + length) * WALL_TEXTURE_SCALE;
            let [a, b, c, d] = texture_box(left, right, wall_y(self, s + 3), wall_y(self, next_floor + 1));
            let start = [left, wall_y(self, s + 1)];
            self.plopper_add_triangle(plop, 6, [s + 1, s + 3, next + 1], [start, b, c]);
            self.plopper_add_triangle(plop, 6, [s + 1, next + 1, next_floor + 1], [start, c, d]);
            if i > 0 {
                self.plopper_add_triangle(plop, 6, [s + 1, next_floor + 1, floor + 1], [start, d, a]);
            }
            right_length += length;

            // Left wall
            let length = self.plopper_flat_distance(s + 2, next);
            let left = (left_length - length) * WALL_TEXTURE_SCALE;
            let right = left_length * WALL_TEXTURE_SCALE;
            let [a, b, c, d] = texture_box(left, right, wall_y(self, s + 2), wall_y(self, next_floor));
            let start = [right, wall_y(self, s)];
            self.plopper_add_triangle(plop, 6, [s, next, s + 2], [start, b, c]);
            self.plopper_add_triangle(plop, 6, [s, next_floor, next], [start, a, b]);
            if i > 0 {
                self.plopper_add_triangle(plop, 6, [s, floor, next_floor], [start, d, a]);
            }
            left_length -= length;

            // Nobody sees the bottom, but it's needed for the cartoon lines
            self.plopper_add_quad(plop, 6, [floor, floor + 1, next_floor + 1, next_floor], [[0.0; 2]; 4]);
            s = next;
        }
    }

    fn plopper_make_ledge(&mut self, plop: Plop) {
        let is_loop = plop.what.kind == HARDPLOPPER_LEDGE_LOOP;
        // Each corner starts with the bottom.  Then there's the base, if it has one, and the wall
        let wall = if plop.what.has_ledge_base { 2 } else { 1 };
        let size = wall + 3;
        // Where the segment starts and ends
        let ends = |i: usize| {
            let next = if i >= plop.num_segment { 0 } else { i + 1 };
            (plop.first + i * size, plop.first + next * size)
        };

        let mut scale = WALL_TEXTURE_SCALE;
        if is_loop {
            // Changes the size of the texture a bit, so that it fits all the way around
            let mut length = 0.0;
            for i in 0..=plop.num_segment {
                let (s, next) = ends(i);
                length += self.plopper_flat_distance(s + wall + 1, next + wall + 1);
            }
            if length > 0.0 {
                scale = (length * WALL_TEXTURE_SCALE) as i32 as f32 / length;
            }
        }

        let mut start = 0.0;
        for i in 0..plop.num_segment + is_loop as usize {
            let (s, next) = ends(i);
            let end = start + self.plopper_flat_distance(s + wall + 1, next + wall + 1);
            let (left, right) = (end * scale, start * scale);
            start = end;

            let flat = texture_box(left, right, 0.0390625, 0.9609375);
            let mut add_strip = |texture: u8, at: usize, texture_xy: [[f32; 2]; 4]| {
                self.plopper_add_quad(plop, texture, [next + at, next + at + 1, s + at + 1, s + at], texture_xy);
            };
            add_strip(5, wall + 1, flat);
            if plop.what.has_ledge_base {
                add_strip(5, 1, flat);
            }
            // Nobody sees the bottom, but it's needed for the cartoon lines
            add_strip(5, 0, flat);

            let height = self.plopper_way(next + wall, next + wall + 1)[Z];
            let texture_xy = texture_box(left, right, 0.0, height * WALL_TEXTURE_SCALE);
            self.plopper_add_quad(plop, 4, [next + wall, next + wall + 1, s + wall + 1, s + wall], texture_xy);
        }
    }

    fn plopper_make_decals(&mut self, plop: Plop) {
        // The texture has 4 by 4 pictures
        let picture = plop.what.width & 15;
        let (x, y) = ((picture & 3) as f32 * 0.25, (picture >> 2) as f32 * 0.25);
        let texture_xy = texture_box(x + 0.0078125, x + 0.2421875, y + 0.0078125, y + 0.2421875);
        for i in 0..plop.first {
            let s = plop.first + i * 4;
            self.plopper_add_quad(plop, 29, [s, s + 1, s + 2, s + 3], texture_xy);
        }
    }

    fn plopper_make_pavement(&mut self, plop: Plop) {
        for i in 0..plop.num_segment {
            let s = plop.first + i * 2;
            // The stones don't get cut
            let [left, right] = [s, s + 1].map(|s| {
                let length = self.plopper_distance(s, s + 2) * WALL_TEXTURE_SCALE * 4.0 + 0.25;
                (length * 4.0) as i32 as f32 * 0.25
            });
            let texture_xy = [[0.0, 0.0], [0.0, left], [1.0, right], [1.0, 0.0]];
            self.plopper_add_quad(plop, 17, [s, s + 2, s + 3, s + 1], texture_xy);
        }
    }

    /// Where the texture ends in a segment that has its texture from `start` on.  The left and the right
    /// side may not have the same length.
    fn plopper_texture_end(&self, start: f32, left: [usize; 2], right: [usize; 2]) -> f32 {
        let [left, right] =
            [left, right].map(|[from, to]| start + self.plopper_distance(from, to) * WALL_TEXTURE_SCALE * 2.0);
        (left + right) * 0.5
    }

    fn plopper_make_border(&mut self, plop: Plop) {
        let texture = (plop.what.ledge_height - 2) & 31;
        let mut start = 0.0;
        for i in 0..plop.num_segment {
            let s = plop.first + i * 2;
            let end = self.plopper_texture_end(start, [s, s + 2], [s + 1, s + 3]);
            let texture_xy = [[start, 0.0625], [end, 0.0625], [end, 0.9375], [start, 0.9375]];
            self.plopper_add_quad(plop, texture, [s, s + 2, s + 3, s + 1], texture_xy);
            start = end;
        }
    }

    fn plopper_make_mine_track(&mut self, plop: Plop) {
        let mut start = 0.0;
        for i in 0..plop.num_segment {
            let s = plop.first + i * 10;
            let next = s + 10;
            let end = self.plopper_texture_end(start, [s + 8, next + 8], [s + 9, next + 9]);

            for rail in [0, 4] {
                let (s, next) = (s + rail, next + rail);
                let mut texture_xy = [[0.0; 2]; 4];
                for (side, after) in [(0, 1), (1, 2), (2, 3), (3, 0)] {
                    let (top, bottom) = (side as f32 * 0.25, (side + 1) as f32 * 0.25);
                    texture_xy = [[start * 0.25, top], [end * 0.25, top], [end * 0.25, bottom], [start * 0.25, bottom]];
                    self.plopper_add_quad(plop, 14, [s + side, next + side, next + after, s + after], texture_xy);
                }
                // The ends of the track
                if i == 0 {
                    self.plopper_add_quad(plop, 14, [s, s + 1, s + 2, s + 3], texture_xy);
                }
                if i + 1 == plop.num_segment {
                    self.plopper_add_quad(plop, 14, [next, next + 3, next + 2, next + 1], texture_xy);
                }
            }

            // Wooden ties
            let texture_xy = [[start, 0.0], [end, 0.0], [end, 1.0], [start, 1.0]];
            self.plopper_add_quad(plop, 15, [s + 8, next + 8, next + 9, s + 9], texture_xy);
            start = end;
        }
    }
}
