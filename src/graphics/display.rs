// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use super::camera::{Camera, Goal};
use crate::platform::WindowOptions;
use crate::prelude::*;

pub const ZNEAR: f32 = 0.625; // The near frustum plane
pub const FADE_IN: i8 = -4;
pub const FADE_OUT: i8 = 4;
pub const FADE_TYPE_NONE: u8 = 0; // No fade
pub const FADE_TYPE_CIRCLE: u8 = 1; // Circle fade
pub const FADE_TYPE_WARNING: u8 = 2; // Warning flash
pub const FADE_TYPE_FULL: u8 = 3; // Fullscreen fade
pub const CIRCLE_QUARTER: u32 = 8; // Points in a quarter circle
pub const CIRCLE_POINTS: i32 = CIRCLE_QUARTER as i32 * 4; // Number of points in the circle fade effect
pub const CIRCLE_TOTAL_POINTS: i32 = CIRCLE_POINTS + 5; // 4 for corners, 1 redundant
pub const WARNING_SIZE: f32 = 20.0;
pub const ONE_OVER_255: f32 = 0.003921568627450980392156862745098;

/// The progress and animation clocks are independent. Only real loading callbacks
/// can update progress; cooperative work checkpoints may redraw at the same value.
struct StartupAnimation {
    started: std::time::Instant,
    last_frame: std::time::Instant,
    progress: f32,
    frames: usize,
    reports: usize,
}

impl StartupAnimation {
    fn new(now: std::time::Instant, progress: f32) -> Self {
        Self { started: now, last_frame: now, progress, frames: 0, reports: 0 }
    }

    fn report(&mut self, now: std::time::Instant, progress: f32) -> (f32, f32) {
        self.progress = progress;
        self.reports += 1;
        self.frame(now)
    }

    // Decode milestones still report their real progress immediately, but a
    // second report inside one frame need not synchronously present again.
    fn report_if_due(&mut self, now: std::time::Instant, progress: f32) -> Option<(f32, f32)> {
        self.progress = progress;
        self.reports += 1;
        self.refresh(now)
    }

    fn frame(&mut self, now: std::time::Instant) -> (f32, f32) {
        self.last_frame = now;
        self.frames += 1;
        (self.progress, now.saturating_duration_since(self.started).as_secs_f32())
    }

    fn refresh(&mut self, now: std::time::Instant) -> Option<(f32, f32)> {
        (now.saturating_duration_since(self.last_frame).as_millis() >= 16).then(|| self.frame(now))
    }
}

pub struct DisplayState {
    pub kanji_data: Ptr,
    startup_animation: Option<StartupAnimation>,
    /// Center of the circle
    pub fade_x: f32,
    /// Center of the circle
    pub fade_y: f32,
    pub fade_type: u8,
    /// 0 is normal, 255 is fully faded
    pub fade_time: i16,
    /// In or Out
    pub fade_direction: i8,
    pub screen_shake_timer: i16,
    pub screen_shake_amount: f32,
    pub screen_frustum_x: f32,
    pub screen_frustum_y: f32,
    /// Global control for cartoon lines
    pub line_mode: u8,
    /// Movement offsets for camera...
    pub camera_rotation_add_xy: [i32; 2],
    /// The last distance of the camera from the players
    pub camera_distance: f32,
    /// The desired distance of the camera from the players
    pub camera_to_distance: f32,
    /// The side vector of the camera
    pub camera_side_xyz: [f32; 3],
    /// For doin' the view triangle on the automap...
    pub map_side_xy: [f32; 2],
    pub texture_ascii: u32,
    /// Used for drawing joint number particles in modeler...
    pub texture_ascii_ptr: u32,
    pub texture_bookfnt: u32,
    pub texture_bookfnt_pt: u32,
    pub(crate) signage_textures_pt: [[u32; 2]; 9],
    pub texture_paper: [u32; 2],
    pub texture_winalt: u32,
    pub texture_winside: u32,
    pub texture_wincorn: u32,
    pub texture_wintrim: u32,
    pub texture_winmini: u32,
    pub texture_winminy: u32,
    pub texture_winslid: u32,
    pub texture_wininput: u32,
    pub texture_petrify: u32,
    pub texture_armor: u32,
    pub texture_armorst: u32,
    pub texture_automap_stair: u32,
    pub texture_automap_town: u32,
    pub texture_automap_boss: u32,
    pub texture_automap_virtue: u32,
    pub onscreen_draw_count: u16,
    /// The y screen size
    pub screen_y: i32,
    pub virtual_y: f32,
    pub virtual_x: f32,
    /// = FALSE;
    pub drawing_world: bool,
    /// The x screen size
    pub screen_x: i32,
    /// Where the part that's drawn now begins, in pixels.  Only a split screen has more than one, see `split.rs`.
    pub screen_left: i32,
    pub screen_bottom: i32,
    pub screen_sizes_xy: [[u16; 2]; 16],
    /// = FALSE;
    pub fast_and_ugly_active: u8,
    /// = FALSE;
    pub volumetric_shadows_on: bool,
    /// = FALSE;
    pub mip_map_active: u8,
}

impl Default for DisplayState {
    fn default() -> Self {
        Self {
            kanji_data: NULL,
            startup_animation: None,
            fade_x: 0.0,
            fade_y: 0.0,
            fade_type: 0,
            fade_time: 0,
            fade_direction: 0,
            screen_shake_timer: 0,
            screen_shake_amount: 0.0,
            screen_frustum_x: 0.0,
            screen_frustum_y: 0.0,
            line_mode: 0,
            camera_rotation_add_xy: [0, 0],
            camera_distance: 30.0,
            camera_to_distance: 30.0,
            camera_side_xyz: [0.0; 3],
            map_side_xy: [0.0; 2],
            texture_ascii: 0,
            texture_ascii_ptr: 0,
            texture_bookfnt: 0,
            texture_bookfnt_pt: 0,
            signage_textures_pt: [[0; 2]; 9],
            texture_paper: [0, 0],
            texture_winalt: 0,
            texture_winside: 0,
            texture_wincorn: 0,
            texture_wintrim: 0,
            texture_winmini: 0,
            texture_winminy: 0,
            texture_winslid: 0,
            texture_wininput: 0,
            texture_petrify: 0,
            texture_armor: 0,
            texture_armorst: 0,
            texture_automap_stair: 0,
            texture_automap_town: 0,
            texture_automap_boss: 0,
            texture_automap_virtue: 0,
            onscreen_draw_count: 0,
            screen_y: 300,
            virtual_y: 300.0,
            virtual_x: 400.0,
            drawing_world: false,
            screen_x: 400,
            screen_left: 0,
            screen_bottom: 0,
            screen_sizes_xy: [
                [320, 200],
                [320, 240],
                [640, 400],
                [640, 480],
                [800, 600],
                [1024, 768],
                [1280, 720],
                [1280, 1024],
                [1366, 768],
                [1600, 1200],
                [1920, 1080],
                [2560, 1440],
                [3840, 2160],
                [0, 0],
                [0, 0],
                [0, 0],
            ],
            fast_and_ugly_active: 0,
            volumetric_shadows_on: false,
            mip_map_active: 0,
        }
    }
}

