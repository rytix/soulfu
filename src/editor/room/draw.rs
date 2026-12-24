// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What the room editor draws of a room, and what the mouse does there.

use crate::prelude::*;

/// Things of the room that can be selected: where the first one is, the size of each, how many, and if they have
/// a height (3 axes) or not (2).
struct Items {
    data: Ptr,
    size: u32,
    num: u16,
    axes: u8,
}

impl Game {
    /// Draws a part of a room for the editor, in one of the ROOM_MODE_ modes.  The low part of the mode is what's
    /// being edited, for the grid and the objects, or how many crosshairs there are.
    pub fn room_editor_draw(&mut self, srf_file: Ptr, place: RoomPlace, color: Ptr, mode: u8) {
        let low = mode & 15;
        match mode & 240 {
            ROOM_MODE_GRID => {
                self.room_draw_grid();
                self.room_use_mouse(srf_file, place, low);
                return;
            }
            ROOM_MODE_VERTEX => self.room_draw_vertices(srf_file, place, color),
            ROOM_MODE_TRIANGLE => self.room_draw_triangles(srf_file, place, color),
            ROOM_MODE_EXTERIOR_WALL => self.room_draw_exterior_wall(srf_file, place, color),
            ROOM_MODE_WAYPOINT => self.room_draw_waypoints(srf_file, place, color),
            ROOM_MODE_BRIDGE => self.room_draw_bridges(srf_file, place, color),
            ROOM_MODE_OBJECT_GROUP => {
                self.room_draw_objects(srf_file, place, low == ROOM_WORKMODE_OBJECT);
                return;
            }
            _ => {}
        }
        match low {
            1 => self.room_draw_crosshairs(false),
            2 => self.room_draw_crosshairs(true),
            _ => {}
        }
    }

    /// Where a part of the room is in its file.
    fn srf_part(&self, srf_file: Ptr, offset: u32) -> Ptr {
        srf_file + self.sdf_read_unsigned_int(srf_file + offset)
    }

    /// If this one is selected.  What's selected can also be another kind of thing with the same number.
    fn room_is_selected(&mut self, item: u16, data: Ptr) -> bool {
        self.room_select_inlist(item) && self.mem.u32(ROOM_SELECT_DATA + self.room.room_select_index as u32 * 4) == data
    }

    /// Draw the xy grid...
    fn room_draw_grid(&self) {
        display_texture_off();
        for at in (-10..=10).map(|n| n as f32 * 10.0) {
            display_start_line();
            display_vertex_xyz(-100.0, at, 0.0);
            display_vertex_xyz(100.0, at, 0.0);
            display_end();
        }
        for at in (-10..=10).map(|n| n as f32 * 10.0) {
            display_start_line();
            display_vertex_xyz(at, -100.0, 0.0);
            display_vertex_xyz(at, 100.0, 0.0);
            display_end();
        }
        display_texture_on();
    }

    /// Draw the room vertices...
    fn room_draw_vertices(&mut self, srf_file: Ptr, place: RoomPlace, color: Ptr) {
        let vertices = self.srf_part(srf_file, SRF_VERTEX_OFFSET);
        display_texture_off();
        for i in 0..self.sdf_read_unsigned_short(vertices) {
            let vertex = vertices + 2 + i as u32 * 6;
            let [x, y, z] = place.apply(self.srf_xyz(vertex));
            let color = if self.room_is_selected(i, vertex) { WHITE } else { color };
            self.display_riser_marker(color, x, y, z, 1.0);
        }
        display_texture_on();
    }

