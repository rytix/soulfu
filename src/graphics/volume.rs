// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::graphics::gl;
use crate::prelude::*;
use std::collections::HashMap;
use std::ops::Range;

pub const CORNER_FORE_SCALE: f32 = -ZNEAR;
pub const CORNER_UP_SCALE: f32 = 1.26 * ZNEAR;

/// A side of a shadow: an edge of what's in the light, and the same edge on the ground below everything.
type Side = [[f32; 3]; 4];

/// The sides of the shadows.  Each view of a split screen draws them twice, because first their backs
/// and then their fronts are counted, but most of them only have to be found once.
#[derive(Default)]
pub struct VolumeState {
    sides: Vec<Side>,
    /// Where the sides of each character are, if they're already known
    characters: HashMap<u16, Range<usize>>,
    room: Option<Range<usize>>,
    /// TRUE if somebody else has already looked at this moment
    pub is_same_moment: bool,
}

impl VolumeState {
    fn forget(&mut self) {
        self.sides.clear();
        self.characters.clear();
        self.room = None;
    }
}

/// Finds the side below an edge.  The last number of the light is how low the ground is.
fn shadow_side(from: [f32; 3], to: [f32; 3], [x, y, _, ground]: [f32; 4]) -> Side {
    let below = |place: [f32; 3]| {
        let distance = place[Z] - ground;
        [place[X] + x * distance, place[Y] + y * distance, ground]
    };
    [from, to, below(to), below(from)]
}

impl Game {
    /// Sets up some stuff that's needed for attaching weapons...
    pub fn volume_rdy_find_temp_stuff(&mut self, file: Ptr, frame: u16) {
        let model = self.rdy_frame(file, frame, self.render.global_rdy_detail_level);
        self.render_find_named_bones(&model);
        self.character.temp_character_frame_event = self.mem[model.frame_data + 1];
    }