pub fn display_zbuffer_write_off() {
    gl::depth_mask(false);
}

pub fn display_stencilbuffer_front() {
    gl::stencil_op(gl::KEEP, gl::KEEP, gl::DECR);
    gl::stencil_func(gl::ALWAYS, 0, 255);
}

pub fn display_viewport(x: i32, y: i32, w: i32, h: i32) {
    gl::viewport(x, y, w, h);
}

pub fn display_zbuffer_on() {
    gl::enable(gl::DEPTH_TEST);
    gl::depth_mask(true);
    gl::depth_func(gl::LEQUAL);
}

pub fn display_blend_light() {
    gl::enable(gl::BLEND);
    gl::blend_func(gl::SRC_ALPHA, gl::ONE);
}

pub fn display_pick_texture(x: u32) {
    gl::bind_texture(gl::TEXTURE_2D, x);
}

pub fn display_vertex_xy(x: f32, y: f32) {
    gl::vertex2f(x, y);
}

pub fn display_texpos_xy(x: f32, y: f32) {
    gl::tex_coord2f(x, y);
}

pub fn display_depth_scene() {
    gl::depth_range(0.5005, 1.0);
}

pub fn display_draw_off() {
    gl::color_mask(false, false, false, false);
}

pub fn display_texture_on() {
    gl::enable(gl::TEXTURE_2D);
}

pub fn display_cull_frontface() {
    gl::enable(gl::CULL_FACE);
    gl::front_face(gl::CCW);
}

pub fn display_stencilbuffer_off() {
    gl::disable(gl::STENCIL_TEST);
}

pub fn display_texture_off() {
    gl::disable(gl::TEXTURE_2D);
}

pub fn display_blend_off() {
    gl::disable(gl::BLEND);
}

pub fn display_paperdoll_off() {
    gl::disable(gl::ALPHA_TEST);
}

pub fn display_shade_off() {
    gl::shade_model(gl::FLAT);
}

pub fn display_cull_off() {
    gl::disable(gl::CULL_FACE);
}

