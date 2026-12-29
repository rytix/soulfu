// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Project one constant-color model layer at a time. Never share screen coordinates between views.

use super::{double_size, with, Corner, Gl, Matrix, Vertex, SIDES};
use crate::graphics::raster::{first_center, Projected};

#[derive(Clone, Copy)]
struct Point {
    vertex: Vertex,
    screen: Option<Corner>,
    index: Option<(u32, u32)>,
}

pub(crate) struct Layer<'a> {
    gl: &'a mut Gl,
    matrix: Matrix,
    height: i32,
    points: Vec<Option<Point>>,
    seams: std::collections::HashMap<(usize, [u32; 2]), usize>,
    epoch: u32,
    mesh: Projected,
}

pub(crate) fn layer(count: usize, draw: impl FnOnce(&mut Layer<'_>)) {
    with(|gl| {
        let height = gl.canvas.as_ref().map_or(0, |canvas| canvas.size().1 as i32);
        if let Some(canvas) = &gl.canvas {
            if gl.visible {
                let paint = gl.paint(canvas.size().1 as i32 * gl.zoom);
                gl.canvas.as_mut().unwrap().set_paint(paint);
            }
        }
        let matrix = *gl.combined.get_or_insert_with(|| {
            let [model_view, projection, _] = &gl.stacks;
            super::multiplied(projection.last().unwrap(), model_view.last().unwrap())
        });
        let mut layer = Layer {
            gl,
            matrix,
            height,
            points: vec![None; count],
            seams: Default::default(),
            epoch: 0,
            mesh: Projected::default(),
        };
        draw(&mut layer);
        layer.flush();
    });
}

impl Layer<'_> {
    pub(crate) fn vertex(&mut self, id: usize, xyz: impl FnOnce() -> [f32; 3], uv: Option<[f32; 2]>) -> usize {
        if let Some(tex) = uv {
            self.gl.tex = tex;
        }
        let tex = self.gl.tex;
        if let Some(mut p) = self.points[id] {
            // UV seams may reference the same geometric point. Even signed zeros must survive.
            if p.vertex.tex.map(f32::to_bits) != tex.map(f32::to_bits) {
                let key = (id, tex.map(f32::to_bits));
                if let Some(&other) = self.seams.get(&key) {
                    return other;
                }
                p.vertex.tex = tex;
                if let Some(screen) = &mut p.screen {
                    screen.tex = tex.map(|v| v * screen.over_w);
                }
                p.index = None;
                let other = self.points.len();
                self.points.push(Some(p));
                self.seams.insert(key, other);
                return other;
            }
        } else {
            let [x, y, z] = xyz();
            let m = self.matrix;
            let place = std::array::from_fn(|i| m[i] * x + m[i + 4] * y + m[i + 8] * z + m[i + 12]);
            let vertex = Vertex { place, tex, color: self.gl.color };
            let screen = (vertex.projectable() && vertex.is_near()).then(|| self.gl.corner(&vertex));
            self.points[id] = Some(Point { vertex, screen, index: None });
        }
        id
    }

    pub(crate) fn triangle(&mut self, mut ids: [usize; 3]) {
        if !self.gl.visible || self.height == 0 {
            return;
        }
        let [Some(a), Some(b), Some(c)] = ids.map(|id| self.points[id].as_ref().unwrap().screen) else {
            let tri = ids.map(|i| self.points[i].unwrap().vertex);
            if (0..SIDES).any(|s| tri.iter().all(|v| v.distance(s) < 0.0)) {
                return;
            }
            // Keep clipped polygons in sequence and let the original clipper decide their shape.
            self.flush();
            self.gl.triangle(tri, tri[2].color);
            return;
        };
        let area = double_size(&[a, b, c]);
        if area == 0 || self.gl.cull_on && (area > 0) != self.gl.clockwise {
            return;
        }
        let top = first_center(a.y.min(b.y).min(c.y)).max(0);
        let bottom = first_center(a.y.max(b.y).max(c.y)).min(self.height);
        if top >= bottom {
            return;
        }
        if area < 0 {
            ids.swap(1, 2);
        }
        for id in ids {
            let p = self.points[id].as_mut().unwrap();
            let index = if let Some((_, index)) = p.index.filter(|t| t.0 == self.epoch) {
                index
            } else {
                let next = self.mesh.corners.len() as u32;
                self.mesh.corners.push(p.screen.unwrap());
                p.index = Some((self.epoch, next));
                next
            };
            self.mesh.indices.push(index);
        }
    }

    fn flush(&mut self) {
        if !self.mesh.indices.is_empty() {
            self.gl.canvas.as_mut().unwrap().indexed(std::mem::take(&mut self.mesh));
            self.epoch += 1;
        }
    }
}
