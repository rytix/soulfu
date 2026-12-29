// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::prelude::*;

pub const CORNER_FORE_SCALE: f32 = -ZNEAR;
pub const CORNER_UP_SCALE: f32 = 1.26 * ZNEAR;

impl Game {
    /// This function draws a volumetric shadow quad for a triangle's edge...
    /// Should be called twice, once for front face and once for back face...
    pub fn volume_shadow_edge(&mut self, start_xyz: Ptr, end_xyz: Ptr) {
        let stack = self.mem.enter();
        let start_projected_xyz = self.mem.alloca(12); // [f32; 3]
        let end_projected_xyz = self.mem.alloca(12); // [f32; 3]

        // Calculate the projected xyz locations...
        let mut distance = self.mem.f32(start_xyz + 8) - self.mem.f32(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ + 12);
        self.mem.set_f32(
            start_projected_xyz,
            self.mem.f32(start_xyz) + self.mem.f32(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ) * distance,
        );
        self.mem.set_f32(
            start_projected_xyz + 4,
            self.mem.f32(start_xyz + 4) + self.mem.f32(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ + 4) * distance,
        );
        self.mem.set_f32(start_projected_xyz + 8, self.mem.f32(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ + 12));

        distance = self.mem.f32(end_xyz + 8) - self.mem.f32(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ + 12);
        self.mem.set_f32(
            end_projected_xyz,
            self.mem.f32(end_xyz) + self.mem.f32(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ) * distance,
        );
        self.mem.set_f32(
            end_projected_xyz + 4,
            self.mem.f32(end_xyz + 4) + self.mem.f32(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ + 4) * distance,
        );
        self.mem.set_f32(end_projected_xyz + 8, self.mem.f32(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ + 12));

        // Now draw the quad...  Assume that display stuff has already been set...
        display_start_fan();
        self.display_vertex(start_xyz);
        self.display_vertex(end_xyz);
        self.display_vertex(end_projected_xyz);
        self.display_vertex(start_projected_xyz);
        display_end();
        self.mem.leave(stack);
    }

    /// Sets up some stuff that's needed for attaching weapons...
    pub fn volume_rdy_find_temp_stuff(&mut self, file: Ptr, frame: u16) {
        let model = self.rdy_frame(file, frame, self.render.global_rdy_detail_level);
        self.render_find_named_bones(&model);
        self.character.temp_character_frame_event = self.mem[model.frame_data + 1];
    }