pub fn display_blend_trans() {
    gl::enable(gl::BLEND);
    gl::blend_func(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
}

pub fn display_end() {
    gl::end();
}

pub fn display_stencilbuffer_on() {
    gl::enable(gl::STENCIL_TEST);
    gl::stencil_mask(255);
}

pub fn display_image(tlx: f32, tly: f32, brx: f32, bry: f32, image_number: u32) {
    display_pick_texture(image_number);
    display_start_fan();
    display_texpos_xy(0.0, 0.0);
    display_vertex_xy(tlx, tly);
    display_texpos_xy(1.0, 0.0);
    display_vertex_xy(brx, tly);
    display_texpos_xy(1.0, 1.0);
    display_vertex_xy(brx, bry);
    display_texpos_xy(0.0, 1.0);
    display_vertex_xy(tlx, bry);
    display_end();
}

pub fn display_draw_on() {
    gl::color_mask(true, true, true, true);
}

pub fn display_zbuffer_write_on() {
    gl::depth_mask(true);
}

pub fn display_shade_on() {
    gl::shade_model(gl::SMOOTH);
}

pub fn display_zbuffer_off() {
    gl::disable(gl::DEPTH_TEST);
    gl::depth_mask(false);
}

pub fn display_depth_layer(layer: i32) {
    if !DEVTOOL {
        gl::depth_range((0.5006 - layer as f32 * 0.0002) as f64, 1.0);
    }
}

pub fn display_start_line() {
    gl::begin(gl::LINES);
}

pub fn display_paperdoll_on() {
    gl::enable(gl::ALPHA_TEST);
}

pub fn display_paperdoll_func(alpha: i32) {
    gl::alpha_func(gl::GREATER, alpha as f32 * 0.00390625);
}

pub fn display_stencilbuffer_shadow(bias: i32) {
    gl::stencil_op(gl::KEEP, gl::KEEP, gl::KEEP);
    gl::stencil_func(gl::NOTEQUAL, bias, 255);
}

pub fn display_start_strip() {
    gl::begin(gl::TRIANGLE_STRIP);
}

pub fn display_stencilbuffer_back() {
    gl::stencil_op(gl::KEEP, gl::KEEP, gl::INCR);
    gl::stencil_func(gl::ALWAYS, 0, 255);
}

pub fn display_cull_on() {
    gl::enable(gl::CULL_FACE);
    gl::front_face(gl::CW);
}

pub fn display_vertex_xyz(x: f32, y: f32, z: f32) {
    gl::vertex3f(x, y, z);
}

pub fn display_start_line_loop() {
    gl::begin(gl::LINE_LOOP);
}

pub fn display_start_fan() {
    gl::begin(gl::TRIANGLE_FAN);
}

pub fn display_depth_overlay(depth: f32) {
    gl::depth_range(depth as f64, depth as f64 + 0.5 / MAX_WINDOW as f32 as f64);
}

impl Game {
    pub fn display_handle_resize(&mut self, w: i32, h: i32) {
        gl::resize(w as u32, h as u32);
        self.display.screen_x = w;
        self.display.screen_y = h;
        self.display.virtual_y = 300.0;
        self.display.virtual_x = self.display.screen_x as f32 * self.display.virtual_y / self.display.screen_y as f32;
        self.display_set_lens([self.display.virtual_x / 1000.0, self.display.virtual_y / 1000.0]);
    }

    /// Draws in the current part of the screen, which shows so much to each side.
    pub fn display_set_lens(&mut self, [x, y]: [f32; 2]) {
        display_viewport(
            self.display.screen_left,
            self.display.screen_bottom,
            self.display.screen_x,
            self.display.screen_y,
        );

        // Recalculate projection matrix
        gl::matrix_mode(gl::PROJECTION);
        gl::load_identity();
        (self.display.screen_frustum_x, self.display.screen_frustum_y) = (x, y);
        gl::frustum(-(x as f64), x as f64, -(y as f64), y as f64, ZNEAR as f64, MAX_TERRAIN_DISTANCE as f64);

        // Recalculate window camera matrix
        gl::matrix_mode(gl::MODELVIEW);
        gl::load_identity();
        gl::scalef(1.0, -1.0, 1.0);
        gl::translatef(-2.0 * x, -2.0 * y, -2.0 * ZNEAR);
        gl::scalef(0.004, 0.004, 1.0);
        self.gl_get_matrix(gl::MODELVIEW_MATRIX, WINDOW_CAMERA_MATRIX);
    }

    /// Fills left, top, right and bottom with a color, without a texture.
    pub fn display_rectangle(&mut self, color: [u8; 4], [left, top, right, bottom]: [f32; 4]) {
        self.mem.slice_mut(COLOR_TEMP, 4).copy_from_slice(&color);
        self.display_color_alpha(COLOR_TEMP);
        display_start_fan();
        display_vertex_xy(left, top);
        display_vertex_xy(right, top);
        display_vertex_xy(right, bottom);
        display_vertex_xy(left, bottom);
        display_end();
    }

    /// Sets up the matrices and GL state for a freshly opened window...
    pub fn display_setup_state(&mut self) {
        // Setup the fades...
        for i in 0..CIRCLE_TOTAL_POINTS {
            self.mem.set_f32(CIRCLE_XYZ + i as u32 * 12 + 8, 0.0);
        }
        self.mem.set_f32(CIRCLE_XYZ, 0.0);
        self.mem.set_f32(CIRCLE_XYZ + 4, 0.0);
        self.mem.set_f32(CIRCLE_XYZ + 12, self.display.virtual_x);
        self.mem.set_f32(CIRCLE_XYZ + 12 + 4, 0.0);
        self.mem.set_f32(CIRCLE_XYZ + 24, self.display.virtual_x);
        self.mem.set_f32(CIRCLE_XYZ + 24 + 4, self.display.virtual_y);
        self.mem.set_f32(CIRCLE_XYZ + 36, 0.0);
        self.mem.set_f32(CIRCLE_XYZ + 36 + 4, self.display.virtual_y);

        // Clear the buffers
        self.display_clear_buffers();
        self.display_swap();

        // Make sure the graphics library doesn't try to do its own lighting...
        gl::disable(gl::LIGHTING);

        // Setup our camera's field of view...
        gl::matrix_mode(gl::PROJECTION);
        gl::load_identity();
        self.display.screen_frustum_x = self.display.virtual_x / 1000.0;
        self.display.screen_frustum_y = self.display.virtual_y / 1000.0;
        gl::frustum(
            -(self.display.screen_frustum_x as f64),
            self.display.screen_frustum_x as f64,
            -(self.display.screen_frustum_y as f64),
            self.display.screen_frustum_y as f64,
            ZNEAR as f64,
            MAX_TERRAIN_DISTANCE as f64,
        );

        // Setup the texture matrix...
        gl::matrix_mode(gl::TEXTURE);
        gl::load_identity();

        // Setup our initial camera matrix
        // This fixes rotation so it makes sense...  x,y checkerboard...  z height off ground
        // It also scoots the camera back a tad, so the near clipping plane is where it should be...
        gl::matrix_mode(gl::MODELVIEW);
        gl::load_identity();
        self.gl_get_matrix(gl::MODELVIEW_MATRIX, ROTATE_CAMERA_MATRIX);
        gl::translatef(0.0, 0.0, -(ZNEAR + 1.0));
        gl::rotatef(90.0, 1.0, 0.0, 0.0);
        gl::rotatef(180.0, 0.0, 1.0, 0.0);
        gl::scalef(-1.0, 1.0, 1.0);
        self.gl_get_matrix(gl::MODELVIEW_MATRIX, INITIAL_CAMERA_MATRIX);

        // Setup the window matrix...  Don't worry about projection...  Just turn off z...
        // Top left corner is 0, 0...  Bottom right is 400, 300...
        gl::load_identity();
        gl::scalef(1.0, -1.0, 1.0);
        gl::translatef(-2.0 * self.display.screen_frustum_x, -2.0 * self.display.screen_frustum_y, -2.0 * ZNEAR);
        gl::scalef(0.004, 0.004, 1.0);
        self.gl_get_matrix(gl::MODELVIEW_MATRIX, WINDOW_CAMERA_MATRIX);
        log!("INFO:   ------------------------------------------");

        // Setup the paperdoll stuff...  Draw or don't draw texture elements based on alpha value...  Used for unsorted transparency (trees)...
        display_paperdoll_func(1);
    }

    /// Draws some stuff onscreen so the player doesn't get too impatient waiting for it
    /// to start...  Amount_done ranges from 0.0 (0%) to 1.0 (100%)
    pub fn display_loadin(&mut self, amount_done: f32) {
        let now = std::time::Instant::now();
        let (progress, seconds) = self.display.startup_animation
            .get_or_insert_with(|| StartupAnimation::new(now, amount_done))
            .report(now, amount_done);
        self.draw_loading_frame(progress, seconds);
        if amount_done >= 1.0 {
            if let Some(clock) = self.display.startup_animation.take() {
                log!("INFO:   Startup loading: {} presented frames, {} real progress reports", clock.frames, clock.reports);
            }
        }
    }

    /// Intermediate file-decode callbacks can be numerous. Keep their real
    /// progress, share the existing 16 ms animation cadence, and never wait.
    /// Explicit stage endpoints and recorded playtests use display_loadin.
    pub(crate) fn display_decode_progress(&mut self, amount_done: f32) {
        if playtest::active() || self.display.startup_animation.is_none() {
            self.display_loadin(amount_done);
            return;
        }
        let frame = self.display.startup_animation.as_mut()
            .and_then(|clock| clock.report_if_due(std::time::Instant::now(), amount_done));
        if let Some((progress, seconds)) = frame {
            self.draw_loading_frame(progress, seconds);
        }
    }

    /// Do not add time-dependent frames to recorded playtests or to hot reloads.
    pub(crate) fn startup_animation_live(&self) -> bool {
        self.display.startup_animation.is_some() && !playtest::active()
    }

    /// Give the loading screen a frame at a cooperative work checkpoint without
    /// changing the last real progress value or delaying completion.
    pub(crate) fn startup_refresh(&mut self) {
        if self.startup_animation_live() {
            self.startup_refresh_at(std::time::Instant::now());
        }
    }

    pub(crate) fn startup_refresh_at(&mut self, now: std::time::Instant) -> bool {
        let Some((progress, seconds)) = self.display.startup_animation.as_mut().and_then(|clock| clock.refresh(now)) else {
            return false;
        };
        self.draw_loading_frame(progress, seconds);
        true
    }

    fn draw_loading_frame(&mut self, mut amount_done: f32, seconds: f32) {
        display_blend_off();
        display_shade_off();
        display_zbuffer_off();
        display_cull_on();
        self.display_clear_buffers();
        self.gl_load_matrix(WINDOW_CAMERA_MATRIX);
        if self.draw_animated_startup(amount_done, seconds) {
            self.display_swap();
            display_texture_on();
            return;
        }
        if self.display.texture_ascii != 0 {
            display_blend_trans();
            display_texture_on();
            display_pick_texture(self.display.texture_ascii);
            self.display_color(WHITE);
            let label = self.startup_language_label();
            let x = (self.display.virtual_x - label.len() as f32 * 15.0) * 0.5;
            for (i, glyph) in label.iter().copied().enumerate() {
                display_font(glyph, x + i as f32 * 15.0, 137.5, 15.0);
            }
            display_blend_off();
        } else {
            let x_add: f32 = 15.0;
            let mut x = (self.display.virtual_x - x_add * 7.0) * 0.5;
            for i in 0..7u16 {
                self.display_color(GREY);
                self.display_kanji(i, x - 2.5, 135.0, 30.0, 30.0);
                self.display_color(WHITE);
                self.display_kanji(i, x, 137.5, 25.0, 25.0);
                x += x_add;
            }
        }
        // Draw the amount done bar...
        display_texture_off();
        if amount_done < 0.0 {
            amount_done = 0.0;
        }
        if amount_done > 1.0 {
            amount_done = 1.0;
        }
        amount_done *= self.display.virtual_x - 200.0;
        self.display_color(GREY);
        display_start_fan();
        display_vertex_xy(100.0 - 2.5, 250.0 - 2.5);
        display_vertex_xy(self.display.virtual_x - 100.0 + 2.5, 250.0 - 2.5);
        display_vertex_xy(self.display.virtual_x - 100.0 + 2.5, 275.0 + 2.5);
        display_vertex_xy(100.0 - 2.5, 275.0 + 2.5);
        display_end();
        self.display_color(WHITE);
        display_start_fan();
        display_vertex_xy(100.0, 250.0);
        display_vertex_xy(100.0 + amount_done, 250.0);
        display_vertex_xy(100.0 + amount_done, 275.0);
        display_vertex_xy(100.0, 275.0);
        display_end();
        self.display_swap();
        display_texture_on();
    }

    /// This function begins a new fade
    pub fn display_start_fade(&mut self, type_: u8, direction: i8, x: f32, y: f32, color: Ptr) {
        if type_ != FADE_TYPE_WARNING
            || self.display.fade_type == FADE_TYPE_NONE
            || self.display.fade_type == FADE_TYPE_WARNING
        {
            self.display.fade_type = type_;
            self.display.fade_x = x;
            self.display.fade_y = y;
            self.display.fade_direction = direction;
            self.mem[FADE_COLOR] = self.mem[color];
            self.mem[FADE_COLOR + 1] = self.mem[color + 1];
            self.mem[FADE_COLOR + 2] = self.mem[color + 2];
            self.mem[FADE_COLOR + 3] = 255;
            self.display.fade_time = 0;
            if direction < 0 {
                self.display.fade_time = 255;
            }
        }
    }

    /// This function draws the fade out effect on screen...
    pub fn display_fade(&mut self) {
        if self.display.fade_type != FADE_TYPE_NONE {
            // Change the time
            self.display.fade_time += self.display.fade_direction as i16 * self.engine.main_frame_skip as i16;
            self.display.fade_time = self.display.fade_time.max(0).min(255);

            if self.display.fade_type == FADE_TYPE_CIRCLE {
                // Generate the points...
                let scale_outer = 1.00 * (255 - self.display.fade_time as i32) as f32;
                for i in 0..CIRCLE_POINTS + 1 {
                    // !!!BAD!!!
                    // !!!BAD!!! Sin Cos lookup...
                    // !!!BAD!!!
                    self.mem.set_f32(
                        CIRCLE_XYZ + i as u32 * 12 + 48,
                        scale_outer * f64::sin(i as f64 * (6.2831858 / CIRCLE_POINTS as f64)) as f32
                            + self.display.fade_x,
                    );
                    self.mem.set_f32(
                        CIRCLE_XYZ + i as u32 * 12 + 48 + 4,
                        scale_outer * -f64::cos(i as f64 * (6.2831858 / CIRCLE_POINTS as f64)) as f32
                            + self.display.fade_y,
                    );
                }

                // Draw the main circle
                self.display_color(FADE_COLOR);
                display_shade_off();
                {
                    display_start_fan();
                    self.display_vertex(CIRCLE_XYZ + 12);
                    self.display_vertex(CIRCLE_XYZ + 24);
                    for i in 0..CIRCLE_QUARTER as i32 + 1 {
                        self.display_vertex(CIRCLE_XYZ + (4 + (CIRCLE_QUARTER - i as u32)) * 12);
                    }
                    display_end();
                }
                {
                    display_start_fan();
                    self.display_vertex(CIRCLE_XYZ + 24);
                    self.display_vertex(CIRCLE_XYZ + 36);
                    for i in 0..CIRCLE_QUARTER as i32 + 1 {
                        self.display_vertex(CIRCLE_XYZ + (4 + CIRCLE_QUARTER + (CIRCLE_QUARTER - i as u32)) * 12);
                    }
                    display_end();
                }
                {
                    display_start_fan();
                    self.display_vertex(CIRCLE_XYZ + 36);
                    self.display_vertex(CIRCLE_XYZ);
                    for i in 0..CIRCLE_QUARTER as i32 + 1 {
                        self.display_vertex(CIRCLE_XYZ + (4 + 2 * CIRCLE_QUARTER + (CIRCLE_QUARTER - i as u32)) * 12);
                    }
                    display_end();
                }
                {
                    display_start_fan();
                    self.display_vertex(CIRCLE_XYZ);
                    self.display_vertex(CIRCLE_XYZ + 12);
                    for i in 0..CIRCLE_QUARTER as i32 + 1 {
                        self.display_vertex(CIRCLE_XYZ + (4 + 3 * CIRCLE_QUARTER + (CIRCLE_QUARTER - i as u32)) * 12);
                    }
                    display_end();
                }
            }
            if self.display.fade_type == FADE_TYPE_WARNING {
                // Generate the points...
                self.mem.set_f32(CIRCLE_XYZ + 48, WARNING_SIZE);
                self.mem.set_f32(CIRCLE_XYZ + 48 + 4, WARNING_SIZE);
                self.mem.set_f32(CIRCLE_XYZ + 60, self.display.virtual_x - WARNING_SIZE);
                self.mem.set_f32(CIRCLE_XYZ + 60 + 4, WARNING_SIZE);
                self.mem.set_f32(CIRCLE_XYZ + 72, self.display.virtual_x - WARNING_SIZE);
                self.mem.set_f32(CIRCLE_XYZ + 72 + 4, self.display.virtual_y - WARNING_SIZE);
                self.mem.set_f32(CIRCLE_XYZ + 84, WARNING_SIZE);
                self.mem.set_f32(CIRCLE_XYZ + 84 + 4, self.display.virtual_y - WARNING_SIZE);

                // Draw the effect
                if self.display.fade_time > 30 {
                    self.display.fade_direction = FADE_IN;
                    self.display.fade_time = 30;
                }
                display_blend_trans();
                {
                    display_start_fan();
                    self.mem[FADE_COLOR + 3] = (self.display.fade_time as u8) << 2;
                    self.display_color_alpha(FADE_COLOR);
                    self.display_vertex(CIRCLE_XYZ);
                    self.display_vertex(CIRCLE_XYZ + 12);
                    self.mem[FADE_COLOR + 3] = 0;
                    self.display_color_alpha(FADE_COLOR);
                    self.display_vertex(CIRCLE_XYZ + 60);
                    self.display_vertex(CIRCLE_XYZ + 48);
                    display_end();
                }
                {
                    display_start_fan();
                    self.mem[FADE_COLOR + 3] = (self.display.fade_time as u8) << 2;
                    self.display_color_alpha(FADE_COLOR);
                    self.display_vertex(CIRCLE_XYZ + 12);
                    self.display_vertex(CIRCLE_XYZ + 24);
                    self.mem[FADE_COLOR + 3] = 0;
                    self.display_color_alpha(FADE_COLOR);
                    self.display_vertex(CIRCLE_XYZ + 72);
                    self.display_vertex(CIRCLE_XYZ + 60);
                    display_end();
                }
                {
                    display_start_fan();
                    self.mem[FADE_COLOR + 3] = (self.display.fade_time as u8) << 2;
                    self.display_color_alpha(FADE_COLOR);
                    self.display_vertex(CIRCLE_XYZ + 24);
                    self.display_vertex(CIRCLE_XYZ + 36);
                    self.mem[FADE_COLOR + 3] = 0;
                    self.display_color_alpha(FADE_COLOR);
                    self.display_vertex(CIRCLE_XYZ + 84);
                    self.display_vertex(CIRCLE_XYZ + 72);
                    display_end();
                }
                {
                    display_start_fan();
                    self.mem[FADE_COLOR + 3] = (self.display.fade_time as u8) << 2;
                    self.display_color_alpha(FADE_COLOR);
                    self.display_vertex(CIRCLE_XYZ + 36);
                    self.display_vertex(CIRCLE_XYZ);
                    self.mem[FADE_COLOR + 3] = 0;
                    self.display_color_alpha(FADE_COLOR);
                    self.display_vertex(CIRCLE_XYZ + 48);
                    self.display_vertex(CIRCLE_XYZ + 84);
                    display_end();
                }
            }
            if self.display.fade_type == FADE_TYPE_FULL {
                // Draw the effect
                display_blend_trans();
                display_start_fan();
                self.mem[FADE_COLOR + 3] = self.display.fade_time as u8;
                self.display_color_alpha(FADE_COLOR);
                self.display_vertex(CIRCLE_XYZ);
                self.display_vertex(CIRCLE_XYZ + 12);
                self.display_vertex(CIRCLE_XYZ + 24);
                self.display_vertex(CIRCLE_XYZ + 36);
                display_end();
            }

            if self.display.fade_time == 255 {
                self.display.fade_direction = -self.display.fade_direction;
            }
            if self.display.fade_time == 0 {
                self.display.fade_type = FADE_TYPE_NONE;
            }
        }
    }

    /// The camera that shows everybody together.  Saved games have a part of it.
    pub fn shared_camera(&self) -> Camera {
        Camera {
            turn: [self.mem.u16(CAMERA_ROTATION_XY), self.mem.u16(CAMERA_ROTATION_XY + 2)],
            turn_add: self.display.camera_rotation_add_xy,
            distance: self.display.camera_distance,
            wanted_distance: self.display.camera_to_distance,
            target: self.mem.floats(TARGET_XYZ),
        }
    }

    pub fn set_shared_camera(&mut self, camera: &Camera) {
        self.mem.set_u16(CAMERA_ROTATION_XY, camera.turn[X]);
        self.mem.set_u16(CAMERA_ROTATION_XY + 2, camera.turn[Y]);
        self.display.camera_rotation_add_xy = camera.turn_add;
        self.display.camera_distance = camera.distance;
        self.display.camera_to_distance = camera.wanted_distance;
        self.mem.set_floats(TARGET_XYZ, &camera.target);
        let place = self.tower_camera_place(camera);
        // A fortress wall can be between a near-wall player and the orbiting
        // camera. Keep the requested orbit unchanged and only shorten the
        // rendered view when the native room terrain blocks that sight line.
        let place = if self.room.wizard_camera.is_none() && self.dwarf_camera_active() {
            dwarf_camera_clear(camera.target, place, |x, y| self.room_heightmap_height(self.common.roombuffer, x, y))
        } else {
            place
        };
        self.mem.set_floats(CAMERA_XYZ, &place);
    }

    fn dwarf_camera_active(&mut self) -> bool {
        if self.network_guest_readonly(){return self.network_guest_room_is(b"MINESTN0");}
        let Some(current) = self.map_get(0, MAP_ROOM_CURRENT) else { return false };
        let city = self.sdf_find_filetype("MINESTN0", SDF_FILE_IS_SRF);
        city != NULL && self.map_get(current, MAP_ROOM_SRF) == Some(self.sdf_index_get_data(city) as i32)
    }

    fn tower_camera_place(&mut self, camera: &Camera) -> [f32; 3] {
        let desired = camera.place();
        if let Some(cache) = &mut self.room.wizard_camera {
            cache.clear_cutaway();
        }
        if (self.room.wizard_camera.is_none() && self.room.city_camera.is_none())
            || (!self.engine.play_game_active && !self.network_guest_readonly())
        {
            return desired;
        }
        #[cfg(test)]
        if std::env::var_os("TOWER_CAMERA_BASELINE").is_some() {
            return desired;
        }
        let shown = self.split.shown;
        let mut focus = vec![];
        if self.network_guest_readonly() {
            if let Some(p)=self.network_guest_visual_focus(1){focus.push([p[0],p[1],p[2]+3.2]);focus.push([p[0],p[1],p[2]+1.2]);}
        }
        for i in 0..MAX_LOCAL_PLAYER as usize {
            if self.network_guest_readonly() || shown.is_some_and(|player| player != i) || self.input.player_device_type[i] == 0 {
                continue;
            }
            let slot = self.mem.u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2);
            if slot >= MAX_CHARACTER || self.object.main_character_on[slot as usize] == 0 {
                continue;
            }
            let actor = Character::nth(u32::from(slot));
            if self.mem[actor.hits()] == 0 {
                continue;
            }
            let p = [self.mem.get(actor.x()), self.mem.get(actor.y()), self.mem.get(actor.z())];
            focus.push([p[0], p[1], p[2] + 3.2]);
            focus.push([p[0], p[1], p[2] + 1.2]);
        }
        if focus.is_empty()
            || (self.room.city_camera.is_none() && !focus.iter().any(|p| {
                (p[0] - camera.target[0]).hypot(p[1] - camera.target[1]) < 28.0
                    && (p[2] - camera.target[2]).abs() < 12.0
            }))
        {
            return desired;
        }
        let desired = self.room.city_camera.as_mut().map_or(desired, |cache| {
            cache.resolve_city_orbit(camera.target, desired, &focus, shown.unwrap_or(4))
        });
        // Existing border cutaway still uses its own mask, now evaluated from
        // the corrected camera position; the city buildings themselves stay opaque.
        let Some(cache) = self.room.wizard_camera.as_mut() else { return desired; };
        if cache.uses_cutaway() {
            cache.resolve_cutaway(desired, &focus)
        } else {
            cache.resolve(camera.target, desired, &focus, shown.unwrap_or(4))
        }
    }

    /// Everything after this is drawn from there.
    pub fn display_look_from(&mut self, camera: &Camera) {
        self.set_shared_camera(camera);
        self.display_look_at(CAMERA_XYZ, TARGET_XYZ);
    }

    /// The middle of the local players, and more distance if they're far from each other or if one is riding.
    fn players_goal(&self) -> Option<Goal> {
        let mut players = vec![];
        for i in 0..MAX_LOCAL_PLAYER as usize {
            let character = self.mem.u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2);
            if self.input.player_device_type[i] != 0
                && character < MAX_CHARACTER
                && self.object.main_character_on[character as usize] != 0
            {
                players.push(Character::nth(character as u32));
            }
        }
        if players.is_empty() {
            return None;
        }

        let count = players.len() as f32;
        let mut place = [0.0; 3];
        for ch in &players {
            place[X] += self.mem.get(ch.x());
            place[Y] += self.mem.get(ch.y());
            place[Z] += self.mem.get(ch.z()) + 4.0; // Plus 4 so we center more on character faces...
        }
        let place = place.map(|sum| sum / count);

        let mut extra_distance: f32 = 0.0;
        if players.len() > 1 {
            for ch in &players {
                let [x, y] = [place[X] - self.mem.get(ch.x()), place[Y] - self.mem.get(ch.y())];
                extra_distance += sqrt(x * x + y * y);
            }
            extra_distance /= count;
            extra_distance += (count - 1.0) * 3.0;
        }
        if players.iter().any(|ch| self.mem.get(ch.mount()) < MAX_CHARACTER) {
            extra_distance += 20.0;
        }
        Some(Goal { place, extra_distance })
    }

    /// Moves all cameras.  The weights are for what they looked at before, see [`Camera::follow`].
    pub fn display_camera_position(&mut self, frames: u16, weight: f32, z_weight: f32) {
        let weights = [weight, z_weight];
        let shake = self.screen_shake();
        let mut camera = self.shared_camera();
        let goal = self.players_goal().unwrap_or(Goal { place: camera.target, extra_distance: 0.0 });
        camera.follow(goal, frames, weights);
        if let Some(offset) = shake {
            camera.shake(offset);
        }
        self.set_shared_camera(&camera);
        self.split_follow(frames, weights, shake);
    }

    /// How far the cameras are from where they should be now.
    fn screen_shake(&mut self) -> Option<[f32; 3]> {
        let timer = self.display.screen_shake_timer;
        if timer <= 0 {
            return None;
        }
        self.display.screen_shake_timer -= self.engine.main_frame_skip as i16;
        let modifier = sin((timer as i32 & 3) as f32 * 0.7854);
        Some(std::array::from_fn(|i| {
            let number = (timer as i32 >> 2) as u32 + i as u32;
            let random = self.mem[self.random.random_table + (number & self.random.and_random as u32)];
            (random as i32 - 128) as f32 * self.display.screen_shake_amount * modifier
        }))
    }

    pub fn display_look_at(&mut self, lilcam_xyz: Ptr, liltarg_xyz: Ptr) {
        // Front
        self.gl_load_matrix(INITIAL_CAMERA_MATRIX);
        let mut x = self.mem.f32(lilcam_xyz) - self.mem.f32(liltarg_xyz);
        let mut y = self.mem.f32(lilcam_xyz + 4) - self.mem.f32(liltarg_xyz + 4);
        let z = self.mem.f32(lilcam_xyz + 8) - self.mem.f32(liltarg_xyz + 8);
        let mut distance = sqrt(x * x + y * y + z * z);
        if (distance as f64) < 0.0001 {
            distance = 0.0001;
        }
        self.mem.set_f32(ROTATE_CAMERA_MATRIX + 4, x / distance);
        self.mem.set_f32(ROTATE_CAMERA_MATRIX + 20, y / distance);
        self.mem.set_f32(ROTATE_CAMERA_MATRIX + 36, z / distance);

        // Side
        x = self.mem.f32(ROTATE_CAMERA_MATRIX + 4);
        y = self.mem.f32(ROTATE_CAMERA_MATRIX + 20);
        distance = sqrt(x * x + y * y);
        if (distance as f64) < 0.0001 {
            y = 1.0;
            distance = 1.0;
        }
        self.mem.set_f32(ROTATE_CAMERA_MATRIX, y / distance);
        self.mem.set_f32(ROTATE_CAMERA_MATRIX + 16, -x / distance);
        self.mem.set_f32(ROTATE_CAMERA_MATRIX + 32, 0.0);

        // Up
        self.mem.set_f32(
            ROTATE_CAMERA_MATRIX + 8,
            self.mem.f32(ROTATE_CAMERA_MATRIX + 16) * self.mem.f32(ROTATE_CAMERA_MATRIX + 36),
        );
        self.mem.set_f32(
            ROTATE_CAMERA_MATRIX + 24,
            -self.mem.f32(ROTATE_CAMERA_MATRIX) * self.mem.f32(ROTATE_CAMERA_MATRIX + 36),
        );
        self.mem.set_f32(
            ROTATE_CAMERA_MATRIX + 40,
            self.mem.f32(ROTATE_CAMERA_MATRIX) * self.mem.f32(ROTATE_CAMERA_MATRIX + 20)
                - self.mem.f32(ROTATE_CAMERA_MATRIX + 16) * self.mem.f32(ROTATE_CAMERA_MATRIX + 4),
        );
        self.gl_mult_matrix(ROTATE_CAMERA_MATRIX);
        gl::translatef(-self.mem.f32(lilcam_xyz), -self.mem.f32(lilcam_xyz + 4), -self.mem.f32(lilcam_xyz + 8));

        // Stuff for cartoon lighting
        self.mem.set_f32(ROTATE_ENVIRO_MATRIX, self.mem.f32(ROTATE_CAMERA_MATRIX) * 0.5);
        self.mem.set_f32(ROTATE_ENVIRO_MATRIX + 4, self.mem.f32(ROTATE_CAMERA_MATRIX + 16) * 0.5);
        self.mem.set_f32(ROTATE_ENVIRO_MATRIX + 8, self.mem.f32(ROTATE_CAMERA_MATRIX + 32) * 0.5);
        self.mem.set_f32(ROTATE_ENVIRO_MATRIX + 12, self.mem.f32(ROTATE_CAMERA_MATRIX + 8) * -0.5);
        self.mem.set_f32(ROTATE_ENVIRO_MATRIX + 16, self.mem.f32(ROTATE_CAMERA_MATRIX + 24) * -0.5);
        self.mem.set_f32(ROTATE_ENVIRO_MATRIX + 20, self.mem.f32(ROTATE_CAMERA_MATRIX + 40) * -0.5);

        // Remember where the camera is lookin'
        self.mem.set_f32(CAMERA_FORE_XYZ, -self.mem.f32(ROTATE_CAMERA_MATRIX + 4));
        self.mem.set_f32(CAMERA_FORE_XYZ + 4, -self.mem.f32(ROTATE_CAMERA_MATRIX + 20));
        self.mem.set_f32(CAMERA_FORE_XYZ + 8, -self.mem.f32(ROTATE_CAMERA_MATRIX + 36));
        self.display.camera_side_xyz[X] = self.mem.f32(ROTATE_CAMERA_MATRIX);
        self.display.camera_side_xyz[Y] = self.mem.f32(ROTATE_CAMERA_MATRIX + 16);
        self.display.camera_side_xyz[Z] = self.mem.f32(ROTATE_CAMERA_MATRIX + 32);

        // Figure out the onscreen point matrix...
        self.gl_get_matrix(gl::MODELVIEW_MATRIX, MODELVIEW_MATRIX);
        gl::matrix_mode(gl::PROJECTION);
        gl::push_matrix();
        self.gl_mult_matrix(MODELVIEW_MATRIX);
        self.gl_get_matrix(gl::PROJECTION_MATRIX, ONSCREEN_MATRIX);
        gl::pop_matrix();
        gl::matrix_mode(gl::MODELVIEW);
    }

    pub fn display_color_alpha(&self, ptr: Ptr) {
        self.gl_color4(ptr);
    }

    pub fn display_vertex(&self, ptr: Ptr) {
        self.gl_vertex3(ptr);
    }

    pub fn display_texpos(&self, ptr: Ptr) {
        self.gl_tex_coord2(ptr);
    }

    pub fn display_color(&self, ptr: Ptr) {
        self.gl_color3(ptr);
    }

    pub fn display_clear_buffers(&self) {
        gl::clear_color(
            self.mem[COLOR_TEMP] as f32 * ONE_OVER_255,
            self.mem[COLOR_TEMP + 1] as f32 * ONE_OVER_255,
            self.mem[COLOR_TEMP + 2] as f32 * ONE_OVER_255,
            1.0,
        );
        if self.display.volumetric_shadows_on {
            gl::clear_stencil(8);
            gl::clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT | gl::STENCIL_BUFFER_BIT);
        } else {
            gl::clear(gl::COLOR_BUFFER_BIT | gl::DEPTH_BUFFER_BIT);
        }
    }

    pub fn display_point(&self, ptr: Ptr) {
        self.gl_vertex2(ptr);
    }
}

