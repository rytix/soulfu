// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What's selected in the model and room editors, and picking it with the mouse.

use crate::prelude::*;

pub const MOVE_MODE_MOVE: u8 = 0;
pub const MOVE_MODE_SCALE: u8 = 1;
pub const MOVE_MODE_ROTATE: u8 = 2;
pub const MOVE_MODE_BRIDGE_PLOP: u8 = 3;
pub const BORDER_DRAG: u8 = 1;
pub const BORDER_SELECT: u8 = 2;
pub const BORDER_POINT_PICK: u8 = 3;
pub const BORDER_CROSS_HAIRS: u8 = 4;
pub const BORDER_MOVE: u8 = 5;
pub const BORDER_SPECIAL_SELECT_ALL: u8 = 20;
pub const BORDER_SPECIAL_SELECT_INVERT: u8 = 21;
pub const BORDER_SPECIAL_SELECT_CONNECTED: u8 = 22;
pub const MAX_SELECT: u16 = 8192;
pub const VIEW_TOP_XY: u8 = 0;
pub const VIEW_SIDE_YZ: u8 = 1;
pub const VIEW_FRONT_XZ: u8 = 2;
pub const VIEW_3D_XYZ: u8 = 3;
pub const MAX_ROOM_SELECT: u16 = 8192;

impl Game {
    /// Adds an item to the selection list...
    pub fn select_add(&mut self, item: u16, item_xyz: Ptr) {
        if self.render.select_num < MAX_SELECT {
            self.render.select_list[self.render.select_num as usize] = item;
            self.mem.set_f32(SELECT_XYZ + self.render.select_num as u32 * 12, self.mem.f32(item_xyz));
            self.mem.set_f32(SELECT_XYZ + self.render.select_num as u32 * 12 + 4, self.mem.f32(item_xyz + 4));
            self.mem.set_f32(SELECT_XYZ + self.render.select_num as u32 * 12 + 8, self.mem.f32(item_xyz + 8));
            self.mem.set_u32(SELECT_DATA + self.render.select_num as u32 * 4, item_xyz);
            self.render.select_num += 1;
        }
    }

    /// Returns TRUE if the given item has already been added to the selection list.
    /// Also sets select_index to the index of that item.
    pub fn select_inlist(&mut self, item: u16) -> bool {
        for i in 0..self.render.select_num {
            if self.render.select_list[i as usize] == item {
                self.render.select_index = i;
                return true;
            }
        }
        self.render.select_index = 0;
        false
    }

    /// Removes an item from the selection list
    pub fn select_remove(&mut self, mut item: u16) {
        if item < self.render.select_num {
            while (item as i32) < self.render.select_num as i32 - 1 {
                self.render.select_list[item as usize] = self.render.select_list[item as usize + 1];
                self.mem.set_f32(SELECT_XYZ + item as u32 * 12, self.mem.f32(SELECT_XYZ + item as u32 * 12 + 12));
                self.mem
                    .set_f32(SELECT_XYZ + item as u32 * 12 + 4, self.mem.f32(SELECT_XYZ + item as u32 * 12 + 12 + 4));
                self.mem
                    .set_f32(SELECT_XYZ + item as u32 * 12 + 8, self.mem.f32(SELECT_XYZ + item as u32 * 12 + 12 + 8));
                self.mem.set_u32(SELECT_DATA + item as u32 * 4, self.mem.u32(SELECT_DATA + item as u32 * 4 + 4));
                item += 1;
            }
            self.render.select_num -= 1;
        }
    }

    /// Reloads xyz values from actual data
    pub fn select_update_xyz(&mut self) {
        for i in 0..self.render.select_num {
            self.mem.set_f32(SELECT_XYZ + i as u32 * 12, self.mem.f32(self.mem.u32(SELECT_DATA + i as u32 * 4)));
            self.mem
                .set_f32(SELECT_XYZ + i as u32 * 12 + 4, self.mem.f32(self.mem.u32(SELECT_DATA + i as u32 * 4) + 4));
            self.mem
                .set_f32(SELECT_XYZ + i as u32 * 12 + 8, self.mem.f32(self.mem.u32(SELECT_DATA + i as u32 * 4) + 8));
        }
    }

