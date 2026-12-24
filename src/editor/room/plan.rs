// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What else is in a room's file: exterior walls, the minimap, waypoints, bridges and objects.

use crate::prelude::*;

pub const MAX_ROOM_WAYPOINT: u8 = 128;
pub const WAYPOINT_NOT_TRAVERSED: u8 = 0;
pub const WAYPOINT_BECOME_ACTIVE: u8 = 1;
pub const WAYPOINT_ACTIVE: u8 = 2;
pub const WAYPOINT_TRAVERSED: u8 = 3;

impl Game {
    /// This function returns the distance from one waypoint to another (straight line)...
    /// Waypoint_data is a pointer to the start of the COMPRESSED waypoint data...
    pub fn room_srf_waypoint_distance(&self, mut waypoint_data: Ptr, from_waypoint: u8, to_waypoint: u8) -> f32 {
        let num_waypoint = self.mem[waypoint_data];
        waypoint_data += 2;
        if from_waypoint < num_waypoint && to_waypoint < num_waypoint {
            let mut x =
                self.sdf_read_unsigned_short(waypoint_data + from_waypoint as u32 * 4) as i16 as f32 * ONE_OVER_256;
            let mut y =
                self.sdf_read_unsigned_short(waypoint_data + from_waypoint as u32 * 4 + 2) as i16 as f32 * ONE_OVER_256;
            x -= self.sdf_read_unsigned_short(waypoint_data + to_waypoint as u32 * 4) as i16 as f32 * ONE_OVER_256;
            y -= self.sdf_read_unsigned_short(waypoint_data + to_waypoint as u32 * 4 + 2) as i16 as f32 * ONE_OVER_256;
            return sqrt(x * x + y * y);
        }
        99999.0
    }

    /// This function builds a slice of the waypoint lookup table (number of entries filled is equal to
    /// number of waypoints).  The waypoint lookup table is located after the waypoint_data, but before
    /// the waypoint_line_data (this is all COMPRESSED waypoint data, by the way)...  Initial_waypoint is
    /// the waypoint we're going from, and for every waypoint in the room we find the waypoint which should
    /// be visited next...  If room has 9 waypoints, then our table should be 81 entries long...
    pub fn room_srf_find_goto_waypoint(&mut self, waypoint_data: Ptr, waypoint_line_data: Ptr, initial_waypoint: u8) {
        // How many waypoints and how many lines do we have?
        let num_waypoint = self.mem[waypoint_data];
        let num_waypoint_line = self.sdf_read_unsigned_short(waypoint_line_data);
        if num_waypoint > MAX_ROOM_WAYPOINT {
            // Shouldn't happen...
            log!("ERROR:  Waypoint table not built...  Too many waypoints...");
            return;
        }
        if initial_waypoint >= num_waypoint {
            // Shouldn't happen...
            log!("ERROR:  Invalid initial waypoint");
            return;
        }

        // Clear out our traversal array...  This function works sorta like a flood fill,
        // walking out from our initial waypoint until we've found all there is to find...
        for i in 0..num_waypoint {
            self.room.room_waypoint_traversed[i as usize] = WAYPOINT_NOT_TRAVERSED;
            self.room.room_waypoint_initial[i as usize] = initial_waypoint;
            self.room.room_waypoint_distance[i as usize] = 99999.0;
        }

        // Set our initial waypoint...
        self.room.room_waypoint_traversed[initial_waypoint as usize] = WAYPOINT_ACTIVE;
        self.room.room_waypoint_distance[initial_waypoint as usize] = 0.0;

        // Start traversing the waypoints...  Keep going until nothing changes...
        let mut number_of_changes: u16 = 1;
        while number_of_changes > 0 {
            number_of_changes = 0;

            // Handle each active waypoint...
            for i in 0..num_waypoint {
                if self.room.room_waypoint_traversed[i as usize] == WAYPOINT_ACTIVE {
                    // Search waypoint line listing for any neighbors to the active waypoint...
                    let mut read = waypoint_line_data + 2;
                    for _line in 0..num_waypoint_line {
                        // Is our active waypoint in this line?
                        if self.mem[read] == i || self.mem[read + 1] == i {
                            // Yup, but which one is the neighbor...
                            let j = if self.mem[read] == i { self.mem[read + 1] } else { self.mem[read] };

                            // Error check...
                            if j < num_waypoint {
                                // Now find the distance from our active waypoint to it's neighbor...
                                let mut distance = self.room_srf_waypoint_distance(waypoint_data, i, j);
                                distance += self.room.room_waypoint_distance[i as usize];

                                // Is our total distance better than the neighbor's total distance?
                                if distance < self.room.room_waypoint_distance[j as usize] {
                                    // Oooooh....  It is....  That means we should walk to our neighbor next...
                                    self.room.room_waypoint_traversed[j as usize] = WAYPOINT_BECOME_ACTIVE;
                                    self.room.room_waypoint_distance[j as usize] = distance;
                                    self.room.room_waypoint_initial[j as usize] = if i == initial_waypoint {
                                        j
                                    } else {
                                        self.room.room_waypoint_initial[i as usize]
                                    }; // Remember which chain we're on...
                                    number_of_changes += 1;
                                }
                            }
                        }
                        read += 2;
                    }

                    // Active waypoints become traversed (inactive) for next time...
                    self.room.room_waypoint_traversed[i as usize] = WAYPOINT_TRAVERSED;
                }
            }

            // Waypoints flagged to become active should now do so...
            for i in 0..num_waypoint {
                if self.room.room_waypoint_traversed[i as usize] == WAYPOINT_BECOME_ACTIVE {
                    self.room.room_waypoint_traversed[i as usize] = WAYPOINT_ACTIVE;
                }
            }
        }

        // Write our output data...
        let mut write = waypoint_data + 2 + (4 + initial_waypoint as u32) * num_waypoint as u32;
        for i in 0..num_waypoint {
            self.mem[write] = self.room.room_waypoint_initial[i as usize];
            write += 1;
        }
    }