    /// Draw the room triangles...
    fn room_draw_triangles(&mut self, srf_file: Ptr, place: RoomPlace, color: Ptr) {
        let vertices = self.srf_part(srf_file, SRF_VERTEX_OFFSET) + 2;
        let tex_vertices = self.srf_part(srf_file, SRF_TEX_VERTEX_OFFSET) + 2;
        let mut data = self.srf_part(srf_file, SRF_TRIANGLE_OFFSET);
        display_texture_on();
        for i in 0..MAX_ROOM_TEXTURE {
            if i == 30 {
                // The last two are seen through, and they blink
                display_blend_trans();
                let alpha = 80.0 + sin((self.engine.main_video_frame & 63) as f32 * 0.0490859375) * 64.0;
                self.mem.slice_mut(COLOR_TEMP, 4).copy_from_slice(&[0, 0, 250, alpha as i32 as u8]);
                self.display_color_alpha(COLOR_TEMP);
                display_zbuffer_write_off();
            }
            display_pick_texture(self.room.room_editor_texture[i as usize]);
            let num_triangle = self.sdf_read_unsigned_short(data);
            data += 2;
            for _ in 0..num_triangle {
                display_start_fan();
                for _ in 0..3 {
                    let vertex = vertices + self.sdf_read_unsigned_short(data) as u32 * 6;
                    let tex_vertex = tex_vertices + self.sdf_read_unsigned_short(data + 2) as u32 * 4;
                    data += 4;
                    let [x, y] = self.srf_xy(tex_vertex);
                    display_texpos_xy(x, y);
                    let [x, y, z] = place.apply(self.srf_xyz(vertex));
                    display_vertex_xyz(x, y, z);
                }
                display_end();
            }
        }
        display_blend_off();
        self.display_color(color);
        display_zbuffer_write_on();
    }

    /// Draw the room exterior wall chain...
    fn room_draw_exterior_wall(&mut self, srf_file: Ptr, place: RoomPlace, color: Ptr) {
        let vertices = self.srf_part(srf_file, SRF_VERTEX_OFFSET) + 2;
        let walls = self.srf_part(srf_file, SRF_EXTERIOR_WALL_OFFSET);
        let num_wall = self.sdf_read_unsigned_short(walls);
        if num_wall == 0 {
            return;
        }
        display_zbuffer_off();
        display_texture_off();
        for i in 0..num_wall {
            // Each wall goes from the vertex before to its own, and the last one closes the chain
            let ends = [i, (i + 1) % num_wall].map(|n| walls + 2 + n as u32 * 3);
            let [a, b] =
                ends.map(|wall| place.apply(self.srf_xyz(vertices + self.sdf_read_unsigned_short(wall) as u32 * 6)));
            self.display_color(color);
            display_start_line();
            for [x, y, z] in [a, b] {
                display_vertex_xyz(x, y, z);
            }
            display_end();

            // Check the low 4 bits of flags for the door type...  A door (or a slanted wall) is a color'd line
            // perpendicular to wall line...
            match self.mem[ends[1] + 2] & 15 {
                ROOM_WALL_FLAG_LOW_NORMAL_WALL => continue,
                ROOM_WALL_FLAG_LOW_NO_TRIM_WALL => self.display_color(BRONZE),
                ROOM_WALL_FLAG_LOW_NO_WALL => self.display_color(BLACK),
                ROOM_WALL_FLAG_LOW_DOOR => self.display_color(WHITE),
                ROOM_WALL_FLAG_LOW_SHUTTER => self.display_color(GREEN),
                ROOM_WALL_FLAG_LOW_PASSAGE => self.display_color(MAGENTA),
                ROOM_WALL_FLAG_LOW_BOSS_DOOR => self.display_color(CYAN),
                ROOM_WALL_FLAG_LOW_CRACKED_DOOR => self.display_color(YELLOW),
                ROOM_WALL_FLAG_LOW_SECRET_DOOR => self.display_color(LIGHT_GREEN),
                _ => {}
            }
            let [x, y] = [-(b[Y] - a[Y]), b[X] - a[X]];
            let length = sqrt(x * x + y * y) + 0.0000001;
            let [x, y] = [x / length, y / length];
            let center = [X, Y, Z].map(|n| (a[n] + b[n]) * 0.5);
            display_start_line();
            display_vertex_xyz(center[X] - x, center[Y] - y, center[Z]);
            display_vertex_xyz(center[X] + x, center[Y] + y, center[Z]);
            display_end();
        }
        display_texture_on();
        display_zbuffer_on();
    }

    /// Draw the room waypoints...
    fn room_draw_waypoints(&mut self, srf_file: Ptr, place: RoomPlace, color: Ptr) {
        let waypoints = self.srf_part(srf_file, SRF_WAYPOINT_OFFSET);
        let num_waypoint = self.mem[waypoints] as u32;
        let waypoint = |i: u8| waypoints + 2 + i as u32 * 4;
        // After them there's the table that says which way to go
        let lines = waypoints + 2 + num_waypoint * 4 + num_waypoint * num_waypoint;
        display_zbuffer_off();
        display_texture_off();
        for i in 0..num_waypoint as u8 {
            self.room_draw_flat_marker(i as u16, waypoint(i), place, color);
        }
        self.display_color(color);
        for i in 0..self.sdf_read_unsigned_short(lines) as u32 {
            let line = lines + 2 + i * 2;
            self.room_draw_flat_line([self.mem[line], self.mem[line + 1]].map(waypoint), place);
        }
        display_texture_on();
        display_zbuffer_on();
    }

