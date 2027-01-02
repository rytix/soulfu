// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::prelude::*;
use crate::world::dwarf_siege::DwarfSiege;
use crate::world::forest_quest::ForestQuest;
use crate::world::room_build::RoomPlan;

pub const MAP_ROOM_FLAG_FOUND: u8 = 128;
pub const MAP_ROOM_FLAG_DUAL_LEVEL: u8 = 64;
pub const MAP_ROOM_FLAG_TOWN: u8 = 32;
pub const MAP_ROOM_FLAG_BOSS: u8 = 16;
pub const MAP_ROOM_FLAG_VIRTUE: u8 = 8;
pub const MAP_ROOM_FLAG_OUTSIDE: u8 = 4;
pub const MAP_ROOM_FLAG_VISITED: u8 = 2;
pub const MAP_ROOM_FLAG_DESERT_REWARD: u8 = 1;
// What the scripts can ask about a room with SYS_MAPROOM...
pub const MAP_ROOM_SRF: i32 = 0;
pub const MAP_ROOM_X: i32 = 1;
pub const MAP_ROOM_Y: i32 = 2;
pub const MAP_ROOM_DOOR_X: i32 = 3;
pub const MAP_ROOM_DOOR_Y: i32 = 4;
pub const MAP_ROOM_DOOR_Z: i32 = 5;
pub const MAP_ROOM_ROTATION: i32 = 6;
pub const MAP_ROOM_SEED: i32 = 7;
pub const MAP_ROOM_TWSET: i32 = 8;
pub const MAP_ROOM_LEVEL: i32 = 9;
pub const MAP_ROOM_FLAGS: i32 = 10;
pub const MAP_ROOM_DIFFICULTY: i32 = 11;
pub const MAP_ROOM_AREA: i32 = 12;
pub const MAP_ROOM_DEFEATED_CHARACTER: i32 = 13;
pub const MAP_ROOM_NEXT_ROOM: i32 = 14;
pub const MAP_ROOM_FROM_ROOM: i32 = 15;
pub const MAP_ROOM_MULTI_CONNECT: i32 = 16;
pub const MAP_ROOM_NUMBER: i32 = 17;
pub const MAP_ROOM_CURRENT: i32 = 18;
pub const MAP_ROOM_DOOR_PUSHBACK: i32 = 19;
pub const MAP_ROOM_DOOR_SPIN: i32 = 20;
pub const MAP_ROOM_LAST_TOWN: i32 = 21;
pub const MAP_ROOM_DESERT_SEALS: i32 = 22;
pub const MAP_ROOM_DESERT_CLAIM: i32 = 23;
pub const MAP_ROOM_DESERT_CONSUME: i32 = 24;
pub const MAP_ROOM_TWIN_MASK: i32 = 25;
pub const MAP_ROOM_WAYSTONE: i32 = 26;
pub const MAP_ROOM_WAYSTONE_SAFE: i32 = 27;
pub const MAP_ROOM_WAYSTONE_X: i32 = 28;
pub const MAP_ROOM_WAYSTONE_Y: i32 = 29;
pub const MAP_ROOM_WAYSTONE_OK: i32 = 30;
pub const MAP_ROOM_WAYSTONE_ENTER: i32 = 31;
pub const MAP_ROOM_WAYSTONE_TURN: i32 = 32;
pub const MAP_ROOM_ENDING_SHOWN: i32 = 33;
// Saved room door-state byte, bits 0..4 are doors, bit 7 is waystone.
const MAP_DOOR_ENDING_SHOWN: u8 = 0x40;
// Existing save room byte: low five bits are doors; this reserved bit
// records explicit awakening. Never derive from FOUND or legacy VISITED.
const MAP_DOOR_WAYSTONE: u8 = 0x80;
pub const MAP_ROOM_REMOVE: i32 = 128;
pub const MAP_ROOM_ADD_ABYSS_FINAL: i32 = 250;
pub const MAP_ROOM_ADD_WIZARD_TOWER: i32 = 251;
pub const MAP_ROOM_ADD_DESERT: i32 = 252;
pub const MAP_ROOM_ADD_FOREST: i32 = 253;
pub const MAP_ROOM_UPDATE_FLAGS: i32 = 254;
pub const MAP_ROOM_ADD: i32 = 255;
pub const MAX_MAP_ROOM: u16 = 4000;
pub const MAX_AUTOMAP_ROOM: u16 = 200;
pub const OVERLAP_DISTANCE: f32 = 200.0;
pub const OVERLAP_DISTANCE_SQUARED: f32 = OVERLAP_DISTANCE * OVERLAP_DISTANCE;
pub const MAX_MULTICONNECT: u16 = 64;

// A tiny map glyph, not a scaled screenshot of a 3D altar. The same
// native world-space extent is retained, with a crisp 110-unit silhouette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShrineMarker {
    DormantWaystone,
    ActiveWaystone,
    QuestShrine,
}
type GlyphLayer = ([u8; 4], &'static [[f32; 2]]);
const SHRINE_OUTLINE: [u8; 4] = [34, 24, 23, 255];
const SHRINE_GOLD: [u8; 4] = [221, 179, 111, 255];
const SHRINE_TEAL: [u8; 4] = [67, 184, 176, 255];
const SHRINE_MUTED: [u8; 4] = [160, 143, 126, 255];
const SHRINE_AMBER: [u8; 4] = [240, 173, 57, 255];
const SHRINE_BASE: &[GlyphLayer] = &[
    (SHRINE_OUTLINE, &[[-55., 28.],[55., 28.],[55.,53.],[-55.,53.]]),
    (SHRINE_OUTLINE, &[[-35.,14.],[35.,14.],[35.,36.],[-35.,36.]]),
    (SHRINE_GOLD, &[[-48., 36.],[48.,36.],[48.,46.],[-48.,46.]]),
    (SHRINE_GOLD, &[[-28.,21.],[28.,21.],[28.,32.],[-28.,32.]]),
    (SHRINE_OUTLINE, &[[0.,-55.],[34.,-17.],[0.,19.],[-34.,-17.]]),
];
const SHRINE_ACTIVE: &[GlyphLayer] = &[
    (SHRINE_TEAL, &[[0.,-45.],[24.,-17.],[0.,9.],[-24.,-17.]]),
    ([215,249,226,255], &[[0.,-40.],[0.,-19.],[-18.,-17.]]),
];
const SHRINE_DORMANT: &[GlyphLayer] = &[
    (SHRINE_MUTED, &[[0.,-45.],[24.,-17.],[0.,9.],[-24.,-17.]]),
    (SHRINE_OUTLINE, &[[0.,-31.],[12.,-17.],[0.,-3.],[-12.,-17.]]),
];
const SHRINE_QUEST: &[GlyphLayer] = &[
    (SHRINE_AMBER, &[[0.,-45.],[21.,-10.],[13.,5.],[-13.,5.],[-21.,-10.]]),
    ([255,232,159,255], &[[0.,-24.],[8.,-5.],[0.,1.],[-8.,-5.]]),
];

fn shrine_marker_layers(kind: ShrineMarker) -> impl Iterator<Item = &'static GlyphLayer> {
    SHRINE_BASE.iter().chain(match kind {
        ShrineMarker::DormantWaystone => SHRINE_DORMANT,
        ShrineMarker::ActiveWaystone => SHRINE_ACTIVE,
        ShrineMarker::QuestShrine => SHRINE_QUEST,
    }.iter())
}

// Same right/up basis as the legacy textured quad: local x follows side,
// local y follows its perpendicular. Keep the original automap center.
fn shrine_marker_point(center: [f32; 2], side: [f32; 2], p: [f32; 2]) -> [f32; 2] {
    [center[0] + side[0] * p[0] - side[1] * p[1],
     center[1] + side[1] * p[0] + side[0] * p[1]]
}

#[derive(Clone)]
pub struct MapState {
    pub num_map_room: u16,
    pub num_automap_room: u16,
    pub automap_room_list: [u16; 200],
    pub map_current_room: u16,
    pub map_last_town_room: u16,
    /// For figgerin' door xyz location on room change...
    pub map_room_door_pushback: f32,
    pub num_multiconnect: u16,
    pub map_multiconnect_list: [u16; 64],
    pub map_add_srf_file: Ptr,
    pub map_add_x: f32,
    pub map_add_y: f32,
    pub map_add_rotation: u16,
    pub map_add_seed: u8,
    pub map_add_twset: u8,
    pub map_add_level: u8,
    pub map_add_flags: u8,
    pub map_add_difficulty: u8,
    pub map_add_area: u8,
    pub map_add_from_room: u16,
    pub map_add_multi_connect: u8,
    pub automap_prime_level: u8,
    /// For telling players their new spin on room change...
    pub map_room_door_spin: u16,
    pub forest_quest: ForestQuest,
    pub dwarf_siege: DwarfSiege,
    // Runtime only. The save continues to use the single existing room bit.
    waystone_template_valid: [Option<bool>; 5],
    waystone_landing_cache: Option<(u16, u16, Option<([f32; 2], u8)>)>,
    waystone_arrival: Option<u16>,
    #[cfg(test)]
    pub(super) devourer_test_enabled: bool,
}

impl Default for MapState {
    fn default() -> Self {
        Self {
            num_map_room: 0,
            num_automap_room: 0,
            automap_room_list: [0; 200],
            map_current_room: 0,
            map_last_town_room: 0,
            map_room_door_pushback: 0.0,
            num_multiconnect: 0,
            map_multiconnect_list: [0; 64],
            map_add_srf_file: NULL,
            map_add_x: 0.0,
            map_add_y: 0.0,
            map_add_rotation: 0,
            map_add_seed: 0,
            map_add_twset: 0,
            map_add_level: 0,
            map_add_flags: 0,
            map_add_difficulty: 0,
            map_add_area: 0,
            map_add_from_room: 0,
            map_add_multi_connect: 0,
            automap_prime_level: 0,
            map_room_door_spin: 0,
            forest_quest: ForestQuest::default(),
            dwarf_siege: DwarfSiege::default(),
            waystone_template_valid: [None; 5],
            waystone_landing_cache: None,
            waystone_arrival: None,
            #[cfg(test)]
            devourer_test_enabled: false,
        }
    }
}

impl Game {
    /// This function clears the map...
    pub fn map_clear(&mut self) {
        self.encounter.reset();
        self.arena_training = Default::default();
        self.map.num_map_room = 0;
        self.map.forest_quest = ForestQuest::default();
        self.map.dwarf_siege = DwarfSiege::default();
        self.map.waystone_template_valid = [None; 5];
        self.map.waystone_landing_cache = None;
        self.map.waystone_arrival = None;
    }

