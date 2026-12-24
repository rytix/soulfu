// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Letters, kanji and lines of text.

use crate::prelude::*;

/// This function draws the specified ascii character at x,y on the screen.  Screen size
/// is assumed to be 400x300.  Note that the proper texture must be picked before calling
/// this function, and the vertex color should be set to white (unless tinting is
/// desired).  Perspective should also be turned off prior to calling, and zbuffering
/// should be turned off too.  Alpha blending should be turned on.  Shading should be
/// turned off (we want 'em flat shaded).  Scale of 10 is normal size.  Texturing should
/// be on too.
pub fn display_font(ascii: u8, x: f32, y: f32, scale: f32) {
    let tx = (ascii & 15) as f32 * 0.0625;
    let ty = (ascii >> 4) as f32 * 0.0625;
    display_start_fan();
    display_texpos_xy(tx, ty);
    display_vertex_xy(x, y);
    display_texpos_xy(tx + 0.0625, ty);
    display_vertex_xy(x + scale, y);
    display_texpos_xy(tx + 0.0625, ty + 0.0625);
    display_vertex_xy(x + scale, y + scale);
    display_texpos_xy(tx, ty + 0.0625);
    display_vertex_xy(x, y + scale);
    display_end();
    // !!!BAD!!!
    // !!!BAD!!!
    // !!!BAD!!!
    // !!!BAD!!!
    // !!!BAD!!!  Should probably inline this in display_string...
    // !!!BAD!!!
    // !!!BAD!!!
    // !!!BAD!!!
    // !!!BAD!!!
}

/// This function works just like display_font(), except this one can skew the fonts...
pub fn display_book_font(ascii: u8, x: f32, y: f32, xtr: f32, ytr: f32, scale: f32) {
    let tx = (ascii & 15) as f32 / 16.0;
    let ty = (ascii >> 4) as f32 / 16.0;
    display_start_fan();
    display_texpos_xy(tx, ty);
    display_vertex_xy(x, y);
    display_texpos_xy(tx + 0.0625, ty);
    display_vertex_xy(xtr, ytr);
    display_texpos_xy(tx + 0.0625, ty + 0.0625);
    display_vertex_xy(xtr, ytr + scale);
    display_texpos_xy(tx, ty + 0.0625);
    display_vertex_xy(x, y + scale);
    display_end();
    // !!!BAD!!!
    // !!!BAD!!!
    // !!!BAD!!!
    // !!!BAD!!!
    // !!!BAD!!!  Must inline this!!!  All of the data is setup already, just stick it in whenever
    // !!!BAD!!!  everything is working perfect...
    // !!!BAD!!!
    // !!!BAD!!!
    // !!!BAD!!!
}

impl Game {
    /// This function draws the specified kanji character at x,y on the screen.  Screen size
    /// is assumed to be 400x300.
    pub fn display_kanji(&self, kanji: u16, x: f32, y: f32, mut scale_x: f32, mut scale_y: f32) {
        scale_x *= 0.003921568627451;
        scale_y *= 0.003921568627451;

        // Do we have the kanji file?
        if self.display.kanji_data != NULL {
            // Make sure the desired character is valid...
            let mut num_kanji = self.mem[self.display.kanji_data] as u16;
            num_kanji <<= 8;
            num_kanji += self.mem[self.display.kanji_data + 1] as u16;
            if kanji < num_kanji {
                display_texture_off();
                let mut data = self.display.kanji_data + 2 + ((kanji as u32) << 2);
                let mut offset = self.mem[data] as u32;
                offset <<= 8;
                data += 1;
                offset += self.mem[data] as u32;
                offset <<= 8;
                data += 1;
                offset += self.mem[data] as u32;
                offset <<= 8;
                data += 1;
                offset += self.mem[data] as u32;
                data = self.display.kanji_data + offset;
                let num_vertex = self.mem[data] as u16;
                data += 1;
                let vertex_data = data;
                data += (num_vertex as u32) << 1;
                let num_triangle = self.mem[data] as u16;
                data += 1;

                for _i in 0..num_triangle {
                    display_start_fan();
                    let mut vertex = self.mem[data] as u16;
                    vertex <<= 1;
                    data += 1;
                    let mut vx = x + self.mem[vertex_data + vertex as u32] as f32 * scale_x;
                    vertex += 1;
                    let mut vy = y + self.mem[vertex_data + vertex as u32] as f32 * scale_y;
                    display_vertex_xy(vx, vy);

                    vertex = self.mem[data] as u16;
                    vertex <<= 1;
                    data += 1;
                    vx = x + self.mem[vertex_data + vertex as u32] as f32 * scale_x;
                    vertex += 1;
                    vy = y + self.mem[vertex_data + vertex as u32] as f32 * scale_y;
                    display_vertex_xy(vx, vy);

                    vertex = self.mem[data] as u16;
                    vertex <<= 1;
                    data += 1;
                    vx = x + self.mem[vertex_data + vertex as u32] as f32 * scale_x;
                    vertex += 1;
                    vy = y + self.mem[vertex_data + vertex as u32] as f32 * scale_y;
                    display_vertex_xy(vx, vy);
                    display_end();
                }

                display_texture_on();
            }
        }
        // !!!BAD!!!
        // !!!BAD!!!
        // !!!BAD!!!
        // !!!BAD!!!
        // !!!BAD!!!  Should probably inline this in display_string...
        // !!!BAD!!!
        // !!!BAD!!!
        // !!!BAD!!!
        // !!!BAD!!!
    }

    /// This function finds the kanji file for us...
    pub fn display_kanji_setup(&mut self) {
        self.display.kanji_data = self.sdf_find_filetype("KANJI", SDF_FILE_IS_DAT);
        if self.display.kanji_data != NULL {
            self.display.kanji_data = self.sdf_index_get_data(self.display.kanji_data);
        }
    }

    /// This function displays a string onscreen at the given location.  All of the notes for
    /// display_font apply here too.
    pub fn display_string(&mut self, ascii_string: impl Text, mut x: f32, y: f32, scale: f32) {
        for c in ascii_string.bytes(&self.mem).to_vec() {
            if c != b' ' {
                display_font(c, x, y, scale);
            }
            x += scale;
        }
    }
}