    /// Draw all of the room bridges...
    fn room_draw_bridges(&mut self, srf_file: Ptr, place: RoomPlace, color: Ptr) {
        let bridges = self.srf_part(srf_file, SRF_BRIDGE_OFFSET);
        display_zbuffer_off();
        display_texture_off();
        for i in 0..self.mem[bridges] as u16 {
            let ends = [i * 2, i * 2 + 1].map(|n| (n, bridges + 2 + n as u32 * 4));
            self.room_draw_flat_line(ends.map(|(_, end)| end), place);
            for (n, end) in ends {
                self.room_draw_flat_marker(n, end, place, color);
            }
        }
        display_texture_on();
        display_zbuffer_on();
    }

    /// Marks something that has no height.
    fn room_draw_flat_marker(&mut self, item: u16, data: Ptr, place: RoomPlace, color: Ptr) {
        let color = if self.room_is_selected(item, data) { WHITE } else { color };
        let [x, y] = place.apply_flat(self.srf_xy(data));
        self.display_solid_marker(color, x, y, 0.0, 1.0);
    }

    fn room_draw_flat_line(&self, ends: [Ptr; 2], place: RoomPlace) {
        display_start_line();
        for end in ends {
            let [x, y] = place.apply_flat(self.srf_xy(end));
            display_vertex_xyz(x, y, 0.0);
        }
        display_end();
    }

    /// The objects of the group that's being edited: where the first one is, and how many.
    fn room_active_group(&self, srf_file: Ptr) -> Option<(Ptr, u16)> {
        let mut data = self.srf_part(srf_file, SRF_OBJECT_GROUP_OFFSET);
        let num_group = self.sdf_read_unsigned_short(data);
        data += 2;
        if self.room.global_room_active_group >= num_group {
            return None;
        }
        // Skip through data to get to the current group...
        for _ in 0..self.room.global_room_active_group {
            data += 2 + 22 * self.sdf_read_unsigned_short(data) as u32;
        }
        Some((data + 2, self.sdf_read_unsigned_short(data)))
    }

