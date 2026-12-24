// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The text editor.

use crate::prelude::*;

const EMACS_SIZE: i32 = 2048;
const EMACS_HORIZ_SIZE: i32 = 74;
const EMACS_BAD_SIZE: i32 = 13;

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

/// Where the cursor of the text editor is.  The script keeps it, in a single number.
struct Cursor {
    /// Position in the window
    x: i32,
    y: i32,
    /// What's above and to the left of the window
    scroll_x: i32,
    scroll_y: i32,
    /// Size of the window, in letters
    columns: i32,
    rows: i32,
}

impl Cursor {
    /// How far it can be scrolled with the keys...
    const MAX_SCROLL_Y: i32 = 4095;
    /// ...and by typing
    const MAX_TYPING_SCROLL_Y: i32 = 2047;

    fn from_script(position: i32, columns: i32, rows: i32) -> Self {
        Cursor {
            x: position & 63,
            y: position >> 6 & 63,
            scroll_x: position >> 12 & 255,
            scroll_y: position >> 20 & 4095,
            columns,
            rows,
        }
    }

    fn to_script(&self) -> i32 {
        (self.x & 63) | (self.y & 63) << 6 | (self.scroll_x & 255) << 12 | (self.scroll_y & 4095) << 20
    }

    /// Goes to the line above, if there's one.
    fn up(&mut self) -> bool {
        if self.y > 4 {
            self.y -= 1;
        } else if self.scroll_y > 0 {
            self.scroll_y -= 1;
        } else if self.y > 0 {
            self.y -= 1;
        } else {
            return false;
        }
        true
    }

    fn down(&mut self, max_scroll: i32) {
        if self.y < self.rows - 4 {
            self.y += 1;
        } else if self.scroll_y < max_scroll {
            self.scroll_y += 1;
        } else if self.y < self.rows {
            self.y += 1;
        }
    }

    fn left(&mut self) {
        if self.x > 4 {
            self.x -= 1;
        } else if self.scroll_x > 0 {
            self.scroll_x -= 1;
        } else if self.x > 0 {
            self.x -= 1;
        }
    }

    fn right(&mut self) {
        if self.x < self.columns - 4 {
            self.x += 1;
        } else if self.scroll_x < 255 {
            self.scroll_x += 1;
        } else if self.x < self.columns {
            self.x += 1;
        }
    }

    fn page_up(&mut self) {
        self.scroll_y -= self.rows - 4;
        if self.scroll_y < 0 {
            self.y = 0;
            self.scroll_y = 0;
        }
    }

    fn page_down(&mut self) {
        self.scroll_y = (self.scroll_y + self.rows - 4).min(Self::MAX_SCROLL_Y);
    }

    /// Position in the line of text.
    fn column(&self) -> i32 {
        self.x + self.scroll_x
    }

    fn go_to_column(&mut self, column: i32) {
        self.x = column.min(self.columns - 4);
        self.scroll_x = column - self.x;
    }
}

/// Where the cursor of the text editor is in the text.
struct TextPosition {
    at: Ptr,
    /// How far it is from the end of its line, if it's past that
    spaces: u8,
    /// Length of the line above
    last_line: i32,
}

