// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Vertices and triangles of a model, and how the texture lies on them.

use crate::prelude::*;

impl Game {
    /// This function flags the selected vertices as being hidden, or unhides all vertices,
    /// depending on the value of do_hide...  Joints and other data may not be selected, only
    /// vertices...
    pub fn hide_vertices(&mut self, mut data: Ptr, frame: u16, do_hide: u8) {
        let data_start = data;

        if do_hide != 0 {
            // Hide 'em...
            for i in 0..self.render.select_num {
                let at = self.mem.u32(SELECT_DATA + i as u32 * 4) + 63;
                self.mem[at] = 1;
            }
            {
                self.render.select_num = 0;
            }
        } else {
            // Unhide 'em
            data += 3;
            let num_base_model = self.mem[data];
            data += 3;
            data += 256;
            data += MAX_DDD_SHADOW_TEXTURE;

            // Go to the current base model
            let frame_data = self
                .mem
                .u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
            let base_model = self.mem[frame_data + 2];
            data += base_model as u32 * 20;
            let mut base_model_data = self.rdy_read_ptr(data, data_start);
            let num_vertex = self.mem.u16(base_model_data);
            base_model_data += 8;

            for _i in 0..num_vertex {
                self.mem[base_model_data + 63] = 0;
                base_model_data += 64;
            }
        }
    }

    /// This function moves vertices and joints and stuff around in an RDY model
    pub fn render_model_move(&mut self) {
        let mut rotate_matrix: [f32; 9] = [0.0; 9];

        // Move, Rotate, or Scale selected vertices...
        if self.render.selection_move == MOVE_MODE_ROTATE {
            // Build the rotation matrix...
            let mut x = self.mem.f32(SELECT_OFFSET_XYZ) - self.mem.f32(SELECT_CENTER_XYZ);
            let mut y = self.mem.f32(SELECT_OFFSET_XYZ + 4) - self.mem.f32(SELECT_CENTER_XYZ + 4);
            let mut z = self.mem.f32(SELECT_OFFSET_XYZ + 8) - self.mem.f32(SELECT_CENTER_XYZ + 8);
            if self.render.rotation_view == VIEW_TOP_XY {
                z = 0.0;
            } else if self.render.rotation_view == VIEW_FRONT_XZ {
                y = 0.0;
            } else if self.render.rotation_view == VIEW_SIDE_YZ {
                x = 0.0;
            }
            let distance = sqrt(x * x + y * y + z * z);
            if distance > 0.20 {
                // Start from identity
                rotate_matrix[0] = 1.0;
                rotate_matrix[3] = 0.0;
                rotate_matrix[6] = 0.0;
                rotate_matrix[1] = 0.0;
                rotate_matrix[4] = 1.0;
                rotate_matrix[7] = 0.0;
                rotate_matrix[2] = 0.0;
                rotate_matrix[5] = 0.0;
                rotate_matrix[8] = 1.0;
                x /= distance;
                y /= distance;
                z /= distance;
                if self.render.rotation_view == VIEW_TOP_XY {
                    // Rotation in XY plane (top)
                    rotate_matrix[0] = y;
                    rotate_matrix[3] = x;
                    rotate_matrix[1] = -x;
                    rotate_matrix[4] = y;
                    self.mem.set_str(
                        DEBUG_STRING,
                        &format!("Rotation = {:.6}", f64::atan2(-(x as f64), y as f64) * 57.29577502),
                    );
                } else if self.render.rotation_view == VIEW_FRONT_XZ {
                    // Rotation in XZ plane (front)
                    rotate_matrix[0] = -z;
                    rotate_matrix[6] = -x;
                    rotate_matrix[2] = x;
                    rotate_matrix[8] = -z;
                    self.mem.set_str(
                        DEBUG_STRING,
                        &format!("Rotation = {:.6}", -f64::atan2(x as f64, -(z as f64)) * 57.29577502),
                    );
                } else if self.render.rotation_view == VIEW_SIDE_YZ {
                    // Rotation in YZ plane (side)
                    rotate_matrix[4] = -z;
                    rotate_matrix[7] = -y;
                    rotate_matrix[5] = y;
                    rotate_matrix[8] = -z;
                    self.mem.set_str(
                        DEBUG_STRING,
                        &format!("Rotation = {:.6}", f64::atan2(y as f64, -(z as f64)) * 57.29577502),
                    );
                }
            } else {
                return;
            }
        }

        if self.input.key_down[SCANCODE_LSHIFT] || self.input.key_down[SCANCODE_RSHIFT] {
            if self.render.rotation_view == VIEW_TOP_XY {
                self.mem.set_f32(SELECT_OFFSET_XYZ + 4, self.mem.f32(SELECT_CENTER_XYZ + 4));
                self.mem.set_str(
                    NAME_STRING,
                    &format!("Offset X == {:.6}", self.mem.f32(SELECT_OFFSET_XYZ) - self.mem.f32(SELECT_CENTER_XYZ)),
                );
            } else if self.render.rotation_view == VIEW_FRONT_XZ {
                self.mem.set_f32(SELECT_OFFSET_XYZ, self.mem.f32(SELECT_CENTER_XYZ));
                self.mem.set_str(
                    NAME_STRING,
                    &format!(
                        "Offset Z == {:.6}",
                        self.mem.f32(SELECT_OFFSET_XYZ + 8) - self.mem.f32(SELECT_CENTER_XYZ + 8)
                    ),
                );
            } else if self.render.rotation_view == VIEW_SIDE_YZ {
                self.mem.set_f32(SELECT_OFFSET_XYZ + 8, self.mem.f32(SELECT_CENTER_XYZ + 8));
                self.mem.set_str(
                    NAME_STRING,
                    &format!(
                        "Offset Y == {:.6}",
                        self.mem.f32(SELECT_OFFSET_XYZ + 4) - self.mem.f32(SELECT_CENTER_XYZ + 4)
                    ),
                );
            }
        }

        for index in 0..self.render.select_num {
            let mut x = self.mem.f32(SELECT_XYZ + index as u32 * 12);
            let mut y = self.mem.f32(SELECT_XYZ + index as u32 * 12 + 4);
            let mut z = self.mem.f32(SELECT_XYZ + index as u32 * 12 + 8);

            if self.render.selection_move == MOVE_MODE_MOVE {
                // Translation
                x += self.mem.f32(SELECT_OFFSET_XYZ) - self.mem.f32(SELECT_CENTER_XYZ);
                y += self.mem.f32(SELECT_OFFSET_XYZ + 4) - self.mem.f32(SELECT_CENTER_XYZ + 4);
                z += self.mem.f32(SELECT_OFFSET_XYZ + 8) - self.mem.f32(SELECT_CENTER_XYZ + 8);
            } else if self.render.selection_move == MOVE_MODE_SCALE {
                // Scaling
                x = (x - self.mem.f32(SELECT_CENTER_XYZ))
                    * (1.0 + self.mem.f32(SELECT_OFFSET_XYZ) - self.mem.f32(SELECT_CENTER_XYZ))
                    + self.mem.f32(SELECT_CENTER_XYZ);
                y = (y - self.mem.f32(SELECT_CENTER_XYZ + 4))
                    * (1.0 + self.mem.f32(SELECT_OFFSET_XYZ + 4) - self.mem.f32(SELECT_CENTER_XYZ + 4))
                    + self.mem.f32(SELECT_CENTER_XYZ + 4);
                z = (z - self.mem.f32(SELECT_CENTER_XYZ + 8))
                    * (1.0 + self.mem.f32(SELECT_OFFSET_XYZ + 8) - self.mem.f32(SELECT_CENTER_XYZ + 8))
                    + self.mem.f32(SELECT_CENTER_XYZ + 8);
            } else if self.render.selection_move == MOVE_MODE_ROTATE {
                // Rotation
                x -= self.mem.f32(SELECT_CENTER_XYZ);
                y -= self.mem.f32(SELECT_CENTER_XYZ + 4);
                z -= self.mem.f32(SELECT_CENTER_XYZ + 8);
                self.mem.set_f32(
                    self.mem.u32(SELECT_DATA + index as u32 * 4),
                    x * rotate_matrix[0] + y * rotate_matrix[3] + z * rotate_matrix[6],
                );
                self.mem.set_f32(
                    self.mem.u32(SELECT_DATA + index as u32 * 4) + 4,
                    x * rotate_matrix[1] + y * rotate_matrix[4] + z * rotate_matrix[7],
                );
                self.mem.set_f32(
                    self.mem.u32(SELECT_DATA + index as u32 * 4) + 8,
                    x * rotate_matrix[2] + y * rotate_matrix[5] + z * rotate_matrix[8],
                );
                x = self.mem.f32(self.mem.u32(SELECT_DATA + index as u32 * 4));
                y = self.mem.f32(self.mem.u32(SELECT_DATA + index as u32 * 4) + 4);
                z = self.mem.f32(self.mem.u32(SELECT_DATA + index as u32 * 4) + 8);
                x += self.mem.f32(SELECT_CENTER_XYZ);
                y += self.mem.f32(SELECT_CENTER_XYZ + 4);
                z += self.mem.f32(SELECT_CENTER_XYZ + 8);
            }

            // Save
            self.mem.set_f32(self.mem.u32(SELECT_DATA + index as u32 * 4), x);
            self.mem.set_f32(self.mem.u32(SELECT_DATA + index as u32 * 4) + 4, y);
            self.mem.set_f32(self.mem.u32(SELECT_DATA + index as u32 * 4) + 8, z);
        }
    }

