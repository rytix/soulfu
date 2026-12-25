// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What the scripts put in the 3D part of a window: models and rooms.

use crate::prelude::*;
use crate::script::interpreter::{MODEL_BASE_FILE, MODEL_LEFT_FILE, MODEL_RIDER_FILE};

const WIN_CAMERA: u8 = 0;
const WIN_TARGET: u8 = 1;
const WIN_LIGHT: u8 = 2;
const WIN_ORTHO: u8 = 3;
const WIN_FRUSTUM: u8 = 4;

impl Game {
    /// Everything after this, until [`Game::window_3d_end`], is drawn in 3D in this part of the window.
    pub fn window_3d_start(&mut self, x: f32, y: f32, w: f32, h: f32) {
        // In 400x300 notation
        let scale = self.script.script_window_scale;
        let (x, y) = self.window_place(x, y);
        let (w, h) = (w * scale, h * scale);

        // Setup default lighting...
        self.render.global_render_light_color_rgb = [255, 255, 255];
        self.render.global_render_light_offset_xy = [0.75, 0.60]; // 0.25f, 0.38f

        // 400x300 notation to true screen coordinates
        let scale_x = self.display.screen_x as f32 / self.display.virtual_x;
        let scale_y = self.display.screen_y as f32 / self.display.virtual_y;
        let (x, w) = (x * scale_x, w * scale_x);
        let (y, h) = (y * scale_y, h * scale_y);

        // Set viewport...  GL Likes lower left corner...  Cartesian coordinates
        let bottom = self.display.screen_y as f32 - y - h;
        let [left, bottom] = [self.display.screen_left + x as i32, self.display.screen_bottom + bottom as i32];
        display_viewport(left, bottom, w as i32, h as i32);
        display_zbuffer_on();

        // Make depth work...
        display_depth_overlay(self.script.window3d_order as f32 * (0.5 / MAX_WINDOW as f32));
    }

    pub fn window_3d_end(&mut self) {
        self.gl_load_matrix(WINDOW_CAMERA_MATRIX);
        let (left, bottom) = (self.display.screen_left, self.display.screen_bottom);
        display_viewport(left, bottom, self.display.screen_x, self.display.screen_y);
        display_zbuffer_off();
        display_depth_scene();
        display_blend_trans();
    }

    /// Places the camera, or what it looks at.  The other kinds are special for modeler...
    pub fn window_3d_position(&mut self, kind: u8, x: f32, y: f32, z: f32) {
        match kind {
            WIN_CAMERA => {
                self.mem.set_floats(WINDOW3D_CAMERA_XYZ, &[x, y, z]);
                self.display_look_at(WINDOW3D_CAMERA_XYZ, WINDOW3D_TARGET_XYZ);
            }
            WIN_TARGET => self.mem.set_floats(WINDOW3D_TARGET_XYZ, &[x, y, z]),
            WIN_LIGHT => {
                // !!!BAD!!!
                // !!!BAD!!!  Does nothing...
                // !!!BAD!!!
            }
            WIN_ORTHO | WIN_FRUSTUM => {
                let (x, y, far) = (x as f64, y as f64, z as f64);
                gl::matrix_mode(gl::PROJECTION);
                gl::load_identity();
                if kind == WIN_ORTHO {
                    gl::ortho(-x, x, -y, y, ZNEAR as f64, far);
                } else {
                    gl::frustum(-x, x, -y, y, ZNEAR as f64, far);
                    self.display.screen_frustum_x = x as f32;
                    self.display.screen_frustum_y = y as f32;
                }
                gl::matrix_mode(gl::MODELVIEW);
            }
            _ if DEVTOOL => gl::scalef(x, y, z),
            _ => {}
        }
    }

