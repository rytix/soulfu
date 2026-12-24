// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::prelude::*;

pub const EXTERIOR_VERTEX: u8 = 0;
pub const EXTERIOR_TEX_VERTEX: u8 = 1;
pub const EXTERIOR_TRIANGLE: u8 = 2;
pub const ROOM_CEILING_Z: f32 = 20.0;
pub const ROOM_CEILING_BUMP_Z: f32 = 18.0;
pub const ROOM_HEIGHTMAP_Z: f32 = 40.0;
pub const ROOM_HEIGHTMAP_SCALE: f32 = 0.00244140625; // ROOM_HEIGHTMAP_Z / 16384...  for the heightmap return function...
pub const ROOM_HEIGHTMAP_SIZE: i32 = 1024; // Heightmap is 2048x2048, 16 values per square foot
pub const ROOM_HEIGHTMAP_PRECISION: f32 = 4.0; // Each foot of room is sampled this many times (square for a square foot)
pub const ROOM_HEIGHTMAP_BIAS: f32 = 0.125; // Should be 0.5/precision...  Used to help out with rounding...
pub const ROOM_HEIGHTMAP_BORDER: i16 = 64; // Size of border on any side...
pub const ROOM_PIT_HIGH_LEVEL: f32 = -14.0;
pub const ROOM_PIT_HURT_LEVEL: f32 = -28.0;
pub const ROOM_PIT_LOW_LEVEL: f32 = -30.0;
pub const ONE_OVER_512: f32 = 0.001953125;
pub const ONE_OVER_256: f32 = 0.00390625;
pub const MAX_ROOM_TEXTURE: u16 = 32;
pub const WALL_TEXTURE_SCALE: f32 = 0.050; // Wall texture repeats every 20ft...
pub const MINIMUM_WALL_LENGTH: f32 = 0.2500; // Don't allow short walls...
pub const ROOM_WALL_FLAG_LOW_NORMAL_WALL: u8 = 0;
pub const ROOM_WALL_FLAG_LOW_NO_TRIM_WALL: u8 = 1;
pub const ROOM_WALL_FLAG_LOW_NO_WALL: u8 = 2;
pub const ROOM_WALL_FLAG_LOW_DOOR: u8 = 3;
pub const ROOM_WALL_FLAG_LOW_SHUTTER: u8 = 4;
pub const ROOM_WALL_FLAG_LOW_PASSAGE: u8 = 5;
pub const ROOM_WALL_FLAG_LOW_BOSS_DOOR: u8 = 6;
pub const ROOM_WALL_FLAG_LOW_CRACKED_DOOR: u8 = 7;
pub const ROOM_WALL_FLAG_LOW_SECRET_DOOR: u8 = 8;
pub const ROOM_TEXTURE_FLAG_NOLINE: u8 = 1;
pub const ROOM_TEXTURE_FLAG_NOHEIGHT: u8 = 2;
pub const ROOM_TEXTURE_FLAG_FLOORTEX: u8 = 4;
pub const ROOM_TEXTURE_FLAG_NODRAW: u8 = 8;
pub const ROOM_TEXTURE_FLAG_ALPHATRANS: u8 = 16;
pub const ROOM_TEXTURE_FLAG_NOSHADOW: u8 = 32;
pub const ROOM_TEXTURE_FLAG_PAPERDOLL: u8 = 64;
pub const ROOM_TEXTURE_FLAG_SMOOTH: u8 = 128;
pub const MAX_ROOM_WELDABLE_VERTEX: u16 = 128;
pub const ROOM_WELDABLE_DISTANCE_TOLERANCE: f32 = 100.0; // Square of actual distance tolerance...
pub const MAX_DDD_WELDABLE_VERTEX: u16 = 128;
pub const SCREEN_FORE_SCALE: f32 = -ZNEAR;
pub const ROOM_WORKMODE_VERTEX: u8 = 0;
pub const ROOM_WORKMODE_WAYPOINT: u8 = 1;
pub const ROOM_WORKMODE_BRIDGE: u8 = 2;
pub const ROOM_WORKMODE_OBJECT: u8 = 3;

pub struct RoomState {
    pub global_room_changed: bool,
    pub global_num_vertex: u16,
    pub global_num_tex_vertex: u16,
    pub global_num_triangle: u16,
    pub global_room_active_group: u16,
    pub room_weldable_vertex_list: [u16; 128],
    pub room_weldable_vertex_segment: [u16; 128],
    pub room_weldable_intersection_info: [[f32; 7]; 128],
    pub num_room_weldable_vertex: u16,
    pub ddd_vertex_translation: [u16; 128],
    pub ddd_vertex_percent: [f32; 128],
    pub plopping_bridge: bool,
    pub room_select_num: u16,
    pub room_select_list: [u16; 8192],
    pub room_select_index: u16,
    pub room_select_flag: [u16; 8192],
    pub room_select_axes: [u8; 8192],
    pub room_autotrim_select_count: [u16; 3],
    pub room_waypoint_traversed: [u8; 128],
    pub room_waypoint_initial: [u8; 128],
    pub room_waypoint_distance: [f32; 128],
    pub global_new_tex_vertex: u16,
    pub autotrim_length: f32,
    pub autotrim_offset: f32,
    pub autotrim_scaling: f32,
    pub global_room_active_object: u16,
    pub global_room_active_object_data: Ptr,
    pub num_room_copy_vertex: u32,
    pub num_room_copy_triangle: u32,
    pub room_copy_vertex_original: [u16; 5000],
    pub room_copy_triangle_texture: [u16; 5000],
    pub room_editor_texture: [u32; 32],
    /// = WATER_TYPE_WATER;
    pub room_water_type: u8,
    /// = 0;
    pub room_metal_box_item: u8,
    /// = -2.0f;
    pub room_water_level: f32,
}

impl Default for RoomState {
    fn default() -> Self {
        Self {
            global_room_changed: false,
            global_num_vertex: 0,
            global_num_tex_vertex: 0,
            global_num_triangle: 0,
            global_room_active_group: 0,
            room_weldable_vertex_list: [0; 128],
            room_weldable_vertex_segment: [0; 128],
            room_weldable_intersection_info: [[0.0; 7]; 128],
            num_room_weldable_vertex: 0,
            ddd_vertex_translation: [0; 128],
            ddd_vertex_percent: [0.0; 128],
            plopping_bridge: false,
            room_select_num: 0,
            room_select_list: [0; 8192],
            room_select_index: 0,
            room_select_flag: [0; 8192],
            room_select_axes: [0; 8192],
            room_autotrim_select_count: [0; 3],
            room_waypoint_traversed: [0; 128],
            room_waypoint_initial: [0; 128],
            room_waypoint_distance: [0.0; 128],
            global_new_tex_vertex: 0,
            autotrim_length: 0.0,
            autotrim_offset: 0.0,
            autotrim_scaling: WALL_TEXTURE_SCALE,
            global_room_active_object: 0,
            global_room_active_object_data: NULL,
            num_room_copy_vertex: 0,
            num_room_copy_triangle: 0,
            room_copy_vertex_original: [0; 5000],
            room_copy_triangle_texture: [0; 5000],
            room_editor_texture: [0; 32],
            room_water_type: WATER_TYPE_WATER,
            room_metal_box_item: 0,
            room_water_level: -2.0,
        }
    }
}

impl Game {
    /// This function clears the list of yet-to-be-welded vertices in the room...
    /// log_message("INFO:   Cleared room weldable list");
    pub fn room_weldable_vertex_clear(&mut self) {
        self.room.num_room_weldable_vertex = 0;
    }

    /// This function adds a vertex to the list of yet-to-be-welded vertices in the room...
    /// Segment tells us which wall segment it's in...
    pub fn room_weldable_vertex_add(&mut self, vertex: u16, segment: u16, intersection_info: Ptr) {
        if self.room.num_room_weldable_vertex < MAX_ROOM_WELDABLE_VERTEX {
            self.room.room_weldable_vertex_list[self.room.num_room_weldable_vertex as usize] = vertex;
            self.room.room_weldable_vertex_segment[self.room.num_room_weldable_vertex as usize] = segment;
            self.room.room_weldable_intersection_info[self.room.num_room_weldable_vertex as usize][0] =
                self.mem.f32(intersection_info); // Start x
            self.room.room_weldable_intersection_info[self.room.num_room_weldable_vertex as usize][1] =
                self.mem.f32(intersection_info + 4); // Start y
            self.room.room_weldable_intersection_info[self.room.num_room_weldable_vertex as usize][2] =
                self.mem.f32(intersection_info + 8); // Vector x
            self.room.room_weldable_intersection_info[self.room.num_room_weldable_vertex as usize][3] =
                self.mem.f32(intersection_info + 12); // Vector y
            self.room.room_weldable_intersection_info[self.room.num_room_weldable_vertex as usize][4] =
                self.mem.f32(intersection_info + 16); // Vertex x in model
            self.room.room_weldable_intersection_info[self.room.num_room_weldable_vertex as usize][5] =
                self.mem.f32(intersection_info + 20); // Vertex y in model
            self.room.room_weldable_intersection_info[self.room.num_room_weldable_vertex as usize][6] =
                self.mem.f32(intersection_info + 24); // Vertex z in model
            self.room.num_room_weldable_vertex += 1;
        }
    }

    /// This function removes a vertex from the list of yet-to-be-welded vertices in the room...
    pub fn room_weldable_vertex_remove(&mut self, vertex: u16) {
        let mut i: u16 = 0;
        while i < self.room.num_room_weldable_vertex {
            if self.room.room_weldable_vertex_list[i as usize] == vertex {
                // We found the one we're lookin' for...
                self.room.num_room_weldable_vertex -= 1;
                while i < self.room.num_room_weldable_vertex {
                    self.room.room_weldable_vertex_list[i as usize] =
                        self.room.room_weldable_vertex_list[i as usize + 1];
                    self.room.room_weldable_vertex_segment[i as usize] =
                        self.room.room_weldable_vertex_segment[i as usize + 1];
                    self.room.room_weldable_intersection_info[i as usize][0] =
                        self.room.room_weldable_intersection_info[i as usize + 1][0];
                    self.room.room_weldable_intersection_info[i as usize][1] =
                        self.room.room_weldable_intersection_info[i as usize + 1][1];
                    self.room.room_weldable_intersection_info[i as usize][2] =
                        self.room.room_weldable_intersection_info[i as usize + 1][2];
                    self.room.room_weldable_intersection_info[i as usize][3] =
                        self.room.room_weldable_intersection_info[i as usize + 1][3];
                    self.room.room_weldable_intersection_info[i as usize][4] =
                        self.room.room_weldable_intersection_info[i as usize + 1][4];
                    self.room.room_weldable_intersection_info[i as usize][5] =
                        self.room.room_weldable_intersection_info[i as usize + 1][5];
                    self.room.room_weldable_intersection_info[i as usize][6] =
                        self.room.room_weldable_intersection_info[i as usize + 1][6];
                    i += 1;
                }
            }
            i += 1;
        }
    }

    /// This function is a helper that handles a ddd plop into the room geometry...
    /// For pillars and stuff like that...
    /// Can add vertices, tex vertices, or triangles...
    /// Texture_list is a 4 value array telling which room texture to use for each model texture...
    /// Fore_xy is used to rotate the object...
    /// Function returns the next position for data to be written...
    pub fn room_ddd_plop_function(
        &mut self,
        function: u8,
        mut write: Ptr,
        ddd_file_start: Ptr,
        base_model: u8,
        texture_list: Ptr,
        position_xyz: Ptr,
        fore_xy: Ptr,
        pillar_stretch: bool,
    ) -> Ptr {
        // Read the DDD file to find our pointers and stuff...
        let mut ddd_file_data = ddd_file_start;
        let scale = self.sdf_read_unsigned_short(ddd_file_data) as f32 / DDD_SCALE_WEIGHT;
        ddd_file_data += 2;
        let flags = self.sdf_read_unsigned_short(ddd_file_data);
        ddd_file_data += 3;
        let num_base_model = self.mem[ddd_file_data];
        ddd_file_data += 7;
        if base_model >= num_base_model {
            return write;
        }
        if flags & DDD_EXTERNAL_BONE_FRAMES != 0 {
            // Skip weird stuff...
            ddd_file_data += 8;
        }
        let mut num_vertex: u16;
        let mut num_tex_vertex: u16;
        // Skip over base models that we're not using...
        for _i in 0..base_model as u16 {
            num_vertex = self.sdf_read_unsigned_short(ddd_file_data);
            ddd_file_data += 2;
            num_tex_vertex = self.sdf_read_unsigned_short(ddd_file_data);
            ddd_file_data += 2;
            let num_joint = self.sdf_read_unsigned_short(ddd_file_data);
            ddd_file_data += 2;
            let num_bone = self.sdf_read_unsigned_short(ddd_file_data);
            ddd_file_data += 2;
            ddd_file_data += 9 * num_vertex as u32;
            ddd_file_data += 4 * num_tex_vertex as u32;
            // Skip over the triangle lists...
            for _j in 0..MAX_DDD_TEXTURE {
                let mode = self.mem[ddd_file_data];
                ddd_file_data += 1;
                if mode != 0 {
                    ddd_file_data += 2;
                    let num_primitive = self.sdf_read_unsigned_short(ddd_file_data);
                    ddd_file_data += 2;
                    ddd_file_data += num_primitive as u32 * 12;
                }
            }
            ddd_file_data += num_joint as u32;
            ddd_file_data += 5 * num_bone as u32;
        }
        num_vertex = self.sdf_read_unsigned_short(ddd_file_data);
        ddd_file_data += 2;
        num_tex_vertex = self.sdf_read_unsigned_short(ddd_file_data);
        ddd_file_data += 6;
        // Important stuff should now be ready (ddd_file_data, num_vertex, num_tex_vertex)...
        // Handle the vertex add function...
        if function == EXTERIOR_VERTEX {
            // For each vertex of base model...
            for _i in 0..num_vertex {
                // Find location of vertex in room (translation & scaling and rotation & stuff)
                let mut x = self.sdf_read_unsigned_short(ddd_file_data) as i16 as f32 * scale;
                ddd_file_data += 2;
                let mut y = self.sdf_read_unsigned_short(ddd_file_data) as i16 as f32 * scale;
                ddd_file_data += 2;
                let mut z = self.sdf_read_unsigned_short(ddd_file_data) as i16 as f32 * scale;
                ddd_file_data += 5;
                let lighting_multiplier: u8 = 255;

                // Then do the rotation...
                {
                    let temp = self.mem.f32(fore_xy + 4) * x - -self.mem.f32(fore_xy) * y;
                    y = -self.mem.f32(fore_xy) * x + self.mem.f32(fore_xy + 4) * y;
                    x = temp;
                }

                // Offset translation...
                x += self.mem.f32(position_xyz);
                y += self.mem.f32(position_xyz + 4);
                if pillar_stretch && z > 8.0 {
                    // Do thing for pillars to make 'em reach ceiling...
                    z = z + ROOM_CEILING_Z - 16.0;
                } else {
                    // Normal z offset...
                    z += self.mem.f32(position_xyz + 8);
                }

                // Add the new vertex
                self.mem.set_f32(write, x);
                write += 4;
                self.mem.set_f32(write, y);
                write += 4;
                self.mem.set_f32(write, z);
                write += 4;
                self.mem.set_f32(write, 0.0);
                write += 4;
                self.mem.set_f32(write, 0.0);
                write += 4;
                self.mem.set_f32(write, 0.0);
                write += 4;
                self.mem[write] = lighting_multiplier;
                write += 1; // Lighting multiplier (for pits and random variety)
                self.mem[write] = lighting_multiplier;
                write += 1; // Final lighting value (generated every draw cycle)
                self.room.global_num_vertex += 1;
            }
        } else {
            // Skip the vertices of the DDD file...
            ddd_file_data += 9 * num_vertex as u32;
        }

        // Handle the tex vertex add function...
        if function == EXTERIOR_TEX_VERTEX {
            // For each tex vertex of base model
            for _i in 0..num_tex_vertex {
                // Figger the tex vertex position...  Position may be modified later by triangle adds...
                let x = self.sdf_read_unsigned_short(ddd_file_data) as i16 as f32 * ONE_OVER_256;
                ddd_file_data += 2;
                let y = self.sdf_read_unsigned_short(ddd_file_data) as i16 as f32 * ONE_OVER_256;
                ddd_file_data += 2;
                // Add a new tex vertex...
                self.mem.set_f32(write, x);
                write += 4;
                self.mem.set_f32(write, y);
                write += 4;
                self.mem.set_f32(write, 0.0);
                write += 4;
                self.mem.set_f32(write, 0.0);
                write += 4;
                self.mem.set_f32(write, 0.0);
                write += 4;
                self.mem[write] = 255;
                write += 1; // Lighting multiplier (for pits and random variety)
                self.mem[write] = 0;
                write += 1; // Final lighting value (generated every draw cycle)
                self.room.global_num_tex_vertex += 1;
            }
        } else {
            // Skip over the tex vertices in the DDD file...
            ddd_file_data += 4 * num_tex_vertex as u32;
        }

        // Handle the triangle add function...
        if function == EXTERIOR_TRIANGLE {
            // For each texture of base model
            for i in 0..MAX_DDD_TEXTURE {
                // Is texture on?
                let mode = self.mem[ddd_file_data];
                ddd_file_data += 1;
                if mode != 0 {
                    // Skip flags, skip alpha...
                    ddd_file_data += 2;

                    // For each triangle of texture...
                    let num_primitive = self.sdf_read_unsigned_short(ddd_file_data);
                    ddd_file_data += 2;
                    for _j in 0..num_primitive {
                        // Setup some of the room triangle data (old DDD stripper format)
                        self.mem.set_u16(write, 0);
                        write += 2; // 0  Number of neighboring triangles (never more than 8)
                        self.mem.set_u16(write, 65535);
                        write += 2; // 2  Neighbor 0
                        self.mem.set_u16(write, 65535);
                        write += 2; // 4  Neighbor 1
                        self.mem.set_u16(write, 65535);
                        write += 2; // 6  Neighbor 2
                        self.mem.set_u16(write, 65535);
                        write += 2; // 8  Neighbor 3
                        self.mem.set_u16(write, 65535);
                        write += 2; // 10  Neighbor 4
                        self.mem.set_u16(write, 65535);
                        write += 2; // 12  Neighbor 5
                        self.mem.set_u16(write, 65535);
                        write += 2; // 14  Neighbor 6
                        self.mem.set_u16(write, 65535);
                        write += 2; // 16  Neighbor 7

                        // For each point in triangle...
                        for _k in 0..3u16 {
                            // Read the vertex and the tex vertex from the ddd file...
                            let new_vertex = self.sdf_read_unsigned_short(ddd_file_data) + self.room.global_num_vertex;
                            ddd_file_data += 2;
                            let new_tex_vertex =
                                self.sdf_read_unsigned_short(ddd_file_data) + self.room.global_num_tex_vertex;
                            ddd_file_data += 2;
                            // Add info to room triangle data (not in strips at this point)
                            self.mem.set_u16(write, new_vertex); // 18, 20, 22  Vertex 0, 1, 2
                            self.mem.set_u16(write + 6, new_tex_vertex); // 24, 26, 28  Tex Vertex 0, 1, 2
                            write += 2;
                        }

                        // Finish writing this triangle...
                        write += 6;
                        self.mem[write] = self.mem[texture_list + i as u32];
                        write += 1; // 30  Texture to use for triangle
                        self.mem[write] = 0;
                        write += 1; // 31  Triangle used somewhere
                        self.room.global_num_triangle += 1;
                    }
                }
            }
            // Accumulate our number of vertices/tex vertices (triangle adds need to simulate vertex/tex vertex adds too...)
            self.room.global_num_vertex += num_vertex;
            self.room.global_num_tex_vertex += num_tex_vertex;
        }
        write
    }

    /// This is a wrapper for plopping all of the room's DDD models into it's geometry...
    /// Handles pillars at wall intersection points and DDD's in the object group info...
    /// Data is the start of the uncompressed room data...
    pub fn room_plop_all_function(
        &mut self,
        function: u8,
        mut write: Ptr,
        _data: Ptr,
        srf_file: Ptr,
        _ddd_wall_door_file: Ptr,
        mut object_group: u16,
        rotation: u16,
    ) -> Ptr {
        let stack = self.mem.enter();
        let vertex_xyz = self.mem.alloca(12); // [f32; 3]
        let distance_xyz = self.mem.alloca(12); // [f32; 3]
        let texture_list = self.mem.alloca(4); // [u8; 4]

        // Find our pointers...

        //    // Build the texture list...
        //    // Do all the wall pillars...
        // Now plop all of the DDD objects in the object group...
        // Find the rotation info...
        let x: f32 = 0.0;
        let y: f32 = 0.0;
        let z: f32 = 0.0;
        let mut angle = rotation as f32 * (2.0 * PI / 65536.0);
        let sine = sin(angle);
        let cosine = cos(angle);

        // Read the object group data...
        let mut object_group_data = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_OBJECT_GROUP_OFFSET);
        let num_group = self.sdf_read_unsigned_short(object_group_data);
        object_group_data += 2;
        let mut num_object: u16;
        let mut temp_xyz: [f32; 3] = [0.0; 3];
        if num_group > 0 {
            // Make sure the object group is valid...
            object_group %= num_group;

            // Skip through data to get to the current group...
            for _i in 0..object_group {
                num_object = self.sdf_read_unsigned_short(object_group_data);
                object_group_data += 2;
                object_group_data += 22 * num_object as u32;
            }

            // Go through each object lookin' for .DDD's...
            num_object = self.sdf_read_unsigned_short(object_group_data);
            object_group_data += 2;
            for _i in 0..num_object {
                // Make sure we've got a null terminated string for the filename...
                self.mem[object_group_data + 12] = 0;
                let length = self.mem.strlen(object_group_data) as u16;
                if length > 4 {
                    // Is it a .DDD file?
                    if self.mem[object_group_data + (length as u32 - 1)] == b'D'
                        && self.mem[object_group_data + (length as u32 - 2)] == b'D'
                        && self.mem[object_group_data + (length as u32 - 3)] == b'D'
                        && self.mem[object_group_data + (length as u32 - 4)] == b'.'
                    {
                        // Find the spawn coordinates...
                        {
                            temp_xyz[X] =
                                self.sdf_read_unsigned_short(object_group_data + 16) as i16 as f32 * ONE_OVER_256;
                            temp_xyz[Y] =
                                self.sdf_read_unsigned_short(object_group_data + 18) as i16 as f32 * ONE_OVER_256;
                            temp_xyz[Z] =
                                self.sdf_read_unsigned_short(object_group_data + 20) as i16 as f32 * ONE_OVER_256;
                            self.mem.set_f32(vertex_xyz, cosine * temp_xyz[X] - sine * temp_xyz[Y] + x);
                            self.mem.set_f32(vertex_xyz + 4, sine * temp_xyz[X] + cosine * temp_xyz[Y] + y);
                            self.mem.set_f32(vertex_xyz + 8, temp_xyz[Z] + z);
                        }

                        // Find the file...
                        self.mem[object_group_data + (length as u32 - 4)] = 0;
                        let mut model_data = self.sdf_find_filetype(object_group_data, SDF_FILE_IS_DDD);
                        self.mem[object_group_data + (length as u32 - 4)] = b'.';
                        if model_data != NULL {
                            model_data = self.sdf_index_get_data(model_data);
                            // Build the texture list...
                            self.mem[texture_list] = 16 + (self.mem[object_group_data + 13] >> 4);
                            self.mem[texture_list + 1] = 16 + (self.mem[object_group_data + 13] & 15);
                            self.mem[texture_list + 2] = 16 + (self.mem[object_group_data + 14] >> 4);
                            self.mem[texture_list + 3] = 16 + (self.mem[object_group_data + 14] & 15);
                            angle = (rotation + ((self.mem[object_group_data + 15] as u16) << 8)) as f32
                                * (2.0 * PI / 65536.0);
                            self.mem.set_f32(distance_xyz, -sin(angle));
                            self.mem.set_f32(distance_xyz + 4, cos(angle));
                            write = self.room_ddd_plop_function(
                                function,
                                write,
                                model_data,
                                0,
                                texture_list,
                                vertex_xyz,
                                distance_xyz,
                                false,
                            );
                        }
                    }
                }
                object_group_data += 22;
            }
        }