    /// This function moves tex vertices around in an RDY model
    pub fn render_tex_move(&mut self, limit: bool) {
        let mut rotate_matrix: [f32; 9] = [0.0; 9];

        // Move, Rotate, or Scale selected vertices...
        if self.render.selection_move == MOVE_MODE_ROTATE {
            // Build the rotation matrix...
            let mut x = self.mem.f32(SELECT_OFFSET_XYZ) - self.mem.f32(SELECT_CENTER_XYZ);
            let mut y = self.mem.f32(SELECT_OFFSET_XYZ + 4) - self.mem.f32(SELECT_CENTER_XYZ + 4);
            let distance = sqrt(x * x + y * y);
            if distance > 0.0001 {
                // Rotation in XY plane (top)
                x /= distance;
                y /= distance;
                rotate_matrix[0] = y;
                rotate_matrix[3] = x;
                rotate_matrix[1] = -x;
                rotate_matrix[4] = y;
            } else {
                return;
            }
        }

        for index in 0..self.render.select_num {
            let mut x = self.mem.f32(SELECT_XYZ + index as u32 * 12);
            let mut y = self.mem.f32(SELECT_XYZ + index as u32 * 12 + 4);

            if self.render.selection_move == MOVE_MODE_MOVE {
                // Translation
                x += self.mem.f32(SELECT_OFFSET_XYZ) - self.mem.f32(SELECT_CENTER_XYZ);
                y += self.mem.f32(SELECT_OFFSET_XYZ + 4) - self.mem.f32(SELECT_CENTER_XYZ + 4);
            } else if self.render.selection_move == MOVE_MODE_SCALE {
                // Scaling
                x -= self.mem.f32(SELECT_CENTER_XYZ);
                y -= self.mem.f32(SELECT_CENTER_XYZ + 4);
                if limit {
                    x *= 1.0 + (self.mem.f32(SELECT_OFFSET_XYZ) - self.mem.f32(SELECT_CENTER_XYZ)) * 4.0;
                    y *= 1.0 + (self.mem.f32(SELECT_OFFSET_XYZ + 4) - self.mem.f32(SELECT_CENTER_XYZ + 4)) * 4.0;
                } else {
                    x *= 1.0 + (self.mem.f32(SELECT_OFFSET_XYZ) - self.mem.f32(SELECT_CENTER_XYZ));
                    y *= 1.0 + (self.mem.f32(SELECT_OFFSET_XYZ + 4) - self.mem.f32(SELECT_CENTER_XYZ + 4));
                }
                x += self.mem.f32(SELECT_CENTER_XYZ);
                y += self.mem.f32(SELECT_CENTER_XYZ + 4);
            } else if self.render.selection_move == MOVE_MODE_ROTATE {
                // Rotation
                x -= self.mem.f32(SELECT_CENTER_XYZ);
                y -= self.mem.f32(SELECT_CENTER_XYZ + 4);
                self.mem
                    .set_f32(self.mem.u32(SELECT_DATA + index as u32 * 4), x * rotate_matrix[0] + y * rotate_matrix[3]);
                self.mem.set_f32(
                    self.mem.u32(SELECT_DATA + index as u32 * 4) + 4,
                    x * rotate_matrix[1] + y * rotate_matrix[4],
                );
                x = self.mem.f32(self.mem.u32(SELECT_DATA + index as u32 * 4));
                y = self.mem.f32(self.mem.u32(SELECT_DATA + index as u32 * 4) + 4);
                x += self.mem.f32(SELECT_CENTER_XYZ);
                y += self.mem.f32(SELECT_CENTER_XYZ + 4);
            }

            // Save
            if limit {
                if x > 1.0 {
                    x = 1.0;
                }
                if x < 0.0 {
                    x = 0.0;
                }
                if y > 1.0 {
                    y = 1.0;
                }
                if y < 0.0 {
                    y = 0.0;
                }
            }
            self.mem.set_f32(self.mem.u32(SELECT_DATA + index as u32 * 4), x);
            self.mem.set_f32(self.mem.u32(SELECT_DATA + index as u32 * 4) + 4, y);
        }
    }