// ---- drawing functions that take their arguments from memory

impl Game {
    pub fn gl_color3(&self, color: Ptr) {
        gl::color3ub(self.mem[color], self.mem[color + 1], self.mem[color + 2]);
    }

    pub fn gl_color4(&self, color: Ptr) {
        gl::color4ub(self.mem[color], self.mem[color + 1], self.mem[color + 2], self.mem[color + 3]);
    }

    pub fn gl_tex_coord2(&self, xy: Ptr) {
        gl::tex_coord2f(self.mem.f32(xy), self.mem.f32(xy + 4));
    }

    pub fn gl_vertex2(&self, xy: Ptr) {
        gl::vertex2f(self.mem.f32(xy), self.mem.f32(xy + 4));
    }

    pub fn gl_vertex3(&self, xyz: Ptr) {
        gl::vertex3f(self.mem.f32(xyz), self.mem.f32(xyz + 4), self.mem.f32(xyz + 8));
    }

    pub fn gl_load_matrix(&self, matrix: Ptr) {
        gl::load_matrix(&self.mem.floats(matrix));
    }

    pub fn gl_mult_matrix(&self, matrix: Ptr) {
        gl::mult_matrix(&self.mem.floats(matrix));
    }

    pub fn gl_get_matrix(&mut self, name: u32, matrix: Ptr) {
        self.mem.set_floats(matrix, &gl::get_matrix(name));
    }
}

