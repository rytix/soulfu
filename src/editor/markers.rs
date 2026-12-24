// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The marks that the editors draw over models and rooms.

use crate::prelude::*;

impl Game {
    pub fn display_marker(&self, color: Ptr, x: f32, y: f32, z: f32, scale: f32) {
        self.display_color(color);
        display_start_line();
        display_vertex_xyz(x - scale, y, z);
        display_vertex_xyz(x + scale, y, z);

        display_vertex_xyz(x, y - scale, z);
        display_vertex_xyz(x, y + scale, z);

        display_vertex_xyz(x, y, z - scale);
        display_vertex_xyz(x, y, z + scale);
        display_end();
    }

    pub fn display_crosshairs(&self, color: Ptr, x: f32, y: f32, scale: f32) {
        self.display_color(color);
        display_start_line();
        display_vertex_xyz(-scale, y, 0.0);
        display_vertex_xyz(scale, y, 0.0);

        display_vertex_xyz(x, -scale, 0.0);
        display_vertex_xyz(x, scale, 0.0);
        display_end();
    }

    pub fn display_riser_marker(&self, color: Ptr, x: f32, y: f32, z: f32, scale: f32) {
        self.display_color(color);
        display_start_line();
        display_vertex_xyz(x - scale, y, z);
        display_vertex_xyz(x + scale, y, z);

        display_vertex_xyz(x, y - scale, z);
        display_vertex_xyz(x, y + scale, z);

        display_vertex_xyz(x, y, 0.0);
        display_vertex_xyz(x, y, z);
        display_end();
    }

    pub fn display_2d_marker(&self, color: Ptr, x: f32, y: f32, scale: f32) {
        self.display_color(color);
        display_start_line();
        display_vertex_xyz(x - scale, y, 0.0);
        display_vertex_xyz(x + scale, y, 0.0);

        display_vertex_xyz(x, y - scale, 0.0);
        display_vertex_xyz(x, y + scale, 0.0);
        display_end();
    }

    pub fn display_solid_marker(&self, color: Ptr, x: f32, y: f32, z: f32, scale: f32) {
        self.display_color(color);
        display_start_fan();
        display_vertex_xyz(x, y, z - scale);
        display_vertex_xyz(x, y - scale, z);
        display_vertex_xyz(x + scale, y, z);
        display_vertex_xyz(x, y + scale, z);
        display_vertex_xyz(x - scale, y, z);
        display_vertex_xyz(x, y - scale, z);
        display_end();

        display_start_fan();
        display_vertex_xyz(x, y, z + scale);
        display_vertex_xyz(x, y - scale, z);
        display_vertex_xyz(x - scale, y, z);
        display_vertex_xyz(x, y + scale, z);
        display_vertex_xyz(x + scale, y, z);
        display_vertex_xyz(x, y - scale, z);
        display_end();
    }