    /// This function adds a new texture vertex to a model file.  If coordinates_xy is NULL,
    /// it deletes tex_vertex_to_delete, instead of adding one.  Returns TRUE if it worked,
    /// FALSE otherwise.  If tex_vertex_replacement is != MAX_TEX_VERTEX, and we're deleting,
    /// then a new tex_vertex is substituted for the old one...
    pub fn render_insert_tex_vertex(
        &mut self,
        mut data: Ptr,
        frame: u16,
        coordinates_xy: Ptr,
        tex_vertex_to_delete: u16,
        tex_vertex_replacement: u16,
    ) -> bool {
        let data_start = data;

        let flags = self.mem.u16(data);
        data += 2;
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            return false;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to the current base model
        let frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let mut base_model = self.mem[frame_data + 2];
        let detail_level: u8 = 0;
        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        let mut base_model_data = self.rdy_read_ptr(data, data_start);
        data += 4;
        let tex_vertex_data = self.rdy_read_ptr(data, data_start);
        data += 4;
        let mut texture_data = self.rdy_read_ptr(data, data_start);

        base_model_data += 2;
        let mut num_tex_vertex = self.mem.u16(base_model_data);
        let mut amount_to_add: i16 = 0;
        if coordinates_xy != NULL {
            // Insert a texture vertex
            if self.sdf_insert_data(tex_vertex_data + ((num_tex_vertex as u32) << 3), NULL, 8) {
                // Added the tex vertex successfully...  Write coordinates
                self.mem.set_f32(tex_vertex_data + ((num_tex_vertex as u32) << 3), self.mem.f32(coordinates_xy));
                self.mem
                    .set_f32(tex_vertex_data + 4 + ((num_tex_vertex as u32) << 3), self.mem.f32(coordinates_xy + 4));

                // Select the new vertex
                self.select_add(num_tex_vertex, tex_vertex_data + ((num_tex_vertex as u32) << 3));

                // Update number of tex vertices for this base model
                num_tex_vertex += 1;
                self.mem.set_u16(base_model_data, num_tex_vertex);
                amount_to_add = 8;
            }
        } else {
            // Delete a tex vertex
            if tex_vertex_to_delete < num_tex_vertex && num_tex_vertex > 1 {
                // Make sure the tex vertex isn't in use
                let texture_data_start = texture_data;
                for _i in 0..MAX_DDD_TEXTURE {
                    let texture_mode = self.mem[texture_data];
                    texture_data += 1;
                    if texture_mode != 0 {
                        texture_data += 2;

                        // Strips...
                        let mut num_primitive = self.mem.u16(texture_data);
                        texture_data += 2;
                        for _j in 0..num_primitive {
                            let num_primitive_vertex = self.mem.u16(texture_data);
                            texture_data += 2;
                            for _k in 0..num_primitive_vertex {
                                texture_data += 2;
                                if tex_vertex_to_delete == self.mem.u16(texture_data) {
                                    if tex_vertex_replacement == MAX_TEX_VERTEX {
                                        return false;
                                    } else {
                                        // Replace the tex vertex with a lower one...
                                        self.mem.set_u16(texture_data, tex_vertex_replacement);
                                    }
                                }
                                texture_data += 2;
                            }
                        }

                        // Fans...  Shouldn't be any in DEVTOOL mode...
                        num_primitive = self.mem.u16(texture_data);
                        texture_data += 2;
                        for _j in 0..num_primitive {
                            let num_primitive_vertex = self.mem.u16(texture_data);
                            texture_data += 2;
                            for _k in 0..num_primitive_vertex {
                                texture_data += 4;
                            }
                        }
                    }
                }
                // Delete the texture vertex
                if self.sdf_insert_data(tex_vertex_data + ((tex_vertex_to_delete as u32) << 3), NULL, -8) {
                    // Renumber higher tex vertices
                    texture_data = texture_data_start - 8;
                    for _i in 0..MAX_DDD_TEXTURE {
                        let texture_mode = self.mem[texture_data];
                        texture_data += 1;
                        if texture_mode != 0 {
                            texture_data += 2;

                            // Strips...
                            let mut num_primitive = self.mem.u16(texture_data);
                            texture_data += 2;
                            for _j in 0..num_primitive {
                                let num_primitive_vertex = self.mem.u16(texture_data);
                                texture_data += 2;
                                for _k in 0..num_primitive_vertex {
                                    texture_data += 2;
                                    if tex_vertex_to_delete < self.mem.u16(texture_data) {
                                        self.mem.set_u16(texture_data, self.mem.u16(texture_data) - 1);
                                    }
                                    texture_data += 2;
                                }
                            }

                            // Fans...  Shouldn't be any in DEVTOOL mode...
                            num_primitive = self.mem.u16(texture_data);
                            texture_data += 2;
                            for _j in 0..num_primitive {
                                let num_primitive_vertex = self.mem.u16(texture_data);
                                texture_data += 2;
                                for _k in 0..num_primitive_vertex {
                                    texture_data += 4;
                                }
                            }
                        }
                    }

                    // Update number of tex vertices for this base model
                    num_tex_vertex -= 1;
                    self.mem.set_u16(base_model_data, num_tex_vertex);
                    amount_to_add = -8;
                }
            }
        }

        // Finish up...
        if amount_to_add != 0 {
            // Update all base model pointers at start of file
            self.mem.set_u32(data, self.mem.u32(data) + amount_to_add as u32);
            data += 4;
            self.mem.set_u32(data, self.mem.u32(data) + amount_to_add as u32);
            data += 4;
            self.mem.set_u32(data, self.mem.u32(data) + amount_to_add as u32);
            data += 4;
            base_model += 1;
            while base_model < num_base_model {
                self.mem.set_u32(data, self.mem.u32(data) + amount_to_add as u32);
                data += 4;
                self.mem.set_u32(data, self.mem.u32(data) + amount_to_add as u32);
                data += 4;
                self.mem.set_u32(data, self.mem.u32(data) + amount_to_add as u32);
                data += 4;
                self.mem.set_u32(data, self.mem.u32(data) + amount_to_add as u32);
                data += 4;
                self.mem.set_u32(data, self.mem.u32(data) + amount_to_add as u32);
                data += 4;
                base_model += 1;
            }

            // Update bone frame pointers, only if bone frames are internal to this file (not linked to another RDY)
            if flags & DDD_EXTERNAL_BONE_FRAMES == 0 {
                for _i in 0..num_bone_frame {
                    self.mem.set_u32(data, self.mem.u32(data) + amount_to_add as u32);
                    data += BONE_FRAME_ENTRY_SIZE;
                }
            }
            return true;
        }
        false
    }

    /// This function deletes all tex vertices in a given model.  Except 0.
    pub fn remove_all_tex_vertex(&mut self, data: Ptr, frame: u16) {
        {
            self.render.select_num = 0;
        }
        log!("INFO:   Detexture...");
        let mut i: u16 = 1;
        while i < MAX_VERTEX {
            if self.render_insert_tex_vertex(data, frame, NULL, i, 0) {
                // Successfully deleted a tex vertex...  Later ones pushed back...
                i -= 1;
            }
            i += 1;
        }
    }

    /// This function adds a triangle to a given model, using the first three selected vertices
    /// for placement.  If insert_mode is FALSE, it removes the given triangle.  A return
    /// value of TRUE means that it worked, FALSE means it didn't.
    pub fn render_insert_triangle(&mut self, mut data: Ptr, frame: u16, insert_mode: u16, texture: u8) -> bool {
        let data_start = data;

        let flags = self.mem.u16(data);
        data += 2;
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            return false;
        }
        if texture >= MAX_DDD_TEXTURE as u8 {
            return false;
        }
        if self.render.select_num < 3 {
            return false;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to the current base model
        let frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let mut base_model = self.mem[frame_data + 2];
        let detail_level: u8 = 0;
        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        data += 8;
        let mut texture_data = self.rdy_read_ptr(data, data_start);
        data += 4;

        // Walk through texture data until we come to the appropriate texture
        for _i in 0..texture as u16 {
            let texture_mode = self.mem[texture_data];
            texture_data += 1;
            if texture_mode != 0 {
                texture_data += 2;

                // Strips...
                let mut num_primitive = self.mem.u16(texture_data);
                texture_data += 2;
                for _j in 0..num_primitive {
                    let num_primitive_vertex = self.mem.u16(texture_data);
                    texture_data += 2;
                    for _k in 0..num_primitive_vertex {
                        texture_data += 4;
                    }
                }

                // Fans...  Shouldn't be any in DEVTOOL mode...
                num_primitive = self.mem.u16(texture_data);
                texture_data += 2;
                for _j in 0..num_primitive {
                    let num_primitive_vertex = self.mem.u16(texture_data);
                    texture_data += 2;
                    for _k in 0..num_primitive_vertex {
                        texture_data += 4;
                    }
                }
            }
        }

        // Pick the type of operation
        let mut amount_added: i32 = 0;
        if insert_mode != 0 {
            let texture_mode = self.mem[texture_data];
            texture_data += 1;
            if texture_mode != 0 {
                // Texture is turned on...
                texture_data += 2;

                // Strips...
                let mut num_primitive = self.mem.u16(texture_data);
                texture_data += 2;
                if self.sdf_insert_data(texture_data, NULL, 14) {
                    num_primitive += 1;
                    self.mem.set_u16(texture_data - 2, num_primitive);
                    self.render.last_triangle_added_data = texture_data;
                    self.mem.set_u16(texture_data, 3);
                    self.mem.set_u16(texture_data + 2, self.render.select_list[0]);
                    self.mem.set_u16(texture_data + 4, 0);
                    self.mem.set_u16(texture_data + 6, self.render.select_list[1]);
                    self.mem.set_u16(texture_data + 8, 0);
                    self.mem.set_u16(texture_data + 10, self.render.select_list[2]);
                    self.mem.set_u16(texture_data + 12, 0);
                    amount_added = 14;
                }
            } else {
                // Need to turn texture on
                if self.sdf_insert_data(texture_data, NULL, 20) {
                    self.mem[texture_data - 1] = 1; // Texture mode
                    self.mem[texture_data] = 0; // Flags
                    self.mem[texture_data + 1] = 255; // Alpha
                    self.mem.set_u16(texture_data + 2, 1); // Number of strips
                    self.render.last_triangle_added_data = texture_data + 4;
                    self.mem.set_u16(texture_data + 4, 3); // Number of vertices
                    self.mem.set_u16(texture_data + 6, self.render.select_list[0]);
                    self.mem.set_u16(texture_data + 8, 0);
                    self.mem.set_u16(texture_data + 10, self.render.select_list[1]);
                    self.mem.set_u16(texture_data + 12, 0);
                    self.mem.set_u16(texture_data + 14, self.render.select_list[2]);
                    self.mem.set_u16(texture_data + 16, 0);
                    self.mem.set_u16(texture_data + 18, 0); // Number of fans
                    amount_added = 20;
                }
            }
        } else {
            // Deleting...
            let temp_data = texture_data;
            let texture_mode = self.mem[texture_data];
            texture_data += 1;
            if texture_mode != 0 {
                // Texture is turned on...
                texture_data += 2;

                // Strips...
                let num_primitive = self.mem.u16(texture_data);
                texture_data += 2;
                let mut i: u16 = 0;
                while i < num_primitive {
                    amount_added = 0;
                    let num_primitive_vertex = self.mem.u16(texture_data);
                    texture_data += 2;
                    for _j in 0..num_primitive_vertex {
                        if self.mem.u16(texture_data) == self.render.select_list[0]
                            || self.mem.u16(texture_data) == self.render.select_list[1]
                            || self.mem.u16(texture_data) == self.render.select_list[2]
                        {
                            amount_added += 1;
                        }
                        texture_data += 4;
                    }
                    if amount_added == num_primitive_vertex as i32 {
                        // Found a match...  Delete it...
                        if num_primitive == 1 {
                            // Last one for this texture...  Delete the whole thing...  Assume there aren't any fans...
                            if self.sdf_insert_data(temp_data, NULL, -8 - ((num_primitive_vertex as i32) << 2)) {
                                self.mem[temp_data] = 0; // Turn off the texture
                                amount_added = -8 - ((num_primitive_vertex as i32) << 2);
                            }
                        } else {
                            // Delete the strip and down the counter
                            texture_data -= ((num_primitive_vertex as u32) << 2) + 2;
                            if self.sdf_insert_data(texture_data, NULL, -2 - ((num_primitive_vertex as i32) << 2)) {
                                self.mem.set_u16(temp_data + 3, num_primitive - 1); // Down the count for number of strips
                                amount_added = -2 - ((num_primitive_vertex as i32) << 2);
                            }
                        }
                        i = num_primitive;
                    } else {
                        // No match yet
                        amount_added = 0;
                    }
                    i += 1;
                }
            }
        }

        if amount_added != 0 {
            // Update all base model pointers at start of file
            self.mem.set_u32(data, self.mem.u32(data) + amount_added as u32);
            data += 4;
            self.mem.set_u32(data, self.mem.u32(data) + amount_added as u32);
            data += 4;
            base_model += 1;
            while base_model < num_base_model {
                self.mem.set_u32(data, self.mem.u32(data) + amount_added as u32);
                data += 4;
                self.mem.set_u32(data, self.mem.u32(data) + amount_added as u32);
                data += 4;
                self.mem.set_u32(data, self.mem.u32(data) + amount_added as u32);
                data += 4;
                self.mem.set_u32(data, self.mem.u32(data) + amount_added as u32);
                data += 4;
                self.mem.set_u32(data, self.mem.u32(data) + amount_added as u32);
                data += 4;
                base_model += 1;
            }

            // Update bone frame pointers, only if bone frames are internal to this file (not linked to another RDY)
            if flags & DDD_EXTERNAL_BONE_FRAMES == 0 {
                for _i in 0..num_bone_frame {
                    self.mem.set_u32(data, self.mem.u32(data) + amount_added as u32);
                    data += BONE_FRAME_ENTRY_SIZE;
                }
            }
            return true;
        }
        false
    }