// ---- finding out where points end up onscreen

impl Game {
    /// Projects a point to window coordinates, or gives None if it isn't in view...
    fn display_project(&self, xyz: [f32; 3]) -> Option<[f32; 3]> {
        let transform = |m: [f32; 16], v: [f32; 4]| -> [f32; 4] {
            std::array::from_fn(|i| m[i] * v[0] + m[i + 4] * v[1] + m[i + 8] * v[2] + m[i + 12] * v[3])
        };
        let eye = transform(gl::get_matrix(gl::MODELVIEW_MATRIX), [xyz[0], xyz[1], xyz[2], 1.0]);
        let [x, y, z, w] = transform(gl::get_matrix(gl::PROJECTION_MATRIX), eye);
        if w <= 0.0 || x.abs() > w || y.abs() > w || z.abs() > w {
            return None;
        }
        let view = gl::get_viewport().map(|v| v as f32);
        let depth = gl::get_depth_range();
        Some([
            view[0] + (x / w + 1.0) * view[2] * 0.5,
            view[1] + (y / w + 1.0) * view[3] * 0.5,
            depth[0] + (z / w + 1.0) * (depth[1] - depth[0]) * 0.5,
        ])
    }

    /// This function takes a 3D point and figures out its virtual screen position and depth...
    /// Gives -9999.9 for points that aren't onscreen...
    pub fn render_get_point_xyd(&self, x: f32, y: f32, z: f32) -> (f32, f32, f32) {
        match self.display_project([x, y, z]) {
            Some([x, y, depth]) => (
                (x - self.display.screen_left as f32) * self.display.virtual_x / self.display.screen_x as f32,
                self.display.virtual_y
                    - (y - self.display.screen_bottom as f32) * self.display.virtual_y / self.display.screen_y as f32,
                depth,
            ),
            None => (-9999.9, -9999.9, -9999.9),
        }
    }