    /// This function draws a 3D box for debug purposes...
    pub fn render_solid_box(&self, color: Ptr, tlx: f32, tly: f32, tlz: f32, brx: f32, bry: f32, brz: f32) {
        display_texture_off();
        display_blend_off();
        display_shade_off();
        self.display_color(color);

        // Top...
        display_start_fan();
        display_vertex_xyz(tlx, tly, tlz);
        display_vertex_xyz(brx, tly, tlz);
        display_vertex_xyz(brx, bry, tlz);
        display_vertex_xyz(tlx, bry, tlz);
        display_end();

        // Bottom...
        display_start_fan();
        display_vertex_xyz(tlx, tly, brz);
        display_vertex_xyz(tlx, bry, brz);
        display_vertex_xyz(brx, bry, brz);
        display_vertex_xyz(brx, tly, brz);
        display_end();

        // Front...
        display_start_fan();
        display_vertex_xyz(tlx, bry, tlz);
        display_vertex_xyz(brx, bry, tlz);
        display_vertex_xyz(brx, bry, brz);
        display_vertex_xyz(tlx, bry, brz);
        display_end();

        // Back...
        display_start_fan();
        display_vertex_xyz(tlx, tly, tlz);
        display_vertex_xyz(tlx, tly, brz);
        display_vertex_xyz(brx, tly, brz);
        display_vertex_xyz(brx, tly, tlz);
        display_end();

        // Left...
        display_start_fan();
        display_vertex_xyz(tlx, tly, tlz);
        display_vertex_xyz(tlx, bry, tlz);
        display_vertex_xyz(tlx, bry, brz);
        display_vertex_xyz(tlx, tly, brz);
        display_end();

        // Right...
        display_start_fan();
        display_vertex_xyz(brx, tly, tlz);
        display_vertex_xyz(brx, tly, brz);
        display_vertex_xyz(brx, bry, brz);
        display_vertex_xyz(brx, bry, tlz);
        display_end();

        // Draw edge lines...
        self.display_color(WHITE);
        display_start_line();
        display_vertex_xyz(tlx, tly, tlz);
        display_vertex_xyz(brx, tly, tlz);

        display_vertex_xyz(tlx, bry, tlz);
        display_vertex_xyz(brx, bry, tlz);

        display_vertex_xyz(tlx, tly, brz);
        display_vertex_xyz(brx, tly, brz);

        display_vertex_xyz(tlx, bry, brz);
        display_vertex_xyz(brx, bry, brz);

        display_vertex_xyz(tlx, tly, tlz);
        display_vertex_xyz(tlx, bry, tlz);

        display_vertex_xyz(brx, tly, tlz);
        display_vertex_xyz(brx, bry, tlz);

        display_vertex_xyz(tlx, tly, brz);
        display_vertex_xyz(tlx, bry, brz);

        display_vertex_xyz(brx, tly, brz);
        display_vertex_xyz(brx, bry, brz);

        display_vertex_xyz(tlx, tly, tlz);
        display_vertex_xyz(tlx, tly, brz);

        display_vertex_xyz(brx, tly, tlz);
        display_vertex_xyz(brx, tly, brz);

        display_vertex_xyz(tlx, bry, tlz);
        display_vertex_xyz(tlx, bry, brz);

        display_vertex_xyz(brx, bry, tlz);
        display_vertex_xyz(brx, bry, brz);
        display_end();
    }

    /// This function draws a bounding box test thing for the modeler
    pub fn render_bounding_box(&self) {
        self.display_color(WHITE);

        // Small box...
        display_start_line_loop();
        display_vertex_xyz(-1.0, -1.0, 0.0);
        display_vertex_xyz(1.0, -1.0, 0.0);
        display_vertex_xyz(1.0, 1.0, 0.0);
        display_vertex_xyz(-1.0, 1.0, 0.0);
        display_end();

        // Medium box...
        display_start_line_loop();
        display_vertex_xyz(-2.0, -2.0, 0.0);
        display_vertex_xyz(2.0, -2.0, 0.0);
        display_vertex_xyz(2.0, 2.0, 0.0);
        display_vertex_xyz(-2.0, 2.0, 0.0);
        display_end();

        // Large box...
        display_start_line_loop();
        display_vertex_xyz(-3.0, -3.0, 0.0);
        display_vertex_xyz(3.0, -3.0, 0.0);
        display_vertex_xyz(3.0, 3.0, 0.0);
        display_vertex_xyz(-3.0, 3.0, 0.0);
        display_end();
    }

    /// This function draws 3D axis lines
    pub fn render_axis(&self) {
        display_start_line();
        self.display_color(RED);
        display_vertex_xyz(0.0, 0.0, 0.0);
        display_vertex_xyz(1.0, 0.0, 0.0);
        display_end();

        display_start_line();
        self.display_color(GREEN);
        display_vertex_xyz(0.0, 0.0, 0.0);
        display_vertex_xyz(0.0, 1.0, 0.0);
        display_end();

        display_start_line();
        self.display_color(BLUE);
        display_vertex_xyz(0.0, 0.0, 0.0);
        display_vertex_xyz(0.0, 0.0, 1.0);
        display_end();
    }
}