    /// This function adds a vertex to a given model.  Returns TRUE if it worked.  If vertex_xyz
    /// is NULL, the function removes a vertex instead (and associated triangles).  Vertex_replacement
    /// is used to replace a vertex (with a lower valued one) instead of deleting associated triangles.
    /// A value of MAX_VERTEX means to delete the triangles...
    pub fn render_insert_vertex(
        &mut self,
        mut data: Ptr,
        frame: u16,
        vertex_xyz: Ptr,
        vertex_to_remove: u16,
        vertex_replacement: u16,
    ) -> bool {
        let data_start = data;

        let start_data = data;
        let flags = self.mem.u16(data);
        data += 2;
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            return false;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to the current base model
        let frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let mut base_model = self.mem[frame_data + 2];
        let detail_level: u8 = 0;
        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        let mut base_model_data = self.rdy_read_ptr(data, data_start);
        data += 4;

        let mut num_vertex = self.mem.u16(base_model_data);
        base_model_data += 2;
        let num_tex_vertex = self.mem.u16(base_model_data);
        base_model_data += 2;
        base_model_data += 2;
        base_model_data += 2;
        if vertex_xyz != NULL {
            // Insert a vertex
            if self.sdf_insert_data(base_model_data + ((num_vertex as u32) << 6), NULL, 64) {
                // Added the point successfully...  Write coordinates
                self.select_add(num_vertex, base_model_data + ((num_vertex as u32) << 6));
                self.mem.set_f32(base_model_data + ((num_vertex as u32) << 6), self.mem.f32(vertex_xyz));
                self.mem.set_f32(base_model_data + 4 + ((num_vertex as u32) << 6), self.mem.f32(vertex_xyz + 4));
                self.mem.set_f32(base_model_data + 8 + ((num_vertex as u32) << 6), self.mem.f32(vertex_xyz + 8));

                // Default bone info
                self.mem[base_model_data + 12 + ((num_vertex as u32) << 6)] = 0;
                self.mem[base_model_data + 13 + ((num_vertex as u32) << 6)] = 0;
                self.mem[base_model_data + 14 + ((num_vertex as u32) << 6)] = 64; // !!!ANCHOR!!!

                // Update number of vertices for this base model
                num_vertex += 1;
                self.mem.set_u16(base_model_data - 8, num_vertex);

                // Update all base model pointers at start of file
                self.mem.set_u32(data, self.mem.u32(data) + 64);
                data += 4;
                self.mem.set_u32(data, self.mem.u32(data) + 64);
                data += 4;
                self.mem.set_u32(data, self.mem.u32(data) + 64);
                data += 4;
                self.mem.set_u32(data, self.mem.u32(data) + 64);
                data += 4;
                base_model += 1;
                while base_model < num_base_model {
                    self.mem.set_u32(data, self.mem.u32(data) + 64);
                    data += 4;
                    self.mem.set_u32(data, self.mem.u32(data) + 64);
                    data += 4;
                    self.mem.set_u32(data, self.mem.u32(data) + 64);
                    data += 4;
                    self.mem.set_u32(data, self.mem.u32(data) + 64);
                    data += 4;
                    self.mem.set_u32(data, self.mem.u32(data) + 64);
                    data += 4;
                    base_model += 1;
                }

                // Update bone frame pointers, only if bone frames are internal to this file (not linked to another RDY)
                if flags & DDD_EXTERNAL_BONE_FRAMES == 0 {
                    for _i in 0..num_bone_frame {
                        self.mem.set_u32(data, self.mem.u32(data) + 64);
                        data += BONE_FRAME_ENTRY_SIZE;
                    }
                }

                // Calculate scalars and weight and attachments...
                self.render_attach_vertex_to_bone(start_data, frame, num_vertex - 1);
                self.render_crunch_vertex(start_data, frame, num_vertex - 1, true, 0);
                return true;
            }
        } else {
            // Delete a given vertex
            if vertex_to_remove < num_vertex
                && self.sdf_insert_data(base_model_data + ((vertex_to_remove as u32) << 6), NULL, -64)
            {
                // Deleted the vertex successfully...  Update number of vertices for this base model
                num_vertex -= 1;
                self.mem.set_u16(base_model_data - 8, num_vertex);
                let mut amount_removed: u16 = 64;

                // Delete all connected textures...
                let mut texture_data = base_model_data + ((num_vertex as u32) << 6);
                texture_data += (num_tex_vertex as u32) << 3;

                for _i in 0..MAX_DDD_TEXTURE {
                    let texture_mode = self.mem[texture_data];
                    texture_data += 1;
                    if texture_mode != 0 {
                        texture_data += 2;

                        // Strips...
                        let temp_data = texture_data;
                        let mut num_primitive = self.mem.u16(texture_data);
                        texture_data += 2;
                        let mut j: u16 = 0;
                        while j < num_primitive {
                            let mut found_match = false;
                            let num_primitive_vertex = self.mem.u16(texture_data);
                            texture_data += 2;
                            for _k in 0..num_primitive_vertex {
                                let vertex = self.mem.u16(texture_data);
                                if vertex == vertex_to_remove {
                                    found_match = true;
                                }
                                if vertex > vertex_to_remove {
                                    self.mem.set_u16(texture_data, vertex - 1);
                                }
                                if found_match && vertex_replacement != MAX_VERTEX {
                                    // Don't really delete the triangle, just replace the deleted vertex with this one...
                                    self.mem.set_u16(texture_data, vertex_replacement);
                                    found_match = false;
                                }
                                texture_data += 4;
                            }
                            if found_match {
                                // This triangle uses the vertex...  Delete it...
                                if self.sdf_insert_data(
                                    texture_data - 2 - ((num_primitive_vertex as u32) << 2),
                                    NULL,
                                    -2 - ((num_primitive_vertex as i32) << 2),
                                ) {
                                    amount_removed += 2 + (num_primitive_vertex << 2);
                                    texture_data -= 2 + ((num_primitive_vertex as u32) << 2);
                                    num_primitive -= 1;
                                    j -= 1;
                                }
                            }
                            j += 1;
                        }
                        self.mem.set_u16(temp_data, num_primitive);
                        if num_primitive == 0 {
                            // Whole texture has been deleted
                            if self.sdf_insert_data(temp_data - 2, NULL, -6) {
                                self.mem[temp_data - 3] = 0;
                                texture_data = temp_data - 2;
                                amount_removed += 6;
                            }
                        } else {
                            // Fans...  Shouldn't be any in DEVTOOL mode...
                            num_primitive = self.mem.u16(texture_data);
                            texture_data += 2;
                            for _j in 0..num_primitive {
                                let num_primitive_vertex = self.mem.u16(texture_data);
                                texture_data += 2;
                                for _k in 0..num_primitive_vertex {
                                    texture_data += 4;
                                }
                            }
                        }
                    }
                }

                // Update all base model pointers at start of file
                self.mem.set_u32(data, self.mem.u32(data) - 64);
                data += 4;
                self.mem.set_u32(data, self.mem.u32(data) - 64);
                data += 4;
                self.mem.set_u32(data, self.mem.u32(data) - amount_removed as u32);
                data += 4;
                self.mem.set_u32(data, self.mem.u32(data) - amount_removed as u32);
                data += 4;
                base_model += 1;
                while base_model < num_base_model {
                    self.mem.set_u32(data, self.mem.u32(data) - amount_removed as u32);
                    data += 4;
                    self.mem.set_u32(data, self.mem.u32(data) - amount_removed as u32);
                    data += 4;
                    self.mem.set_u32(data, self.mem.u32(data) - amount_removed as u32);
                    data += 4;
                    self.mem.set_u32(data, self.mem.u32(data) - amount_removed as u32);
                    data += 4;
                    self.mem.set_u32(data, self.mem.u32(data) - amount_removed as u32);
                    data += 4;
                    base_model += 1;
                }

                // Update bone frame pointers, only if bone frames are internal to this file (not linked to another RDY)
                if flags & DDD_EXTERNAL_BONE_FRAMES == 0 {
                    for _i in 0..num_bone_frame {
                        self.mem.set_u32(data, self.mem.u32(data) - amount_removed as u32);
                        data += BONE_FRAME_ENTRY_SIZE;
                    }
                }
                return true;
            }
        }
        false
    }

