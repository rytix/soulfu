// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The pieces that windows are made of.

use crate::prelude::*;

impl Game {
    /// This function draws a slider bar at x,y.  W is how long it is (horizontal), or H is
    /// how tall it is (vertical).  Scale of 10.0f is normal.  Position is 0 to 1, and
    /// represents the position of the dinglethorpe
    pub fn display_slider(&self, mut x: f32, mut y: f32, w: u8, h: u8, scale: f32, position: f32) {
        // Error check...
        if w == 0 || h == 0 {
            return;
        }

        display_pick_texture(self.display.texture_winslid);
        let mut scale_x: f32;
        let mut scale_y: f32;
        if h > w {
            // Vertical bar
            let mut offset = 0.28125 * scale;
            let scale_h = scale * h as f32;
            let scale_w = 0.4375 * scale;
            scale_y = 0.35 * scale;
            self.display_color(WHITE);
            display_start_fan();
            display_texpos_xy(0.78125, 0.0);
            display_vertex_xy(x + offset, y + scale_y);
            display_texpos_xy(1.0, 0.0);
            display_vertex_xy(x + offset + scale_w, y + scale_y);
            display_texpos_xy(1.0, h as f32);
            display_vertex_xy(x + offset + scale_w, y + scale_h - scale_y);
            display_texpos_xy(0.78125, h as f32);
            display_vertex_xy(x + offset, y + scale_h - scale_y);
            display_end();

            // Book ends...  Bottom
            offset = 0.09375 * scale;
            scale_x = 0.8125 * scale;
            scale_y = 0.5 * scale;
            display_start_fan();
            display_texpos_xy(0.15625, 0.75);
            display_vertex_xy(x + offset, y + scale_h - scale_y);
            display_texpos_xy(0.5625, 0.75);
            display_vertex_xy(x + offset + scale_x, y + scale_h - scale_y);
            display_texpos_xy(0.5625, 1.0);
            display_vertex_xy(x + offset + scale_x, y + scale_h);
            display_texpos_xy(0.15625, 1.0);
            display_vertex_xy(x + offset, y + scale_h);
            display_end();

            // Book ends...  Top
            display_start_fan();
            display_texpos_xy(0.15625, 1.0);
            display_vertex_xy(x + offset, y);
            display_texpos_xy(0.5625, 1.0);
            display_vertex_xy(x + offset + scale_x, y);
            display_texpos_xy(0.5625, 0.75);
            display_vertex_xy(x + offset + scale_x, y + scale_y);
            display_texpos_xy(0.15625, 0.75);
            display_vertex_xy(x + offset, y + scale_y);
            display_end();

            // Dinglethorpe center position...
            x += scale_y;
            y = y + position * (scale_h - scale) + scale_y;
        } else {
            // Horizontal bar
            let mut offset = 0.28125 * scale;
            let scale_h = 0.4375 * scale;
            let scale_w = scale * w as f32;
            scale_x = 0.35 * scale;
            self.display_color(WHITE);
            display_start_fan();
            display_texpos_xy(0.78125, 0.0);
            display_vertex_xy(x + scale_x, y + scale_h + offset);
            display_texpos_xy(1.0, 0.0);
            display_vertex_xy(x + scale_x, y + offset);
            display_texpos_xy(1.0, w as f32);
            display_vertex_xy(x + scale_w - scale_x, y + offset);
            display_texpos_xy(0.78125, w as f32);
            display_vertex_xy(x + scale_w - scale_x, y + scale_h + offset);
            display_end();

            // Book ends...  Right
            offset = 0.09375 * scale;
            scale_x = 0.5 * scale;
            scale_y = 0.8125 * scale;
            display_start_fan();
            display_texpos_xy(0.15625, 0.75);
            display_vertex_xy(x - scale_x + scale_w, y + offset + scale_y);
            display_texpos_xy(0.5625, 0.75);
            display_vertex_xy(x - scale_x + scale_w, y + offset);
            display_texpos_xy(0.5625, 1.0);
            display_vertex_xy(x + scale_w, y + offset);
            display_texpos_xy(0.15625, 1.0);
            display_vertex_xy(x + scale_w, y + offset + scale_y);
            display_end();

            // Book ends...  Left
            display_start_fan();
            display_texpos_xy(0.15625, 1.0);
            display_vertex_xy(x, y + offset + scale_y);
            display_texpos_xy(0.5625, 1.0);
            display_vertex_xy(x, y + offset);
            display_texpos_xy(0.5625, 0.75);
            display_vertex_xy(x + scale_x, y + offset);
            display_texpos_xy(0.15625, 0.75);
            display_vertex_xy(x + scale_x, y + offset + scale_y);
            display_end();

            // Dinglethorpe center position...
            y += scale_x;
            x = x + position * (scale_w - scale) + scale_x;
        }

        // Draw the dinglethorpe...  Rotate as it moves
        // !!!BAD!!!
        // !!!BAD!!!  Do sin/cos look up
        // !!!BAD!!!
        scale_x = cos(position * 3.1415 * 4.0) * scale;
        scale_y = sin(position * 3.1415 * 4.0) * scale;

        display_start_fan();
        display_texpos_xy(0.03125, 0.03125);
        display_vertex_xy(x - scale_x, y - scale_y);
        display_texpos_xy(0.75, 0.03125);
        display_vertex_xy(x + scale_y, y - scale_x);
        display_texpos_xy(0.75, 0.71875);
        display_vertex_xy(x + scale_x, y + scale_y);
        display_texpos_xy(0.03125, 0.71875);
        display_vertex_xy(x - scale_y, y + scale_x);
        display_end();
    }

