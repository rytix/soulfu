// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What the model editor's script (`datadir/WMODELER.SRC`) asks for.

use crate::prelude::*;
use crate::script::interpreter::*;

impl Game {
    /// `SystemSet()` for the model editor.  Most of them have the file, the frame and a new value.
    pub fn model_editor_set(&mut self, kind: i32, number: i32, sub_number: i32, value: i32) {
        let (file, frame) = (number as u32, sub_number as u16);
        match kind {
            // View and selection
            SYS_MODELVIEW => self.render.selection_view = value as u8,
            SYS_MODELMOVE => self.render.selection_move = value as u8,
            SYS_MODELSELECT => self.model_select(number, sub_number, value),
            SYS_MODELTRIANGLELINES => self.render.triangle_lines = (self.render.triangle_lines + 1) & 1,
            SYS_MODELHIDE => self.hide_vertices(file, frame, value as u8),
            SYS_MODELANCHOR => self.render.do_anchor_swap = true,
            SYS_MODELMARKFRAME => self.render.render_marked_frame = frame,
            SYS_MODELPLOPATSTRING => self.model_plop_at_string(),
            SYS_BILLBOARDACTIVE => self.render.global_billboard_active = value as u8,

            // Vertices and triangles
            SYS_MODELPLOP => self.model_plop_vertex(file, frame),
            SYS_MODELDELETE => self.model_delete_selected(file, frame),
            SYS_MODELPLOPTRIANGLE => {
                self.render_insert_triangle(file, frame, 1, value as u8);
            }
            SYS_MODELDELETETRIANGLE => {
                self.render_insert_triangle(file, frame, 0, value as u8);
            }
            SYS_MODELCOPYPASTE => {
                if value != 0 {
                    self.render_paste_selected(file, frame, value as u8 - 1);
                } else {
                    self.render_copy_selected(file, frame);
                }
            }
            SYS_MODELWELDVERTICES => self.weld_selected_vertices(file, frame, value as u8),
            SYS_MODELFLIP => self.flip_selected_vertices(file, frame, value as u8),
            SYS_MODELSCALE => {
                // Temporary tools...
                if value == Z as i32 {
                    self.break_anim_joints(file, frame);
                } else if value == X as i32 {
                    self.rotate_selected_vertices(file, frame);
                } else {
                    self.scale_all_joints_and_vertices(file, 1.25);
                }
            }
            SYS_MODELCRUNCH => {
                self.render_crunch_rdy(file);
            }

            // Textures
            SYS_MODELWELDTEXVERTICES => self.weld_selected_tex_vertices(file, frame),
            SYS_MODELTEXSCALE => self.scale_selected_tex_vertices(file, frame, value as u8, 0.984375),
            SYS_MODELDETEXTURE => self.remove_all_tex_vertex(file, frame),
            SYS_MODELTEXFLAGSALPHA => {
                let data = self.get_start_of_triangles(file, frame, (value >> 16) as u8);
                if data != NULL && self.mem[data] != 0 {
                    self.mem[data + 1] = (value >> 8) as u8; // Flags
                    self.mem[data + 2] = value as u8; // Alpha
                }
            }

            // Joints and bones
            SYS_MODELPLOPJOINT => self.model_plop_joint(file, frame, value as u8),
            SYS_MODELDELETEJOINT => {
                self.render_insert_joint(file, frame, NULL, self.render.select_list[0], 0);
            }
            SYS_MODELJOINTSIZE => {
                for i in 0..self.render.select_num as usize {
                    self.render_joint_size(file, frame, self.render.select_list[i], value as u8);
                }
            }
            SYS_MODELPLOPBONE => {
                let [first, second, ..] = self.render.select_list;
                self.render_insert_bone(file, frame, first, second, true, value as u8);
            }
            SYS_MODELDELETEBONE => {
                let [first, second, ..] = self.render.select_list;
                self.render_insert_bone(file, frame, first, second, false, 0);
            }
            SYS_MODELBONEID => {
                let [first, second, ..] = self.render.select_list;
                self.render_bone_id(file, frame, first, second, value as u8);
            }
            SYS_MODELREGENERATE => self.render_generate_bone_normals(file, frame),
            SYS_MODELROTATEBONES => self.render_rotate_bones(file, frame, value as i8, false),
            SYS_MODELUNROTATEBONES => self.render_rotate_bones(file, frame, 0, true),
            SYS_GNOMIFYVECTOR => {
                // Sets the g'nomify working direction between two joints on a model...  value has both joints
                // stacked in it, with the start of the vector in the lower part...
                self.render_gnomify_working_direction(file, frame, value as u16, (value >> 16) as u16);
            }
            SYS_GNOMIFYJOINT => {
                // Moves a joint around by a specified amount...  value has joint number and percentage stacked in it...
                self.render_gnomify_affect_joint(file, frame, value as u16, (value >> 16) as u8);
            }
            SYS_JOINTFROMVERTEX => {
                // Moves a joint to the location of a vertex...  Assumes last joint and last vertex are used...
                self.render_joint_from_vertex_location(file, frame);
            }

            // Frames
            SYS_MODELADDFRAME => {
                self.render_insert_frame(file, frame, value as u8);
                self.ddd_generate_model_action_list(file);
            }
            SYS_MODELCOPYFRAME => self.render_copy_frame(file, frame),
            SYS_MODELCENTER => self.render_center_frame(file, frame, value as u8),
            SYS_MODELINTERPOLATE => {
                if value != 0 {
                    self.render_shadow_reset(file, frame);
                } else {
                    self.render_interpolate(file, frame);
                }
            }
            SYS_MODELFRAMEFLAGS => {
                let data = self.get_start_of_frame(file, frame);
                if data != NULL {
                    self.mem[data + 1] = value as u8;
                }
            }
            SYS_MODELFRAMEACTIONNAME => {
                let data = self.get_start_of_frame(file, frame);
                if data != NULL {
                    self.mem[data] = value as u8;
                    self.ddd_generate_model_action_list(file);
                }
            }
            SYS_MODELADDBASEMODEL => {
                self.render_insert_base_model(file, frame, value as u8);
            }
            SYS_MODELFRAMEBASEMODEL => {
                self.render_change_frame_base_model(file, frame, value as u16);
            }
            SYS_MODELEXTERNALFILENAME => {
                self.render_get_set_external_linkage(file, sub_number as u32);
            }

            // Shadows
            SYS_MODELSHADOWTEXTURE => self.mem[shadow_texture(file, sub_number)] = value as u8,
            SYS_MODELSHADOWALPHA => self.model_set_shadow_alpha(file, frame, value),
            SYS_MODELAUTOSHADOW => self.render_auto_shadow(file, frame, value as u8),
            // Sets the shadow vertex to apply the auto shadow for...  (255 for all)
            SYS_MODELAUTOVERTEX => self.render.global_autoshadow_vertex = value as u8,
            SYS_MODELCHECKHACK if DEVTOOL => self.model_check_hack(),
            _ => {}
        }
    }