    /// This function draws a volumetric shadow for an RDY file (character)...
    pub fn volume_rdy_character_shadow(&mut self, mut data: Ptr, mut frame: u16, bone_frame_data: Ptr) {
        if self.render.batches.enabled && bone_frame_data != NULL {
            let model = self.rdy_frame(data, frame, self.render.global_rdy_detail_level);
            self.pose_model(&model, bone_frame_data);
            self.indexed_shadow(&model, bone_frame_data);
            return;
        }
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
            self.render_bone_frame(base_model_data, bone_data, bone_frame_data);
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

                    if front_dot > 0.0 {
                        self.volume_shadow_edge(a_xyz, b_xyz);
                    } else {
                        self.volume_shadow_edge(b_xyz, a_xyz);
                    }
                }
            }
        }
        self.mem.leave(stack);
    }

    /// This function draws all of the terrain shadows.  Should be called
    /// twice...
    pub fn volume_draw_room_shadows(&mut self, data: Ptr) {
        if self.uses_resident_forest() {
            use crate::graphics::raster::ResidentVertex;
            let light = self.mem.floats(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ);
            if self.room.resident_volume.as_ref().is_none_or(|(old, _)| *old != light) {
                let quads = self.forest_volume_cache(data);
                let vertices = quads
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .flat_map(|q| {
                        [0, 1, 2, 0, 2, 3].map(|i| ResidentVertex {
                            xyz: q[i],
                            normal: [0.; 3],
                            uv: [0.; 2],
                            color: [0.; 4],
                            owner: 0,
                        })
                    })
                    .collect();
                self.room.resident_volume = Some((light, std::sync::Arc::new(vertices)));
            }
            crate::graphics::gl::resident_triangles(
                self.room.resident_volume.as_ref().unwrap().1.clone(),
                [0; 8],
                0.,
                false,
                true,
            );
            return;
        }
        let stack = self.mem.enter();
        let a_xyz = self.mem.alloca(12); // [f32; 3]
        let b_xyz = self.mem.alloca(12); // [f32; 3]
        let edge_xyz = self.mem.alloca(12); // [f32; 3]
        let vector_xyz = self.mem.alloca(12); // [f32; 3]
        let plane_xyz = self.mem.alloca(12); // [f32; 3]

        // Edge line data start...
        let mut vertex_data = data + self.mem.u32(data + SRF_VERTEX_OFFSET);
        let mut edge_line_data = data + self.mem.u32(data + SRF_EDGE_LINE_OFFSET);
        let num_edge_line = self.mem.u16(edge_line_data);
        edge_line_data += 2;
        vertex_data += 2;
        let mut c_xyz: [f32; 3] = [0.0; 3];
        let mut d_xyz: [f32; 3] = [0.0; 3];

        // Determine visibility of each edge line...
        for _i in 0..num_edge_line {
            // 4 vertices of cartoon line define two adjacent triangles with a shared edge...
            let mut value = self.mem.u16(edge_line_data);
            edge_line_data += 2;
            let mut temp_xyz = vertex_data + value as u32 * 26;
            self.mem.set_f32(a_xyz, self.mem.f32(temp_xyz));
            self.mem.set_f32(a_xyz + 4, self.mem.f32(temp_xyz + 4));
            self.mem.set_f32(a_xyz + 8, self.mem.f32(temp_xyz + 8));
            value = self.mem.u16(edge_line_data);
            edge_line_data += 2;
            temp_xyz = vertex_data + value as u32 * 26;
            self.mem.set_f32(b_xyz, self.mem.f32(temp_xyz));
            self.mem.set_f32(b_xyz + 4, self.mem.f32(temp_xyz + 4));
            self.mem.set_f32(b_xyz + 8, self.mem.f32(temp_xyz + 8));
            value = self.mem.u16(edge_line_data);
            edge_line_data += 2;
            temp_xyz = vertex_data + value as u32 * 26;
            c_xyz[X] = self.mem.f32(temp_xyz);
            c_xyz[Y] = self.mem.f32(temp_xyz + 4);
            c_xyz[Z] = self.mem.f32(temp_xyz + 8);
            let c = value;
            value = self.mem.u16(edge_line_data);
            edge_line_data += 2;
            temp_xyz = vertex_data + value as u32 * 26;
            d_xyz[X] = self.mem.f32(temp_xyz);
            d_xyz[Y] = self.mem.f32(temp_xyz + 4);
            d_xyz[Z] = self.mem.f32(temp_xyz + 8);
            let d = value;

            if c != d {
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

                    if front_dot > 0.0 {
                        self.volume_shadow_edge(a_xyz, b_xyz);
                    } else {
                        self.volume_shadow_edge(b_xyz, a_xyz);
                    }
                }
            }
        }
        self.mem.leave(stack);
    }

    /// The room's light direction and projected floor are fixed while it is loaded.
    /// This produces the same quads in the same order as the original shadow path.
    fn forest_volume_cache(&self, data: Ptr) -> Vec<[f32; 3]> {
        let sub = |a: [f32; 3], b: [f32; 3]| std::array::from_fn(|i| a[i] - b[i]);
        let cross = |a: [f32; 3], b: [f32; 3]| {
            [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
        };
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let [lx, ly, lz, z] = self.mem.floats(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ);
        let light = [lx, ly, lz];
        let project = |a: [f32; 3]| [a[0] + lx * (a[2] - z), a[1] + ly * (a[2] - z), z];
        let vertex = data + self.mem.u32(data + SRF_VERTEX_OFFSET) + 2;
        let edges = data + self.mem.u32(data + SRF_EDGE_LINE_OFFSET);
        let mut output = vec![];
        for i in 0..self.mem.u16(edges) as u32 {
            let at = edges + 2 + i * 8;
            let ids = [0, 2, 4, 6].map(|j| self.mem.u16(at + j));
            if ids[2] == ids[3] {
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
            let (a, b) = if dot(cross(edge, sub(c, a)), light) > 0.0 { (a, b) } else { (b, a) };
            output.extend([a, b, project(b), project(a)]);
        }
        output
    }

    /// This function draws all of the character's shadows (volumetric)...
    pub fn volume_shadow_draw_all(&mut self) {
        let skip_dynamic = self.uses_resident_forest();
        let stack = self.mem.enter();
        let screen_corner_xyz = self.mem.alloca(48); // [[f32; 3]; 4]

        if self.display.fast_and_ugly_active != 0 {
            // No shadows in fast and ugly mode...
            self.mem.leave(stack);
            return;
        }

        // Setup some basic display stuff...
        display_paperdoll_off();
        display_shade_off();
        display_texture_off();
        display_zbuffer_on();
        display_zbuffer_write_off();
        display_draw_off();
        display_blend_off();
        display_stencilbuffer_on();

        // Back faces should be invisible and increment stencil buffer values...
        display_stencilbuffer_back();
        display_cull_frontface();
        // For each character...
        for i in 0..MAX_CHARACTER {
            // Is character on?
            if self.object.main_character_on[i as usize] != 0 && !skip_dynamic {
                // Check character's alpha
                let ch = Character::nth(i as u32);
                if self.mem[ch.alpha()] > 128
                    && self.mem[ch.more_flags()] & MORE_FLAG_NOSHADOW == 0
                    && !self.desert_item_contact_shadow(ch)
                {
                    // Draw this character's shadow
                    let mut frame = self.mem.get(ch.frame());
                    let mut model_data = ch.base_model().ptr();
                    self.volume_rdy_find_temp_stuff(self.model_slot_get_ptr(model_data), frame);

                    // Main model
                    self.volume_rdy_character_shadow(
                        self.model_slot_get_ptr(model_data),
                        frame,
                        self.character.temp_character_bone_frame[i as usize],
                    );

                    // Non-animated overlapped parts...  Arms, Head, etc...
                    model_data += 24;
                    frame = 0;
                    for _j in 0..7u16 {
                        if self.model_slot_get_ptr(model_data) != NULL {
                            self.volume_rdy_character_shadow(
                                self.model_slot_get_ptr(model_data),
                                frame,
                                self.character.temp_character_bone_frame[i as usize],
                            );
                        }
                        model_data += 24;
                    }

                    // Draw the animated eyes...
                    frame = self.mem.get(ch.eye_frame());
                    if self.model_slot_get_ptr(model_data) != NULL {
                        self.volume_rdy_character_shadow(
                            self.model_slot_get_ptr(model_data),
                            frame,
                            self.character.temp_character_bone_frame[i as usize],
                        );
                    }
                    model_data += 24;

                    // Draw the animated mouth...
                    frame = self.mem.get(ch.mouth_frame());
                    if self.model_slot_get_ptr(model_data) != NULL {
                        self.volume_rdy_character_shadow(
                            self.model_slot_get_ptr(model_data),
                            frame,
                            self.character.temp_character_bone_frame[i as usize],
                        );
                    }
                    model_data += 24;

                    // Draw the left and right and left2 and right2 weapons...  Only drawn if setup in character's model
                    // data, and if character's model has the required bone...
                    model_data += 24;
                    for j in 0..4u16 {
                        if self.model_slot_get_ptr(model_data) != NULL
                            && self.character.temp_character_bone_number[j as usize + 1] < 255
                        {
                            // Hand held weapons have 3 frames...  (should be 3 independent base models...)
                            //    Frame 0 is when holstered.
                            //    Frame 1 is when taken out (reversal for shields) or attacking (swipe for weapons)
                            //    Frame 2 is when attacking (swipe thing) (shields don't need this...)
                            match j & 1 {
                                0 => {
                                    frame = if self.character.temp_character_frame_event & FRAME_EVENT_LEFT != 0 {
                                        2
                                    } else {
                                        (self.character.temp_character_frame_event >> 7) as u16
                                    };
                                }
                                1 => {
                                    frame = if self.character.temp_character_frame_event & FRAME_EVENT_RIGHT != 0 {
                                        2
                                    } else {
                                        (self.character.temp_character_frame_event >> 7) as u16
                                    };
                                }
                                _ => {}
                            }
                            self.script_matrix_good_bone(
                                self.character.temp_character_bone_number[j as usize + 1],
                                self.character.temp_character_bone_frame[i as usize],
                                ch,
                            );
                            frame = self.grimoire_render_pose(ch, j, frame);
                            self.render_generate_model_world_data(
                                self.model_slot_get_ptr(model_data),
                                frame,
                                SCRIPT_MATRIX,
                                self.common.fourthbuffer,
                            ); // Generate new bone frame in fourthbuffer
                            self.volume_rdy_character_shadow(
                                self.model_slot_get_ptr(model_data),
                                frame,
                                self.common.fourthbuffer,
                            );
                        }
                        model_data += 24;
                    }
                }
            }
        }

        // Now draw the backfaces of the room shadows...
        if !self.room.desert_passages || self.room.desert_contact_shadows {
            self.volume_draw_room_shadows(self.common.roombuffer);
        }

        // Front faces should be invisible and decrement the stencil buffer values...
        display_stencilbuffer_front();
        display_cull_on();
        // For each character...
        for i in 0..MAX_CHARACTER {
            // Is character on?
            if self.object.main_character_on[i as usize] != 0 && !skip_dynamic {
                // Check character's alpha
                let ch = Character::nth(i as u32);
                if self.mem[ch.alpha()] > 128
                    && self.mem[ch.more_flags()] & MORE_FLAG_NOSHADOW == 0
                    && !self.desert_item_contact_shadow(ch)
                {
                    // Draw this character's shadow
                    let mut frame = self.mem.get(ch.frame());
                    let mut model_data = ch.base_model().ptr();
                    self.volume_rdy_find_temp_stuff(self.model_slot_get_ptr(model_data), frame);

                    // Main model
                    self.volume_rdy_character_shadow(
                        self.model_slot_get_ptr(model_data),
                        frame,
                        self.character.temp_character_bone_frame[i as usize],
                    );

                    // Non-animated overlapped parts...  Arms, Head, etc...
                    model_data += 24;
                    frame = 0;
                    for _j in 0..7u16 {
                        if self.model_slot_get_ptr(model_data) != NULL {
                            self.volume_rdy_character_shadow(
                                self.model_slot_get_ptr(model_data),
                                frame,
                                self.character.temp_character_bone_frame[i as usize],
                            );
                        }
                        model_data += 24;
                    }

                    // Draw the animated eyes...
                    frame = self.mem.get(ch.eye_frame());
                    if self.model_slot_get_ptr(model_data) != NULL {
                        self.volume_rdy_character_shadow(
                            self.model_slot_get_ptr(model_data),
                            frame,
                            self.character.temp_character_bone_frame[i as usize],
                        );
                    }
                    model_data += 24;

                    // Draw the animated mouth...
                    frame = self.mem.get(ch.mouth_frame());
                    if self.model_slot_get_ptr(model_data) != NULL {
                        self.volume_rdy_character_shadow(
                            self.model_slot_get_ptr(model_data),
                            frame,
                            self.character.temp_character_bone_frame[i as usize],
                        );
                    }
                    model_data += 24;

                    // Draw the left and right and left2 and right2 weapons...  Only drawn if setup in character's model
                    // data, and if character's model has the required bone...
                    model_data += 24;
                    for j in 0..4u16 {
                        if self.model_slot_get_ptr(model_data) != NULL
                            && self.character.temp_character_bone_number[j as usize + 1] < 255
                        {
                            // Hand held weapons have 3 frames...  (should be 3 independent base models...)
                            //    Frame 0 is when holstered.
                            //    Frame 1 is when taken out (reversal for shields) or attacking (swipe for weapons)
                            //    Frame 2 is when attacking (swipe thing) (shields don't need this...)
                            match j & 1 {
                                0 => {
                                    frame = if self.character.temp_character_frame_event & FRAME_EVENT_LEFT != 0 {
                                        2
                                    } else {
                                        (self.character.temp_character_frame_event >> 7) as u16
                                    };
                                }
                                1 => {
                                    frame = if self.character.temp_character_frame_event & FRAME_EVENT_RIGHT != 0 {
                                        2
                                    } else {
                                        (self.character.temp_character_frame_event >> 7) as u16
                                    };
                                }
                                _ => {}
                            }
                            self.script_matrix_good_bone(
                                self.character.temp_character_bone_number[j as usize + 1],
                                self.character.temp_character_bone_frame[i as usize],
                                ch,
                            );
                            frame = self.grimoire_render_pose(ch, j, frame);
                            self.render_generate_model_world_data(
                                self.model_slot_get_ptr(model_data),
                                frame,
                                SCRIPT_MATRIX,
                                self.common.fourthbuffer,
                            ); // Generate new bone frame in fourthbuffer
                            self.volume_rdy_character_shadow(
                                self.model_slot_get_ptr(model_data),
                                frame,
                                self.common.fourthbuffer,
                            );
                        }
                        model_data += 24;
                    }
                }
            }
        }

        // Now draw the frontfaces of the room shadows...
        if !self.room.desert_passages || self.room.desert_contact_shadows {
            self.volume_draw_room_shadows(self.common.roombuffer);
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