    /// This function draws a standard-style window.  The top left of the font area is given
    /// in x,y.  W is the number of fonts that can fit across.  H is the number of fonts that
    /// can fit downwards.  Scale of 10.0 is normal size.  Side_mask tells us which of the 4
    /// sides and 4 corners of the border to draw.  Also tells us which of the 4 fancy
    /// corner trims to draw, and also whether or not to draw the background.  Alpha blend
    /// should be turned on.  Shading should be off (flat).  Perspective and zbuffering
    /// should be off.  W and H should both be positive whole numbers...  Texturing should be
    /// on too.
    pub fn display_window(&self, mut x: f32, mut y: f32, w: f32, h: f32, mut scale: f32, side_mask: u16) {
        // Do some calculations...
        let scale_w = scale * w;
        let scale_h = scale * h;
        let half = scale * 0.5;

        // First draw the background...
        if side_mask & 240 != 0 {
            display_texture_off();
            self.display_color_alpha(BROWN);
            display_start_fan();
            display_vertex_xy(x - half, y - half);
            display_vertex_xy(x + scale_w + half, y - half);
            display_vertex_xy(x + scale_w + half, y + scale_h + half);
            display_vertex_xy(x - half, y + scale_h + half);
            display_end();
            display_texture_on();
        }
        self.display_color(WHITE);

        // Now draw the sides and corners...
        if side_mask & 61440 != 0 {
            display_pick_texture(self.display.texture_winside);
        }

        // Top side...
        if side_mask & 32768 != 0 {
            display_start_fan();
            display_texpos_xy(0.0, 0.0);
            display_vertex_xy(x, y - scale);
            display_texpos_xy(w, 0.0);
            display_vertex_xy(x + scale_w, y - scale);
            display_texpos_xy(w, 1.0);
            display_vertex_xy(x + scale_w, y);
            display_texpos_xy(0.0, 1.0);
            display_vertex_xy(x, y);
            display_end();
        }

        // Right side
        if side_mask & 16384 != 0 {
            display_start_fan();
            display_texpos_xy(0.0, 0.0);
            display_vertex_xy(x + scale_w + scale, y);
            display_texpos_xy(h, 0.0);
            display_vertex_xy(x + scale_w + scale, y + scale_h);
            display_texpos_xy(h, 1.0);
            display_vertex_xy(x + scale_w, y + scale_h);
            display_texpos_xy(0.0, 1.0);
            display_vertex_xy(x + scale_w, y);
            display_end();
        }

        // Bottom side
        if side_mask & 8192 != 0 {
            display_start_fan();
            display_texpos_xy(0.0, 0.0);
            display_vertex_xy(x + scale_w, y + scale_h + scale);
            display_texpos_xy(w, 0.0);
            display_vertex_xy(x, y + scale_h + scale);
            display_texpos_xy(w, 1.0);
            display_vertex_xy(x, y + scale_h);
            display_texpos_xy(0.0, 1.0);
            display_vertex_xy(x + scale_w, y + scale_h);
            display_end();
        }

        // Left side
        if side_mask & 4096 != 0 {
            display_start_fan();
            display_texpos_xy(0.0, 0.0);
            display_vertex_xy(x - scale, y + scale_h);
            display_texpos_xy(h, 0.0);
            display_vertex_xy(x - scale, y);
            display_texpos_xy(h, 1.0);
            display_vertex_xy(x, y);
            display_texpos_xy(0.0, 1.0);
            display_vertex_xy(x, y + scale_h);
            display_end();
        }

        // Now draw the corners...
        if side_mask & 3840 != 0 {
            display_pick_texture(self.display.texture_wincorn);
        }

        // Top left corner
        if side_mask & 2048 != 0 {
            display_start_fan();
            display_texpos_xy(0.0, 0.0);
            display_vertex_xy(x - scale, y - scale);
            display_texpos_xy(1.0, 0.0);
            display_vertex_xy(x, y - scale);
            display_texpos_xy(1.0, 1.0);
            display_vertex_xy(x, y);
            display_texpos_xy(1.0, 0.0);
            display_vertex_xy(x - scale, y);
            display_end();
        }

        // Top right corner
        if side_mask & 1024 != 0 {
            display_start_fan();
            display_texpos_xy(0.0, 0.0);
            display_vertex_xy(x + scale_w + scale, y - scale);
            display_texpos_xy(1.0, 0.0);
            display_vertex_xy(x + scale_w + scale, y);
            display_texpos_xy(1.0, 1.0);
            display_vertex_xy(x + scale_w, y);
            display_texpos_xy(1.0, 0.0);
            display_vertex_xy(x + scale_w, y - scale);
            display_end();
        }

        // Bottom right corner
        if side_mask & 512 != 0 {
            display_start_fan();
            display_texpos_xy(0.0, 0.0);
            display_vertex_xy(x + scale_w + scale, y + scale_h + scale);
            display_texpos_xy(1.0, 0.0);
            display_vertex_xy(x + scale_w, y + scale_h + scale);
            display_texpos_xy(1.0, 1.0);
            display_vertex_xy(x + scale_w, y + scale_h);
            display_texpos_xy(1.0, 0.0);
            display_vertex_xy(x + scale_w + scale, y + scale_h);
            display_end();
        }

        // Bottom left corner
        if side_mask & 256 != 0 {
            display_start_fan();
            display_texpos_xy(0.0, 0.0);
            display_vertex_xy(x - scale, y + scale_h + scale);
            display_texpos_xy(1.0, 0.0);
            display_vertex_xy(x - scale, y + scale_h);
            display_texpos_xy(1.0, 1.0);
            display_vertex_xy(x, y + scale_h);
            display_texpos_xy(1.0, 0.0);
            display_vertex_xy(x, y + scale_h + scale);
            display_end();
        }

        // Now draw the trim...
        if side_mask & 15 != 0 {
            display_pick_texture(self.display.texture_wintrim);
            scale *= 0.115;
        }

        // Top left corner
        if side_mask & 8 != 0 {
            x -= scale;
            y -= scale;
            display_start_fan();
            display_texpos_xy(0.0, 0.0);
            display_vertex_xy(x - half, y - half);
            display_texpos_xy(1.0, 0.0);
            display_vertex_xy(x + half, y - half);
            display_texpos_xy(1.0, 1.0);
            display_vertex_xy(x + half, y + half);
            display_texpos_xy(0.0, 1.0);
            display_vertex_xy(x - half, y + half);
            display_end();
            x += scale;
            y += scale;
        }

        // Top right corner
        if side_mask & 4 != 0 {
            x += scale;
            y -= scale;
            x += scale_w;
            display_start_fan();
            display_texpos_xy(0.0, 0.0);
            display_vertex_xy(x + half, y - half);
            display_texpos_xy(1.0, 0.0);
            display_vertex_xy(x + half, y + half);
            display_texpos_xy(1.0, 1.0);
            display_vertex_xy(x - half, y + half);
            display_texpos_xy(0.0, 1.0);
            display_vertex_xy(x - half, y - half);
            display_end();
            x -= scale_w;
            x -= scale;
            y += scale;
        }

        // Bottom right corner
        if side_mask & 2 != 0 {
            x += scale;
            y += scale;
            y += scale_h;
            x += scale_w;
            display_start_fan();
            display_texpos_xy(0.0, 0.0);
            display_vertex_xy(x + half, y + half);
            display_texpos_xy(1.0, 0.0);
            display_vertex_xy(x - half, y + half);
            display_texpos_xy(1.0, 1.0);
            display_vertex_xy(x - half, y - half);
            display_texpos_xy(0.0, 1.0);
            display_vertex_xy(x + half, y - half);
            display_end();
            x -= scale_w;
            y -= scale_h;
            x -= scale;
            y -= scale;
        }

        // Bottom left corner
        if side_mask & 1 != 0 {
            x -= scale;
            y += scale;
            y += scale_h;
            display_start_fan();
            display_texpos_xy(0.0, 0.0);
            display_vertex_xy(x - half, y + half);
            display_texpos_xy(1.0, 0.0);
            display_vertex_xy(x - half, y - half);
            display_texpos_xy(1.0, 1.0);
            display_vertex_xy(x + half, y - half);
            display_texpos_xy(0.0, 1.0);
            display_vertex_xy(x + half, y + half);
            display_end();
        }
    }