    /// This function clears out the minimap...
    pub fn room_srf_minimap_clear(&mut self, data: Ptr) {
        let mut minimap_data = data + self.sdf_read_unsigned_int(data + SRF_MINIMAP_OFFSET);
        let num_minimap_triangle = self.sdf_read_unsigned_short(minimap_data);
        minimap_data += 2;
        if self.sdf_insert_data(minimap_data, NULL, -6 * num_minimap_triangle as i32) {
            // Deleted all minimap triangles...
            minimap_data -= 2;
            self.sdf_write_unsigned_short(minimap_data, 0);
        }
    }

    /// This function clears out the entire exterior wall list if vertex is present, or if
    /// force_clear is set...  If any vertex in the chain is > vertex, the chain's vertex numbers
    /// are decremented...
    pub fn room_srf_clear_exterior(&mut self, data: Ptr, vertex: u16, mut force_clear: bool) {
        // Check if the given vertex is in the exterior wall list...
        if force_clear {
        } else {
            let mut exterior_wall_data = data + self.sdf_read_unsigned_int(data + SRF_EXTERIOR_WALL_OFFSET);
            let num_exterior_wall = self.sdf_read_unsigned_short(exterior_wall_data);
            exterior_wall_data += 2;
            for _i in 0..num_exterior_wall {
                let mut chain_vertex = self.sdf_read_unsigned_short(exterior_wall_data);
                if chain_vertex == vertex {
                    // The vertex is present in the exterior wall chain...
                    force_clear = true;
                } else {
                    // Vertex is marked for deletion, so later references gotta get scooched back...
                    if chain_vertex > vertex {
                        chain_vertex -= 1;
                        self.sdf_write_unsigned_short(exterior_wall_data, chain_vertex);
                    }
                }
                exterior_wall_data += 3;
            }
        }

        // Clear out the exterior wall...
        if force_clear {
            // Clear the minimap too...
            self.room_srf_minimap_clear(data);

            let mut exterior_wall_data = data + self.sdf_read_unsigned_int(data + SRF_EXTERIOR_WALL_OFFSET);
            let num_exterior_wall = self.sdf_read_unsigned_short(exterior_wall_data);
            exterior_wall_data += 2;
            if self.sdf_insert_data(exterior_wall_data, NULL, -3 * num_exterior_wall as i32) {
                // Deleted all of the walls okay...
                exterior_wall_data -= 2;
                self.sdf_write_unsigned_short(exterior_wall_data, 0);
            }
        }
    }

    /// This function adds the next vertex in the exterior wall chain...  Returns TRUE if it worked...
    pub fn room_srf_add_next_exterior_wall(&mut self, data: Ptr, vertex: u16) -> bool {
        let mut exterior_wall_data = data + self.sdf_read_unsigned_int(data + SRF_EXTERIOR_WALL_OFFSET);
        let mut num_exterior_wall = self.sdf_read_unsigned_short(exterior_wall_data);
        exterior_wall_data += 2;

        exterior_wall_data += num_exterior_wall as u32 * 3;
        if self.sdf_insert_data(exterior_wall_data, NULL, 3) {
            // Add the next vertex, and flags for the next segment...
            self.sdf_write_unsigned_short(exterior_wall_data, vertex);
            self.mem[exterior_wall_data + 2] = 0;

            // Modify the number of vertices in the chain...
            exterior_wall_data = data + self.sdf_read_unsigned_int(data + SRF_EXTERIOR_WALL_OFFSET);
            num_exterior_wall += 1;
            self.sdf_write_unsigned_short(exterior_wall_data, num_exterior_wall);
            return true;
        }
        false
    }

