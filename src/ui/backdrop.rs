// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The picture behind the menus while there's no game.
//!
//! It isn't in a window, so nothing flickers when one menu closes and the next one opens.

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
        let [left, top, width, height] = cover(self.display.virtual_x, self.display.virtual_y);
        let [width, height] = [width / COLUMNS as f32, height / ROWS as f32];
        self.display_color(WHITE);
        for i in 0..COLUMNS * ROWS {
            let picture = self.sdf_find_filetype(format!("BACKDRP{i}").as_str(), SDF_FILE_IS_RGB);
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