    /// Reloads xy values from actual data
    pub fn select_update_xy(&mut self) {
        for i in 0..self.render.select_num {
            self.mem.set_f32(SELECT_XYZ + i as u32 * 12, self.mem.f32(self.mem.u32(SELECT_DATA + i as u32 * 4)));
            self.mem
                .set_f32(SELECT_XYZ + i as u32 * 12 + 4, self.mem.f32(self.mem.u32(SELECT_DATA + i as u32 * 4) + 4));
        }
    }

    /// Starts and continues what a window of the editors does while the mouse button is held in it, which
    /// depends on its border.  Its size is in letters.
    pub fn select_with_mouse(&mut self, border: u8, w: i32, h: i32) {
        match border {
            BORDER_SELECT => {
                // Selection box thing
                let mouse = [self.input.mouse_x, self.input.mouse_y];
                if !self.render.selection_box_on {
                    let scale = self.script.script_window_scale;
                    let [x, y] = [self.script.script_window_x, self.script.script_window_y];
                    self.render.selection_box_on = true;
                    self.render.selection_box_tl = mouse;
                    self.render.selection_box_min = [x, y];
                    self.render.selection_box_max = [x + w as f32 * scale, y + h as f32 * scale];
                    if !self.input.key_down[SCANCODE_LSHIFT] && !self.input.key_down[SCANCODE_RSHIFT] {
                        self.render.select_num = 0;
                        self.room.room_select_num = 0;
                    }
                }
                self.render.selection_box_br = mouse;
            }
            BORDER_CROSS_HAIRS => self.render.selection_close_type = BORDER_CROSS_HAIRS,
            BORDER_POINT_PICK => {
                if !self.render.select_pick_on {
                    self.render.selection_close_type = BORDER_POINT_PICK;
                }
                self.render.select_pick_on = true;
            }
            BORDER_MOVE => {
                // Movement or rotation or scaling...
                if !self.render.select_move_on {
                    self.render.selection_close_type = BORDER_CROSS_HAIRS;
                    self.render.select_move_on = true;
                    self.render.rotation_view = self.render.selection_view;
                } else if self.render.rotation_view == self.render.selection_view {
                    self.render.selection_close_type = BORDER_MOVE;
                }
            }
            _ => {}
        }
    }

    /// Swaps two selected things.
    pub fn select_swap(&mut self, first: usize, second: usize) {
        let (first_xyz, second_xyz) = (SELECT_XYZ + first as u32 * 12, SELECT_XYZ + second as u32 * 12);
        let (first_data, second_data) = (SELECT_DATA + first as u32 * 4, SELECT_DATA + second as u32 * 4);
        let [x, y, z] = [0, 4, 8].map(|i| self.mem.f32(first_xyz + i));
        let data = self.mem.u32(first_data);
        self.render.select_list.swap(first, second);
        self.mem.copy(first_xyz, second_xyz, 12);
        self.mem.set_u32(first_data, self.mem.u32(second_data));
        self.mem.set_f32(second_xyz, x);
        self.mem.set_f32(second_xyz + 4, y);
        self.mem.set_f32(second_xyz + 8, z);
        self.mem.set_u32(second_data, data);
    }

