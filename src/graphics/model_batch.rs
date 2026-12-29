// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Keep camera-independent work for one drawing of the world, then release it.

use super::gl;
use crate::prelude::*;
use std::collections::HashMap;

type Key = (Ptr, Ptr, Ptr);

#[derive(Default)]
pub(crate) struct Batches {
    pub enabled: bool,
    poses: HashMap<Key, Pose>,
    bytes: usize,
}

impl Batches {
    pub(crate) fn clear(&mut self) {
        self.enabled = false;
        self.poses.clear();
        self.bytes = 0;
    }
}

struct Pose {
    frame: Vec<u8>,
    bones: Vec<u8>,
    vertices: Vec<u8>,
    shadow: Option<Shadow>,
}

impl Pose {
    // Binding IDs, weights and coefficients are input. Position and normal are output.
    fn restore(&self, vertices: &mut [u8]) -> bool {
        if self.vertices.len() != vertices.len() {
            return false;
        }
        if self.vertices == vertices {
            return true;
        }
        let saved = self.vertices.as_chunks::<64>().0.iter();
        if !saved
            .clone()
            .zip(vertices.as_chunks::<64>().0.iter())
            .all(|(a, b)| a[12..15] == b[12..15] && a[27..] == b[27..])
        {
            return false;
        }
        for (src, dst) in saved.zip(vertices.as_chunks_mut::<64>().0.iter_mut()) {
            dst[..27].copy_from_slice(&src[..27]);
        }
        true
    }
}

impl Game {
    pub(crate) fn begin_model_views(&mut self) {
        self.render.batches.enabled = !DEVTOOL
            && self.platform.uses_gpu_renderer()
            && !crate::playtest::active()
            && std::env::var_os("SOULFU_INDEXED").is_some_and(|v| v == "1");
    }

    pub(super) fn pose_model(&mut self, model: &RdyFrame, frame: Ptr) {
        let base = model.base_model_data;
        let bone = model.bone_data;
        if !self.render.batches.enabled || model.num_vertex < 32 {
            self.render_bone_frame(base, bone, frame);
            return;
        }
        let key = (base, bone, frame);
        let n = u32::from(model.num_bone);
        let len = u32::from(model.num_vertex) * 64;
        let frame_len = n * 24 + u32::from(model.num_joint) * 12;
        let pose = self.mem.slice(frame, frame_len);
        let bones = self.mem.slice(bone, n * 9);
        if let Some(saved) = self.render.batches.poses.get(&key) {
            if saved.frame == pose && saved.bones == bones {
                let vertices = self.mem.slice_mut(model.vertex_data, len);
                if saved.restore(vertices) {
                    return;
                }
            }
        }
        if let Some(old) = self.render.batches.poses.remove(&key) {
            self.render.batches.bytes -= old.frame.len() + old.vertices.len() + old.bones.len();
        }
        self.render_bone_frame(base, bone, frame);
        let vertices = self.mem.slice(model.vertex_data, len);
        let bytes = (len + frame_len + n * 9) as usize;
        // Billboard anchors use CAMERA_FORE_XYZ. Do not reuse them, even within a split frame.
        if self.render.batches.bytes + bytes > 16 * 1024 * 1024
            || vertices.as_chunks::<64>().0.iter().any(|v| v[14] & 128 != 0)
        {
            return;
        }
        self.render.batches.bytes += bytes;
        self.render.batches.poses.insert(
            key,
            Pose {
                frame: self.mem.slice(frame, frame_len).to_vec(),
                bones: self.mem.slice(bone, n * 9).to_vec(),
                vertices: vertices.to_vec(),
                shadow: None,
            },
        );
    }

    pub(super) fn indexed_layer(
        &self,
        model: &RdyFrame,
        data: &mut Ptr,
        outline: Option<f32>,
        enviro: bool,
        matrix: [f32; 6],
        movement: [f32; 2],
    ) {
        gl::layer(model.num_vertex as usize, |layer| {
            for fan in [false, true] {
                let count = self.mem.u16(*data);
                *data += 2;
                for _ in 0..count {
                    let n = self.mem.u16(*data);
                    *data += 2;
                    let (mut first, mut prev) = (0, 0);
                    for k in 0..n {
                        let id = self.mem.u16(*data);
                        let at = model.vertex_data + u32::from(id) * 64;
                        let uv = if outline.is_some() {
                            None
                        } else {
                            let [s, t] = if enviro {
                                let [x, y, z] = self.mem.floats(at + 15);
                                [
                                    x * matrix[0] + y * matrix[1] + z * matrix[2],
                                    x * matrix[3] + y * matrix[4] + z * matrix[5],
                                ]
                            } else {
                                self.mem.floats(model.tex_vertex_data + u32::from(self.mem.u16(*data + 2)) * 8)
                            };
                            Some([s + movement[0], t + movement[1]])
                        };
                        *data += 4;
                        let current = layer.vertex(
                            id as usize,
                            || {
                                let point: [f32; 3] = self.mem.floats(at);
                                if let Some(size) = outline {
                                    let normal: [f32; 3] = self.mem.floats(at + 15);
                                    std::array::from_fn(|j| point[j] + normal[j] * size)
                                } else {
                                    point
                                }
                            },
                            uv,
                        );
                        if k == 0 {
                            first = current;
                        }
                        if k >= 2 {
                            layer.triangle(if fan || k % 2 == 0 {
                                [first, prev, current]
                            } else {
                                [prev, first, current]
                            });
                            if !fan {
                                first = prev;
                            }
                        }
                        prev = current;
                    }
                }
            }
        });
    }