impl Game {
    /// The window of the text editor:  Draws the text of a file, and changes it with what's typed.
    /// Returns the new position of the cursor.
    pub fn window_emacs(&mut self, x: f32, y: f32, w: i32, h: i32, position: i32, file: Ptr) -> i32 {
        let scale = self.script.script_window_scale;
        let x = x * scale + self.script.script_window_x; // Top left x
        let y = y * scale + self.script.script_window_y; // Top left y
        let mut cursor = Cursor::from_script(position, (w >> 1) + w, (h >> 1) + h);

        // Draw the text editor...
        self.display_emacs(
            x,
            y,
            w,
            h,
            cursor.x as u8,
            cursor.y as u8,
            cursor.scroll_x as u8,
            cursor.scroll_y as u16,
            file,
            scale,
        );

        // Handle cursor clicks
        let (this_object, this_item) = (self.script.current_object_data, self.script.current_object_item);
        let (right, bottom) = (x + scale * w as f32, y + scale * h as f32);
        let (mouse_x, mouse_y) = (self.input.mouse_x, self.input.mouse_y);
        if mouse_x > x && mouse_y > y && mouse_x < right && mouse_y < bottom {
            self.input.mouse_current_object = this_object;
            self.input.mouse_current_item = this_item;
            if self.input.mouse_pressed[BUTTON0]
                && self.input.mouse_last_object == this_object
                && self.input.mouse_last_item == this_item
            {
                // Only allow one input box to take from the keyboard...
                self.input.last_input_object = this_object;
                self.input.last_input_item = this_item;
                self.input.key_buffer_read = 0;
                self.input.key_buffer_write = 0;
                self.input.last_input_cursor_pos = 0;

                // Figure out the new cursor location...
                cursor.x = ((mouse_x - x) / (right - x) * cursor.columns as f32) as i32;
                cursor.y = ((mouse_y - y) / (bottom - y) * cursor.rows as f32) as i32;
                self.promote_current_window();
            }
        }

        // Handle typematic input
        if self.input.last_input_object == this_object && self.input.last_input_item == this_item {
            // Emacs is active...
            self.input.input_active = 3;
            self.emacs_move_cursor(&mut cursor);
            let position = self.emacs_find_position(&cursor, file);
            if self.input.key_pressed[SCANCODE_END] {
                cursor.go_to_column(if position.spaces != 0 {
                    cursor.column() - position.spaces as i32
                } else {
                    cursor.column() + self.mem.strlen(position.at)
                });
                self.script.emacs_buffer_write = 0;
            }
            let key = self.input_read_key_buffer();
            if key != 0 {
                self.emacs_type(key, &mut cursor, position);
            }
        } else {
            // Emacs is not active...
            cursor.x = 63;
            cursor.y = 63;
        }
        self.script.current_object_item += 1;
        cursor.to_script()
    }

    /// Moves the cursor with the arrows and the like.  Lines that are copied after that aren't joined
    /// with the ones that were copied before.
    fn emacs_move_cursor(&mut self, cursor: &mut Cursor) {
        let pressed = |keys: &[usize]| keys.iter().any(|key| self.input.key_pressed[*key]);
        let mut moved = false;
        if pressed(&[SCANCODE_UP, SCANCODE_KP_8]) {
            cursor.up();
            moved = true;
        }
        if pressed(&[SCANCODE_DOWN, SCANCODE_KP_2]) {
            cursor.down(Cursor::MAX_SCROLL_Y);
            moved = true;
        }
        if pressed(&[SCANCODE_LEFT, SCANCODE_KP_4]) {
            cursor.left();
            moved = true;
        }
        if pressed(&[SCANCODE_RIGHT, SCANCODE_KP_6]) {
            cursor.right();
            moved = true;
        }
        if pressed(&[SCANCODE_HOME]) {
            cursor.go_to_column(0);
            moved = true;
        }
        if pressed(&[SCANCODE_PAGEUP]) {
            cursor.page_up();
            moved = true;
        }
        if pressed(&[SCANCODE_PAGEDOWN]) {
            cursor.page_down();
            moved = true;
        }
        if moved {
            self.script.emacs_buffer_write = 0;
        }
    }

    /// Figures out the current cursor position in the data.
    fn emacs_find_position(&self, cursor: &Cursor, file: Ptr) -> TextPosition {
        let mut line = file;
        let mut last_line = 0;
        for _ in 0..cursor.scroll_y + cursor.y {
            if line - file >= TEXT_SIZE as u32 {
                break;
            }
            last_line = self.mem.strlen(line);
            line += last_line as u32 + 1;
        }
        let length = self.mem.strlen(line);
        let spaces = (cursor.column() - length).max(0);
        TextPosition { at: line + (cursor.column() - spaces) as u32, spaces: spaces as u8, last_line }
    }