    /// This function finds the sides of the volumetric shadow of an RDY file (character)...
    fn volume_rdy_character_shadow(&mut self, mut data: Ptr, mut frame: u16, bone_frame_data: Ptr) {
        let stack = self.mem.enter();
        let a_xyz = self.mem.alloca(12); // [f32; 3]
        let b_xyz = self.mem.alloca(12); // [f32; 3]
        let edge_xyz = self.mem.alloca(12); // [f32; 3]
        let vector_xyz = self.mem.alloca(12); // [f32; 3]
        let plane_xyz = self.mem.alloca(12); // [f32; 3]
        let data_start = data;

        data += 2;
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            frame = 0;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        let cartoon_line_size: f32 = 0.0875;
        let detail_level = self.render.global_rdy_detail_level;

        // Go to the current base model
        let frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        let base_model_data = self.rdy_read_ptr(data, data_start);
        data += 16;
        let bone_data = self.rdy_read_ptr(data, data_start);
        let mut vertex_data = base_model_data;
        vertex_data += 6;
        let num_bone = self.mem.u16(vertex_data);
        vertex_data += 2;

        // Generate vertex coordinates based on bone locations...
        if bone_frame_data != NULL {
            self.split_pose_bone_frame(base_model_data, bone_data, bone_frame_data);
        }

        // Edge line data start...
        let mut edge_line_data = bone_data + num_bone as u32 * 9;
        let num_edge_line = self.mem.u16(edge_line_data);
        edge_line_data += 2;
        let mut c_xyz: [f32; 3] = [0.0; 3];
        let mut d_xyz: [f32; 3] = [0.0; 3];

        // Clear out visibility count for each vertex...
        // Get onscreen coordinates of each vertex...  Stored in fourthbuffer...
        if num_edge_line > 0 {
            // Determine visibility of each edge line...
            let mut temp_data = edge_line_data;
            for _i in 0..num_edge_line {
                // 4 vertices of cartoon line define two adjacent triangles with a shared edge...
                let mut value = self.mem.u16(temp_data) as u32;
                temp_data += 1;
                temp_data += 1;
                let mut temp_xyz = vertex_data + (value << 6);
                self.mem.set_f32(a_xyz, self.mem.f32(temp_xyz));
                self.mem.set_f32(a_xyz + 4, self.mem.f32(temp_xyz + 4));
                self.mem.set_f32(a_xyz + 8, self.mem.f32(temp_xyz + 8));
                temp_xyz = vertex_data + (value << 6) + 15;
                self.mem.set_f32(a_xyz, self.mem.f32(a_xyz) + (self.mem.f32(temp_xyz) * cartoon_line_size));
                self.mem.set_f32(a_xyz + 4, self.mem.f32(a_xyz + 4) + (self.mem.f32(temp_xyz + 4) * cartoon_line_size));
                self.mem.set_f32(a_xyz + 8, self.mem.f32(a_xyz + 8) + (self.mem.f32(temp_xyz + 8) * cartoon_line_size));
                value = self.mem.u16(temp_data) as u32;
                temp_data += 1;
                temp_data += 1;
                temp_xyz = vertex_data + (value << 6);
                self.mem.set_f32(b_xyz, self.mem.f32(temp_xyz));
                self.mem.set_f32(b_xyz + 4, self.mem.f32(temp_xyz + 4));
                self.mem.set_f32(b_xyz + 8, self.mem.f32(temp_xyz + 8));
                temp_xyz = vertex_data + (value << 6) + 15;
                self.mem.set_f32(b_xyz, self.mem.f32(b_xyz) + (self.mem.f32(temp_xyz) * cartoon_line_size));
                self.mem.set_f32(b_xyz + 4, self.mem.f32(b_xyz + 4) + (self.mem.f32(temp_xyz + 4) * cartoon_line_size));
                self.mem.set_f32(b_xyz + 8, self.mem.f32(b_xyz + 8) + (self.mem.f32(temp_xyz + 8) * cartoon_line_size));
                value = self.mem.u16(temp_data) as u32;
                temp_data += 1;
                temp_data += 1;
                temp_xyz = vertex_data + (value << 6);
                c_xyz[X] = self.mem.f32(temp_xyz);
                c_xyz[Y] = self.mem.f32(temp_xyz + 4);
                c_xyz[Z] = self.mem.f32(temp_xyz + 8);
                temp_xyz = vertex_data + (value << 6) + 15;
                c_xyz[X] += self.mem.f32(temp_xyz) * cartoon_line_size;
                c_xyz[Y] += self.mem.f32(temp_xyz + 4) * cartoon_line_size;
                c_xyz[Z] += self.mem.f32(temp_xyz + 8) * cartoon_line_size;
                value = self.mem.u16(temp_data) as u32;
                temp_data += 1;
                temp_data += 1;
                temp_xyz = vertex_data + (value << 6);
                d_xyz[X] = self.mem.f32(temp_xyz);
                d_xyz[Y] = self.mem.f32(temp_xyz + 4);
                d_xyz[Z] = self.mem.f32(temp_xyz + 8);
                temp_xyz = vertex_data + (value << 6) + 15;
                d_xyz[X] += self.mem.f32(temp_xyz) * cartoon_line_size;
                d_xyz[Y] += self.mem.f32(temp_xyz + 4) * cartoon_line_size;
                d_xyz[Z] += self.mem.f32(temp_xyz + 8) * cartoon_line_size;

                // Shared edge and light direction give a plane that splits space in half...  Are check points on same side of plane?
                self.mem.set_f32(edge_xyz, self.mem.f32(b_xyz) - self.mem.f32(a_xyz));
                self.mem.set_f32(edge_xyz + 4, self.mem.f32(b_xyz + 4) - self.mem.f32(a_xyz + 4));
                self.mem.set_f32(edge_xyz + 8, self.mem.f32(b_xyz + 8) - self.mem.f32(a_xyz + 8));
                self.cross_product(edge_xyz, GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ, plane_xyz);
                self.mem.set_f32(vector_xyz, d_xyz[X] - self.mem.f32(a_xyz));
                self.mem.set_f32(vector_xyz + 4, d_xyz[Y] - self.mem.f32(a_xyz + 4));
                self.mem.set_f32(vector_xyz + 8, d_xyz[Z] - self.mem.f32(a_xyz + 8));
                let back_dot = self.mem.f32(vector_xyz) * self.mem.f32(plane_xyz)
                    + self.mem.f32(vector_xyz + 4) * self.mem.f32(plane_xyz + 4)
                    + self.mem.f32(vector_xyz + 8) * self.mem.f32(plane_xyz + 8);
                self.mem.set_f32(vector_xyz, c_xyz[X] - self.mem.f32(a_xyz));
                self.mem.set_f32(vector_xyz + 4, c_xyz[Y] - self.mem.f32(a_xyz + 4));
                self.mem.set_f32(vector_xyz + 8, c_xyz[Z] - self.mem.f32(a_xyz + 8));
                let mut front_dot = self.mem.f32(vector_xyz) * self.mem.f32(plane_xyz)
                    + self.mem.f32(vector_xyz + 4) * self.mem.f32(plane_xyz + 4)
                    + self.mem.f32(vector_xyz + 8) * self.mem.f32(plane_xyz + 8);

                // If both are on the same side, we've got an edge...
                if (front_dot > 0.0) == (back_dot > 0.0) {
                    // Now find surface normal of triangle ABC...  Stored in plane_xyz...
                    self.cross_product(edge_xyz, vector_xyz, plane_xyz);

                    // Now dot surface normal with light direction...
                    front_dot = self.mem.f32(plane_xyz) * self.mem.f32(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ)
                        + self.mem.f32(plane_xyz + 4) * self.mem.f32(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ + 4)
                        + self.mem.f32(plane_xyz + 8) * self.mem.f32(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ + 8);

                    let [a, b] = [a_xyz, b_xyz].map(|xyz| self.mem.floats(xyz));
                    let (from, to) = if front_dot > 0.0 { (a, b) } else { (b, a) };
                    self.volume.sides.push(shadow_side(
                        from,
                        to,
                        self.mem.floats(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ),
                    ));
                }
            }
        }
        self.mem.leave(stack);
    }

