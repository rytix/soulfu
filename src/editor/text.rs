// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The text editor.

use crate::prelude::*;

pub const EMACS_SIZE: i32 = 2048;
pub const EMACS_HORIZ_SIZE: i32 = 74;
pub const EMACS_BAD_SIZE: i32 = 13;

impl Game {
    /// Emacs helper...  Copies a line of text into the buffer
    pub fn emacs_copy(&mut self, mut call_address: Ptr) {
        if self.script.emacs_buffer_write == 0 {
            self.script.emacs_buffer_size = 0;
        }
        if self.script.emacs_buffer_write == 0 {
            self.script.emacs_return_count = 0;
        }
        while self.mem[call_address] != 0 && self.script.emacs_buffer_size < EMACS_SIZE {
            self.mem[EMACS_BUFFER + self.script.emacs_buffer_size as u32] = self.mem[call_address];
            call_address += 1;
            self.script.emacs_buffer_size += 1;
        }
        if self.script.emacs_buffer_size < EMACS_SIZE {
            self.mem[EMACS_BUFFER + self.script.emacs_buffer_size as u32] = 0;
            self.script.emacs_buffer_size += 1;
            self.script.emacs_return_count += 1;
        }
        self.script.emacs_buffer_write = self.script.emacs_buffer_size;
    }

    /// Emacs helper...  Deletes a line of text
    pub fn emacs_delete(&mut self, call_address: Ptr) {
        let mut keep_going = true;
        while self.mem[call_address] != 0 && keep_going {
            keep_going = self.sdf_insert_data(call_address, NULL, -1);
        }
        if self.mem[call_address] == 0 && keep_going {
            self.sdf_insert_data(call_address, NULL, -1);
        }
    }

    /// Emacs helper...  Pastes contents of buffer into file
    pub fn emacs_paste(&mut self, call_address: Ptr) {
        if self.script.emacs_buffer_size > 0 {
            self.sdf_insert_data(call_address, EMACS_BUFFER, self.script.emacs_buffer_size);
        }
    }

    /// This function draws an emacs text editor box, with text and cursor.
    /// Must be in DEVTOOL mode...
    pub fn display_emacs(
        &mut self,
        x: f32,
        y: f32,
        mut w: i32,
        mut h: i32,
        curx: u8,
        cury: u8,
        scrollx: u8,
        scrolly: u16,
        mut text: Ptr,
        mut scale: f32,
    ) {
        // Draw the background
        let xr = x + scale * w as f32;
        let mut yb = y + scale * h as f32;
        display_texture_off();
        self.display_color_alpha(DARK_GREEN);
        display_start_fan();
        display_vertex_xy(x, y);
        display_vertex_xy(xr, y);
        display_vertex_xy(xr, yb);
        display_vertex_xy(x, yb);
        display_end();
        display_texture_on();

        // Skip down several rows depending on the scrolly setting...  Make sure we don't run out of data...
        let mut line: i32 = 0;
        let mut read: i32 = 0;
        while line < scrolly as i32 && read < TEXT_SIZE {
            if self.mem[text + read as u32] == 0 {
                line += 1;
            }
            read += 1;
        }

        // Make sure file ends with a 0...
        self.mem[text + 131071] = 0;

        // Print out each line until we're done...
        scale *= 0.66666666;
        w += w >> 1;
        h += h >> 1;
        display_pick_texture(self.display.texture_ascii);
        self.display_color(LIGHT_GREEN);
        text += read as u32;
        line = 0;
        yb = y;
        while line < h && read < TEXT_SIZE {
            let mut length = self.mem.strlen(text);
            if length > scrollx as i32 {
                text += scrollx as u32;
                length -= scrollx as i32;
                if length > w {
                    // Cropped string
                    let letter = self.mem[text + w as u32];
                    self.mem[text + w as u32] = 0;
                    self.display_string(text, x, yb, scale);
                    self.mem[text + w as u32] = letter;
                } else {
                    // Full string
                    self.display_string(text, x, yb, scale);
                }
            }
            length += 1;
            read += length;
            text += length as u32;
            yb += scale;
            line += 1;
        }

        // Then draw the cursor...
        if (curx as i32) < w && (cury as i32) < h && self.engine.main_video_frame_skipped >> 3 & 1 != 0 {
            self.display_string("_", x + scale * curx as f32, y + scale * cury as f32, scale);
        }
    }
}
