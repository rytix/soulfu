// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What the model editor draws over the model, and what the mouse does there.

use crate::prelude::*;

// The low part of the mode, for WIN_3D_VERTEX, is the tool that's being used (draw_mode in WMODELER.SRC).  The
// ones before TOOL_PLOP_JOINT are for vertices, and the others for joints
const TOOL_PLOP_VERTEX: u8 = 1;
const TOOL_DELETE_VERTEX: u8 = 5;
const TOOL_PLOP_JOINT: u8 = 6;
const TOOL_MOVE_JOINT: u8 = 8;
const TOOL_JOINT_SIZE: u8 = 11;
const TOOL_FRAME_OFFSET: u8 = 13;

/// Things of the model that can be selected: where the first one is, the size of each, and how many.
#[derive(Clone, Copy)]
struct Items {
    data: Ptr,
    size: u32,
    num: u16,
}

impl Items {
    /// The number of each one, and where it is.
    fn each(self) -> impl Iterator<Item = (u16, Ptr)> {
        (0..self.num).map(move |i| (i, self.data + i as u32 * self.size))
    }
}

impl RdyFrame {
    fn vertices(&self) -> Items {
        Items { data: self.vertex_data, size: 64, num: self.num_vertex }
    }

    fn tex_vertices(&self) -> Items {
        Items { data: self.tex_vertex_data, size: 8, num: self.num_tex_vertex }
    }

    /// Where the joints are.  In the data of the frame, the bones come first.
    fn joints(&self) -> Items {
        Items { data: self.frame_data + 11 + self.num_bone as u32 * 24, size: 12, num: self.num_joint }
    }
}

impl Game {
    /// Draws a part of a model for the editor, in one of the WIN_3D_ modes.  The texture is the one that has its
    /// triangles shown.
    pub fn model_editor_draw(&mut self, model: &RdyFrame, mode: u8, texture: u8) {
        let tool = mode & 15;
        match mode & 240 {
            WIN_3D_VERTEX => self.model_draw_vertex_mode(model, tool),
            WIN_3D_BONE => self.model_draw_bones(model),
            WIN_3D_BONE_UPDATE => {
                if !self.render.select_move_on || tool != 0 {
                    self.render_bone_frame(model.base_model_data, model.bone_data, model.frame_data + 11);
                    self.render_pregenerate_normals(model.file, model.frame, 0);
                }
            }
            WIN_3D_TEXVERTEX => self.model_draw_tex_vertex_mode(model, texture),
            _ => {}
        }
    }

    /// Draw all triangle lines (T key in modeler)...
    pub fn model_draw_triangle_lines(&self, model: &RdyFrame) {
        self.display_color(RED);
        display_texture_off();
        for (_, strip) in self.model_strips(model) {
            display_start_line_loop();
            for [vertex, _] in strip {
                self.display_vertex(model.vertex_data + vertex as u32 * 64);
            }
            display_end();
        }
        display_texture_on();
    }

    /// The triangle strips of a model: the texture of each, and the numbers of its vertices and texture vertices.
    fn model_strips(&self, model: &RdyFrame) -> Vec<(u16, Vec<[u16; 2]>)> {
        let mut strips = vec![];
        let mut data = model.texture_data;
        for texture in 0..MAX_DDD_TEXTURE {
            let texture_mode = self.mem[data];
            data += 1;
            if texture_mode == 0 {
                continue;
            }
            data += 2;
            for is_strip in [true, false] {
                let num_primitive = self.mem.u16(data);
                data += 2;
                for _ in 0..num_primitive {
                    let num_vertex = self.mem.u16(data) as u32;
                    data += 2;
                    if is_strip {
                        let vertex = |i| [self.mem.u16(data + i * 4), self.mem.u16(data + i * 4 + 2)];
                        strips.push((texture, (0..num_vertex).map(vertex).collect()));
                    }
                    data += num_vertex * 4;
                }
            }
        }
        strips
    }

