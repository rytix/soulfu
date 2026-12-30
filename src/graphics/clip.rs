// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Finds out where on the picture the corners of the room are, and cuts off what can't be seen.
//!
//! The graphics card does that by itself (see `gpu.wgsl`).  This is only for drawing in memory.

use crate::graphics::raster::{double_size, unpacked, Corner, Point, ResidentState, ResidentVertex, View, GRID};

/// A corner that's in front of the camera, but not on the picture yet.
#[derive(Clone, Copy, Default)]
struct Vertex {
    /// What's visible is between -w and w
    place: [f32; 4],
    tex: [f32; 2],
    color: [f32; 4],
}

/// Puts things on a picture.
pub struct Clipper<'a> {
    pub view: &'a View,
    /// The height of the picture
    pub height: f32,
    /// If only one side is visible: TRUE for the clockwise one
    pub visible: Option<bool>,
}

impl Clipper<'_> {
    fn vertex(&self, [x, y, z]: [f32; 3], tex: [f32; 2], color: [f32; 4]) -> Vertex {
        let m = &self.view.matrix;
        let place = std::array::from_fn(|i| m[i] * x + m[i + 4] * y + m[i + 8] * z + m[i + 12]);
        Vertex { place, tex, color }
    }

    fn point(&self, point: &Point) -> Vertex {
        let (xyz, tex, color) = unpacked(point);
        self.vertex(xyz, tex, color.map(|part| part as f32 / 255.0))
    }

    /// Gives the triangles that are left of one.
    pub fn triangle(&self, points: &[Point; 3], draw: impl FnMut([Corner; 3])) {
        self.visible_part([0, 1, 2].map(|i| self.point(&points[i])), draw);
    }

    /// Gives the triangles that are left of something that would stay on the graphics card.
    pub fn mesh(&self, state: &ResidentState, vertices: &[ResidentVertex], mut draw: impl FnMut([Corner; 3])) {
        let vertex = |vertex: &ResidentVertex| {
            let ResidentVertex { xyz, normal, uv, color, .. } = *vertex;
            if state.outline {
                let thicker = std::array::from_fn(|i| xyz[i] + normal[i] * state.line_size);
                self.vertex(thicker, uv, [0.0, 0.0, 0.0, 1.0])
            } else {
                self.vertex(xyz, uv, color)
            }
        };
        for triangle in vertices.as_chunks::<3>().0 {
            let owner = triangle[0].owner as usize;
            if state.hidden[owner / 32] & (1 << (owner % 32)) == 0 {
                self.visible_part([0, 1, 2].map(|i| vertex(&triangle[i])), &mut draw);
            }
        }
    }

    fn visible_part(&self, corners: [Vertex; 3], draw: impl FnMut([Corner; 3])) {
        if corners.iter().any(|vertex| !vertex.place.iter().all(|part| part.is_finite())) {
            return;
        }
        if corners.iter().all(Vertex::is_near) {
            return self.fan(&corners, draw);
        }
        // A shared outside plane proves that the whole triangle is invisible.
        // Avoid allocating and clipping the polygon when no part can be drawn.
        if (0..SIDES).any(|side| corners.iter().all(|corner| corner.distance(side) < 0.0)) {
            return;
        }
        if let Some(polygon) = cut_polygon(corners) {
            self.fan(&polygon, draw);
        }
    }

    /// Draws a polygon that can be seen, if it's turned the right way.
    fn fan(&self, polygon: &[Vertex], mut draw: impl FnMut([Corner; 3])) {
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
            if size != 0 && self.visible.is_none_or(|clockwise| (size > 0) == clockwise) {
                draw(corners);
            }
        }
    }

    /// Gives the part of a line that can be seen.
    pub fn line(&self, points: &[Point; 2]) -> Option<[Corner; 2]> {
        let mut ends = [0, 1].map(|i| self.point(&points[i]));
        if ends.iter().any(|vertex| !vertex.place.iter().all(|part| part.is_finite())) {
            return None;
        }
        for side in 0..SIDES {
            match ends.map(|end| end.distance(side) < 0.0) {
                [true, true] => return None,
                [true, false] => ends[0] = ends[0].cut(&ends[1], side),
                [false, true] => ends[1] = ends[0].cut(&ends[1], side),
                [false, false] => {}
            }
        }
        ends.iter().all(Vertex::projectable).then(|| ends.map(|end| self.corner(&end)))
    }

    /// Finds out where on the picture a corner is.
    fn corner(&self, vertex: &Vertex) -> Corner {
        let [x, y, z, w] = vertex.place;
        let over_w = 1.0 / w;
        let [left, bottom, width, height] = self.view.viewport.map(|value| value as f32);
        let grid = |pixels: f32| (pixels * GRID as f32 + 0.5).floor() as i32;
        let [near, far] = self.view.depth_range;
        Corner {
            x: grid(left + (x * over_w + 1.0) * 0.5 * width),
            y: grid(self.height - bottom - (y * over_w + 1.0) * 0.5 * height),
            depth: near + (z * over_w + 1.0) * 0.5 * (far - near),
            over_w,
            tex: vertex.tex.map(|value| value * over_w),
            color: vertex.color.map(|value| value * over_w),
        }
    }
}

/// Cuts off everything that's outside.  None if nothing is left.
fn cut_polygon(corners: [Vertex; 3]) -> Option<Vec<Vertex>> {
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
            return None;
        }
    }
    Some(polygon)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_plane_keeps_a_positive_projective_divisor() {
        let a = Vertex { place: [0.0, 0.0, 0.0, 32768.0], tex: [0.0; 2], color: [1.0; 4] };
        let b = Vertex { place: [0.0, 0.0, 0.0, -32768.0], tex: [0.0; 2], color: [1.0; 4] };
        let cut = a.cut(&b, 0);
        assert_eq!(cut.place[3], MIN_PROJECTIVE_W);
        assert!(cut.place[3].recip().is_finite());
        assert_eq!(b.cut(&a, 0).place, cut.place);
    }
}