    /// `SystemGet()` for the model editor.
    pub fn model_editor_get(&mut self, kind: i32, number: i32, sub_number: i32) -> i32 {
        let (file, frame) = (number as u32, sub_number as u16);
        match kind {
            SYS_MODELSELECT => self.render.select_num as i32,
            SYS_MODELTEXFLAGSALPHA => {
                let data = self.get_start_of_triangles(file, frame, (sub_number >> 16) as u8);
                if data == NULL || self.mem[data] == 0 {
                    return 0;
                }
                let (flags, alpha) = (self.mem[data + 1], self.mem[data + 2]);
                ((flags as i32) << 8) + alpha as i32
            }
            SYS_MODELFRAMEBASEMODEL => self.render_change_frame_base_model(file, frame, 65535) as i32,
            SYS_MODELFRAMEOFFSETX => self.model_frame_offset(file, frame, X),
            SYS_MODELFRAMEOFFSETY => self.model_frame_offset(file, frame, Y),
            SYS_MODELEXTERNALFILENAME => self.render_get_set_external_linkage(file, NULL) as i32,
            SYS_MODELSHADOWTEXTURE => self.mem[shadow_texture(file, sub_number)] as i32,
            SYS_MODELSHADOWALPHA => self.model_shadow_alpha(file, frame),
            SYS_MODELNUMTRIANGLE => {
                let mut count = 0;
                for texture in 0..4 {
                    let data = self.get_start_of_triangles(file, frame, texture);
                    if data != NULL && self.mem[data] != 0 {
                        count += self.mem.u16(data + 3) as i32;
                    }
                }
                count
            }
            SYS_MODELNUMCARTOONLINE => {
                let data = self.get_start_of_triangles(file, frame, 4);
                if data == NULL {
                    return 0;
                }
                self.mem.u16(data) as i32
            }
            SYS_MODELSARELINKABLE => {
                (self.get_number_of_bones(file) == self.get_number_of_bones(sub_number as u32)) as i32
            }
            _ => 1,
        }
    }