    /// This function goes through all of the exterior walls in an SRF file, replacing any reference to the given vertex
    /// with another...
    pub fn room_srf_exterior_wall_vertex_replace(
        &mut self,
        data: Ptr,
        vertex_to_replace: u16,
        vertex_to_use_instead: u16,
    ) {
        // First check to see if both the vertex_to_replace and the vertex_to_use_instead are part of the
        // exterior wall chain...  If they are, we'd better just clear the chain (or it'll be complicated)
        // (and we don't want that)...
        let mut exterior_wall_data = data + self.sdf_read_unsigned_int(data + SRF_EXTERIOR_WALL_OFFSET);
        let mut num_exterior_wall = self.sdf_read_unsigned_short(exterior_wall_data);
        exterior_wall_data += 2;
        let mut found_to_replace = false;
        let mut found_to_use = false;
        for _i in 0..num_exterior_wall {
            let vertex = self.sdf_read_unsigned_short(exterior_wall_data);
            if vertex == vertex_to_replace {
                found_to_replace = true;
            }
            if vertex == vertex_to_use_instead {
                found_to_use = true;
            }
            exterior_wall_data += 3;
        }
        if found_to_use && found_to_replace {
            self.room_srf_clear_exterior(data, 0, true);
            return;
        }

        // Otherwise go through and do replacement...
        exterior_wall_data = data + self.sdf_read_unsigned_int(data + SRF_EXTERIOR_WALL_OFFSET);
        num_exterior_wall = self.sdf_read_unsigned_short(exterior_wall_data);
        exterior_wall_data += 2;
        for _i in 0..num_exterior_wall {
            let vertex = self.sdf_read_unsigned_short(exterior_wall_data);
            if vertex == vertex_to_replace {
                self.sdf_write_unsigned_short(exterior_wall_data, vertex_to_use_instead);
            }
            exterior_wall_data += 3;
        }
    }

    /// This function returns the exterior wall flags for a given segment of the exterior wall...
    /// Can also be used to overwrite the existing flags (if overwrite_flags is TRUE)...
    pub fn room_srf_exterior_wall_flags(
        &mut self,
        data: Ptr,
        vertex_a: u16,
        vertex_b: u16,
        overwrite_flags: bool,
        new_flags: u8,
    ) -> u8 {
        let mut exterior_wall_data = data + self.sdf_read_unsigned_int(data + SRF_EXTERIOR_WALL_OFFSET);
        let num_exterior_wall = self.sdf_read_unsigned_short(exterior_wall_data);
        exterior_wall_data += 2;

        let mut j: u16 = 0;
        for i in 0..num_exterior_wall + 1 {
            let k = j; // Last vertex
            j = self.sdf_read_unsigned_short(exterior_wall_data + 3 * (i % num_exterior_wall) as u32); // Current vertex
            let mut flags = self.mem[exterior_wall_data + 3 * (i % num_exterior_wall) as u32 + 2]; // Flags for current vertex

            if i > 0 && (j == vertex_a || j == vertex_b) && (k == vertex_a || k == vertex_b) {
                // We found our segment...
                if overwrite_flags {
                    self.mem[exterior_wall_data + 3 * (i % num_exterior_wall) as u32 + 2] = new_flags;
                    flags = new_flags;
                }
                return flags;
            }
        }
        255
    }

    /// This function adds a new waypoint to the srf file, returning TRUE if it worked...
    /// Also screws up the waypoint optimization table (to be rebuilt on save)...
    pub fn room_srf_add_waypoint(&mut self, data: Ptr, x: f32, y: f32) -> bool {
        let mut waypoint_data = data + self.sdf_read_unsigned_int(data + SRF_WAYPOINT_OFFSET);
        let mut num_waypoint = self.mem[waypoint_data];
        waypoint_data += 2;
        if num_waypoint < MAX_ROOM_WAYPOINT {
            waypoint_data += num_waypoint as u32 * 4;
            let table_entries_to_add =
                (num_waypoint as u16 + 1) * (num_waypoint as u16 + 1) - num_waypoint as u16 * num_waypoint as u16;
            if self.sdf_insert_data(waypoint_data, NULL, 4 + table_entries_to_add as i32) {
                // New waypoint added successfully...  Now set the positions...
                // Don't worry about the table data...
                let mut value = (x * 256.0) as i32 as i16;
                self.sdf_write_unsigned_short(waypoint_data, value as u16);
                value = (y * 256.0) as i32 as i16;
                self.sdf_write_unsigned_short(waypoint_data + 2, value as u16);
                num_waypoint += 1;
                waypoint_data = data + self.sdf_read_unsigned_int(data + SRF_WAYPOINT_OFFSET);
                self.mem[waypoint_data] = num_waypoint;
                return true;
            }
        }
        false
    }

    /// This function goes through all of the waypoint lines in an SRF file, scooching
    /// back all references after a given waypoint...
    pub fn room_srf_waypoint_replace(&mut self, data: Ptr, waypoint_to_replace: u8) {
        let mut waypoint_data = data + self.sdf_read_unsigned_int(data + SRF_WAYPOINT_OFFSET);
        let num_waypoint = self.mem[waypoint_data];
        waypoint_data += 2;
        waypoint_data += num_waypoint as u32 * 4 + num_waypoint as u32 * num_waypoint as u32;
        let mut num_waypoint_line = self.sdf_read_unsigned_short(waypoint_data);
        waypoint_data += 2;
        num_waypoint_line *= 2; // Two waypoints per line...
        for _i in 0..num_waypoint_line {
            let waypoint = self.mem[waypoint_data];
            if waypoint > waypoint_to_replace {
                self.mem[waypoint_data] = waypoint - 1;
            }
            waypoint_data += 1;
        }
    }

