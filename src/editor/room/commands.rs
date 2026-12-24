// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What the room editor's script (`datadir/WROOMER.SRC`) asks for.

use crate::editor::room::plopper::HardPlopper;
use crate::prelude::*;
use crate::script::system::*;

impl Game {
    /// `SystemSet()` for the room editor.  Most of them have the room's file and a new value.
    pub fn room_editor_set(&mut self, kind: i32, number: i32, sub_number: i32, value: i32) {
        let file = number as u32;
        let selected = self.room.room_select_num;
        let [first, second, third, ..] = self.room.room_select_list;
        match kind {
            // Selection
            SYS_ROOMSELECT => match number {
                SELECT_CONNECTED => self.render.selection_close_type = BORDER_SPECIAL_SELECT_CONNECTED,
                SELECT_INVERT => self.render.selection_close_type = BORDER_SPECIAL_SELECT_INVERT,
                SELECT_ALL if value != 0 => self.render.selection_close_type = BORDER_SPECIAL_SELECT_ALL,
                SELECT_ALL => self.room.room_select_num = 0,
                _ => {}
            },
            SYS_ROOMPLOPATSTRING => {
                let [x, y, z] = self.room_plop_xyz();
                self.mem.set_str(NAME_STRING, &format!("{x:3.2}, {y:3.2}, {z:3.2}"));
            }
            SYS_ROOMCOPYPASTE => {
                if value != 0 {
                    self.room_srf_paste(file);
                } else {
                    self.room_srf_copy(file);
                }
            }

            // Vertices and triangles
            SYS_ROOMPLOPVERTEX => {
                // value is TRUE if you want the vertex to be selected after being plop'd...
                let [x, y, z] = self.room_plop_xyz();
                self.room_srf_add_vertex(file, x, y, z, value as u8);
            }
            SYS_ROOMDELETEVERTEX => {
                if selected > 0 {
                    for vertex in (0..50000).rev() {
                        if self.room_select_inlist(vertex) {
                            self.room_srf_delete_vertex(file, vertex);
                        }
                    }
                    self.room.room_select_num = 0;
                    self.room_srf_autotexture(file);
                }
            }
            SYS_ROOMWELDVERTICES => self.room_srf_weld_selected_vertices(file),
            SYS_ROOMPLOPTRIANGLE => {
                if selected > 2 {
                    self.room_srf_add_texture_triangle(file, sub_number as u8, [first, second, third], [[0.0; 2]; 3]);
                    self.room.room_select_num = 0;
                    self.room_srf_autotexture(file);
                }
            }
            SYS_ROOMPLOPFAN => {
                if selected > 2 {
                    self.room_srf_add_texture_triangle(file, sub_number as u8, [first, second, third], [[0.0; 2]; 3]);
                    // Keep the first and the last ones for the next triangle of the fan...
                    let first_xyz = self.mem.u32(ROOM_SELECT_DATA);
                    let third_xyz = self.mem.u32(ROOM_SELECT_DATA + 8);
                    self.room.room_select_num = 0;
                    self.room_srf_autotexture(file);
                    self.room_select_add(first, first_xyz, 3);
                    self.room_select_add(third, third_xyz, 3);
                }
            }
            SYS_ROOMDELETETRIANGLE => {
                if selected > 2 {
                    self.room_srf_delete_triangle(file, first, second, third);
                    self.room.room_select_num = 0;
                    self.room_srf_autotexture(file);
                }
            }
            SYS_ROOMHARDPLOPPER => {
                // sub_number is the width/normalization/other info (size in lower 8 bits) (normalization flag in
                // bit 8 (256)) (base vertex ledge flag in bit 9 (512)) (randomize ledge flag in bit 10 (1024))
                // (ledge height in bits 11,12,13,14,15), value is the hard plopper type (0==fence, 1==stairs)
                let what = HardPlopper {
                    kind: value as u8,
                    width: sub_number as u8,
                    normalize: sub_number >> 8 & 1 != 0,
                    has_ledge_base: sub_number >> 9 & 1 != 0,
                    is_ledge_random: sub_number >> 10 & 1 != 0,
                    ledge_height: ((sub_number >> 11) as u8 & 31) + 2,
                };
                self.room_srf_hardplopper(file, what);
            }

            // Textures
            SYS_ROOMAUTOTEXTURE => self.room_srf_autotexture(file),
            SYS_ROOMAUTOTRIM => match value {
                1 => self.room_autotrim_measure(),
                5 => self.room_srf_autotrim(file),
                // 2, 3 and 4 are used to set markers...
                2.. => self.room.room_autotrim_select_count[value as usize - 2] = selected,
                _ => {}
            },
            SYS_ROOMTEXTUREFLAGS => {
                // sub_number is the texture (0-31), value is the new value for the flags...
                self.room_srf_textureflags(file, sub_number as u8, true, value as u8);
            }

            // Exterior walls
            SYS_ROOMCLEAREXTERIORWALL => self.room_srf_clear_exterior(file, 0, true),
            SYS_ROOMPLOPEXTERIORWALL => {
                if selected > 0 {
                    let vertex = self.room.room_select_list[selected as usize - 1];
                    self.room_srf_add_next_exterior_wall(file, vertex);
                    self.room_srf_minimap_build(file);
                }
            }
            SYS_ROOMEXTERIORWALLFLAGS => {
                if let Some((from, to)) = self.room_selected_wall() {
                    self.room_srf_exterior_wall_flags(file, from, to, true, value as u8);
                }
            }

            // Waypoints and bridges
            SYS_ROOMPLOPWAYPOINT => {
                let [x, y, _] = self.room_plop_xyz();
                self.room_srf_add_waypoint(file, x, y);
            }
            SYS_ROOMDELETEWAYPOINT => {
                if selected > 0 {
                    for waypoint in (0..50000).rev() {
                        if self.room_select_inlist(waypoint) {
                            self.room_srf_delete_waypoint(file, waypoint as u8);
                        }
                    }
                    self.room.room_select_num = 0;
                }
            }
            SYS_ROOMLINKWAYPOINT => {
                if selected == 2 {
                    self.room_srf_link_waypoint(file, first as u8, second as u8);
                    self.room.room_select_num = 0;
                }
            }
            SYS_ROOMUNLINKWAYPOINT => {
                if selected == 2 {
                    self.room_srf_unlink_waypoint(file, first as u8, second as u8);
                    self.room.room_select_num = 0;
                }
            }
            SYS_ROOMDELETEBRIDGE => {
                if selected > 0 {
                    self.room_srf_delete_bridge(file, (first >> 1) as u8);
                    self.room.room_select_num = 0;
                }
            }

            // Groups and objects.  sub_number is what to do: 0==pick, 1==add, 2==delete
            SYS_ROOMGROUP => match sub_number {
                0 => self.room_group_set(file, value as u16),
                1 => self.room_group_add(file, false),
                2 => self.room_group_add(file, true),
                _ => {}
            },
            SYS_ROOMOBJECT => match sub_number {
                0 => self.room_object_set(file, value as u16),
                1 => self.room_object_add(file, false),
                2 => self.room_object_add(file, true),
                _ => {}
            },
            _ => {}
        }
    }