    /// This function returns TRUE if the hallway between room_a and room_b intersects
    /// any other room on the map...
    pub fn map_doors_overlap(&mut self, room_a: u16, room_a_wall: u8, room_b: u16, room_b_wall: u8) -> bool {
        let stack = self.mem.enter();
        let room_a_xyz = self.mem.alloca(12); // [f32; 3]
        let room_a_door_xyz = self.mem.alloca(12); // [f32; 3]
        let room_b_xyz = self.mem.alloca(12); // [f32; 3]
        let room_b_door_xyz = self.mem.alloca(12); // [f32; 3]

        // Find the endpoints of the hallway...
        self.mem.set_f32(room_a_xyz, (self.mem.u16(MAP_ROOM_DATA + room_a as u32 * 40 + 4) as f32 - 32768.0) * 10.0);
        self.mem
            .set_f32(room_a_xyz + 4, (self.mem.u16(MAP_ROOM_DATA + room_a as u32 * 40 + 6) as f32 - 32768.0) * 10.0);
        self.mem.set_f32(room_a_xyz + 8, 0.0);
        let room_a_srf = self.model_slot_get_ptr(MAP_ROOM_DATA + room_a as u32 * 40);
        let room_a_rotation = self.mem.u16(MAP_ROOM_DATA + room_a as u32 * 40 + 8);
        self.room_find_wall_center(room_a_srf, room_a_rotation, room_a_wall as u16, room_a_door_xyz, room_a_xyz, 0.0);

        self.mem.set_f32(room_b_xyz, (self.mem.u16(MAP_ROOM_DATA + room_b as u32 * 40 + 4) as f32 - 32768.0) * 10.0);
        self.mem
            .set_f32(room_b_xyz + 4, (self.mem.u16(MAP_ROOM_DATA + room_b as u32 * 40 + 6) as f32 - 32768.0) * 10.0);
        self.mem.set_f32(room_b_xyz + 8, 0.0);
        let room_b_srf = self.model_slot_get_ptr(MAP_ROOM_DATA + room_b as u32 * 40);
        let room_b_rotation = self.mem.u16(MAP_ROOM_DATA + room_b as u32 * 40 + 8);
        self.room_find_wall_center(room_b_srf, room_b_rotation, room_b_wall as u16, room_b_door_xyz, room_b_xyz, 0.0);
        let mut check_vertex_xy: [[f32; 2]; 3] = [[0.0; 2]; 3];

        // Find 3 points along the line to check...
        check_vertex_xy[0][X] = self.mem.f32(room_a_door_xyz) * 0.75 + self.mem.f32(room_b_door_xyz) * 0.25;
        check_vertex_xy[0][Y] = self.mem.f32(room_a_door_xyz + 4) * 0.75 + self.mem.f32(room_b_door_xyz + 4) * 0.25;
        check_vertex_xy[1][X] = self.mem.f32(room_a_door_xyz) * 0.50 + self.mem.f32(room_b_door_xyz) * 0.50;
        check_vertex_xy[1][Y] = self.mem.f32(room_a_door_xyz + 4) * 0.50 + self.mem.f32(room_b_door_xyz + 4) * 0.50;
        check_vertex_xy[2][X] = self.mem.f32(room_a_door_xyz) * 0.25 + self.mem.f32(room_b_door_xyz) * 0.75;
        check_vertex_xy[2][Y] = self.mem.f32(room_a_door_xyz + 4) * 0.25 + self.mem.f32(room_b_door_xyz + 4) * 0.75;

        // Now check our hallway against every other room...
        let room_a_level = self.mem[MAP_ROOM_DATA + room_a as u32 * 40 + 12];
        let room_b_level = self.mem[MAP_ROOM_DATA + room_b as u32 * 40 + 12];
        let mut check_xy: [f32; 2] = [0.0; 2];
        let mut temp_xyz: [f32; 3] = [0.0; 3];
        let mut dis_xy: [f32; 2] = [0.0; 2];
        let mut vertex_xyz: [f32; 3] = [0.0; 3];
        let mut triangle_vertex_xy: [[f32; 2]; 3] = [[0.0; 2]; 3];
        let mut triangle_normal_xy: [[f32; 2]; 3] = [[0.0; 2]; 3];
        for room_c in 0..self.map.num_map_room {
            if room_c != room_a && room_c != room_b {
                let room_c_level = self.mem[MAP_ROOM_DATA + room_c as u32 * 40 + 12];
                if room_c_level == room_a_level || room_c_level == room_b_level {
                    let room_c_srf = self.model_slot_get_ptr(MAP_ROOM_DATA + room_c as u32 * 40);
                    let room_c_rotation = self.mem.u16(MAP_ROOM_DATA + room_c as u32 * 40 + 8);
                    let angle = room_c_rotation as f32 * (2.0 * PI / 65536.0);
                    let sine = sin(angle);
                    let cosine = cos(angle);
                    let x = (self.mem.u16(MAP_ROOM_DATA + room_c as u32 * 40 + 4) as f32 - 32768.0) * 10.0;
                    let y = (self.mem.u16(MAP_ROOM_DATA + room_c as u32 * 40 + 6) as f32 - 32768.0) * 10.0;
                    let z: f32 = 0.0;

                    // Read the SRF file header...
                    let mut room_c_vertex_data =
                        room_c_srf + self.sdf_read_unsigned_int(room_c_srf + SRF_VERTEX_OFFSET);
                    room_c_vertex_data += 2;
                    let mut room_c_minimap_data =
                        room_c_srf + self.sdf_read_unsigned_int(room_c_srf + SRF_MINIMAP_OFFSET);
                    let room_c_num_minimap_triangle = self.sdf_read_unsigned_short(room_c_minimap_data);
                    room_c_minimap_data += 2;

                    // Go through each of our check vertices....
                    for i in 0..3u16 {
                        check_xy[X] = check_vertex_xy[i as usize][X];
                        check_xy[Y] = check_vertex_xy[i as usize][Y];

                        // Go through each minimap triangle of room_c
                        let vertex_data = room_c_vertex_data;
                        let mut data = room_c_minimap_data;
                        for _j in 0..room_c_num_minimap_triangle {
                            // Find location of each vertex of this triangle...
                            for k in 0..3u16 {
                                let m = self.sdf_read_unsigned_short(data);
                                data += 2;
                                {
                                    temp_xyz[X] = self.sdf_read_unsigned_short(vertex_data + m as u32 * 6) as i16
                                        as f32
                                        * ONE_OVER_256;
                                    temp_xyz[Y] = self.sdf_read_unsigned_short(vertex_data + m as u32 * 6 + 2) as i16
                                        as f32
                                        * ONE_OVER_256;
                                    temp_xyz[Z] = self.sdf_read_unsigned_short(vertex_data + m as u32 * 6 + 4) as i16
                                        as f32
                                        * ONE_OVER_256;
                                    vertex_xyz[X] = cosine * temp_xyz[X] - sine * temp_xyz[Y] + x;
                                    vertex_xyz[Y] = sine * temp_xyz[X] + cosine * temp_xyz[Y] + y;
                                    vertex_xyz[Z] = temp_xyz[Z] + z;
                                }
                                triangle_vertex_xy[k as usize][X] = vertex_xyz[X];
                                triangle_vertex_xy[k as usize][Y] = vertex_xyz[Y];
                            }

                            // Now find a normal vector for each edge of this triangle...
                            for k in 0..3u16 {
                                let m = ((k as i32 + 1) % 3) as u16;
                                triangle_normal_xy[k as usize][X] =
                                    -(triangle_vertex_xy[m as usize][Y] - triangle_vertex_xy[k as usize][Y]);
                                triangle_normal_xy[k as usize][Y] =
                                    triangle_vertex_xy[m as usize][X] - triangle_vertex_xy[k as usize][X];
                            }

                            // Now check the check vertex against each edge normal...
                            let mut positive_count: u8 = 0;
                            for k in 0..3u16 {
                                dis_xy[X] = check_xy[X] - triangle_vertex_xy[k as usize][X];
                                dis_xy[Y] = check_xy[Y] - triangle_vertex_xy[k as usize][Y];
                                let dot = dis_xy[X] * triangle_normal_xy[k as usize][X]
                                    + dis_xy[Y] * triangle_normal_xy[k as usize][Y];
                                if dot > 0.0 {
                                    positive_count += 1;
                                }
                            }

                            // If all 3 dot products were positive, it means our check vertex lies within the triangle...
                            if positive_count == 3 {
                                self.mem.leave(stack);
                                return true;
                            }
                        }
                    }
                }
            }
        }
        self.mem.leave(stack);
        false
    }

    /// This function adds a door between two rooms...  Returns TRUE if it
    /// worked, or FALSE if it didn't...  May fail if rooms are too far
    /// apart, or if there are too many doors in the rooms already, or if
    /// the best walls aren't useable (walls might have doors in 'em already
    /// or walls might not be flagged for doors)...
    pub fn map_connect_rooms(&mut self, room_a: u16, room_b: u16) -> bool {
        let stack = self.mem.enter();
        let vector_xy = self.mem.alloca(8); // [f32; 2]
        let mut room_a_xy: [f32; 2] = [0.0; 2];
        let mut room_b_xy: [f32; 2] = [0.0; 2];

        if room_a < self.map.num_map_room && room_b < self.map.num_map_room {
            let mut num_door_a: u8 = 0;
            let mut num_door_b: u8 = 0;
            for i in 0..5u16 {
                if self.mem.u16(MAP_ROOM_DATA + room_a as u32 * 40 + 14 + ((i as u32) << 1)) < self.map.num_map_room {
                    num_door_a += 1;
                }
                if self.mem.u16(MAP_ROOM_DATA + room_b as u32 * 40 + 14 + ((i as u32) << 1)) < self.map.num_map_room {
                    num_door_b += 1;
                }
            }

            if num_door_a < 5 && num_door_b < 5 {
                // Find the best wall for each room (wall normal must be pointing in general direction of
                // other room & be flagged as doorable & be unused)...
                let room_a_srf_file = self.model_slot_get_ptr(MAP_ROOM_DATA + room_a as u32 * 40);
                room_a_xy[X] = (self.mem.u16(MAP_ROOM_DATA + room_a as u32 * 40 + 4) as f32 - 32768.0) * 10.0;
                room_a_xy[Y] = (self.mem.u16(MAP_ROOM_DATA + room_a as u32 * 40 + 6) as f32 - 32768.0) * 10.0;
                let room_a_rotation = self.mem.u16(MAP_ROOM_DATA + room_a as u32 * 40 + 8);
                let room_b_srf_file = self.model_slot_get_ptr(MAP_ROOM_DATA + room_b as u32 * 40);
                room_b_xy[X] = (self.mem.u16(MAP_ROOM_DATA + room_b as u32 * 40 + 4) as f32 - 32768.0) * 10.0;
                room_b_xy[Y] = (self.mem.u16(MAP_ROOM_DATA + room_b as u32 * 40 + 6) as f32 - 32768.0) * 10.0;
                let room_b_rotation = self.mem.u16(MAP_ROOM_DATA + room_b as u32 * 40 + 8);
                self.mem.set_f32(vector_xy, room_b_xy[X] - room_a_xy[X]);
                self.mem.set_f32(vector_xy + 4, room_b_xy[Y] - room_a_xy[Y]);
                let dis = sqrt(
                    self.mem.f32(vector_xy) * self.mem.f32(vector_xy)
                        + self.mem.f32(vector_xy + 4) * self.mem.f32(vector_xy + 4),
                ) + 0.0001;

                self.mem.set_f32(vector_xy, self.mem.f32(vector_xy) / dis);
                self.mem.set_f32(vector_xy + 4, self.mem.f32(vector_xy + 4) / dis);
                let mut allow_bottom_doors = true;
                if self.mem[MAP_ROOM_DATA + room_a as u32 * 40 + 13] & MAP_ROOM_FLAG_DUAL_LEVEL != 0 {
                    allow_bottom_doors = false;
                    if self.mem[MAP_ROOM_DATA + room_b as u32 * 40 + 12]
                        > self.mem[MAP_ROOM_DATA + room_a as u32 * 40 + 12]
                    {
                        allow_bottom_doors = true;
                    }
                }
                let room_a_wall = self.room_find_best_wall(
                    room_a_srf_file,
                    allow_bottom_doors,
                    room_a_rotation,
                    vector_xy,
                    MAP_ROOM_DATA + room_a as u32 * 40 + 24,
                );

                self.mem.set_f32(vector_xy, -self.mem.f32(vector_xy));
                self.mem.set_f32(vector_xy + 4, -self.mem.f32(vector_xy + 4));
                allow_bottom_doors = true;
                if self.mem[MAP_ROOM_DATA + room_b as u32 * 40 + 13] & MAP_ROOM_FLAG_DUAL_LEVEL != 0 {
                    allow_bottom_doors = false;
                    if self.mem[MAP_ROOM_DATA + room_a as u32 * 40 + 12]
                        > self.mem[MAP_ROOM_DATA + room_b as u32 * 40 + 12]
                    {
                        allow_bottom_doors = true;
                    }
                }
                let room_b_wall = self.room_find_best_wall(
                    room_b_srf_file,
                    allow_bottom_doors,
                    room_b_rotation,
                    vector_xy,
                    MAP_ROOM_DATA + room_b as u32 * 40 + 24,
                );
                if room_a_wall < 255 && room_b_wall < 255 {
                    // Make sure the hallway doesn't run into any other room ('cause that gets confusing)
                    // Hallways can crisscross one another, though...
                    if !self.map_doors_overlap(room_a, room_a_wall, room_b, room_b_wall) {
                        // Add the door to each door list...
                        self.mem.set_u16(MAP_ROOM_DATA + room_a as u32 * 40 + 14 + ((num_door_a as u32) << 1), room_b);
                        self.mem.set_u16(MAP_ROOM_DATA + room_b as u32 * 40 + 14 + ((num_door_b as u32) << 1), room_a);

                        // Remember which wall each door should attach to...
                        self.mem[MAP_ROOM_DATA + room_a as u32 * 40 + (num_door_a as u32 + 24)] = room_a_wall;
                        self.mem[MAP_ROOM_DATA + room_b as u32 * 40 + (num_door_b as u32 + 24)] = room_b_wall;
                        self.mem.leave(stack);
                        return true;
                    }
                }
            }
        }
        self.mem.leave(stack);
        false
    }