    /// This function links two waypoints in an SRF file, returning TRUE if it worked...
    pub fn room_srf_link_waypoint(&mut self, data: Ptr, first: u8, second: u8) -> bool {
        // Error check...
        if first == second {
            return false;
        }

        let mut waypoint_data = data + self.sdf_read_unsigned_int(data + SRF_WAYPOINT_OFFSET);
        let num_waypoint = self.mem[waypoint_data];
        waypoint_data += 2;
        waypoint_data += num_waypoint as u32 * 4 + num_waypoint as u32 * num_waypoint as u32;
        let mut num_waypoint_line = self.sdf_read_unsigned_short(waypoint_data);
        waypoint_data += 2;
        if num_waypoint_line < 65535 {
            // Check for existing link...
            for _i in 0..num_waypoint_line {
                let j = self.mem[waypoint_data];
                waypoint_data += 1;
                let k = self.mem[waypoint_data];
                waypoint_data += 1;
                if (j == first || j == second) && (k == first || k == second) {
                    // These two waypoints are already linked...
                    return false;
                }
            }

            // Should now be ready to add a new link...
            if self.sdf_insert_data(waypoint_data, NULL, 2) {
                num_waypoint_line += 1;
                self.mem[waypoint_data] = first;
                waypoint_data += 1;
                self.mem[waypoint_data] = second;
                waypoint_data += 1;
                waypoint_data -= num_waypoint_line as u32 * 2;
                waypoint_data -= 2;
                self.sdf_write_unsigned_short(waypoint_data, num_waypoint_line);
                return true;
            }
        }
        false
    }

    /// This function unlinks two waypoints in an SRF file, or unlinks all connected to a single waypoint
    /// (if first == second)...  Returns TRUE if any were unlinked...
    pub fn room_srf_unlink_waypoint(&mut self, data: Ptr, first: u8, second: u8) -> bool {
        let mut worked = false;
        let mut waypoint_data = data + self.sdf_read_unsigned_int(data + SRF_WAYPOINT_OFFSET);
        let num_waypoint = self.mem[waypoint_data];
        waypoint_data += 2;
        waypoint_data += num_waypoint as u32 * 4 + num_waypoint as u32 * num_waypoint as u32;
        let mut num_waypoint_line = self.sdf_read_unsigned_short(waypoint_data);
        waypoint_data += 2;

        // Check for existing link...
        let mut i: u16 = 0;
        while i < num_waypoint_line {
            let j = self.mem[waypoint_data];
            waypoint_data += 1;
            let k = self.mem[waypoint_data];
            waypoint_data += 1;
            if (j == first || k == first) && (j == second || k == second || first == second) {
                // Found a link...
                waypoint_data -= 2;
                if self.sdf_insert_data(waypoint_data, NULL, -2) {
                    num_waypoint_line -= 1;
                    waypoint_data -= i as u32 * 2;
                    waypoint_data -= 2;
                    self.sdf_write_unsigned_short(waypoint_data, num_waypoint_line);
                    worked = true;
                    waypoint_data += 2;
                    waypoint_data += i as u32 * 2;
                    i -= 1; // Undo next increment...
                } else {
                    // Couldn't delete for some reason...
                    waypoint_data += 2;
                }
            }
            i += 1;
        }
        worked
    }

    /// This function deletes a waypoint from an SRF file, and returns TRUE if it worked...
    pub fn room_srf_delete_waypoint(&mut self, data: Ptr, waypoint: u8) -> bool {
        // Delete any waypoint links...
        self.room_srf_unlink_waypoint(data, waypoint, waypoint);

        // Now try to delete the waypoint...
        let mut waypoint_data = data + self.sdf_read_unsigned_int(data + SRF_WAYPOINT_OFFSET);
        let mut num_waypoint = self.mem[waypoint_data];
        waypoint_data += 2;
        if waypoint < num_waypoint {
            // Delete table data first...
            let table_entries_to_delete =
                num_waypoint as u16 * num_waypoint as u16 - (num_waypoint as u16 - 1) * (num_waypoint as u16 - 1);
            if self.sdf_insert_data(waypoint_data + num_waypoint as u32 * 4, NULL, -(table_entries_to_delete as i32)) {
                waypoint_data += waypoint as u32 * 4;
                if self.sdf_insert_data(waypoint_data, NULL, -4) {
                    // Waypoint deleted successfully...
                    num_waypoint -= 1;
                    waypoint_data = data + self.sdf_read_unsigned_int(data + SRF_WAYPOINT_OFFSET);
                    self.mem[waypoint_data] = num_waypoint;

                    // Need to scooch back any waypoint link references...
                    self.room_srf_waypoint_replace(data, waypoint);
                    return true;
                } else {
                    // Uh, oh...  We deleted the waypoint's table data, but then had trouble with the waypoint itself...
                    // Our data is gonna be all messed up...  This shouldn't happen (hopefully)...
                    self.mem.set_str(DEBUG_STRING, "CRITICAL DELETE WAYPOINT ERROR");
                    log!("ERROR:  CRITICAL DELETE WAYPOINT ERROR");
                }
            }
        }
        false
    }

