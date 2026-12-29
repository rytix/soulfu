// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The Druid's transition poses are drawn separately from the native logical skeleton.
//! The authored route data is sampled once per game tick, never advanced by a camera.
use crate::prelude::*;

pub(super) const POSE_BYTES: u32 = 2600;
pub(super) const WIND_BYTES: u32 = 1500;
const STRIDE: usize = 372;
const TRACKS: &[u8; 212040] = include_bytes!("druid_transition_tracks.bin");
const IMAGES: [&str; 6] = ["=KDTCOAL", "=KDTGLOW", "=KDTLEAF", "=KDTPUFF", "=KDTSILK", "=KDTTWIG"];
const MODELS: [&str; 6] = ["PLAYER", "KDF1", "KDF2", "KDF3", "KDF4", "KDF5"];
const TINTS: [[u8; 3]; 6] =
    [[104, 228, 160], [114, 229, 165], [189, 244, 130], [235, 182, 103], [156, 160, 252], [255, 186, 70]];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Route {
    pub from: u8,
    pub to: u8,
    pub tick: u8,
}

impl Route {
    pub fn new(from: u8, to: u8, tick: u32) -> Option<Self> {
        (from < 6 && to < 6 && from != to && tick <= 18).then_some(Self { from, to, tick: tick as u8 })
    }

    fn offset(self) -> usize {
        let to = self.to as usize - usize::from(self.to > self.from);
        (self.from as usize * 5 + to) * 19 * STRIDE + self.tick as usize * STRIDE
    }

    pub fn shape(self) -> u8 {
        if self.tick < 10 {
            self.from
        } else {
            self.to
        }
    }

    pub fn bank(self) -> (String, u16) {
        let (animal, phase, frame) = match (self.tick < 10, self.from, self.to) {
            (true, 0, animal) => (animal, 'H', self.tick as u16 + 1),
            (true, animal, _) => (animal, 'O', self.tick as u16 + 1),
            (false, animal, 0) => (animal, 'R', self.tick as u16 - 9),
            (false, _, animal) => (animal, 'I', self.tick as u16 - 9),
        };
        (format!("KDT{animal}{phase}"), frame)
    }

    fn sample(self) -> Sample {
        let data = &TRACKS[self.offset()..self.offset() + STRIDE];
        Sample { data }
    }

    pub fn tinted(self, rgb: [u8; 3]) -> [u8; 3] {
        let wash = self.sample().f32(12);
        let tint = TINTS[self.to as usize];
        std::array::from_fn(|i| (rgb[i] as f32 * (1.0 - wash + wash * tint[i] as f32 / 255.0)).round() as u8)
    }
}

struct Sample {
    data: &'static [u8],
}

impl Sample {
    fn f32(&self, offset: usize) -> f32 {
        f32::from_le_bytes(self.data[offset..offset + 4].try_into().unwrap())
    }
    fn marks(&self) -> impl Iterator<Item = Mark> + '_ {
        (0..self.data[16] as usize).map(|i| {
            let a = 20 + i * 32;
            Mark {
                image: IMAGES[self.data[a] as usize],
                place: [self.f32(a + 4), self.f32(a + 8), self.f32(a + 12)],
                width: self.f32(a + 16),
                angle: self.f32(a + 20),
                opacity: self.f32(a + 24),
                flat: self.f32(a + 28),
            }
        })
    }
}

struct Mark {
    image: &'static str,
    place: [f32; 3],
    width: f32,
    angle: f32,
    opacity: f32,
    flat: f32,
}

impl Game {
    fn transition_file(&self, name: &str, kind: u8) -> Option<Ptr> {
        let index = self.sdf_find_filetype(name, kind);
        (index != NULL).then(|| self.sdf_index_get_data(index)).filter(|p| *p != NULL)
    }

    fn transition_world_pose(&mut self, ch: Character, file: Ptr, frame: u16, scale: f32, dest: Ptr) {
        let stack = self.mem.enter();
        let matrix = self.mem.alloca(48);
        let axes = [self.mem.get(ch.side()), self.mem.get(ch.front()), self.mem.get(ch.up())];
        for (i, axis) in axes.into_iter().enumerate() {
            self.mem.set_floats(matrix + i as u32 * 12, &axis.map(|v| v * scale));
        }
        let mut place = self.mem.get(ch.position());
        place[Z] += CHARACTER_Z_FLOAT;
        self.mem.set_floats(matrix + 36, &place);
        self.render_generate_model_world_data(file, frame, matrix, dest);
        self.mem.leave(stack);
    }

    /// Use the donor only for world-space positions in a scratch buffer. The
    /// actor still owns its real model, native animation frame and logical bones.
    pub(super) fn druid_transition_draw_pose(&mut self, ch: Character, dest: Ptr) -> Option<Route> {
        if self.mem[ch.class()] != super::shape::CLASS_DRUID {
            return None;
        }
        let route = self.shape_transition_visual(ch)?;
        let native = self.model_slot_get_ptr(ch.base_model().ptr());
        if native != self.transition_file(MODELS[route.shape() as usize], SDF_FILE_IS_RDY)? {
            return None;
        }
        let (name, frame) = route.bank();
        let donor = self.transition_file(&name, SDF_FILE_IS_RDY)?;
        if frame >= self.mem.u16(donor + 4) {
            return None;
        }
        let a = self.rdy_frame(native, self.mem.get(ch.frame()), 0);
        let b = self.rdy_frame(donor, frame, 0);
        if a.num_bone != b.num_bone
            || a.num_joint != b.num_joint
            || b.num_vertex != 0
            || b.num_bone as u32 * 24 + b.num_joint as u32 * 12 + 132 > POSE_BYTES
        {
            return None;
        }
        self.transition_world_pose(ch, donor, frame, route.sample().f32(0), dest);
        Some(route)
    }