    /// Draws a little box for the mouse text with nice little edges...
    pub fn display_mouse_text_box(&self, tlx: f32, tly: f32, brx: f32, bry: f32, image_number: u32) {
        let xlx = tlx + self.script.script_window_scale * 0.5;
        let xrx = brx - self.script.script_window_scale * 0.5;

        display_pick_texture(image_number);
        display_start_fan();
        display_texpos_xy(0.000, 0.00);
        display_vertex_xy(tlx, tly);
        display_texpos_xy(0.025, 0.00);
        display_vertex_xy(xlx, tly);
        display_texpos_xy(0.025, 1.00);
        display_vertex_xy(xlx, bry);
        display_texpos_xy(0.000, 1.00);
        display_vertex_xy(tlx, bry);
        display_end();
        display_start_fan();
        display_texpos_xy(0.025, 0.00);
        display_vertex_xy(xlx, tly);
        display_texpos_xy(0.975, 0.00);
        display_vertex_xy(xrx, tly);
        display_texpos_xy(0.975, 1.00);
        display_vertex_xy(xrx, bry);
        display_texpos_xy(0.025, 1.00);
        display_vertex_xy(xlx, bry);
        display_end();
        display_start_fan();
        display_texpos_xy(0.975, 0.00);
        display_vertex_xy(xrx, tly);
        display_texpos_xy(1.000, 0.00);
        display_vertex_xy(brx, tly);
        display_texpos_xy(1.000, 1.00);
        display_vertex_xy(brx, bry);
        display_texpos_xy(0.975, 1.00);
        display_vertex_xy(xrx, bry);
        display_end();
    }