    /// Shows the vertices and the joints, and lets the mouse select and move them.
    fn model_draw_vertex_mode(&mut self, model: &RdyFrame, tool: u8) {
        display_texture_off();
        if tool == TOOL_JOINT_SIZE {
            self.model_draw_joint_sizes(model);
        } else {
            self.model_draw_joints(model, tool >= TOOL_PLOP_JOINT);
        }

        // Show movement offset...
        if tool == TOOL_FRAME_OFFSET {
            let [x, y] = self.mem.floats(model.frame_data + 3);
            self.display_color(GREEN);
            display_start_line();
            display_vertex_xyz(0.0, 0.0, 0.0);
            display_vertex_xyz(x, y, 0.0);
            display_end();
        }

        self.model_use_mouse(model, tool);
        self.model_draw_vertices(model, tool < TOOL_PLOP_JOINT);

        // Display the crosshairs...
        if (TOOL_PLOP_VERTEX..TOOL_DELETE_VERTEX).contains(&tool) || tool == TOOL_PLOP_JOINT {
            self.model_draw_marker(WHITE, SELECT_CENTER_XYZ, 500.00);
        }
        display_texture_on();
    }

    fn model_draw_marker(&self, color: Ptr, xyz: Ptr, scale: f32) {
        let [x, y, z] = self.mem.floats(xyz);
        self.display_marker(color, x, y, z, scale);
    }

    /// Shows the joints with their real sizes.
    fn model_draw_joint_sizes(&mut self, model: &RdyFrame) {
        // The small ones can't be seen well
        let size = |game: &Game, i: u16| game.mem.f32(model.joint_data + i as u32 * 4).max(0.05);
        display_zbuffer_off();
        for (i, joint) in model.joints().each() {
            let [x, y, z] = self.mem.floats(joint);
            self.display_solid_marker(DARK_RED, x, y, z, size(self, i));
        }
        display_zbuffer_on();
        for (i, joint) in model.joints().each() {
            let color = if self.select_inlist(i) { WHITE } else { RED };
            self.model_draw_marker(color, joint, size(self, i));
        }
    }

    /// Shows all of the joints.  What's selected are joints or vertices, depending on the tool.
    fn model_draw_joints(&mut self, model: &RdyFrame, can_be_selected: bool) {
        for (i, joint) in model.joints().each() {
            if can_be_selected && self.select_inlist(i) {
                self.model_draw_marker(WHITE, joint, 0.05);
                if self.render.global_rdy_show_joint_numbers {
                    self.model_draw_joint_number(joint, i as u8);
                }
            } else {
                self.model_draw_marker(RED, joint, 0.05);
            }
        }
    }

    fn model_draw_joint_number(&mut self, joint: Ptr, number: u8) {
        display_paperdoll_on();
        display_texture_on();
        let stack = self.mem.enter();
        let part = Particle::at(self.mem.alloca(PARTICLE_SIZE as u32));
        let [x, y, z] = self.mem.floats(joint);
        self.mem.set(part.x(), x);
        self.mem.set(part.y(), y);
        self.mem.set(part.z(), z);
        self.mem.set(part.length(), 0.5);
        self.mem.set(part.width(), 0.5);
        self.mem.set(part.image(), self.display.texture_ascii_ptr);
        self.mem[part.red()] = 255;
        self.mem[part.green()] = 255;
        self.mem[part.blue()] = 255;
        self.mem[part.alpha()] = 255;
        self.mem[part.number_shown()] = number;
        self.mem.set(part.flags(), PART_SPIN_ON | PART_NUMBER_ON);
        self.particle_draw(part);
        self.mem.leave(stack);
        display_texture_off();
        display_paperdoll_off();
    }

    /// Show all of the vertices and their normals
    fn model_draw_vertices(&mut self, model: &RdyFrame, can_be_selected: bool) {
        for (i, vertex) in model.vertices().each() {
            if self.model_is_hidden(model, vertex) {
                continue;
            }
            // Anchor flag'd vertex...  !!!ANCHOR!!!
            let is_anchor = self.mem[vertex + 14] & 128 != 0;
            if can_be_selected && self.select_inlist(i) {
                self.model_draw_marker(if is_anchor { YELLOW } else { WHITE }, vertex, 0.05);
                // Do anchor switch key...  !!!ANCHOR!!!
                if self.render.do_anchor_swap {
                    self.mem[vertex + 14] ^= 128;
                }
            } else {
                self.model_draw_marker(if is_anchor { GOLD } else { GREEN }, vertex, 0.05);
            }

            // Normal
            let [x, y, z]: [f32; 3] = self.mem.floats(vertex);
            let [normal_x, normal_y, normal_z]: [f32; 3] = self.mem.floats(vertex + 15);
            display_start_line();
            display_vertex_xyz(x, y, z);
            display_vertex_xyz(x + normal_x * 0.15, y + normal_y * 0.15, z + normal_z * 0.15);
            display_end();
        }
        self.render.do_anchor_swap = false;
    }