    /// This function returns TRUE if any exterior wall vertex of room_a lie within any
    /// minimap triangle of room_b...
    pub fn map_rooms_overlap_elaborate(
        &self,
        room_a_srf: Ptr,
        room_a_xy: Ptr,
        room_a_rotation: u16,
        room_b_srf: Ptr,
        room_b_xy: Ptr,
        room_b_rotation: u16,
    ) -> bool {
        let mut angle = room_a_rotation as f32 * (2.0 * PI / 65536.0);
        let room_a_sine = sin(angle);
        let room_a_cosine = cos(angle);
        angle = room_b_rotation as f32 * (2.0 * PI / 65536.0);
        let room_b_sine = sin(angle);
        let room_b_cosine = cos(angle);
        let z: f32 = 0.0;

        // Read the SRF file headers...
        let mut room_a_vertex_data = room_a_srf + self.sdf_read_unsigned_int(room_a_srf + SRF_VERTEX_OFFSET);
        room_a_vertex_data += 2;
        let mut room_a_exterior_wall_data =
            room_a_srf + self.sdf_read_unsigned_int(room_a_srf + SRF_EXTERIOR_WALL_OFFSET);
        let room_a_num_exterior_wall = self.sdf_read_unsigned_short(room_a_exterior_wall_data);
        room_a_exterior_wall_data += 2;
        let mut room_b_vertex_data = room_b_srf + self.sdf_read_unsigned_int(room_b_srf + SRF_VERTEX_OFFSET);
        room_b_vertex_data += 2;
        let mut room_b_minimap_data = room_b_srf + self.sdf_read_unsigned_int(room_b_srf + SRF_MINIMAP_OFFSET);
        let room_b_num_minimap_triangle = self.sdf_read_unsigned_short(room_b_minimap_data);
        room_b_minimap_data += 2;
        let mut vertex_xyz: [f32; 3] = [0.0; 3];
        let mut check_xy: [f32; 2] = [0.0; 2];
        let mut temp_xyz: [f32; 3] = [0.0; 3];
        let mut dis_xy: [f32; 2] = [0.0; 2];
        let mut triangle_vertex_xy: [[f32; 2]; 3] = [[0.0; 2]; 3];
        let mut triangle_normal_xy: [[f32; 2]; 3] = [[0.0; 2]; 3];

        // Go through each exterior wall vertex of room_a
        for _i in 0..room_a_num_exterior_wall {
            let mut vertex_data = room_a_vertex_data;
            let mut sine = room_a_sine;
            let mut cosine = room_a_cosine;
            let mut x = self.mem.f32(room_a_xy);
            let mut y = self.mem.f32(room_a_xy + 4);
            let mut m = self.sdf_read_unsigned_short(room_a_exterior_wall_data);
            room_a_exterior_wall_data += 3;
            {
                temp_xyz[X] = self.sdf_read_unsigned_short(vertex_data + m as u32 * 6) as i16 as f32 * ONE_OVER_256;
                temp_xyz[Y] = self.sdf_read_unsigned_short(vertex_data + m as u32 * 6 + 2) as i16 as f32 * ONE_OVER_256;
                temp_xyz[Z] = self.sdf_read_unsigned_short(vertex_data + m as u32 * 6 + 4) as i16 as f32 * ONE_OVER_256;
                vertex_xyz[X] = cosine * temp_xyz[X] - sine * temp_xyz[Y] + x;
                vertex_xyz[Y] = sine * temp_xyz[X] + cosine * temp_xyz[Y] + y;
                vertex_xyz[Z] = temp_xyz[Z] + z;
            }
            check_xy[X] = vertex_xyz[X];
            check_xy[Y] = vertex_xyz[Y];

            // Go through each minimap triangle of room_b
            vertex_data = room_b_vertex_data;
            sine = room_b_sine;
            cosine = room_b_cosine;
            x = self.mem.f32(room_b_xy);
            y = self.mem.f32(room_b_xy + 4);
            let mut data = room_b_minimap_data;
            for _j in 0..room_b_num_minimap_triangle {
                // Find location of each vertex of this triangle...
                for k in 0..3u16 {
                    m = self.sdf_read_unsigned_short(data);
                    data += 2;
                    {
                        temp_xyz[X] =
                            self.sdf_read_unsigned_short(vertex_data + m as u32 * 6) as i16 as f32 * ONE_OVER_256;
                        temp_xyz[Y] =
                            self.sdf_read_unsigned_short(vertex_data + m as u32 * 6 + 2) as i16 as f32 * ONE_OVER_256;
                        temp_xyz[Z] =
                            self.sdf_read_unsigned_short(vertex_data + m as u32 * 6 + 4) as i16 as f32 * ONE_OVER_256;
                        vertex_xyz[X] = cosine * temp_xyz[X] - sine * temp_xyz[Y] + x;
                        vertex_xyz[Y] = sine * temp_xyz[X] + cosine * temp_xyz[Y] + y;
                        vertex_xyz[Z] = temp_xyz[Z] + z;
                    }
                    triangle_vertex_xy[k as usize][X] = vertex_xyz[X];
                    triangle_vertex_xy[k as usize][Y] = vertex_xyz[Y];
                }

                // Now find a normal vector for each edge of this triangle...
                for k in 0..3u16 {
                    m = ((k as i32 + 1) % 3) as u16;
                    triangle_normal_xy[k as usize][X] =
                        -(triangle_vertex_xy[m as usize][Y] - triangle_vertex_xy[k as usize][Y]);
                    triangle_normal_xy[k as usize][Y] =
                        triangle_vertex_xy[m as usize][X] - triangle_vertex_xy[k as usize][X];
                }

                // Now check the check vertex against each edge normal...
                let mut positive_count: u8 = 0;
                for k in 0..3u16 {
                    dis_xy[X] = check_xy[X] - triangle_vertex_xy[k as usize][X];
                    dis_xy[Y] = check_xy[Y] - triangle_vertex_xy[k as usize][Y];
                    let dot =
                        dis_xy[X] * triangle_normal_xy[k as usize][X] + dis_xy[Y] * triangle_normal_xy[k as usize][Y];
                    if dot > 0.0 {
                        positive_count += 1;
                    }
                }

                // If all 3 dot products were positive, it means our check vertex lies within the triangle...
                if positive_count == 3 {
                    return true;
                }
            }
        }
        false
    }

    /// This function returns TRUE if the two rooms overlap one another...  Should only
    /// be called during a room add (before doors are assigned and such), so it's easy
    /// to remove the bad room...  Returns FALSE if the two rooms do not overlap...
    /// If they don't overlap, but are close to one another, room_b is added to the
    /// map_multiconnect_list[]...  num_multiconnect should be manually reset...
    pub fn map_rooms_overlap(&mut self, room_a: u16, room_b: u16) -> bool {
        let stack = self.mem.enter();
        let room_a_xy = self.mem.alloca(8); // [f32; 2]
        let room_b_xy = self.mem.alloca(8); // [f32; 2]

        if room_a < MAX_MAP_ROOM && room_b < MAX_MAP_ROOM {
            // Check if they're on the same level...
            let room_a_level = self.mem[MAP_ROOM_DATA + room_a as u32 * 40 + 12];
            let room_a_flags = self.mem[MAP_ROOM_DATA + room_a as u32 * 40 + 13];
            let room_b_level = self.mem[MAP_ROOM_DATA + room_b as u32 * 40 + 12];
            let room_b_flags = self.mem[MAP_ROOM_DATA + room_b as u32 * 40 + 13];
            if room_a_level == room_b_level
                || (room_a_level as i32 + 1 == room_b_level as i32 && room_a_flags & MAP_ROOM_FLAG_DUAL_LEVEL != 0)
                || (room_b_level as i32 + 1 == room_a_level as i32 && room_b_flags & MAP_ROOM_FLAG_DUAL_LEVEL != 0)
            {
                // They are...  But are they anywhere near one another?
                self.mem
                    .set_f32(room_a_xy, (self.mem.u16(MAP_ROOM_DATA + room_a as u32 * 40 + 4) as f32 - 32768.0) * 10.0);
                self.mem.set_f32(
                    room_a_xy + 4,
                    (self.mem.u16(MAP_ROOM_DATA + room_a as u32 * 40 + 6) as f32 - 32768.0) * 10.0,
                );
                self.mem
                    .set_f32(room_b_xy, (self.mem.u16(MAP_ROOM_DATA + room_b as u32 * 40 + 4) as f32 - 32768.0) * 10.0);
                self.mem.set_f32(
                    room_b_xy + 4,
                    (self.mem.u16(MAP_ROOM_DATA + room_b as u32 * 40 + 6) as f32 - 32768.0) * 10.0,
                );
                let x = self.mem.f32(room_a_xy) - self.mem.f32(room_b_xy);
                let y = self.mem.f32(room_a_xy + 4) - self.mem.f32(room_b_xy + 4);
                let dis = x * x + y * y;
                if dis < OVERLAP_DISTANCE_SQUARED {
                    // They are pretty close to one another...  We'll have to do an elaborate
                    // intersection test...  Check each exterior wall vertex of room against each
                    // minimap triangle of the other.
                    let room_a_srf = self.model_slot_get_ptr(MAP_ROOM_DATA + room_a as u32 * 40);
                    let room_a_rotation = self.mem.u16(MAP_ROOM_DATA + room_a as u32 * 40 + 8);
                    let room_b_srf = self.model_slot_get_ptr(MAP_ROOM_DATA + room_b as u32 * 40);
                    let room_b_rotation = self.mem.u16(MAP_ROOM_DATA + room_b as u32 * 40 + 8);

                    // Check once a to b...
                    if self.map_rooms_overlap_elaborate(
                        room_a_srf,
                        room_a_xy,
                        room_a_rotation,
                        room_b_srf,
                        room_b_xy,
                        room_b_rotation,
                    ) {
                        self.mem.leave(stack);
                        return true;
                    }

                    // Then check b to a...
                    if self.map_rooms_overlap_elaborate(
                        room_b_srf,
                        room_b_xy,
                        room_b_rotation,
                        room_a_srf,
                        room_a_xy,
                        room_a_rotation,
                    ) {
                        self.mem.leave(stack);
                        return true;
                    }

                    // They didn't overlap, but they were close - so let's put room_b into the
                    // multiconnect list...
                    if self.map.num_multiconnect < MAX_MULTICONNECT {
                        self.map.map_multiconnect_list[self.map.num_multiconnect as usize] = room_b;
                        self.map.num_multiconnect += 1;
                    }
                }
            }
        }
        self.mem.leave(stack);
        false
    }

    /// This function adds a room to the map...  Returns TRUE if it worked, FALSE if it didn't...
    /// Should fail if proposed room would overlap an existing room...  Should automagically
    /// connect to nearby rooms on the same level if multi_connect is TRUE...
    pub fn map_add_room(
        &mut self,
        srf_file: Ptr,
        x: f32,
        y: f32,
        rotation: u16,
        seed: u8,
        twset: u8,
        level: u8,
        flags: u8,
        difficulty: u8,
        area: u8,
        from_room: u16,
        multi_connect: u8,
    ) -> bool {
        if self.map.num_map_room < MAX_MAP_ROOM {
            self.model_slot_set_ptr(MAP_ROOM_DATA + self.map.num_map_room as u32 * 40, srf_file);
            self.mem.set_u16(MAP_ROOM_DATA + self.map.num_map_room as u32 * 40 + 4, (x * 0.1 + 32768.0) as i32 as u16);
            self.mem.set_u16(MAP_ROOM_DATA + self.map.num_map_room as u32 * 40 + 6, (y * 0.1 + 32768.0) as i32 as u16);
            self.mem.set_u16(MAP_ROOM_DATA + self.map.num_map_room as u32 * 40 + 8, rotation);
            self.mem[MAP_ROOM_DATA + self.map.num_map_room as u32 * 40 + 10] = seed;
            self.mem[MAP_ROOM_DATA + self.map.num_map_room as u32 * 40 + 11] = twset;
            self.mem[MAP_ROOM_DATA + self.map.num_map_room as u32 * 40 + 12] = level;
            self.mem[MAP_ROOM_DATA + self.map.num_map_room as u32 * 40 + 13] = flags;

            // Do our overlap test to make sure our chosen location is invalid...
            self.map.num_multiconnect = 0;
            for i in 0..self.map.num_map_room {
                if self.map_rooms_overlap(self.map.num_map_room, i) {
                    // Uh, oh...  We've picked a bad spot...  The room has only been partially
                    // added though, so it isn't important to remove it...  We can just return...
                    return false;
                }
            }

            let mut i: u16 = 14;
            while i < 29 {
                // Start as connected to room 65535 - which means not connected...
                // And start used wall list as all 255's...
                self.mem[MAP_ROOM_DATA + self.map.num_map_room as u32 * 40 + i as u32] = 255;
                i += 1;
            }
            self.mem[MAP_ROOM_DATA + self.map.num_map_room as u32 * 40 + 29] = 0; // Door open'd flags
            self.mem[MAP_ROOM_DATA + self.map.num_map_room as u32 * 40 + 30] = difficulty;
            self.mem[MAP_ROOM_DATA + self.map.num_map_room as u32 * 40 + 31] = area;
            i = 32;
            while i < 40 {
                self.mem[MAP_ROOM_DATA + self.map.num_map_room as u32 * 40 + i as u32] = 0;
                i += 1;
            }
            i = self.map.num_map_room;
            self.map.num_map_room += 1;
            let mut connected = self.map_connect_rooms(from_room, i);
            if multi_connect != 0 {
                for j in 0..self.map.num_multiconnect {
                    if self.map.map_multiconnect_list[j as usize] != from_room {
                        connected |= self.map_connect_rooms(self.map.map_multiconnect_list[j as usize], i);
                    }
                }
            }
            if !connected {
                // Uh, oh...  We weren't able to connect this room...  Might not be a problem if
                // we specified no connection (like for the first room spawned)
                if from_room < MAX_MAP_ROOM {
                    // Yup, it's a problem...  We'll just unplop this one and nobody'll notice...
                    self.map.num_map_room -= 1;
                    return false;
                }
            }
            return true;
        }
        false
    }

    /// This function removes the last room from the map...
    pub fn map_remove_room(&mut self) {
        if self.map.num_map_room > 0 {
            self.map.num_map_room -= 1;
            for i in 0..self.map.num_map_room {
                for j in 0..5u16 {
                    if self.mem.u16(MAP_ROOM_DATA + i as u32 * 40 + ((j as u32) << 1) + 14) >= self.map.num_map_room {
                        self.mem.set_u16(MAP_ROOM_DATA + i as u32 * 40 + ((j as u32) << 1) + 14, 65535);
                        self.mem.set_u16(MAP_ROOM_DATA + i as u32 * 40 + j as u32 + 24, 255);
                    }
                }
            }
        }
    }

    pub fn map_automap_prime(&mut self, centerx: f32, centery: f32, level: u8, tolerance: f32) {
        self.map.automap_prime_level = level;
        let mut last_level = level;
        last_level -= 1;
        self.map.num_automap_room = 0;
        for i in 0..self.map.num_map_room {
            if self.mem[MAP_ROOM_DATA + i as u32 * 40 + 13] & MAP_ROOM_FLAG_FOUND != 0
                && (self.mem[MAP_ROOM_DATA + i as u32 * 40 + 12] == level
                    || (self.mem[MAP_ROOM_DATA + i as u32 * 40 + 13] & MAP_ROOM_FLAG_DUAL_LEVEL != 0
                        && self.mem[MAP_ROOM_DATA + i as u32 * 40 + 12] == last_level))
            {
                let roomx = (self.mem.u16(MAP_ROOM_DATA + i as u32 * 40 + 4) as f32 - 32768.0) * 10.0;
                let roomy = (self.mem.u16(MAP_ROOM_DATA + i as u32 * 40 + 6) as f32 - 32768.0) * 10.0;
                let dx = roomx - centerx;
                let dy = roomy - centery;
                if dx > -tolerance && dx < tolerance && dy > -tolerance && dy < tolerance {
                    // Room should be drawn, so add it to the list...
                    if self.map.num_automap_room < MAX_AUTOMAP_ROOM {
                        self.map.automap_room_list[self.map.num_automap_room as usize] = i;
                        self.map.num_automap_room += 1;
                    }
                }
            }
        }
    }

    /// The Desert generation uses generous world-map spacing. Close those gaps only
    /// in the small map, around its current room, without changing room silhouettes.
    pub(super) fn automap_room_center(&self, room: u16, small: bool) -> [f32; 2] {
        let place = |room: u16| {
            let data = MAP_ROOM_DATA + room as u32 * 40;
            [4, 6].map(|field| (self.mem.u16(data + field) as f32 - 32768.0) * 10.0)
        };
        let current = self.map.map_current_room;
        let position = place(room);
        if small && current < self.map.num_map_room && self.mem[MAP_ROOM_DATA + current as u32 * 40 + 31] == 12 {
            let origin = place(current);
            std::array::from_fn(|i| origin[i] + (position[i] - origin[i]) * 0.75)
        } else {
            position
        }
    }