    /// Draws one of the models of the current object: the slot is where it is in the data.  The base model
    /// has to be the first, because the rider and the weapons go on its bones.  Returns false if there's no
    /// model.
    pub fn window_3d_model(&mut self, mode: u8, slot: i32, frame: u16, alpha: u8) -> bool {
        let slot_ptr = self.script.current_object_data + slot as u32;
        let rdy = self.model_slot_get_ptr(slot_ptr);
        if rdy == NULL {
            return false;
        }
        let stack = self.mem.enter();
        let textures = self.mem.alloca(20); // [Ptr; 5]
        self.model_slot_resolve_textures(slot_ptr, textures);
        let (mainbuffer, subbuffer) = (self.common.mainbuffer, self.common.subbuffer);
        match mode & 240 {
            WIN_3D_SHADOW => {
                display_blend_trans();
                display_cull_off();
                self.render_rdy_shadow(rdy, frame, 0.0, 0.0, 0.0, mode);
                display_cull_on();
            }
            WIN_3D_MODEL if slot >= MODEL_LEFT_FILE => {
                // Attach to the desired weapon bone...  Uses data in mainbuffer from last base...
                self.reset_script_matrix();
                self.script_matrix_from_bone(1 + ((slot - MODEL_LEFT_FILE) / 24) as u8);
                self.render_generate_model_world_data(rdy, frame, SCRIPT_MATRIX, subbuffer);
                // The next weapon needs the bones of the base model again
                let (num_bone, bone_data) = (self.render.global_num_bone, self.render.global_bone_data);
                self.render_rdy(rdy, frame, mode, textures, alpha, subbuffer, false, 0);
                self.render.global_bone_data = bone_data;
                self.render.global_num_bone = num_bone;
            }
            WIN_3D_MODEL => {
                if slot == MODEL_BASE_FILE || slot == MODEL_RIDER_FILE {
                    self.reset_script_matrix();
                    if slot == MODEL_RIDER_FILE {
                        // Attach to the saddle bone...  Uses data in mainbuffer from last base...
                        self.script_matrix_from_bone(SADDLE_BONE as u8);
                    }
                    // Generate new bone frame in mainbuffer
                    self.render_generate_model_world_data(rdy, frame, SCRIPT_MATRIX, mainbuffer);
                }
                // The others overlap base bones...
                self.render_rdy(rdy, frame, mode, textures, alpha, mainbuffer, false, 0);
            }
            WIN_3D_AXIS => {
                display_texture_off();
                self.render_axis();
                self.render_bounding_box();
                display_texture_on();
            }
            WIN_3D_BONE | WIN_3D_VERTEX | WIN_3D_BONE_UPDATE | WIN_3D_TEXVERTEX | WIN_3D_SKIN_FROM_CAMERA => {
                self.render_rdy(rdy, frame, mode, textures, alpha, NULL, false, 0);
            }
            WIN_3D_MODEL_EDIT => {
                // Generate new bone frame in mainbuffer (so others attach correctly)
                self.reset_script_matrix();
                self.render_generate_model_world_data(rdy, frame, SCRIPT_MATRIX, mainbuffer);
                self.render_rdy(rdy, frame, WIN_3D_MODEL, textures, alpha, NULL, false, 0);
            }
            _ => {}
        }
        self.mem.leave(stack);
        true
    }

    /// No rotation, and in the center.
    fn reset_script_matrix(&mut self) {
        self.mem.set_floats(SCRIPT_MATRIX, &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0]);
    }

    /// Draws a room, for the map and the room editor.  The mode is one of the ROOM_MODE_ things.
    pub fn window_3d_room(&mut self, [x, y, z]: [f32; 3], srf_file: Ptr, color: i32, rotation: u16, mode: i32) {
        self.set_color_temp(color);
        self.mem[COLOR_TEMP + 3] = 255;
        let is_minimap = mode == ROOM_MODE_MINIMAP as i32;
        if is_minimap {
            display_texture_off();
        }
        self.room_draw_srf(x, y, z, srf_file, COLOR_TEMP, rotation, mode as u8);
        if is_minimap {
            display_texture_on();
        }
    }
}