    /// This function copies selected points, tex vertices, and triangles to a
    /// temporary buffer area, so it can be pasted in later.
    pub fn render_copy_selected(&mut self, mut data: Ptr, frame: u16) {
        let data_start = data;

        // Clear out the last copy
        self.render.num_copy_vertex = 0;
        self.render.num_copy_tex_vertex = 0;
        for i in 0..MAX_DDD_TEXTURE {
            self.render.num_copy_triangle[i as usize] = 0;
        }

        // Read the rdy header
        data += 2;
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        data += 2;
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to the current base model
        let frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        data += base_model as u32 * 20;
        let tex_vertex_data = self.rdy_read_ptr(data + 4, data_start);
        let mut texture_data = self.rdy_read_ptr(data + 8, data_start);

        // Save the selected vertex coordinates
        for i in 0..self.render.select_num {
            self.mem.set_f32(COPY_VERTEX_XYZ + i as u32 * 12, self.mem.f32(SELECT_XYZ + i as u32 * 12));
            self.mem.set_f32(COPY_VERTEX_XYZ + i as u32 * 12 + 4, self.mem.f32(SELECT_XYZ + i as u32 * 12 + 4));
            self.mem.set_f32(COPY_VERTEX_XYZ + i as u32 * 12 + 8, self.mem.f32(SELECT_XYZ + i as u32 * 12 + 8));
        }
        self.render.num_copy_vertex = self.render.select_num as i32;
        let mut vertex: [u16; 4] = [0; 4];
        let mut tex_vertex: [u16; 4] = [0; 4];
        let mut tex_vertex_new: [bool; 4] = [false; 4];

        // Save the selected triangles, and related tex vertices as we go
        for i in 0..MAX_DDD_TEXTURE {
            let texture_mode = self.mem[texture_data];
            texture_data += 1;
            if texture_mode != 0 {
                texture_data += 2;

                // Strips...
                let num_primitive = self.mem.u16(texture_data);
                texture_data += 2;
                for _j in 0..num_primitive {
                    let num_primitive_vertex = self.mem.u16(texture_data);
                    texture_data += 2;
                    // See if it's selected...
                    let mut found_match = true;
                    for k in 0..num_primitive_vertex {
                        vertex[(k & 3) as usize] = self.mem.u16(texture_data);
                        texture_data += 2;
                        tex_vertex[(k & 3) as usize] = self.mem.u16(texture_data);
                        texture_data += 2;
                        if self.select_inlist(vertex[(k & 3) as usize]) {
                            vertex[(k & 3) as usize] = self.render.select_index;
                            tex_vertex_new[(k & 3) as usize] = true;
                            let mut m: u16 = 0;
                            while (m as i32) < self.render.num_copy_tex_vertex {
                                if tex_vertex[(k & 3) as usize] == self.mem.u16(COPY_TEX_VERTEX_NUMBER + m as u32 * 2) {
                                    // Tex vertex has already been copied...
                                    tex_vertex[(k & 3) as usize] = m;
                                    m = self.render.num_copy_tex_vertex as u16;
                                    tex_vertex_new[(k & 3) as usize] = false;
                                }
                                m += 1;
                            }
                        } else {
                            found_match = false;
                        }
                    }
                    if found_match {
                        // Add any new tex vertices...
                        for k in 0..3u16 {
                            if tex_vertex_new[k as usize] {
                                self.mem.set_f32(
                                    COPY_TEX_VERTEX_XY + self.render.num_copy_tex_vertex as u32 * 8,
                                    self.mem.f32(tex_vertex_data + ((tex_vertex[k as usize] as u32) << 1) * 4),
                                );
                                self.mem.set_f32(
                                    COPY_TEX_VERTEX_XY + self.render.num_copy_tex_vertex as u32 * 8 + 4,
                                    self.mem.f32(tex_vertex_data + ((tex_vertex[k as usize] as u32) << 1) * 4 + 4),
                                );
                                self.mem.set_u16(
                                    COPY_TEX_VERTEX_NUMBER + self.render.num_copy_tex_vertex as u32 * 2,
                                    tex_vertex[k as usize],
                                );
                                tex_vertex[k as usize] = self.render.num_copy_tex_vertex as u16;
                                self.render.num_copy_tex_vertex += 1;
                            }
                        }

                        // Copy this triangle...
                        for k in 0..3u16 {
                            self.mem.set_u16(
                                COPY_TRIANGLE_VERTICES
                                    + i as u32 * 98304
                                    + self.render.num_copy_triangle[i as usize] as u32 * 6
                                    + k as u32 * 2,
                                vertex[k as usize],
                            );
                            self.mem.set_u16(
                                COPY_TRIANGLE_TEX_VERTICES
                                    + i as u32 * 98304
                                    + self.render.num_copy_triangle[i as usize] as u32 * 6
                                    + k as u32 * 2,
                                tex_vertex[k as usize],
                            );
                        }
                        self.render.num_copy_triangle[i as usize] += 1;
                    }
                }

                // Fans...  Shouldn't be any in DEVTOOL mode...
                texture_data += 2;
            }
        }
    }