    /// This function draws the text of a book...  And the text...
    /// Offsets_xy is an array that controls how the page curves...
    pub fn display_book_page(
        &self,
        mut page_start: Ptr,
        mut x_start: f32,
        mut y_start: f32,
        offsets_xy: Ptr,
        scale: f32,
        mut num_columns: i32,
        num_rows: i32,
        draw_back_page: bool,
        mut page_number: u8,
    ) {
        // Figure out which texture to use for the paper...  Alternate every page
        page_number >>= 1; // Paper pages, not printed sides...
        self.display_color(WHITE);
        display_pick_texture(self.display.texture_paper[(page_number & 1) as usize]);

        // Draw the blank paper...
        let mut x = x_start;
        let mut y = y_start - scale; // Space for page edge...
        let vertical_size = (num_rows + 2) as f32 * scale;
        let mut y_down = y + vertical_size;
        num_columns += 2; // 2 additional columns for gutter and edge...
        let mut tx: f32 = 0.0;
        let ty = 0.9765625 / num_columns as f32;
        for current_column in 0..num_columns {
            let x_right = x + self.mem.f32(offsets_xy + ((current_column as u32) << 1) * 4) * scale;
            let y_right = y + self.mem.f32(offsets_xy + ((current_column as u32) << 1) * 4 + 4) * scale;
            let y_right_down = y_right + vertical_size;
            // Draw the paper...
            if x_right > x {
                if !draw_back_page {
                    display_start_fan();
                    display_texpos_xy(tx, 0.0);
                    display_vertex_xy(x, y);
                    display_texpos_xy(tx + ty, 0.0);
                    display_vertex_xy(x_right, y_right);
                    display_texpos_xy(tx + ty, 1.0);
                    display_vertex_xy(x_right, y_right_down);
                    display_texpos_xy(tx, 1.0);
                    display_vertex_xy(x, y_down);
                    display_end();
                }
            } else {
                if draw_back_page {
                    display_start_fan();
                    display_texpos_xy(tx + ty, 0.0);
                    display_vertex_xy(x_right, y_right);
                    display_texpos_xy(tx, 0.0);
                    display_vertex_xy(x, y);
                    display_texpos_xy(tx, 1.0);
                    display_vertex_xy(x, y_down);
                    display_texpos_xy(tx + ty, 1.0);
                    display_vertex_xy(x_right, y_right_down);
                    display_end();
                }
            }
            x = x_right;
            y = y_right;
            y_down = y_right_down;
            tx += ty;
        }
        num_columns -= 2;

        // Draw the text on the page...
        if page_start != NULL {
            display_pick_texture(self.display.texture_bookfnt);
            if draw_back_page {
                page_start = page_start + num_columns as u32 - 1;
            }
            x_start += self.mem.f32(offsets_xy) * scale; // Skip over the gutter...
            y_start += self.mem.f32(offsets_xy + 4) * scale;
            x = x_start;
            for current_column in 0..num_columns {
                y = y_start;
                let x_right = x + self.mem.f32(offsets_xy + ((current_column as u32) << 1) * 4 + 8) * scale;
                let mut y_right = y + self.mem.f32(offsets_xy + ((current_column as u32) << 1) * 4 + 12) * scale;
                y_start = y_right;
                if x_right > x {
                    if !draw_back_page {
                        // Normal page text...
                        let mut page = page_start + current_column as u32;
                        // Walk down the page vertically writing characters...
                        for _current_row in 0..num_rows {
                            y_down = y + scale;
                            let y_right_down = y_right + scale;
                            if self.mem[page] != b' ' {
                                display_book_font(self.mem[page], x, y, x_right, y_right, scale);
                            }
                            y = y_down;
                            y_right = y_right_down;
                            page += num_columns as u32;
                        }
                    }
                } else {
                    if draw_back_page {
                        // Text for next page...
                        let mut page = page_start - current_column as u32;
                        // Walk down the page vertically writing characters...
                        for _current_row in 0..num_rows {
                            y_down = y + scale;
                            let y_right_down = y_right + scale;
                            if self.mem[page] != b' ' {
                                display_book_font(self.mem[page], x_right, y_right, x, y, scale);
                            }
                            y = y_down;
                            y_right = y_right_down;
                            page += num_columns as u32;
                        }
                    }
                }
                x = x_right;
            }
        }
    }