    /// Like render_get_point_xyd, without the depth...
    pub fn render_get_point_xy(&self, x: f32, y: f32, z: f32) -> (f32, f32) {
        let (x, y, _) = self.render_get_point_xyd(x, y, z);
        (x, y)
    }
}

// ---- the window

impl Game {
    /// This function opens the window...  Returns FALSE if that's impossible...
    pub fn display_setup(&mut self, size: (u16, u16), full_screen: bool) -> bool {
        log!(
            "INFO:   Trying to turn on the display{}",
            if self.display.volumetric_shadows_on { " with volumetric shadows" } else { "" }
        );
        let options = WindowOptions { width: size.0 as u32, height: size.1 as u32, full_screen };
        let (w, h) = match self.platform.open_window(&options) {
            Ok(size) => size,
            Err(e) => {
                log!("ERROR:  Couldn't open the window...  {e}");
                return false;
            }
        };
        gl::resize(w, h);

        // Remember how big our display is...
        self.display.screen_x = w as i32;
        self.display.screen_y = h as i32;
        self.display.virtual_y = 300.0;
        self.display.virtual_x = self.display.screen_x as f32 * self.display.virtual_y / self.display.screen_y as f32;
        display_viewport(0, 0, self.display.screen_x, self.display.screen_y);

        // Log some information
        log!("INFO:     Resolution    == {w}x{h}");
        self.display_setup_state();
        true
    }