    /// This function pastes data that had been copied back into a model...  If start_texture
    /// is > 0, the textures are rotated up...  For making multitexturing easier...
    pub fn render_paste_selected(&mut self, mut data: Ptr, frame: u16, start_texture: u8) {
        let data_start = data;

        // Read the rdy header to find out our starting vertices...
        let start_data = data;
        data += 3;
        let num_base_model = self.mem[data];
        data += 3;
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;
        let frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        data += base_model as u32 * 20;
        let mut base_model_data = self.rdy_read_ptr(data, data_start);
        let first_vertex = self.mem.u16(base_model_data);
        let first_tex_vertex = self.mem.u16(base_model_data + 2);
        base_model_data += 8;

        // Add all new vertices
        for i in 0..self.render.num_copy_vertex as u16 {
            if !self.render_insert_vertex(start_data, frame, COPY_VERTEX_XYZ + i as u32 * 12, 0, MAX_VERTEX) {
                return;
            }
        }

        // Add all new tex vertices
        for i in 0..self.render.num_copy_tex_vertex as u16 {
            if !self.render_insert_tex_vertex(start_data, frame, COPY_TEX_VERTEX_XY + i as u32 * 8, 0, MAX_TEX_VERTEX) {
                return;
            }
        }

        // Add all new triangles
        for i in 0..MAX_DDD_TEXTURE {
            for j in 0..self.render.num_copy_triangle[i as usize] as u16 {
                {
                    self.render.select_num = 0;
                }
                self.select_add(
                    self.mem.u16(COPY_TRIANGLE_VERTICES + i as u32 * 98304 + j as u32 * 6) + first_vertex,
                    base_model_data
                        + ((self.mem.u16(COPY_TRIANGLE_VERTICES + i as u32 * 98304 + j as u32 * 6) as u32
                            + first_vertex as u32)
                            << 6),
                );
                self.select_add(
                    self.mem.u16(COPY_TRIANGLE_VERTICES + i as u32 * 98304 + j as u32 * 6 + 2) + first_vertex,
                    base_model_data
                        + ((self.mem.u16(COPY_TRIANGLE_VERTICES + i as u32 * 98304 + j as u32 * 6 + 2) as u32
                            + first_vertex as u32)
                            << 6),
                );
                self.select_add(
                    self.mem.u16(COPY_TRIANGLE_VERTICES + i as u32 * 98304 + j as u32 * 6 + 4) + first_vertex,
                    base_model_data
                        + ((self.mem.u16(COPY_TRIANGLE_VERTICES + i as u32 * 98304 + j as u32 * 6 + 4) as u32
                            + first_vertex as u32)
                            << 6),
                );
                if !self.render_insert_triangle(start_data, frame, 1, (i as u8 + start_texture) & 3) {
                    return;
                } else {
                    self.mem.set_u16(
                        self.render.last_triangle_added_data + 4,
                        self.mem.u16(COPY_TRIANGLE_TEX_VERTICES + i as u32 * 98304 + j as u32 * 6) + first_tex_vertex,
                    );
                    self.mem.set_u16(
                        self.render.last_triangle_added_data + 8,
                        self.mem.u16(COPY_TRIANGLE_TEX_VERTICES + i as u32 * 98304 + j as u32 * 6 + 2)
                            + first_tex_vertex,
                    );
                    self.mem.set_u16(
                        self.render.last_triangle_added_data + 12,
                        self.mem.u16(COPY_TRIANGLE_TEX_VERTICES + i as u32 * 98304 + j as u32 * 6 + 4)
                            + first_tex_vertex,
                    );
                }
            }
        }

        // Now select the newly pasted vertices...
        {
            self.render.select_num = 0;
        }
        for i in 0..self.render.num_copy_vertex as u16 {
            self.select_add(i + first_vertex, base_model_data + ((i as u32 + first_vertex as u32) << 6));
        }
    }

    /// This function scales the joints and vertices...  Last minute sorta thing...
    pub fn scale_all_joints_and_vertices(&mut self, mut data: Ptr, scale: f32) {
        let data_start = data;

        // Find our bone frames...
        data += 2;
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;
        let mut num_vertex: u16 = 0;

        // Scale the bone lengths and vertex positions...
        for base_model in 0..num_base_model {
            let detail_level: u8 = 0;
            let mut base_data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
            base_data = self.rdy_read_ptr(base_data, data_start);
            num_vertex = self.mem.u16(base_data);
            base_data += 6;
            let num_bone = self.mem.u16(base_data);
            base_data += 2;

            for _i in 0..num_vertex {
                let position_xyz = base_data;
                self.mem.set_f32(position_xyz, self.mem.f32(position_xyz) * scale);
                self.mem.set_f32(position_xyz + 4, self.mem.f32(position_xyz + 4) * scale);
                self.mem.set_f32(position_xyz + 8, self.mem.f32(position_xyz + 8) * scale);
                base_data += 64;
            }

            base_data = data + base_model as u32 * 20 + 16 + num_base_model as u32 * 20 * detail_level as u32;
            base_data = self.rdy_read_ptr(base_data, data_start);
            base_data += 5;
            for _i in 0..num_bone {
                let temp = self.mem.f32(base_data);
                self.mem.set_f32(base_data, temp * scale);
                base_data += 9;
            }
        }

        // Scale the joint locations...
        for frame in 0..num_bone_frame {
            let mut frame_data = self
                .mem
                .u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);

            // Find number of bones and joints for bone frame...
            let base_model = self.mem[frame_data + 2];
            let detail_level: u8 = 0;
            let mut base_data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
            base_data = self.rdy_read_ptr(base_data, data_start);
            base_data += 4;
            let num_joint = self.mem.u16(base_data);
            base_data += 2;
            let num_bone = self.mem.u16(base_data);

            // Skip to joint positions...
            // Scale all of the bones...
            frame_data += 11 + num_bone as u32 * 24;

            // Now handle each joint's scaling...
            let mut position_xyz = frame_data;
            for _i in 0..num_joint {
                self.mem.set_f32(position_xyz, self.mem.f32(position_xyz) * scale);
                self.mem.set_f32(position_xyz + 4, self.mem.f32(position_xyz + 4) * scale);
                self.mem.set_f32(position_xyz + 8, self.mem.f32(position_xyz + 8) * scale);
                position_xyz += 12;
            }
        }

