// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Vertices and triangles of a room, and their textures.

use crate::prelude::*;

pub const MAX_ROOM_COPY_VERTEX: u16 = 5000;
pub const MAX_ROOM_COPY_TRIANGLE: u32 = 5000;

impl Game {
    /// This function moves vertices and stuff around in an SRF file
    pub fn room_srf_move(&mut self) {
        let mut rotate_matrix: [f32; 9] = [0.0; 9];

        // Move, Rotate, or Scale selected vertices...
        if self.render.selection_move == MOVE_MODE_ROTATE {
            // Build the rotation matrix...
            let mut x = self.mem.f32(SELECT_OFFSET_XYZ) - self.mem.f32(SELECT_CENTER_XYZ);
            let mut y = self.mem.f32(SELECT_OFFSET_XYZ + 4) - self.mem.f32(SELECT_CENTER_XYZ + 4);
            let z: f32 = 0.0;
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

                // Rotation in XY plane (top)
                rotate_matrix[0] = y;
                rotate_matrix[3] = x;
                rotate_matrix[1] = -x;
                rotate_matrix[4] = y;
            } else {
                return;
            }
        }

        for index in 0..self.room.room_select_num {
            let mut x: f32 = 0.0;
            let mut y: f32 = 0.0;
            let mut z: f32 = 0.0;
            if self.room.room_select_axes[index as usize] > 0 {
                x = self.mem.f32(ROOM_SELECT_XYZ + index as u32 * 12);
            }
            if self.room.room_select_axes[index as usize] > 1 {
                y = self.mem.f32(ROOM_SELECT_XYZ + index as u32 * 12 + 4);
            }
            if self.room.room_select_axes[index as usize] > 2 {
                z = self.mem.f32(ROOM_SELECT_XYZ + index as u32 * 12 + 8);
            }

            if self.render.selection_move == MOVE_MODE_MOVE {
                // Translation
                x += self.mem.f32(SELECT_OFFSET_XYZ) - self.mem.f32(SELECT_CENTER_XYZ);
                y += self.mem.f32(SELECT_OFFSET_XYZ + 4) - self.mem.f32(SELECT_CENTER_XYZ + 4);
                z += self.mem.f32(SELECT_OFFSET_XYZ + 8) - self.mem.f32(SELECT_CENTER_XYZ + 8);
            } else if self.render.selection_move == MOVE_MODE_SCALE {
                // Scaling
                x = (x - self.mem.f32(SELECT_CENTER_XYZ))
                    * (1.0 + 0.05 * (self.mem.f32(SELECT_OFFSET_XYZ) - self.mem.f32(SELECT_CENTER_XYZ)))
                    + self.mem.f32(SELECT_CENTER_XYZ);
                y = (y - self.mem.f32(SELECT_CENTER_XYZ + 4))
                    * (1.0 + 0.05 * (self.mem.f32(SELECT_OFFSET_XYZ + 4) - self.mem.f32(SELECT_CENTER_XYZ + 4)))
                    + self.mem.f32(SELECT_CENTER_XYZ + 4);
                z = (z - self.mem.f32(SELECT_CENTER_XYZ + 8))
                    * (1.0 + 0.05 * (self.mem.f32(SELECT_OFFSET_XYZ + 8) - self.mem.f32(SELECT_CENTER_XYZ + 8)))
                    + self.mem.f32(SELECT_CENTER_XYZ + 8);
            } else if self.render.selection_move == MOVE_MODE_ROTATE {
                // Rotation
                x -= self.mem.f32(SELECT_CENTER_XYZ);
                y -= self.mem.f32(SELECT_CENTER_XYZ + 4);
                z -= self.mem.f32(SELECT_CENTER_XYZ + 8);
                let tx = x * rotate_matrix[0] + y * rotate_matrix[3] + z * rotate_matrix[6];
                let ty = x * rotate_matrix[1] + y * rotate_matrix[4] + z * rotate_matrix[7];
                let tz = x * rotate_matrix[2] + y * rotate_matrix[5] + z * rotate_matrix[8];
                x = tx + self.mem.f32(SELECT_CENTER_XYZ);
                y = ty + self.mem.f32(SELECT_CENTER_XYZ + 4);
                z = tz + self.mem.f32(SELECT_CENTER_XYZ + 8);
            }

            // Bounds
            x = x.max(-100.0).min(100.0);
            y = y.max(-100.0).min(100.0);
            z = z.max(ROOM_PIT_LOW_LEVEL).min(-ROOM_PIT_LOW_LEVEL);

            // Save
            if self.room.room_select_axes[index as usize] > 0 {
                self.sdf_write_unsigned_short(
                    self.mem.u32(ROOM_SELECT_DATA + index as u32 * 4),
                    (x * 256.0) as i32 as i16 as u16,
                );
            }
            if self.room.room_select_axes[index as usize] > 1 {
                self.sdf_write_unsigned_short(
                    self.mem.u32(ROOM_SELECT_DATA + index as u32 * 4) + 2,
                    (y * 256.0) as i32 as i16 as u16,
                );
            }
            if self.room.room_select_axes[index as usize] > 2 {
                self.sdf_write_unsigned_short(
                    self.mem.u32(ROOM_SELECT_DATA + index as u32 * 4) + 4,
                    (z * 256.0) as i32 as i16 as u16,
                );
            }
        }
    }

    /// This function goes through all of the triangles in an SRF file, replacing any reference to the given vertex
    /// with another...  if vertex_was_deleted, then we need to shuffle back our references instead...
    pub fn room_srf_triangle_vertex_replace(
        &mut self,
        data: Ptr,
        vertex_to_replace: u16,
        vertex_to_use_instead: u16,
        vertex_was_deleted: bool,
    ) {
        let mut triangle_data = data + self.sdf_read_unsigned_int(data + SRF_TRIANGLE_OFFSET);
        for _texture in 0..MAX_ROOM_TEXTURE {
            let num_triangle = self.sdf_read_unsigned_short(triangle_data);
            triangle_data += 2;
            for _i in 0..num_triangle {
                // Make sure we don't get two of the same vertex...  Can't have a triangle from vertex 1->2->1...
                let mut skip_triangle = false;
                if !vertex_was_deleted {
                    for _j in 0..3u16 {
                        let vertex = self.sdf_read_unsigned_short(triangle_data);
                        if vertex == vertex_to_use_instead {
                            skip_triangle = true;
                        }
                        triangle_data += 4;
                    }
                    triangle_data -= 12;

                    if skip_triangle {
                        for _j in 0..3u16 {
                            triangle_data += 4;
                        }
                        triangle_data -= 12;
                    }
                }

                if skip_triangle {
                    // Should only happen if !vertex_was_deleted...
                    triangle_data += 12;
                } else {
                    for _j in 0..3u16 {
                        let vertex = self.sdf_read_unsigned_short(triangle_data);
                        if vertex_was_deleted {
                            // Shuffle back any higher value...
                            if vertex > vertex_to_replace {
                                self.sdf_write_unsigned_short(triangle_data, vertex - 1);
                            }
                        } else if vertex == vertex_to_replace {
                            // Exchange the old value for the new...
                            self.sdf_write_unsigned_short(triangle_data, vertex_to_use_instead);
                        }
                        triangle_data += 4;
                    }
                }
            }
        }
    }

    /// This function goes through all of the triangles in an SRF file, shufflin' back our
    /// references...
    pub fn room_srf_triangle_tex_vertex_replace(&mut self, data: Ptr, tex_vertex_to_replace: u16) {
        let mut triangle_data = data + self.sdf_read_unsigned_int(data + SRF_TRIANGLE_OFFSET);
        for _texture in 0..MAX_ROOM_TEXTURE {
            let num_triangle = self.sdf_read_unsigned_short(triangle_data);
            triangle_data += 2;
            for _i in 0..num_triangle {
                for _j in 0..3u16 {
                    triangle_data += 2;
                    let tex_vertex = self.sdf_read_unsigned_short(triangle_data);
                    // Shuffle back any higher value...
                    if tex_vertex > tex_vertex_to_replace {
                        self.sdf_write_unsigned_short(triangle_data, tex_vertex - 1);
                    }
                    triangle_data += 2;
                }
            }
        }
    }

    /// This function deletes a given triangle...  If all of the vertices are the same number it
    /// deletes any triangle connected to that vertex...  Returns TRUE if it deleted anything...
    pub fn room_srf_delete_triangle(&mut self, data: Ptr, vertex_a: u16, vertex_b: u16, vertex_c: u16) -> bool {
        let mut delete_okay = false;
        let delete_connected = vertex_a == vertex_b && vertex_b == vertex_c;
        let mut triangle_data = data + self.sdf_read_unsigned_int(data + SRF_TRIANGLE_OFFSET);
        for _texture in 0..MAX_ROOM_TEXTURE {
            let num_write = triangle_data;
            let mut num_triangle = self.sdf_read_unsigned_short(triangle_data);
            triangle_data += 2;
            let mut i: u16 = 0;
            while i < num_triangle {
                // Look for matching vertices in this triangle...
                let mut match_count: u8 = 0;
                for _j in 0..3u16 {
                    let vertex = self.sdf_read_unsigned_short(triangle_data);
                    if vertex == vertex_a || vertex == vertex_b || vertex == vertex_c {
                        match_count += 1;
                    }
                    triangle_data += 4;
                }

                if match_count == 3 || (match_count > 0 && delete_connected) {
                    // This triangle should be deleted...
                    triangle_data -= 12;
                    if self.sdf_insert_data(triangle_data, NULL, -12) {
                        // We deleted the triangle okay...
                        num_triangle -= 1;
                        self.sdf_write_unsigned_short(num_write, num_triangle);
                        delete_okay = true;
                        i -= 1;
                    } else {
                        // Had trouble with the delete...
                        triangle_data += 12;
                    }
                }
                i += 1;
            }
        }
        delete_okay
    }

    /// This function adds a new tex vertex to the srf file, returning TRUE if it worked...
    /// Also sets a global variable telling us the number of the new tex vertex...
    pub fn room_srf_add_tex_vertex(&mut self, data: Ptr, x: f32, y: f32) -> bool {
        let mut tex_vertex_data = data + self.sdf_read_unsigned_int(data + SRF_TEX_VERTEX_OFFSET);
        let mut num_tex_vertex = self.sdf_read_unsigned_short(tex_vertex_data);
        tex_vertex_data += 2;

        if num_tex_vertex < 65535 {
            tex_vertex_data += num_tex_vertex as u32 * 4;
            if self.sdf_insert_data(tex_vertex_data, NULL, 4) {
                // New vertex added successfully...  Now set the positions...
                let mut value = (x * 256.0) as i32 as i16;
                self.sdf_write_unsigned_short(tex_vertex_data, value as u16);
                value = (y * 256.0) as i32 as i16;
                self.sdf_write_unsigned_short(tex_vertex_data + 2, value as u16);
                self.room.global_new_tex_vertex = num_tex_vertex;
                num_tex_vertex += 1;
                tex_vertex_data = data + self.sdf_read_unsigned_int(data + SRF_TEX_VERTEX_OFFSET);
                self.sdf_write_unsigned_short(tex_vertex_data, num_tex_vertex);
                return true;
            }
        }
        false
    }

    /// This function deletes a tex vertex from an SRF file, and returns TRUE if it worked...
    /// TEX VERTEX MUST NOT BE USED BY ANY TRIANGLE!!!  Should only ever use this
    /// function as a helper to the clean-up function...
    pub fn room_srf_delete_tex_vertex(&mut self, data: Ptr, tex_vertex: u16) -> bool {
        let mut tex_vertex_data = data + self.sdf_read_unsigned_int(data + SRF_TEX_VERTEX_OFFSET);
        let mut num_tex_vertex = self.sdf_read_unsigned_short(tex_vertex_data);
        tex_vertex_data += 2;
        if tex_vertex < num_tex_vertex {
            tex_vertex_data += tex_vertex as u32 * 4;
            if self.sdf_insert_data(tex_vertex_data, NULL, -4) {
                // Tex vertex deleted successfully...
                num_tex_vertex -= 1;
                tex_vertex_data = data + self.sdf_read_unsigned_int(data + SRF_TEX_VERTEX_OFFSET);
                self.sdf_write_unsigned_short(tex_vertex_data, num_tex_vertex);

                // Need to scooch back any triangle references...
                self.room_srf_triangle_tex_vertex_replace(data, tex_vertex);
                return true;
            }
        }
        false
    }

    /// This function adds a new triangle to a room, under a given texture (MAX_ROOM_TEXTURE), and connected to three
    /// vertices (va, vb, vc)...  It also adds tex vertices and sets their positions according to tvaxy, tvbxy, tvcxy...
    /// 0.0, 0.0 if tv?xy is NULL...  Always tries to add 3 tex vertices...  Vertices should get autowelded later...
    /// Returns TRUE if it worked...
    pub fn room_srf_add_texture_triangle(
        &mut self,
        data: Ptr,
        texture: u8,
        va: u16,
        vb: u16,
        vc: u16,
        tvaxy: Ptr,
        tvbxy: Ptr,
        tvcxy: Ptr,
    ) -> bool {
        // Error check...
        if texture >= MAX_ROOM_TEXTURE as u8 {
            return false;
        }

        // Find our data...
        let vertex_data = data + self.sdf_read_unsigned_int(data + SRF_VERTEX_OFFSET);
        let num_vertex = self.sdf_read_unsigned_short(vertex_data);
        let mut triangle_data = data + self.sdf_read_unsigned_int(data + SRF_TRIANGLE_OFFSET);
        let mut num_triangle: u16;
        for _i in 0..texture as u16 {
            // Skip this texture-triangle set...
            num_triangle = self.sdf_read_unsigned_short(triangle_data);
            triangle_data += 2;
            triangle_data += num_triangle as u32 * 12;
        }
        num_triangle = self.sdf_read_unsigned_short(triangle_data);
        triangle_data += 2;

        // Make sure all of our vertices are valid...
        if va >= num_vertex || vb >= num_vertex || vc >= num_vertex {
            return false;
        }

        // Add tex vertices...
        let mut x: f32 = 0.0;
        let mut y: f32 = 0.0;
        if tvaxy != NULL {
            x = self.mem.f32(tvaxy);
            y = self.mem.f32(tvaxy + 4);
        }
        let tva: u16;
        if self.room_srf_add_tex_vertex(data, x, y) {
            tva = self.room.global_new_tex_vertex;
            triangle_data += 4;
        } else {
            return false;
        }
        // Add tex vertices...
        x = 0.0;
        y = 0.0;
        if tvbxy != NULL {
            x = self.mem.f32(tvbxy);
            y = self.mem.f32(tvbxy + 4);
        }
        let tvb: u16;
        if self.room_srf_add_tex_vertex(data, x, y) {
            tvb = self.room.global_new_tex_vertex;
            triangle_data += 4;
        } else {
            return false;
        }
        // Add tex vertices...
        x = 0.0;
        y = 0.0;
        if tvcxy != NULL {
            x = self.mem.f32(tvcxy);
            y = self.mem.f32(tvcxy + 4);
        }
        let tvc: u16;
        if self.room_srf_add_tex_vertex(data, x, y) {
            tvc = self.room.global_new_tex_vertex;
            triangle_data += 4;
        } else {
            return false;
        }

        // Add the triangle to the texture-triangle data...
        if num_triangle < 65535 && self.sdf_insert_data(triangle_data, NULL, 12) {
            // New triangle added successfully...  Now set the positions...
            self.sdf_write_unsigned_short(triangle_data, va);
            self.sdf_write_unsigned_short(triangle_data + 2, tva);
            self.sdf_write_unsigned_short(triangle_data + 4, vb);
            self.sdf_write_unsigned_short(triangle_data + 6, tvb);
            self.sdf_write_unsigned_short(triangle_data + 8, vc);
            self.sdf_write_unsigned_short(triangle_data + 10, tvc);
            num_triangle += 1;
            triangle_data -= 2;
            self.sdf_write_unsigned_short(triangle_data, num_triangle);
            return true;
        }
        false
    }

    /// This function replaces any non-floor triangle's tex vertex if it can find a lower number'd one that's in
    /// pretty much the same location...
    pub fn room_srf_autoweld_tex_vertices(&mut self, data: Ptr) {
        let mut tex_vertex_data = data + self.sdf_read_unsigned_int(data + SRF_TEX_VERTEX_OFFSET);
        tex_vertex_data += 2;
        let texture_data = data + self.sdf_read_unsigned_int(data + SRF_TEXTURE_OFFSET);
        let mut triangle_data = data + self.sdf_read_unsigned_int(data + SRF_TRIANGLE_OFFSET);
        let mut tex_vertex_xy: [i16; 2] = [0; 2];
        let mut other_tex_vertex_xy: [i16; 2] = [0; 2];

        // Go through each texture of the room...
        for i in 0..MAX_ROOM_TEXTURE {
            let num_triangle = self.sdf_read_unsigned_short(triangle_data);
            triangle_data += 2;
            let triangle_data_start = triangle_data;
            if self.mem[texture_data + i as u32] & ROOM_TEXTURE_FLAG_FLOORTEX != 0 {
                // Skip this texture, since floor autotexture function works pretty well...
                triangle_data += 12 * num_triangle as u32;
            } else {
                // Read through all of the triangle vertices in this texture...
                let num_triangle_vertex = num_triangle as u32 * 3;
                for j in 0..num_triangle_vertex {
                    let vertex = self.sdf_read_unsigned_short(triangle_data);
                    triangle_data += 2;
                    let tex_vertex = self.sdf_read_unsigned_short(triangle_data);
                    triangle_data += 2;
                    tex_vertex_xy[X] =
                        self.sdf_read_unsigned_short(tex_vertex_data + ((tex_vertex as u32) << 2)) as i16;
                    tex_vertex_xy[Y] =
                        self.sdf_read_unsigned_short(tex_vertex_data + ((tex_vertex as u32) << 2) + 2) as i16;

                    // Look for any triangles that share this vertex...
                    let mut other_triangle_data = triangle_data_start;
                    for _k in 0..j {
                        let other_vertex = self.sdf_read_unsigned_short(other_triangle_data);
                        other_triangle_data += 2;
                        if vertex == other_vertex {
                            // Found one...  Are tex vertices near one another?
                            let other_tex_vertex = self.sdf_read_unsigned_short(other_triangle_data);
                            other_tex_vertex_xy[X] =
                                self.sdf_read_unsigned_short(tex_vertex_data + ((other_tex_vertex as u32) << 2)) as i16;
                            other_tex_vertex_xy[Y] = self
                                .sdf_read_unsigned_short(tex_vertex_data + ((other_tex_vertex as u32) << 2) + 2)
                                as i16;
                            let mut disx = other_tex_vertex_xy[X] - tex_vertex_xy[X];
                            let mut disy = other_tex_vertex_xy[Y] - tex_vertex_xy[Y];
                            disx = disx.abs();
                            disy = disy.abs();
                            disx += disy;
                            if disx < 20 {
                                // We found one that's close enough to use...
                                self.sdf_write_unsigned_short(other_triangle_data, other_tex_vertex);
                            }
                        }
                        other_triangle_data += 2;
                    }
                }
            }
        }
    }

    /// This function deletes any unused tex vertex in an srf file...
    pub fn room_srf_clean_up_tex_vertices(&mut self, data: Ptr) {
        // Select all tex vertices...
        {
            self.room.room_select_num = 0;
        }
        let mut tex_vertex_data = data + self.sdf_read_unsigned_int(data + SRF_TEX_VERTEX_OFFSET);
        let num_tex_vertex = self.sdf_read_unsigned_short(tex_vertex_data);
        tex_vertex_data += 2;
        for i in 0..num_tex_vertex {
            self.room_select_add(i, tex_vertex_data, 2);
            tex_vertex_data += 4;
        }

        // Unselect any tex vertex that's used by any triangle...
        let mut triangle_data = data + self.sdf_read_unsigned_int(data + SRF_TRIANGLE_OFFSET);
        for _i in 0..MAX_ROOM_TEXTURE {
            // Read through this texture-triangle set...
            let num_triangle = self.sdf_read_unsigned_short(triangle_data);
            triangle_data += 2;
            for _j in 0..num_triangle {
                // For each tex vertex of the triangle...
                for _k in 0..3u16 {
                    triangle_data += 2;
                    let tex_vertex = self.sdf_read_unsigned_short(triangle_data);
                    triangle_data += 2;
                    // Unselect this tex vertex...
                    if self.room_select_inlist(tex_vertex) {
                        self.room_select_remove(self.room.room_select_index);
                    }
                }
            }
        }

        // Delete all tex vertices that are still selected (in reverse order)...
        let mut i = self.room.room_select_num;
        while i > 0 {
            i -= 1;
            self.room_srf_delete_tex_vertex(data, self.room.room_select_list[i as usize]);
        }
        {
            self.room.room_select_num = 0;
        }
    }

    /// This function returns the texture flags value for a given texture of an srf file...
    /// Can also be used to set the texture flag...
    pub fn room_srf_textureflags(&mut self, data: Ptr, mut texture: u8, set_flags: bool, new_flags: u8) -> u8 {
        texture &= MAX_ROOM_TEXTURE as u8 - 1;
        let texture_data = data + self.sdf_read_unsigned_int(data + SRF_TEXTURE_OFFSET);
        if set_flags {
            self.mem[texture_data + texture as u32] = new_flags;
        }
        self.mem[texture_data + texture as u32]
    }

    /// This function assigns all tex vertex locations in an srf file...  Well for
    /// texture layers that're flagged to autotexture anyway...  For texturing floor...
    pub fn room_srf_autotexture(&mut self, data: Ptr) {
        // First do our clean up...
        self.room_srf_autoweld_tex_vertices(data);
        self.room_srf_clean_up_tex_vertices(data);

        // Find the data blocks...
        let mut vertex_data = data + self.sdf_read_unsigned_int(data + SRF_VERTEX_OFFSET);
        vertex_data += 2;
        let mut tex_vertex_data = data + self.sdf_read_unsigned_int(data + SRF_TEX_VERTEX_OFFSET);
        tex_vertex_data += 2;
        let texture_data = data + self.sdf_read_unsigned_int(data + SRF_TEXTURE_OFFSET);

        // Go through each triangle...
        let mut triangle_data = data + self.sdf_read_unsigned_int(data + SRF_TRIANGLE_OFFSET);
        for i in 0..MAX_ROOM_TEXTURE {
            // Is this texture-triangle set flag'd as being floor?  Only autotexture floor...
            if self.mem[texture_data + i as u32] & ROOM_TEXTURE_FLAG_FLOORTEX != 0 {
                // Read through this texture-triangle set...
                let num_triangle = self.sdf_read_unsigned_short(triangle_data);
                triangle_data += 2;
                for _j in 0..num_triangle {
                    // For each vertex/tex vertex of the triangle...
                    for _k in 0..3u16 {
                        let vertex = self.sdf_read_unsigned_short(triangle_data);
                        triangle_data += 2;
                        let tex_vertex = self.sdf_read_unsigned_short(triangle_data);
                        triangle_data += 2;

                        // Floor mode...
                        let mut value =
                            (self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6) as i16 as i32 / 20) as u16;
                        self.sdf_write_unsigned_short(tex_vertex_data + tex_vertex as u32 * 4, value);
                        value = (self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6 + 2) as i16 as i32 / 20)
                            as u16;
                        self.sdf_write_unsigned_short(tex_vertex_data + tex_vertex as u32 * 4 + 2, value);
                    }
                }
            } else {
                // Skip over non-floor textures...
                let num_triangle = self.sdf_read_unsigned_short(triangle_data);
                triangle_data += 2;
                triangle_data += 12 * num_triangle as u32;
            }
        }
    }

    /// Finds the length of the wall that goes around the selected vertices, for the autotrim, and how
    /// much its texture has to be stretched to fit.
    pub fn room_autotrim_measure(&mut self) {
        self.room.autotrim_length = 0.0;
        self.room.autotrim_offset = 0.0;
        self.room.autotrim_scaling = WALL_TEXTURE_SCALE;
        let count = self.room.room_select_num as u32;
        if count > 1 {
            for i in 0..count {
                let (from, to) = (ROOM_SELECT_XYZ + i * 12, ROOM_SELECT_XYZ + (i + 1) % count * 12);
                let x = self.mem.f32(to) - self.mem.f32(from);
                let y = self.mem.f32(to + 4) - self.mem.f32(from + 4);
                self.room.autotrim_length += sqrt(x * x + y * y);
            }
            if self.room.autotrim_length > 0.0 {
                let repeats = self.room.autotrim_length * WALL_TEXTURE_SCALE;
                self.room.autotrim_scaling = repeats as i32 as f32 / repeats;
                self.room.autotrim_scaling *= WALL_TEXTURE_SCALE;
            }
        }
        self.mem.set_str(DEBUG_STRING, &format!("Autotrim length == {:.6}", self.room.autotrim_length));
    }

    /// This function assigns tex vertex locations in an srf file for the selected vertices...
    /// Selected vertices must be divided into three types (wall top, floor edge, wall other)...
    /// For texturing walls and transition area of floor...  Autotrim length should also be set
    /// prior to calling...
    pub fn room_srf_autotrim(&mut self, data: Ptr) {
        // Make sure we don't have too few vertices...
        if self.room.room_autotrim_select_count[0] < 2 || self.room.room_select_num < 3 {
            return;
        }

        // Find the data blocks...
        let mut tex_vertex_data = data + self.sdf_read_unsigned_int(data + SRF_TEX_VERTEX_OFFSET);
        tex_vertex_data += 2;
        let mut triangle_data = data + self.sdf_read_unsigned_int(data + SRF_TRIANGLE_OFFSET);
        let texture_data = data + self.sdf_read_unsigned_int(data + SRF_TEXTURE_OFFSET);
        let mut segment_start_xyz: [f32; 3] = [0.0; 3];

        // Find the length of the segment we're currently working on...
        segment_start_xyz[X] = self.mem.f32(ROOM_SELECT_XYZ);
        segment_start_xyz[Y] = self.mem.f32(ROOM_SELECT_XYZ + 4);
        segment_start_xyz[Z] = self.mem.f32(ROOM_SELECT_XYZ + 8);
        let mut segment_end_xyz: [f32; 3] = [0.0; 3];
        segment_end_xyz[X] = self.mem.f32(ROOM_SELECT_XYZ + 12);
        segment_end_xyz[Y] = self.mem.f32(ROOM_SELECT_XYZ + 12 + 4);
        segment_end_xyz[Z] = self.mem.f32(ROOM_SELECT_XYZ + 12 + 8);
        let mut x = segment_end_xyz[X] - segment_start_xyz[X];
        let mut y = segment_end_xyz[Y] - segment_start_xyz[Y];
        let segment_length = sqrt(x * x + y * y);
        let segment_scaling = segment_length * self.room.autotrim_scaling;
        let mut segment_normal_xy: [f32; 2] = [0.0; 2];
        segment_normal_xy[X] = 0.0;
        segment_normal_xy[Y] = 0.0;
        if segment_length > 0.0 {
            segment_normal_xy[X] = x / segment_length;
            segment_normal_xy[Y] = y / segment_length;
        }
        let mut tex_vertex: u16;
        let mut triangle_vertex_xyz: [Ptr; 3] = [NULL; 3];
        let mut triangle_vertex_group: [u8; 3] = [0; 3];

        // Go through each triangle...
        for i in 0..MAX_ROOM_TEXTURE {
            // Read through this texture-triangle set...
            if self.mem[texture_data + i as u32] & ROOM_TEXTURE_FLAG_FLOORTEX != 0 {
                // Don't autotrim floor textures...
                let num_triangle = self.sdf_read_unsigned_short(triangle_data);
                triangle_data += 2;
                triangle_data += 12 * num_triangle as u32;
            } else {
                let num_triangle = self.sdf_read_unsigned_short(triangle_data);
                triangle_data += 2;
                for _j in 0..num_triangle {
                    // Determine if all 3 vertices of triangle are selected...
                    let temp_data = triangle_data;
                    let mut triangle_selected = true;
                    let mut handle_as_floor_edge = false;
                    for k in 0..3u16 {
                        let vertex = self.sdf_read_unsigned_short(triangle_data);
                        triangle_data += 4;
                        if self.room_select_inlist(vertex) {
                            triangle_vertex_xyz[k as usize] = ROOM_SELECT_XYZ + self.room.room_select_index as u32 * 12;
                            // Remember which group each vertex is in...  0 wall top, 1 floor edge, 2 wall other...
                            triangle_vertex_group[k as usize] = 0;
                            if self.room.room_select_index >= self.room.room_autotrim_select_count[0] {
                                triangle_vertex_group[k as usize] += 1;
                            }
                            if self.room.room_select_index >= self.room.room_autotrim_select_count[1] {
                                triangle_vertex_group[k as usize] += 1;
                            }
                            if triangle_vertex_group[k as usize] == 1 {
                                handle_as_floor_edge = true;
                            }
                        } else {
                            triangle_selected = false;
                        }
                    }
                    if triangle_selected {
                        // All 3 vertices were selected, so now figger out XY coordinates for each vertex's
                        // corresponding tex vertex...
                        triangle_data = temp_data;
                        for k in 0..3u16 {
                            // !!!BAD!!!
                            // !!!BAD!!!
                            // !!!BAD!!!
                            // old way of doing without adding tex vertices...
                            // !!!BAD!!!
                            // !!!BAD!!!
                            // !!!BAD!!!
                            // !!!BAD!!!
                            // !!!BAD!!!
                            // !!!BAD!!!
                            // Add a new tex vertex for each point of the triangle...
                            triangle_data += 2;
                            if self.room_srf_add_tex_vertex(data, 0.0, 0.0) {
                                // Remember the new tex vertex...
                                tex_vertex = self.room.global_new_tex_vertex;
                                // Change pointer to reflect data insertion (tex_vertex_data should be < triangle_data)...
                                triangle_data += 4;
                                self.sdf_write_unsigned_short(triangle_data, tex_vertex);
                            } else {
                                // Couldn't add for some reason...
                                tex_vertex = self.sdf_read_unsigned_short(triangle_data);
                            }
                            triangle_data += 2;

                            // Now figger out the X position based on distance over segment (plus offset)...
                            x = self.mem.f32(triangle_vertex_xyz[k as usize]) - segment_start_xyz[X];
                            y = self.mem.f32(triangle_vertex_xyz[k as usize] + 4) - segment_start_xyz[Y];
                            let mut z = x * segment_normal_xy[X] + y * segment_normal_xy[Y];
                            let distance = z * self.room.autotrim_scaling + self.room.autotrim_offset;
                            z *= (segment_end_xyz[Z] - segment_start_xyz[Z]) / segment_length;
                            z += segment_start_xyz[Z];
                            let mut value = (distance * 256.0) as i32 as i16 as u16;
                            self.sdf_write_unsigned_short(tex_vertex_data + tex_vertex as u32 * 4, value);

                            // And figger out the Y position...
                            if handle_as_floor_edge {
                                //  ...based on vertex group...
                                value = 246;
                                if triangle_vertex_group[k as usize] == 1 {
                                    value = 10;
                                }
                            } else {
                                //  ...based on distance from top of wall...
                                value = ((z - self.mem.f32(triangle_vertex_xyz[k as usize] + 8))
                                    * WALL_TEXTURE_SCALE
                                    * 256.0) as i32 as i16 as u16;
                            }
                            self.sdf_write_unsigned_short(tex_vertex_data + tex_vertex as u32 * 4 + 2, value);
                        }
                    }
                }
            }
        }
        self.room.autotrim_offset += segment_scaling;
    }

    /// This function adds a new vertex to the srf file, returning TRUE if it worked...
    pub fn room_srf_add_vertex(&mut self, data: Ptr, x: f32, y: f32, z: f32, select_add: u8) -> bool {
        let mut vertex_data = data + self.sdf_read_unsigned_int(data + SRF_VERTEX_OFFSET);
        let mut num_vertex = self.sdf_read_unsigned_short(vertex_data);
        vertex_data += 2;

        if num_vertex < 65535 {
            vertex_data += num_vertex as u32 * 6;
            if self.sdf_insert_data(vertex_data, NULL, 6) {
                // New vertex added successfully...  Now set the positions...
                let mut value = (x * 256.0) as i32 as i16;
                self.sdf_write_unsigned_short(vertex_data, value as u16);
                value = (y * 256.0) as i32 as i16;
                self.sdf_write_unsigned_short(vertex_data + 2, value as u16);
                value = (z * 256.0) as i32 as i16;
                self.sdf_write_unsigned_short(vertex_data + 4, value as u16);
                if select_add != 0 {
                    self.room_select_add(num_vertex, vertex_data, 3);
                }
                num_vertex += 1;
                vertex_data = data + self.sdf_read_unsigned_int(data + SRF_VERTEX_OFFSET);
                self.sdf_write_unsigned_short(vertex_data, num_vertex);
                return true;
            }
        }
        false
    }

    /// This function deletes a vertex from an SRF file, and returns TRUE if it worked...
    pub fn room_srf_delete_vertex(&mut self, data: Ptr, vertex: u16) -> bool {
        // Delete any connected triangle...
        self.room_srf_delete_triangle(data, vertex, vertex, vertex);

        // Clear the wall chain if the given vertex is in it...
        self.room_srf_clear_exterior(data, vertex, false);

        // Now try to delete the vertex...
        let mut vertex_data = data + self.sdf_read_unsigned_int(data + SRF_VERTEX_OFFSET);
        let mut num_vertex = self.sdf_read_unsigned_short(vertex_data);
        vertex_data += 2;
        if vertex < num_vertex {
            vertex_data += vertex as u32 * 6;
            if self.sdf_insert_data(vertex_data, NULL, -6) {
                // Vertex deleted successfully...
                num_vertex -= 1;
                vertex_data = data + self.sdf_read_unsigned_int(data + SRF_VERTEX_OFFSET);
                self.sdf_write_unsigned_short(vertex_data, num_vertex);

                // Need to scooch back any triangle references...
                self.room_srf_triangle_vertex_replace(data, vertex, 0, true);
                return true;
            }
        }
        false
    }

    /// This function finds the best pairs of vertices within the selected group, and turns
    /// each pair into a single vertex.  Renumbers triangle associations to match.
    pub fn room_srf_weld_selected_vertices(&mut self, data: Ptr) {
        let stack = self.mem.enter();
        let distance_xyz = self.mem.alloca(12); // [f32; 3]

        // Need an even number of 'em
        if self.room.room_select_num & 1 != 0 {
            self.message_add(TEXT_ERROR_NEED_AN_EVEN, NULL, false);
            self.mem.leave(stack);
            return;
        }

        // Flag each of our selected vertices as having no partner...
        for i in 0..self.room.room_select_num {
            self.room.room_select_flag[i as usize] = MAX_VERTEX;
        }

        // Find a partner for each vertex
        for i in 0..self.room.room_select_num {
            // Does it have a partner yet?
            if self.room.room_select_flag[i as usize] == MAX_VERTEX {
                // Nope, so find one...
                let axes = self.room.room_select_axes[i as usize];
                let mut best_partner = MAX_VERTEX;
                let mut best_distance: f32 = 9999.9;
                let mut j = i + 1;
                while j < self.room.room_select_num {
                    // Can we pair it with this one?
                    if self.room.room_select_flag[j as usize] == MAX_VERTEX {
                        // Yup, so check how close they are...
                        self.mem.set_f32(distance_xyz, 0.0);
                        if axes > 0 {
                            self.mem.set_f32(
                                distance_xyz,
                                self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12)
                                    - self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12),
                            );
                        }
                        self.mem.set_f32(distance_xyz + 4, 0.0);
                        if axes > 1 {
                            self.mem.set_f32(
                                distance_xyz + 4,
                                self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 4)
                                    - self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4),
                            );
                        }
                        self.mem.set_f32(distance_xyz + 8, 0.0);
                        if axes > 2 {
                            self.mem.set_f32(
                                distance_xyz + 8,
                                self.mem.f32(ROOM_SELECT_XYZ + j as u32 * 12 + 8)
                                    - self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8),
                            );
                        }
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
                self.room.room_select_flag[i as usize] = best_partner;
                self.room.room_select_flag[best_partner as usize] = i;
                // Find the center of the points, and move both to that location
                self.mem.set_f32(
                    ROOM_SELECT_XYZ + i as u32 * 12,
                    (self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12)
                        + self.mem.f32(ROOM_SELECT_XYZ + best_partner as u32 * 12))
                        * 0.5,
                );
                self.mem.set_f32(
                    ROOM_SELECT_XYZ + i as u32 * 12 + 4,
                    (self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4)
                        + self.mem.f32(ROOM_SELECT_XYZ + best_partner as u32 * 12 + 4))
                        * 0.5,
                );
                self.mem.set_f32(
                    ROOM_SELECT_XYZ + i as u32 * 12 + 8,
                    (self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8)
                        + self.mem.f32(ROOM_SELECT_XYZ + best_partner as u32 * 12 + 8))
                        * 0.5,
                );
                self.mem
                    .set_f32(ROOM_SELECT_XYZ + best_partner as u32 * 12, self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12));
                self.mem.set_f32(
                    ROOM_SELECT_XYZ + best_partner as u32 * 12 + 4,
                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4),
                );
                self.mem.set_f32(
                    ROOM_SELECT_XYZ + best_partner as u32 * 12 + 8,
                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8),
                );
                if axes > 0 {
                    self.sdf_write_unsigned_short(
                        self.mem.u32(ROOM_SELECT_DATA + i as u32 * 4),
                        (self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12) * 256.0) as i32 as i16 as u16,
                    );
                    self.sdf_write_unsigned_short(
                        self.mem.u32(ROOM_SELECT_DATA + best_partner as u32 * 4),
                        (self.mem.f32(ROOM_SELECT_XYZ + best_partner as u32 * 12) * 256.0) as i32 as i16 as u16,
                    );
                }
                if axes > 1 {
                    self.sdf_write_unsigned_short(
                        self.mem.u32(ROOM_SELECT_DATA + i as u32 * 4) + 2,
                        (self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4) * 256.0) as i32 as i16 as u16,
                    );
                    self.sdf_write_unsigned_short(
                        self.mem.u32(ROOM_SELECT_DATA + best_partner as u32 * 4) + 2,
                        (self.mem.f32(ROOM_SELECT_XYZ + best_partner as u32 * 12 + 4) * 256.0) as i32 as i16 as u16,
                    );
                }
                if axes > 2 {
                    self.sdf_write_unsigned_short(
                        self.mem.u32(ROOM_SELECT_DATA + i as u32 * 4) + 4,
                        (self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8) * 256.0) as i32 as i16 as u16,
                    );
                    self.sdf_write_unsigned_short(
                        self.mem.u32(ROOM_SELECT_DATA + best_partner as u32 * 4) + 4,
                        (self.mem.f32(ROOM_SELECT_XYZ + best_partner as u32 * 12 + 8) * 256.0) as i32 as i16 as u16,
                    );
                }
            }
        }

        // Delete the higher vertex of each pair...  Do in weird order so it doesn't mess up...
        // Do with hacked in replacement thing...
        let mut i: u16 = 50000;
        while i > 0 {
            i -= 1;
            if self.room_select_inlist(i)
                && self.room.room_select_flag[self.room.room_select_index as usize] != MAX_VERTEX
            {
                // Delete the vertex, and replace any reference with one to its partner...
                // Flag its partner to not be deleted...
                let mut best_partner = self.room.room_select_flag[self.room.room_select_index as usize];
                self.room.room_select_flag[best_partner as usize] = MAX_VERTEX;
                best_partner = self.room.room_select_list[best_partner as usize];
                self.room_srf_triangle_vertex_replace(data, i, best_partner, false);
                self.room_srf_exterior_wall_vertex_replace(data, i, best_partner);
                self.room_srf_delete_vertex(data, i);
            }
        }
        {
            self.room.room_select_num = 0;
        }
        self.mem.leave(stack);
    }

    /// This function copies the selected vertices and any attached triangles into an internal
    /// copy buffer...
    pub fn room_srf_copy(&mut self, data: Ptr) {
        let mut vertex_xyz: [f32; 3] = [0.0; 3];

        if self.room.room_select_num > 0 && self.room.room_select_num < MAX_ROOM_COPY_VERTEX {
            let mut tex_vertex_data = data + self.sdf_read_unsigned_int(data + SRF_TEX_VERTEX_OFFSET);
            tex_vertex_data += 2;
            let mut triangle_data = data + self.sdf_read_unsigned_int(data + SRF_TRIANGLE_OFFSET);
            // Copy selected vertices into buffer...
            for i in 0..self.room.room_select_num {
                self.room.room_copy_vertex_original[i as usize] = self.room.room_select_list[i as usize];
                self.mem.set_f32(ROOM_COPY_VERTEX_XYZ + i as u32 * 12, self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12));
                self.mem.set_f32(
                    ROOM_COPY_VERTEX_XYZ + i as u32 * 12 + 4,
                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 4),
                );
                self.mem.set_f32(
                    ROOM_COPY_VERTEX_XYZ + i as u32 * 12 + 8,
                    self.mem.f32(ROOM_SELECT_XYZ + i as u32 * 12 + 8),
                );
            }
            self.room.num_room_copy_vertex = self.room.room_select_num as u32;
            // Copy selected tex triangles and related stuff into buffer...
            self.room.num_room_copy_triangle = 0;
            for i in 0..MAX_ROOM_TEXTURE {
                let num_triangle = self.sdf_read_unsigned_short(triangle_data);
                triangle_data += 2;
                for _j in 0..num_triangle {
                    let mut match_count: u8 = 0;
                    for _k in 0..3u16 {
                        let vertex = self.sdf_read_unsigned_short(triangle_data);
                        triangle_data += 4;
                        if self.room_select_inlist(vertex) {
                            match_count += 1;
                        }
                    }
                    if match_count == 3 && self.room.num_room_copy_triangle < MAX_ROOM_COPY_TRIANGLE {
                        // All 3 of this triangle's vertices are selected, so let's add it to our list...
                        triangle_data -= 12;
                        for k in 0..3u16 {
                            let vertex = self.sdf_read_unsigned_short(triangle_data);
                            triangle_data += 2;
                            let tex_vertex = self.sdf_read_unsigned_short(triangle_data);
                            triangle_data += 2;
                            {
                                vertex_xyz[X] = self.sdf_read_unsigned_short(tex_vertex_data + tex_vertex as u32 * 4)
                                    as i16 as f32
                                    * ONE_OVER_256;
                                vertex_xyz[Y] = self
                                    .sdf_read_unsigned_short(tex_vertex_data + tex_vertex as u32 * 4 + 2)
                                    as i16 as f32
                                    * ONE_OVER_256;
                                vertex_xyz[Z] = 0.0;
                            }
                            self.mem.set_u16(
                                ROOM_COPY_TRIANGLE_VERTEX + self.room.num_room_copy_triangle * 6 + k as u32 * 2,
                                vertex,
                            );
                            self.mem.set_f32(
                                ROOM_COPY_TRIANGLE_TEX_VERTEX_XY + self.room.num_room_copy_triangle * 24 + k as u32 * 8,
                                vertex_xyz[X],
                            );
                            self.mem.set_f32(
                                ROOM_COPY_TRIANGLE_TEX_VERTEX_XY
                                    + self.room.num_room_copy_triangle * 24
                                    + k as u32 * 8
                                    + 4,
                                vertex_xyz[Y],
                            );
                        }
                        self.room.room_copy_triangle_texture[self.room.num_room_copy_triangle as usize] = i;
                        self.room.num_room_copy_triangle += 1;
                    }
                }
            }
        }
    }

    /// This function pastes the stuff in the internal copy buffer back into the room...
    pub fn room_srf_paste(&mut self, data: Ptr) {
        // Error Check...
        let vertex_data = data + self.sdf_read_unsigned_int(data + SRF_VERTEX_OFFSET);
        let num_vertex_original = self.sdf_read_unsigned_short(vertex_data);
        let mut temp = num_vertex_original as u32;
        temp += self.room.num_room_copy_vertex;
        if temp > 65535 {
            return;
        }

        // Add all copied vertices back into room...
        {
            self.room.room_select_num = 0;
        }
        let mut worked: u8 = 0;
        for i in 0..self.room.num_room_copy_vertex as u16 {
            worked |= self.room_srf_add_vertex(
                data,
                self.mem.f32(ROOM_COPY_VERTEX_XYZ + i as u32 * 12),
                self.mem.f32(ROOM_COPY_VERTEX_XYZ + i as u32 * 12 + 4),
                self.mem.f32(ROOM_COPY_VERTEX_XYZ + i as u32 * 12 + 8),
                1,
            ) as u8;
        }
        let mut vertex: [u16; 3] = [0; 3];

        if worked != 0 {
            // Add all of the copied triangles back into room...
            for i in 0..self.room.num_room_copy_triangle as u16 {
                worked = 0;
                for j in 0..3u16 {
                    vertex[j as usize] = 0;
                    let mut k: u16 = 0;
                    while (k as u32) < self.room.num_room_copy_vertex {
                        if self.mem.u16(ROOM_COPY_TRIANGLE_VERTEX + i as u32 * 6 + j as u32 * 2)
                            == self.room.room_copy_vertex_original[k as usize]
                        {
                            vertex[j as usize] = k + num_vertex_original;
                            k = self.room.num_room_copy_vertex as u16;
                            worked += 1;
                        }
                        k += 1;
                    }
                }
                if worked == 3 {
                    self.room_srf_add_texture_triangle(
                        data,
                        self.room.room_copy_triangle_texture[i as usize] as u8,
                        vertex[0],
                        vertex[1],
                        vertex[2],
                        ROOM_COPY_TRIANGLE_TEX_VERTEX_XY + i as u32 * 24,
                        ROOM_COPY_TRIANGLE_TEX_VERTEX_XY + i as u32 * 24 + 8,
                        ROOM_COPY_TRIANGLE_TEX_VERTEX_XY + i as u32 * 24 + 16,
                    );
                }
            }
        }
    }
}