    /// One set of authored marks for this tick. No particle or other actor is
    /// spawned; multiple local cameras merely draw the same sample.
    pub(super) fn druid_transition_draw_effect(&mut self, ch: Character, route: Route, scratch: Ptr, tex: Ptr) {
        let sample = route.sample();
        let wind_alpha = (sample.f32(4) * 255.0).round() as u8;
        if wind_alpha == 0 && sample.data[16] == 0 {
            return;
        }
        let old_line = self.display.line_mode;
        if wind_alpha != 0 {
            if let (Some(wind), Some(flow), Some(leaf)) = (
                self.transition_file("KDTWIND", SDF_FILE_IS_RDY),
                self.transition_file("KDTFLOW", SDF_FILE_IS_RGB),
                self.transition_file("=KDTLEAF", SDF_FILE_IS_RGB),
            ) {
                let frame = route.tick as u16 + 1;
                if frame < self.mem.u16(wind + 4) {
                    let model = self.rdy_frame(wind, frame, 0);
                    if model.num_bone as u32 * 24 + model.num_joint as u32 * 12 + 132 <= WIND_BYTES {
                        self.transition_world_pose(ch, wind, frame, sample.f32(8), scratch);
                        self.mem.set_u32(tex, flow);
                        self.mem.set_u32(tex + 4, leaf);
                        self.mem.set_u32(tex + 8, NULL);
                        self.mem.set_u32(tex + 12, NULL);
                        self.mem.set_u32(tex + 16, 0x00ff_ffff);
                        self.display.line_mode = 0;
                        self.character.onscreen_joint_active = false;
                        display_zbuffer_write_off();
                        self.render_rdy(wind, frame, WIN_3D_MODEL, tex, wind_alpha, scratch, false, 0);
                        self.display.line_mode = old_line;
                    }
                }
            }
        }
        let pos = self.mem.get(ch.position());
        let [side, front, up] = [self.mem.get(ch.side()), self.mem.get(ch.front()), self.mem.get(ch.up())];
        let matrix: [f32; 16] = self.mem.floats(ROTATE_CAMERA_MATRIX);
        let across = [matrix[0], matrix[4], matrix[8]];
        let above = [matrix[2], matrix[6], matrix[10]];
        let grounded = self.mem.get(ch.flags()) & (CHAR_ON_GROUND | CHAR_ON_PLATFORM) != 0;
        display_texture_on();
        display_blend_trans();
        display_zbuffer_on();
        display_zbuffer_write_off();
        display_cull_off();
        for mark in sample.marks() {
            if mark.image == "=KDTPUFF" && !grounded {
                continue;
            }
            let Some(rgb) = self.transition_file(mark.image, SDF_FILE_IS_RGB) else { continue };
            let texture = self.mem.u32(rgb + 2);
            let place: [f32; 3] = std::array::from_fn(|i| {
                pos[i] + side[i] * mark.place[X] + front[i] * mark.place[Y] + up[i] * mark.place[Z]
            });
            let (s, c) = mark.angle.to_radians().sin_cos();
            let right: [f32; 3] = std::array::from_fn(|i| (across[i] * c + above[i] * s) * mark.width * 0.5);
            let vertical: [f32; 3] =
                std::array::from_fn(|i| (-across[i] * s + above[i] * c) * mark.width * mark.flat * 0.5);
            display_pick_texture(texture);
            gl::color4ub(255, 255, 255, (mark.opacity * 255.0).round() as u8);
            gl::begin(gl::QUADS);
            for (u, v, sx, sy) in
                [(0.0, 0.0, -1.0, 1.0), (1.0, 0.0, 1.0, 1.0), (1.0, 1.0, 1.0, -1.0), (0.0, 1.0, -1.0, -1.0)]
            {
                let p: [f32; 3] = std::array::from_fn(|i| place[i] + right[i] * sx + vertical[i] * sy);
                gl::tex_coord2f(u, v);
                gl::vertex3f(p[X], p[Y], p[Z]);
            }
            gl::end();
        }
        display_zbuffer_write_on();
        display_cull_on();
        display_blend_off();
        self.display.line_mode = old_line;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_druid_routes_use_the_right_banks_and_exact_clock() {
        for from in 0..6 {
            for to in 0..6 {
                if from == to {
                    assert!(Route::new(from, to, 0).is_none());
                    continue;
                }
                for tick in 0..19 {
                    let route = Route::new(from, to, tick).unwrap();
                    let (bank, frame) = route.bank();
                    assert_eq!(route.shape(), if tick < 10 { from } else { to });
                    assert_eq!(frame, if tick < 10 { tick + 1 } else { tick - 9 } as u16);
                    assert!(bank.starts_with("KDT"));
                    let s = route.sample();
                    assert!((0.58..=1.0).contains(&s.f32(0)));
                    assert!(s.marks().count() <= 11);
                    if tick == 0 || tick == 18 {
                        assert_eq!(s.f32(0), 1.0);
                        assert_eq!(s.f32(4), 0.0);
                        assert_eq!(s.f32(12), 0.0);
                    }
                }
                assert!(Route::new(from, to, 19).is_none());
            }
        }
    }
}