    /// This function draws all of the map rooms that were found by the prime function...  `side` is where the right
    /// side of the screen is, and one of the rooms can be without its icon.
    fn shrine_marker_kind(&mut self, room: u16) -> ShrineMarker {
        if !self.waystone_template_valid(room) {
            return ShrineMarker::QuestShrine;
        }
        let data = map_room(u32::from(room));
        if self.mem[data + 13] & MAP_ROOM_FLAG_VISITED != 0
            && self.mem[data + 29] & MAP_DOOR_WAYSTONE != 0 {
            ShrineMarker::ActiveWaystone
        } else {
            ShrineMarker::DormantWaystone
        }
    }

    fn draw_shrine_marker(&mut self, center: [f32; 2], side: [f32; 2], kind: ShrineMarker) {
        display_texture_off();
        for &(color, points) in shrine_marker_layers(kind) {
            self.mem.slice_mut(COLOR_TEMP, 4).copy_from_slice(&color);
            self.display_color(COLOR_TEMP);
            display_start_fan();
            for &p in points {
                let [x,y] = shrine_marker_point(center, side, p);
                display_vertex_xy(x,y);
            }
            display_end();
        }
        display_texture_on();
        self.display_color(WHITE);
    }

    pub fn map_automap_draw(&mut self, side: [f32; 2], room_without_icon: Option<u16>) {
        let stack = self.mem.enter();
        let room_a_xyz = self.mem.alloca(12); // [f32; 3]
        let room_b_xyz = self.mem.alloca(12); // [f32; 3]
        let room_a_door_xyz = self.mem.alloca(12); // [f32; 3]
        let room_b_door_xyz = self.mem.alloca(12); // [f32; 3]
        let vertex_xy = self.mem.alloca(32); // [[f32; 2]; 4]

        display_texture_off();
        display_zbuffer_off();
        let mut side_xy: [f32; 2] = [0.0; 2];

        // Draw the connections to other rooms first, so they underlay the room drawings...
        for i in 0..self.map.num_automap_room {
            let room_a = self.map.automap_room_list[i as usize];
            let room_a_srf_file = self.model_slot_get_ptr(MAP_ROOM_DATA + room_a as u32 * 40);
            let center = self.automap_room_center(room_a, room_without_icon.is_some());
            self.mem.set_floats(room_a_xyz, &center);
            self.mem.set_f32(room_a_xyz + 8, 0.0);
            let room_a_rotation = self.mem.u16(MAP_ROOM_DATA + room_a as u32 * 40 + 8);
            for j in 0..5u16 {
                let room_b = self.mem.u16(MAP_ROOM_DATA + room_a as u32 * 40 + 14 + ((j as u32) << 1));
                if room_b < self.map.num_map_room
                    && (room_b < room_a
                        || self.mem[MAP_ROOM_DATA + room_a as u32 * 40 + 12]
                            != self.mem[MAP_ROOM_DATA + room_b as u32 * 40 + 12]
                        || self.mem[MAP_ROOM_DATA + room_b as u32 * 40 + 13] & MAP_ROOM_FLAG_FOUND == 0)
                {
                    let room_b_srf_file = self.model_slot_get_ptr(MAP_ROOM_DATA + room_b as u32 * 40);
                    let center = self.automap_room_center(room_b, room_without_icon.is_some());
                    self.mem.set_floats(room_b_xyz, &center);
                    self.mem.set_f32(room_b_xyz + 8, 0.0);
                    let room_b_rotation = self.mem.u16(MAP_ROOM_DATA + room_b as u32 * 40 + 8);

                    // Find the center of the door wall for room_a...
                    let room_a_wall = self.mem[MAP_ROOM_DATA + room_a as u32 * 40 + (24 + j as u32)] as u16;
                    if room_a_wall==255 {
                        if let Some(p)=self.abyss_virtual_xy(room_a) {
                            self.mem.set_floats(room_a_door_xyz,&[self.mem.f32(room_a_xyz)+p[X],self.mem.f32(room_a_xyz+4)+p[Y],0.0]);
                        } else {self.mem.copy(room_a_door_xyz,room_a_xyz,12);}
                    } else {
                        self.room_find_wall_center(
                            room_a_srf_file,
                            room_a_rotation,
                            room_a_wall,
                            room_a_door_xyz,
                            room_a_xyz,
                            0.0,
                        );
                        }
                    self.mem.set_f32(room_a_door_xyz + 8, 0.0);

                    // Now find which wall is used for this door in room_b (which one connects to room_a?)
                    let mut room_b_wall: u16 = 65535;
                    let mut k: u16 = 0;
                    while k < 5 {
                        if self.mem.u16(MAP_ROOM_DATA + room_b as u32 * 40 + 14 + ((k as u32) << 1)) == room_a {
                            room_b_wall = self.mem[MAP_ROOM_DATA + room_b as u32 * 40 + (24 + k as u32)] as u16;
                            k = 5;
                        }
                        k += 1;
                    }

                    // And find the center of the door wall for room_b...
                    if room_b_wall==255 {
                        if let Some(p)=self.abyss_virtual_xy(room_b) {
                            self.mem.set_floats(room_b_door_xyz,&[self.mem.f32(room_b_xyz)+p[X],self.mem.f32(room_b_xyz+4)+p[Y],0.0]);
                        } else {self.mem.copy(room_b_door_xyz,room_b_xyz,12);}
                    } else {
                        self.room_find_wall_center(
                            room_b_srf_file,
                            room_b_rotation,
                            room_b_wall,
                            room_b_door_xyz,
                            room_b_xyz,
                            0.0,
                        );
                        }
                    self.mem.set_f32(room_b_door_xyz + 8, 0.0);

                    // We want to draw the door line as a fat line, and we want to use triangles
                    // to do it (since line drawing runs slow on some cards & we want to keep the
                    // scaling consistant)...  So we'll need to find the corners of the rectangle...
                    side_xy[X] = -(self.mem.f32(room_b_door_xyz + 4) - self.mem.f32(room_a_door_xyz + 4));
                    side_xy[Y] = self.mem.f32(room_b_door_xyz) - self.mem.f32(room_a_door_xyz);
                    let distance = 0.15 * (sqrt(side_xy[X] * side_xy[X] + side_xy[Y] * side_xy[Y]) + 0.0000001);
                    side_xy[X] /= distance;
                    side_xy[Y] /= distance;

                    self.mem.set_f32(vertex_xy, self.mem.f32(room_a_door_xyz) - side_xy[X] - side_xy[Y]);
                    self.mem.set_f32(vertex_xy + 4, self.mem.f32(room_a_door_xyz + 4) - side_xy[Y] + side_xy[X]);

                    self.mem.set_f32(vertex_xy + 8, self.mem.f32(room_b_door_xyz) - side_xy[X] + side_xy[Y]);
                    self.mem.set_f32(vertex_xy + 8 + 4, self.mem.f32(room_b_door_xyz + 4) - side_xy[Y] - side_xy[X]);

                    self.mem.set_f32(vertex_xy + 16, self.mem.f32(room_b_door_xyz) + side_xy[X] + side_xy[Y]);
                    self.mem.set_f32(vertex_xy + 16 + 4, self.mem.f32(room_b_door_xyz + 4) + side_xy[Y] - side_xy[X]);

                    self.mem.set_f32(vertex_xy + 24, self.mem.f32(room_a_door_xyz) + side_xy[X] - side_xy[Y]);
                    self.mem.set_f32(vertex_xy + 24 + 4, self.mem.f32(room_a_door_xyz + 4) + side_xy[Y] + side_xy[X]);

                    // The map uses warm, muted paths from the approved UI palette.
                    let color = if room_a == self.map.map_current_room || room_b == self.map.map_current_room {
                        [221, 179, 111, 255]
                    } else {
                        [135, 100, 78, 255]
                    };
                    self.mem.slice_mut(COLOR_TEMP, 4).copy_from_slice(&color);
                    self.display_color(COLOR_TEMP);

                    display_start_fan();
                    self.display_point(vertex_xy);
                    self.display_point(vertex_xy + 8);
                    self.display_point(vertex_xy + 16);
                    self.display_point(vertex_xy + 24);
                    display_end();
                }
            }
        }

        // Draw the rooms...
        for i in 0..self.map.num_automap_room {
            let room_a = self.map.automap_room_list[i as usize];
            let room_a_srf_file = self.model_slot_get_ptr(MAP_ROOM_DATA + room_a as u32 * 40);
            let center = self.automap_room_center(room_a, room_without_icon.is_some());
            self.mem.set_floats(room_a_xyz, &center);
            let room_a_rotation = self.mem.u16(MAP_ROOM_DATA + room_a as u32 * 40 + 8);

            // Teal current room and muted sandstone/brown discovered rooms. Keep the actual outlines.
            let color = if room_a == self.map.map_current_room { [67, 184, 176, 255] } else { [119, 83, 66, 255] };
            self.mem.slice_mut(COLOR_TEMP, 4).copy_from_slice(&color);
            self.room_draw_srf(
                self.mem.f32(room_a_xyz),
                self.mem.f32(room_a_xyz + 4),
                0.0,
                room_a_srf_file,
                COLOR_TEMP,
                room_a_rotation,
                ROOM_MODE_MINIMAP,
            );
        }

        // Draw the room overlays...
        display_texture_on();
        display_blend_trans();
        self.display_color(WHITE);
        for i in 0..self.map.num_automap_room {
            let room_a = self.map.automap_room_list[i as usize];
            if room_without_icon != Some(room_a)
                && self.mem[MAP_ROOM_DATA + room_a as u32 * 40 + 13]
                    & (MAP_ROOM_FLAG_DUAL_LEVEL | MAP_ROOM_FLAG_TOWN | MAP_ROOM_FLAG_BOSS | MAP_ROOM_FLAG_VIRTUE)
                    != 0
            {
                let center = self.automap_room_center(room_a, room_without_icon.is_some());
                if self.mem[map_room(u32::from(room_a)) + 13] & MAP_ROOM_FLAG_VIRTUE != 0 {
                    let kind = self.shrine_marker_kind(room_a);
                    self.draw_shrine_marker(center, side, kind);
                    continue;
                }
                self.mem.set_floats(room_a_xyz, &center);
                side_xy[X] = -side[Y] * 50.0;
                side_xy[Y] = side[X] * 50.0;

                self.mem.set_f32(vertex_xy, self.mem.f32(room_a_xyz) - side_xy[X] - side_xy[Y]);
                self.mem.set_f32(vertex_xy + 4, self.mem.f32(room_a_xyz + 4) - side_xy[Y] + side_xy[X]);

                self.mem.set_f32(vertex_xy + 8, self.mem.f32(room_a_xyz) - side_xy[X] + side_xy[Y]);
                self.mem.set_f32(vertex_xy + 8 + 4, self.mem.f32(room_a_xyz + 4) - side_xy[Y] - side_xy[X]);

                self.mem.set_f32(vertex_xy + 16, self.mem.f32(room_a_xyz) + side_xy[X] + side_xy[Y]);
                self.mem.set_f32(vertex_xy + 16 + 4, self.mem.f32(room_a_xyz + 4) + side_xy[Y] - side_xy[X]);

                self.mem.set_f32(vertex_xy + 24, self.mem.f32(room_a_xyz) + side_xy[X] - side_xy[Y]);
                self.mem.set_f32(vertex_xy + 24 + 4, self.mem.f32(room_a_xyz + 4) + side_xy[Y] + side_xy[X]);

                if self.mem[MAP_ROOM_DATA + room_a as u32 * 40 + 13] & MAP_ROOM_FLAG_DUAL_LEVEL != 0 {
                    display_pick_texture(self.display.texture_automap_stair);
                }
                if self.mem[MAP_ROOM_DATA + room_a as u32 * 40 + 13] & MAP_ROOM_FLAG_TOWN != 0 {
                    display_pick_texture(self.display.texture_automap_town);
                }
                if self.mem[MAP_ROOM_DATA + room_a as u32 * 40 + 13] & MAP_ROOM_FLAG_BOSS != 0 {
                    display_pick_texture(self.display.texture_automap_boss);
                }
                if self.mem[MAP_ROOM_DATA + room_a as u32 * 40 + 13] & MAP_ROOM_FLAG_DUAL_LEVEL != 0
                    && self.mem[MAP_ROOM_DATA + room_a as u32 * 40 + 12] < self.map.automap_prime_level
                {
                    // Draw < for stairs by flipping > facing image...
                    display_start_fan();
                    display_texpos_xy(1.0, 0.0);
                    self.display_point(vertex_xy);
                    display_texpos_xy(0.0, 0.0);
                    self.display_point(vertex_xy + 8);
                    display_texpos_xy(0.0, 1.0);
                    self.display_point(vertex_xy + 16);
                    display_texpos_xy(1.0, 1.0);
                    self.display_point(vertex_xy + 24);
                    display_end();
                } else {
                    // Draw the image...
                    display_start_fan();
                    display_texpos_xy(0.0, 0.0);
                    self.display_point(vertex_xy);
                    display_texpos_xy(1.0, 0.0);
                    self.display_point(vertex_xy + 8);
                    display_texpos_xy(1.0, 1.0);
                    self.display_point(vertex_xy + 16);
                    display_texpos_xy(0.0, 1.0);
                    self.display_point(vertex_xy + 24);
                    display_end();
                }
            }
        }

        display_zbuffer_on();
        self.mem.leave(stack);
    }
}

// ---- what the scripts ask for