    pub(super) fn indexed_shadow(&mut self, model: &RdyFrame, frame: Ptr) {
        let light: [f32; 4] = self.mem.floats(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ);
        let edge_data = model.bone_data + u32::from(model.num_bone) * 9;
        let count = u32::from(self.mem.u16(edge_data));
        if count == 0 {
            return;
        }
        let edges = self.mem.slice(edge_data + 2, count * 8);
        let key = (model.base_model_data, model.bone_data, frame);
        let pose = self.render.batches.poses.get_mut(&key);
        if let Some(shadow) = pose.as_ref().and_then(|p| p.shadow.as_ref()) {
            if shadow.light == light.map(f32::to_bits) && shadow.edges == edges {
                return shadow.draw();
            }
        }
        let points = (0..u32::from(model.num_vertex))
            .map(|i| {
                let at = model.vertex_data + i * 64;
                let p: [f32; 3] = self.mem.floats(at);
                let normal: [f32; 3] = self.mem.floats(at + 15);
                std::array::from_fn(|j| p[j] + normal[j] * 0.0875)
            })
            .collect();
        let edge_ids = (0..count).map(|i| [0, 2, 4, 6].map(|j| usize::from(self.mem.u16(edge_data + 2 + i * 8 + j))));
        let shadow = Shadow::new(light, edges, points, edge_ids);
        shadow.draw();
        if let Some(pose) = pose {
            pose.shadow = Some(shadow);
        }
    }
}

struct Shadow {
    light: [u32; 4],
    edges: Vec<u8>,
    points: Vec<[f32; 3]>,
    silhouette: Vec<[usize; 2]>,
}

impl Shadow {
    fn new(light: [f32; 4], edges: &[u8], mut points: Vec<[f32; 3]>, ids: impl Iterator<Item = [usize; 4]>) -> Self {
        let [x, y, z, floor] = light;
        let dir = [x, y, z];
        let sub = |a: [f32; 3], b: [f32; 3]| std::array::from_fn(|j| a[j] - b[j]);
        let cross = |a: [f32; 3], b: [f32; 3]| {
            [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
        };
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let mut silhouette = Vec::new();
        for face in ids {
            let [a, b, c, d] = face.map(|id| points[id]);
            let edge = sub(b, a);
            let plane = cross(edge, dir);
            let v = sub(c, a);
            if (dot(v, plane) > 0.) == (dot(sub(d, a), plane) > 0.) {
                silhouette.push(if dot(cross(edge, v), dir) > 0. { [face[0], face[1]] } else { [face[1], face[0]] });
            }
        }
        let n = points.len();
        points.reserve(n);
        for i in 0..n {
            let p = points[i];
            points.push([p[0] + x * (p[2] - floor), p[1] + y * (p[2] - floor), floor]);
        }
        Self { light: light.map(f32::to_bits), edges: edges.to_vec(), points, silhouette }
    }

    fn draw(&self) {
        let n = self.points.len() / 2;
        gl::layer(n * 2, |layer| {
            for &[a, b] in &self.silhouette {
                for i in [a, b, b + n, a + n] {
                    layer.vertex(i, || self.points[i], None);
                }
                layer.triangle([a, b, b + n]);
                layer.triangle([a, b + n, a + n]);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pose_restores_only_outputs_and_rejects_changed_bindings() {
        let original: Vec<u8> = (0..128).collect();
        let pose = Pose { frame: vec![], bones: vec![], vertices: original.clone(), shadow: None };
        let mut current = original.clone();
        current[0] = 83;
        current[89] = 54;
        assert!(pose.restore(&mut current));
        assert_eq!(current, original);
        for i in [12, 14, 27, 61, 64 + 13, 64 + 44] {
            let mut changed = original.clone();
            changed[0] = 44;
            changed[i] ^= 1;
            let before = changed.clone();
            assert!(!pose.restore(&mut changed));
            assert_eq!(before, changed);
        }
    }

    #[test]
    fn volume_keeps_boundary_edges_and_direction() {
        let points = vec![[0., 0., 3.], [1., 0., 3.], [0., 1., 3.], [0., -1., 3.]];
        let shadow =
            Shadow::new([0.25, 0., 1., -1.], &[], points, [[0, 1, 2, 2], [0, 1, 2, 3], [0, 1, 3, 3]].into_iter());
        assert_eq!(shadow.silhouette, [[0, 1], [1, 0]]);
        assert_eq!(shadow.points[4], [1., 0., -1.]);
    }
}