    /// This function draws the selection box
    /// Check size...
    pub fn render_box(&mut self) {
        // Check size...
        self.render.selection_box_br[X] =
            self.render.selection_box_br[X].max(self.render.selection_box_min[X]).min(self.render.selection_box_max[X]);
        self.render.selection_box_br[Y] =
            self.render.selection_box_br[Y].max(self.render.selection_box_min[Y]).min(self.render.selection_box_max[Y]);

        // Draw it
        display_texture_off();
        self.display_color(YELLOW);

        display_start_line();
        display_vertex_xyz(self.render.selection_box_tl[X], self.render.selection_box_tl[Y], 0.0);
        display_vertex_xyz(self.render.selection_box_br[X], self.render.selection_box_tl[Y], 0.0);
        display_end();

        display_start_line();
        display_vertex_xyz(self.render.selection_box_br[X], self.render.selection_box_tl[Y], 0.0);
        display_vertex_xyz(self.render.selection_box_br[X], self.render.selection_box_br[Y], 0.0);
        display_end();

        display_start_line();
        display_vertex_xyz(self.render.selection_box_br[X], self.render.selection_box_br[Y], 0.0);
        display_vertex_xyz(self.render.selection_box_tl[X], self.render.selection_box_br[Y], 0.0);
        display_end();

        display_start_line();
        display_vertex_xyz(self.render.selection_box_tl[X], self.render.selection_box_br[Y], 0.0);
        display_vertex_xyz(self.render.selection_box_tl[X], self.render.selection_box_tl[Y], 0.0);
        display_end();

        display_texture_on();
    }

    /// This function gets the model coordinates of an onscreen point, based on the current
    /// model matrix.  Only works in ortho mode.
    pub fn render_get_point_xyz(&mut self, mut x: f32, mut y: f32) -> Option<(f32, f32, f32)> {
        let stack = self.mem.enter();
        let temp_matrix = self.mem.alloca(64); // [f32; 16]
        let mut x_spot = Default::default();
        let mut y_spot = Default::default();
        let mut z_spot = Default::default();

        if x > self.script.script_window_x
            && y > self.script.script_window_y
            && x < self.script.script_window_x + self.render.script_window_w
            && y < self.script.script_window_y + self.render.script_window_h
        {
            self.gl_get_matrix(gl::MODELVIEW_MATRIX, temp_matrix);
            x -= self.script.script_window_x;
            y -= self.script.script_window_y;
            x /= self.render.script_window_w;
            y /= self.render.script_window_h;
            x = (x - 0.5) * 4.0; // Assume -2 to 2 ortho
            y = (y - 0.5) * -4.0; // Assume -2 to 2 ortho
            if self.render.selection_view == VIEW_TOP_XY {
                x = (x - self.mem.f32(temp_matrix + 48)) / self.mem.f32(temp_matrix);
                y = (y - self.mem.f32(temp_matrix + 52)) / self.mem.f32(temp_matrix + 20);
                x_spot = x;
                y_spot = y;
                z_spot = 0.0;
            }
            if self.render.selection_view == VIEW_SIDE_YZ {
                x = (self.mem.f32(temp_matrix + 48) - x) / self.mem.f32(temp_matrix + 36);
                y = (y - self.mem.f32(temp_matrix + 52)) / self.mem.f32(temp_matrix + 8);
                x_spot = 0.0;
                y_spot = x;
                z_spot = y;
            }
            if self.render.selection_view == VIEW_FRONT_XZ {
                x = (x - self.mem.f32(temp_matrix + 48)) / self.mem.f32(temp_matrix);
                y = (y - self.mem.f32(temp_matrix + 52)) / self.mem.f32(temp_matrix + 24);
                x_spot = x;
                y_spot = 0.0;
                z_spot = y;
            }
            self.mem.leave(stack);
            return Some((x_spot, y_spot, z_spot));
        }
        self.mem.leave(stack);
        None
    }