/// Where the data of a room of the map is.  It has 40 bytes:
///
/// 0: its SRF file, 4 and 6: x and y, 8: rotation, 10: seed, 11: textures and walls, 12: level, 13: flags,
/// 14: the 5 rooms next to it, 24: the walls of the 5 doors to them, 29: which doors are open,
/// 30: difficulty, 31: area, 32: which of its 64 objects are defeated.
fn map_room(number: u32) -> Ptr {
    MAP_ROOM_DATA + number * 40
}

/// How `PTRAP.SRC` marks the characters that it hides until somebody steps on it.
const RESERVED_BY_TRAP: u8 = 255;

impl Game {
    /// Used to add a room to the map...  Called several times to specify all the parameters...
    pub fn map_set(&mut self, room: i32, parameter: i32, value: i32) {
        match parameter {
            MAP_ROOM_SRF => self.map.map_add_srf_file = value as u32,
            MAP_ROOM_X => self.map.map_add_x = value as f32,
            MAP_ROOM_Y => self.map.map_add_y = value as f32,
            MAP_ROOM_ROTATION => self.map.map_add_rotation = value as u16,
            MAP_ROOM_SEED => self.map.map_add_seed = value as u8,
            MAP_ROOM_TWSET => self.map.map_add_twset = value as u8,
            MAP_ROOM_LEVEL => self.map.map_add_level = value as u8,
            MAP_ROOM_FLAGS => self.map.map_add_flags = value as u8,
            MAP_ROOM_DIFFICULTY => self.map.map_add_difficulty = value as u8,
            MAP_ROOM_AREA => self.map.map_add_area = value as u8,
            MAP_ROOM_FROM_ROOM => self.map.map_add_from_room = value as u16,
            MAP_ROOM_MULTI_CONNECT => self.map.map_add_multi_connect = value as u8,
            MAP_ROOM_CURRENT => self.map.map_current_room = value as u16,
            MAP_ROOM_DOOR_PUSHBACK => self.map.map_room_door_pushback = value as f32 * 0.01,
            MAP_ROOM_LAST_TOWN => self.map.map_last_town_room = value as u16,
            MAP_ROOM_WAYSTONE => self.waystone_awaken(room, value),
            MAP_ROOM_WAYSTONE_ENTER => self.waystone_prepare_arrival(room, value),
            MAP_ROOM_ENDING_SHOWN => {
                if value==1 && self.map.map_current_room==0 && self.abyss_is_srf(0,"TOWN000")
                    && room>=2 && room<self.map.num_map_room as i32
                    && self.abyss_is_srf(room as u16,"ABYSSF0")
                    && self.abyss_twin_mask(room as u16-2)==Some(3)
                    && self.mem[map_room(room as u32)+13]&1!=0 {
                    self.mem[map_room(room as u32)+29]|=MAP_DOOR_ENDING_SHOWN;
                }
            }
            // Remove the last room added...
            MAP_ROOM_REMOVE => self.map_remove_room(),
            MAP_ROOM_ADD_ABYSS_FINAL => { self.map_add_abyss_final(); }
            MAP_ROOM_ADD_WIZARD_TOWER => {
                self.wizard_tower_add(self.map.map_add_from_room);
            }
            MAP_ROOM_ADD_DESERT => {
                self.desert_add(self.map.map_add_from_room);
            }
            MAP_ROOM_ADD_FOREST => {
                self.forest_add(self.map.map_add_from_room);
            }
            MAP_ROOM_UPDATE_FLAGS => {
                // Hrmmm...  Here we're actually modifying room data, instead of buffering it for later...
                if room < self.map.num_map_room as i32 {
                    self.mem[map_room(room as u32) + 13] = value as u8;
                }
            }
            MAP_ROOM_ADD => {
                self.map_add_room(
                    self.map.map_add_srf_file,
                    self.map.map_add_x,
                    self.map.map_add_y,
                    self.map.map_add_rotation,
                    self.map.map_add_seed,
                    self.map.map_add_twset,
                    self.map.map_add_level,
                    self.map.map_add_flags,
                    self.map.map_add_difficulty,
                    self.map.map_add_area,
                    self.map.map_add_from_room,
                    self.map.map_add_multi_connect,
                );
            }
            _ => {}
        }
    }

    /// Used to get map info...  The room number is only needed for some of the parameters...  Its top
    /// 16 bits are the number of one of its doors, or of one of its objects.
    pub(crate) fn network_room_geometry(&self, room: u16) -> Option<([u8; 5], [u8; 8])> {
        if room >= self.map.num_map_room { return None; }
        let data = map_room(u32::from(room));
        Some((self.mem.slice(data+24,5).try_into().ok()?,self.mem.slice(data+32,8).try_into().ok()?))
    }

    pub fn map_get(&mut self, room: i32, parameter: i32) -> Option<i32> {
        match parameter {
            MAP_ROOM_NUMBER => return Some(self.map.num_map_room as i32),
            MAP_ROOM_CURRENT => return Some(self.map.map_current_room as i32),
            // This is set on a call to room_find_wall_center() with pushback set...
            MAP_ROOM_DOOR_SPIN => return Some(self.map.map_room_door_spin as i32),
            MAP_ROOM_LAST_TOWN => return Some(self.abyss_checkpoint().unwrap_or(self.map.map_last_town_room) as i32),
            MAP_ROOM_DESERT_SEALS => return Some(self.desert_seals_held() as i32),
            MAP_ROOM_DESERT_CLAIM => return Some(self.desert_claim_seals() as i32),
            MAP_ROOM_DESERT_CONSUME => return Some(self.desert_consume_seals() as i32),
            _ => {}
        }
        let door = room >> 16;
        let room = room & 65535;
        if room >= self.map.num_map_room as i32 {
            return None;
        }
        let data = map_room(room as u32);
        Some(match parameter {
            MAP_ROOM_SRF => self.model_slot_get_ptr(data) as i32,
            MAP_ROOM_X => (self.mem.u16(data + 4) as i32 - 32768) * 10,
            MAP_ROOM_Y => (self.mem.u16(data + 6) as i32 - 32768) * 10,
            MAP_ROOM_DOOR_X => self.map_door_center(data, door)[X],
            MAP_ROOM_DOOR_Y => self.map_door_center(data, door)[Y],
            MAP_ROOM_DOOR_Z => self.map_door_center(data, door)[Z],
            MAP_ROOM_ROTATION => self.mem.u16(data + 8) as i32,
            MAP_ROOM_SEED => self.mem[data + 10] as i32,
            MAP_ROOM_TWSET => self.mem[data + 11] as i32,
            MAP_ROOM_LEVEL => self.mem[data + 12] as i32,
            MAP_ROOM_FLAGS | MAP_ROOM_UPDATE_FLAGS => self.mem[data + 13] as i32,
            MAP_ROOM_DIFFICULTY => self.mem[data + 30] as i32,
            MAP_ROOM_AREA => self.mem[data + 31] as i32,
            MAP_ROOM_TWIN_MASK => self.abyss_twin_mask(room as u16).map_or(-1,i32::from),
            MAP_ROOM_ENDING_SHOWN => if room>=2 && self.abyss_is_srf(room as u16,"ABYSSF0")
                && self.abyss_twin_mask(room as u16-2).is_some() {
                i32::from(self.mem[data+29]&MAP_DOOR_ENDING_SHOWN!=0)
            } else {-1},
            MAP_ROOM_WAYSTONE => i32::from(self.mem[data + 13] & MAP_ROOM_FLAG_VISITED != 0
                && self.mem[data + 29] & MAP_DOOR_WAYSTONE != 0
                && self.waystone_template_valid(room as u16)),
            MAP_ROOM_WAYSTONE_SAFE => i32::from(self.waystone_safe(room as u16)),
            MAP_ROOM_WAYSTONE_OK => i32::from(self.waystone_landing_center(room as u16).is_some()),
            MAP_ROOM_WAYSTONE_X | MAP_ROOM_WAYSTONE_Y => self.waystone_landing_center(room as u16)
                .map_or(0, |p| (p[usize::from(parameter == MAP_ROOM_WAYSTONE_Y)]*1000.0).round() as i32),
            MAP_ROOM_WAYSTONE_ENTER => i32::from(self.map.waystone_arrival == Some(room as u16)),
            MAP_ROOM_WAYSTONE_TURN => self.waystone_landing_plan(room as u16)
                .map_or(0, |(_, turn)| i32::from(turn)),
            MAP_ROOM_DEFEATED_CHARACTER => self.map_object_is_defeated(room as u16, door) as i32,
            MAP_ROOM_NEXT_ROOM => self.mem.u16(data + 14 + (((door % 5) as u32) << 1)) as i32,
            _ => return None,
        })
    }