    /// Draws the shadows of a room that stays on the graphics card.  Its light and its ground are the same
    /// as long as somebody is there.
    fn volume_draw_resident_room(&mut self) {
        use crate::graphics::raster::ResidentVertex;
        let light = self.mem.floats(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ);
        if self.room.resident_volume.as_ref().is_none_or(|(old, _)| *old != light) {
            let corner = |xyz| ResidentVertex { xyz, normal: [0.0; 3], uv: [0.0; 2], color: [0.0; 4], owner: 0 };
            let sides = self.volume_room_sides(self.common.roombuffer);
            let vertices = sides.iter().flat_map(|side| [0, 1, 2, 0, 2, 3].map(|i| corner(side[i]))).collect();
            self.room.resident_volume = Some((light, std::sync::Arc::new(vertices)));
        }
        let vertices = self.room.resident_volume.as_ref().unwrap().1.clone();
        gl::resident_triangles(vertices, [0; 8], 0.0, false, true);
    }

    /// This function finds the sides of all of the terrain shadows.
    fn volume_room_sides(&self, data: Ptr) -> Vec<Side> {
        let sub = |a: [f32; 3], b: [f32; 3]| std::array::from_fn(|i| a[i] - b[i]);
        let cross = |a: [f32; 3], b: [f32; 3]| {
            [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
        };
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let light_and_ground: [f32; 4] = self.mem.floats(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ);
        let light = [light_and_ground[X], light_and_ground[Y], light_and_ground[Z]];
        let vertex = data + self.mem.u32(data + SRF_VERTEX_OFFSET) + 2;
        let edges = data + self.mem.u32(data + SRF_EDGE_LINE_OFFSET);
        let mut output = vec![];
        for i in 0..self.mem.u16(edges) as u32 {
            let at = edges + 2 + i * 8;
            let ids = [0, 2, 4, 6].map(|j| self.mem.u16(at + j));
            if ids[2] == ids[3] {
                continue;
            }
            // Room geometry cut away for this camera must not cast its
            // removed surfaces' shadow volumes into this view.
            if self.room.wizard_camera.as_ref().is_some_and(|cache|
                cache.hidden_component_triangle([ids[0], ids[1], ids[2]])
                    || cache.hidden_component_triangle([ids[0], ids[1], ids[3]]))
            {
                continue;
            }
            let [a, b, c, d] = ids.map(|id| self.mem.floats(vertex + id as u32 * 26));
            let edge = sub(b, a);
            let plane = cross(edge, light);
            let back = dot(sub(d, a), plane);
            let front = dot(sub(c, a), plane);
            if (front > 0.0) != (back > 0.0) {
                continue;
            }
            let (from, to) = if dot(cross(edge, sub(c, a)), light) > 0.0 { (a, b) } else { (b, a) };
            output.push(shadow_side(from, to, light_and_ground));
        }
        output
    }

    /// Finds the sides of the shadow of a character with all its parts.
    fn volume_character_sides(&mut self, ch: Character) {
        let bone_frame = self.character.temp_character_bone_frame[ch.number() as usize];
        let mut model_data = ch.base_model().ptr();
        let frame = self.mem.get(ch.frame());
        self.volume_rdy_find_temp_stuff(self.model_slot_get_ptr(model_data), frame);

        // Main model, then the parts without animation (arms, head, etc.), the eyes and the mouth
        let mut frames = [0; 10];
        (frames[0], frames[8], frames[9]) = (frame, self.mem.get(ch.eye_frame()), self.mem.get(ch.mouth_frame()));
        for (part, frame) in frames.into_iter().enumerate() {
            let file = self.model_slot_get_ptr(model_data);
            if part == 0 || file != NULL {
                self.volume_rdy_character_shadow(file, frame, bone_frame);
            }
            model_data += 24;
        }

        // Left and right and left2 and right2 weapons...  Only drawn if setup in character's model
        // data, and if character's model has the required bone...
        model_data += 24;
        for slot in 0..4u16 {
            let file = self.model_slot_get_ptr(model_data);
            let bone = self.character.temp_character_bone_number[slot as usize + 1];
            if file != NULL && bone < 255 && !self.hubbin_hand_hidden(ch,u32::from(slot)) {
                // Hand held weapons have 3 frames...  (should be 3 independent base models...)
                //    Frame 0 is when holstered.
                //    Frame 1 is when taken out (reversal for shields) or attacking (swipe for weapons)
                //    Frame 2 is when attacking (swipe thing) (shields don't need this...)
                let event = self.character.temp_character_frame_event;
                let attacks = if slot & 1 == 0 { FRAME_EVENT_LEFT } else { FRAME_EVENT_RIGHT };
                let frame = if event & attacks != 0 { 2 } else { (event >> 7) as u16 };
                self.script_matrix_good_bone(bone, bone_frame, ch);
                let frame = self.grimoire_render_pose(ch, slot, frame);
                // Generate new bone frame in fourthbuffer
                self.render_generate_model_world_data(file, frame, SCRIPT_MATRIX, self.common.fourthbuffer);
                self.volume_rdy_character_shadow(file, frame, self.common.fourthbuffer);
            }
            model_data += 24;
        }
    }

    fn has_volume_shadow(&self, ch: Character) -> bool {
        self.object.main_character_on[ch.number() as usize] != 0
            && self.mem[ch.alpha()] > 128
            && self.mem[ch.more_flags()] & MORE_FLAG_NOSHADOW == 0
            && !self.desert_item_contact_shadow(ch)
    }

    /// Finds the shadows that this view shows, first those of the characters and then those of the room.
    fn volume_find_sides(&mut self) -> Vec<Range<usize>> {
        if !self.volume.is_same_moment {
            self.volume.forget();
        }
        let mut shown = vec![];
        for number in 0..MAX_CHARACTER {
            let ch = Character::nth(number as u32);
            if !self.has_volume_shadow(ch) {
                continue;
            }
            if let Some(known) = self.volume.characters.get(&number) {
                shown.push(known.clone());
                continue;
            }
            let first = self.volume.sides.len();
            self.render.turned_to_camera = false;
            self.volume_character_sides(ch);
            let sides = first..self.volume.sides.len();
            // Something that always turns to the camera has another shadow in each view
            if !self.render.turned_to_camera {
                self.volume.characters.insert(number, sides.clone());
            }
            shown.push(sides);
        }
        if !self.room.desert_passages || self.room.desert_contact_shadows {
            // Ordinary room volume is shared across views. Camera cutaway
            // rooms have independent masks, so only the terrain volume is
            // regenerated per camera; character volumes stay shared.
            if self.room.wizard_camera.is_some() {
                let first = self.volume.sides.len();
                let sides = self.volume_room_sides(self.common.roombuffer);
                self.volume.sides.extend(sides);
                shown.push(first..self.volume.sides.len());
            } else {
                if self.volume.room.is_none() {
                    let first = self.volume.sides.len();
                    let sides = self.volume_room_sides(self.common.roombuffer);
                    self.volume.sides.extend(sides);
                    self.volume.room = Some(first..self.volume.sides.len());
                }
                shown.extend(self.volume.room.clone());
            }
        }
        shown
    }

    /// This function draws all of the character's shadows (volumetric)...
    pub fn volume_shadow_draw_all(&mut self) {
        if self.display.fast_and_ugly_active != 0 {
            // No shadows in fast and ugly mode...
            return;
        }
        let stack = self.mem.enter();
        let screen_corner_xyz = self.mem.alloca(48); // [[f32; 3]; 4]

        // Setup some basic display stuff...
        display_paperdoll_off();
        display_shade_off();
        display_texture_off();
        display_zbuffer_on();
        display_zbuffer_write_off();
        display_draw_off();
        display_blend_off();
        display_stencilbuffer_on();

        let is_resident = self.uses_resident_forest();
        let shown = if is_resident { vec![] } else { self.volume_find_sides() };
        // First the back faces should be invisible and increment the stencil buffer values, and then
        // the front faces should be invisible and decrement them
        for (count, cull) in [
            (display_stencilbuffer_back as fn(), display_cull_frontface as fn()),
            (display_stencilbuffer_front, display_cull_on),
        ] {
            count();
            cull();
            if is_resident {
                self.volume_draw_resident_room();
            } else {
                gl::quads(shown.iter().flat_map(|sides| &self.volume.sides[sides.clone()]));
            }
        }
        let mut old_camera_xyz: [f32; 3] = [0.0; 3];

        // Find screen corners...  Scooch the camera back a bit, so I can find the corners by goin' forward...
        old_camera_xyz[X] = self.mem.f32(CAMERA_XYZ);
        self.mem.set_f32(
            CAMERA_XYZ,
            self.mem.f32(CAMERA_XYZ) - (self.mem.f32(ROTATE_CAMERA_MATRIX + 4) * CORNER_FORE_SCALE),
        );
        old_camera_xyz[Y] = self.mem.f32(CAMERA_XYZ + 4);
        self.mem.set_f32(
            CAMERA_XYZ + 4,
            self.mem.f32(CAMERA_XYZ + 4) - (self.mem.f32(ROTATE_CAMERA_MATRIX + 20) * CORNER_FORE_SCALE),
        );
        old_camera_xyz[Z] = self.mem.f32(CAMERA_XYZ + 8);
        self.mem.set_f32(
            CAMERA_XYZ + 8,
            self.mem.f32(CAMERA_XYZ + 8) - (self.mem.f32(ROTATE_CAMERA_MATRIX + 36) * CORNER_FORE_SCALE),
        );

        // Narrow parts of a split screen show more, see `split.rs`
        let wide = self.display.screen_frustum_y / 0.3;
        let corner_side = self.display.virtual_x / self.display.virtual_y * 1.26 * ZNEAR * wide;
        let corner_up = CORNER_UP_SCALE * wide;

        // Top corners...
        let mut corner: u16 = 0;
        for i in 0..2u16 {
            self.mem.set_f32(
                screen_corner_xyz + corner as u32 * 12,
                self.mem.f32(CAMERA_XYZ)
                    + self.mem.f32(ROTATE_CAMERA_MATRIX) * corner_side * (((i as i32) << 1) - 1) as f32
                    + self.mem.f32(ROTATE_CAMERA_MATRIX + 4) * CORNER_FORE_SCALE
                    + self.mem.f32(ROTATE_CAMERA_MATRIX + 8) * corner_up,
            );
            self.mem.set_f32(
                screen_corner_xyz + corner as u32 * 12 + 4,
                self.mem.f32(CAMERA_XYZ + 4)
                    + self.mem.f32(ROTATE_CAMERA_MATRIX + 16) * corner_side * (((i as i32) << 1) - 1) as f32
                    + self.mem.f32(ROTATE_CAMERA_MATRIX + 20) * CORNER_FORE_SCALE
                    + self.mem.f32(ROTATE_CAMERA_MATRIX + 24) * corner_up,
            );
            self.mem.set_f32(
                screen_corner_xyz + corner as u32 * 12 + 8,
                self.mem.f32(CAMERA_XYZ + 8)
                    + self.mem.f32(ROTATE_CAMERA_MATRIX + 32) * corner_side * (((i as i32) << 1) - 1) as f32
                    + self.mem.f32(ROTATE_CAMERA_MATRIX + 36) * CORNER_FORE_SCALE
                    + self.mem.f32(ROTATE_CAMERA_MATRIX + 40) * corner_up,
            );
            corner += 1;
        }
        // Bottom corners...
        corner = 3;
        for i in 0..2u16 {
            self.mem.set_f32(
                screen_corner_xyz + corner as u32 * 12,
                self.mem.f32(CAMERA_XYZ)
                    + self.mem.f32(ROTATE_CAMERA_MATRIX) * corner_side * (((i as i32) << 1) - 1) as f32
                    + self.mem.f32(ROTATE_CAMERA_MATRIX + 4) * CORNER_FORE_SCALE
                    + self.mem.f32(ROTATE_CAMERA_MATRIX + 8) * -corner_up,
            );
            self.mem.set_f32(
                screen_corner_xyz + corner as u32 * 12 + 4,
                self.mem.f32(CAMERA_XYZ + 4)
                    + self.mem.f32(ROTATE_CAMERA_MATRIX + 16) * corner_side * (((i as i32) << 1) - 1) as f32
                    + self.mem.f32(ROTATE_CAMERA_MATRIX + 20) * CORNER_FORE_SCALE
                    + self.mem.f32(ROTATE_CAMERA_MATRIX + 24) * -corner_up,
            );
            self.mem.set_f32(
                screen_corner_xyz + corner as u32 * 12 + 8,
                self.mem.f32(CAMERA_XYZ + 8)
                    + self.mem.f32(ROTATE_CAMERA_MATRIX + 32) * corner_side * (((i as i32) << 1) - 1) as f32
                    + self.mem.f32(ROTATE_CAMERA_MATRIX + 36) * CORNER_FORE_SCALE
                    + self.mem.f32(ROTATE_CAMERA_MATRIX + 40) * -corner_up,
            );
            corner -= 1;
        }

        // Switch our settings again...
        display_draw_on();
        display_zbuffer_off();
        display_blend_trans();

        // Now draw the shadow as one big rectangle across screen...  Only affect areas where stencil buffer is 0 (normally, sometimes more if camera is inside a shadow)...
        display_stencilbuffer_shadow(8);
        self.mem[COLOR_TEMP] = 0;
        self.mem[COLOR_TEMP + 1] = 0;
        self.mem[COLOR_TEMP + 2] = 0;
        self.mem[COLOR_TEMP + 3] = 128; // 82;
        self.display_color_alpha(COLOR_TEMP);
        display_start_fan();
        self.display_vertex(screen_corner_xyz);
        self.display_vertex(screen_corner_xyz + 12);
        self.display_vertex(screen_corner_xyz + 24);
        self.display_vertex(screen_corner_xyz + 36);
        display_end();

        // Restore the camera to where it was...
        self.mem.set_f32(CAMERA_XYZ, old_camera_xyz[X]);
        self.mem.set_f32(CAMERA_XYZ + 4, old_camera_xyz[Y]);
        self.mem.set_f32(CAMERA_XYZ + 8, old_camera_xyz[Z]);

        // Undo display settings...
        display_texture_on();
        display_zbuffer_on();
        display_stencilbuffer_off();

        self.display_color(RED);
        display_start_line_loop();
        self.display_vertex(screen_corner_xyz);
        self.display_vertex(screen_corner_xyz + 12);
        self.display_vertex(screen_corner_xyz + 24);
        self.display_vertex(screen_corner_xyz + 36);
        display_end();
        self.mem.leave(stack);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::test_room::TestRoom;

    /// The sides of all shadows, for somebody who looks in a direction.
    fn sides(room: &mut TestRoom, forward: [f32; 3], is_same_moment: bool) -> Vec<Side> {
        room.mem.set_floats(CAMERA_FORE_XYZ, &forward);
        room.volume.is_same_moment = is_same_moment;
        let shown = room.volume_find_sides();
        shown.into_iter().flat_map(|sides| room.volume.sides[sides].to_vec()).collect()
    }

    const NORTH: [f32; 3] = [0.0, 0.8, -0.6];
    const EAST: [f32; 3] = [0.8, 0.0, -0.6];

    #[test]
    fn shadows_go_down_along_the_light() {
        let side = shadow_side([1.0, 2.0, 3.0], [4.0, 5.0, 1.0], [0.5, -1.0, -1.0, -1.0]);
        assert_eq!(side, [[1.0, 2.0, 3.0], [4.0, 5.0, 1.0], [5.0, 3.0, -1.0], [3.0, -2.0, -1.0]]);
    }

    #[test]
    fn everybody_sees_the_right_shadows() {
        let mut room = TestRoom::new();
        let names = ["CPORC", "CWUFF", "CPLAYER"];
        let characters: Vec<Character> =
            (0..3).map(|i| room.spawn(names[i], [i as f32 * 8.0, 0.0], TEAM_MONSTER, 0)).collect();
        room.run(2);
        room.character_bone_frame_all();

        // Another camera gets the same as if it was the only one
        let north = sides(&mut room, NORTH, false);
        let known = room.volume.characters.len();
        let east = sides(&mut room, EAST, true);
        assert!(!north.is_empty() && known > 0, "{} sides, {known} known", north.len());
        assert!(east == sides(&mut room, EAST, false));

        // Who can't be seen well by somebody has no shadow there, but the others still have theirs
        room.mem[characters[0].alpha()] = 100;
        let fewer = sides(&mut room, EAST, true);
        assert!(!fewer.is_empty() && fewer.len() < east.len());
        room.mem[characters[0].alpha()] = 255;
        assert!(sides(&mut room, EAST, true) == east);

        // They go on moving
        let x = room.mem.get(characters[0].x());
        room.mem.set(characters[0].x(), x + 3.0);
        room.character_bone_frame_all();
        assert!(sides(&mut room, EAST, false) != east);
    }

    #[test]
    fn what_turns_to_the_camera_has_a_shadow_for_each_one() {
        let mut room = TestRoom::new();
        let ch = room.spawn("CPORC", [0.0, 0.0], TEAM_MONSTER, 0);
        room.run(2);
        room.character_bone_frame_all();
        // Everything that it wears turns to the camera from now on
        for part in 1..8 {
            let file = room.model_slot_get_ptr(ch.base_model().ptr() + part * 24);
            if file != NULL {
                let model = room.rdy_frame(file, 0, 0);
                for corner in 0..model.num_vertex as u32 {
                    room.mem[model.vertex_data + corner * 64 + 14] |= 128;
                }
            }
        }
        let north = sides(&mut room, NORTH, false);
        assert!(room.volume.characters.is_empty(), "it can't be known for the others");
        let east = sides(&mut room, EAST, true);
        assert!(north != east);
        assert!(east == sides(&mut room, EAST, false));
    }
}