    /// Only vertices can be hidden.
    fn model_is_hidden(&self, model: &RdyFrame, item: Ptr) -> bool {
        let vertices = model.vertex_data..model.vertex_data + model.num_vertex as u32 * 64;
        vertices.contains(&item) && self.mem[item + 63] != 0
    }

    /// Shows the bones, with where the front and the side of each one are.
    fn model_draw_bones(&self, model: &RdyFrame) {
        display_texture_off();
        let joints = model.joints().data;
        let ends = |i: u32| [1, 3].map(|at| joints + self.mem.u16(model.bone_data + i * 9 + at) as u32 * 12);
        let bones = 0..model.num_bone as u32;
        for i in bones.clone() {
            let name = self.mem[model.bone_data + i * 9];
            self.display_color(if name == 0 { WHITE } else { INSTRUMENT_COLOR + (name & 7) as u32 * 4 });
            display_start_line();
            for joint in ends(i) {
                self.display_vertex(joint);
            }
            display_end();
        }

        // Show all of the forward normals, and then the side ones
        for side in [0, 12] {
            self.display_color(GOLD);
            for i in bones.clone() {
                let [a, b]: [[f32; 3]; 2] = ends(i).map(|joint| self.mem.floats(joint));
                let normal: [f32; 3] = self.mem.floats(model.frame_data + 11 + i * 24 + side);
                let start = [X, Y, Z].map(|n| 0.60 * a[n] + 0.40 * b[n]);
                let tip = [X, Y, Z].map(|n| 0.50 * (a[n] + b[n]) + 0.25 * normal[n]);
                let end = [X, Y, Z].map(|n| 0.40 * a[n] + 0.60 * b[n]);
                for line in [[start, tip], [tip, end]] {
                    display_start_line();
                    for [x, y, z] in line {
                        display_vertex_xyz(x, y, z);
                    }
                    display_end();
                }
            }
        }
        display_texture_on();
    }

    /// Selects and moves vertices or joints, when the window's border says that the mouse did something.
    fn model_use_mouse(&mut self, model: &RdyFrame, tool: u8) {
        let is_flat_view = self.render.selection_view != VIEW_3D_XYZ;
        match self.render.selection_close_type {
            BORDER_SELECT => {
                let [left, top] = self.render.selection_box_tl;
                let [right, bottom] = self.render.selection_box_br;
                for (i, vertex) in model.vertices().each() {
                    if !self.select_inlist(i) && !self.model_is_hidden(model, vertex) {
                        let [x, y, z] = self.mem.floats(vertex);
                        let (x, y) = self.render_get_point_xy(x, y, z);
                        if x > left && x < right && y > top && y < bottom {
                            self.select_add(i, vertex);
                        }
                    }
                }
            }
            BORDER_CROSS_HAIRS if is_flat_view => self.model_place_crosshairs(model, tool),
            BORDER_POINT_PICK => {
                let items = if tool >= TOOL_PLOP_JOINT { model.joints() } else { model.vertices() };
                self.model_pick_nearest(model, items);
            }
            BORDER_MOVE if is_flat_view => self.model_move_selected(model, tool),
            BORDER_SPECIAL_SELECT_ALL..=BORDER_SPECIAL_SELECT_CONNECTED => {
                self.model_select_special(model, model.vertices(), 0);
            }
            _ => {}
        }
    }

    /// Where the mouse is in the model, for the views that don't show one of the axes.
    fn model_mouse_xyz(&mut self) -> Option<[f32; 3]> {
        self.render_get_point_xyz(self.input.mouse_x, self.input.mouse_y).map(|(x, y, z)| [x, y, z])
    }