    /// This function draws a mini list input box.  Options is a string of different choices
    /// for the user to pick from.  X and y are the top left coordinates.  10.0 scale is
    /// normal.  W is the number of characters that can fit in a box (width).  Expansion
    /// ranges from 0 to 255, with 255 being fully expanded, 0 being unhighlighted, 128 being
    /// highlighted.  H is the number of options.
    pub fn display_mini_list(&mut self, mut options: Ptr, x: f32, y: f32, w: u8, h: u8, scale: f32, value: u16) {
        let stack = self.mem.enter();
        let alpha_complex_uv = self.mem.alloca(4); // [u8; 4]

        // Decode the value argument...
        let current_choice = (value >> 8) as u8;
        let expansion = value as u8;

        // Draw the top level choice box...
        display_pick_texture(self.display.texture_winmini);
        let half = scale * 0.5;
        self.mem[alpha_complex_uv] = 255;
        self.mem[alpha_complex_uv + 1] = 255;
        self.mem[alpha_complex_uv + 2] = 255;
        let offset: f32;
        if expansion > 127 {
            // Solid blue box
            offset = 0.5;
            self.mem[alpha_complex_uv + 3] = 255;
        } else {
            // Transparent grey box
            offset = 0.0;
            self.mem[alpha_complex_uv + 3] = expansion + 64;
        }
        let mut scale_w = scale * w as f32;
        self.display_color_alpha(alpha_complex_uv);
        display_start_fan();
        display_texpos_xy(0.0, 0.0 + offset);
        display_vertex_xy(x, y);
        display_texpos_xy(1.0, 0.0 + offset);
        display_vertex_xy(x + scale_w, y);
        display_texpos_xy(1.0, 0.53125 + offset);
        display_vertex_xy(x + scale_w, y + scale);
        display_texpos_xy(0.0, 0.53125 + offset);
        display_vertex_xy(x, y + scale);
        display_end();
        let mut scale_h: f32;
        let mut scale_t: f32;

        // Now draw the expanded list, if the mini list is clicked...
        if expansion > 128 {
            self.mem[alpha_complex_uv] = 128;
            self.mem[alpha_complex_uv + 1] = 128;
            self.mem[alpha_complex_uv + 2] = 128;
            self.mem[alpha_complex_uv + 3] = 230;
            self.display_color_alpha(alpha_complex_uv);
            scale_t = ((expansion as i32 - 128) * h as i32) as f32 * 0.0078125;
            scale_h = scale_t * scale;

            // Top segment, with corners...
            display_start_fan();
            display_texpos_xy(0.0, 0.5);
            display_vertex_xy(x, y + scale);
            display_texpos_xy(1.0, 0.5);
            display_vertex_xy(x + scale_w, y + scale);
            display_texpos_xy(1.0, 0.765625);
            display_vertex_xy(x + scale_w, y + half + scale);
            display_texpos_xy(0.0, 0.765625);
            display_vertex_xy(x, y + half + scale);
            display_end();

            // Bottom segment, with corners...
            display_start_fan();
            display_texpos_xy(0.0, 0.765625);
            display_vertex_xy(x, y + scale + scale_h + half);
            display_texpos_xy(1.0, 0.765625);
            display_vertex_xy(x + scale_w, y + scale + scale_h + half);
            display_texpos_xy(1.0, 1.03125);
            display_vertex_xy(x + scale_w, y + half + scale + scale_h + half);
            display_texpos_xy(0.0, 1.03125);
            display_vertex_xy(x, y + half + scale + scale_h + half);
            display_end();

            // Mid segment...
            display_pick_texture(self.display.texture_winminy);
            display_start_fan();
            display_texpos_xy(0.0, 0.0);
            display_vertex_xy(x, y + half + scale);
            display_texpos_xy(1.0, 0.0);
            display_vertex_xy(x + scale_w, y + half + scale);
            display_texpos_xy(1.0, scale_t);
            display_vertex_xy(x + scale_w, y + scale + scale_h + half);
            display_texpos_xy(0.0, scale_t);
            display_vertex_xy(x, y + scale + scale_h + half);
            display_end();
        }

        // Now draw the text for the list
        display_pick_texture(self.display.texture_ascii);
        scale_h = scale;
        self.display_color(WHITE);
        scale_w = (expansion as i32 - 128) as f32 * 0.0078125;
        scale_t = scale * scale_w;
        scale_w *= half;
        for i in 0..h as i32 {
            let next_option = self.mem.strpbrk(options, ",");
            if next_option != NULL {
                self.mem[next_option] = 0;
            }
            if expansion > 128 {
                self.display_string(options, x + half, y + scale_h + scale_w, scale);
                scale_h += scale_t;
            }
            if i == current_choice as i32 {
                self.display_string(options, x + half, y, scale);
            }
            if next_option != NULL {
                self.mem[next_option] = b',';
            }
            options = next_option + 1;
        }
        self.mem.leave(stack);
    }