        for i in 0..num_vertex {
            self.render_attach_vertex_to_bone(data_start, 0, i);
            self.render_crunch_vertex(data_start, 0, i, true, 0);
        }
    }

    /// This function rotates the selected vertices 90' clockwise, around the
    /// z axis (up).
    pub fn rotate_selected_vertices(&mut self, data: Ptr, frame: u16) {
        for i in 0..self.render.select_num {
            let x = self.mem.f32(SELECT_XYZ + i as u32 * 12);
            let y = self.mem.f32(SELECT_XYZ + i as u32 * 12 + 4);
            self.mem.set_f32(SELECT_XYZ + i as u32 * 12, -y);
            self.mem.set_f32(SELECT_XYZ + i as u32 * 12 + 4, x);
            self.mem.set_f32(self.mem.u32(SELECT_DATA + i as u32 * 4), -y);
            self.mem.set_f32(self.mem.u32(SELECT_DATA + i as u32 * 4) + 4, x);
            // Recrunch the bone scalars too
            self.render_attach_vertex_to_bone(data, frame, self.render.select_list[i as usize]);
            self.render_crunch_vertex(data, frame, self.render.select_list[i as usize], true, 0);
        }
    }

    /// This function flips the selected points about a certain axis.  Also flips the
    /// normals of selected triangles...
    pub fn flip_selected_vertices(&mut self, mut data: Ptr, frame: u16, axis: u8) {
        let data_start = data;

        // Flip each of 'em...
        if axis <= Z as u8 {
            for i in 0..self.render.select_num {
                self.mem.set_f32(
                    SELECT_XYZ + i as u32 * 12 + axis as u32 * 4,
                    -self.mem.f32(SELECT_XYZ + i as u32 * 12 + axis as u32 * 4),
                );
                self.mem.set_f32(
                    self.mem.u32(SELECT_DATA + i as u32 * 4) + axis as u32 * 4,
                    -self.mem.f32(self.mem.u32(SELECT_DATA + i as u32 * 4) + axis as u32 * 4),
                );
                // Recrunch the bone scalars too
                self.render_attach_vertex_to_bone(data, frame, self.render.select_list[i as usize]);
                self.render_crunch_vertex(data, frame, self.render.select_list[i as usize], true, 0);
            }
        }

        // Run through each triangle, flipping normals if all three points are selected...
        data += 2;
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            return;
        }
        if self.render.select_num < 3 {
            return;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to the current base model
        let frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        let detail_level: u8 = 0;
        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;
        let mut texture_data = self.rdy_read_ptr(data + 8, data_start);

        // Go through each triangle...
        for _m in 0..MAX_DDD_TEXTURE {
            let texture_mode = self.mem[texture_data];
            texture_data += 1;
            if texture_mode != 0 {
                // Texture is turned on...
                texture_data += 2;

                // Strips...
                let num_primitive = self.mem.u16(texture_data);
                texture_data += 2;
                for _i in 0..num_primitive {
                    let mut amount_added: i32 = 0;
                    let num_primitive_vertex = self.mem.u16(texture_data);
                    texture_data += 2;
                    for _j in 0..num_primitive_vertex {
                        if self.select_inlist(self.mem.u16(texture_data)) {
                            amount_added += 1;
                        }
                        texture_data += 4;
                    }
                    if amount_added == num_primitive_vertex as i32 {
                        // Found a match...  Flip it...
                        let j = self.mem.u16(texture_data - 4);
                        let k = self.mem.u16(texture_data - 2);
                        self.mem.set_u16(texture_data - 4, self.mem.u16(texture_data - 8));
                        self.mem.set_u16(texture_data - 2, self.mem.u16(texture_data - 6));
                        self.mem.set_u16(texture_data - 8, j);
                        self.mem.set_u16(texture_data - 6, k);
                    }
                }

                // Skip fans...
                texture_data += 2;
            }
        }
    }

    /// This function returns a pointer to the start of a set of triangles within an RDY
    /// file.
    pub fn get_start_of_triangles(&mut self, mut data: Ptr, frame: u16, texture: u8) -> Ptr {
        let data_start = data;

        // Run through each triangle until we get to the desired texture...
        data += 2;
        data += 1;
        let num_base_model = self.mem[data];
        data += 1;
        let num_bone_frame = self.mem.u16(data);
        data += 2;
        if frame >= num_bone_frame {
            return NULL;
        }
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;

        // Go to the current base model
        let frame_data =
            self.mem.u32(data + num_base_model as u32 * 20 * DETAIL_LEVEL_MAX + frame as u32 * BONE_FRAME_ENTRY_SIZE);
        let base_model = self.mem[frame_data + 2];
        let detail_level: u8 = 0;
        data = data + base_model as u32 * 20 + num_base_model as u32 * 20 * detail_level as u32;

        let mut texture_data = self.rdy_read_ptr(data, data_start);
        let num_joint = self.mem.u16(texture_data + 4);
        let num_bone = self.mem.u16(texture_data + 6);

        texture_data = self.rdy_read_ptr(data + 8, data_start);

        // Go through each triangle...
        for m in 0..MAX_DDD_TEXTURE {
            if m == texture as u16 {
                return texture_data;
            }
            let texture_mode = self.mem[texture_data];
            texture_data += 1;
            if texture_mode != 0 {
                // Texture is turned on...
                texture_data += 2;

                // Strips...
                let num_primitive = self.mem.u16(texture_data);
                texture_data += 2;
                for _i in 0..num_primitive {
                    let num_primitive_vertex = self.mem.u16(texture_data);
                    texture_data += 2;
                    for _j in 0..num_primitive_vertex {
                        texture_data += 4;
                    }
                }

                // Skip fans...
                texture_data += 2;
            }
        }

        // Requested texture was more than we're supposed to have...  Means we're requesting cartoon line data...
        // Skip joints...
        texture_data += 4 * num_joint as u32;

        // Skip bones...
        texture_data += 9 * num_bone as u32;

        // Should be at cartoon lines...
        texture_data
    }

    /// This function finds the best pairs of vertices within the selected group, and turns
    /// each pair into a single vertex.  Renumbers triangle associations to match.
    /// If glue_instead is set, it doesn't delete the extra vertices...
    pub fn weld_selected_vertices(&mut self, data: Ptr, frame: u16, glue_instead: u8) {
        let stack = self.mem.enter();
        let distance_xyz = self.mem.alloca(12); // [f32; 3]

        // Need an even number of 'em
        if self.render.select_num & 1 != 0 {
            if (self.input.key_down[SCANCODE_LSHIFT] || self.input.key_down[SCANCODE_RSHIFT])
                && self.render.select_num > 2
            {
                self.render.select_num -= 1;
            } else {
                self.message_add(TEXT_ERROR_NEED_AN_EVEN, NULL, false);
                self.mem.leave(stack);
                return;
            }
        }

        // Flag each of our selected vertices as having no partner...
        for i in 0..self.render.select_num {
            self.render.select_flag[i as usize] = MAX_VERTEX;
        }

        // Find a partner for each vertex
        for i in 0..self.render.select_num {
            // Does it have a partner yet?
            if self.render.select_flag[i as usize] == MAX_VERTEX {
                // Nope, so find one...
                let mut best_partner = MAX_VERTEX;
                let mut best_distance: f32 = 9999.9;
                let mut j = i + 1;
                while j < self.render.select_num {
                    // Can we pair it with this one?
                    if self.render.select_flag[j as usize] == MAX_VERTEX {
                        // Yup, so check how close they are...
                        self.mem.set_f32(
                            distance_xyz,
                            self.mem.f32(SELECT_XYZ + j as u32 * 12) - self.mem.f32(SELECT_XYZ + i as u32 * 12),
                        );
                        self.mem.set_f32(
                            distance_xyz + 4,
                            self.mem.f32(SELECT_XYZ + j as u32 * 12 + 4) - self.mem.f32(SELECT_XYZ + i as u32 * 12 + 4),
                        );
                        self.mem.set_f32(
                            distance_xyz + 8,
                            self.mem.f32(SELECT_XYZ + j as u32 * 12 + 8) - self.mem.f32(SELECT_XYZ + i as u32 * 12 + 8),
                        );
                        let distance = self.vector_length(distance_xyz);
                        if distance < best_distance {
                            best_partner = j;
                            best_distance = distance;
                        }
                    }
                    j += 1;
                }
                // Shoulda found a partner, so exit if it didn't
                if best_partner == MAX_VERTEX {
                    log!("ERROR:  Partnering error...  Shouldn't happen...");
                    self.mem.leave(stack);
                    return;
                }
                // Remember our partners...
                self.render.select_flag[i as usize] = best_partner;
                self.render.select_flag[best_partner as usize] = i;
                // Find the center of the points, and move both to that location
                self.mem.set_f32(
                    self.mem.u32(SELECT_DATA + i as u32 * 4),
                    (self.mem.f32(SELECT_XYZ + i as u32 * 12) + self.mem.f32(SELECT_XYZ + best_partner as u32 * 12))
                        * 0.5,
                );
                self.mem.set_f32(
                    self.mem.u32(SELECT_DATA + i as u32 * 4) + 4,
                    (self.mem.f32(SELECT_XYZ + i as u32 * 12 + 4)
                        + self.mem.f32(SELECT_XYZ + best_partner as u32 * 12 + 4))
                        * 0.5,
                );
                self.mem.set_f32(
                    self.mem.u32(SELECT_DATA + i as u32 * 4) + 8,
                    (self.mem.f32(SELECT_XYZ + i as u32 * 12 + 8)
                        + self.mem.f32(SELECT_XYZ + best_partner as u32 * 12 + 8))
                        * 0.5,
                );
                self.mem.set_f32(
                    self.mem.u32(SELECT_DATA + best_partner as u32 * 4),
                    self.mem.f32(self.mem.u32(SELECT_DATA + i as u32 * 4)),
                );
                self.mem.set_f32(
                    self.mem.u32(SELECT_DATA + best_partner as u32 * 4) + 4,
                    self.mem.f32(self.mem.u32(SELECT_DATA + i as u32 * 4) + 4),
                );
                self.mem.set_f32(
                    self.mem.u32(SELECT_DATA + best_partner as u32 * 4) + 8,
                    self.mem.f32(self.mem.u32(SELECT_DATA + i as u32 * 4) + 8),
                );
            }
        }
        self.select_update_xyz();

        if glue_instead != 0 {
            // Recrunch all selected vertices, so they're in the right positions....
            for i in 0..5000u16 {
                if self.select_inlist(i) {
                    self.render_attach_vertex_to_bone(data, frame, i);
                    self.render_crunch_vertex(data, frame, i, true, 0);
                }
            }
        } else {
            // Delete the higher vertex of each pair...  Do in weird order so it doesn't mess up...
            // Do with hacked in replacement thing...
            let mut i: u16 = 5000;
            while i > 0 {
                i -= 1;
                if self.select_inlist(i) && self.render.select_flag[self.render.select_index as usize] != MAX_VERTEX {
                    // Delete the vertex, and replace any reference with one to its partner...
                    // Flag its partner to not be deleted...
                    let best_partner = self.render.select_flag[self.render.select_index as usize];
                    self.render_insert_vertex(data, frame, NULL, i, self.render.select_list[best_partner as usize]);
                    self.render.select_flag[best_partner as usize] = MAX_VERTEX;

                    // Recrunch the bone scalars for the undeleted partner...
                    self.render_attach_vertex_to_bone(data, frame, self.render.select_list[best_partner as usize]);
                    self.render_crunch_vertex(data, frame, self.render.select_list[best_partner as usize], true, 0);
                }
            }
        }
        {
            self.render.select_num = 0;
        }
        self.mem.leave(stack);
    }

    /// This function finds the best pairs of tex vertices within the selected group, and turns
    /// each pair into a single tex vertex.  Renumbers triangle associations to match.
    pub fn weld_selected_tex_vertices(&mut self, data: Ptr, frame: u16) {
        let stack = self.mem.enter();
        let distance_xyz = self.mem.alloca(12); // [f32; 3]

        // Need an even number of 'em
        if self.render.select_num & 1 != 0 {
            if (self.input.key_down[SCANCODE_LSHIFT] || self.input.key_down[SCANCODE_RSHIFT])
                && self.render.select_num > 2
            {
                self.render.select_num -= 1;
            } else {
                self.message_add(TEXT_ERROR_NEED_AN_EVEN, NULL, false);
                self.mem.leave(stack);
                return;
            }
        }

        // Flag each of our selected vertices as having no partner...
        for i in 0..self.render.select_num {
            self.render.select_flag[i as usize] = MAX_TEX_VERTEX;
        }

        // Find a partner for each vertex
        for i in 0..self.render.select_num {
            // Does it have a partner yet?
            if self.render.select_flag[i as usize] == MAX_TEX_VERTEX {
                // Nope, so find one...
                let mut best_partner = MAX_TEX_VERTEX;
                let mut best_distance: f32 = 9999.9;
                let mut j = i + 1;
                while j < self.render.select_num {
                    // Can we pair it with this one?
                    if self.render.select_flag[j as usize] == MAX_TEX_VERTEX {
                        // Yup, so check how close they are...
                        self.mem.set_f32(
                            distance_xyz,
                            self.mem.f32(SELECT_XYZ + j as u32 * 12) - self.mem.f32(SELECT_XYZ + i as u32 * 12),
                        );
                        self.mem.set_f32(
                            distance_xyz + 4,
                            self.mem.f32(SELECT_XYZ + j as u32 * 12 + 4) - self.mem.f32(SELECT_XYZ + i as u32 * 12 + 4),
                        );
                        self.mem.set_f32(distance_xyz + 8, 0.0);
                        let distance = self.vector_length(distance_xyz);
                        if distance < best_distance {
                            best_partner = j;
                            best_distance = distance;
                        }
                    }
                    j += 1;
                }
                // Shoulda found a partner, so exit if it didn't
                if best_partner == MAX_TEX_VERTEX {
                    log!("ERROR:  Partnering error...  Shouldn't happen...");
                    self.mem.leave(stack);
                    return;
                }
                // Remember our partners...
                self.render.select_flag[i as usize] = best_partner;
                self.render.select_flag[best_partner as usize] = i;
                // Find the center of the points, and move both to that location
                self.mem.set_f32(
                    self.mem.u32(SELECT_DATA + i as u32 * 4),
                    (self.mem.f32(SELECT_XYZ + i as u32 * 12) + self.mem.f32(SELECT_XYZ + best_partner as u32 * 12))
                        * 0.5,
                );
                self.mem.set_f32(
                    self.mem.u32(SELECT_DATA + i as u32 * 4) + 4,
                    (self.mem.f32(SELECT_XYZ + i as u32 * 12 + 4)
                        + self.mem.f32(SELECT_XYZ + best_partner as u32 * 12 + 4))
                        * 0.5,
                );
                self.mem.set_f32(
                    self.mem.u32(SELECT_DATA + best_partner as u32 * 4),
                    self.mem.f32(self.mem.u32(SELECT_DATA + i as u32 * 4)),
                );
                self.mem.set_f32(
                    self.mem.u32(SELECT_DATA + best_partner as u32 * 4) + 4,
                    self.mem.f32(self.mem.u32(SELECT_DATA + i as u32 * 4) + 4),
                );
            }
        }
        self.select_update_xy();

        // Delete the higher vertex of each pair...  Do in weird order so it doesn't mess up...
        // Do with hacked in replacement thing...
        let mut i: u16 = 5000;
        while i > 0 {
            i -= 1;
            if self.select_inlist(i) && self.render.select_flag[self.render.select_index as usize] != MAX_TEX_VERTEX {
                // Delete the vertex, and replace any reference with one to its partner...
                // Flag its partner to not be deleted...
                let best_partner = self.render.select_flag[self.render.select_index as usize];
                self.render_insert_tex_vertex(data, frame, NULL, i, self.render.select_list[best_partner as usize]);
                self.render.select_flag[best_partner as usize] = MAX_TEX_VERTEX;
            }
        }
        {
            self.render.select_num = 0;
        }
        self.mem.leave(stack);
    }

    /// This function shrinks the selected texture vertices...
    pub fn scale_selected_tex_vertices(&mut self, _data: Ptr, _frame: u16, axis: u8, scale: f32) {
        if axis < 2 {
            // Scaling the x or y axis...
            let add = (1.0 - scale) * 0.5;
            for i in 0..self.render.select_num {
                self.mem.set_f32(
                    self.mem.u32(SELECT_DATA + i as u32 * 4) + axis as u32 * 4,
                    self.mem.f32(self.mem.u32(SELECT_DATA + i as u32 * 4) + axis as u32 * 4) * scale + add,
                );
            }
        } else {
            // Really doing eye placement thing...  Lock vertices to nearest position...
            for i in 0..self.render.select_num {
                let mut temp = (self.mem.f32(self.mem.u32(SELECT_DATA + i as u32 * 4)) * 2.0 + 0.5) as i32;
                self.mem.set_f32(self.mem.u32(SELECT_DATA + i as u32 * 4), temp as f32 * 0.5);
                temp = (self.mem.f32(self.mem.u32(SELECT_DATA + i as u32 * 4) + 4) * 2.0 + 0.5) as i32;
                self.mem.set_f32(self.mem.u32(SELECT_DATA + i as u32 * 4) + 4, temp as f32 * 0.5);
            }
        }
        self.select_update_xy();
    }
}