    /// This function builds the waypoint to waypoint lookup table for an SRF file (COMPRESSED...)
    pub fn room_srf_build_waypoint_table(&mut self, srf_file: Ptr) {
        // Decode waypoint information...
        let waypoint_data = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_WAYPOINT_OFFSET);
        let num_waypoint = self.mem[waypoint_data];
        let waypoint_line_data =
            waypoint_data + 2 + num_waypoint as u32 * 4 + num_waypoint as u32 * num_waypoint as u32;

        for i in 0..num_waypoint {
            self.room_srf_find_goto_waypoint(waypoint_data, waypoint_line_data, i);
        }
    }

    /// This function adds a new bridge to the srf file, returning TRUE if it worked...
    pub fn room_srf_add_bridge(&mut self, data: Ptr, ax: f32, ay: f32, bx: f32, by: f32) -> bool {
        let mut bridge_data = data + self.sdf_read_unsigned_int(data + SRF_BRIDGE_OFFSET);
        let mut num_bridge = self.mem[bridge_data];
        bridge_data += 2;

        if num_bridge < 255 {
            bridge_data += num_bridge as u32 * 8;
            if self.sdf_insert_data(bridge_data, NULL, 8) {
                // New bridge added successfully...  Now set the positions...
                let mut value = (ax * 256.0) as i32 as i16;
                self.sdf_write_unsigned_short(bridge_data, value as u16);
                value = (ay * 256.0) as i32 as i16;
                self.sdf_write_unsigned_short(bridge_data + 2, value as u16);
                value = (bx * 256.0) as i32 as i16;
                self.sdf_write_unsigned_short(bridge_data + 4, value as u16);
                value = (by * 256.0) as i32 as i16;
                self.sdf_write_unsigned_short(bridge_data + 6, value as u16);
                num_bridge += 1;
                bridge_data = data + self.sdf_read_unsigned_int(data + SRF_BRIDGE_OFFSET);
                self.mem[bridge_data] = num_bridge;
                return true;
            }
        }
        false
    }

    /// This function deletes a bridge from the srf file, returning TRUE if it worked...
    pub fn room_srf_delete_bridge(&mut self, data: Ptr, bridge_to_delete: u8) -> bool {
        let mut bridge_data = data + self.sdf_read_unsigned_int(data + SRF_BRIDGE_OFFSET);
        let mut num_bridge = self.mem[bridge_data];
        bridge_data += 2;
        if bridge_to_delete < num_bridge {
            bridge_data += bridge_to_delete as u32 * 8;
            if self.sdf_insert_data(bridge_data, NULL, -8) {
                // Bridge deleted successfully...
                num_bridge -= 1;
                bridge_data = data + self.sdf_read_unsigned_int(data + SRF_BRIDGE_OFFSET);
                self.mem[bridge_data] = num_bridge;
                return true;
            }
        }
        false
    }

    /// This function does a 2D line-line intersection test...  Line from a to b, line from c to d...
    /// Returns TRUE if there's a collision...
    pub fn room_srf_intersection_helper(&self, a_xy: Ptr, b_xy: Ptr, c_xy: Ptr, d_xy: Ptr) -> bool {
        let mut normal_xy: [f32; 2] = [0.0; 2];

        // Check points a and b against line cd...
        normal_xy[X] = self.mem.f32(c_xy + 4) - self.mem.f32(d_xy + 4);
        normal_xy[Y] = self.mem.f32(d_xy) - self.mem.f32(c_xy);
        let mut temp_xy: [f32; 2] = [0.0; 2];
        temp_xy[X] = self.mem.f32(a_xy) - self.mem.f32(c_xy);
        temp_xy[Y] = self.mem.f32(a_xy + 4) - self.mem.f32(c_xy + 4);
        let dota = normal_xy[X] * temp_xy[X] + normal_xy[Y] * temp_xy[Y];
        temp_xy[X] = self.mem.f32(b_xy) - self.mem.f32(c_xy);
        temp_xy[Y] = self.mem.f32(b_xy + 4) - self.mem.f32(c_xy + 4);
        let dotb = normal_xy[X] * temp_xy[X] + normal_xy[Y] * temp_xy[Y];
        if (dota >= 0.0 && dotb >= 0.0) || (dota <= 0.0 && dotb <= 0.0) {
            // Both points (a & b) are on the same side of line cd...
            return false;
        }

        // Check points c and d against line ab...
        normal_xy[X] = self.mem.f32(a_xy + 4) - self.mem.f32(b_xy + 4);
        normal_xy[Y] = self.mem.f32(b_xy) - self.mem.f32(a_xy);
        temp_xy[X] = self.mem.f32(c_xy) - self.mem.f32(a_xy);
        temp_xy[Y] = self.mem.f32(c_xy + 4) - self.mem.f32(a_xy + 4);
        let dotc = normal_xy[X] * temp_xy[X] + normal_xy[Y] * temp_xy[Y];
        temp_xy[X] = self.mem.f32(d_xy) - self.mem.f32(a_xy);
        temp_xy[Y] = self.mem.f32(d_xy + 4) - self.mem.f32(a_xy + 4);
        let dotd = normal_xy[X] * temp_xy[X] + normal_xy[Y] * temp_xy[Y];
        if (dotc >= 0.0 && dotd >= 0.0) || (dotc <= 0.0 && dotd <= 0.0) {
            // Both points (c & d) are on the same side of line ab...
            return false;
        }
        true
    }

    /// This function attempts to add a triangle to the minimap...  It fails if it intersects
    /// with any existing triangle, or if it's backwards...  returns TRUE if it worked...
    pub fn room_srf_minimap_add_triangle(&mut self, data: Ptr, va: u16, vb: u16, vc: u16) -> bool {
        let stack = self.mem.enter();
        let vc_xyz = self.mem.alloca(12); // [f32; 3]
        let bc_xyz = self.mem.alloca(12); // [f32; 3]
        let normal_xyz = self.mem.alloca(12); // [f32; 3]
        let ab_xyz = self.mem.alloca(12); // [f32; 3]
        let va_xyz = self.mem.alloca(12); // [f32; 3]
        let ra_xyz = self.mem.alloca(12); // [f32; 3]
        let rb_xyz = self.mem.alloca(12); // [f32; 3]

        let mut vertex_data = data + self.sdf_read_unsigned_int(data + SRF_VERTEX_OFFSET);
        vertex_data += 2;
        let mut exterior_wall_data = data + self.sdf_read_unsigned_int(data + SRF_EXTERIOR_WALL_OFFSET);
        let num_exterior_wall = self.sdf_read_unsigned_short(exterior_wall_data);
        exterior_wall_data += 2;
        let mut minimap_data = data + self.sdf_read_unsigned_int(data + SRF_MINIMAP_OFFSET);
        let mut num_minimap_triangle = self.sdf_read_unsigned_short(minimap_data);
        minimap_data += 2;
        let mut vb_xyz: [f32; 3] = [0.0; 3];

        // Error check...
        if num_minimap_triangle < 65535 {
            // Check for inversion...  Vertices must be clockwise to add...
            {
                self.mem.set_f32(
                    va_xyz,
                    self.sdf_read_unsigned_short(vertex_data + va as u32 * 6) as i16 as f32 * ONE_OVER_256,
                );
                self.mem.set_f32(
                    va_xyz + 4,
                    self.sdf_read_unsigned_short(vertex_data + va as u32 * 6 + 2) as i16 as f32 * ONE_OVER_256,
                );
                self.mem.set_f32(va_xyz + 8, 0.0);
            }
            {
                vb_xyz[X] = self.sdf_read_unsigned_short(vertex_data + vb as u32 * 6) as i16 as f32 * ONE_OVER_256;
                vb_xyz[Y] = self.sdf_read_unsigned_short(vertex_data + vb as u32 * 6 + 2) as i16 as f32 * ONE_OVER_256;
                vb_xyz[Z] = 0.0;
            }
            {
                self.mem.set_f32(
                    vc_xyz,
                    self.sdf_read_unsigned_short(vertex_data + vc as u32 * 6) as i16 as f32 * ONE_OVER_256,
                );
                self.mem.set_f32(
                    vc_xyz + 4,
                    self.sdf_read_unsigned_short(vertex_data + vc as u32 * 6 + 2) as i16 as f32 * ONE_OVER_256,
                );
                self.mem.set_f32(vc_xyz + 8, 0.0);
            }
            self.mem.set_f32(ab_xyz, vb_xyz[X] - self.mem.f32(va_xyz));
            self.mem.set_f32(ab_xyz + 4, vb_xyz[Y] - self.mem.f32(va_xyz + 4));
            self.mem.set_f32(ab_xyz + 8, vb_xyz[Z] - self.mem.f32(va_xyz + 8));
            self.mem.set_f32(bc_xyz, self.mem.f32(vc_xyz) - vb_xyz[X]);
            self.mem.set_f32(bc_xyz + 4, self.mem.f32(vc_xyz + 4) - vb_xyz[Y]);
            self.mem.set_f32(bc_xyz + 8, self.mem.f32(vc_xyz + 8) - vb_xyz[Z]);
            self.cross_product(ab_xyz, bc_xyz, normal_xyz);
            if self.mem.f32(normal_xyz + 8) < 0.0 {
                // Inverted...
                self.mem.leave(stack);
                return false;
            }

            // Check for intersections with exterior wall list...
            let read = exterior_wall_data;
            for i in 0..num_exterior_wall {
                let ra = self.sdf_read_unsigned_short(read + i as u32 * 3);
                let rb = self.sdf_read_unsigned_short(read + ((i as i32 + 1) % num_exterior_wall as i32) as u32 * 3);
                {
                    self.mem.set_f32(
                        ra_xyz,
                        self.sdf_read_unsigned_short(vertex_data + ra as u32 * 6) as i16 as f32 * ONE_OVER_256,
                    );
                    self.mem.set_f32(
                        ra_xyz + 4,
                        self.sdf_read_unsigned_short(vertex_data + ra as u32 * 6 + 2) as i16 as f32 * ONE_OVER_256,
                    );
                    self.mem.set_f32(ra_xyz + 8, 0.0);
                }
                {
                    self.mem.set_f32(
                        rb_xyz,
                        self.sdf_read_unsigned_short(vertex_data + rb as u32 * 6) as i16 as f32 * ONE_OVER_256,
                    );
                    self.mem.set_f32(
                        rb_xyz + 4,
                        self.sdf_read_unsigned_short(vertex_data + rb as u32 * 6 + 2) as i16 as f32 * ONE_OVER_256,
                    );
                    self.mem.set_f32(rb_xyz + 8, 0.0);
                }
                if self.room_srf_intersection_helper(vc_xyz, va_xyz, ra_xyz, rb_xyz) {
                    // Have an intersection...
                    self.mem.leave(stack);
                    return false;
                }
            }

            // Safe to add a new triangle...
            if self.sdf_insert_data(minimap_data, NULL, 6) {
                num_minimap_triangle += 1;
                self.sdf_write_unsigned_short(minimap_data, va);
                self.sdf_write_unsigned_short(minimap_data + 2, vb);
                self.sdf_write_unsigned_short(minimap_data + 4, vc);
                minimap_data -= 2;
                self.sdf_write_unsigned_short(minimap_data, num_minimap_triangle);
                self.mem.leave(stack);
                return true;
            }
        }
        self.mem.leave(stack);
        false
    }

    /// This function builds the minimap from the exterior wall list...
    pub fn room_srf_minimap_build(&mut self, data: Ptr) {
        // Clear out the minimap...
        self.room_srf_minimap_clear(data);

        // Read some info...
        let mut exterior_wall_data = data + self.sdf_read_unsigned_int(data + SRF_EXTERIOR_WALL_OFFSET);
        let num_exterior_wall = self.sdf_read_unsigned_short(exterior_wall_data);
        exterior_wall_data += 2;
        if num_exterior_wall >= 5000 {
            // Error check...
            return;
        }
        let mut build_list: [u16; 5000] = [0; 5000];

        // Fill in the build list with all the vertices of the exterior wall chain...
        for i in 0..num_exterior_wall {
            build_list[i as usize] = self.sdf_read_unsigned_short(exterior_wall_data);
            exterior_wall_data += 3;
        }
        let mut build_list_size = num_exterior_wall;

        // Walk through the build list adding triangles...
        let mut i: u16 = 0;
        let mut trial_count: u16 = 0;
        while build_list_size > 2 && trial_count < 100 {
            // Try to add a new triangle...
            let mut j = ((i as i32 + 1) % build_list_size as i32) as u16;
            let k = ((i as i32 + 2) % build_list_size as i32) as u16;
            let va = build_list[i as usize];
            let vb = build_list[j as usize];
            let vc = build_list[k as usize];
            if self.room_srf_minimap_add_triangle(data, va, vb, vc) {
                // We added the triangle, so remove the second vertex...
                if i > j {
                    // Need to change i if second vertex was lesser...  Wrapped around build list...
                    i -= 1;
                }
                // Now remove j from the build list..
                build_list_size -= 1;
                while j < build_list_size {
                    build_list[j as usize] = build_list[j as usize + 1];
                    j += 1;
                }
                trial_count = 0;
            } else {
                // We were unable to add the triangle, so proceed to the next...
                i = ((i as i32 + 1) % build_list_size as i32) as u16;
            }
            trial_count += 1;
        }
    }

    /// This function tries to set the global group number (for editing object-groups)
    pub fn room_group_set(&mut self, srf_file: Ptr, new_group_number: u16) {
        let object_group_data = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_OBJECT_GROUP_OFFSET);
        let num_group = self.sdf_read_unsigned_short(object_group_data);
        if new_group_number < num_group {
            self.room.global_room_active_group = new_group_number;
            self.room.global_room_active_object = 0;
            self.room.global_room_active_object_data = NULL;
        }
    }

    /// This function adds a new object group at the current active group...
    pub fn room_group_add(&mut self, srf_file: Ptr, delete_instead: bool) {
        let mut object_group_data = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_OBJECT_GROUP_OFFSET);
        let mut num_write = object_group_data;
        let mut num_group = self.sdf_read_unsigned_short(object_group_data);
        object_group_data += 2;
        if self.room.global_room_active_group <= num_group {
            // Skip through data to get to the current group...
            for _i in 0..self.room.global_room_active_group {
                let num_object = self.sdf_read_unsigned_short(object_group_data);
                object_group_data += 2;
                object_group_data += 22 * num_object as u32;
            }

            // Add the new group...
            if delete_instead {
                // Err...  I mean delete the current group...
                if num_group > 1 {
                    let num_object = self.sdf_read_unsigned_short(object_group_data);
                    if self.sdf_insert_data(object_group_data, NULL, -(2 + num_object as i32 * 22)) {
                        num_group -= 1;
                        self.sdf_write_unsigned_short(num_write, num_group);
                        if self.room.global_room_active_group > 0 {
                            self.room.global_room_active_group -= 1;
                        }
                        self.room.global_room_active_object = 0;
                        self.room.global_room_active_object_data = NULL;
                    }
                } else if num_group == 1 {
                    // We only have this one group left...  Delete all objects, but not group itself...
                    num_write = object_group_data;
                    let num_object = self.sdf_read_unsigned_short(object_group_data);
                    object_group_data += 2;
                    if self.sdf_insert_data(object_group_data, NULL, -(num_object as i32 * 22)) {
                        self.sdf_write_unsigned_short(num_write, 0);
                        self.room.global_room_active_group = 0;
                        self.room.global_room_active_object = 0;
                        self.room.global_room_active_object_data = NULL;
                    }
                }
            } else {
                if num_group < 65535 && self.sdf_insert_data(object_group_data, NULL, 2) {
                    num_group += 1;
                    self.sdf_write_unsigned_short(num_write, num_group);
                    self.room.global_room_active_object = 0;
                    self.room.global_room_active_object_data = NULL;
                }
            }
        }
    }

    /// This function tries to set the global object number (for editing object-groups)...
    pub fn room_object_set(&mut self, srf_file: Ptr, new_object_number: u16) {
        let mut object_group_data = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_OBJECT_GROUP_OFFSET);
        let num_group = self.sdf_read_unsigned_short(object_group_data);
        object_group_data += 2;
        let mut num_object: u16;

        // Is our current group valid?
        if self.room.global_room_active_group < num_group {
            // Skip through data to get to the current group...
            for _i in 0..self.room.global_room_active_group {
                num_object = self.sdf_read_unsigned_short(object_group_data);
                object_group_data += 2;
                object_group_data += 22 * num_object as u32;
            }

            // Now find the selected object...
            num_object = self.sdf_read_unsigned_short(object_group_data);
            object_group_data += 2;
            if new_object_number < num_object {
                self.room.global_room_active_object = new_object_number;
                self.room.global_room_active_object_data = object_group_data + 22 * new_object_number as u32;
            }
        } else {
            // Reset everything...
            self.room.global_room_active_group = 0;
            self.room.global_room_active_object = 0;
            self.room.global_room_active_object_data = NULL;
        }
    }

    /// This function adds a new object at the current active group-object...
    pub fn room_object_add(&mut self, srf_file: Ptr, delete_instead: bool) {
        let mut object_group_data = srf_file + self.sdf_read_unsigned_int(srf_file + SRF_OBJECT_GROUP_OFFSET);
        let num_group = self.sdf_read_unsigned_short(object_group_data);
        object_group_data += 2;
        let mut num_object: u16;
        if self.room.global_room_active_group < num_group {
            // Skip through data to get to the current group...
            for _i in 0..self.room.global_room_active_group {
                num_object = self.sdf_read_unsigned_short(object_group_data);
                object_group_data += 2;
                object_group_data += 22 * num_object as u32;
            }

            // Skip to the current object...
            let num_write = object_group_data;
            num_object = self.sdf_read_unsigned_short(object_group_data);
            object_group_data += 2;
            if self.room.global_room_active_object <= num_object {
                object_group_data += 22 * self.room.global_room_active_object as u32;

                // Add the new object...
                if delete_instead {
                    // Err...  I mean delete the current object...
                    if num_object > 0 && self.sdf_insert_data(object_group_data, NULL, -22) {
                        num_object -= 1;
                        self.sdf_write_unsigned_short(num_write, num_object);
                        if self.room.global_room_active_object > 0 {
                            self.room.global_room_active_object -= 1;
                            self.room.global_room_active_object_data -= 22;
                        } else {
                            self.room.global_room_active_object_data = NULL;
                        }
                    }
                } else {
                    if num_object < 65535 && self.sdf_insert_data(object_group_data, NULL, 22) {
                        num_object += 1;
                        self.sdf_write_unsigned_short(num_write, num_object);
                        self.mem[object_group_data] = b'C';
                        self.mem[object_group_data + 1] = b'R';
                        self.mem[object_group_data + 2] = b'A';
                        self.mem[object_group_data + 3] = b'N';
                        self.mem[object_group_data + 4] = b'D';
                        self.mem[object_group_data + 5] = b'O';
                        self.mem[object_group_data + 6] = b'M';
                        self.mem[object_group_data + 7] = b'.';
                        self.mem[object_group_data + 8] = b'R';
                        self.mem[object_group_data + 9] = b'U';
                        self.mem[object_group_data + 10] = b'N';
                        self.mem[object_group_data + 11] = 0;
                        self.mem[object_group_data + 13] = 240;
                        self.mem[object_group_data + 14] = TEAM_MONSTER;
                        self.mem[object_group_data + 15] = self.random_number();
                    }
                }
            }
        }
    }
}