    /// Changes what's selected in the model editor.
    fn model_select(&mut self, mode: i32, other: i32, value: i32) {
        match mode {
            SELECT_CONNECTED => self.render.selection_close_type = BORDER_SPECIAL_SELECT_CONNECTED,
            SELECT_INVERT => self.render.selection_close_type = BORDER_SPECIAL_SELECT_INVERT,
            SELECT_SWAP => {
                let selected = self.render.select_num as i32;
                if value < selected && other < selected {
                    self.select_swap(value as usize, other as usize);
                }
            }
            SELECT_REMOVE => self.select_remove(value as u16),
            SELECT_ALL if value != 0 => self.render.selection_close_type = BORDER_SPECIAL_SELECT_ALL,
            SELECT_ALL => self.render.select_num = 0,
            _ => {}
        }
    }

    /// Puts a vertex where the center of the selection is.
    fn model_plop_vertex(&mut self, file: Ptr, frame: u16) {
        if self.input.key_down[SCANCODE_LSHIFT] || self.input.key_down[SCANCODE_RSHIFT] {
            // Snapped to nearest quarter foot plop...
            for at in [SELECT_CENTER_XYZ, SELECT_CENTER_XYZ + 4, SELECT_CENTER_XYZ + 8] {
                self.mem.set_f32(at, (self.mem.f32(at) * 4.0) as i32 as f32 * 0.25);
            }
        }
        self.render_insert_vertex(file, frame, SELECT_CENTER_XYZ, 0, MAX_VERTEX);
    }

    fn model_delete_selected(&mut self, file: Ptr, frame: u16) {
        if self.render.select_num > 0 {
            for vertex in (0..50000).rev() {
                if self.select_inlist(vertex) {
                    self.render_insert_vertex(file, frame, NULL, vertex, MAX_VERTEX);
                }
            }
            self.render.select_num = 0;
        }
    }

    /// Puts a joint where the center of the selection is.  With the X key, there's another one on the
    /// other side.
    fn model_plop_joint(&mut self, file: Ptr, frame: u16, size: u8) {
        self.render_insert_joint(file, frame, SELECT_CENTER_XYZ, 0, size);
        if self.input.key_down[SCANCODE_X] {
            self.mem.set_f32(SELECT_CENTER_XYZ, -self.mem.f32(SELECT_CENTER_XYZ));
            self.render_insert_joint(file, frame, SELECT_CENTER_XYZ, 0, size);
            self.mem.set_f32(SELECT_CENTER_XYZ, -self.mem.f32(SELECT_CENTER_XYZ));
        }
    }

    /// Tells where a vertex would be put.
    fn model_plop_at_string(&mut self) {
        let [x, y, z] = [0, 4, 8].map(|i| self.mem.f32(SELECT_CENTER_XYZ + i));
        self.mem.set_str(DEBUG_STRING, &format!("SPACE=Plop {x:2.2}, {y:2.2}, {z:2.2} SHIFT=Snap"));
    }

    /// How far a frame moves the model, in 1/256 of a foot.
    fn model_frame_offset(&mut self, file: Ptr, frame: u16, axis: usize) -> i32 {
        let data = self.get_start_of_frame(file, frame);
        if data == NULL {
            return 0;
        }
        (self.mem.f32(data + 3 + axis as u32 * 4) * 256.0) as i32
    }

    /// How dark each of the 4 shadows of a frame is, with 4 bits for each one.
    fn model_shadow_alpha(&mut self, file: Ptr, frame: u16) -> i32 {
        let mut data = self.get_start_of_frame_shadows(file, frame);
        if data == NULL {
            return 0;
        }
        let mut alphas = 0;
        for shadow in 0..4 {
            if self.mem[data] != 0 {
                alphas |= ((self.mem[data] >> 4) as i32) << (shadow << 2);
                data += 33;
            } else {
                data += 1;
            }
        }
        alphas
    }

    /// Writes in the log which of the models of the window aren't in the archive.
    fn model_check_hack(&mut self) {
        log!("INFO:   Model Check Hack...");
        for i in 0..15 {
            let slot = self.current_object().model(i).ptr();
            let model = self.model_slot_get_ptr(slot);
            if self.sdf_find_index_by_data(model) == 65535 {
                log!("ERROR:    No match found for RDY slot {} ({:x} == {})", i, slot, model as i32);
            }
        }
    }
}

/// Where the number of the texture of one of the 4 shadows is.
fn shadow_texture(file: Ptr, shadow: i32) -> Ptr {
    file + 6 + (ACTION_MAX << 1) + (shadow as u32 & 3)
}
