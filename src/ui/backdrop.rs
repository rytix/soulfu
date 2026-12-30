// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The picture behind the menus while there's no game.
//!
//! It isn't in a window, so nothing flickers when one menu closes and the next one opens.

use super::startup_art::{atlas_uv, quad};
use crate::prelude::*;

/// The picture is in this many files, `BACKDRP0` to `BACKDRP7`, with the upper half first
const COLUMNS: usize = 4;
const ROWS: usize = 2;
/// How much wider than high it is
const ASPECT: f32 = 5.0 / 3.0;
/// Without the outermost pixels, because they would get the colors of the other side of their file
const EDGES: [f32; 2] = [0.001, 0.999];

/// Where the picture goes on a screen, so that it covers all of it: left, top, width and height.
fn cover(screen_width: f32, screen_height: f32) -> [f32; 4] {
    let height = screen_height.max(screen_width / ASPECT);
    let width = height * ASPECT;
    [(screen_width - width) * 0.5, (screen_height - height) * 0.5, width, height]
}

impl Game {
    pub fn backdrop_draw(&mut self) {
        let main = self.sdf_find_filetype("WMAIN", SDF_FILE_IS_RUN);
        let active = main != NULL
            && self.object.main_window_order[..self.object.main_used_window_count as usize]
                .iter()
                .any(|&n| self.object.main_window_script_start[n as usize] == self.sdf_index_get_data(main));
        let new_art =
            active && (0..8).all(|i| self.sdf_find_filetype(format!("KUR1BG{i}").as_str(), SDF_FILE_IS_RGB) != NULL);
        let phase = (self.engine.main_video_frame_skipped % 500) as f32 * std::f32::consts::TAU / 500.0;
        let [mut left, mut top, mut width, mut height] = cover(self.display.virtual_x, self.display.virtual_y);
        if new_art {
            left -= width * 0.006;
            top -= height * 0.006;
            width *= 1.012;
            height *= 1.012;
            left += phase.sin() * 1.28;
            top += (phase + 0.6).sin() * 0.72;
        }
        let picture_bounds = [left, top, width, height];
        let [width, height] = [width / COLUMNS as f32, height / ROWS as f32];
        self.display_color(WHITE);
        for i in 0..COLUMNS * ROWS {
            let picture = self.sdf_find_filetype(
                format!("{}{i}", if new_art { "KUR1BG" } else { "BACKDRP" }).as_str(),
                SDF_FILE_IS_RGB,
            );
            if picture == NULL {
                continue;
            }
            let picture = self.sdf_index_get_data(picture);
            display_pick_texture(self.mem.u32(picture + 2));
            let x = left + width * (i % COLUMNS) as f32;
            let y = top + height * (i / COLUMNS) as f32;
            display_start_fan();
            for [across, down] in [[0, 0], [1, 0], [1, 1], [0, 1]] {
                display_texpos_xy(EDGES[across], EDGES[down]);
                display_vertex_xy(x + width * across as f32, y + height * down as f32);
            }
            display_end();
        }
        if new_art {
            self.main_menu_ambient(picture_bounds, phase);
            // The native F1 hints must not disappear behind the attribution band.
            self.hints.avoid([0.0, 255.0, self.display.virtual_x, self.display.virtual_y]);
        }
    }

    fn main_menu_ambient(&self, [left, top, width, height]: [f32; 4], phase: f32) {
        let atlas = self.sdf_find_filetype("=KUAIR", SDF_FILE_IS_RGB);
        if atlas == NULL {
            return;
        }
        let tex = self.mem.u32(self.sdf_index_get_data(atlas) + 2);
        if tex == 0 {
            return;
        }
        display_blend_trans();
        display_pick_texture(tex);
        self.display_color(WHITE);
        let frame = (self.engine.main_video_frame_skipped % 500 * 16 * 12 / 1000 % 8) as u16;
        let h = height * 0.094;
        let w = h * 59.0 / 85.0;
        quad([left + width * 0.909 - w * 0.5, top + height * 0.418 - h, w, h], atlas_uv([4 + 63 * frame, 3, 59, 85]));
        let frame = (self.engine.main_video_frame_skipped % 500 * 16 * 8 / 1000 % 8) as u16;
        let w = width * 159.0 / 1619.0;
        let h = height * 79.0 / 971.0;
        quad(
            [left + width * 1228.0 / 1619.0, top + height * 69.0 / 971.0, w, h],
            atlas_uv([4 + (frame % 3) * 168, 266 + (frame / 3) * 80, 162, 76]),
        );
        let swift = (self.engine.main_video_frame_skipped % 500 * 16 * 8 / 1000 % 4) as u16;
        for bird in 0..4 {
            let p = phase + bird as f32 * 1.3;
            let x = left + width * (0.62 + p.sin() * 0.14);
            let y = top + height * (0.15 + (p * 2.0).cos() * 0.035);
            quad([x, y, 10.0, 6.5], atlas_uv([340 + (swift % 2) * 63, 426 + (swift / 2) * 41, 58, 38]));
        }
        gl::color4ub(255, 255, 255, 60);
        for n in 0..3 {
            let p = phase + n as f32 * 2.1;
            quad(
                [left + width * (0.35 + 0.22 * n as f32) + p.sin() * 9.0, top + height * 0.76, 89.0, 19.0],
                atlas_uv([5, 201, 247, 52]),
            );
        }
        self.display_color(WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_covers_screens_of_all_shapes() {
        for screen_width in [300.0, 400.0, 480.0, 500.0, 533.0, 700.0] {
            let [left, top, width, height] = cover(screen_width, 300.0);
            assert!(left <= 0.01 && left + width >= screen_width - 0.01, "{screen_width}");
            assert!(top <= 0.01 && top + height >= 299.99, "{screen_width}");
            assert!((width / height - ASPECT).abs() < 0.001);
        }
        assert_eq!(cover(500.0, 300.0), [0.0, 0.0, 500.0, 300.0]);
    }
}