    /// `SystemGet()` for the room editor.
    pub fn room_editor_get(&mut self, kind: i32, number: i32, sub_number: i32) -> i32 {
        let file = number as u32;
        match kind {
            SYS_ROOMSELECT => self.room.room_select_num as i32,
            SYS_ROOMEXTERIORWALLFLAGS => {
                let Some((from, to)) = self.room_selected_wall() else { return 0 };
                self.room_srf_exterior_wall_flags(file, from, to, false, 0) as i32
            }
            SYS_ROOMGROUP => self.room.global_room_active_group as i32,
            SYS_ROOMOBJECT if sub_number == 0 => self.room.global_room_active_object as i32,
            SYS_ROOMOBJECT => self.room.global_room_active_object_data as i32,
            SYS_ROOMTEXTUREFLAGS => self.room_srf_textureflags(file, sub_number as u8, false, 0) as i32,
            _ => 1,
        }
    }

    /// Where a vertex or waypoint would be put.
    fn room_plop_xyz(&self) -> [f32; 3] {
        [0, 4, 8].map(|i| self.mem.f32(SELECT_CENTER_XYZ + i))
    }

    /// The vertices of an exterior wall, which are the last two that were selected.
    fn room_selected_wall(&self) -> Option<(u16, u16)> {
        match self.room.room_select_list[..self.room.room_select_num as usize] {
            [.., from, to] => Some((from, to)),
            _ => None,
        }
    }
}