    /// Draws all the objects in the current group...
    fn room_draw_objects(&mut self, srf_file: Ptr, place: RoomPlace, is_editing: bool) {
        // Clear out the mouse text...
        if is_editing {
            self.mem[MOUSE_TEXT] = 0;
        }
        let Some((objects, num_object)) = self.room_active_group(srf_file) else { return };

        display_zbuffer_off();
        display_texture_off();
        for i in 0..num_object {
            let object = objects + i as u32 * 22;
            let mut color = match self.mem[object + 14] {
                TEAM_NEUTRAL => Some([150, 150, 150]),
                TEAM_MONSTER => Some([255, 255, 0]),
                TEAM_GOOD => Some([0, 255, 0]),
                TEAM_EVIL => Some([255, 0, 0]),
                _ => None,
            };
            // Draw .DDD's as a different color...
            self.mem[object + 12] = 0;
            let name = self.mem.cstr(object);
            if name.len() > 4 && name.ends_with(b".DDD") {
                color = Some([255, 255, 255]);
            }

            let mut size: f32 = 1.0;
            if is_editing {
                if self.room_is_selected(i, object + 16) {
                    color = Some([255, 255, 255]);
                    self.mem.copy(MOUSE_TEXT, object, 13);
                    self.mem[MOUSE_TEXT + 12] = 0;
                    self.room.global_room_active_object = i;
                    self.room.global_room_active_object_data = object;
                }
                if i == self.room.global_room_active_object && object == self.room.global_room_active_object_data {
                    size = 2.0;
                }
            }
            if let Some(color) = color {
                self.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&color);
            }
            let [x, y, z] = place.apply(self.srf_xyz(object + 16));
            self.display_solid_marker(COLOR_TEMP, x, y, z, size);

            // Riser line
            display_start_line();
            display_vertex_xyz(x, y, z);
            display_vertex_xyz(x, y, 0.0);
            display_end();

            // Facing line
            let facing = place.rotation.wrapping_add((self.mem[object + 15] as u16) << 8);
            let angle = facing as f32 * (2.0 * PI / 65536.0);
            display_start_line();
            display_vertex_xyz(x, y, z);
            display_vertex_xyz(-(sin(angle) * 5.0) + x, cos(angle) * 5.0 + y, z);
            display_end();
        }
        display_texture_on();
        display_zbuffer_on();
    }

    /// Selection crosshairs...  With two of them, the second one is where it's being moved to.
    fn room_draw_crosshairs(&self, has_offset: bool) {
        display_zbuffer_off();
        display_texture_off();
        let draw = |color: Ptr, at: Ptr| {
            let [x, y, z] = self.mem.floats(at);
            self.display_crosshairs(color, x, y, 100.00);
            self.display_riser_marker(color, x, y, z, 2.0);
        };
        if has_offset {
            draw(RED, SELECT_CENTER_XYZ);
            draw(WHITE, SELECT_OFFSET_XYZ);
            display_start_line();
            self.display_vertex(SELECT_CENTER_XYZ);
            self.display_vertex(SELECT_OFFSET_XYZ);
            display_end();
        } else {
            draw(WHITE, SELECT_CENTER_XYZ);
        }
        display_texture_on();
        display_zbuffer_on();
    }

    /// Selects, moves and places things, when the window's border says that the mouse did something.
    fn room_use_mouse(&mut self, srf_file: Ptr, place: RoomPlace, workmode: u8) {
        if self.room.plopping_bridge && self.input.mouse_down[BUTTON0] == 0 {
            let [ax, ay] = self.mem.floats(SELECT_CENTER_XYZ);
            let [bx, by] = self.mem.floats(SELECT_OFFSET_XYZ);
            self.room_srf_add_bridge(srf_file, ax, ay, bx, by);
            self.room.plopping_bridge = false;
        }
        let is_for_vertices = workmode == ROOM_WORKMODE_VERTEX;
        match self.render.selection_close_type {
            BORDER_SELECT if is_for_vertices => self.room_select_in_box(srf_file, place),
            BORDER_CROSS_HAIRS => self.room_find_mouse(SELECT_CENTER_XYZ),
            BORDER_MOVE if self.render.select_move_on => {
                // Working on movement...  Center xyz should've been magically set by now...
                self.room_find_mouse(SELECT_OFFSET_XYZ);
                self.room_srf_move();
                if self.render.selection_move == MOVE_MODE_BRIDGE_PLOP {
                    self.room.plopping_bridge = true;
                }
            }
            BORDER_MOVE => {
                // Done with movement
                self.room_find_mouse(SELECT_CENTER_XYZ);
                self.mem.set_f32(SELECT_CENTER_XYZ + 8, 0.0);
                self.mem.copy(SELECT_OFFSET_XYZ, SELECT_CENTER_XYZ, 12);
                self.room_select_update_xyz();
            }
            BORDER_POINT_PICK => self.room_pick_nearest(srf_file, workmode),
            BORDER_SPECIAL_SELECT_ALL..=BORDER_SPECIAL_SELECT_CONNECTED => {
                if is_for_vertices {
                    self.room_select_special(srf_file);
                }
                self.render.selection_close_type = 0;
            }
            _ => {}
        }
    }

    /// Puts the place of the room that's under the mouse there.  Control changes its height, and shift snaps it.
    fn room_find_mouse(&mut self, xyz: Ptr) {
        self.room_get_point_xyz(
            (self.input.mouse_x - self.script.script_window_x) / self.render.script_window_w,
            (self.input.mouse_y - self.script.script_window_y) / self.render.script_window_h,
            xyz,
            xyz + 4,
            xyz + 8,
            100.0,
            self.input.key_down[SCANCODE_LCTRL] || self.input.key_down[SCANCODE_RCTRL],
            self.input.key_down[SCANCODE_LSHIFT] || self.input.key_down[SCANCODE_RSHIFT],
        );
    }

    /// Selects the vertices that are in the box.
    fn room_select_in_box(&mut self, srf_file: Ptr, place: RoomPlace) {
        let vertices = self.srf_part(srf_file, SRF_VERTEX_OFFSET);
        let [left, top] = self.render.selection_box_tl;
        let [right, bottom] = self.render.selection_box_br;
        for i in 0..self.sdf_read_unsigned_short(vertices) {
            if !self.room_select_inlist(i) {
                let vertex = vertices + 2 + i as u32 * 6;
                let [x, y, z] = place.apply(self.srf_xyz(vertex));
                let (x, y) = self.render_get_point_xy(x, y, z);
                if x > left && x < right && y > top && y < bottom {
                    self.room_select_add(i, vertex, 3);
                }
            }
        }
    }

    /// Selects what's nearest to the camera of what the mouse is over.
    fn room_pick_nearest(&mut self, srf_file: Ptr, workmode: u8) {
        let items = match workmode {
            ROOM_WORKMODE_VERTEX => {
                let data = self.srf_part(srf_file, SRF_VERTEX_OFFSET);
                Items { data: data + 2, size: 6, num: self.sdf_read_unsigned_short(data), axes: 3 }
            }
            ROOM_WORKMODE_WAYPOINT => {
                let data = self.srf_part(srf_file, SRF_WAYPOINT_OFFSET);
                Items { data: data + 2, size: 4, num: self.mem[data] as u16, axes: 2 }
            }
            ROOM_WORKMODE_BRIDGE => {
                let data = self.srf_part(srf_file, SRF_BRIDGE_OFFSET);
                Items { data: data + 2, size: 4, num: self.mem[data] as u16 * 2, axes: 2 }
            }
            ROOM_WORKMODE_OBJECT => {
                let Some((data, num)) = self.room_active_group(srf_file) else { return };
                Items { data: data + 16, size: 22, num, axes: 3 } // Skip name & other data...
            }
            _ => return,
        };

        let mut best = None;
        let mut best_depth: f32 = 99999.0;
        for i in 0..items.num {
            if !self.room_select_inlist(i) {
                let item = items.data + i as u32 * items.size;
                let [x, y] = self.srf_xy(item);
                let z = if items.axes == 3 { self.srf_xyz(item)[Z] } else { 0.0 };
                let (x, y, depth) = self.render_get_point_xyd(x, y, z);
                let [x, y] = [x - self.input.mouse_x, y - self.input.mouse_y];
                if sqrt(x * x + y * y) < 5.0 && depth < best_depth {
                    best_depth = depth;
                    best = Some((i, item));
                }
            }
        }
        if let Some((i, item)) = best {
            self.room_select_add(i, item, items.axes);
        }
    }

    /// Selects all of the vertices, the ones that aren't selected, or the ones that are connected to them.
    fn room_select_special(&mut self, srf_file: Ptr) {
        let vertices = self.srf_part(srf_file, SRF_VERTEX_OFFSET);
        let num_vertex = self.sdf_read_unsigned_short(vertices);
        let vertex_data = |i: u16| vertices + 2 + i as u32 * 6;
        match self.render.selection_close_type {
            BORDER_SPECIAL_SELECT_ALL => {
                for i in 0..num_vertex {
                    if !self.room_select_inlist(i) {
                        self.room_select_add(i, vertex_data(i), 3);
                    }
                }
            }
            BORDER_SPECIAL_SELECT_INVERT => {
                for i in 0..num_vertex {
                    if !self.room_select_inlist(i) {
                        self.room_select_add(i, vertex_data(i), 3);
                    } else {
                        // Items with a NULL data get removed later
                        self.mem.set_u32(ROOM_SELECT_DATA + self.room.room_select_index as u32 * 4, NULL);
                    }
                }
                let mut i = 0;
                while i < self.room.room_select_num {
                    if self.mem.u32(ROOM_SELECT_DATA + i as u32 * 4) == NULL {
                        self.room_select_remove(i);
                    } else {
                        i += 1;
                    }
                }
            }
            _ => {
                // Flag all of our original vertices
                let num_original = self.room.room_select_num as usize;
                self.room.room_select_flag[..num_original].fill(1);
                // Go through each triangle, looking for vertices that are selected...
                let mut data = self.srf_part(srf_file, SRF_TRIANGLE_OFFSET);
                for _ in 0..MAX_ROOM_TEXTURE {
                    let num_triangle = self.sdf_read_unsigned_short(data);
                    data += 2;
                    for _ in 0..num_triangle {
                        let triangle = [0, 4, 8].map(|at| self.sdf_read_unsigned_short(data + at));
                        data += 12;
                        let is_connected = triangle.iter().any(|vertex| {
                            self.room_select_inlist(*vertex)
                                && self.room.room_select_flag[self.room.room_select_index as usize] != 0
                        });
                        if is_connected {
                            for vertex in triangle {
                                if !self.room_select_inlist(vertex) {
                                    self.room_select_add(vertex, vertex_data(vertex), 3);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
