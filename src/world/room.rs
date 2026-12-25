// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::prelude::*;
use crate::world::room_build::RoomPlan;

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
pub const SCREEN_FORE_SCALE: f32 = -ZNEAR;
pub const ROOM_WORKMODE_VERTEX: u8 = 0;
pub const ROOM_WORKMODE_WAYPOINT: u8 = 1;
pub const ROOM_WORKMODE_BRIDGE: u8 = 2;
pub const ROOM_WORKMODE_OBJECT: u8 = 3;

pub struct RoomState {
    pub global_room_changed: bool,
    pub global_room_active_group: u16,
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
    pub room_metal_box_item: u16,
    /// = -2.0f;
    pub room_water_level: f32,
}

/// Where a compressed room is drawn: it's turned around its center, and then moved.
#[derive(Clone, Copy)]
pub struct RoomPlace {
    xyz: [f32; 3],
    pub rotation: u16,
    sine: f32,
    cosine: f32,
}

impl RoomPlace {
    pub fn new(xyz: [f32; 3], rotation: u16) -> Self {
        let angle = rotation as f32 * (2.0 * PI / 65536.0);
        RoomPlace { xyz, rotation, sine: sin(angle), cosine: cos(angle) }
    }

    pub fn apply(&self, [x, y, z]: [f32; 3]) -> [f32; 3] {
        let [x, y] = self.apply_flat([x, y]);
        [x, y, z + self.xyz[Z]]
    }

    /// For what has no height
    pub fn apply_flat(&self, xy: [f32; 2]) -> [f32; 2] {
        let [x, y] = self.turn(xy);
        [x + self.xyz[X], y + self.xyz[Y]]
    }

    /// Only turns it around the center of the room
    pub fn turn(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        [self.cosine * x - self.sine * y, self.sine * x + self.cosine * y]
    }
}

impl Default for RoomState {
    fn default() -> Self {
        Self {
            global_room_changed: false,
            global_room_active_group: 0,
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

    /// This function spawns all of the characters & particles in the room...
    /// Doors too...
    pub fn room_spawn_all(&mut self, plan: RoomPlan) {
        let RoomPlan { srf_file, rotation, door_walls, defeated_objects, seed, mut object_group, .. } = plan;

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
                                if defeated_objects != NULL && type_ == CHARACTER && object_number < 64 {
                                    do_spawn = self.mem[defeated_objects + (object_number >> 3) as u32];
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
                if door_walls != NULL {
                    found_door = false;
                    for j in 0..5u16 {
                        if self.mem[door_walls + j as u32] as u16 == i {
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

    /// The place of something in a compressed (.SRF) room, which is written in 1/256 feet.
    pub fn srf_xyz(&self, at: Ptr) -> [f32; 3] {
        [at, at + 2, at + 4].map(|at| self.sdf_read_unsigned_short(at) as i16 as f32 * ONE_OVER_256)
    }

    /// Like [`Game::srf_xyz`], for what has no height...  Also the texture vertices.
    pub fn srf_xy(&self, at: Ptr) -> [f32; 2] {
        [at, at + 2].map(|at| self.sdf_read_unsigned_short(at) as i16 as f32 * ONE_OVER_256)
    }

    /// This function draws a compressed (.SRF) room...  Used for the minimap, and also for
    /// the room editor tool.
    pub fn room_draw_srf(&mut self, x: f32, y: f32, z: f32, data: Ptr, color_rgb: Ptr, rotation: u16, mode: u8) {
        let place = RoomPlace::new([x, y, z], rotation);
        self.display_color(color_rgb);
        if mode & 240 == ROOM_MODE_MINIMAP {
            // Draw the minimap geometry...
            let minimap_data = data + self.sdf_read_unsigned_int(data + SRF_MINIMAP_OFFSET);
            let vertex_data = data + self.sdf_read_unsigned_int(data + SRF_VERTEX_OFFSET) + 2;
            for i in 0..self.sdf_read_unsigned_short(minimap_data) as u32 {
                let triangle = minimap_data + 2 + i * 6;
                display_start_fan();
                for corner in [triangle, triangle + 2, triangle + 4] {
                    let vertex = vertex_data + self.sdf_read_unsigned_short(corner) as u32 * 6;
                    let [x, y, z] = place.apply(self.srf_xyz(vertex));
                    display_vertex_xyz(x, y, z);
                }
                display_end();
            }
        }
        if DEVTOOL {
            self.room_editor_draw(data, place, color_rgb, mode);
        }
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
        let room_light = self.room_light();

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
                            let light = if flags & ROOM_TEXTURE_FLAG_SMOOTH != 0 {
                                self.mem[current_vertex_data + 25]
                            } else {
                                ((self.mem[current_vertex_data + 25] as i32
                                    * self.mem[current_tex_vertex_data + 21] as i32)
                                    >> 8) as u8
                            };
                            let color = if flags & ROOM_TEXTURE_FLAG_PAPERDOLL != 0 {
                                [((light as i32 + 255) >> 1) as u8; 3]
                            } else {
                                room_light.color(light, self.mem.f32(current_vertex_data + 8))
                            };
                            self.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&color);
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