    pub fn display_swap(&mut self) -> bool {
        if playtest::active() {
            self.playtest_frame();
            return false;
        }
        self.platform.swap_buffers()
    }
}

// ---- what the scripts ask for

impl Game {
    /// Shakes the screen, if somebody here is still playin'.  The amount is from 1 to 1000, and a time of
    /// 60 is 1 second...
    pub fn shake_screen(&mut self, amount: i32, time: i32) {
        let is_playing = (0..MAX_LOCAL_PLAYER as usize).any(|i| {
            let character = self.mem.u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2);
            self.input.player_device_type[i] != 0
                && character < MAX_CHARACTER
                && self.object.main_character_on[character as usize] != 0
        });
        let amount = amount as f32 * 0.001;
        if is_playing && (amount >= self.display.screen_shake_amount || self.display.screen_shake_timer < 1) {
            self.display.screen_shake_amount = amount;
            self.display.screen_shake_timer = time as i16;
        }
    }

    /// Starts one of the special screen fades...  255 is a special one for the camera...
    pub fn start_fade_with_color(&mut self, kind: i32, color: i32) {
        let [_, r, g, b] = color.to_be_bytes();
        self.mem.slice_mut(COLOR_TEMP, 4).copy_from_slice(&[r, g, b, 255]);
        if kind == 255 {
            self.display_start_fade(FADE_TYPE_FULL, FADE_OUT * 16, 200.0, 150.0, COLOR_TEMP);
        } else {
            self.display_start_fade(kind as u8, FADE_OUT, 200.0, 150.0, COLOR_TEMP);
        }
    }
}