    /// Puts the crosshairs where the mouse is.
    fn model_place_crosshairs(&mut self, model: &RdyFrame, tool: u8) {
        let is_plopping = matches!(tool, TOOL_PLOP_VERTEX | TOOL_PLOP_JOINT);
        let is_shift_down = self.input.key_down[SCANCODE_LSHIFT] || self.input.key_down[SCANCODE_RSHIFT];
        if let Some(mouse) = self.model_mouse_xyz() {
            // A new point keeps what it has in the axis that isn't shown, so it's placed with two views
            let hidden_axis = match self.render.selection_view {
                VIEW_TOP_XY => Z,
                VIEW_FRONT_XZ => Y,
                _ => X,
            };
            for axis in [X, Y, Z] {
                if !is_plopping || axis != hidden_axis {
                    self.mem.set_f32(SELECT_CENTER_XYZ + axis as u32 * 4, mouse[axis]);
                }
            }
        }
        if is_plopping && is_shift_down {
            // Snapped to nearest quarter foot...
            let center: [f32; 3] = self.mem.floats(SELECT_CENTER_XYZ);
            self.mem.set_floats(SELECT_CENTER_XYZ, &center.map(|at| (at * 4.0) as i32 as f32 * 0.25));
        }
        if tool == TOOL_FRAME_OFFSET {
            // Snap to 0 on x axis with shift...
            let [x, y] = self.mem.floats(SELECT_CENTER_XYZ);
            self.mem.set_floats(model.frame_data + 3, &[if is_shift_down { 0.0 } else { x }, y]);
        }
        self.select_update_xyz();
    }

    /// Selects what's nearest to the camera of what the mouse is over.
    fn model_pick_nearest(&mut self, model: &RdyFrame, items: Items) {
        let mut best = None;
        let mut best_depth: f32 = 99999.0;
        for (i, item) in items.each() {
            if !self.select_inlist(i) && !self.model_is_hidden(model, item) {
                let [x, y, z] = self.mem.floats(item);
                let (x, y, depth) = self.render_get_point_xyd(x, y, z);
                let [x, y] = [x - self.input.mouse_x, y - self.input.mouse_y];
                if sqrt(x * x + y * y) < 5.0 && depth < best_depth {
                    best_depth = depth;
                    best = Some((i, item));
                }
            }
        }
        if let Some((i, item)) = best {
            self.select_add(i, item);
        }
    }

    /// Moves what's selected with the mouse, or finishes moving it when the button isn't down anymore.
    fn model_move_selected(&mut self, model: &RdyFrame, tool: u8) {
        let mouse = self.model_mouse_xyz();
        if self.render.select_move_on {
            if let Some(mouse) = mouse {
                self.mem.set_floats(SELECT_OFFSET_XYZ, &mouse);
            }
            self.render_model_move();
            if tool == TOOL_MOVE_JOINT && self.render.select_num > 0 {
                self.render_fix_model_to_bone_length(model.file, model.frame, 9999);
            }
            return;
        }
        if let Some(mouse) = mouse {
            self.mem.set_floats(SELECT_CENTER_XYZ, &mouse);
        }
        self.select_update_xyz();
        if tool < TOOL_PLOP_JOINT {
            for i in 0..self.render.select_num {
                let vertex = self.render.select_list[i as usize];
                self.render_attach_vertex_to_bone(model.file, model.frame, vertex);
                self.render_crunch_vertex(model.file, model.frame, vertex, true, 0);
            }
        } else if !self.input.key_down[SCANCODE_LSHIFT] && !self.input.key_down[SCANCODE_RSHIFT] {
            self.render.select_num = 0;
        }
    }