    /// This function draws a text input box.  Current_text is the text that has been input
    /// so far.  X and y are the top left coordinates.  10.0 scale is normal.  W is the
    /// number of characters that can fit in a box (width).  Current_position is the spot where
    /// the next letter goes (-1 for not typing).
    pub fn display_input(&mut self, current_text: Ptr, mut x: f32, y: f32, w: i8, scale: f32, current_position: i8) {
        // Draw the top level choice box...
        display_pick_texture(self.display.texture_wininput);
        self.display_color_alpha(WHITER);
        let scale_w = scale * w as f32;
        display_start_fan();
        display_texpos_xy(0.0, 0.0);
        display_vertex_xy(x, y);
        display_texpos_xy(1.0, 0.0);
        display_vertex_xy(x + scale_w, y);
        display_texpos_xy(1.0, 1.0625);
        display_vertex_xy(x + scale_w, y + scale);
        display_texpos_xy(0.0, 1.0625);
        display_vertex_xy(x, y + scale);
        display_end();

        // Then draw the text string...
        x += scale * 0.5;
        display_pick_texture(self.display.texture_ascii);
        self.display_color(WHITE);
        self.display_string(current_text, x, y, scale);

        // Then draw the cursor...
        if current_position >= 0 && current_position < w && self.engine.main_video_frame_skipped >> 3 & 1 != 0 {
            self.display_string("_", x + scale * current_position as f32, y, scale);
        }
    }

    pub fn display_highlight(&self, x: f32, y: f32, xr: f32, yb: f32) {
        display_texture_off();
        self.display_color_alpha(WHITE);
        display_start_fan();
        display_vertex_xy(x, y);
        display_vertex_xy(xr, y);
        display_vertex_xy(xr, yb);
        display_vertex_xy(x, yb);
        display_end();
        display_texture_on();
    }

    /// Tells the player that the game is paused...
    pub fn main_draw_paused(&mut self) {
        let text = match self.engine.user_language {
            1 => "-Pause-",
            2 => "-Pausado-",
            3 => "-Percepito-",
            5 => "-Pauza-",
            _ => "-Paused-",
        };
        self.display_string(text, (self.display.virtual_x - text.len() as f32 * 15.0) / 2.0, 15.0, 15.0);
    }
}