    /// Adds an item to the selection list...
    pub fn room_select_add(&mut self, item: u16, item_xyz: Ptr, axes: u8) {
        if self.room.room_select_num < MAX_ROOM_SELECT {
            self.room.room_select_list[self.room.room_select_num as usize] = item;
            if axes > 0 {
                self.mem.set_f32(
                    ROOM_SELECT_XYZ + self.room.room_select_num as u32 * 12,
                    self.sdf_read_unsigned_short(item_xyz) as i16 as f32 * ONE_OVER_256,
                );
            }
            if axes > 1 {
                self.mem.set_f32(
                    ROOM_SELECT_XYZ + self.room.room_select_num as u32 * 12 + 4,
                    self.sdf_read_unsigned_short(item_xyz + 2) as i16 as f32 * ONE_OVER_256,
                );
            }
            if axes > 2 {
                self.mem.set_f32(
                    ROOM_SELECT_XYZ + self.room.room_select_num as u32 * 12 + 8,
                    self.sdf_read_unsigned_short(item_xyz + 4) as i16 as f32 * ONE_OVER_256,
                );
            }
            self.mem.set_u32(ROOM_SELECT_DATA + self.room.room_select_num as u32 * 4, item_xyz);
            self.room.room_select_axes[self.room.room_select_num as usize] = axes;
            self.room.room_select_flag[self.room.room_select_num as usize] = 0;
            self.room.room_select_num += 1;
        }
    }

    /// Returns TRUE if the given item has already been added to the selection list.
    /// Also sets room_select_index to the index of that item.
    pub fn room_select_inlist(&mut self, item: u16) -> bool {
        for i in 0..self.room.room_select_num {
            if self.room.room_select_list[i as usize] == item {
                self.room.room_select_index = i;
                return true;
            }
        }
        self.room.room_select_index = 0;
        false
    }

    /// Removes an item from the selection list
    pub fn room_select_remove(&mut self, mut item: u16) {
        if item < self.room.room_select_num {
            while (item as i32) < self.room.room_select_num as i32 - 1 {
                self.room.room_select_list[item as usize] = self.room.room_select_list[item as usize + 1];
                self.mem
                    .set_f32(ROOM_SELECT_XYZ + item as u32 * 12, self.mem.f32(ROOM_SELECT_XYZ + item as u32 * 12 + 12));
                self.mem.set_f32(
                    ROOM_SELECT_XYZ + item as u32 * 12 + 4,
                    self.mem.f32(ROOM_SELECT_XYZ + item as u32 * 12 + 12 + 4),
                );
                self.mem.set_f32(
                    ROOM_SELECT_XYZ + item as u32 * 12 + 8,
                    self.mem.f32(ROOM_SELECT_XYZ + item as u32 * 12 + 12 + 8),
                );
                self.mem
                    .set_u32(ROOM_SELECT_DATA + item as u32 * 4, self.mem.u32(ROOM_SELECT_DATA + item as u32 * 4 + 4));
                self.room.room_select_axes[item as usize] = self.room.room_select_axes[item as usize + 1];
                self.room.room_select_flag[item as usize] = self.room.room_select_flag[item as usize + 1];
                item += 1;
            }
            self.room.room_select_num -= 1;
        }
    }

    /// Reloads xyz values from actual data
    pub fn room_select_update_xyz(&mut self) {
        for i in 0..self.room.room_select_num {
            let axes = self.room.room_select_axes[i as usize];
            if axes > 0 {
                self.mem.set_f32(
                    ROOM_SELECT_XYZ + i as u32 * 12,
                    self.sdf_read_unsigned_short(self.mem.u32(ROOM_SELECT_DATA + i as u32 * 4)) as i16 as f32
                        * ONE_OVER_256,
                );
            }
            if axes > 1 {
                self.mem.set_f32(
                    ROOM_SELECT_XYZ + i as u32 * 12 + 4,
                    self.sdf_read_unsigned_short(self.mem.u32(ROOM_SELECT_DATA + i as u32 * 4) + 2) as i16 as f32
                        * ONE_OVER_256,
                );
            }
            if axes > 2 {
                self.mem.set_f32(
                    ROOM_SELECT_XYZ + i as u32 * 12 + 8,
                    self.sdf_read_unsigned_short(self.mem.u32(ROOM_SELECT_DATA + i as u32 * 4) + 4) as i16 as f32
                        * ONE_OVER_256,
                );
            }
        }
    }