        // Get back to the main decompression stuff...
        self.mem.leave(stack);
        write
    }

    /// This function is a helper that handles a wall segment between two specific vertices...
    /// Can add vertices, tex vertices, or triangles...  Must have setup weldable data
    /// (read through DDD file) before calling...
    /// Function returns the next position for data to be written...
    pub fn room_wall_segment_function(
        &mut self,
        function: u8,
        srf_file: Ptr,
        mut write: Ptr,
        vertex_data: Ptr,
        tex_vertex_data: Ptr,
        segment: u16,
        num_segment: u16,
        vertex: u16,
        last_vertex: u16,
        ddd_wall_door_file: Ptr,
        base_model: u8,
        wall_texture_offset: f32,
        wall_texture_scale: f32,
        rotation: u16,
    ) -> Ptr {
        let stack = self.mem.enter();
        let vector_xyz = self.mem.alloca(12); // [f32; 3]
        let normal_xyz = self.mem.alloca(12); // [f32; 3]
        let distance_xyz = self.mem.alloca(12); // [f32; 3]
        let intersection_info = self.mem.alloca(28); // [f32; 7]

        let angle = rotation as f32 * (-2.0 * PI / 65536.0);
        let sine = sin(angle);
        let cosine = cos(angle);

        // Do some error checks...
        let read = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_VERTEX_OFFSET);
        let mut num_vertex = self.sdf_read_unsigned_short(read);
        if vertex >= num_vertex || last_vertex >= num_vertex {
            log!(
                "ERROR:    Room_wall_segment_function():  Invalid vertex or last vertex ({} or {}) (num vertex is {})",
                vertex,
                last_vertex,
                num_vertex
            );
            self.mem.leave(stack);
            return write;
        }
        let mut vertex_xyz: [f32; 3] = [0.0; 3];

        // Find the positions of the two vertices that the segment lies between...
        vertex_xyz[X] = self.mem.f32(vertex_data + 26 * vertex as u32);
        vertex_xyz[Y] = self.mem.f32(vertex_data + 26 * vertex as u32 + 4);
        vertex_xyz[Z] = self.mem.f32(vertex_data + 26 * vertex as u32 + 8);
        let mut last_vertex_xyz: [f32; 3] = [0.0; 3];
        last_vertex_xyz[X] = self.mem.f32(vertex_data + 26 * last_vertex as u32);
        last_vertex_xyz[Y] = self.mem.f32(vertex_data + 26 * last_vertex as u32 + 4);
        last_vertex_xyz[Z] = self.mem.f32(vertex_data + 26 * last_vertex as u32 + 8);
        // Find the vector from the last vertex to the current one...
        self.mem.set_f32(vector_xyz, vertex_xyz[X] - last_vertex_xyz[X]);
        self.mem.set_f32(vector_xyz + 4, vertex_xyz[Y] - last_vertex_xyz[Y]);
        self.mem.set_f32(vector_xyz + 8, 0.0);
        let segment_length = self.vector_length(vector_xyz);
        if segment_length < MINIMUM_WALL_LENGTH {
            self.mem.leave(stack);
            return write;
        }
        self.mem.set_f32(vector_xyz + 8, vertex_xyz[Z] - last_vertex_xyz[Z]);
        // Find the normal to that vector (wall segment)...
        self.mem.set_f32(distance_xyz, 0.0);
        self.mem.set_f32(distance_xyz + 4, 0.0);
        self.mem.set_f32(distance_xyz + 8, 1.0);
        self.cross_product(vector_xyz, distance_xyz, normal_xyz);
        let mut distance = self.vector_length(normal_xyz);
        if distance > 0.0001 {
            self.mem.set_f32(normal_xyz, self.mem.f32(normal_xyz) / distance);
            self.mem.set_f32(normal_xyz + 4, self.mem.f32(normal_xyz + 4) / distance);
        }

        // And scale the vector by 1/32...  (because wall DDD's are 32ft long...)
        self.mem.set_f32(vector_xyz, self.mem.f32(vector_xyz) * 0.03125); // 0.0625f;
        self.mem.set_f32(vector_xyz + 4, self.mem.f32(vector_xyz + 4) * 0.03125); // 0.0625f;
        self.mem.set_f32(vector_xyz + 8, self.mem.f32(vector_xyz + 8) * 0.03125); // 0.0625f;
                                                                                  // LOLO
                                                                                  // Read the DDD File header, looking for the desired base model...
        let mut ddd_file_data = ddd_wall_door_file;
        let scale = self.sdf_read_unsigned_short(ddd_file_data) as f32 / DDD_SCALE_WEIGHT;
        ddd_file_data += 2;
        let mut flags = self.sdf_read_unsigned_short(ddd_file_data);
        ddd_file_data += 3;
        let num_base_model = self.mem[ddd_file_data];
        ddd_file_data += 7;
        if base_model >= num_base_model {
            log!("ERROR:    Room_wall_segment_function():  Invalid base model ({})", base_model);
            self.mem.leave(stack);
            return write;
        }
        if flags & DDD_EXTERNAL_BONE_FRAMES != 0 {
            // Skip weird stuff...
            ddd_file_data += 8;
        }
        let mut num_tex_vertex: u16;
        // Skip over all the base models we don't care about...
        for _i in 0..base_model as u16 {
            num_vertex = self.sdf_read_unsigned_short(ddd_file_data);
            ddd_file_data += 2;
            num_tex_vertex = self.sdf_read_unsigned_short(ddd_file_data);
            ddd_file_data += 2;
            let num_joint = self.sdf_read_unsigned_short(ddd_file_data);
            ddd_file_data += 2;
            let num_bone = self.sdf_read_unsigned_short(ddd_file_data);
            ddd_file_data += 2;
            // Skip over the vertices
            ddd_file_data += num_vertex as u32 * 9;
            // Skip over the tex vertices...
            ddd_file_data += 4 * num_tex_vertex as u32;
            // Skip over the triangle lists...
            for _j in 0..MAX_DDD_TEXTURE {
                let texture_mode = self.mem[ddd_file_data];
                ddd_file_data += 1;
                if texture_mode != 0 {
                    ddd_file_data += 2;
                    let num_primitive = self.sdf_read_unsigned_short(ddd_file_data);
                    ddd_file_data += 2;
                    ddd_file_data += num_primitive as u32 * 12;
                }
            }
            // Skip over the joints...
            ddd_file_data += num_joint as u32;
            // Skip over the bones...
            ddd_file_data += 5 * num_bone as u32;
        }
        // Figger the pointers & counts for our desired base model...
        // ddd_file_data should be at the start of our desired base model...
        num_vertex = self.sdf_read_unsigned_short(ddd_file_data);
        ddd_file_data += 2;
        num_tex_vertex = self.sdf_read_unsigned_short(ddd_file_data);
        ddd_file_data += 6;
        // ddd_file_data should now be at the start of the ddd vertices...
        if num_vertex >= MAX_DDD_WELDABLE_VERTEX {
            log!(
                "ERROR:    Room_wall_segment_function():  Too many vertices ({}) in base model {}",
                num_vertex,
                base_model
            );
            self.mem.leave(stack);
            return write;
        }

        // Handle the vertex add function...  (Also do for triangle add, to generate correct vertex translation lists...  For DDD vertex # to room vertex #...)
        if function == EXTERIOR_VERTEX || function == EXTERIOR_TRIANGLE {
            // For each vertex of base model...
            for i in 0..num_vertex {
                // Find location of vertex in room (translation & scaling and rotation & stuff)
                let mut x = self.sdf_read_unsigned_short(ddd_file_data) as i16 as f32 * scale;
                ddd_file_data += 2;
                let mut y = self.sdf_read_unsigned_short(ddd_file_data) as i16 as f32 * scale;
                ddd_file_data += 2;
                let mut z = self.sdf_read_unsigned_short(ddd_file_data) as i16 as f32 * scale;
                ddd_file_data += 5;
                if x < -15.90 {
                    x = -16.0;
                }
                if x > 15.90 {
                    x = 16.0;
                }
                self.mem.set_f32(intersection_info + 16, x);
                self.mem.set_f32(intersection_info + 20, y);
                self.mem.set_f32(intersection_info + 24, z);
                let mut lighting_multiplier: u8 = 255;
                // Fade out room exits...
                if y < -3.0 {
                    let temp = 255.0 + (y + 3.0) * 32.0;
                    if temp > 0.0 {
                        lighting_multiplier = temp as i32 as u8;
                    } else {
                        lighting_multiplier = 0;
                    }
                }

                // Do special thing to keep the door size consistant despite length of wall segment...
                // Is the vertex in the middle area of the model (area used for door)?
                // LOLO
                if x > -8.10 && x < 8.10 {
                    // Yup it is...  Scale it so that it remains same size when scaled later on...
                    x *= 32.0 / segment_length; // 16.0f/segment_length;
                }

                // LOLO
                x += 16.0; // Should range from 0.0 to 32.0...     x+=8.0f;  // Should range from 0.0 to 16.0...
                           // LOLO
                let percent = x * 0.03125; // 0.0625f;  // Should range from 0.0 to 1.0...
                let inverse = 1.0 - percent;

                // Then do z skew and ceiling...
                if z > 15.90 {
                    // High vertices in wall become our ceiling vertices...
                    z = ROOM_CEILING_Z;
                } else {
                    // Other vertices are skewed according to the start and stop
                    // positions of the wall segment...
                    z += vertex_xyz[Z] * percent + last_vertex_xyz[Z] * inverse;
                }

                // Then use vector_xyz and normal_xyz to do the rotation & scaling...
                self.mem.set_f32(distance_xyz, x * self.mem.f32(vector_xyz) - y * self.mem.f32(normal_xyz));
                self.mem.set_f32(distance_xyz + 4, x * self.mem.f32(vector_xyz + 4) - y * self.mem.f32(normal_xyz + 4));
                x = self.mem.f32(distance_xyz) + last_vertex_xyz[X];
                y = self.mem.f32(distance_xyz + 4) + last_vertex_xyz[Y];

                // Write our intersection info while we're at it...  (Better than welding...  I hope...)
                self.mem.set_f32(intersection_info, x);
                self.mem.set_f32(intersection_info + 4, y);
                self.mem.set_f32(intersection_info + 8, self.mem.f32(vector_xyz));
                self.mem.set_f32(intersection_info + 12, self.mem.f32(vector_xyz + 4));
                // Save the percent for this vertex...
                let mut welded_vertex = false;
                if i < MAX_DDD_WELDABLE_VERTEX {
                    self.room.ddd_vertex_percent[i as usize] = percent;
                    // If DDD vertex is weldable
                    // LOLO
                    if self.mem.f32(intersection_info + 16) < -15.90 || self.mem.f32(intersection_info + 16) > 15.90 {
                        // Check every distance to every vertex in room weldable list for smallest distance
                        let mut best_distance = ROOM_WELDABLE_DISTANCE_TOLERANCE;
                        let mut best_vertex: u16 = 65535;
                        for j in 0..self.room.num_room_weldable_vertex {
                            // Match adjacent wall segments...
                            if self.room.room_weldable_vertex_segment[j as usize] as i32
                                == (segment as i32 + 1) % num_segment as i32
                                || (self.room.room_weldable_vertex_segment[j as usize] as i32 + 1) % num_segment as i32
                                    == segment as i32
                            {
                                // Check model tolerance distance...
                                self.mem.set_f32(
                                    distance_xyz,
                                    self.mem.f32(intersection_info + 16)
                                        + self.room.room_weldable_intersection_info[j as usize][4],
                                );
                                self.mem.set_f32(
                                    distance_xyz + 4,
                                    self.mem.f32(intersection_info + 20)
                                        - self.room.room_weldable_intersection_info[j as usize][5],
                                );
                                self.mem.set_f32(
                                    distance_xyz + 8,
                                    self.mem.f32(intersection_info + 24)
                                        - self.room.room_weldable_intersection_info[j as usize][6],
                                );
                                distance = self.mem.f32(distance_xyz) * self.mem.f32(distance_xyz)
                                    + self.mem.f32(distance_xyz + 4) * self.mem.f32(distance_xyz + 4)
                                    + self.mem.f32(distance_xyz + 8) * self.mem.f32(distance_xyz + 8);
                                if distance < 0.01 {
                                    // Check actual in-world distance...
                                    let weld_xyz =
                                        vertex_data + self.room.room_weldable_vertex_list[j as usize] as u32 * 26;
                                    self.mem.set_f32(distance_xyz, x - self.mem.f32(weld_xyz));
                                    self.mem.set_f32(distance_xyz + 4, y - self.mem.f32(weld_xyz + 4));
                                    self.mem.set_f32(distance_xyz + 8, z - self.mem.f32(weld_xyz + 8));
                                    distance = self.mem.f32(distance_xyz) * self.mem.f32(distance_xyz)
                                        + self.mem.f32(distance_xyz + 4) * self.mem.f32(distance_xyz + 4)
                                        + self.mem.f32(distance_xyz + 8) * self.mem.f32(distance_xyz + 8);
                                    if distance < best_distance {
                                        best_distance = distance;
                                        best_vertex = self.room.room_weldable_vertex_list[j as usize];
                                    }
                                }
                            }
                        }
                        // If we found a match...
                        if best_vertex < 65535 {
                            // Weld the vertex to the vertex we found
                            welded_vertex = true;

                            // Modify the position of the old vertex...
                            if function == EXTERIOR_VERTEX {
                                // Only if we're actually addin' vertices...
                                let weld_xyz = vertex_data + best_vertex as u32 * 26;
                                self.mem.set_f32(weld_xyz, (self.mem.f32(weld_xyz) + x) * 0.5);
                                self.mem.set_f32(weld_xyz + 4, (self.mem.f32(weld_xyz + 4) + y) * 0.5);
                                self.mem.set_f32(weld_xyz + 8, (self.mem.f32(weld_xyz + 8) + z) * 0.5);
                                // Weld_xyz[X] and Weld_xyz[Y] are only used if intersection routine fails...
                                // !!!BAD!!!
                                // !!!BAD!!! This only kinda worked...  Seems like it gets outta whack when room is rotated though, so I got rid of it...
                                // !!!BAD!!!
                                // !!!BAD!!!
                                // !!!BAD!!!
                                // !!!BAD!!!
                            }

                            // Remove room vertex from weldable list
                            self.room_weldable_vertex_remove(best_vertex);

                            // Vertex Translation Number is number of vertex we welded to...
                            // So triangles can say, "Oh, DDD vertex 0 is room vertex 23"...
                            self.room.ddd_vertex_translation[i as usize] = best_vertex;
                        }
                    }
                }
                // If we didn't weld vertex...
                if !welded_vertex {
                    // Remember the vertex translation number...
                    // So triangles can say, "Oh, DDD vertex 0 is room vertex 23"...
                    let new_vertex = self.room.global_num_vertex;
                    self.room.ddd_vertex_translation[i as usize] = new_vertex;

                    // Add the new vertex
                    if function == EXTERIOR_VERTEX {
                        // Only if we're actually addin' vertices...
                        // Position...
                        self.mem.set_f32(write, x);
                        write += 4;
                        self.mem.set_f32(write, y);
                        write += 4;
                        self.mem.set_f32(write, z);
                        write += 4;

                        // Normal...
                        self.mem.set_f32(write, 0.0);
                        write += 4;
                        self.mem.set_f32(write, 0.0);
                        write += 4;
                        self.mem.set_f32(write, 0.0);
                        write += 4;

                        // Lighting info...
                        self.mem[write] = lighting_multiplier;
                        write += 1; // Lighting multiplier (for pits and random variety)
                        self.mem[write] = lighting_multiplier;
                        write += 1; // Final lighting value (generated every draw cycle)
                    }
                    self.room.global_num_vertex += 1;

                    // If DDD vertex is weldable
                    // LOLO
                    if self.mem.f32(intersection_info + 16) < -15.90 || self.mem.f32(intersection_info + 16) > 15.90 {
                        // Add the new vertex to the room weldable list
                        self.room_weldable_vertex_add(new_vertex, segment, intersection_info);
                    }
                }
            }
        } else {
            // Skip the vertices of the DDD file...
            ddd_file_data += 9 * num_vertex as u32;
        }

        // Handle the tex vertex add function...
        if function == EXTERIOR_TEX_VERTEX {
            // For each tex vertex of base model
            for _i in 0..num_tex_vertex {
                // Figger the tex vertex position...  Position may be modified later by triangle adds...
                let x = self.sdf_read_unsigned_short(ddd_file_data) as i16 as f32 * ONE_OVER_256;
                ddd_file_data += 2;
                let y = self.sdf_read_unsigned_short(ddd_file_data) as i16 as f32 * ONE_OVER_256;
                ddd_file_data += 2;
                // Add a new tex vertex...
                // Position...
                self.mem.set_f32(write, x);
                write += 4;
                self.mem.set_f32(write, y);
                write += 4;

                // Normal...
                self.mem.set_f32(write, 0.0);
                write += 4;
                self.mem.set_f32(write, 0.0);
                write += 4;
                self.mem.set_f32(write, 0.0);
                write += 4;

                // Lighting info...
                self.mem[write] = 255;
                write += 1; // Lighting multiplier (for pits and random variety)
                self.mem[write] = 0;
                write += 1; // Final lighting value (generated every draw cycle)

                self.room.global_num_tex_vertex += 1;
            }
        } else {
            // Skip over the tex vertices in the DDD file...
            ddd_file_data += 4 * num_tex_vertex as u32;
        }

        // Handle the triangle add function...  Also assigns tex vertex locations based on DDD texture flags...
        if function == EXTERIOR_TRIANGLE {
            // For each texture of base model
            for i in 0..MAX_DDD_TEXTURE {
                // Is texture on?
                let mode = self.mem[ddd_file_data];
                ddd_file_data += 1;
                if mode != 0 {
                    // Read flags, skip alpha...
                    flags = self.mem[ddd_file_data] as u16;
                    ddd_file_data += 2;

                    // For each triangle of texture...
                    let num_primitive = self.sdf_read_unsigned_short(ddd_file_data);
                    ddd_file_data += 2;
                    for _j in 0..num_primitive {
                        // Setup some of the room triangle data (old DDD stripper format)
                        self.mem.set_u16(write, 0);
                        write += 2; // 0  Number of neighboring triangles (never more than 8)
                        self.mem.set_u16(write, 65535);
                        write += 2; // 2  Neighbor 0
                        self.mem.set_u16(write, 65535);
                        write += 2; // 4  Neighbor 1
                        self.mem.set_u16(write, 65535);
                        write += 2; // 6  Neighbor 2
                        self.mem.set_u16(write, 65535);
                        write += 2; // 8  Neighbor 3
                        self.mem.set_u16(write, 65535);
                        write += 2; // 10  Neighbor 4
                        self.mem.set_u16(write, 65535);
                        write += 2; // 12  Neighbor 5
                        self.mem.set_u16(write, 65535);
                        write += 2; // 14  Neighbor 6
                        self.mem.set_u16(write, 65535);
                        write += 2; // 16  Neighbor 7

                        // For each point in triangle...
                        for _k in 0..3u16 {
                            // Read the vertex and the tex vertex from the ddd file...
                            let old_vertex = self.sdf_read_unsigned_short(ddd_file_data);
                            ddd_file_data += 2;
                            let new_vertex = self.room.ddd_vertex_translation[old_vertex as usize];
                            let new_tex_vertex =
                                self.sdf_read_unsigned_short(ddd_file_data) + self.room.global_num_tex_vertex;
                            ddd_file_data += 2;
                            // Add info to room triangle data (not in strips at this point)
                            self.mem.set_u16(write, new_vertex); // 18, 20, 22  Vertex 0, 1, 2
                            self.mem.set_u16(write + 6, new_tex_vertex); // 24, 26, 28  Tex Vertex 0, 1, 2
                            write += 2;

                            // Set tex vertex position from actual in-room vertex position...
                            if flags & RENDER_LIGHT_FLAG as u16 != 0 {
                                // X tex vertex location should come from vertex's distance along wall...
                                self.mem.set_f32(
                                    tex_vertex_data + 22 * new_tex_vertex as u32,
                                    segment_length
                                        * self.room.ddd_vertex_percent
                                            [(old_vertex & (MAX_DDD_WELDABLE_VERTEX - 1)) as usize]
                                        * wall_texture_scale
                                        + wall_texture_offset,
                                );
                            }
                            if flags & RENDER_COLOR_FLAG as u16 != 0 {
                                // Y tex vertex location should come from z height of vertex...
                                self.mem.set_f32(
                                    tex_vertex_data + 22 * new_tex_vertex as u32 + 4,
                                    self.mem.f32(vertex_data + 26 * new_vertex as u32 + 8) * -WALL_TEXTURE_SCALE,
                                );
                            }
                            if flags & RENDER_NOCULL_FLAG as u16 != 0 {
                                // X and Y tex vertex location should come from xy location of vertex...  Like floor...
                                // X and Y tex vertex location should come from xy location of vertex...  Like floor...
                                let tx = self.mem.f32(vertex_data + 26 * new_vertex as u32) * WALL_TEXTURE_SCALE;
                                let ty = self.mem.f32(vertex_data + 26 * new_vertex as u32 + 4) * WALL_TEXTURE_SCALE;
                                self.mem.set_f32(tex_vertex_data + 22 * new_tex_vertex as u32, cosine * tx - sine * ty);
                                self.mem
                                    .set_f32(tex_vertex_data + 22 * new_tex_vertex as u32 + 4, sine * tx + cosine * ty);
                            }
                        }

                        // Finish writing this triangle...
                        write += 6;
                        let mut texture_to_use = i as u8;
                        // Funky thing for making lower level doors use Floor2...
                        if texture_to_use == 0 && vertex_xyz[Z] < -3.0 && last_vertex_xyz[Z] < -3.0 {
                            texture_to_use = 7;
                        }
                        if flags & RENDER_PAPER_FLAG as u16 != 0 {
                            texture_to_use = 28;
                        }
                        self.mem[write] = texture_to_use;
                        write += 1; // 30  Texture to use for triangle
                        self.mem[write] = 0;
                        write += 1; // 31  Triangle used somewhere
                        self.room.global_num_triangle += 1;
                    }
                }
            }
            // Accumulate our number of tex vertices (triangle adds need to simulate tex vertex adds too...)
            self.room.global_num_tex_vertex += num_tex_vertex;
        }
        self.mem.leave(stack);
        write
    }

    /// This function goes around all of the exterior walls of a room, doing a specific
    /// operation as it goes.  Adds vertices, tex_vertices, or triangles at the given
    /// write position, and also increments the global numbers accordingly...
    /// vertex_data is the start of the uncompressed vertex locations (not num)
    /// Door_wall_list should be 5 bytes telling us which walls are used by doors (or
    /// 255 if not used)...  If door_wall_list is NULL, all doors are made active...
    /// Function returns the next position for data to be written...
    pub fn room_exterior_wall_function(
        &mut self,
        function: u8,
        srf_file: Ptr,
        mut write: Ptr,
        vertex_data: Ptr,
        tex_vertex_data: Ptr,
        ddd_wall_door_file: Ptr,
        door_wall_list: Ptr,
        rotation: u16,
    ) -> Ptr {
        let stack = self.mem.enter();
        let distance_xyz = self.mem.alloca(12); // [f32; 3]

        // Clear the list of weldable vertices...
        self.room_weldable_vertex_clear();

        // Find the total perimeter length of the room...
        let mut perimeter: f32 = 0.1;
        let mut read = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_EXTERIOR_WALL_OFFSET);
        let mut num_exterior_wall = self.sdf_read_unsigned_short(read);
        read += 2;
        let mut vertex = self.sdf_read_unsigned_short(read + 3 * num_exterior_wall as u32 - 3);
        let mut distance: f32;
        for _i in 0..num_exterior_wall {
            let last_vertex = vertex;
            vertex = self.sdf_read_unsigned_short(read);
            read += 3;
            self.mem.set_f32(distance_xyz, self.mem.f32(vertex_data + 26 * vertex as u32));
            self.mem.set_f32(distance_xyz + 4, self.mem.f32(vertex_data + 26 * vertex as u32 + 4));
            self.mem.set_f32(
                distance_xyz,
                self.mem.f32(distance_xyz) - self.mem.f32(vertex_data + 26 * last_vertex as u32),
            );
            self.mem.set_f32(
                distance_xyz + 4,
                self.mem.f32(distance_xyz + 4) - self.mem.f32(vertex_data + 26 * last_vertex as u32 + 4),
            );
            self.mem.set_f32(distance_xyz + 8, 0.0);
            distance = self.vector_length(distance_xyz);
            perimeter += distance;
        }
        let mut walls_we_can_fit = (perimeter * WALL_TEXTURE_SCALE) as i32 as u16;
        walls_we_can_fit += 1;
        let wall_texture_scale = walls_we_can_fit as f32 / perimeter;

        // Go around each exterior wall segment, doing whatever we were told to do...
        distance = 0.0;
        read = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_EXTERIOR_WALL_OFFSET);
        num_exterior_wall = self.sdf_read_unsigned_short(read);
        read += 2;
        vertex = self.sdf_read_unsigned_short(read + 3 * num_exterior_wall as u32 - 3);
        let mut found_door: bool;
        for i in 0..num_exterior_wall {
            let last_vertex = vertex;
            vertex = self.sdf_read_unsigned_short(read);
            read += 2;
            let door_flags = self.mem[read];
            read += 1;

            let mut wall_texture_offset = walls_we_can_fit as f32 * (distance / perimeter);
            wall_texture_offset = wall_texture_offset - wall_texture_offset as i32 as u16 as f32;
            self.mem.set_f32(distance_xyz, self.mem.f32(vertex_data + 26 * vertex as u32));
            self.mem.set_f32(distance_xyz + 4, self.mem.f32(vertex_data + 26 * vertex as u32 + 4));
            self.mem.set_f32(
                distance_xyz,
                self.mem.f32(distance_xyz) - self.mem.f32(vertex_data + 26 * last_vertex as u32),
            );
            self.mem.set_f32(
                distance_xyz + 4,
                self.mem.f32(distance_xyz + 4) - self.mem.f32(vertex_data + 26 * last_vertex as u32 + 4),
            );
            self.mem.set_f32(distance_xyz + 8, 0.0);
            distance += self.vector_length(distance_xyz);

            // Check if this segment might be a door...
            if door_wall_list != NULL {
                found_door = false;
                for j in 0..5u16 {
                    if self.mem[door_wall_list + j as u32] as u16 == i {
                        found_door = true;
                    }
                }
            } else {
                found_door = true;
            }

            // Do the function for each segment...
            if door_flags & 15 > ROOM_WALL_FLAG_LOW_NO_WALL && found_door {
                // Make a door hole...
                if door_flags & 15 == ROOM_WALL_FLAG_LOW_SECRET_DOOR {
                    // Secret door wallset type...  Model 4...
                    write = self.room_wall_segment_function(
                        function,
                        srf_file,
                        write,
                        vertex_data,
                        tex_vertex_data,
                        i,
                        num_exterior_wall,
                        vertex,
                        last_vertex,
                        ddd_wall_door_file,
                        4,
                        wall_texture_offset,
                        wall_texture_scale,
                        rotation,
                    );
                } else {
                    // Normal door wallset type...  Model 3...
                    write = self.room_wall_segment_function(
                        function,
                        srf_file,
                        write,
                        vertex_data,
                        tex_vertex_data,
                        i,
                        num_exterior_wall,
                        vertex,
                        last_vertex,
                        ddd_wall_door_file,
                        3,
                        wall_texture_offset,
                        wall_texture_scale,
                        rotation,
                    );
                }
            } else {
                if door_flags & 15 == ROOM_WALL_FLAG_LOW_NO_WALL {
                    // No wall wallset type...  Model 2...
                    write = self.room_wall_segment_function(
                        function,
                        srf_file,
                        write,
                        vertex_data,
                        tex_vertex_data,
                        i,
                        num_exterior_wall,
                        vertex,
                        last_vertex,
                        ddd_wall_door_file,
                        2,
                        wall_texture_offset,
                        wall_texture_scale,
                        rotation,
                    );
                } else {
                    if door_flags & 15 == ROOM_WALL_FLAG_LOW_NO_TRIM_WALL {
                        // No trim wall wallset type...  Model 1...
                        write = self.room_wall_segment_function(
                            function,
                            srf_file,
                            write,
                            vertex_data,
                            tex_vertex_data,
                            i,
                            num_exterior_wall,
                            vertex,
                            last_vertex,
                            ddd_wall_door_file,
                            1,
                            wall_texture_offset,
                            wall_texture_scale,
                            rotation,
                        );
                    } else {
                        // Normal wall wallset type...  Model 0...
                        write = self.room_wall_segment_function(
                            function,
                            srf_file,
                            write,
                            vertex_data,
                            tex_vertex_data,
                            i,
                            num_exterior_wall,
                            vertex,
                            last_vertex,
                            ddd_wall_door_file,
                            0,
                            wall_texture_offset,
                            wall_texture_scale,
                            rotation,
                        );
                    }
                }
            }
        }
        self.mem.leave(stack);
        write
    }

    /// float room_heightmap_height(unsigned char* data, float fx, float fy)
    /// {
    /// //  This function returns the height of the room at the desired xy position...
    /// //      data is the start of the uncompressed room data...
    /// signed short x, y, z;
    /// signed short* heightmap_data;
    /// // Read the room header to find where our heightmap data is...
    /// heightmap_data = ((signed short*) (data + (*((unsigned int*) (data+SRF_HEIGHTMAP_OFFSET)))));
    /// // Offset into the heightmap...
    /// x = (((signed short) ((fx*ROOM_HEIGHTMAP_PRECISION) + (ROOM_HEIGHTMAP_SIZE>>1))) & (ROOM_HEIGHTMAP_SIZE-1));
    /// y = (((signed short) ((fy*ROOM_HEIGHTMAP_PRECISION) + (ROOM_HEIGHTMAP_SIZE>>1))) & (ROOM_HEIGHTMAP_SIZE-1));
    /// // Read the value...
    /// z = (*(heightmap_data+(y*ROOM_HEIGHTMAP_SIZE)+x));
    /// // Convert the value (signed short) into our final height value (float)
    /// return (z*ROOM_HEIGHTMAP_SCALE);
    /// }
    /// Wrapper for macro above...  So I can call in weird places...
    pub fn room_heightmap_height_slow(&self, data: Ptr, x: f32, y: f32) -> f32 {
        self.room_heightmap_height(data, x, y)
    }

    /// This function clears out the heightmap to all 32767 (very high)...
    pub fn room_heightmap_clear(&mut self, mut heightmap_data: Ptr) {
        for _y in 0..ROOM_HEIGHTMAP_SIZE as u16 {
            for _x in 0..ROOM_HEIGHTMAP_SIZE as u16 {
                self.mem.set_i16(heightmap_data, 32767);
                heightmap_data += 2;
            }
        }
    }

    /// This function draws a triangle into the heightmap, given three in-room vertex coordinates...
    /// Coordinates are converted into heightmap coordinates, then drawn with a z-buffer type
    /// thing (so only the highest value is in the final heightmap)...
    pub fn room_heightmap_triangle(&mut self, heightmap_data: Ptr, fa_xyz: Ptr, fb_xyz: Ptr, fc_xyz: Ptr) {
        // Sort the vertices by increasing y value...
        let mut a_order: u8 = 0;
        let mut b_order: u8 = 0;
        let mut c_order: u8 = 0;
        if self.mem.f32(fb_xyz + 4) < self.mem.f32(fa_xyz + 4) {
            a_order += 1;
        } else {
            b_order += 1;
        }
        if self.mem.f32(fc_xyz + 4) < self.mem.f32(fa_xyz + 4) {
            a_order += 1;
        } else {
            c_order += 1;
        }
        if self.mem.f32(fc_xyz + 4) < self.mem.f32(fb_xyz + 4) {
            b_order += 1;
        } else {
            c_order += 1;
        }
        let mut vertex_xyz: [[i16; 3]; 3] = [[0; 3]; 3];

        // Convert room coordinates into heightmap coordinates...
        vertex_xyz[a_order as usize][X] =
            (self.mem.f32(fa_xyz) * ROOM_HEIGHTMAP_PRECISION + (ROOM_HEIGHTMAP_SIZE >> 1) as f32) as i32 as i16;
        vertex_xyz[a_order as usize][Y] =
            (self.mem.f32(fa_xyz + 4) * ROOM_HEIGHTMAP_PRECISION + (ROOM_HEIGHTMAP_SIZE >> 1) as f32) as i32 as i16;
        vertex_xyz[a_order as usize][Z] = (self.mem.f32(fa_xyz + 8) * 16384.0 / ROOM_HEIGHTMAP_Z) as i32 as i16;
        vertex_xyz[b_order as usize][X] =
            (self.mem.f32(fb_xyz) * ROOM_HEIGHTMAP_PRECISION + (ROOM_HEIGHTMAP_SIZE >> 1) as f32) as i32 as i16;
        vertex_xyz[b_order as usize][Y] =
            (self.mem.f32(fb_xyz + 4) * ROOM_HEIGHTMAP_PRECISION + (ROOM_HEIGHTMAP_SIZE >> 1) as f32) as i32 as i16;
        vertex_xyz[b_order as usize][Z] = (self.mem.f32(fb_xyz + 8) * 16384.0 / ROOM_HEIGHTMAP_Z) as i32 as i16;
        vertex_xyz[c_order as usize][X] =
            (self.mem.f32(fc_xyz) * ROOM_HEIGHTMAP_PRECISION + (ROOM_HEIGHTMAP_SIZE >> 1) as f32) as i32 as i16;
        vertex_xyz[c_order as usize][Y] =
            (self.mem.f32(fc_xyz + 4) * ROOM_HEIGHTMAP_PRECISION + (ROOM_HEIGHTMAP_SIZE >> 1) as f32) as i32 as i16;
        vertex_xyz[c_order as usize][Z] = (self.mem.f32(fc_xyz + 8) * 16384.0 / ROOM_HEIGHTMAP_Z) as i32 as i16;

        // Draw the triangle in two sections...
        let mut y = vertex_xyz[0][Y];
        let full_size = vertex_xyz[2][Y] - vertex_xyz[0][Y];

        // First section...
        let mut section_size = vertex_xyz[1][Y] - vertex_xyz[0][Y];
        let mut x: i16;
        while y < vertex_xyz[1][Y] {
            if y > ROOM_HEIGHTMAP_BORDER && y < ROOM_HEIGHTMAP_SIZE as i16 - ROOM_HEIGHTMAP_BORDER - 1 {
                let mut left_x = ((y as i32 - vertex_xyz[0][Y] as i32)
                    * (vertex_xyz[1][X] as i32 - vertex_xyz[0][X] as i32)
                    / section_size as i32) as i16
                    + vertex_xyz[0][X];
                let mut right_x = ((y as i32 - vertex_xyz[0][Y] as i32)
                    * (vertex_xyz[2][X] as i32 - vertex_xyz[0][X] as i32)
                    / full_size as i32) as i16
                    + vertex_xyz[0][X];
                let mut left_z = ((y as i32 - vertex_xyz[0][Y] as i32)
                    * (vertex_xyz[1][Z] as i32 - vertex_xyz[0][Z] as i32)
                    / section_size as i32) as i16
                    + vertex_xyz[0][Z];
                let mut right_z = ((y as i32 - vertex_xyz[0][Y] as i32)
                    * (vertex_xyz[2][Z] as i32 - vertex_xyz[0][Z] as i32)
                    / full_size as i32) as i16
                    + vertex_xyz[0][Z];
                if right_x < left_x {
                    x = left_x;
                    left_x = right_x;
                    right_x = x;
                    std::mem::swap(&mut left_z, &mut right_z);
                }
                x = left_x;
                let x_size = right_x - left_x;
                let mut x_count: i16 = 0;
                let z_size = right_z - left_z;
                let mut read = heightmap_data + y as u32 * ROOM_HEIGHTMAP_SIZE as u32 * 2 + x as u32 * 2;
                while x < right_x {
                    if x > ROOM_HEIGHTMAP_BORDER && x < ROOM_HEIGHTMAP_SIZE as i16 - ROOM_HEIGHTMAP_BORDER - 1 {
                        let z = (x_count as i32 * z_size as i32 / x_size as i32) as i16 + left_z;
                        self.mem.set_i16(
                            read,
                            if z > self.mem.i16(read) || self.mem.i16(read) == 32767 { z } else { self.mem.i16(read) },
                        );
                    }
                    read += 2;
                    x += 1;
                    x_count += 1;
                }
                // Draw one extra to help fill in gaps...
                self.mem.set_i16(
                    read,
                    if right_z > self.mem.i16(read) || self.mem.i16(read) == 32767 {
                        right_z
                    } else {
                        self.mem.i16(read)
                    },
                );
            }
            y += 1;
        }

        // Second section...
        section_size = vertex_xyz[2][Y] - vertex_xyz[1][Y];
        while y < vertex_xyz[2][Y] {
            if y > ROOM_HEIGHTMAP_BORDER && y < ROOM_HEIGHTMAP_SIZE as i16 - ROOM_HEIGHTMAP_BORDER - 1 {
                let mut left_x = ((y as i32 - vertex_xyz[1][Y] as i32)
                    * (vertex_xyz[2][X] as i32 - vertex_xyz[1][X] as i32)
                    / section_size as i32) as i16
                    + vertex_xyz[1][X];
                let mut right_x = ((y as i32 - vertex_xyz[0][Y] as i32)
                    * (vertex_xyz[2][X] as i32 - vertex_xyz[0][X] as i32)
                    / full_size as i32) as i16
                    + vertex_xyz[0][X];
                let mut left_z = ((y as i32 - vertex_xyz[1][Y] as i32)
                    * (vertex_xyz[2][Z] as i32 - vertex_xyz[1][Z] as i32)
                    / section_size as i32) as i16
                    + vertex_xyz[1][Z];
                let mut right_z = ((y as i32 - vertex_xyz[0][Y] as i32)
                    * (vertex_xyz[2][Z] as i32 - vertex_xyz[0][Z] as i32)
                    / full_size as i32) as i16
                    + vertex_xyz[0][Z];
                if right_x < left_x {
                    x = left_x;
                    left_x = right_x;
                    right_x = x;
                    std::mem::swap(&mut left_z, &mut right_z);
                }
                x = left_x;
                let x_size = right_x - left_x;
                let mut x_count: i16 = 0;
                let z_size = right_z - left_z;
                let mut read = heightmap_data + y as u32 * ROOM_HEIGHTMAP_SIZE as u32 * 2 + x as u32 * 2;
                while x < right_x {
                    if x > ROOM_HEIGHTMAP_BORDER && x < ROOM_HEIGHTMAP_SIZE as i16 - ROOM_HEIGHTMAP_BORDER - 1 {
                        let z = (x_count as i32 * z_size as i32 / x_size as i32) as i16 + left_z;
                        self.mem.set_i16(
                            read,
                            if z > self.mem.i16(read) || self.mem.i16(read) == 32767 { z } else { self.mem.i16(read) },
                        );
                    }
                    read += 2;
                    x += 1;
                    x_count += 1;
                }
                // Draw one extra to help fill in gaps...
                self.mem.set_i16(
                    read,
                    if right_z > self.mem.i16(read) || self.mem.i16(read) == 32767 {
                        right_z
                    } else {
                        self.mem.i16(read)
                    },
                );
            }
            y += 1;
        }
    }

    /// This function figgers out the final lighting values for an uncompressed room...
    pub fn room_setup_lighting(&mut self, data: Ptr, light_xyz: Ptr, mut ambient: f32) {
        // Read the header...
        let mut vertex_data = data + self.mem.u32(data + SRF_VERTEX_OFFSET);
        let num_vertex = self.mem.u16(vertex_data);
        vertex_data += 2;
        let mut tex_vertex_data = data + self.mem.u32(data + SRF_TEX_VERTEX_OFFSET);
        let num_tex_vertex = self.mem.u16(tex_vertex_data);
        tex_vertex_data += 2;

        // Normalize the lighting vector...
        let mut temp = self.vector_length(light_xyz);
        if temp < 0.01 {
            temp = 0.01;
        }
        ambient *= 255.0;
        let mut final_light_xyz: [f32; 3] = [0.0; 3];
        final_light_xyz[X] = self.mem.f32(light_xyz) * (255.0 - ambient) / -temp;
        final_light_xyz[Y] = self.mem.f32(light_xyz + 4) * (255.0 - ambient) / -temp;
        final_light_xyz[Z] = self.mem.f32(light_xyz + 8) * (255.0 - ambient) / -temp;

        // Figger out the vertex & tex vertex lighting based on normals...
        for _i in 0..num_vertex {
            let normal_xyz = vertex_data + 12;
            temp = (255.0 - ambient
                + (final_light_xyz[X] * self.mem.f32(normal_xyz)
                    + final_light_xyz[Y] * self.mem.f32(normal_xyz + 4)
                    + final_light_xyz[Z] * self.mem.f32(normal_xyz + 8)))
                * 0.5
                + ambient;
            temp = temp.max(0.0).min(255.0);
            self.mem[vertex_data + 25] = ((temp + 255.0) * 0.5) as i32 as u8;
            self.mem[vertex_data + 25] =
                ((self.mem[vertex_data + 25] as i32 * self.mem[vertex_data + 24] as i32) >> 8) as u8;
            vertex_data += 26;
        }
        for _i in 0..num_tex_vertex {
            let normal_xyz = tex_vertex_data + 8;
            temp = (255.0 - ambient
                + (final_light_xyz[X] * self.mem.f32(normal_xyz)
                    + final_light_xyz[Y] * self.mem.f32(normal_xyz + 4)
                    + final_light_xyz[Z] * self.mem.f32(normal_xyz + 8)))
                * 0.5
                + ambient;
            temp = temp.max(0.0).min(255.0);
            self.mem[tex_vertex_data + 21] = temp as i32 as u8;
            self.mem[tex_vertex_data + 21] =
                ((self.mem[tex_vertex_data + 21] as i32 * self.mem[tex_vertex_data + 20] as i32) >> 8) as u8;
            self.mem[tex_vertex_data + 21] = ((self.mem[tex_vertex_data + 21] as i32 + 255) >> 1) as u8;
            tex_vertex_data += 22;
        }
    }

    /// This function spawns all of the characters & particles in the room...
    /// Doors too...
    pub fn room_spawn_all(
        &mut self,
        srf_file: Ptr,
        rotation: u16,
        door_wall_list: Ptr,
        object_defeated_list: Ptr,
        _difficulty: u8,
        seed: u16,
        mut object_group: u16,
    ) {
        // Make sure we don't break things...
        let old_object_data = self.script.current_object_data;
        let old_object_item = self.script.current_object_item;

        // Find the rotation info...
        let x: f32 = 0.0;
        let y: f32 = 0.0;
        let z: f32 = 0.0;
        let angle = rotation as f32 * (2.0 * PI / 65536.0);
        let sine = sin(angle);
        let cosine = cos(angle);

        // Read the object group data...
        let mut object_group_data = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_OBJECT_GROUP_OFFSET);
        let num_group = self.sdf_read_unsigned_short(object_group_data);
        object_group_data += 2;
        let mut num_object: u16;
        let mut script: Ptr;
        let mut temp_xyz: [f32; 3] = [0.0; 3];
        let mut vertex_xyz: [f32; 3] = [0.0; 3];
        if num_group > 0 {
            // Make sure the object group is valid...
            object_group %= num_group;

            // Skip through data to get to the current group...
            for _i in 0..object_group {
                num_object = self.sdf_read_unsigned_short(object_group_data);
                object_group_data += 2;
                object_group_data += 22 * num_object as u32;
            }

            // Spawn each object...
            let mut object_number: u8 = 0;
            num_object = self.sdf_read_unsigned_short(object_group_data);
            object_group_data += 2;
            for i in 0..num_object {
                // Seed the random number generator...
                self.random.next_random = seed + i;

                // Check the object's percent chance of spawning...
                let chance = self.random_number();
                if chance <= ((self.mem[object_group_data + 13] & 240) as i32 * 255 / 240) as u8 {
                    // Check this object's name, and make sure it's null terminated...
                    self.mem[object_group_data + 12] = 0;
                    let length = self.mem.strlen(object_group_data) as u16;
                    if length > 4 {
                        // Is it a .RUN or .SRC file?
                        if ((self.mem[object_group_data + (length as u32 - 1)] == b'N'
                            && self.mem[object_group_data + (length as u32 - 2)] == b'U'
                            && self.mem[object_group_data + (length as u32 - 3)] == b'R')
                            || (self.mem[object_group_data + (length as u32 - 1)] == b'C'
                                && self.mem[object_group_data + (length as u32 - 2)] == b'R'
                                && self.mem[object_group_data + (length as u32 - 3)] == b'S'))
                            && self.mem[object_group_data + (length as u32 - 4)] == b'.'
                        {
                            // Yup, but is it a particle or a character?  Check prefix...
                            let mut type_ = CHARACTER;
                            if self.mem[object_group_data] == b'P' {
                                type_ = PARTICLE;
                            }

                            // Find the spawn coordinates...
                            {
                                temp_xyz[X] =
                                    self.sdf_read_unsigned_short(object_group_data + 16) as i16 as f32 * ONE_OVER_256;
                                temp_xyz[Y] =
                                    self.sdf_read_unsigned_short(object_group_data + 18) as i16 as f32 * ONE_OVER_256;
                                temp_xyz[Z] =
                                    self.sdf_read_unsigned_short(object_group_data + 20) as i16 as f32 * ONE_OVER_256;
                                vertex_xyz[X] = cosine * temp_xyz[X] - sine * temp_xyz[Y] + x;
                                vertex_xyz[Y] = sine * temp_xyz[X] + cosine * temp_xyz[Y] + y;
                                vertex_xyz[Z] = temp_xyz[Z] + z;
                            }

                            // Find the file...
                            self.mem[object_group_data + (length as u32 - 4)] = 0;
                            script = self.sdf_find_filetype(object_group_data, SDF_FILE_IS_RUN);
                            self.mem[object_group_data + (length as u32 - 4)] = b'.';
                            if script != NULL {
                                script = self.sdf_index_get_data(script);
                                self.object.global_spawn_team = self.mem[object_group_data + 14];

                                if type_ == CHARACTER {
                                    // Determine subtype of character (particles don't have subtypes...  but misc7 is set after spawning for 'em...)
                                    self.object.global_spawn_subtype = self.mem[object_group_data + 13] & 15;
                                    match self.object.global_spawn_subtype {
                                        0 => {
                                            // Default...
                                            self.object.global_spawn_subtype = self.random_number();
                                            self.object.global_spawn_subtype &= 63;
                                        }
                                        1 => {
                                            // Captain...
                                            self.object.global_spawn_subtype = self.random_number();
                                            self.object.global_spawn_subtype =
                                                self.object.global_spawn_subtype & 63 | 64;
                                        }
                                        2 => {
                                            // Super Captain...
                                            self.object.global_spawn_subtype = self.random_number();
                                            self.object.global_spawn_subtype =
                                                self.object.global_spawn_subtype & 63 | 128;
                                        }
                                        3 => {
                                            // Random...
                                            self.object.global_spawn_subtype = self.random_number();
                                        }
                                        4 => {
                                            // Subtype 0...
                                            self.object.global_spawn_subtype = 0;
                                        }
                                        5 => {
                                            // Subtype 1...
                                            self.object.global_spawn_subtype = 64;
                                        }
                                        6 => {
                                            // Subtype 2...
                                            self.object.global_spawn_subtype = 128;
                                        }
                                        7 => {
                                            // Subtype 3...
                                            self.object.global_spawn_subtype = 192;
                                        }
                                        _ => {
                                            // Cases 8-15...  For specifying eqcol01 more precisely...
                                            self.object.global_spawn_subtype =
                                                (self.object.global_spawn_subtype - 8) << 5;
                                        }
                                    }
                                }

                                // Stuff for remembering which objects to spawn on room re-entry...
                                let mut do_spawn: u8 = 1;
                                if object_defeated_list != NULL && type_ == CHARACTER && object_number < 64 {
                                    do_spawn = self.mem[object_defeated_list + (object_number >> 3) as u32];
                                    do_spawn = ((do_spawn >> (object_number & 7)) + 1) & 1;
                                }

                                if do_spawn != 0 {
                                    let child_data = self.obj_spawn(
                                        type_,
                                        vertex_xyz[X],
                                        vertex_xyz[Y],
                                        vertex_xyz[Z],
                                        script,
                                        65535,
                                    );
                                    if child_data != NULL {
                                        // Set the current frame to be the first frame of the stand action...
                                        if let Some(ch) = Character::from_ptr(child_data) {
                                            let mut model_data = self.model_slot_get_ptr(ch.base_model().ptr());
                                            if model_data != NULL {
                                                model_data += 8;
                                                self.mem.set(ch.frame(), self.mem.u16(model_data));
                                            }
                                            // Set the aitimer
                                            self.mem.set(ch.ai_timer(), 1);

                                            // Set the object number...
                                            self.mem[ch.room_object()] = object_number;
                                        } else if let Some(part) = Particle::from_ptr(child_data) {
                                            // Set misc7 for particles...
                                            self.mem[part.misc(7)] = self.mem[object_group_data + 13] & 15;
                                        }

                                        // Set the facing too...
                                        self.mem.set(
                                            Object::at(child_data).spin(),
                                            ((self.mem[object_group_data + 15] as u16) << 8) + rotation + 16384,
                                        );
                                    }
                                }
                                object_number += 1;
                            }
                        }
                    }
                }
                object_group_data += 22;
            }
        }

        // Spawn all of the doors...
        let mut read = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_EXTERIOR_WALL_OFFSET);
        let num_exterior_wall = self.sdf_read_unsigned_short(read);
        read += 2;
        let mut vertex = self.sdf_read_unsigned_short(read + 3 * num_exterior_wall as u32 - 3);
        let mut vertex_data = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_VERTEX_OFFSET);
        let num_vertex = self.sdf_read_unsigned_short(vertex_data);
        vertex_data += 2;
        script = self.sdf_find_filetype("CDOOR", SDF_FILE_IS_RUN);
        let mut found_door: bool;
        let mut last_vertex_xyz: [f32; 3] = [0.0; 3];
        let mut center_xyz: [f32; 3] = [0.0; 3];
        let mut perp_xyz: [f32; 3] = [0.0; 3];
        if script != NULL {
            script = self.sdf_index_get_data(script);
            for i in 0..num_exterior_wall {
                // Seed the random number generator...
                self.random.next_random = seed + i;

                let last_vertex = vertex;
                vertex = self.sdf_read_unsigned_short(read);
                read += 2;
                let door_flags = self.mem[read] & 15;
                read += 1;

                // Check the wall list to see if there's a door in this segment...
                let mut door_wall: u8 = 15;
                if door_wall_list != NULL {
                    found_door = false;
                    for j in 0..5u16 {
                        if self.mem[door_wall_list + j as u32] as u16 == i {
                            found_door = true;
                            door_wall = j as u8;
                        }
                    }
                } else {
                    found_door = true;
                }

                // Does this wall segment have a door hole cut in it?
                if door_flags >= ROOM_WALL_FLAG_LOW_DOOR && found_door {
                    // Yup, so find the midpoint of the wall segment...
                    if vertex < num_vertex && last_vertex < num_vertex {
                        {
                            temp_xyz[X] = self.sdf_read_unsigned_short(vertex_data + last_vertex as u32 * 6) as i16
                                as f32
                                * ONE_OVER_256;
                            temp_xyz[Y] = self.sdf_read_unsigned_short(vertex_data + last_vertex as u32 * 6 + 2) as i16
                                as f32
                                * ONE_OVER_256;
                            temp_xyz[Z] = self.sdf_read_unsigned_short(vertex_data + last_vertex as u32 * 6 + 4) as i16
                                as f32
                                * ONE_OVER_256;
                            vertex_xyz[X] = cosine * temp_xyz[X] - sine * temp_xyz[Y] + x;
                            vertex_xyz[Y] = sine * temp_xyz[X] + cosine * temp_xyz[Y] + y;
                            vertex_xyz[Z] = temp_xyz[Z] + z;
                        }
                        last_vertex_xyz[X] = vertex_xyz[X];
                        last_vertex_xyz[Y] = vertex_xyz[Y];
                        last_vertex_xyz[Z] = vertex_xyz[Z];
                        {
                            temp_xyz[X] = self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6) as i16 as f32
                                * ONE_OVER_256;
                            temp_xyz[Y] = self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6 + 2) as i16
                                as f32
                                * ONE_OVER_256;
                            temp_xyz[Z] = self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6 + 4) as i16
                                as f32
                                * ONE_OVER_256;
                            vertex_xyz[X] = cosine * temp_xyz[X] - sine * temp_xyz[Y] + x;
                            vertex_xyz[Y] = sine * temp_xyz[X] + cosine * temp_xyz[Y] + y;
                            vertex_xyz[Z] = temp_xyz[Z] + z;
                        }
                        center_xyz[X] = (last_vertex_xyz[X] + vertex_xyz[X]) * 0.5;
                        center_xyz[Y] = (last_vertex_xyz[Y] + vertex_xyz[Y]) * 0.5;
                        center_xyz[Z] = (last_vertex_xyz[Z] + vertex_xyz[Z]) * 0.5;
                        temp_xyz[X] = vertex_xyz[X] - last_vertex_xyz[X];
                        temp_xyz[Y] = vertex_xyz[Y] - last_vertex_xyz[Y];
                        perp_xyz[X] = -temp_xyz[Y];
                        perp_xyz[Y] = temp_xyz[X];
                        let perp_distance = sqrt(perp_xyz[X] * perp_xyz[X] + perp_xyz[Y] * perp_xyz[Y]) + 0.00000001;
                        perp_xyz[X] /= perp_distance;
                        perp_xyz[Y] /= perp_distance;
                        perp_xyz[X] *= -0.9;
                        perp_xyz[Y] *= -0.9;
                        center_xyz[X] += perp_xyz[X];
                        center_xyz[Y] += perp_xyz[Y];

                        self.object.global_spawn_team = TEAM_NEUTRAL;
                        self.object.global_spawn_subtype = 0;
                        if door_flags == ROOM_WALL_FLAG_LOW_DOOR {
                            self.object.global_spawn_subtype = 64;
                        }
                        if door_flags == ROOM_WALL_FLAG_LOW_SHUTTER {
                            self.object.global_spawn_subtype = 128;
                        }
                        self.object.global_spawn_subtype |= door_wall;
                        let child_data =
                            self.obj_spawn(CHARACTER, center_xyz[X], center_xyz[Y], center_xyz[Z], script, 65535);
                        if let Some(ch) = Character::from_ptr(child_data) {
                            // Set the current frame to be the first frame of the stand action...
                            let mut model_data = self.model_slot_get_ptr(ch.base_model().ptr());
                            if model_data != NULL {
                                model_data += 8;
                                self.mem.set(ch.frame(), self.mem.u16(model_data));
                            }
                            // Set the aitimer
                            self.mem.set(ch.ai_timer(), 1);

                            // Set the facing too...
                            self.mem.set(
                                ch.spin(),
                                (f64::atan2(temp_xyz[Y] as f64, temp_xyz[X] as f64) * 10430.37835047) as i32 as i16
                                    as u16
                                    + 16384,
                            );
                        }
                    }
                }
            }
        }

        // Make sure we don't break things...
        self.script.current_object_data = old_object_data;
        self.script.current_object_item = old_object_item;
    }

    /// This function is a helper for figgering edge lines for volumetric room shadows...
    /// Should be called twice for each line in the room geometry - but triangle edges
    /// without neighbors should only be called once...
    pub fn room_edge_line_add(&mut self, edge_line_data: Ptr, vertex_a: u16, vertex_b: u16, check_vertex: u16) {
        let mut write = edge_line_data;
        let mut num_line = self.mem.u16(write);
        write += 2;
        for _i in 0..num_line {
            let a = self.mem.u16(write);
            let b = self.mem.u16(write + 2);
            if (vertex_a == a && vertex_b == b) || (vertex_a == b && vertex_b == a) {
                // This is the second add for this line...
                self.mem.set_u16(write + 6, check_vertex);
                return;
            }
            write += 8;
        }
        // We didn't find the line we're trying to add, so let's add it already...
        self.mem.set_u16(write, vertex_a);
        self.mem.set_u16(write + 2, vertex_b);
        self.mem.set_u16(write + 4, check_vertex);
        self.mem.set_u16(write + 6, check_vertex);
        num_line += 1;
        self.mem.set_u16(edge_line_data, num_line);
    }

    /// This function modifies the object defeated list to randomly restock one fourth of
    /// the monsters in the room...  Does not restock neutral and good characters...
    pub fn room_restock_monsters(
        &mut self,
        srf_file: Ptr,
        object_defeated_list: Ptr,
        _difficulty: u8,
        seed: u16,
        mut object_group: u16,
    ) {
        let old_random = self.random.next_random;

        // Read the object group data...
        let mut object_group_data = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_OBJECT_GROUP_OFFSET);
        let num_group = self.sdf_read_unsigned_short(object_group_data);
        object_group_data += 2;
        let mut num_object: u16;
        if num_group > 0 {
            // Make sure the object group is valid...
            object_group %= num_group;

            // Skip through data to get to the current group...
            for _i in 0..object_group {
                num_object = self.sdf_read_unsigned_short(object_group_data);
                object_group_data += 2;
                object_group_data += 22 * num_object as u32;
            }

            // Search for the object to restock...
            let mut object_number: u8 = 0;
            num_object = self.sdf_read_unsigned_short(object_group_data);
            object_group_data += 2;
            for i in 0..num_object {
                // Seed the random number generator...
                // Check the object's percent chance of spawning...
                self.random.next_random = old_random + i;
                let restock_chance = self.random_number();
                self.random.next_random = seed + i;
                let chance = self.random_number();
                if chance <= ((self.mem[object_group_data + 13] & 240) as i32 * 255 / 240) as u8 {
                    // Check this object's name, and make sure it's null terminated...
                    self.mem[object_group_data + 12] = 0;
                    let length = self.mem.strlen(object_group_data) as u16;
                    if length > 4 {
                        // Is it a .RUN or .SRC file?
                        if ((self.mem[object_group_data + (length as u32 - 1)] == b'N'
                            && self.mem[object_group_data + (length as u32 - 2)] == b'U'
                            && self.mem[object_group_data + (length as u32 - 3)] == b'R')
                            || (self.mem[object_group_data + (length as u32 - 1)] == b'C'
                                && self.mem[object_group_data + (length as u32 - 2)] == b'R'
                                && self.mem[object_group_data + (length as u32 - 3)] == b'S'))
                            && self.mem[object_group_data + (length as u32 - 4)] == b'.'
                        {
                            // Yup, but is it a particle or a character?  Check prefix...
                            let mut type_ = CHARACTER;
                            if self.mem[object_group_data] == b'P' {
                                type_ = PARTICLE;
                            }

                            // Find the file...
                            self.mem[object_group_data + (length as u32 - 4)] = 0;
                            let mut script = self.sdf_find_filetype(object_group_data, SDF_FILE_IS_RUN);
                            self.mem[object_group_data + (length as u32 - 4)] = b'.';
                            if script != NULL {
                                script = self.sdf_index_get_data(script);
                                if type_ == CHARACTER
                                    && self.mem[object_group_data + 14] != TEAM_NEUTRAL
                                    && self.mem[object_group_data + 14] != TEAM_GOOD
                                    && object_defeated_list != NULL
                                    && object_number < 64
                                    && restock_chance < 64
                                {
                                    // Clear out the object defeated bit for this character...
                                    let temp = !((1 << (object_number & 7)) as u8);
                                    self.mem[object_defeated_list + (object_number >> 3) as u32] &= temp;
                                }
                                object_number += 1;
                            }
                        }
                    }
                }
                object_group_data += 22;
            }
        }

        self.random.next_random = old_random + 1;
    }

    /// This function converts a .SRF room file into something useable in the game...  Converts units
    /// to system endian format & floats...  Puts in the walls and doors (which can be of different types
    /// or in different locations even if the srf file is the same)...  Strips up the triangle lists...
    /// Initializes all of the Bridges...  Optimizes the waypoint search web...  Creates the heightmap...
    /// And figures out all of the vertex normals...
    /// Returns TRUE if it all worked...  FALSE if it all broked...
    pub fn room_uncompress(
        &mut self,
        srf_file: Ptr,
        destination_buffer: Ptr,
        ddd_wall_door_file: Ptr,
        rotation: u16,
        door_wall_list: Ptr,
        object_defeated_list: Ptr,
        difficulty: u8,
        seed: u16,
        object_group: u16,
    ) -> bool {
        let stack = self.mem.enter();
        let ab_xyz = self.mem.alloca(12); // [f32; 3]
        let bc_xyz = self.mem.alloca(12); // [f32; 3]
        let normal_xyz = self.mem.alloca(12); // [f32; 3]

        // Remember the random number seed...
        let old_seed = self.random.next_random;

        // First copy the name...
        self.mem.copy(destination_buffer, srf_file, 32);
        self.mem[destination_buffer + 31] = 0; // Force null termination...
                                               // Then some flags, flags, and water level...
        self.mem[destination_buffer + 32] = self.mem[srf_file + 32]; // Room Flags
        self.mem[destination_buffer + 33] = self.mem[srf_file + 33]; // Water Type
        self.mem[destination_buffer + 34] = self.mem[srf_file + 34]; // Water Level
        self.mem[destination_buffer + 35] = self.mem[srf_file + 35]; // Metal Box Item
        self.room.room_water_level = self.mem[srf_file + 34] as f32 * 100.0 / 255.0 - 50.0;
        self.room.room_water_type = self.mem[srf_file + 33];
        self.room.room_metal_box_item = self.mem[srf_file + 35];
        self.water_drown_delay_setup();

        // Then CPORTAL/CRANDOM monster types...  0 means Default which is a per room random monster...
        self.mem[destination_buffer + 36] = self.mem[srf_file + 36]; // Monster for CPORTAL subtype 0
        self.mem[destination_buffer + 37] = self.mem[srf_file + 37]; // Monster for CPORTAL subtype 1
        self.mem[destination_buffer + 38] = self.mem[srf_file + 38]; // Monster for CPORTAL subtype 2
        self.mem[destination_buffer + 39] = self.mem[srf_file + 39]; // Monster for CPORTAL subtype 3
        if self.mem[destination_buffer + 36] == 0 {
            self.mem[destination_buffer + 36] = self.random_number();
            if self.mem[destination_buffer + 36] < 1 {
                self.mem[destination_buffer + 36] = 1;
            }
        } else {
            self.mem[destination_buffer + 36] -= 1;
        }
        if self.mem[destination_buffer + 37] == 0 {
            self.mem[destination_buffer + 37] = self.random_number();
            if self.mem[destination_buffer + 37] < 1 {
                self.mem[destination_buffer + 37] = 1;
            }
        } else {
            self.mem[destination_buffer + 37] -= 1;
        }
        if self.mem[destination_buffer + 38] == 0 {
            self.mem[destination_buffer + 38] = self.random_number();
            if self.mem[destination_buffer + 38] < 1 {
                self.mem[destination_buffer + 38] = 1;
            }
        } else {
            self.mem[destination_buffer + 38] -= 1;
        }
        if self.mem[destination_buffer + 39] == 0 {
            self.mem[destination_buffer + 39] = self.random_number();
            if self.mem[destination_buffer + 39] < 1 {
                self.mem[destination_buffer + 39] = 1;
            }
        } else {
            self.mem[destination_buffer + 39] -= 1;
        }

        // Figger some rotation stuff...
        let mut angle = rotation as f32 * (2.0 * PI / 65536.0);
        let sine = sin(angle);
        let cosine = cos(angle);

        // Get number of vertices in .SRF
        let mut read = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_VERTEX_OFFSET);
        let mut num_vertex = self.sdf_read_unsigned_short(read);

        // Get number of tex vertices in .SRF
        read = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_TEX_VERTEX_OFFSET);
        let num_tex_vertex = self.sdf_read_unsigned_short(read);

        // Copy all of the vertices that are in the .SRF file...
        let mut write = destination_buffer + 96;
        self.mem.set_u32(destination_buffer + SRF_VERTEX_OFFSET, write - destination_buffer);
        read = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_VERTEX_OFFSET);
        read += 2; // Already know how many...
        let mut num_write = write;
        write += 2; // Need to come back and write final number of vertices
        let vertex_data = write;
        for _i in 0..num_vertex {
            let x = self.sdf_read_unsigned_short(read) as i16;
            read += 2;
            let y = self.sdf_read_unsigned_short(read) as i16;
            read += 2;
            let z = self.sdf_read_unsigned_short(read) as i16;
            read += 2;
            let mut fx = x as f32 * ONE_OVER_256;
            let mut fy = y as f32 * ONE_OVER_256;
            let fz = z as f32 * ONE_OVER_256;
            {
                angle = cosine * fx - sine * fy;
                fy = sine * fx + cosine * fy;
                fx = angle;
            }

            // Position xyz
            self.mem.set_f32(write, fx);
            write += 4;
            self.mem.set_f32(write, fy);
            write += 4;
            self.mem.set_f32(write, fz);
            write += 4;
            // Normal xyz
            self.mem.set_f32(write, 0.0);
            write += 4;
            self.mem.set_f32(write, 0.0);
            write += 4;
            self.mem.set_f32(write, 0.0);
            write += 4;

            // Lighting info
            self.mem[write] = 255;
            write += 1;
            self.mem[write] = 255;
            write += 1;
        }
        // Now add in all the new vertices using our magic little function...
        self.room.global_num_vertex = num_vertex;
        write = self.room_exterior_wall_function(
            EXTERIOR_VERTEX,
            srf_file,
            write,
            vertex_data,
            NULL,
            ddd_wall_door_file,
            door_wall_list,
            rotation,
        );
        write = self.room_plop_all_function(
            EXTERIOR_VERTEX,
            write,
            destination_buffer,
            srf_file,
            ddd_wall_door_file,
            object_group,
            rotation,
        );
        self.mem.set_u16(num_write, self.room.global_num_vertex);

        // Copy all of the tex vertices that are in the .SRF file...
        self.mem.set_u32(destination_buffer + SRF_TEX_VERTEX_OFFSET, write - destination_buffer);
        read = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_TEX_VERTEX_OFFSET);
        read += 2; // Already know how many...
        num_write = write;
        write += 2; // Need to come back and write final number of tex vertices
        let tex_vertex_data = write;
        for _i in 0..num_tex_vertex {
            let x = self.sdf_read_unsigned_short(read) as i16;
            read += 2;
            let y = self.sdf_read_unsigned_short(read) as i16;
            read += 2;
            let fx = x as f32 * ONE_OVER_256;
            let fy = y as f32 * ONE_OVER_256;

            // Position...
            self.mem.set_f32(write, fx);
            write += 4;
            self.mem.set_f32(write, fy);
            write += 4;
            // Normal...
            self.mem.set_f32(write, 0.0);
            write += 4;
            self.mem.set_f32(write, 0.0);
            write += 4;
            self.mem.set_f32(write, 0.0);
            write += 4;

            // Lighting info...
            self.mem[write] = 255;
            write += 1; // Lighting multiplier (for pits and random variety)
            self.mem[write] = 0;
            write += 1; // Final lighting value (generated every draw cycle)
        }
        // Now add in all the new tex vertices using our magic little function...
        self.room.global_num_tex_vertex = num_tex_vertex;
        write = self.room_exterior_wall_function(
            EXTERIOR_TEX_VERTEX,
            srf_file,
            write,
            vertex_data,
            tex_vertex_data,
            ddd_wall_door_file,
            door_wall_list,
            rotation,
        );
        write = self.room_plop_all_function(
            EXTERIOR_TEX_VERTEX,
            write,
            destination_buffer,
            srf_file,
            ddd_wall_door_file,
            object_group,
            rotation,
        );
        self.mem.set_u16(num_write, self.room.global_num_tex_vertex);

        // Copy all of the triangles from the .SRF file...  32 bytes per triangle (so we can use same stripper from old DDD code)
        // THIS IS NOT FINAL TRIANGLE STRIP DATA, AND DOESN'T MATCH FORMAT!!!
        self.mem.set_u32(destination_buffer + SRF_TRIANGLE_OFFSET, write - destination_buffer);
        read = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_TRIANGLE_OFFSET);
        num_write = write;
        write += 2; // Need to come back and write final number of triangles
        let mut triangle_data = write;
        self.room.global_num_triangle = 0;
        let mut tex_vertex: [u16; 3] = [0; 3];
        let mut vertex: [u16; 3] = [0; 3];
        for texture in 0..MAX_ROOM_TEXTURE {
            let num_triangle = self.sdf_read_unsigned_short(read);
            read += 2;
            for _i in 0..num_triangle {
                for j in 0..3u16 {
                    vertex[j as usize] = self.sdf_read_unsigned_short(read);
                    read += 2;
                    tex_vertex[j as usize] = self.sdf_read_unsigned_short(read);
                    read += 2;
                }

                // The new triangle data is written in the format that the old DDD stripper uses...
                self.mem.set_u16(write, 0);
                write += 2; // 0  Number of neighboring triangles (never more than 8)
                self.mem.set_u16(write, 65535);
                write += 2; // 2  Neighbor 0
                self.mem.set_u16(write, 65535);
                write += 2; // 4  Neighbor 1
                self.mem.set_u16(write, 65535);
                write += 2; // 6  Neighbor 2
                self.mem.set_u16(write, 65535);
                write += 2; // 8  Neighbor 3
                self.mem.set_u16(write, 65535);
                write += 2; // 10  Neighbor 4
                self.mem.set_u16(write, 65535);
                write += 2; // 12  Neighbor 5
                self.mem.set_u16(write, 65535);
                write += 2; // 14  Neighbor 6
                self.mem.set_u16(write, 65535);
                write += 2; // 16  Neighbor 7
                self.mem.set_u16(write, vertex[0]);
                write += 2; // 18  Vertex 0
                self.mem.set_u16(write, vertex[1]);
                write += 2; // 20  Vertex 1
                self.mem.set_u16(write, vertex[2]);
                write += 2; // 22  Vertex 2
                self.mem.set_u16(write, tex_vertex[0]);
                write += 2; // 24  Tex Vertex 0
                self.mem.set_u16(write, tex_vertex[1]);
                write += 2; // 26  Tex Vertex 1
                self.mem.set_u16(write, tex_vertex[2]);
                write += 2; // 28  Tex Vertex 2
                self.mem[write] = texture as u8;
                write += 1; // 30  Texture to use for triangle
                self.mem[write] = 0;
                write += 1; // 31  Triangle used somewhere
                self.room.global_num_triangle += 1;
            }
        }
        // Now add in all the new triangles using our magic little function...
        self.room.global_num_vertex = num_vertex; // Need this because we simulate vertex adds...
        self.room.global_num_tex_vertex = num_tex_vertex; // Need this because we need to know where tex vertices were first added...
        write = self.room_exterior_wall_function(
            EXTERIOR_TRIANGLE,
            srf_file,
            write,
            vertex_data,
            tex_vertex_data,
            ddd_wall_door_file,
            door_wall_list,
            rotation,
        );
        self.room_plop_all_function(
            EXTERIOR_TRIANGLE,
            write,
            destination_buffer,
            srf_file,
            ddd_wall_door_file,
            object_group,
            rotation,
        );
        self.mem.set_u16(num_write, self.room.global_num_triangle);

        // Fill in the neighbor information for each triangle...
        read = triangle_data;
        for i in 0..self.room.global_num_triangle {
            vertex[0] = self.mem.u16(read + 18);
            vertex[1] = self.mem.u16(read + 20);
            vertex[2] = self.mem.u16(read + 22);
            for j in 0..i {
                let mut match_: u16 = 0;
                for m in 0..3u16 {
                    if self.mem.u16(triangle_data + ((j as u32) << 5) + 18 + ((m as u32) << 1)) == vertex[0]
                        || self.mem.u16(triangle_data + ((j as u32) << 5) + 18 + ((m as u32) << 1)) == vertex[1]
                        || self.mem.u16(triangle_data + ((j as u32) << 5) + 18 + ((m as u32) << 1)) == vertex[2]
                    {
                        match_ += 1;
                    }
                }
                if match_ > 1 {
                    // Triangles are neighbors...
                    // Record in the lower indexed, if possible...
                    if self.mem.u16(triangle_data + ((j as u32) << 5)) < 8 {
                        let m = self.mem.u16(triangle_data + ((j as u32) << 5));
                        self.mem.set_u16(triangle_data + ((j as u32) << 5) + 2 + ((m as u32) << 1), i);
                        self.mem.set_u16(
                            triangle_data + ((j as u32) << 5),
                            self.mem.u16(triangle_data + ((j as u32) << 5)) + 1,
                        );
                    }
                    // Record in the current, if possible...
                    if self.mem.u16(triangle_data + ((i as u32) << 5)) < 8 {
                        let m = self.mem.u16(triangle_data + ((i as u32) << 5));
                        self.mem.set_u16(triangle_data + ((i as u32) << 5) + 2 + ((m as u32) << 1), j);
                        self.mem.set_u16(
                            triangle_data + ((i as u32) << 5),
                            self.mem.u16(triangle_data + ((i as u32) << 5)) + 1,
                        );
                    }
                }
            }
            read += 32;
        }

        // Now let's find all of the vertex (and tex vertex) normals, by accumulating the normals
        // of their triangles...
        read = triangle_data;
        let mut vertex_xyz: [Ptr; 3] = [NULL; 3];
        for _i in 0..self.room.global_num_triangle {
            // Find the points of this triangle...
            vertex[0] = self.mem.u16(read + 18);
            vertex[1] = self.mem.u16(read + 20);
            vertex[2] = self.mem.u16(read + 22);
            tex_vertex[0] = self.mem.u16(read + 24);
            tex_vertex[1] = self.mem.u16(read + 26);
            tex_vertex[2] = self.mem.u16(read + 28);

            // Find the normal of the triangle by crossing two of its sidelines...
            vertex_xyz[0] = vertex_data + vertex[0] as u32 * 26;
            vertex_xyz[1] = vertex_data + vertex[1] as u32 * 26;
            vertex_xyz[2] = vertex_data + vertex[2] as u32 * 26;
            self.mem.set_f32(ab_xyz, self.mem.f32(vertex_xyz[1]) - self.mem.f32(vertex_xyz[0]));
            self.mem.set_f32(ab_xyz + 4, self.mem.f32(vertex_xyz[1] + 4) - self.mem.f32(vertex_xyz[0] + 4));
            self.mem.set_f32(ab_xyz + 8, self.mem.f32(vertex_xyz[1] + 8) - self.mem.f32(vertex_xyz[0] + 8));
            self.mem.set_f32(bc_xyz, self.mem.f32(vertex_xyz[2]) - self.mem.f32(vertex_xyz[1]));
            self.mem.set_f32(bc_xyz + 4, self.mem.f32(vertex_xyz[2] + 4) - self.mem.f32(vertex_xyz[1] + 4));
            self.mem.set_f32(bc_xyz + 8, self.mem.f32(vertex_xyz[2] + 8) - self.mem.f32(vertex_xyz[1] + 8));
            self.cross_product(ab_xyz, bc_xyz, normal_xyz);
            let length = self.vector_length(normal_xyz);
            if length > 0.0001 {
                self.mem.set_f32(normal_xyz, self.mem.f32(normal_xyz) / length);
                self.mem.set_f32(normal_xyz + 4, self.mem.f32(normal_xyz + 4) / length);
                self.mem.set_f32(normal_xyz + 8, self.mem.f32(normal_xyz + 8) / length);
            }

            // Set tex vertex lighting multiplier (lowest value of any vertex values)...
            if self.mem[vertex_data + vertex[0] as u32 * 26 + 24]
                < self.mem[tex_vertex_data + tex_vertex[0] as u32 * 22 + 20]
            {
                self.mem[tex_vertex_data + tex_vertex[0] as u32 * 22 + 20] =
                    self.mem[vertex_data + vertex[0] as u32 * 26 + 24];
            }
            if self.mem[vertex_data + vertex[1] as u32 * 26 + 24]
                < self.mem[tex_vertex_data + tex_vertex[1] as u32 * 22 + 20]
            {
                self.mem[tex_vertex_data + tex_vertex[1] as u32 * 22 + 20] =
                    self.mem[vertex_data + vertex[1] as u32 * 26 + 24];
            }
            if self.mem[vertex_data + vertex[2] as u32 * 26 + 24]
                < self.mem[tex_vertex_data + tex_vertex[2] as u32 * 22 + 20]
            {
                self.mem[tex_vertex_data + tex_vertex[2] as u32 * 22 + 20] =
                    self.mem[vertex_data + vertex[2] as u32 * 26 + 24];
            }

            // Accumulate the normal into the vertices and tex vertices...
            vertex_xyz[0] += 12;
            vertex_xyz[1] += 12;
            vertex_xyz[2] += 12; // Skip over position info
            self.mem.set_f32(vertex_xyz[0], self.mem.f32(vertex_xyz[0]) + self.mem.f32(normal_xyz));
            self.mem.set_f32(vertex_xyz[0] + 4, self.mem.f32(vertex_xyz[0] + 4) + self.mem.f32(normal_xyz + 4));
            self.mem.set_f32(vertex_xyz[0] + 8, self.mem.f32(vertex_xyz[0] + 8) + self.mem.f32(normal_xyz + 8));
            self.mem.set_f32(vertex_xyz[1], self.mem.f32(vertex_xyz[1]) + self.mem.f32(normal_xyz));
            self.mem.set_f32(vertex_xyz[1] + 4, self.mem.f32(vertex_xyz[1] + 4) + self.mem.f32(normal_xyz + 4));
            self.mem.set_f32(vertex_xyz[1] + 8, self.mem.f32(vertex_xyz[1] + 8) + self.mem.f32(normal_xyz + 8));
            self.mem.set_f32(vertex_xyz[2], self.mem.f32(vertex_xyz[2]) + self.mem.f32(normal_xyz));
            self.mem.set_f32(vertex_xyz[2] + 4, self.mem.f32(vertex_xyz[2] + 4) + self.mem.f32(normal_xyz + 4));
            self.mem.set_f32(vertex_xyz[2] + 8, self.mem.f32(vertex_xyz[2] + 8) + self.mem.f32(normal_xyz + 8));
            vertex_xyz[0] = tex_vertex_data + tex_vertex[0] as u32 * 22 + 8;
            vertex_xyz[1] = tex_vertex_data + tex_vertex[1] as u32 * 22 + 8;
            vertex_xyz[2] = tex_vertex_data + tex_vertex[2] as u32 * 22 + 8;
            self.mem.set_f32(vertex_xyz[0], self.mem.f32(vertex_xyz[0]) + self.mem.f32(normal_xyz));
            self.mem.set_f32(vertex_xyz[0] + 4, self.mem.f32(vertex_xyz[0] + 4) + self.mem.f32(normal_xyz + 4));
            self.mem.set_f32(vertex_xyz[0] + 8, self.mem.f32(vertex_xyz[0] + 8) + self.mem.f32(normal_xyz + 8));
            self.mem.set_f32(vertex_xyz[1], self.mem.f32(vertex_xyz[1]) + self.mem.f32(normal_xyz));
            self.mem.set_f32(vertex_xyz[1] + 4, self.mem.f32(vertex_xyz[1] + 4) + self.mem.f32(normal_xyz + 4));
            self.mem.set_f32(vertex_xyz[1] + 8, self.mem.f32(vertex_xyz[1] + 8) + self.mem.f32(normal_xyz + 8));
            self.mem.set_f32(vertex_xyz[2], self.mem.f32(vertex_xyz[2]) + self.mem.f32(normal_xyz));
            self.mem.set_f32(vertex_xyz[2] + 4, self.mem.f32(vertex_xyz[2] + 4) + self.mem.f32(normal_xyz + 4));
            self.mem.set_f32(vertex_xyz[2] + 8, self.mem.f32(vertex_xyz[2] + 8) + self.mem.f32(normal_xyz + 8));
            read += 32;
        }
        // Now go through all vertices, normalizing normals...
        write = vertex_data;
        for _i in 0..self.room.global_num_vertex {
            self.mem.set_f32(normal_xyz, self.mem.f32(write + 12));
            self.mem.set_f32(normal_xyz + 4, self.mem.f32(write + 16));
            self.mem.set_f32(normal_xyz + 8, self.mem.f32(write + 20));
            let length = self.vector_length(normal_xyz);
            if length > 0.0001 {
                self.mem.set_f32(normal_xyz, self.mem.f32(normal_xyz) / length);
                self.mem.set_f32(normal_xyz + 4, self.mem.f32(normal_xyz + 4) / length);
                self.mem.set_f32(normal_xyz + 8, self.mem.f32(normal_xyz + 8) / length);
            }
            self.mem.set_f32(write + 12, self.mem.f32(normal_xyz));
            self.mem.set_f32(write + 16, self.mem.f32(normal_xyz + 4));
            self.mem.set_f32(write + 20, self.mem.f32(normal_xyz + 8));

            // If vertex is below pit level, paint it black...
            if self.mem.f32(write + 8) < ROOM_PIT_HIGH_LEVEL {
                if self.mem.f32(write + 8) < ROOM_PIT_LOW_LEVEL {
                    self.mem[write + 24] = 0;
                } else {
                    self.mem[write + 24] -= (0.0625
                        * (ROOM_PIT_HIGH_LEVEL - self.mem.f32(write + 8))
                        * self.mem[write + 24] as f32) as i32 as u8;
                }
            }
            write += 26;
        }
        // Now go through all tex vertices, normalizing normals...
        write = tex_vertex_data;
        for _i in 0..self.room.global_num_tex_vertex {
            self.mem.set_f32(normal_xyz, self.mem.f32(write + 8));
            self.mem.set_f32(normal_xyz + 4, self.mem.f32(write + 12));
            self.mem.set_f32(normal_xyz + 8, self.mem.f32(write + 16));
            let length = self.vector_length(normal_xyz);
            if length > 0.0001 {
                self.mem.set_f32(normal_xyz, self.mem.f32(normal_xyz) / length);
                self.mem.set_f32(normal_xyz + 4, self.mem.f32(normal_xyz + 4) / length);
                self.mem.set_f32(normal_xyz + 8, self.mem.f32(normal_xyz + 8) / length);
            }
            self.mem.set_f32(write + 8, self.mem.f32(normal_xyz));
            self.mem.set_f32(write + 12, self.mem.f32(normal_xyz + 4));
            self.mem.set_f32(write + 16, self.mem.f32(normal_xyz + 8));
            write += 22;
        }

        // Do the lighting...
        self.mem.set_f32(normal_xyz, 1.0); // Light direction
        self.mem.set_f32(normal_xyz + 4, 0.5);
        self.mem.set_f32(normal_xyz + 8, -1.0);
        self.room_setup_lighting(destination_buffer, normal_xyz, 0.25);

        // Strip up the triangles using the old DDD stripper...  Strip info written into a
        // temporary buffer...
        read = triangle_data;
        write = self.common.thirdbuffer;
        for i in 0..self.room.global_num_triangle {
            while self.mem[read + 31] & USED_PERMANENT == 0 {
                write = self.ddd_create_strip(triangle_data, write, i, self.room.global_num_triangle);
            }
            read += 32;
        }

        // The thirdbuffer *should* look something like this now...
        // 'F'      (unsigned char)     // Start of primitive (F for Fan, S for Strip) (Fans no longer supported)
        // 0        (unsigned char)     // Texture
        // 6        (unsigned short)    // Number of vertices in primitive
        //   15       (unsigned short)    // Vertex
        //   0        (unsigned short)    // Tex vertex
        //   16       (unsigned short)    // Vertex
        //   1        (unsigned short)    // Tex vertex
        //   17       (unsigned short)    // Vertex
        //   2        (unsigned short)    // Tex vertex
        //   18       (unsigned short)    // Vertex
        //   3        (unsigned short)    // Tex vertex
        //   19       (unsigned short)    // Vertex
        //   4        (unsigned short)    // Tex vertex
        //   20       (unsigned short)    // Vertex
        //   5        (unsigned short)    // Tex vertex
        // 'S'      (unsigned char)     // Start of primitive...
        // 0        (unsigned char)     // Texture...
        // 5    ...
        // ...
        // ...
        // ...
        // 0        (unsigned char)     // Start of primitive (Null terminator)
        //    // How many vertices are in the strip?
        // Read through the temporary strip information, and write the final strip data into the
        // triangle data block...
        // For each texture...
        triangle_data -= 2; // No longer need count...
        write = triangle_data;
        for texture in 0..MAX_ROOM_TEXTURE {
            // Reset the counter for how many triangles are in this texture, and leave a spot
            // to come back and write it later...
            let mut num_triangle: u16 = 0;
            num_write = write;
            write += 2;
            // For each triangle strip (in temporary data)
            read = self.common.thirdbuffer;
            while self.mem[read] == b'S' {
                // How many vertices are in the strip?
                num_vertex = self.mem.u16(read + 2);

                // If triangle strip uses current texture...
                if self.mem[read + 1] as u16 == texture {
                    // Copy this strip and remember that we found one...
                    read += 4;
                    num_triangle += 1;

                    self.mem.set_u16(write, num_vertex);
                    write += 2;
                    for _i in 0..num_vertex {
                        let j = self.mem.u16(read);
                        read += 2; // Vertex
                        let m = self.mem.u16(read);
                        read += 2; // Tex Vertex
                        self.mem.set_u16(write, j);
                        write += 2; // Vertex
                        self.mem.set_u16(write, m);
                        write += 2; // Tex Vertex
                    }
                } else {
                    // Skip over this strip...
                    read += 4;
                    read += num_vertex as u32 * 4;
                }
            }

            // Go back and write the final num_triangle for this texture...
            self.mem.set_u16(num_write, num_triangle);
        }

        // Fill in the texture data...
        self.mem.set_u32(destination_buffer + SRF_TEXTURE_OFFSET, write - destination_buffer);
        read = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_TEXTURE_OFFSET);
        let texture_data = write;
        for _i in 0..MAX_ROOM_TEXTURE {
            // Clear it out...
            self.mem.set_u32(write, 0);
            self.mem.set_u32(write + 4, 0);
            self.mem[write + 4] = self.mem[read]; // Texture flags...
            read += 1;
            write += 8;
        }

        // Now write the heightmap data...
        let heightmap_data = write;
        self.mem.set_u32(destination_buffer + SRF_HEIGHTMAP_OFFSET, write - destination_buffer);
        self.room_heightmap_clear(heightmap_data);
        write += 2097152;

        // Go through each of the textures in the room...  Last two textures are reserved for water, and are never written into heightmap...
        read = triangle_data;
        for texture in 0..MAX_ROOM_TEXTURE - 2 {
            // Go through each triangle strip...
            let num_triangle = self.mem.u16(read);
            read += 2;
            for _i in 0..num_triangle {
                // Go through each vertex in strip...
                num_vertex = self.mem.u16(read);
                read += 2;
                for j in 0..num_vertex {
                    // Find coordinates for each vertex in the strip...
                    let m = self.mem.u16(read);
                    read += 4;
                    vertex_xyz[(j % 3) as usize] = vertex_data + m as u32 * 26;
                    // After 3 vertices are found, start adding to the heightmap...
                    if j > 1 {
                        // Does this texture get added to the heightmap?
                        if self.mem[texture_data + ((texture as u32) << 3) + 4] & ROOM_TEXTURE_FLAG_NOHEIGHT == 0 {
                            self.room_heightmap_triangle(heightmap_data, vertex_xyz[0], vertex_xyz[1], vertex_xyz[2]);
                        }
                    }
                }
            }
        }

        // !!!BAD!!!
        // !!!BAD!!!  Dump the heightmap...
        // !!!BAD!!!
        // !!!BAD!!!
        // !!!BAD!!!
        // !!!BAD!!!
        // Copy waypoint information...
        self.mem.set_u32(destination_buffer + SRF_WAYPOINT_OFFSET, write - destination_buffer);
        read = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_WAYPOINT_OFFSET);
        let num_waypoint = self.mem[read];
        read += 2;
        self.mem[write] = num_waypoint;
        write += 1;
        self.mem[write] = 0;
        write += 1; // Padding
        for _i in 0..num_waypoint as u16 {
            let x = self.sdf_read_unsigned_short(read) as i16;
            read += 2;
            let y = self.sdf_read_unsigned_short(read) as i16;
            read += 2;
            let mut fx = x as f32 * ONE_OVER_256;
            let mut fy = y as f32 * ONE_OVER_256;
            {
                angle = cosine * fx - sine * fy;
                fy = sine * fx + cosine * fy;
                fx = angle;
            }

            // Position xyz
            self.mem.set_f32(write, fx);
            write += 4;
            self.mem.set_f32(write, fy);
            write += 4;
        }
        for _i in 0..num_waypoint as u16 {
            for _j in 0..num_waypoint as u16 {
                self.mem[write] = self.mem[read];
                read += 1;
                write += 1;
            }
        }
        // Now spawn all of the objects...
        self.room_spawn_all(srf_file, rotation, door_wall_list, object_defeated_list, difficulty, seed, object_group);

        // Now generate all the volumetric edge line stuff (if we're doing pretty shadows)
        self.mem.set_u32(destination_buffer + SRF_EDGE_LINE_OFFSET, write - destination_buffer);
        self.mem.set_u16(write, 0);
        if self.display.volumetric_shadows_on {
            read = triangle_data;
            for texture in 0..MAX_ROOM_TEXTURE - 2 {
                // Go through each triangle strip...
                let num_triangle = self.mem.u16(read);
                read += 2;
                for _i in 0..num_triangle {
                    // Go through each vertex in strip...
                    num_vertex = self.mem.u16(read);
                    read += 2;
                    for j in 0..num_vertex {
                        // Make list of vertices in each strip...
                        vertex[(j % 3) as usize] = self.mem.u16(read);
                        read += 4;

                        // After 3 vertices are found, start adding to the heightmap...
                        if j > 1 {
                            // Does this texture get volumetric shadows?
                            if self.mem[texture_data + ((texture as u32) << 3) + 4]
                                & (ROOM_TEXTURE_FLAG_NODRAW | ROOM_TEXTURE_FLAG_NOSHADOW)
                                == 0
                            {
                                self.room_edge_line_add(write, vertex[0], vertex[1], vertex[2]);
                                self.room_edge_line_add(write, vertex[1], vertex[2], vertex[0]);
                                self.room_edge_line_add(write, vertex[2], vertex[0], vertex[1]);
                            }
                        }
                    }
                }
            }
        }

        // Figger the lowest z value in the room...
        if self.display.volumetric_shadows_on {
            read = vertex_data;
            self.mem.set_f32(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ + 12, 0.0);
            for _i in 0..self.room.global_num_vertex {
                let fz = self.mem.f32(read + 8);
                self.mem.set_f32(
                    GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ + 12,
                    if fz < self.mem.f32(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ + 12) {
                        fz
                    } else {
                        self.mem.f32(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ + 12)
                    },
                );
                read += 26;
            }
            self.mem.set_f32(
                GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ + 12,
                self.mem.f32(GLOBAL_VOLUMETRIC_SHADOW_VECTOR_XYZZ + 12) - 0.1,
            );
        }

        // Unseed the random number generator...
        self.random.next_random = old_seed;

        self.mem.leave(stack);
        true
    }

    /// This function finds the center xyz position of a given wall...  Returns TRUE if it worked
    /// and fills in the values of center_xyz[]...  Returns FALSE if it failed...
    pub fn room_find_wall_center(
        &mut self,
        data: Ptr,
        rotation: u16,
        mut wall: u16,
        center_xyz: Ptr,
        offset_xyz: Ptr,
        mut normal_add: f32,
    ) -> bool {
        // Generate the rotation information...
        let angle = rotation as f32 * (2.0 * PI / 65536.0);
        let sine = sin(angle);
        let cosine = cos(angle);
        let x = self.mem.f32(offset_xyz);
        let y = self.mem.f32(offset_xyz + 4);
        let z = self.mem.f32(offset_xyz + 8);

        // Start to read the SRF file...
        let mut vertex_data = data + self.sdf_read_unsigned_int(data + SRF_VERTEX_OFFSET);
        vertex_data += 2;
        let mut exterior_wall_data = data + self.sdf_read_unsigned_int(data + SRF_EXTERIOR_WALL_OFFSET);
        let num_exterior_wall = self.sdf_read_unsigned_short(exterior_wall_data);
        exterior_wall_data += 2;
        let mut temp_xyz: [f32; 3] = [0.0; 3];
        let mut vertex_xyz: [f32; 3] = [0.0; 3];
        let mut side_xy: [f32; 2] = [0.0; 2];
        let last_vertex: u16;
        if wall < num_exterior_wall {
            let vertex = self.sdf_read_unsigned_short(exterior_wall_data + 3 * wall as u32);
            if wall == 0 {
                last_vertex = self.sdf_read_unsigned_short(exterior_wall_data + 3 * num_exterior_wall as u32 - 3);
            } else {
                wall -= 1;
                last_vertex = self.sdf_read_unsigned_short(exterior_wall_data + 3 * wall as u32);
            }
            {
                temp_xyz[X] =
                    self.sdf_read_unsigned_short(vertex_data + last_vertex as u32 * 6) as i16 as f32 * ONE_OVER_256;
                temp_xyz[Y] =
                    self.sdf_read_unsigned_short(vertex_data + last_vertex as u32 * 6 + 2) as i16 as f32 * ONE_OVER_256;
                temp_xyz[Z] =
                    self.sdf_read_unsigned_short(vertex_data + last_vertex as u32 * 6 + 4) as i16 as f32 * ONE_OVER_256;
                vertex_xyz[X] = cosine * temp_xyz[X] - sine * temp_xyz[Y] + x;
                vertex_xyz[Y] = sine * temp_xyz[X] + cosine * temp_xyz[Y] + y;
                vertex_xyz[Z] = temp_xyz[Z] + z;
            }
            self.mem.set_f32(center_xyz, vertex_xyz[X]);
            self.mem.set_f32(center_xyz + 4, vertex_xyz[Y]);
            self.mem.set_f32(center_xyz + 8, vertex_xyz[Z]);
            {
                temp_xyz[X] =
                    self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6) as i16 as f32 * ONE_OVER_256;
                temp_xyz[Y] =
                    self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6 + 2) as i16 as f32 * ONE_OVER_256;
                temp_xyz[Z] =
                    self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6 + 4) as i16 as f32 * ONE_OVER_256;
                vertex_xyz[X] = cosine * temp_xyz[X] - sine * temp_xyz[Y] + x;
                vertex_xyz[Y] = sine * temp_xyz[X] + cosine * temp_xyz[Y] + y;
                vertex_xyz[Z] = temp_xyz[Z] + z;
            }
            if normal_add > 0.001 {
                side_xy[X] = vertex_xyz[Y] - self.mem.f32(center_xyz + 4);
                side_xy[Y] = -(vertex_xyz[X] - self.mem.f32(center_xyz));
                let distance = sqrt(side_xy[X] * side_xy[X] + side_xy[Y] * side_xy[Y]) + 0.0000001;
                normal_add /= distance;
                self.mem.set_f32(center_xyz, self.mem.f32(center_xyz) + vertex_xyz[X]);
                self.mem.set_f32(center_xyz + 4, self.mem.f32(center_xyz + 4) + vertex_xyz[Y]);
                self.mem.set_f32(center_xyz + 8, self.mem.f32(center_xyz + 8) + vertex_xyz[Z]);
                self.mem.set_f32(center_xyz, self.mem.f32(center_xyz) * 0.5);
                self.mem.set_f32(center_xyz + 4, self.mem.f32(center_xyz + 4) * 0.5);
                self.mem.set_f32(center_xyz + 8, self.mem.f32(center_xyz + 8) * 0.5);
                self.mem.set_f32(center_xyz, self.mem.f32(center_xyz) + (side_xy[X] * normal_add));
                self.mem.set_f32(center_xyz + 4, self.mem.f32(center_xyz + 4) + (side_xy[Y] * normal_add));
                self.map.map_room_door_spin =
                    (f64::atan2(side_xy[Y] as f64, side_xy[X] as f64) * 10430.37835047) as i32 as i16 as u16 + 32768;
                return true;
            }
            self.mem.set_f32(center_xyz, self.mem.f32(center_xyz) + vertex_xyz[X]);
            self.mem.set_f32(center_xyz + 4, self.mem.f32(center_xyz + 4) + vertex_xyz[Y]);
            self.mem.set_f32(center_xyz + 8, self.mem.f32(center_xyz + 8) + vertex_xyz[Z]);
            self.mem.set_f32(center_xyz, self.mem.f32(center_xyz) * 0.5);
            self.mem.set_f32(center_xyz + 4, self.mem.f32(center_xyz + 4) * 0.5);
            self.mem.set_f32(center_xyz + 8, self.mem.f32(center_xyz + 8) * 0.5);
            return true;
        }
        self.mem.set_f32(center_xyz, x);
        self.mem.set_f32(center_xyz + 4, y);
        self.mem.set_f32(center_xyz + 8, z);
        false
    }

    /// This function returns the best wall for sticking a door in for a given SRF file and
    /// a direction out of the room...  Walls_to_not_use is a list of 5 walls that already
    /// have doors in 'em...   Returns 255 if there weren't any good walls...  vector_xy should
    /// be of unit length...
    pub fn room_find_best_wall(
        &self,
        data: Ptr,
        allow_bottom_doors: bool,
        rotation: u16,
        vector_xy: Ptr,
        walls_to_not_use: Ptr,
    ) -> u8 {
        // Generate the rotation information...
        let angle = rotation as f32 * (2.0 * PI / 65536.0);
        let sine = sin(angle);
        let cosine = cos(angle);
        let x: f32 = 0.0;
        let y: f32 = 0.0;
        let z: f32 = 0.0;

        // Start to read the SRF file...
        let mut vertex_data = data + self.sdf_read_unsigned_int(data + SRF_VERTEX_OFFSET);
        vertex_data += 2;
        let mut exterior_wall_data = data + self.sdf_read_unsigned_int(data + SRF_EXTERIOR_WALL_OFFSET);
        let num_exterior_wall = self.sdf_read_unsigned_short(exterior_wall_data);
        exterior_wall_data += 2;
        let mut read = exterior_wall_data;

        // Go through each wall segment...
        let mut best_wall: u16 = 255;
        let mut best_dot: f32 = 0.707;
        let mut vertex = self.sdf_read_unsigned_short(read + 3 * num_exterior_wall as u32 - 3);
        let mut temp_xyz: [f32; 3] = [0.0; 3];
        let mut vertex_xyz: [f32; 3] = [0.0; 3];
        let mut last_vertex_xyz: [f32; 3] = [0.0; 3];
        let mut wall_xy: [f32; 2] = [0.0; 2];
        let mut side_xy: [f32; 2] = [0.0; 2];
        for i in 0..num_exterior_wall {
            let last_vertex = vertex;
            vertex = self.sdf_read_unsigned_short(read);
            read += 2;
            let door_flags = self.mem[read];
            read += 1;

            if door_flags & 15 >= ROOM_WALL_FLAG_LOW_DOOR {
                // Flagged as possible door...  Make sure it's not in our do-not-use list...
                let mut keep_going = true;
                for j in 0..5u16 {
                    if i == self.mem[walls_to_not_use + j as u32] as u16 {
                        keep_going = false;
                    }
                }
                if keep_going {
                    // Check the dot product, of the wall side normal & the supplied vector to
                    // see if this is the best wall...
                    {
                        temp_xyz[X] = self.sdf_read_unsigned_short(vertex_data + last_vertex as u32 * 6) as i16 as f32
                            * ONE_OVER_256;
                        temp_xyz[Y] = self.sdf_read_unsigned_short(vertex_data + last_vertex as u32 * 6 + 2) as i16
                            as f32
                            * ONE_OVER_256;
                        temp_xyz[Z] = self.sdf_read_unsigned_short(vertex_data + last_vertex as u32 * 6 + 4) as i16
                            as f32
                            * ONE_OVER_256;
                        vertex_xyz[X] = cosine * temp_xyz[X] - sine * temp_xyz[Y] + x;
                        vertex_xyz[Y] = sine * temp_xyz[X] + cosine * temp_xyz[Y] + y;
                        vertex_xyz[Z] = temp_xyz[Z] + z;
                    }
                    last_vertex_xyz[X] = vertex_xyz[X];
                    last_vertex_xyz[Y] = vertex_xyz[Y];
                    last_vertex_xyz[Z] = vertex_xyz[Z];
                    {
                        temp_xyz[X] =
                            self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6) as i16 as f32 * ONE_OVER_256;
                        temp_xyz[Y] = self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6 + 2) as i16 as f32
                            * ONE_OVER_256;
                        temp_xyz[Z] = self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6 + 4) as i16 as f32
                            * ONE_OVER_256;
                        vertex_xyz[X] = cosine * temp_xyz[X] - sine * temp_xyz[Y] + x;
                        vertex_xyz[Y] = sine * temp_xyz[X] + cosine * temp_xyz[Y] + y;
                        vertex_xyz[Z] = temp_xyz[Z] + z;
                    }
                    wall_xy[X] = vertex_xyz[X] - last_vertex_xyz[X];
                    wall_xy[Y] = vertex_xyz[Y] - last_vertex_xyz[Y];
                    side_xy[X] = wall_xy[Y];
                    side_xy[Y] = -wall_xy[X];
                    let distance = sqrt(side_xy[X] * side_xy[X] + side_xy[Y] * side_xy[Y]) + 0.000001;
                    side_xy[X] /= distance;
                    side_xy[Y] /= distance;
                    let dot = side_xy[X] * self.mem.f32(vector_xy) + side_xy[Y] * self.mem.f32(vector_xy + 4);
                    if dot > best_dot && ((vertex_xyz[Z] > -1.0 && last_vertex_xyz[Z] > -1.0) || allow_bottom_doors) {
                        best_wall = i;
                        best_dot = dot;
                    }
                }
            }
        }
        if best_wall < 255 {
            return best_wall as u8;
        }
        255
    }

    /// This function draws a compressed (.SRF) room...  Used for the minimap, and also for
    /// the room editor tool.
    pub fn room_draw_srf(&mut self, x: f32, y: f32, z: f32, data: Ptr, color_rgb: Ptr, rotation: u16, mut mode: u8) {
        let stack = self.mem.enter();
        let temp_xyz = self.mem.alloca(12); // [f32; 3]
        let vertex_xyz = self.mem.alloca(12); // [f32; 3]
        let center_xyz = self.mem.alloca(12); // [f32; 3]

        // Figger our mode stuff...
        let mut submode = mode & 15; // 0 = Normal, 1 = Crosshairs, 2 = Dual crosshairs
        let workmode = submode; // 0 = Vertex, 1 = Waypoint, 2 = Bridge, 3 = Object group
        mode &= 240;
        if mode == ROOM_MODE_GRID || mode == ROOM_MODE_OBJECT_GROUP {
            submode = 0; // Low 15 bits interpretted as workmode when we're in grid/object mode...
        }

        // Generate the rotation information...
        let mut angle = rotation as f32 * (2.0 * PI / 65536.0);
        let sine = sin(angle);
        let cosine = cos(angle);

        // Pick our color...
        self.display_color(color_rgb);

        // Start to read the SRF file...
        let mut minimap_data = data + self.sdf_read_unsigned_int(data + SRF_MINIMAP_OFFSET);
        let num_minimap_triangle = self.sdf_read_unsigned_short(minimap_data);
        minimap_data += 2;
        let mut vertex_data = data + self.sdf_read_unsigned_int(data + SRF_VERTEX_OFFSET);
        let num_vertex = self.sdf_read_unsigned_short(vertex_data);
        vertex_data += 2;
        let mut j: u16 = 0;

        // Draw the room for the minimap...
        if mode == ROOM_MODE_MINIMAP {
            // Draw the minimap geometry...
            for i in 0..num_minimap_triangle {
                display_start_fan();
                j = self.sdf_read_unsigned_short(minimap_data + i as u32 * 6);
                {
                    self.mem.set_f32(
                        temp_xyz,
                        self.sdf_read_unsigned_short(vertex_data + j as u32 * 6) as i16 as f32 * ONE_OVER_256,
                    );
                    self.mem.set_f32(
                        temp_xyz + 4,
                        self.sdf_read_unsigned_short(vertex_data + j as u32 * 6 + 2) as i16 as f32 * ONE_OVER_256,
                    );
                    self.mem.set_f32(
                        temp_xyz + 8,
                        self.sdf_read_unsigned_short(vertex_data + j as u32 * 6 + 4) as i16 as f32 * ONE_OVER_256,
                    );
                    self.mem
                        .set_f32(vertex_xyz, cosine * self.mem.f32(temp_xyz) - sine * self.mem.f32(temp_xyz + 4) + x);
                    self.mem.set_f32(
                        vertex_xyz + 4,
                        sine * self.mem.f32(temp_xyz) + cosine * self.mem.f32(temp_xyz + 4) + y,
                    );
                    self.mem.set_f32(vertex_xyz + 8, self.mem.f32(temp_xyz + 8) + z);
                }
                self.display_vertex(vertex_xyz);
                j = self.sdf_read_unsigned_short(minimap_data + i as u32 * 6 + 2);
                {
                    self.mem.set_f32(
                        temp_xyz,
                        self.sdf_read_unsigned_short(vertex_data + j as u32 * 6) as i16 as f32 * ONE_OVER_256,
                    );
                    self.mem.set_f32(
                        temp_xyz + 4,
                        self.sdf_read_unsigned_short(vertex_data + j as u32 * 6 + 2) as i16 as f32 * ONE_OVER_256,
                    );
                    self.mem.set_f32(
                        temp_xyz + 8,
                        self.sdf_read_unsigned_short(vertex_data + j as u32 * 6 + 4) as i16 as f32 * ONE_OVER_256,
                    );
                    self.mem
                        .set_f32(vertex_xyz, cosine * self.mem.f32(temp_xyz) - sine * self.mem.f32(temp_xyz + 4) + x);
                    self.mem.set_f32(
                        vertex_xyz + 4,
                        sine * self.mem.f32(temp_xyz) + cosine * self.mem.f32(temp_xyz + 4) + y,
                    );
                    self.mem.set_f32(vertex_xyz + 8, self.mem.f32(temp_xyz + 8) + z);
                }
                self.display_vertex(vertex_xyz);
                j = self.sdf_read_unsigned_short(minimap_data + i as u32 * 6 + 4);
                {
                    self.mem.set_f32(
                        temp_xyz,
                        self.sdf_read_unsigned_short(vertex_data + j as u32 * 6) as i16 as f32 * ONE_OVER_256,
                    );
                    self.mem.set_f32(
                        temp_xyz + 4,
                        self.sdf_read_unsigned_short(vertex_data + j as u32 * 6 + 2) as i16 as f32 * ONE_OVER_256,
                    );
                    self.mem.set_f32(
                        temp_xyz + 8,
                        self.sdf_read_unsigned_short(vertex_data + j as u32 * 6 + 4) as i16 as f32 * ONE_OVER_256,
                    );
                    self.mem
                        .set_f32(vertex_xyz, cosine * self.mem.f32(temp_xyz) - sine * self.mem.f32(temp_xyz + 4) + x);
                    self.mem.set_f32(
                        vertex_xyz + 4,
                        sine * self.mem.f32(temp_xyz) + cosine * self.mem.f32(temp_xyz + 4) + y,
                    );
                    self.mem.set_f32(vertex_xyz + 8, self.mem.f32(temp_xyz + 8) + z);
                }
                self.display_vertex(vertex_xyz);
                display_end();
            }
        }
        let mut perp_xyz: [f32; 3] = [0.0; 3];
        let mut num_object: u16;
        let mut m: u16 = 0;
        let mut best_data: Ptr = NULL;
        let mut search_data: Ptr = NULL;
        let mut new_y: f32;
        let mut new_d: f32;
        let mut new_x: f32;
        if DEVTOOL {
            let mut exterior_wall_data = data + self.sdf_read_unsigned_int(data + SRF_EXTERIOR_WALL_OFFSET);
            let num_exterior_wall = self.sdf_read_unsigned_short(exterior_wall_data);
            exterior_wall_data += 2;
            let mut tex_vertex_data = data + self.sdf_read_unsigned_int(data + SRF_TEX_VERTEX_OFFSET);
            tex_vertex_data += 2;
            let mut triangle_data = data + self.sdf_read_unsigned_int(data + SRF_TRIANGLE_OFFSET);
            let mut waypoint_data = data + self.sdf_read_unsigned_int(data + SRF_WAYPOINT_OFFSET);
            let num_waypoint = self.mem[waypoint_data];
            waypoint_data += 2;
            let mut waypoint_line_data =
                waypoint_data + num_waypoint as u32 * 4 + num_waypoint as u32 * num_waypoint as u32;
            let num_waypoint_line = self.sdf_read_unsigned_short(waypoint_line_data);
            waypoint_line_data += 2;
            let mut bridge_data = data + self.sdf_read_unsigned_int(data + SRF_BRIDGE_OFFSET);
            let num_bridge = self.mem[bridge_data] as u16;
            bridge_data += 2;
            let mut object_group_data = data + self.sdf_read_unsigned_int(data + SRF_OBJECT_GROUP_OFFSET);
            let num_group = self.sdf_read_unsigned_short(object_group_data);
            object_group_data += 2;

            // Draw the xy grid...
            if mode == ROOM_MODE_GRID {
                // Horizontal lines...
                display_texture_off();
                self.mem.set_f32(vertex_xyz + 8, 0.0);
                let mut gy: f32 = -100.0;
                while gy < 101.0 {
                    display_start_line();
                    self.mem.set_f32(vertex_xyz + 4, gy);
                    self.mem.set_f32(vertex_xyz, -100.0);
                    self.display_vertex(vertex_xyz);
                    self.mem.set_f32(vertex_xyz, 100.0);
                    self.display_vertex(vertex_xyz);
                    display_end();
                    gy += 10.0;
                }
                // Vertical lines...
                let mut gx: f32 = -100.0;
                while gx < 101.0 {
                    display_start_line();
                    self.mem.set_f32(vertex_xyz, gx);
                    self.mem.set_f32(vertex_xyz + 4, -100.0);
                    self.display_vertex(vertex_xyz);
                    self.mem.set_f32(vertex_xyz + 4, 100.0);
                    self.display_vertex(vertex_xyz);
                    display_end();
                    gx += 10.0;
                }
                display_texture_on();

                // Handle box selection of vertices...  Other stuff too...
                if self.room.plopping_bridge && self.input.mouse_down[BUTTON0] == 0 {
                    self.room_srf_add_bridge(
                        data,
                        self.mem.f32(SELECT_CENTER_XYZ),
                        self.mem.f32(SELECT_CENTER_XYZ + 4),
                        self.mem.f32(SELECT_OFFSET_XYZ),
                        self.mem.f32(SELECT_OFFSET_XYZ + 4),
                    );
                    self.room.plopping_bridge = false;
                }
                if self.render.selection_close_type == BORDER_SELECT {
                    if workmode == ROOM_WORKMODE_VERTEX {
                        for i in 0..num_vertex {
                            if !self.room_select_inlist(i) {
                                {
                                    self.mem.set_f32(
                                        temp_xyz,
                                        self.sdf_read_unsigned_short(vertex_data + i as u32 * 6) as i16 as f32
                                            * ONE_OVER_256,
                                    );
                                    self.mem.set_f32(
                                        temp_xyz + 4,
                                        self.sdf_read_unsigned_short(vertex_data + i as u32 * 6 + 2) as i16 as f32
                                            * ONE_OVER_256,
                                    );
                                    self.mem.set_f32(
                                        temp_xyz + 8,
                                        self.sdf_read_unsigned_short(vertex_data + i as u32 * 6 + 4) as i16 as f32
                                            * ONE_OVER_256,
                                    );
                                    self.mem.set_f32(
                                        vertex_xyz,
                                        cosine * self.mem.f32(temp_xyz) - sine * self.mem.f32(temp_xyz + 4) + x,
                                    );
                                    self.mem.set_f32(
                                        vertex_xyz + 4,
                                        sine * self.mem.f32(temp_xyz) + cosine * self.mem.f32(temp_xyz + 4) + y,
                                    );
                                    self.mem.set_f32(vertex_xyz + 8, self.mem.f32(temp_xyz + 8) + z);
                                }
                                (new_x, new_y) = self.render_get_point_xy(
                                    self.mem.f32(vertex_xyz),
                                    self.mem.f32(vertex_xyz + 4),
                                    self.mem.f32(vertex_xyz + 8),
                                );
                                if new_x > self.render.selection_box_tl[X]
                                    && new_x < self.render.selection_box_br[X]
                                    && new_y > self.render.selection_box_tl[Y]
                                    && new_y < self.render.selection_box_br[Y]
                                {
                                    self.room_select_add(i, vertex_data + i as u32 * 6, 3);
                                }
                            }
                        }
                    }
                } else if self.render.selection_close_type == BORDER_CROSS_HAIRS {
                    self.room_get_point_xyz(
                        (self.input.mouse_x - self.script.script_window_x) / self.render.script_window_w,
                        (self.input.mouse_y - self.script.script_window_y) / self.render.script_window_h,
                        SELECT_CENTER_XYZ,
                        SELECT_CENTER_XYZ + 4,
                        SELECT_CENTER_XYZ + 8,
                        100.0,
                        (self.input.key_down[SCANCODE_LCTRL] || self.input.key_down[SCANCODE_RCTRL]) as u8 != 0,
                        (self.input.key_down[SCANCODE_LSHIFT] || self.input.key_down[SCANCODE_RSHIFT]) as u8 != 0,
                    );
                } else if self.render.selection_close_type == BORDER_MOVE {
                    if self.render.select_move_on {
                        // Working on movement...  Center xyz should've been magically set by now...
                        self.room_get_point_xyz(
                            (self.input.mouse_x - self.script.script_window_x) / self.render.script_window_w,
                            (self.input.mouse_y - self.script.script_window_y) / self.render.script_window_h,
                            SELECT_OFFSET_XYZ,
                            SELECT_OFFSET_XYZ + 4,
                            SELECT_OFFSET_XYZ + 8,
                            100.0,
                            (self.input.key_down[SCANCODE_LCTRL] || self.input.key_down[SCANCODE_RCTRL]) as u8 != 0,
                            (self.input.key_down[SCANCODE_LSHIFT] || self.input.key_down[SCANCODE_RSHIFT]) as u8 != 0,
                        );
                        self.room_srf_move();
                        if self.render.selection_move == MOVE_MODE_BRIDGE_PLOP {
                            self.room.plopping_bridge = true;
                        }
                    } else {
                        // Done with movement
                        self.room_get_point_xyz(
                            (self.input.mouse_x - self.script.script_window_x) / self.render.script_window_w,
                            (self.input.mouse_y - self.script.script_window_y) / self.render.script_window_h,
                            SELECT_CENTER_XYZ,
                            SELECT_CENTER_XYZ + 4,
                            SELECT_CENTER_XYZ + 8,
                            100.0,
                            (self.input.key_down[SCANCODE_LCTRL] || self.input.key_down[SCANCODE_RCTRL]) as u8 != 0,
                            (self.input.key_down[SCANCODE_LSHIFT] || self.input.key_down[SCANCODE_RSHIFT]) as u8 != 0,
                        );
                        self.mem.set_f32(SELECT_CENTER_XYZ + 8, 0.0);
                        self.mem.set_f32(SELECT_OFFSET_XYZ, self.mem.f32(SELECT_CENTER_XYZ));
                        self.mem.set_f32(SELECT_OFFSET_XYZ + 4, self.mem.f32(SELECT_CENTER_XYZ + 4));
                        self.mem.set_f32(SELECT_OFFSET_XYZ + 8, self.mem.f32(SELECT_CENTER_XYZ + 8));
                        self.room_select_update_xyz();
                    }
                } else if self.render.selection_close_type == BORDER_POINT_PICK {
                    let mut best_vertex: u16 = 65535;
                    let mut best_depth: f32 = 99999.0;
                    let mut k: u16 = 0;

                    if workmode == ROOM_WORKMODE_VERTEX {
                        // Selecting vertices
                        search_data = vertex_data; // Start of item coordinates
                        j = 6; // Size of each item
                        k = num_vertex; // Number of items to check
                        m = 3; // Number of axes for each item...  (2 or 3)
                    }
                    if workmode == ROOM_WORKMODE_WAYPOINT {
                        search_data = waypoint_data; // Start of item coordinates
                        j = 4; // Size of each item
                        k = num_waypoint as u16; // Number of items to check
                        m = 2; // Number of axes for each item...  (2 or 3)
                    }
                    if workmode == ROOM_WORKMODE_BRIDGE {
                        search_data = bridge_data; // Start of item coordinates
                        j = 4; // Size of each item
                        k = num_bridge * 2; // Number of items to check
                        m = 2; // Number of axes for each item...  (2 or 3)
                    }
                    if workmode == ROOM_WORKMODE_OBJECT {
                        search_data = object_group_data; // Start of item coordinates
                        j = 22; // Size of each item
                        k = 0; // Number of items to check
                        m = 3; // Number of axes for each item...  (2 or 3)
                        if self.room.global_room_active_group < num_group {
                            // Skip through data to get to the current group...
                            for _i in 0..self.room.global_room_active_group {
                                num_object = self.sdf_read_unsigned_short(search_data);
                                search_data += 2;
                                search_data += 22 * num_object as u32;
                            }
                            k = self.sdf_read_unsigned_short(search_data);
                            search_data += 2;
                            search_data += 16; // Skip name & other data...
                        }
                    }

                    // Look through the coordinates
                    for i in 0..k {
                        if !self.room_select_inlist(i) {
                            self.mem.set_f32(
                                temp_xyz,
                                self.sdf_read_unsigned_short(search_data) as i16 as f32 * ONE_OVER_256,
                            );
                            self.mem.set_f32(
                                temp_xyz + 4,
                                self.sdf_read_unsigned_short(search_data + 2) as i16 as f32 * ONE_OVER_256,
                            );
                            self.mem.set_f32(temp_xyz + 8, 0.0);
                            if m == 3 {
                                self.mem.set_f32(
                                    temp_xyz + 8,
                                    self.sdf_read_unsigned_short(search_data + 4) as i16 as f32 * ONE_OVER_256,
                                );
                            }
                            (new_x, new_y, new_d) = self.render_get_point_xyd(
                                self.mem.f32(temp_xyz),
                                self.mem.f32(temp_xyz + 4),
                                self.mem.f32(temp_xyz + 8),
                            );
                            new_x -= self.input.mouse_x;
                            new_y -= self.input.mouse_y;
                            new_x = sqrt(new_x * new_x + new_y * new_y);
                            if new_x < 5.0 && new_d < best_depth {
                                best_depth = new_d;
                                best_vertex = i;
                                best_data = search_data;
                            }
                        }
                        search_data += j as u32;
                    }
                    if best_vertex != 65535 {
                        self.room_select_add(best_vertex, best_data, m as u8);
                    }
                } else if self.render.selection_close_type == BORDER_SPECIAL_SELECT_ALL {
                    if workmode == ROOM_WORKMODE_VERTEX {
                        for i in 0..num_vertex {
                            if !self.room_select_inlist(i) {
                                self.room_select_add(i, vertex_data + i as u32 * 6, 3);
                            }
                        }
                    }
                    self.render.selection_close_type = 0;
                } else if self.render.selection_close_type == BORDER_SPECIAL_SELECT_INVERT {
                    if workmode == ROOM_WORKMODE_VERTEX {
                        for i in 0..num_vertex {
                            if !self.room_select_inlist(i) {
                                self.room_select_add(i, vertex_data + i as u32 * 6, 3);
                            } else {
                                // Items with a NULL data get removed later
                                self.mem.set_u32(ROOM_SELECT_DATA + self.room.room_select_index as u32 * 4, NULL);
                            }
                        }
                        let mut i: u16 = 0;
                        while i < self.room.room_select_num {
                            if self.mem.u32(ROOM_SELECT_DATA + i as u32 * 4) == NULL {
                                self.room_select_remove(i);
                                i -= 1;
                            }
                            i += 1;
                        }
                    }
                    self.render.selection_close_type = 0;
                } else if self.render.selection_close_type == BORDER_SPECIAL_SELECT_CONNECTED {
                    if workmode == ROOM_WORKMODE_VERTEX {
                        // Flag all of our original vertices
                        for i in 0..self.room.room_select_num {
                            self.room.room_select_flag[i as usize] = 1;
                        }
                        // Go through each triangle, looking for vertices that are selected...
                        search_data = triangle_data;
                        for _j in 0..MAX_ROOM_TEXTURE {
                            let num_triangle = self.sdf_read_unsigned_short(search_data);
                            search_data += 2;
                            for _k in 0..num_triangle {
                                let mut found_connection = false;
                                for _m in 0..3u16 {
                                    let vertex = self.sdf_read_unsigned_short(search_data);
                                    search_data += 4;
                                    if self.room_select_inlist(vertex)
                                        && self.room.room_select_flag[self.room.room_select_index as usize] != 0
                                    {
                                        found_connection = true;
                                    }
                                }
                                if found_connection {
                                    search_data -= 12;
                                    for _m in 0..3u16 {
                                        let vertex = self.sdf_read_unsigned_short(search_data);
                                        search_data += 4;
                                        if !self.room_select_inlist(vertex) {
                                            self.room_select_add(vertex, vertex_data + vertex as u32 * 6, 3);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    self.render.selection_close_type = 0;
                }
            }
            // Draw the room vertices...
            if mode == ROOM_MODE_VERTEX {
                display_texture_off();
                for i in 0..num_vertex {
                    {
                        self.mem.set_f32(
                            temp_xyz,
                            self.sdf_read_unsigned_short(vertex_data + i as u32 * 6) as i16 as f32 * ONE_OVER_256,
                        );
                        self.mem.set_f32(
                            temp_xyz + 4,
                            self.sdf_read_unsigned_short(vertex_data + i as u32 * 6 + 2) as i16 as f32 * ONE_OVER_256,
                        );
                        self.mem.set_f32(
                            temp_xyz + 8,
                            self.sdf_read_unsigned_short(vertex_data + i as u32 * 6 + 4) as i16 as f32 * ONE_OVER_256,
                        );
                        self.mem.set_f32(
                            vertex_xyz,
                            cosine * self.mem.f32(temp_xyz) - sine * self.mem.f32(temp_xyz + 4) + x,
                        );
                        self.mem.set_f32(
                            vertex_xyz + 4,
                            sine * self.mem.f32(temp_xyz) + cosine * self.mem.f32(temp_xyz + 4) + y,
                        );
                        self.mem.set_f32(vertex_xyz + 8, self.mem.f32(temp_xyz + 8) + z);
                    }
                    let mut inlist = false;
                    if self.room_select_inlist(i)
                        && self.mem.u32(ROOM_SELECT_DATA + self.room.room_select_index as u32 * 4)
                            == vertex_data + i as u32 * 6
                    {
                        inlist = true;
                    }
                    if inlist {
                        self.display_riser_marker(
                            WHITE,
                            self.mem.f32(vertex_xyz),
                            self.mem.f32(vertex_xyz + 4),
                            self.mem.f32(vertex_xyz + 8),
                            1.0,
                        );
                    } else {
                        self.display_riser_marker(
                            color_rgb,
                            self.mem.f32(vertex_xyz),
                            self.mem.f32(vertex_xyz + 4),
                            self.mem.f32(vertex_xyz + 8),
                            1.0,
                        );
                    }
                }
                display_texture_on();
            }
            // Draw the room triangles...
            if mode == ROOM_MODE_TRIANGLE {
                display_texture_on();
                for i in 0..MAX_ROOM_TEXTURE {
                    if i == 30 {
                        display_blend_trans();
                        self.mem[COLOR_TEMP] = 0;
                        self.mem[COLOR_TEMP + 1] = 0;
                        self.mem[COLOR_TEMP + 2] = 250;
                        self.mem[COLOR_TEMP + 3] =
                            (80.0 + sin((self.engine.main_video_frame & 63) as f32 * 0.0490859375) * 64.0) as i32 as u8;
                        self.display_color_alpha(COLOR_TEMP);
                        display_zbuffer_write_off();
                    }
                    display_pick_texture(self.room.room_editor_texture[i as usize]);
                    let num_triangle = self.sdf_read_unsigned_short(triangle_data);
                    triangle_data += 2;
                    for _j in 0..num_triangle {
                        display_start_fan();
                        for _k in 0..3u16 {
                            let vertex = self.sdf_read_unsigned_short(triangle_data);
                            triangle_data += 2;
                            let tex_vertex = self.sdf_read_unsigned_short(triangle_data);
                            triangle_data += 2;
                            {
                                self.mem.set_f32(
                                    vertex_xyz,
                                    self.sdf_read_unsigned_short(tex_vertex_data + tex_vertex as u32 * 4) as i16 as f32
                                        * ONE_OVER_256,
                                );
                                self.mem.set_f32(
                                    vertex_xyz + 4,
                                    self.sdf_read_unsigned_short(tex_vertex_data + tex_vertex as u32 * 4 + 2) as i16
                                        as f32
                                        * ONE_OVER_256,
                                );
                                self.mem.set_f32(vertex_xyz + 8, 0.0);
                            }
                            self.display_texpos(vertex_xyz);
                            {
                                self.mem.set_f32(
                                    temp_xyz,
                                    self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6) as i16 as f32
                                        * ONE_OVER_256,
                                );
                                self.mem.set_f32(
                                    temp_xyz + 4,
                                    self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6 + 2) as i16 as f32
                                        * ONE_OVER_256,
                                );
                                self.mem.set_f32(
                                    temp_xyz + 8,
                                    self.sdf_read_unsigned_short(vertex_data + vertex as u32 * 6 + 4) as i16 as f32
                                        * ONE_OVER_256,
                                );
                                self.mem.set_f32(
                                    vertex_xyz,
                                    cosine * self.mem.f32(temp_xyz) - sine * self.mem.f32(temp_xyz + 4) + x,
                                );
                                self.mem.set_f32(
                                    vertex_xyz + 4,
                                    sine * self.mem.f32(temp_xyz) + cosine * self.mem.f32(temp_xyz + 4) + y,
                                );
                                self.mem.set_f32(vertex_xyz + 8, self.mem.f32(temp_xyz + 8) + z);
                            }
                            self.display_vertex(vertex_xyz);
                        }
                        display_end();
                    }
                }
                display_blend_off();
                self.display_color(color_rgb);
                display_zbuffer_write_on();
            }
            // Draw the room exterior wall chain...
            if mode == ROOM_MODE_EXTERIOR_WALL && num_exterior_wall != 0 {
                display_zbuffer_off();
                display_texture_off();
                j = 0;
                for i in 0..num_exterior_wall + 1 {
                    let k = j; // Last vertex
                    j = self.sdf_read_unsigned_short(exterior_wall_data + 3 * (i % num_exterior_wall) as u32); // Current vertex
                    let flags = self.mem[exterior_wall_data + 3 * (i % num_exterior_wall) as u32 + 2]; // Flags for current vertex

                    if i > 0 {
                        // Draw the wall line...
                        self.display_color(color_rgb);
                        display_start_line();
                        {
                            self.mem.set_f32(
                                temp_xyz,
                                self.sdf_read_unsigned_short(vertex_data + k as u32 * 6) as i16 as f32 * ONE_OVER_256,
                            );
                            self.mem.set_f32(
                                temp_xyz + 4,
                                self.sdf_read_unsigned_short(vertex_data + k as u32 * 6 + 2) as i16 as f32
                                    * ONE_OVER_256,
                            );
                            self.mem.set_f32(
                                temp_xyz + 8,
                                self.sdf_read_unsigned_short(vertex_data + k as u32 * 6 + 4) as i16 as f32
                                    * ONE_OVER_256,
                            );
                            self.mem.set_f32(
                                vertex_xyz,
                                cosine * self.mem.f32(temp_xyz) - sine * self.mem.f32(temp_xyz + 4) + x,
                            );
                            self.mem.set_f32(
                                vertex_xyz + 4,
                                sine * self.mem.f32(temp_xyz) + cosine * self.mem.f32(temp_xyz + 4) + y,
                            );
                            self.mem.set_f32(vertex_xyz + 8, self.mem.f32(temp_xyz + 8) + z);
                        }
                        self.display_vertex(vertex_xyz);
                        {
                            self.mem.set_f32(
                                temp_xyz,
                                self.sdf_read_unsigned_short(vertex_data + j as u32 * 6) as i16 as f32 * ONE_OVER_256,
                            );
                            self.mem.set_f32(
                                temp_xyz + 4,
                                self.sdf_read_unsigned_short(vertex_data + j as u32 * 6 + 2) as i16 as f32
                                    * ONE_OVER_256,
                            );
                            self.mem.set_f32(
                                temp_xyz + 8,
                                self.sdf_read_unsigned_short(vertex_data + j as u32 * 6 + 4) as i16 as f32
                                    * ONE_OVER_256,
                            );
                            self.mem.set_f32(
                                vertex_xyz,
                                cosine * self.mem.f32(temp_xyz) - sine * self.mem.f32(temp_xyz + 4) + x,
                            );
                            self.mem.set_f32(
                                vertex_xyz + 4,
                                sine * self.mem.f32(temp_xyz) + cosine * self.mem.f32(temp_xyz + 4) + y,
                            );
                            self.mem.set_f32(vertex_xyz + 8, self.mem.f32(temp_xyz + 8) + z);
                        }
                        self.display_vertex(vertex_xyz);
                        display_end();

                        // Check the low 4 bits of flags for the door type...
                        if flags & 15 != ROOM_WALL_FLAG_LOW_NORMAL_WALL {
                            // We've got a door (or a slanted wall), so draw it as a color'd line perpendicular to wall line...
                            if flags & 15 == ROOM_WALL_FLAG_LOW_NO_TRIM_WALL {
                                self.display_color(BRONZE);
                            }
                            if flags & 15 == ROOM_WALL_FLAG_LOW_NO_WALL {
                                self.display_color(BLACK);
                            }
                            if flags & 15 == ROOM_WALL_FLAG_LOW_DOOR {
                                self.display_color(WHITE);
                            }
                            if flags & 15 == ROOM_WALL_FLAG_LOW_SHUTTER {
                                self.display_color(GREEN);
                            }
                            if flags & 15 == ROOM_WALL_FLAG_LOW_PASSAGE {
                                self.display_color(MAGENTA);
                            }
                            if flags & 15 == ROOM_WALL_FLAG_LOW_BOSS_DOOR {
                                self.display_color(CYAN);
                            }
                            if flags & 15 == ROOM_WALL_FLAG_LOW_CRACKED_DOOR {
                                self.display_color(YELLOW);
                            }
                            if flags & 15 == ROOM_WALL_FLAG_LOW_SECRET_DOOR {
                                self.display_color(LIGHT_GREEN);
                            }

                            {
                                self.mem.set_f32(
                                    temp_xyz,
                                    self.sdf_read_unsigned_short(vertex_data + k as u32 * 6) as i16 as f32
                                        * ONE_OVER_256,
                                );
                                self.mem.set_f32(
                                    temp_xyz + 4,
                                    self.sdf_read_unsigned_short(vertex_data + k as u32 * 6 + 2) as i16 as f32
                                        * ONE_OVER_256,
                                );
                                self.mem.set_f32(
                                    temp_xyz + 8,
                                    self.sdf_read_unsigned_short(vertex_data + k as u32 * 6 + 4) as i16 as f32
                                        * ONE_OVER_256,
                                );
                                self.mem.set_f32(
                                    vertex_xyz,
                                    cosine * self.mem.f32(temp_xyz) - sine * self.mem.f32(temp_xyz + 4) + x,
                                );
                                self.mem.set_f32(
                                    vertex_xyz + 4,
                                    sine * self.mem.f32(temp_xyz) + cosine * self.mem.f32(temp_xyz + 4) + y,
                                );
                                self.mem.set_f32(vertex_xyz + 8, self.mem.f32(temp_xyz + 8) + z);
                            }
                            self.mem.set_f32(center_xyz, self.mem.f32(vertex_xyz));
                            self.mem.set_f32(center_xyz + 4, self.mem.f32(vertex_xyz + 4));
                            self.mem.set_f32(center_xyz + 8, self.mem.f32(vertex_xyz + 8));
                            {
                                self.mem.set_f32(
                                    temp_xyz,
                                    self.sdf_read_unsigned_short(vertex_data + j as u32 * 6) as i16 as f32
                                        * ONE_OVER_256,
                                );
                                self.mem.set_f32(
                                    temp_xyz + 4,
                                    self.sdf_read_unsigned_short(vertex_data + j as u32 * 6 + 2) as i16 as f32
                                        * ONE_OVER_256,
                                );
                                self.mem.set_f32(
                                    temp_xyz + 8,
                                    self.sdf_read_unsigned_short(vertex_data + j as u32 * 6 + 4) as i16 as f32
                                        * ONE_OVER_256,
                                );
                                self.mem.set_f32(
                                    vertex_xyz,
                                    cosine * self.mem.f32(temp_xyz) - sine * self.mem.f32(temp_xyz + 4) + x,
                                );
                                self.mem.set_f32(
                                    vertex_xyz + 4,
                                    sine * self.mem.f32(temp_xyz) + cosine * self.mem.f32(temp_xyz + 4) + y,
                                );
                                self.mem.set_f32(vertex_xyz + 8, self.mem.f32(temp_xyz + 8) + z);
                            }
                            perp_xyz[X] = -(self.mem.f32(vertex_xyz + 4) - self.mem.f32(center_xyz + 4));
                            perp_xyz[Y] = self.mem.f32(vertex_xyz) - self.mem.f32(center_xyz);
                            new_d = sqrt(perp_xyz[X] * perp_xyz[X] + perp_xyz[Y] * perp_xyz[Y]) + 0.0000001;
                            perp_xyz[X] /= new_d;
                            perp_xyz[Y] /= new_d;
                            self.mem.set_f32(center_xyz, (self.mem.f32(center_xyz) + self.mem.f32(vertex_xyz)) * 0.5);
                            self.mem.set_f32(
                                center_xyz + 4,
                                (self.mem.f32(center_xyz + 4) + self.mem.f32(vertex_xyz + 4)) * 0.5,
                            );
                            self.mem.set_f32(
                                center_xyz + 8,
                                (self.mem.f32(center_xyz + 8) + self.mem.f32(vertex_xyz + 8)) * 0.5,
                            );
                            self.mem.set_f32(vertex_xyz, self.mem.f32(center_xyz) + perp_xyz[X]);
                            self.mem.set_f32(vertex_xyz + 4, self.mem.f32(center_xyz + 4) + perp_xyz[Y]);
                            self.mem.set_f32(vertex_xyz + 8, self.mem.f32(center_xyz + 8));
                            self.mem.set_f32(center_xyz, self.mem.f32(center_xyz) - perp_xyz[X]);
                            self.mem.set_f32(center_xyz + 4, self.mem.f32(center_xyz + 4) - perp_xyz[Y]);
                            display_start_line();
                            self.display_vertex(center_xyz);
                            self.display_vertex(vertex_xyz);
                            display_end();
                        }
                    }
                }
                display_texture_on();
                display_zbuffer_on();
            }
            // Draw the room waypoints...
            if mode == ROOM_MODE_WAYPOINT {
                display_zbuffer_off();
                display_texture_off();
                for i in 0..num_waypoint as u16 {
                    {
                        self.mem.set_f32(
                            temp_xyz,
                            self.sdf_read_unsigned_short(waypoint_data + i as u32 * 4) as i16 as f32 * ONE_OVER_256,
                        );
                        self.mem.set_f32(
                            temp_xyz + 4,
                            self.sdf_read_unsigned_short(waypoint_data + i as u32 * 4 + 2) as i16 as f32 * ONE_OVER_256,
                        );
                        self.mem.set_f32(
                            vertex_xyz,
                            cosine * self.mem.f32(temp_xyz) - sine * self.mem.f32(temp_xyz + 4) + x,
                        );
                        self.mem.set_f32(
                            vertex_xyz + 4,
                            sine * self.mem.f32(temp_xyz) + cosine * self.mem.f32(temp_xyz + 4) + y,
                        );
                        self.mem.set_f32(vertex_xyz + 8, 0.0);
                    }
                    let mut inlist = false;
                    if self.room_select_inlist(i)
                        && self.mem.u32(ROOM_SELECT_DATA + self.room.room_select_index as u32 * 4)
                            == waypoint_data + i as u32 * 4
                    {
                        inlist = true;
                    }
                    if inlist {
                        self.display_solid_marker(
                            WHITE,
                            self.mem.f32(vertex_xyz),
                            self.mem.f32(vertex_xyz + 4),
                            self.mem.f32(vertex_xyz + 8),
                            1.0,
                        );
                    } else {
                        self.display_solid_marker(
                            color_rgb,
                            self.mem.f32(vertex_xyz),
                            self.mem.f32(vertex_xyz + 4),
                            self.mem.f32(vertex_xyz + 8),
                            1.0,
                        );
                    }
                }
                self.display_color(color_rgb);
                for i in 0..num_waypoint_line {
                    display_start_line();
                    j = self.mem[waypoint_line_data + i as u32 * 2] as u16;
                    let k = self.mem[waypoint_line_data + i as u32 * 2 + 1] as u16;
                    {
                        self.mem.set_f32(
                            temp_xyz,
                            self.sdf_read_unsigned_short(waypoint_data + j as u32 * 4) as i16 as f32 * ONE_OVER_256,
                        );
                        self.mem.set_f32(
                            temp_xyz + 4,
                            self.sdf_read_unsigned_short(waypoint_data + j as u32 * 4 + 2) as i16 as f32 * ONE_OVER_256,
                        );
                        self.mem.set_f32(
                            vertex_xyz,
                            cosine * self.mem.f32(temp_xyz) - sine * self.mem.f32(temp_xyz + 4) + x,
                        );
                        self.mem.set_f32(
                            vertex_xyz + 4,
                            sine * self.mem.f32(temp_xyz) + cosine * self.mem.f32(temp_xyz + 4) + y,
                        );
                        self.mem.set_f32(vertex_xyz + 8, 0.0);
                    }
                    self.display_vertex(vertex_xyz);
                    {
                        self.mem.set_f32(
                            temp_xyz,
                            self.sdf_read_unsigned_short(waypoint_data + k as u32 * 4) as i16 as f32 * ONE_OVER_256,
                        );
                        self.mem.set_f32(
                            temp_xyz + 4,
                            self.sdf_read_unsigned_short(waypoint_data + k as u32 * 4 + 2) as i16 as f32 * ONE_OVER_256,
                        );
                        self.mem.set_f32(
                            vertex_xyz,
                            cosine * self.mem.f32(temp_xyz) - sine * self.mem.f32(temp_xyz + 4) + x,
                        );
                        self.mem.set_f32(
                            vertex_xyz + 4,
                            sine * self.mem.f32(temp_xyz) + cosine * self.mem.f32(temp_xyz + 4) + y,
                        );
                        self.mem.set_f32(vertex_xyz + 8, 0.0);
                    }
                    self.display_vertex(vertex_xyz);
                    display_end();
                }
                display_texture_on();
                display_zbuffer_on();
            }
            // Draw all of the room bridges...
            if mode == ROOM_MODE_BRIDGE {
                display_zbuffer_off();
                display_texture_off();
                for i in 0..num_bridge {
                    display_start_line();
                    {
                        self.mem.set_f32(
                            temp_xyz,
                            self.sdf_read_unsigned_short(bridge_data + i as u32 * 8) as i16 as f32 * ONE_OVER_256,
                        );
                        self.mem.set_f32(
                            temp_xyz + 4,
                            self.sdf_read_unsigned_short(bridge_data + i as u32 * 8 + 2) as i16 as f32 * ONE_OVER_256,
                        );
                        self.mem.set_f32(
                            vertex_xyz,
                            cosine * self.mem.f32(temp_xyz) - sine * self.mem.f32(temp_xyz + 4) + x,
                        );
                        self.mem.set_f32(
                            vertex_xyz + 4,
                            sine * self.mem.f32(temp_xyz) + cosine * self.mem.f32(temp_xyz + 4) + y,
                        );
                        self.mem.set_f32(vertex_xyz + 8, 0.0);
                    }
                    self.display_vertex(vertex_xyz);
                    {
                        self.mem.set_f32(
                            temp_xyz,
                            self.sdf_read_unsigned_short(bridge_data + i as u32 * 8 + 4) as i16 as f32 * ONE_OVER_256,
                        );
                        self.mem.set_f32(
                            temp_xyz + 4,
                            self.sdf_read_unsigned_short(bridge_data + i as u32 * 8 + 4 + 2) as i16 as f32
                                * ONE_OVER_256,
                        );
                        self.mem.set_f32(
                            vertex_xyz,
                            cosine * self.mem.f32(temp_xyz) - sine * self.mem.f32(temp_xyz + 4) + x,
                        );
                        self.mem.set_f32(
                            vertex_xyz + 4,
                            sine * self.mem.f32(temp_xyz) + cosine * self.mem.f32(temp_xyz + 4) + y,
                        );
                        self.mem.set_f32(vertex_xyz + 8, 0.0);
                    }
                    self.display_vertex(vertex_xyz);
                    display_end();

                    {
                        self.mem.set_f32(
                            temp_xyz,
                            self.sdf_read_unsigned_short(bridge_data + i as u32 * 8) as i16 as f32 * ONE_OVER_256,
                        );
                        self.mem.set_f32(
                            temp_xyz + 4,
                            self.sdf_read_unsigned_short(bridge_data + i as u32 * 8 + 2) as i16 as f32 * ONE_OVER_256,
                        );
                        self.mem.set_f32(
                            vertex_xyz,
                            cosine * self.mem.f32(temp_xyz) - sine * self.mem.f32(temp_xyz + 4) + x,
                        );
                        self.mem.set_f32(
                            vertex_xyz + 4,
                            sine * self.mem.f32(temp_xyz) + cosine * self.mem.f32(temp_xyz + 4) + y,
                        );
                        self.mem.set_f32(vertex_xyz + 8, 0.0);
                    }
                    let mut inlist = false;
                    if self.room_select_inlist(i * 2)
                        && self.mem.u32(ROOM_SELECT_DATA + self.room.room_select_index as u32 * 4)
                            == bridge_data + i as u32 * 8
                    {
                        inlist = true;
                    }
                    if inlist {
                        self.display_solid_marker(
                            WHITE,
                            self.mem.f32(vertex_xyz),
                            self.mem.f32(vertex_xyz + 4),
                            self.mem.f32(vertex_xyz + 8),
                            1.0,
                        );
                    } else {
                        self.display_solid_marker(
                            color_rgb,
                            self.mem.f32(vertex_xyz),
                            self.mem.f32(vertex_xyz + 4),
                            self.mem.f32(vertex_xyz + 8),
                            1.0,
                        );
                    }
                    {
                        self.mem.set_f32(
                            temp_xyz,
                            self.sdf_read_unsigned_short(bridge_data + i as u32 * 8 + 4) as i16 as f32 * ONE_OVER_256,
                        );
                        self.mem.set_f32(
                            temp_xyz + 4,
                            self.sdf_read_unsigned_short(bridge_data + i as u32 * 8 + 4 + 2) as i16 as f32
                                * ONE_OVER_256,
                        );
                        self.mem.set_f32(
                            vertex_xyz,
                            cosine * self.mem.f32(temp_xyz) - sine * self.mem.f32(temp_xyz + 4) + x,
                        );
                        self.mem.set_f32(
                            vertex_xyz + 4,
                            sine * self.mem.f32(temp_xyz) + cosine * self.mem.f32(temp_xyz + 4) + y,
                        );
                        self.mem.set_f32(vertex_xyz + 8, 0.0);
                    }
                    inlist = false;
                    if self.room_select_inlist(i * 2 + 1)
                        && self.mem.u32(ROOM_SELECT_DATA + self.room.room_select_index as u32 * 4)
                            == bridge_data + i as u32 * 8 + 4
                    {
                        inlist = true;
                    }
                    if inlist {
                        self.display_solid_marker(
                            WHITE,
                            self.mem.f32(vertex_xyz),
                            self.mem.f32(vertex_xyz + 4),
                            self.mem.f32(vertex_xyz + 8),
                            1.0,
                        );
                    } else {
                        self.display_solid_marker(
                            color_rgb,
                            self.mem.f32(vertex_xyz),
                            self.mem.f32(vertex_xyz + 4),
                            self.mem.f32(vertex_xyz + 8),
                            1.0,
                        );
                    }
                }
                display_texture_on();
                display_zbuffer_on();
            }
            if mode == ROOM_MODE_OBJECT_GROUP {
                // Clear out the mouse text...
                if workmode == ROOM_WORKMODE_OBJECT {
                    self.mem[MOUSE_TEXT] = 0;
                }

                // Is our current group valid?
                if self.room.global_room_active_group < num_group {
                    // Skip through data to get to the current group...
                    for _i in 0..self.room.global_room_active_group {
                        num_object = self.sdf_read_unsigned_short(object_group_data);
                        object_group_data += 2;
                        object_group_data += 22 * num_object as u32;
                    }

                    // Now draw all the objects in the current group...
                    display_zbuffer_off();
                    display_texture_off();
                    num_object = self.sdf_read_unsigned_short(object_group_data);
                    object_group_data += 2;
                    for i in 0..num_object {
                        {
                            self.mem.set_f32(
                                temp_xyz,
                                self.sdf_read_unsigned_short(object_group_data + 16) as i16 as f32 * ONE_OVER_256,
                            );
                            self.mem.set_f32(
                                temp_xyz + 4,
                                self.sdf_read_unsigned_short(object_group_data + 18) as i16 as f32 * ONE_OVER_256,
                            );
                            self.mem.set_f32(
                                temp_xyz + 8,
                                self.sdf_read_unsigned_short(object_group_data + 20) as i16 as f32 * ONE_OVER_256,
                            );
                            self.mem.set_f32(
                                vertex_xyz,
                                cosine * self.mem.f32(temp_xyz) - sine * self.mem.f32(temp_xyz + 4) + x,
                            );
                            self.mem.set_f32(
                                vertex_xyz + 4,
                                sine * self.mem.f32(temp_xyz) + cosine * self.mem.f32(temp_xyz + 4) + y,
                            );
                            self.mem.set_f32(vertex_xyz + 8, self.mem.f32(temp_xyz + 8) + z);
                        }
                        let team = self.mem[object_group_data + 14];
                        if team == TEAM_NEUTRAL {
                            self.mem[COLOR_TEMP] = 150;
                            self.mem[COLOR_TEMP + 1] = 150;
                            self.mem[COLOR_TEMP + 2] = 150;
                        }
                        if team == TEAM_MONSTER {
                            self.mem[COLOR_TEMP] = 255;
                            self.mem[COLOR_TEMP + 1] = 255;
                            self.mem[COLOR_TEMP + 2] = 0;
                        }
                        if team == TEAM_GOOD {
                            self.mem[COLOR_TEMP] = 0;
                            self.mem[COLOR_TEMP + 1] = 255;
                            self.mem[COLOR_TEMP + 2] = 0;
                        }
                        if team == TEAM_EVIL {
                            self.mem[COLOR_TEMP] = 255;
                            self.mem[COLOR_TEMP + 1] = 0;
                            self.mem[COLOR_TEMP + 2] = 0;
                        }

                        // Draw .DDD's as a different color...
                        self.mem[object_group_data + 12] = 0;
                        let length = self.mem.strlen(object_group_data) as u8;
                        if length > 4 {
                            // Is it a .DDD file?
                            if self.mem[object_group_data + (length as u32 - 1)] == b'D'
                                && self.mem[object_group_data + (length as u32 - 2)] == b'D'
                                && self.mem[object_group_data + (length as u32 - 3)] == b'D'
                                && self.mem[object_group_data + (length as u32 - 4)] == b'.'
                            {
                                {
                                    self.mem[COLOR_TEMP] = 255;
                                    self.mem[COLOR_TEMP + 1] = 255;
                                    self.mem[COLOR_TEMP + 2] = 255;
                                }
                            }
                        }

                        let mut size: f32 = 1.0;
                        if workmode == ROOM_WORKMODE_OBJECT {
                            if self.room_select_inlist(i)
                                && self.mem.u32(ROOM_SELECT_DATA + self.room.room_select_index as u32 * 4)
                                    == object_group_data + 16
                            {
                                self.mem[COLOR_TEMP] = 255;
                                self.mem[COLOR_TEMP + 1] = 255;
                                self.mem[COLOR_TEMP + 2] = 255;
                                self.mem.copy(MOUSE_TEXT, object_group_data, 13);
                                self.mem[MOUSE_TEXT + 12] = 0;

                                self.room.global_room_active_object = i;
                                self.room.global_room_active_object_data = object_group_data;
                            }
                            if i == self.room.global_room_active_object
                                && object_group_data == self.room.global_room_active_object_data
                            {
                                size = 2.0;
                            }
                        }
                        self.display_solid_marker(
                            COLOR_TEMP,
                            self.mem.f32(vertex_xyz),
                            self.mem.f32(vertex_xyz + 4),
                            self.mem.f32(vertex_xyz + 8),
                            size,
                        );

                        // Riser line
                        display_start_line();
                        self.display_vertex(vertex_xyz);
                        self.mem.set_f32(temp_xyz, self.mem.f32(vertex_xyz));
                        self.mem.set_f32(temp_xyz + 4, self.mem.f32(vertex_xyz + 4));
                        self.mem.set_f32(temp_xyz + 8, 0.0);
                        self.display_vertex(temp_xyz);
                        display_end();

                        // Facing line
                        display_start_line();
                        self.display_vertex(vertex_xyz);
                        angle =
                            (rotation + ((self.mem[object_group_data + 15] as u16) << 8)) as f32 * (2.0 * PI / 65536.0);
                        self.mem.set_f32(temp_xyz, -(sin(angle) * 5.0) + self.mem.f32(vertex_xyz));
                        self.mem.set_f32(temp_xyz + 4, cos(angle) * 5.0 + self.mem.f32(vertex_xyz + 4));
                        self.mem.set_f32(temp_xyz + 8, self.mem.f32(vertex_xyz + 8));
                        self.display_vertex(temp_xyz);
                        display_end();
                        object_group_data += 22;
                    }
                    display_texture_on();
                    display_zbuffer_on();
                }
            }
            // Do all of the submodes...
            // Submode 1 for selection crosshairs...
            if submode == 1 {
                display_zbuffer_off();
                display_texture_off();
                self.display_crosshairs(
                    WHITE,
                    self.mem.f32(SELECT_CENTER_XYZ),
                    self.mem.f32(SELECT_CENTER_XYZ + 4),
                    100.00,
                );
                self.display_riser_marker(
                    WHITE,
                    self.mem.f32(SELECT_CENTER_XYZ),
                    self.mem.f32(SELECT_CENTER_XYZ + 4),
                    self.mem.f32(SELECT_CENTER_XYZ + 8),
                    2.0,
                );
                display_texture_on();
                display_zbuffer_on();
            }
            // Submode 2 for selection & offset crosshairs
            if submode == 2 {
                display_zbuffer_off();
                display_texture_off();

                self.display_crosshairs(
                    RED,
                    self.mem.f32(SELECT_CENTER_XYZ),
                    self.mem.f32(SELECT_CENTER_XYZ + 4),
                    100.00,
                );
                self.display_riser_marker(
                    RED,
                    self.mem.f32(SELECT_CENTER_XYZ),
                    self.mem.f32(SELECT_CENTER_XYZ + 4),
                    self.mem.f32(SELECT_CENTER_XYZ + 8),
                    2.0,
                );

                self.display_crosshairs(
                    WHITE,
                    self.mem.f32(SELECT_OFFSET_XYZ),
                    self.mem.f32(SELECT_OFFSET_XYZ + 4),
                    100.00,
                );
                self.display_riser_marker(
                    WHITE,
                    self.mem.f32(SELECT_OFFSET_XYZ),
                    self.mem.f32(SELECT_OFFSET_XYZ + 4),
                    self.mem.f32(SELECT_OFFSET_XYZ + 8),
                    2.0,
                );

                display_start_line();
                self.display_vertex(SELECT_CENTER_XYZ);
                self.display_vertex(SELECT_OFFSET_XYZ);
                display_end();

                display_texture_on();
                display_zbuffer_on();
            }
        }
        self.mem.leave(stack);
    }

    /// This function draws an uncompressed room...
    pub fn room_draw(&mut self, data: Ptr) {
        let stack = self.mem.enter();
        let vertex_xyz = self.mem.alloca(12); // [f32; 3]

        // Read the header...
        let mut vertex_data = data + self.mem.u32(data + SRF_VERTEX_OFFSET);
        let mut num_vertex;
        vertex_data += 2;
        let mut tex_vertex_data = data + self.mem.u32(data + SRF_TEX_VERTEX_OFFSET);
        tex_vertex_data += 2;
        let mut triangle_data = data + self.mem.u32(data + SRF_TRIANGLE_OFFSET);
        let texture_data = data + self.mem.u32(data + SRF_TEXTURE_OFFSET);

        // Setup some basic display stuff...
        display_blend_off();
        display_zbuffer_on();
        display_paperdoll_off();
        display_shade_on();
        display_texture_on();

        // Draw the triangle strips...  Last two textures are used for water...  Drawn later...
        // First pass is for non-transparent textures...
        for texture in 0..MAX_ROOM_TEXTURE as u8 - 2 {
            let num_strip = self.mem.u16(triangle_data);
            triangle_data += 2;
            if num_strip > 0 {
                let flags = self.mem[texture_data + ((texture as u32) << 3) + 4];
                if flags & ROOM_TEXTURE_FLAG_NODRAW != 0 || flags & ROOM_TEXTURE_FLAG_ALPHATRANS != 0 {
                    // Skip over this texture...
                    for _i in 0..num_strip {
                        num_vertex = self.mem.u16(triangle_data);
                        triangle_data += 2;
                        triangle_data += (num_vertex as u32) << 2;
                    }
                } else {
                    // Draw the triangle strips...
                    let hardware_texture = self.mem.u32(texture_data + ((texture as u32) << 3));
                    display_pick_texture(hardware_texture);

                    if flags & ROOM_TEXTURE_FLAG_PAPERDOLL != 0 {
                        display_paperdoll_on();
                    }
                    for _i in 0..num_strip {
                        num_vertex = self.mem.u16(triangle_data);
                        triangle_data += 2;
                        display_start_strip();
                        for _j in 0..num_vertex {
                            // Read the vertex and tex vertex
                            let vertex = self.mem.u16(triangle_data);
                            triangle_data += 2;
                            let tex_vertex = self.mem.u16(triangle_data);
                            triangle_data += 2;
                            let current_vertex_data = vertex_data + vertex as u32 * 26;
                            let current_tex_vertex_data = tex_vertex_data + tex_vertex as u32 * 22;

                            // Determine final light intensity...
                            let mut light = if flags & ROOM_TEXTURE_FLAG_SMOOTH != 0 {
                                self.mem[current_vertex_data + 25]
                            } else {
                                ((self.mem[current_vertex_data + 25] as i32
                                    * self.mem[current_tex_vertex_data + 21] as i32)
                                    >> 8) as u8
                            };
                            light = if flags & ROOM_TEXTURE_FLAG_PAPERDOLL != 0 {
                                ((light as i32 + 255) >> 1) as u8
                            } else {
                                light
                            };
                            self.mem[COLOR_TEMP] = light;
                            self.mem[COLOR_TEMP + 1] = light;
                            self.mem[COLOR_TEMP + 2] = light;
                            self.display_color(COLOR_TEMP);

                            // Add to draw list...
                            self.display_texpos(current_tex_vertex_data);
                            self.display_vertex(current_vertex_data);
                        }
                        display_end();
                    }
                    if flags & ROOM_TEXTURE_FLAG_PAPERDOLL != 0 {
                        display_paperdoll_off();
                    }
                }
            }
        }

        // Draw the triangle strips...  Last two textures are used for water...  Drawn later...
        // Second pass is for transparent textures...
        triangle_data = data + self.mem.u32(data + SRF_TRIANGLE_OFFSET);
        for texture in 0..MAX_ROOM_TEXTURE as u8 - 2 {
            let num_strip = self.mem.u16(triangle_data);
            triangle_data += 2;
            if num_strip > 0 {
                let flags = self.mem[texture_data + ((texture as u32) << 3) + 4];
                if flags & ROOM_TEXTURE_FLAG_NODRAW != 0 || flags & ROOM_TEXTURE_FLAG_ALPHATRANS == 0 {
                    // Skip over this texture...
                    for _i in 0..num_strip {
                        num_vertex = self.mem.u16(triangle_data);
                        triangle_data += 2;
                        triangle_data += (num_vertex as u32) << 2;
                    }
                } else {
                    // Draw the triangle strips...
                    let hardware_texture = self.mem.u32(texture_data + ((texture as u32) << 3));
                    display_pick_texture(hardware_texture);
                    if flags & ROOM_TEXTURE_FLAG_ALPHATRANS != 0 {
                        display_blend_trans();
                        display_zbuffer_write_off();
                    }
                    for _i in 0..num_strip {
                        num_vertex = self.mem.u16(triangle_data);
                        triangle_data += 2;
                        display_start_strip();
                        for _j in 0..num_vertex {
                            // Read the vertex and tex vertex
                            let vertex = self.mem.u16(triangle_data);
                            triangle_data += 2;
                            let tex_vertex = self.mem.u16(triangle_data);
                            triangle_data += 2;
                            let current_vertex_data = vertex_data + vertex as u32 * 26;
                            let current_tex_vertex_data = tex_vertex_data + tex_vertex as u32 * 22;

                            // Determine final light intensity...
                            let light = if flags & ROOM_TEXTURE_FLAG_SMOOTH != 0 {
                                self.mem[current_vertex_data + 25]
                            } else {
                                ((self.mem[current_vertex_data + 25] as i32
                                    * self.mem[current_tex_vertex_data + 21] as i32)
                                    >> 8) as u8
                            };
                            self.mem[COLOR_TEMP] = light;
                            self.mem[COLOR_TEMP + 1] = light;
                            self.mem[COLOR_TEMP + 2] = light;
                            self.display_color(COLOR_TEMP);

                            // Add to draw list...
                            self.display_texpos(current_tex_vertex_data);
                            self.display_vertex(current_vertex_data);
                        }
                        display_end();
                    }
                    if flags & ROOM_TEXTURE_FLAG_ALPHATRANS != 0 {
                        display_blend_off();
                        display_zbuffer_write_on();
                    }
                }
            }
        }

        // Check user flag for whether or not we should draw room outline...
        if self.display.line_mode & 2 != 0 {
            // Now draw the backfaces...
            triangle_data = data + self.mem.u32(data + SRF_TRIANGLE_OFFSET);
            let cartoon_line_size = (self.display.camera_distance + 60.0) * ROOM_LINE_SIZE;

            // Setup some basic display stuff...
            display_blend_off();
            display_shade_off();
            display_texture_off();
            display_cull_frontface();
            self.display_color(BLACK);

            // Draw the triangle strips...
            for texture in 0..MAX_ROOM_TEXTURE as u8 - 2 {
                let num_strip = self.mem.u16(triangle_data);
                triangle_data += 2;
                let flags = self.mem[texture_data + ((texture as u32) << 3) + 4];
                if flags & ROOM_TEXTURE_FLAG_NODRAW != 0 || flags & ROOM_TEXTURE_FLAG_NOLINE != 0 {
                    // Skip over the line for this texture...
                    for _i in 0..num_strip {
                        num_vertex = self.mem.u16(triangle_data);
                        triangle_data += 2;
                        triangle_data += (num_vertex as u32) << 2;
                    }
                } else {
                    // Draw the line for this texture...  Backfaces...
                    for _i in 0..num_strip {
                        num_vertex = self.mem.u16(triangle_data);
                        triangle_data += 2;
                        display_start_strip();
                        for _j in 0..num_vertex {
                            // Read the vertex
                            let vertex = self.mem.u16(triangle_data);
                            triangle_data += 4;
                            let current_vertex_data = vertex_data + vertex as u32 * 26;
                            self.mem.set_f32(
                                vertex_xyz,
                                self.mem.f32(current_vertex_data)
                                    + self.mem.f32(current_vertex_data + 12) * cartoon_line_size,
                            );
                            self.mem.set_f32(
                                vertex_xyz + 4,
                                self.mem.f32(current_vertex_data + 4)
                                    + self.mem.f32(current_vertex_data + 16) * cartoon_line_size,
                            );
                            self.mem.set_f32(
                                vertex_xyz + 8,
                                self.mem.f32(current_vertex_data + 8)
                                    + self.mem.f32(current_vertex_data + 20) * cartoon_line_size,
                            );

                            // Add to draw list...
                            self.display_vertex(vertex_xyz);
                        }
                        display_end();
                    }
                }
            }
            display_cull_on();
        }
        display_shade_off();
        self.mem.leave(stack);
    }

    /// This function searches the waypoints of an uncompress'd room (data) for the
    /// best path from the from_xy location to the to_xy location...  The next
    /// waypoint's location (or to_xy if that's better) is written into write_xy...
    /// Returns TRUE if a path was found, FALSE if not...
    pub fn room_findpath(&mut self, data: Ptr, from_xy: Ptr, to_xy: Ptr, write_xy: Ptr, ch: Character) -> bool {
        let mut return_code = true;
        let mut waypoint_data = data + self.mem.u32(data + SRF_WAYPOINT_OFFSET);
        let num_waypoint = self.mem[waypoint_data];
        waypoint_data += 2;
        let mut disx: f32;
        let mut disy: f32;
        let mut distance: f32;
        if num_waypoint > 0 {
            let waypoint_xy_start = waypoint_data;
            waypoint_data += (num_waypoint as u32) << 3;

            // Find our to_waypoint...
            let mut best_distance: f32 = 9999999.0;
            let mut to_waypoint: u8 = 0;
            let mut waypoint_xy = waypoint_xy_start;
            for i in 0..num_waypoint {
                disx = self.mem.f32(waypoint_xy) - self.mem.f32(to_xy);
                disy = self.mem.f32(waypoint_xy + 4) - self.mem.f32(to_xy + 4);
                distance = disx * disx + disy * disy;
                if distance < best_distance {
                    best_distance = distance;
                    to_waypoint = i;
                }
                waypoint_xy += 8;
            }

            // Is our from spot closer to the target than our final waypoint?
            disx = self.mem.f32(to_xy) - self.mem.f32(from_xy);
            disy = self.mem.f32(to_xy + 4) - self.mem.f32(from_xy + 4);
            distance = disx * disx + disy * disy;
            if distance < best_distance {
                // Looks better just to go straight to our target...
                self.mem.set_f32(write_xy, self.mem.f32(to_xy));
                self.mem.set_f32(write_xy + 4, self.mem.f32(to_xy + 4));
            } else {
                // Find our from_waypoint...
                best_distance = 9999999.0;
                let mut from_waypoint: u8 = 0;
                waypoint_xy = waypoint_xy_start;
                for i in 0..num_waypoint {
                    disx = self.mem.f32(waypoint_xy) - self.mem.f32(from_xy);
                    disy = self.mem.f32(waypoint_xy + 4) - self.mem.f32(from_xy + 4);
                    distance = disx * disx + disy * disy;
                    if distance < best_distance {
                        best_distance = distance;
                        from_waypoint = i;
                    }
                    waypoint_xy += 8;
                }

                // Check old character data...
                if from_waypoint == self.mem[ch.next_waypoint()] && best_distance > 25.0 {
                    // Hasn't gotten close enough to next waypoint yet, so retain last waypoint as our starting point...
                    from_waypoint = self.mem[ch.last_waypoint()];
                }

                if from_waypoint == to_waypoint {
                    // Looks like we're really close...  Just go 'fer the target...
                    self.mem.set_f32(write_xy, self.mem.f32(to_xy));
                    self.mem.set_f32(write_xy + 4, self.mem.f32(to_xy + 4));
                } else {
                    // Use the look up table we computed (when the SRF file was created) to find the next waypoint,
                    // given the from and to waypoint...
                    waypoint_data += from_waypoint as u32 * num_waypoint as u32 + to_waypoint as u32;
                    to_waypoint = self.mem[waypoint_data]; // Our new waypoint...
                    if from_waypoint == to_waypoint {
                        // Hmm...  That shouldn't happen, should it?
                        // Means that we're trying to get to a waypoint on a seperate chain...
                        return_code = false;
                    }
                    waypoint_xy = waypoint_xy_start + ((to_waypoint as u32) << 1) * 4;
                    self.mem.set_f32(write_xy, self.mem.f32(waypoint_xy));
                    self.mem.set_f32(write_xy + 4, self.mem.f32(waypoint_xy + 4));

                    // Record new character data...
                    self.mem[ch.last_waypoint()] = from_waypoint;
                    self.mem[ch.next_waypoint()] = to_waypoint;
                }
            }
        } else {
            // No waypoint data...  We'll just have to give 'em the to_xy...
            self.mem.set_f32(write_xy, self.mem.f32(to_xy));
            self.mem.set_f32(write_xy + 4, self.mem.f32(to_xy + 4));
        }
        return_code
    }

    pub fn room_heightmap_height(&self, data: Ptr, fx: f32, fy: f32) -> f32 {
        self.mem.i16(
            data + self.mem.u32(data + SRF_HEIGHTMAP_OFFSET)
                + (((fy + ROOM_HEIGHTMAP_BIAS) * ROOM_HEIGHTMAP_PRECISION + (ROOM_HEIGHTMAP_SIZE >> 1) as f32) as i32
                    as i16 as u32
                    & (ROOM_HEIGHTMAP_SIZE as u32 - 1))
                    * ROOM_HEIGHTMAP_SIZE as u32
                    * 2
                + (((fx + ROOM_HEIGHTMAP_BIAS) * ROOM_HEIGHTMAP_PRECISION + (ROOM_HEIGHTMAP_SIZE >> 1) as f32) as i32
                    as i16 as u32
                    & (ROOM_HEIGHTMAP_SIZE as u32 - 1))
                    * 2,
        ) as f32
            * ROOM_HEIGHTMAP_SCALE
    }
}

// ---- what the scripts ask for

impl Game {
    /// Sets one of the 32 textures being used by the currently running room, or by the room editor...
    /// Can change textures while running, but that'd be weird...
    pub fn room_set_texture(&mut self, texture: i32, rgb_file: Ptr, for_editor: bool) {
        if rgb_file == NULL {
            return;
        }
        let texture = texture as u32 & 31;
        let image = self.mem.u32(rgb_file + 2);
        if !for_editor {
            let textures = self.common.roombuffer + self.mem.u32(self.common.roombuffer + SRF_TEXTURE_OFFSET);
            self.mem.set_u32(textures + texture * 8, image);
        } else if DEVTOOL {
            self.room.room_editor_texture[texture as usize] = image;
        }
    }
}