    /// Exact approved native shrine geometry and pedestal approach in SRF
    /// units (1/256 ft). The final landing is resolved on the loaded
    /// heightmap, which also includes generated walls and other native mesh.
    const WAYSTONE_SITES: [(&'static str, [i16; 2], i16, u32); 5] = [
        ("TOWNVR0", [164, -2858], 974, 0xB29EFDDE),
        ("CAVESVR0", [1149, -12043], 0, 0xEC1A42E5),
        ("UPPERVR0", [27, -7990], 0, 0xDB13B397),
        ("LOWERVR0", [516, -4161], 343, 0x7FBAAF23),
        ("MINESVR0", [-4853, -16343], 84, 0xFCBC0005),
    ];

    fn waystone_site(&self, room: u16) -> Option<usize> {
        if room >= self.map.num_map_room {
            return None;
        }
        let data = map_room(u32::from(room));
        if self.mem[data + 13] & MAP_ROOM_FLAG_VIRTUE == 0 || self.mem[data + 11] != 0 {
            return None;
        }
        let srf = self.model_slot_get_ptr(data);
        Self::WAYSTONE_SITES.iter().position(|&(name, _, _, _)| {
            let index = self.sdf_find_filetype(name, SDF_FILE_IS_SRF);
            index != NULL && self.sdf_index_get_data(index) == srf
        })
    }

    fn waystone_center(&self, room: u16) -> Option<[f32; 2]> {
        let site = self.waystone_site(room)?;
        let [x, y] = Self::WAYSTONE_SITES[site].1.map(|v| f32::from(v) / 256.0);
        let angle = self.waystone_angle(room);
        let (s, c) = angle.sin_cos();
        Some([c*x-s*y, s*x+c*y])
    }

    fn waystone_angle(&self, room: u16) -> f32 {
        f32::from(self.mem.u16(map_room(u32::from(room)) + 8)) * std::f32::consts::TAU / 65536.0
    }

    /// Discovery proves the native room/rotation was safe when awakened.
    /// Require the same approved geometry, wall flags and object records on
    /// future travel, including after save/load. Texture names can change.
    /// Cache the fingerprint per loaded asset set, not as a saved game field.
    fn waystone_template_valid(&mut self, room: u16) -> bool {
        let Some(site) = self.waystone_site(room) else { return false; };
        if let Some(valid) = self.map.waystone_template_valid[site] {
            return valid;
        }
        let (name, _, _, expected) = Self::WAYSTONE_SITES[site];
        let index = self.sdf_find_filetype(name, SDF_FILE_IS_SRF);
        let valid = (|| {
            let bytes = self.sdf_file(index);
            let offset = |at: usize| -> Option<usize> {
                Some(u32::from_be_bytes(bytes.get(at..at+4)?.try_into().ok()?) as usize)
            };
            let vertices = offset(40)?;
            let texture = offset(56)?;
            let objects = offset(76)?;
            let groups = u16::from_be_bytes(bytes.get(objects..objects+2)?.try_into().ok()?);
            let mut end = objects + 2;
            for _ in 0..groups {
                let n = u16::from_be_bytes(bytes.get(end..end+2)?.try_into().ok()?);
                end = end.checked_add(2 + usize::from(n)*22)?;
            }
            let mut hash = 2166136261u32;
            for &byte in bytes.get(vertices..texture+32)?.iter().chain(bytes.get(objects..end)?) {
                hash = (hash ^ u32::from(byte)).wrapping_mul(16777619);
            }
            Some(hash == expected)
        })().unwrap_or(false);
        self.map.waystone_template_valid[site] = Some(valid);
        valid
    }

    /// Resolve once from the actual loaded native terrain, not a preview or
    /// raw SRF triangle approximation. All four heroes and both helper
    /// parity lanes must fit, with clearance around their feet.
    fn waystone_landing_center(&mut self, room: u16) -> Option<[f32; 2]> {
        self.waystone_landing_plan(room).map(|(center, _)| center)
    }

    fn waystone_landing_plan(&mut self, room: u16) -> Option<([f32; 2], u8)> {
        if room != self.map.map_current_room || !self.waystone_template_valid(room) {
            return None;
        }
        let rotation = self.mem.u16(map_room(u32::from(room)) + 8);
        if let Some((cached_room, cached_rotation, center)) = self.map.waystone_landing_cache {
            if cached_room == room && cached_rotation == rotation {
                return center;
            }
        }
        let center = self.waystone_search_landing(room);
        self.map.waystone_landing_cache = Some((room, rotation, center));
        center
    }

    fn waystone_search_landing(&self, room: u16) -> Option<([f32; 2], u8)> {
        let site = self.waystone_site(room)?;
        let [x, y] = Self::WAYSTONE_SITES[site].1.map(|v| f32::from(v) / 256.0);
        let base = f32::from(Self::WAYSTONE_SITES[site].2) / 256.0;
        let (s, c) = self.waystone_angle(room).sin_cos();
        let rotate = |x: f32, y: f32| [c*x-s*y, s*x+c*y];
        let terrain = |x: f32, y: f32| self.room_heightmap_height(self.common.roombuffer, x, y);
        // Upper's authored spawn and arrow traps. Never put any arriving
        // character in their trigger radius, even when they respawn later.
        const UPPER_TRAPS: [[f32; 2]; 5] = [
            [-0.168,28.688], [7.117,20.727], [7.594,-16.086],
            [-8.121,-15.543], [-6.844,21.348],
        ];
        let clear = |lx: f32, ly: f32, floor: f32| {
            if site == 2 && UPPER_TRAPS.iter().any(|&[tx,ty]| (lx-tx).hypot(ly-ty) <= 11.1) {
                return false;
            }
            let [wx,wy] = rotate(lx,ly);
            let z = terrain(wx,wy);
            if !(-14.0..16.0).contains(&z) || (z-floor).abs() >= 1.2 {
                return false;
            }
            // Include the exact regression probes at 0.8 ft, a further
            // circular footprint and diagonals. Reject cliff/roof edges.
            [[-0.8,0.0],[0.8,0.0],[0.0,-0.8],[0.0,0.8],
             [-1.15,0.0],[1.15,0.0],[0.0,-1.15],[0.0,1.15],
             [-0.8,-0.8],[-0.8,0.8],[0.8,-0.8],[0.8,0.8]]
                .into_iter().all(|[dx,dy]| {
                    let q = terrain(wx+dx,wy+dy);
                    (q-z).abs() < 1.2 && (q-floor).abs() < 1.2
                })
        };
        // VIRTUE00.DDD is itself part of the native terrain: its front
        // stair is ~15.2 feet from the pedestal and its columns are high.
        // Do not place the party on its raised top or stairs. Search nearby
        // adjacent ground, capped at 19 feet from the *actual pedestal*.
        // A quarter-turn frees the same four-player formation in the
        // narrow safe side approach of the Upper/Castle altars.
        for radius in 0i32..=12 {
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    if dx.abs().max(dy.abs()) != radius { continue; }
                    let cx=x+dx as f32*1.5;
                    let cy=y+dy as f32*1.5;
                    if (cx-x).hypot(cy-y+8.0)>19.0 { continue; }
                    let [wx,wy]=rotate(cx,cy);
                    let floor=terrain(wx,wy);
                    // Allow a neighboring native ground terrace, never a
                    // raised altar roof, and still require every probe to
                    // be flat relative to this same level.
                    if !(base-3.0..=base+0.4).contains(&floor) || !clear(cx,cy,floor) {
                        continue;
                    }
                    for turn in 0u8..4 {
                        if (0..4).all(|slot| {
                            let sx=-4.5+slot as f32*3.0;
                            [0.0,2.0,2.5].into_iter().all(|oy| {
                                let [ox,oy]=Self::waystone_quarter_turn(sx,oy,turn);
                                clear(cx+ox,cy+oy,floor)
                            })
                        }) {
                            return Some((rotate(cx,cy),turn));
                        }
                    }
                }
            }
        }
        None
    }

    fn waystone_quarter_turn(x: f32, y: f32, turn: u8) -> [f32; 2] {
        match turn {
            1 => [-y,x],
            2 => [-x,-y],
            3 => [y,-x],
            _ => [x,y],
        }
    }

    /// Arm a single native room entry only after script confirmation, source
    /// terrain validation and persisted destination geometry verification.
    fn waystone_prepare_arrival(&mut self, source: i32, destination: i32) {
        self.map.waystone_arrival = None;
        if source != i32::from(self.map.map_current_room) || destination == source
            || !(0..i32::from(self.map.num_map_room)).contains(&destination) {
            return;
        }
        let source_data = map_room(source as u32);
        let dest_data = map_room(destination as u32);
        if self.mem[source_data+29] & MAP_DOOR_WAYSTONE == 0
            || self.mem[dest_data+29] & MAP_DOOR_WAYSTONE == 0
            || self.mem[dest_data+13] & MAP_ROOM_FLAG_VISITED == 0
            || !self.waystone_safe(source as u16)
            || self.waystone_landing_center(source as u16).is_none()
            || !self.waystone_template_valid(destination as u16) {
            return;
        }
        let Some(actor) = Character::from_ptr(self.script.current_object_data) else { return; };
        let index = self.sdf_find_filetype("CWAYSTN", SDF_FILE_IS_RUN);
        if index == NULL || self.object.main_character_on[actor.number() as usize] == 0
            || self.object.main_character_script_start[actor.number() as usize] != self.sdf_index_get_data(index) {
            return;
        }
        self.map.waystone_arrival = Some(destination as u16);
    }

    /// Native placement before the destination's first character update.
    /// Preserve exact local heroes and the same direct/one-level helper
    /// ownership contract as CDOOR, never relocate a resident or monster.
    fn waystone_land_party(&mut self, room: u16) {
        let Some(([cx,cy],turn)) = self.waystone_landing_plan(room) else {
            log!("ERROR: previously validated Waystone landing cannot be reconstructed");
            return;
        };
        let (s,c) = self.waystone_angle(room).sin_cos();
        let slot_of = |game: &Self, actor: u16| {
            (0..MAX_LOCAL_PLAYER as u32).find(|&slot| {
                game.is_local_player(i32::from(actor))
                    && game.mem.u16(LOCAL_PLAYER_CHARACTER+slot*2) == actor
            })
        };
        for ch in (0..MAX_CHARACTER as u32).map(Character::nth) {
            if self.object.main_character_on[ch.number() as usize] == 0 || self.mem[ch.team()] != TEAM_GOOD {
                continue;
            }
            let slot = slot_of(self,ch.number());
            let helper = slot.is_none();
            let owner = self.mem.get(ch.owner());
            let slot = slot.or_else(|| slot_of(self,owner)).or_else(|| {
                if owner >= MAX_CHARACTER || self.object.main_character_on[owner as usize] == 0 {
                    return None;
                }
                slot_of(self,self.mem.get(Character::nth(u32::from(owner)).owner()))
            });
            let Some(slot) = slot else { continue; };
            let dx = -4.5 + slot as f32*3.0;
            let dy = if helper { 2.0 + f32::from(ch.number() & 1)*0.5 } else { 0.0 };
            let [dx,dy] = Self::waystone_quarter_turn(dx,dy,turn);
            let [x,y] = [cx+c*dx-s*dy, cy+s*dx+c*dy];
            let z = self.room_heightmap_height(self.common.roombuffer,x,y);
            self.mem.set_floats(ch.ptr(),&[x,y,z,x,y]);
            self.mem.set(ch.floor_z(),z);
            self.mem.set(ch.hover_z(),z+1.0);
            self.mem.set_floats(ch.velocity_x().ptr(),&[0.0;3]);
            if !helper {
                self.mem[ch.action()] = ACTION_STAND;
                self.mem[ch.default_action()] = ACTION_STAND;
                let flags = self.mem.get(ch.flags());
                self.mem.set(ch.flags(),flags | CHAR_ON_GROUND);
            }
        }
    }
    /// No hostile actor, reserved spawn wave or firing native trap. The
    /// scan is native and allocation-free, rather than 4096 script lookups
    /// on every menu-refresh frame.
    fn waystone_safe(&self, room: u16) -> bool {
        if room != self.map.map_current_room || self.waystone_center(room).is_none()
            || self.arena_training.active() { return false; }
        if (0..MAX_CHARACTER as u32).map(Character::nth).any(|ch| {
            let n = ch.number() as usize;
            self.object.main_character_reserve_on[n] == RESERVED_BY_TRAP
                || (self.object.main_character_on[n] != 0 && self.mem[ch.hits()] > 0
                    && matches!(self.mem[ch.team()], TEAM_MONSTER | TEAM_EVIL))
        }) { return false; }
        let upper = self.sdf_find_filetype("UPPERVR0", SDF_FILE_IS_SRF);
        if upper == NULL { return false; }
        let data = map_room(u32::from(room));
        if self.model_slot_get_ptr(data) == self.sdf_index_get_data(upper)
            && !(2..=7).all(|id| self.map_object_is_defeated(room,id)) { return false; }
        let index = self.sdf_find_filetype("PTRAP", SDF_FILE_IS_RUN);
        if index == NULL { return false; }
        let script = self.sdf_index_get_data(index);
        !(0..MAX_PARTICLE as u32).map(Particle::nth).any(|p| {
            let n = p.number() as usize;
            self.object.main_particle_on[n] != 0 && self.object.main_particle_script_start[n] == script
                && self.mem[p.misc(5)] != 0 && self.mem[p.misc(4)] == 0
        })
    }

    /// Only a living local hero actually praying at an eligible native altar
    /// can set the persisted bit. Legacy visit migration never sets this bit.
    fn waystone_awaken(&mut self, room: i32, hero: i32) {
        if room != i32::from(self.map.map_current_room) || !(0..MAX_CHARACTER as i32).contains(&hero)
            || !self.is_local_player(hero) || !self.waystone_safe(room as u16) { return; }
        let Some(landing) = self.waystone_landing_center(room as u16) else { return; };
        let data = map_room(room as u32);
        if self.mem[data + 13] & MAP_ROOM_FLAG_VISITED == 0 { return; }
        let ch = Character::nth(hero as u32);
        if self.script.current_object_data != ch.ptr() || self.object.main_character_on[hero as usize] == 0
            || self.mem[ch.hits()] == 0 || self.mem[ch.team()] != TEAM_GOOD { return; }
        // The visible original altar remains a valid prayer point; the
        // verified adjacent ground is also usable to depart immediately.
        let near=|[x,y]:[f32;2]| {
            let dx=self.mem.get(ch.x())-x;
            let dy=self.mem.get(ch.y())-y;
            let z=self.room_heightmap_height(self.common.roombuffer,x,y);
            dx*dx+dy*dy<100.0 && (self.mem.get(ch.z())-z).abs()<3.0
        };
        if !near(landing) && !self.waystone_center(room as u16).is_some_and(near) { return; }
        self.mem[data + 29] |= MAP_DOOR_WAYSTONE;
    }

    /// The center of a door of a room, multiplied by 100 to fit to int...
    fn map_door_center(&mut self, room_data: Ptr, door: i32) -> [i32; 3] {
        if (0..5).contains(&door) && self.mem[room_data+24+door as u32]==255 {
            let number=((room_data-MAP_ROOM_DATA)/40) as u16;
            if let Some([x,y])=self.abyss_virtual_xy(number){return [(x*100.0) as i32,(y*100.0) as i32,0];}
        }
        self.mem.set_floats(SCRIPT_MATRIX, &[0.0; 6]);
        if door < 5 {
            self.room_find_wall_center(
                self.model_slot_get_ptr(room_data),
                self.mem.u16(room_data + 8),
                self.mem[room_data + (24 + door as u32)] as u16,
                SCRIPT_MATRIX,
                SCRIPT_MATRIX + 12,
                self.map.map_room_door_pushback,
            );
        }
        self.mem.floats::<3>(SCRIPT_MATRIX).map(|place| (place * 100.0) as i32)
    }

    /// Loads a room into the roombuffer, with its walls and pillars.  Without a room of the map (-1) it's
    /// a test room, and all of its doors spawn...
    pub fn map_enter_room(&mut self, srf_file: Ptr, wall_file: Ptr, room: i32) {
        self.network_room_boundary();
        self.map.waystone_landing_cache = None;
        let waystone_arrival = self.map.waystone_arrival.take();
        self.damage.hostile_aggro.fill(None);
        self.blessing.forget_all();
        self.mystic.forget_all();
        self.hubbin.forget_all();
        self.shape_land_all();
        if (0..self.map.num_map_room as i32).contains(&room) {
            // Actual room...
            let data = map_room(room as u32);
            let seed = self.mem[data + 10] as u16;
            self.room_uncompress(RoomPlan {
                srf_file,
                wall_file,
                rotation: self.mem.u16(data + 8),
                door_walls: data + 24,
                defeated_objects: data + 32,
                seed,
                object_group: seed,
            });
        } else {
            // Test room...
            self.room_uncompress(RoomPlan {
                srf_file,
                wall_file,
                rotation: 0,
                door_walls: NULL,
                defeated_objects: NULL,
                seed: 0,
                object_group: self.room.global_room_active_group,
            });
        }
        if waystone_arrival.is_some_and(|destination| i32::from(destination) == room) {
            self.waystone_land_party(room as u16);
        }
        self.encounter_enter(srf_file);
        let backup_object_data = self.script.current_object_data;
        let backup_object_item = self.script.current_object_item;
        self.character_update_all();
        self.script.current_object_data = backup_object_data;
        self.script.current_object_item = backup_object_item;
        self.room.global_room_changed = true;
        self.common.main_timer_length = 32; // Reset the timer to do a few frames...
    }

    /// Restocks a random object for the given room...
    pub fn map_restock_room(&mut self, room: i32) {
        if !(0..self.map.num_map_room as i32).contains(&room) {
            return;
        }
        let data = map_room(room as u32);
        if self.mem[data + 13] & MAP_ROOM_FLAG_BOSS == 0 {
            let srf_file = self.model_slot_get_ptr(data);
            let seed = self.mem[data + 10] as u16;
            self.room_restock_monsters(srf_file, data + 32, self.mem[data + 30], seed, seed);
        }
    }

    // The original 16-object Twins record leaves bits 62/63 unused.
    // These two bits are positive native deaths only, enabled by its room
    // flag and exact appended route. Old saves have neither marker nor route.
    fn abyss_is_srf(&self,room:u16,name:&str)->bool {
        if room>=self.map.num_map_room{return false;}
        let f=self.sdf_find_filetype(name,SDF_FILE_IS_SRF);
        f!=NULL && self.model_slot_get_ptr(map_room(u32::from(room)))==self.sdf_index_get_data(f)
    }

    fn abyss_linked(&self,a:u16,b:u16)->bool {
        (0..5).any(|i|self.mem.u16(map_room(u32::from(a))+14+i*2)==b)
    }

    // New campaigns opt in atomically only when the full native art exists.
    // Old BOSS000 saves keep their actual dragons and existing death bits.
    fn devourer_ready_file(&self)->Option<Ptr> {
        #[cfg(test)]
        if !self.map.devourer_test_enabled { return None; }
        for (name,kind) in [("CDEVOUR",SDF_FILE_IS_RUN),("AVDWHOLE",SDF_FILE_IS_RDY),
            ("AVDRED",SDF_FILE_IS_RDY),("AVDVEIL",SDF_FILE_IS_RDY),("AVDVEIN",SDF_FILE_IS_RGB)] {
            if self.sdf_find_filetype(name,kind)==NULL {return None;}
        }
        // Verify native frame counts and the authored split/death contacts,
        // not merely an identically named but incompatible art package.
        for (name,count,frame,event) in [("AVDWHOLE",454u16,430u16,2u8),
            ("AVDRED",429,119,4),("AVDVEIL",442,137,4)] {
            let file=self.sdf_index_get_data(self.sdf_find_filetype(name,SDF_FILE_IS_RDY));
            if self.mem.u16(file+4)!=count || self.mem[self.rdy_frame(file,frame,0).frame_data+1]!=event{return None;}
        }
        let index=self.sdf_find_filetype("ABYDEV0",SDF_FILE_IS_SRF);
        if index==NULL{return None;}
        let file=self.sdf_index_get_data(index);
        let offset=self.sdf_read_unsigned_int(file+SRF_OBJECT_GROUP_OFFSET);
        let classic=self.sdf_find_filetype("BOSS000",SDF_FILE_IS_SRF);
        if classic==NULL{return None;}
        let classic=self.sdf_index_get_data(classic);
        if self.sdf_read_unsigned_int(classic+SRF_OBJECT_GROUP_OFFSET)!=offset
            || self.mem.slice(file+32,offset-32)!=self.mem.slice(classic+32,offset-32){return None;}
        let group=file+offset;
        if self.sdf_read_unsigned_short(group)!=1||self.sdf_read_unsigned_short(group+2)!=16{return None;}
        for id in 0..16u32 {
            if !matches!(id,7|8) && self.mem.slice(group+4+22*id,22)!=self.mem.slice(classic+offset+4+22*id,22){return None;}
        }
        for id in [7u32,8] {
            let rec=group+4+22*id;
            if self.mem.slice(rec,12)!=b"CDEVOUR.RUN\0" || self.mem[rec+13]!=if id==7{244}else{246} {return None;}
        }
        Some(file)
    }

    pub(super) fn abyss_is_devourer(&self)->bool {
        let room=self.map.map_current_room;
        self.abyss_is_srf(room,"ABYDEV0") && self.abyss_twin_mask(room).is_some()
    }

    /// Only a native actor in the exact new final arena can participate.
    pub(super) fn devourer_phase(&self,ch:Character)->Option<u8> {
        if self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME+u32::from(ch.number())*8,8)!=b"CDEVOUR\0"
            || self.mem[ch.team()]!=TEAM_MONSTER || self.mem.get(ch.owner())<MAX_CHARACTER
            || !self.abyss_is_devourer() {return None;}
        let phase=self.mem[ch.equip_colors(0)]>>6;
        matches!((self.mem[ch.room_object()],phase),(7,0|1)|(8,2)).then_some(phase)
    }

    /// If Violet was killed before a retreat, id7 resumes Verdant, not whole.
    pub(super) fn abyss_devourer_subtype(&self,id:u8,original:u8)->u8 {
        if id==7 && self.abyss_is_devourer() && self.abyss_twin_mask(self.map.map_current_room)==Some(2) {64}
        else {original}
    }
    pub(super) fn abyss_twin_mask(&self,room:u16)->Option<u8>{
        if room>=self.map.num_map_room || self.mem[map_room(u32::from(room))+13]&1==0 || !(self.abyss_is_srf(room,"BOSS000") || self.abyss_is_srf(room,"ABYDEV0"))
            || !self.abyss_is_srf(room+1,"ABYSSH0") || !self.abyss_is_srf(room+2,"ABYSSF0")
            || !self.abyss_linked(room,room+1)||!self.abyss_linked(room+1,room)
            || !self.abyss_linked(room+1,room+2)||!self.abyss_linked(room+2,room+1){return None;}
        Some(self.mem[map_room(u32::from(room))+39]>>6)
    }

    fn abyss_virtual_xy(&self,room:u16)->Option<[f32;2]>{
        if self.abyss_twin_mask(room).is_some(){
            let angle=f32::from(self.mem.u16(map_room(u32::from(room))+8))*std::f32::consts::TAU/65536.0;
            let (s,c)=angle.sin_cos();
            return Some([68.33594*c+1.76953125*s,68.33594*s-1.76953125*c]);
        }
        if room>0 && self.abyss_twin_mask(room-1).is_some(){return Some([0.0,-18.0]);}
        None
    }

    fn abyss_checkpoint(&self)->Option<u16>{
        let current=self.map.map_current_room;
        for back in 0..=2 {
            let Some(twins)=current.checked_sub(back) else {continue;};
            if self.abyss_twin_mask(twins)==Some(3) &&
                self.mem[map_room(u32::from(twins+1))+13]&MAP_ROOM_FLAG_VISITED!=0 {
                return Some(twins+1);
            }
        }
        None
    }

    /// Two new map records, appended after Twins without renumbering old rooms.
    /// One virtual portal link and one real native wall link. The native save
    /// stores these exact records, including the positive death bits.
    pub(super) fn map_add_abyss_final(&mut self)->bool {
        let first=self.map.num_map_room;
        if first==0 || first>253 || !self.abyss_is_srf(first-1,"BOSS000"){return false;}
        let twins=first-1;
        let data=map_room(u32::from(twins));
        let Some(slot)=(0..5u32).find(|&i|self.mem.u16(data+14+i*2)==65535) else{return false;};
        let shrine=self.sdf_find_filetype("ABYSSH0",SDF_FILE_IS_SRF);
        let throne=self.sdf_find_filetype("ABYSSF0",SDF_FILE_IS_SRF);
        if shrine==NULL || throne==NULL{return false;}
        let shrine=self.sdf_index_get_data(shrine);
        let throne=self.sdf_index_get_data(throne);
        let level=self.mem[data+12];
        let difficulty=self.mem[data+30];
        let area=self.mem[data+31];
        let origin=[(self.mem.u16(data+4) as f32-32768.0)*10.0,
            (self.mem.u16(data+6) as f32-32768.0)*10.0];
        let before=self.map.clone();
        let old=self.mem.slice(MAP_ROOM_DATA,u32::from(first)*40).to_vec();
        // Portal entrances may be virtual, but place both minimap rooms in
        // free map space, as close as feasible, and orient physical doors.
        for radius in [170.0f32,240.0,330.0,440.0,600.0,850.0,1200.0] {
            for step in 0..16 {
                let angle=step as f32*std::f32::consts::TAU/16.0;
                let x=origin[X]+radius*angle.cos();
                let y=origin[Y]+radius*angle.sin();
                if self.map_add_room(shrine,x,y,0,0,0,level,MAP_ROOM_FLAG_TOWN,difficulty,area,65535,0)
                    && self.map_add_room(throne,x,y+100.0,0,0,0,level,MAP_ROOM_FLAG_BOSS,difficulty,area,65535,0) {
                    let a=map_room(u32::from(first));
                    let b=map_room(u32::from(first+1));
                    self.mem.set_u16(data+14+slot*2,first);
                    self.mem[data+24+slot]=255; // virtual portal: no false wall door
                    self.mem.set_u16(a+14,twins);
                    self.mem[a+24]=255;
                    self.mem.set_u16(a+16,first+1);
                    self.mem[a+25]=7;
                    self.mem.set_u16(b+14,first);
                    self.mem[b+24]=1;
                    self.mem[data+13]|=1;
                    self.mem[data+39]&=63; // no inherited absence masquerading as death
                    if let Some(devourer)=self.devourer_ready_file(){self.model_slot_set_ptr(data,devourer);}
                    return true;
                }
                self.map=before.clone();
                self.mem.slice_mut(MAP_ROOM_DATA,u32::from(first)*40).copy_from_slice(&old);
            }
        }
        false
    }

    const ABYSS_CHESTS:[u8;8]=[3,4,5,6,9,10,11,12];

    fn abyss_record_native_object(&mut self,ch:Character){
        let room=self.map.map_current_room;
        let Some(mask)=self.abyss_twin_mask(room) else{return;};
        let id=self.mem[ch.room_object()];
        let name=self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME+u32::from(ch.number())*8,8);
        let data=map_room(u32::from(room));
        let valid_boss=if self.abyss_is_devourer(){matches!(self.devourer_phase(ch),Some(1|2))}
            else {matches!(id,7|8)&&name==b"CDRAGON\0"};
        if valid_boss && self.mem[ch.hits()]==0 && self.mem[ch.team()]==TEAM_MONSTER {
            self.mem[data+39]|=1<<(id-7+6);
            self.mem[data+32+u32::from(id>>3)]|=1<<(id&7);
        } else if mask==3 && Self::ABYSS_CHESTS.contains(&id) && name==b"CCHEST\0\0" {
            // CCHEST calls MapObjectDefeated exactly at claim/break, before
            // its native room-object ID becomes 255.
            self.mem[data+32+u32::from(id>>3)]|=1<<(id&7);
        }
    }

    pub(super) fn abyss_gate_spawn(&self,object:u8,normal:u8)->u8 {
        match self.abyss_twin_mask(self.map.map_current_room) {
            Some(mask) if Self::ABYSS_CHESTS.contains(&object) && mask!=3=>0,
            Some(0) if object==8 && self.abyss_is_devourer()=>0,
            Some(mask) if matches!(object,7|8)=>u8::from(mask&(1<<(object-7))==0),
            _=>normal,
        }
    }

    /// A split point must be supported by the actual arena terrain and
    /// cannot overlap an existing living actor. Reject the original lava pit.
    fn devourer_site(&self, parent:Character, point:[f32;2], radius:f32)->Option<[f32;3]> {
        let [x,y]=point;
        let floor=|x,y|self.room_heightmap_height(self.common.roombuffer,x,y);
        let z=floor(x,y);
        if !(-2.0..=2.0).contains(&z){return None;}
        for i in 0..16 {
            let (s,c)=(i as f32*std::f32::consts::TAU/16.0).sin_cos();
            if (floor(x+c*radius,y+s*radius)-z).abs()>0.65{return None;}
        }
        if (0..MAX_CHARACTER as u32).map(Character::nth).any(|c|{
            c!=parent && self.object.main_character_on[c.number() as usize]!=0
                && self.mem[c.hits()]>0 && {
                    let [cx,cy,_]=self.mem.get(c.position());
                    (cx-x).hypot(cy-y)<radius+self.mem.get(c.box_size())+0.6
                }
        }){return None;}
        Some([x,y,z])
    }

    /// Native phase transition: only the exact final arena actor at the
    /// authored split event. Never poof or kill the unified logical actor.
    pub(super) fn devourer_split_tick(&mut self,parent:Character) {
        if self.devourer_phase(parent)!=Some(0) || self.mem[parent.chosen()]!=1
            || self.mem[parent.ai_state()]!=2 || self.mem[parent.hits()]==0
            || self.mem[parent.hits()]!=self.mem[parent.hits_max()].div_ceil(2) {return;}
        if (0..MAX_CHARACTER as u32).map(Character::nth).any(|c|{
            (self.object.main_character_on[c.number() as usize]!=0 || self.object.main_character_reserve_on[c.number() as usize]!=0)
                && self.devourer_phase(c)==Some(2)
        }){return;}
        if self.object.main_unused_character_count==0{return;}
        let [x,y,_]=self.mem.get(parent.position());
        let spin=f32::from(self.mem.get(parent.spin()))*std::f32::consts::TAU/65536.0;
        let (s,c)=spin.sin_cos();
        let local=|side:f32,forward:f32|[x-s*side+c*forward,y+c*side+s*forward];
        let mut sites=vec![local(4.5,1.45),local(-4.5,-1.45)];
        for radius in [4.5f32,6.5,8.5] {
            for i in 0..16 {
                let (s,c)=(i as f32*std::f32::consts::TAU/16.0).sin_cos();
                sites.push([x+c*radius,y+s*radius]);
            }
        }
        // If the fight moved to a thin part of the bridge, search the actual
        // broad approved platform under the same native room rotation.
        let rotation=f32::from(self.mem.u16(map_room(u32::from(self.map.map_current_room))+8))*std::f32::consts::TAU/65536.0;
        let (s,c)=rotation.sin_cos();
        for a in [52.0,56.0,60.0,64.0] {
            for b in [-12.0,-8.0,-4.0,0.0,4.0,8.0,12.0] {
                sites.push([a*c-b*s,a*s+b*c]);
            }
        }
        let Some((red_site,violet_site))=sites.iter().filter_map(|&p|self.devourer_site(parent,p,2.0)).find_map(|red|{
            sites.iter().filter_map(|&p|self.devourer_site(parent,p,1.5)).find(|violet|{
                (red[X]-violet[X]).hypot(red[Y]-violet[Y])>5.0
            }).map(|violet|(red,violet))
        }) else{return;};
        let file=self.sdf_find_filetype("CDEVOUR",SDF_FILE_IS_RUN);
        if file==NULL{return;}
        let script=self.sdf_index_get_data(file);
        let backup=(self.script.current_object_data,self.script.current_object_item,
            self.object.global_spawn_owner,self.object.global_spawn_target,self.object.global_spawn_team,
            self.object.global_spawn_subtype,self.object.global_spawn_class);
        self.object.global_spawn_owner=MAX_CHARACTER;
        self.object.global_spawn_target=MAX_CHARACTER;
        self.object.global_spawn_team=TEAM_MONSTER;
        self.object.global_spawn_subtype=128;
        let spawn=self.obj_spawn(CHARACTER,violet_site[X],violet_site[Y],violet_site[Z],script,65535);
        self.object.global_spawn_owner=backup.2;
        self.object.global_spawn_target=backup.3;
        self.object.global_spawn_team=backup.4;
        self.object.global_spawn_subtype=backup.5;
        self.object.global_spawn_class=backup.6;
        if let Some(violet)=Character::from_ptr(spawn) {
            // Only after successful native allocation commit the phase.
            let remaining=self.mem[parent.hits()];
            let red_hp=remaining.div_ceil(2);
            let violet_hp=remaining/2;
            self.mem[parent.equip_colors(0)]=(self.mem[parent.equip_colors(0)]&63)|64;
            self.mem[violet.room_object()]=8;
            for (child,position,hp) in [(parent,red_site,red_hp),(violet,violet_site,violet_hp)] {
                self.mem.set(child.position(),position);
                self.mem.set(child.goto(),[position[X],position[Y]]);
                self.mem.set(child.floor_z(),position[Z]);
                self.mem.set(child.velocity(),[0.0;3]);
                self.mem[child.hits_max()]=hp;
                self.mem[child.hits()]=hp;
                self.mem[child.hits_tapped()]=0;
                self.mem.set(child.experience_given(),117);
                self.mem[child.chosen()]=0;
                // Script-local event: bind transformed model/child arrival,
                // reset hull, movement and animation without any HP/XP event.
                self.mem[child.event()]=250;
                self.fast_run_script(script,FAST_FUNCTION_EVENT,child.ptr());
            }
            self.encounter_devourer_split(parent,violet);
        }
        self.script.current_object_data=backup.0;
        self.script.current_object_item=backup.1;
    }
    /// Deferred native spawning, outside damage/character script dispatch.
    /// Exact original record, original object ID and subtype, no synthesized
    /// treasure roll. Pending failures can retry but claimed rewards cannot.
    pub(super) fn abyss_spawn_rewards(&mut self) {
        let room=self.map.map_current_room;
        if self.abyss_twin_mask(room)!=Some(3){return;}
        let data=map_room(u32::from(room));
        let file=self.model_slot_get_ptr(data);
        let group=file+self.sdf_read_unsigned_int(file+SRF_OBJECT_GROUP_OFFSET);
        if self.sdf_read_unsigned_short(group)!=1 || self.sdf_read_unsigned_short(group+2)!=16{return;}
        let index=self.sdf_find_filetype("CCHEST",SDF_FILE_IS_RUN);
        if index==NULL{return;}
        let script=self.sdf_index_get_data(index);
        let rotation=self.mem.u16(data+8);
        let angle=f32::from(rotation)*std::f32::consts::TAU/65536.0;
        let (sine,cosine)=angle.sin_cos();
        let backup=(self.random.next_random,self.script.current_object_item,self.script.current_object_data,
            self.object.global_spawn_owner,self.object.global_spawn_target,self.object.global_spawn_team,
            self.object.global_spawn_subtype,self.object.global_spawn_class);
        for id in Self::ABYSS_CHESTS {
            if self.mem[data+32+u32::from(id>>3)]&(1<<(id&7))!=0 {continue;}
            if (0..MAX_CHARACTER as u32).map(Character::nth).any(|ch|{
                let n=ch.number() as usize;
                (self.object.main_character_on[n]!=0||self.object.main_character_reserve_on[n]!=0)
                    && self.mem[ch.room_object()]==id
            }){continue;}
            let rec=group+4+u32::from(id)*22;
            if self.mem.slice(rec,11)!=b"CCHEST.RUN\0" || self.mem[rec+13]>>4!=15 {continue;}
            let subtype=match self.mem[rec+13]&15 {4=>0,7=>192,_=>continue};
            let [x,y,z]=self.srf_xyz(rec+16);
            self.random.next_random=u16::from(self.mem[data+10])+u16::from(id);
            let _=self.random_number(); // original native guaranteed chance draw
            self.object.global_spawn_team=self.mem[rec+14];
            self.object.global_spawn_subtype=subtype;
            self.object.global_spawn_owner=MAX_CHARACTER;
            self.object.global_spawn_target=MAX_CHARACTER;
            let spawn=self.obj_spawn(CHARACTER,cosine*x-sine*y,sine*x+cosine*y,z,script,65535);
            if let Some(ch)=Character::from_ptr(spawn){
                let model=self.model_slot_get_ptr(ch.base_model().ptr());
                if model!=NULL {self.mem.set(ch.frame(),self.mem.u16(model+8));}
                self.mem.set(ch.ai_timer(),1);
                self.mem[ch.room_object()]=id;
                self.mem.set(ch.spin(),(u16::from(self.mem[rec+15])<<8).wrapping_add(rotation).wrapping_add(16384));
            }
        }
        self.random.next_random=backup.0;
        self.script.current_object_item=backup.1;
        self.script.current_object_data=backup.2;
        self.object.global_spawn_owner=backup.3;
        self.object.global_spawn_target=backup.4;
        self.object.global_spawn_team=backup.5;
        self.object.global_spawn_subtype=backup.6;
        self.object.global_spawn_class=backup.7;
    }

    /// Records which room objects have been poof'd
    pub fn map_record_objects(&mut self) {
        if self.map.map_current_room >= self.map.num_map_room {
            return;
        }
        // One bit for each object.  Whoever is still here wasn't...
        let defeated = map_room(self.map.map_current_room as u32) + 32;
        let twins=self.abyss_twin_mask(self.map.map_current_room);
        let previous:[u8;8]=std::array::from_fn(|i|self.mem[defeated+i as u32]);
        self.mem.fill(defeated, 255, 8);
        for ch in (0..MAX_CHARACTER as u32).map(Character::nth) {
            let object = self.mem[ch.room_object()];
            if self.object.main_character_on[ch.number() as usize] != 0 && object < 64 && !self.is_players_helper(ch) {
                self.mem[defeated + (object >> 3) as u32] &= !(1 << (object & 7));
                self.mem[ch.room_object()] = 255;
            }
        }
        if let Some(mask)=twins {
            self.mem[defeated+7]=(self.mem[defeated+7]&63)|(mask<<6);
            for id in Self::ABYSS_CHESTS.into_iter().chain([7,8]) {
                let bit=1<<(id&7);
                let at=defeated+u32::from(id>>3);
                let claimed=if matches!(id,7|8){mask&(1<<(id-7))!=0}
                    else {previous[usize::from(id>>3)]&bit!=0};
                self.mem[at]=(self.mem[at]&!bit)|if claimed{bit}else{0};
            }
        }
    }

    /// The shrine flag remembers that the shared oasis blessing was restored.
    pub fn desert_oasis_restored(&self) -> bool {
        let index = self.sdf_find_filetype("DESSHRN0", SDF_FILE_IS_SRF);
        if index == NULL {
            return false;
        }
        let shrine = self.sdf_index_get_data(index);
        (0..self.map.num_map_room).any(|room| {
            let data = map_room(room as u32);
            self.model_slot_get_ptr(data) == shrine && self.mem[data + 13] & MAP_ROOM_FLAG_DESERT_REWARD != 0
        })
    }

    /// A Desert reward is unlocked only by the corresponding boss's actual death.
    /// The ordinary defeated-object query also says "defeated" for an absent object,
    /// which is not enough when a boss is waiting for its encounter to start.
    pub fn map_record_desert_boss_defeat(&mut self, ch: Character) {
        self.abyss_record_native_object(ch);
        let room = self.map.map_current_room;
        if room >= self.map.num_map_room || self.mem[ch.hits()] != 0 || self.mem[ch.team()] != TEAM_MONSTER {
            return;
        }
        let name = self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + ch.number() as u32 * 8, 8);
        let arena = match name {
            b"CDWEAVE\0" => "DESBOSS0",
            b"CDTOMB\0\0" => "DESBOSS1",
            _ => return,
        };
        let data = map_room(room as u32);
        let index = self.sdf_find_filetype(arena, SDF_FILE_IS_SRF);
        if index != NULL && self.model_slot_get_ptr(data) == self.sdf_index_get_data(index) {
            self.mem[data + 13] |= MAP_ROOM_FLAG_DESERT_REWARD;
        }
    }

    /// Helpers go with their players, and don't belong to the room anymore.
    fn is_players_helper(&self, ch: Character) -> bool {
        let owner = self.mem.get(ch.owner());
        self.mem[ch.team()] == TEAM_GOOD
            && (0..MAX_LOCAL_PLAYER as u32).any(|i| self.mem.u16(LOCAL_PLAYER_CHARACTER + i * 2) == owner)
    }

    /// Whether one of the 64 objects of a room is gone.  The map only knows it after the players leave, so
    /// in the current room it's about who is there, or waits for a trap.
    fn map_object_is_defeated(&self, room: u16, object: i32) -> bool {
        if matches!(object,7|8) {
            if let Some(mask)=self.abyss_twin_mask(room){return mask&(1<<(object-7))!=0;}
        }
        if !(0..64).contains(&object) {
            return false;
        }
        if room != self.map.map_current_room {
            return self.mem[map_room(room as u32) + 32 + (object >> 3) as u32] >> (object & 7) & 1 != 0;
        }
        !(0..MAX_CHARACTER as u32).map(Character::nth).any(|ch| {
            let number = ch.number() as usize;
            let is_there = self.object.main_character_on[number] != 0
                || self.object.main_character_reserve_on[number] == RESERVED_BY_TRAP;
            is_there && self.mem[ch.room_object()] as i32 == object && !self.is_players_helper(ch)
        })
    }

    /// Used to make the map remember that a door is open...
    pub fn map_open_door(&mut self, door: i32) {
        if self.map.map_current_room >= self.map.num_map_room || !(0..5).contains(&door) {
            return;
        }
        let data = map_room(self.map.map_current_room as u32);
        self.mem[data + 29] |= 1 << door;
        let next_room = self.mem.u16(data + 14 + door as u32 * 2);
        if next_room < self.map.num_map_room {
            // It's the same door on the other side...
            let data = map_room(next_room as u32);
            let other_side = (0..5).find(|i| self.mem.u16(data + 14 + i * 2) == self.map.map_current_room);
            if let Some(door) = other_side {
                self.mem[data + 29] |= 1 << door;
            }
        }
    }

    /// Used to find if a door is open in the current room...
    pub fn map_door_is_open(&self, door: i32) -> bool {
        self.map.map_current_room < self.map.num_map_room
            && (0..5).contains(&door)
            && self.mem[map_room(self.map.map_current_room as u32) + 29] >> door & 1 != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_automap_shrine_glyph_uses_actual_room_center_and_activation() {
        use crate::world::test_room::TestRoom;
        let mut room=TestRoom::new();
        room.call("MAPGEN.SETUP",&[]);
        for name in ["TOWNVR0","CAVESVR0","UPPERVR0","LOWERVR0","MINESVR0","JUNGSHRN","DESSHRN0"] {
            let file=room.file(name,SDF_FILE_IS_SRF) as i32;
            let n=(0..room.map.num_map_room).find(|&i|room.map_get(i as i32,MAP_ROOM_SRF)==Some(file)).unwrap();
            let data=map_room(u32::from(n));
            let quest=matches!(name,"JUNGSHRN"|"DESSHRN0");
            assert_ne!(room.mem[data+13]&MAP_ROOM_FLAG_VIRTUE,0);
            room.mem[data+13]&=!MAP_ROOM_FLAG_VISITED;
            room.mem[data+29]|=MAP_DOOR_WAYSTONE;
            let expected=if quest { ShrineMarker::QuestShrine } else { ShrineMarker::DormantWaystone };
            assert_eq!(room.shrine_marker_kind(n),expected,"{name}: awakening without visit is not active");
            room.mem[data+13]|=MAP_ROOM_FLAG_VISITED;
            room.mem[data+29]&=!MAP_DOOR_WAYSTONE;
            assert_eq!(room.shrine_marker_kind(n),expected,"{name}: visit alone");
            room.mem[data+29]|=MAP_DOOR_WAYSTONE;
            let active=if quest { ShrineMarker::QuestShrine } else { ShrineMarker::ActiveWaystone };
            assert_eq!(room.shrine_marker_kind(n),active);
            let colors:Vec<_>=shrine_marker_layers(active).map(|&(c,_)|c).collect();
            assert!(colors.contains(&SHRINE_GOLD));
            assert_eq!(colors.contains(&SHRINE_TEAL),!quest);
            assert_eq!(colors.contains(&SHRINE_AMBER),quest);
            let dormant:Vec<_>=shrine_marker_layers(expected).map(|&(c,_)|c).collect();
            assert!(!dormant.contains(&SHRINE_TEAL));
            assert_eq!(dormant.contains(&SHRINE_MUTED),!quest);
            // Both automap projections retain their established center and
            // rotation. Solid glyphs have no sampling, alpha or UV artifacts.
            for small in [false,true] {
                let center=room.automap_room_center(n,small);
                for side in [[1.0,0.0],[0.0,1.0],[-1.0,0.0],[0.70710677,0.70710677]] {
                    assert_eq!(shrine_marker_point(center,side,[0.0,0.0]),center);
                    for &(_,points) in shrine_marker_layers(active) {
                        for &p in points {
                            let xy=shrine_marker_point(center,side,p);
                            let radius=(xy[0]-center[0]).hypot(xy[1]-center[1]);
                            assert!((radius-p[0].hypot(p[1])).abs()<0.01);
                            assert!(radius<78.0);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_door_opens_on_both_sides() {
        let mut game = Box::<Game>::default();
        game.map.num_map_room = 2;
        for i in 0..5 {
            game.mem.set_u16(map_room(0) + 14 + i * 2, 65535);
            game.mem.set_u16(map_room(1) + 14 + i * 2, 65535);
        }
        // The third door of the first room is the second one of the other
        game.mem.set_u16(map_room(0) + 14 + 2 * 2, 1);
        game.mem.set_u16(map_room(1) + 14 + 2, 0);
        game.map_open_door(2);
        game.map_open_door(5);

        assert_eq!([0, 1, 2, 3, 4].map(|door| game.map_door_is_open(door)), [false, false, true, false, false]);
        game.map.map_current_room = 1;
        assert_eq!([0, 1, 2, 3, 4].map(|door| game.map_door_is_open(door)), [false, true, false, false, false]);
    }
}