// Sample the native height map along the camera ray. Do not change the
// stored distance, rotation, room collision, or the view of other rooms.
fn dwarf_camera_clear(target: [f32; 3], camera: [f32; 3], height: impl Fn(f32, f32) -> f32) -> [f32; 3] {
    let ray: [f32; 3] = std::array::from_fn(|i| camera[i] - target[i]);
    let distance = (ray[X] * ray[X] + ray[Y] * ray[Y] + ray[Z] * ray[Z]).sqrt();
    if distance < 4.0 {
        return camera;
    }
    let unit = ray.map(|n| n / distance);
    let mut step = 3.0;
    while step < distance {
        let here: [f32; 3] = std::array::from_fn(|i| target[i] + unit[i] * step);
        if height(here[X], here[Y]) > here[Z] - 0.6 {
            let clear = (step - 1.5).max(2.5);
            return std::array::from_fn(|i| target[i] + unit[i] * clear);
        }
        step += 0.5;
    }
    camera
}

#[cfg(test)]
#[test]
fn dwarf_camera_only_shortens_a_blocked_orbit() {
    let target = [0.0, 0.0, 4.0];
    let camera = [0.0, 30.0, 20.0];
    assert_eq!(dwarf_camera_clear(target, camera, |_, _| 0.0), camera);
    let clipped = dwarf_camera_clear(target, camera, |_, y| if (10.0..12.0).contains(&y) { 18.0 } else { 0.0 });
    assert!(clipped[Y] < 10.0 && clipped[Y] > 7.0, "{clipped:?}");
    assert_eq!(clipped[X], 0.0);
}

#[cfg(test)]
mod startup_clock_tests {
    use super::StartupAnimation;
    use std::time::{Duration, Instant};

    #[test]
    fn native_decode_progress_coalesces_without_waiting_or_losing_real_milestones() {
        let start = Instant::now();
        let mut clock = StartupAnimation::new(start, 0.0);
        assert_eq!(clock.report(start, 0.0), (0.0, 0.0));
        assert!(clock.report_if_due(start + Duration::from_millis(1), 0.01).is_none());
        assert!(clock.report_if_due(start + Duration::from_millis(15), 0.02).is_none());
        assert_eq!(clock.refresh(start + Duration::from_millis(16)), Some((0.02, 0.016)));
        assert!(clock.report_if_due(start + Duration::from_millis(17), 0.03).is_none());
        let (progress, seconds) = clock.report_if_due(start + Duration::from_millis(32), 0.04).unwrap();
        assert_eq!(progress, 0.04);
        assert!((seconds - 0.032).abs() < 0.0001);
        assert_eq!(clock.frames, 3);
        assert_eq!(clock.reports, 5);
        // Final 100% is an explicit stage endpoint, even if only 1 ms elapsed.
        assert_eq!(clock.report(start + Duration::from_millis(33), 1.0).0, 1.0);
        assert_eq!(clock.frames, 4);
    }

    #[test]
    fn startup_keeps_rendering_when_progress_stalls() {
        let start = Instant::now();
        let mut clock = StartupAnimation::new(start, 0.45);
        assert!(clock.refresh(start + Duration::from_millis(15)).is_none());
        for milliseconds in [16, 32, 64, 1000, 1800, 4000, 8000, 9000] {
            let (progress, seconds) = clock.refresh(start + Duration::from_millis(milliseconds)).unwrap();
            assert_eq!(progress, 0.45);
            assert!((seconds - milliseconds as f32 / 1000.0).abs() < 0.0001);
        }
        assert_eq!(clock.report(start + Duration::from_secs(10), 0.90), (0.90, 10.0));
        assert_eq!(clock.refresh(start + Duration::from_secs(11)), Some((0.90, 11.0)));
        assert_eq!(clock.report(start + Duration::from_secs(12), 1.0), (1.0, 12.0));
    }
}