    /// Fills the space between the end of the line and the cursor, to type there.
    fn emacs_fill_spaces(&mut self, position: &mut TextPosition) {
        self.mem[COLOR_TEMP] = b' ';
        while position.spaces > 0 {
            self.sdf_insert_data(position.at, COLOR_TEMP, 1);
            position.at += 1;
            position.spaces -= 1;
        }
    }

    /// Inserts or deletes data, for a key that was typed.
    fn emacs_type(&mut self, key: u8, cursor: &mut Cursor, mut position: TextPosition) {
        const BACKSPACE: u8 = 8;
        const RETURN: u8 = 13;
        const DELETE: u8 = 127;

        let control = self.input.key_down[SCANCODE_RCTRL] || self.input.key_down[SCANCODE_LCTRL];
        match key {
            BACKSPACE | DELETE => {
                self.script.emacs_buffer_write = 0;
                if key == BACKSPACE {
                    if cursor.column() == 0 {
                        // Go to end of last line...
                        cursor.go_to_column(position.last_line);
                        if !cursor.up() {
                            return; // No data to left
                        }
                    } else {
                        cursor.left();
                    }
                    position.at -= 1;
                }
                if position.spaces == 0 {
                    self.sdf_insert_data(position.at, NULL, -1);
                }
            }
            RETURN => {
                self.script.emacs_buffer_write = 0;
                self.mem[COLOR_TEMP] = 0;
                self.sdf_insert_data(position.at, COLOR_TEMP, 1);
                cursor.go_to_column(0);
                cursor.down(Cursor::MAX_TYPING_SCROLL_Y);
            }
            b'v' if control => {
                self.emacs_paste(position.at);
                for _ in 0..self.script.emacs_return_count {
                    cursor.down(Cursor::MAX_TYPING_SCROLL_Y);
                }
                self.script.emacs_buffer_write = 0;
            }
            b'c' if control => self.emacs_copy(position.at),
            b'x' | b'k' if control => {
                self.emacs_copy(position.at);
                self.emacs_delete(position.at);
            }
            b'b' | b'h' if control => {
                // Comments that are used a lot...
                cursor.down(Cursor::MAX_TYPING_SCROLL_Y);
                self.script.emacs_buffer_write = 0;
                self.emacs_fill_spaces(&mut position);
                if key == b'b' {
                    self.sdf_insert_data(position.at, EMACS_BAD, EMACS_BAD_SIZE);
                } else {
                    self.sdf_insert_data(position.at, EMACS_HORIZ, EMACS_HORIZ_SIZE);
                }
            }
            _ => {
                self.script.emacs_buffer_write = 0;
                self.emacs_fill_spaces(&mut position);
                self.mem[COLOR_TEMP] = key;
                self.sdf_insert_data(position.at, COLOR_TEMP, 1);
                cursor.right();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_keep_the_cursor() {
        for position in [0, 5 | 7 << 6, 63 | 32 << 6 | 200 << 12 | 4095 << 20] {
            assert_eq!(Cursor::from_script(position, 61, 33).to_script(), position);
        }
    }

    #[test]
    fn cursor_scrolls_near_the_edges() {
        let mut cursor = Cursor::from_script(0, 61, 33);
        assert!(!cursor.up(), "there's nothing above the first line");
        for _ in 0..100 {
            cursor.right();
            cursor.down(Cursor::MAX_SCROLL_Y);
        }
        assert_eq!((cursor.column(), cursor.x), (100, 57));
        assert_eq!((cursor.scroll_y + cursor.y, cursor.y), (100, 29));
        for _ in 0..100 {
            cursor.left();
            assert!(cursor.up());
        }
        assert_eq!(cursor.to_script(), 0);

        cursor.go_to_column(70);
        assert_eq!((cursor.x, cursor.scroll_x), (57, 13));
        cursor.go_to_column(3);
        assert_eq!((cursor.x, cursor.scroll_x), (3, 0));
    }
}