    /// This function projects an xy screen point onto the 0 z plane of the room editor,
    /// and returns that position...
    pub fn room_get_point_xyz(
        &mut self,
        percent_x: f32,
        percent_y: f32,
        final_x: Ptr,
        final_y: Ptr,
        final_z: Ptr,
        scale: f32,
        z_finder_mode: bool,
        snap_mode: bool,
    ) {
        let stack = self.mem.enter();
        let normal_xyz = self.mem.alloca(12); // [f32; 3]

        // Scooch the camera back a bit, so I can find the corners by goin' forward...
        self.mem.set_f32(
            WINDOW3D_CAMERA_XYZ,
            self.mem.f32(WINDOW3D_CAMERA_XYZ) - (self.mem.f32(ROTATE_CAMERA_MATRIX + 4) * SCREEN_FORE_SCALE),
        );
        self.mem.set_f32(
            WINDOW3D_CAMERA_XYZ + 4,
            self.mem.f32(WINDOW3D_CAMERA_XYZ + 4) - (self.mem.f32(ROTATE_CAMERA_MATRIX + 20) * SCREEN_FORE_SCALE),
        );
        self.mem.set_f32(
            WINDOW3D_CAMERA_XYZ + 8,
            self.mem.f32(WINDOW3D_CAMERA_XYZ + 8) - (self.mem.f32(ROTATE_CAMERA_MATRIX + 36) * SCREEN_FORE_SCALE),
        );

        // Find the screen corners
        // Top corners...
        let mut corner: u16 = 0;
        let mut screen_corner_xyz: [[f32; 3]; 4] = [[0.0; 3]; 4];
        for i in 0..2u16 {
            screen_corner_xyz[corner as usize][X] = self.mem.f32(WINDOW3D_CAMERA_XYZ)
                + self.mem.f32(ROTATE_CAMERA_MATRIX) * self.display.screen_frustum_x * (((i as i32) << 1) - 1) as f32
                + self.mem.f32(ROTATE_CAMERA_MATRIX + 4) * SCREEN_FORE_SCALE
                + self.mem.f32(ROTATE_CAMERA_MATRIX + 8) * self.display.screen_frustum_y;
            screen_corner_xyz[corner as usize][Y] = self.mem.f32(WINDOW3D_CAMERA_XYZ + 4)
                + self.mem.f32(ROTATE_CAMERA_MATRIX + 16)
                    * self.display.screen_frustum_x
                    * (((i as i32) << 1) - 1) as f32
                + self.mem.f32(ROTATE_CAMERA_MATRIX + 20) * SCREEN_FORE_SCALE
                + self.mem.f32(ROTATE_CAMERA_MATRIX + 24) * self.display.screen_frustum_y;
            screen_corner_xyz[corner as usize][Z] = self.mem.f32(WINDOW3D_CAMERA_XYZ + 8)
                + self.mem.f32(ROTATE_CAMERA_MATRIX + 32)
                    * self.display.screen_frustum_x
                    * (((i as i32) << 1) - 1) as f32
                + self.mem.f32(ROTATE_CAMERA_MATRIX + 36) * SCREEN_FORE_SCALE
                + self.mem.f32(ROTATE_CAMERA_MATRIX + 40) * self.display.screen_frustum_y;
            corner += 1;
        }
        // Bottom corners...
        corner = 3;
        for i in 0..2u16 {
            screen_corner_xyz[corner as usize][X] = self.mem.f32(WINDOW3D_CAMERA_XYZ)
                + self.mem.f32(ROTATE_CAMERA_MATRIX) * self.display.screen_frustum_x * (((i as i32) << 1) - 1) as f32
                + self.mem.f32(ROTATE_CAMERA_MATRIX + 4) * SCREEN_FORE_SCALE
                + self.mem.f32(ROTATE_CAMERA_MATRIX + 8) * -self.display.screen_frustum_y;
            screen_corner_xyz[corner as usize][Y] = self.mem.f32(WINDOW3D_CAMERA_XYZ + 4)
                + self.mem.f32(ROTATE_CAMERA_MATRIX + 16)
                    * self.display.screen_frustum_x
                    * (((i as i32) << 1) - 1) as f32
                + self.mem.f32(ROTATE_CAMERA_MATRIX + 20) * SCREEN_FORE_SCALE
                + self.mem.f32(ROTATE_CAMERA_MATRIX + 24) * -self.display.screen_frustum_y;
            screen_corner_xyz[corner as usize][Z] = self.mem.f32(WINDOW3D_CAMERA_XYZ + 8)
                + self.mem.f32(ROTATE_CAMERA_MATRIX + 32)
                    * self.display.screen_frustum_x
                    * (((i as i32) << 1) - 1) as f32
                + self.mem.f32(ROTATE_CAMERA_MATRIX + 36) * SCREEN_FORE_SCALE
                + self.mem.f32(ROTATE_CAMERA_MATRIX + 40) * -self.display.screen_frustum_y;
            corner -= 1;
        }
        let mut screen_point_xyz: [f32; 3] = [0.0; 3];

        // Use the screen corner positions to find where our screen point is between 'em...
        screen_point_xyz[X] = screen_corner_xyz[2][X] * percent_x + screen_corner_xyz[3][X] * (1.0 - percent_x); // Point along bottom of screen...
        screen_point_xyz[Y] = screen_corner_xyz[2][Y] * percent_x + screen_corner_xyz[3][Y] * (1.0 - percent_x);
        screen_point_xyz[Z] = screen_corner_xyz[2][Z] * percent_x + screen_corner_xyz[3][Z] * (1.0 - percent_x);
        let mut vector_xyz: [f32; 3] = [0.0; 3];
        vector_xyz[X] = screen_corner_xyz[1][X] * percent_x + screen_corner_xyz[0][X] * (1.0 - percent_x); // Point along top of screen...
        vector_xyz[Y] = screen_corner_xyz[1][Y] * percent_x + screen_corner_xyz[0][Y] * (1.0 - percent_x);
        vector_xyz[Z] = screen_corner_xyz[1][Z] * percent_x + screen_corner_xyz[0][Z] * (1.0 - percent_x);
        screen_point_xyz[X] = screen_point_xyz[X] * percent_y + vector_xyz[X] * (1.0 - percent_y); // Final point projected between 3D onscreen corner locations
        screen_point_xyz[Y] = screen_point_xyz[Y] * percent_y + vector_xyz[Y] * (1.0 - percent_y);
        screen_point_xyz[Z] = screen_point_xyz[Z] * percent_y + vector_xyz[Z] * (1.0 - percent_y);

        // Use that screen point position to calculate the screen point ray...
        vector_xyz[X] = screen_point_xyz[X] - self.mem.f32(WINDOW3D_CAMERA_XYZ);
        vector_xyz[Y] = screen_point_xyz[Y] - self.mem.f32(WINDOW3D_CAMERA_XYZ + 4);
        vector_xyz[Z] = screen_point_xyz[Z] - self.mem.f32(WINDOW3D_CAMERA_XYZ + 8);

        // Two possible operation modes...
        if z_finder_mode {
            // We want to find the z at the given xy location (we're holding shift for a riser line)...
            // To do that, we collide our ray with the plane that runs through our xy location and
            // whose normal is opposite our camera fore xyz...  Find point where dot product is 0...
            self.mem.set_f32(normal_xyz, self.mem.f32(ROTATE_CAMERA_MATRIX + 4));
            self.mem.set_f32(normal_xyz + 4, self.mem.f32(ROTATE_CAMERA_MATRIX + 20));
            self.mem.set_f32(normal_xyz + 8, 0.0); // rotate_camera_matrix[9];
            let mut distance = self.vector_length(normal_xyz);
            if distance > 0.0 {
                self.mem.set_f32(normal_xyz, self.mem.f32(normal_xyz) / distance);
                self.mem.set_f32(normal_xyz + 4, self.mem.f32(normal_xyz + 4) / distance);
                distance = (self.mem.f32(normal_xyz) * self.mem.f32(final_x)
                    - self.mem.f32(normal_xyz) * screen_point_xyz[X]
                    + self.mem.f32(normal_xyz + 4) * self.mem.f32(final_y)
                    - self.mem.f32(normal_xyz + 4) * screen_point_xyz[Y])
                    / (self.mem.f32(normal_xyz + 4) * vector_xyz[Y] + self.mem.f32(normal_xyz) * vector_xyz[X]);
                self.mem.set_f32(final_z, screen_point_xyz[Z] + vector_xyz[Z] * distance);
            }
        } else {
            // Collide the screen point ray with our 0-z plane...
            // Collide with our current z position's plane...
            let distance = (self.mem.f32(WINDOW3D_CAMERA_XYZ + 8) - self.mem.f32(final_z)) / -vector_xyz[Z];
            self.mem.set_f32(final_x, self.mem.f32(WINDOW3D_CAMERA_XYZ) + distance * vector_xyz[X]);
            self.mem.set_f32(final_y, self.mem.f32(WINDOW3D_CAMERA_XYZ + 4) + distance * vector_xyz[Y]);
        }

        // Snap to nearest foot...
        if snap_mode {
            self.mem.set_f32(final_x, self.mem.f32(final_x) as i32 as f32);
            self.mem.set_f32(final_y, self.mem.f32(final_y) as i32 as f32);
            self.mem.set_f32(final_z, self.mem.f32(final_z) as i32 as f32);
        }

        // Limit x and y locations by scale...
        self.mem.set_f32(final_x, self.mem.f32(final_x).max(-scale).min(scale));
        self.mem.set_f32(final_y, self.mem.f32(final_y).max(-scale).min(scale));

        // Limit z by room pit level...
        self.mem.set_f32(final_z, self.mem.f32(final_z).max(ROOM_PIT_LOW_LEVEL).min(-ROOM_PIT_LOW_LEVEL));

        // Restore the camera to where it was...
        self.mem.set_f32(
            WINDOW3D_CAMERA_XYZ,
            self.mem.f32(WINDOW3D_CAMERA_XYZ) + (self.mem.f32(ROTATE_CAMERA_MATRIX + 4) * SCREEN_FORE_SCALE),
        );
        self.mem.set_f32(
            WINDOW3D_CAMERA_XYZ + 4,
            self.mem.f32(WINDOW3D_CAMERA_XYZ + 4) + (self.mem.f32(ROTATE_CAMERA_MATRIX + 20) * SCREEN_FORE_SCALE),
        );
        self.mem.set_f32(
            WINDOW3D_CAMERA_XYZ + 8,
            self.mem.f32(WINDOW3D_CAMERA_XYZ + 8) + (self.mem.f32(ROTATE_CAMERA_MATRIX + 36) * SCREEN_FORE_SCALE),
        );
        self.mem.leave(stack);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swapping_keeps_the_whole_position() {
        let mut game = Box::<Game>::default();
        let points = game.mem.malloc(24);
        for (i, value) in [1.0, 2.0, 3.0, 4.0, 5.0, 6.0].into_iter().enumerate() {
            game.mem.set_f32(points + i as u32 * 4, value);
        }
        game.select_add(10, points);
        game.select_add(20, points + 12);
        game.select_swap(0, 1);

        assert_eq!(game.render.select_list[..2], [20, 10]);
        let positions = [0, 1, 2, 3, 4, 5].map(|i| game.mem.f32(SELECT_XYZ + i * 4));
        assert_eq!(positions, [4.0, 5.0, 6.0, 1.0, 2.0, 3.0]);
        assert_eq!([0, 4].map(|i| game.mem.u32(SELECT_DATA + i)), [points + 12, points]);
    }
}