    /// Selects everything, what isn't selected, or what's connected to it.  The place is where the strips have the
    /// numbers of these items.
    fn model_select_special(&mut self, model: &RdyFrame, items: Items, place: usize) {
        match self.render.selection_close_type {
            BORDER_SPECIAL_SELECT_ALL => {
                for (i, item) in items.each() {
                    if !self.select_inlist(i) && !self.model_is_hidden(model, item) {
                        self.select_add(i, item);
                    }
                }
            }
            BORDER_SPECIAL_SELECT_INVERT => {
                for (i, item) in items.each() {
                    if self.select_inlist(i) {
                        // Items with a NULL data get removed later
                        self.mem.set_u32(SELECT_DATA + self.render.select_index as u32 * 4, NULL);
                    } else if !self.model_is_hidden(model, item) {
                        self.select_add(i, item);
                    }
                }
                let mut i = 0;
                while i < self.render.select_num {
                    if self.mem.u32(SELECT_DATA + i as u32 * 4) == NULL {
                        self.select_remove(i);
                    } else {
                        i += 1;
                    }
                }
            }
            _ => {
                // Flag all of our original vertices
                let num_original = self.render.select_num as usize;
                self.render.select_flag[..num_original].fill(1);
                // Look for any new vertices that are connected to an original vertex by means of a strip
                let strips = self.model_strips(model);
                for (i, item) in items.each() {
                    if self.select_inlist(i) || self.model_is_hidden(model, item) {
                        continue;
                    }
                    let is_connected = strips.iter().any(|(_, strip)| {
                        strip.iter().any(|vertex| vertex[place] == i)
                            && strip.iter().any(|vertex| {
                                self.select_inlist(vertex[place])
                                    && self.render.select_flag[self.render.select_index as usize] != 0
                            })
                    });
                    if is_connected {
                        self.select_add(i, item);
                        self.render.select_flag[self.render.select_num as usize - 1] = 0;
                    }
                }
            }
        }
        self.render.selection_close_type = 0;
    }

    /// Shows the texture vertices over the texture, and lets the mouse select and move them.
    fn model_draw_tex_vertex_mode(&mut self, model: &RdyFrame, texture: u8) {
        display_texture_off();
        for (i, tex_vertex) in model.tex_vertices().each() {
            let [x, y] = self.model_tex_vertex_place(tex_vertex);
            let color = if self.select_inlist(i) { WHITE } else { GREEN };
            self.display_2d_marker(color, x, y, 2.0);
        }

        self.model_use_mouse_on_texture(model);

        // Show all of the texture lines
        self.display_color(GREEN);
        for (_, strip) in self.model_strips(model).iter().filter(|(of, _)| *of == texture as u16) {
            display_start_line_loop();
            for [_, tex_vertex] in strip {
                let [x, y] = self.model_tex_vertex_place(model.tex_vertex_data + *tex_vertex as u32 * 8);
                display_vertex_xyz(x, y, 0.0);
            }
            display_end();
        }
        display_texture_on();
    }

    /// Where a texture vertex is in the window.
    fn model_tex_vertex_place(&self, tex_vertex: Ptr) -> [f32; 2] {
        let scale = self.script.script_window_scale;
        let [x, y]: [f32; 2] = self.mem.floats(tex_vertex);
        [x * scale * 25.0 + self.script.script_window_x, y * scale * 25.0 + self.script.script_window_y]
    }

    /// Selects and moves texture vertices, when the window's border says that the mouse did something.
    fn model_use_mouse_on_texture(&mut self, model: &RdyFrame) {
        let scale = 25.0 * self.script.script_window_scale;
        let mouse = [
            (self.input.mouse_x - self.script.script_window_x) / scale,
            (self.input.mouse_y - self.script.script_window_y) / scale,
        ];
        match self.render.selection_close_type {
            BORDER_SELECT => {
                let [left, top] = self.render.selection_box_tl;
                let [right, bottom] = self.render.selection_box_br;
                for (i, tex_vertex) in model.tex_vertices().each() {
                    let [x, y] = self.model_tex_vertex_place(tex_vertex);
                    if !self.select_inlist(i) && x > left - 1.0 && x < right + 1.0 && y > top - 1.0 && y < bottom + 1.0
                    {
                        self.select_add(i, tex_vertex);
                    }
                }
            }
            BORDER_SPECIAL_SELECT_ALL..=BORDER_SPECIAL_SELECT_CONNECTED => {
                self.model_select_special(model, model.tex_vertices(), 1);
            }
            BORDER_MOVE => {
                if self.render.select_move_on {
                    self.mem.set_floats(SELECT_OFFSET_XYZ, &mouse);
                    self.render_tex_move(true);
                } else {
                    self.mem.set_floats(SELECT_CENTER_XYZ, &mouse);
                    self.select_update_xy();
                }
                self.render.selection_close_type = 0;
            }
            BORDER_CROSS_HAIRS => {
                self.mem.set_floats(SELECT_CENTER_XYZ, &mouse);
                self.render.selection_close_type = 0;
            }
            _ => {}
        }
    }
}
