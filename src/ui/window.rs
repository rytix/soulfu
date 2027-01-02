// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What the scripts put in their windows: borders, text, images and everything that can be clicked.
//!
//! Each thing that can be clicked has a number in its window, `current_object_item`, by the order in
//! which the script draws them.  The places and sizes are in letters, and
//! `script_window_x`, `script_window_y` and `script_window_scale` turn them into places on the screen.

use super::focus::Kind;
use super::menu::ListTouch;
use crate::prelude::*;

/// For the alpha of `window_mega_image`: adds the image to what's behind it.
const ALPHA_LIGHT: i32 = 512;
/// In [`PAGE_XY`], the page on the left.  The first one is the page on the right, and the others are
/// between them.
const PAGE_LEFT: u32 = 31;

impl Game {
    /// Turns a place in the current window into a place on the screen.
    pub fn window_place(&self, x: f32, y: f32) -> (f32, f32) {
        let scale = self.script.script_window_scale;
        (x * scale + self.script.script_window_x, y * scale + self.script.script_window_y)
    }

    fn mouse_is_inside(&self, left: f32, top: f32, right: f32, bottom: f32) -> bool {
        let (x, y) = (self.input.mouse_x, self.input.mouse_y);
        !self.input.mouse_is_elsewhere && x > left && y > top && x < right && y < bottom
    }

    /// Whether the mouse was over the current item, the last time that everything was drawn.
    fn mouse_was_on_item(&self) -> bool {
        self.input.mouse_last_object == self.script.current_object_data
            && self.input.mouse_last_item == self.script.current_object_item
    }

    /// Remembers that the mouse is over the current item.
    fn mouse_on_item(&mut self) {
        self.input.mouse_current_object = self.script.current_object_data;
        self.input.mouse_current_item = self.script.current_object_item;
    }

    /// Puts a color, like 0xFF8000, in `COLOR_TEMP`.  It doesn't change the alpha.
    pub fn set_color_temp(&mut self, color: i32) {
        let [_, r, g, b] = color.to_be_bytes();
        self.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[r, g, b]);
    }

    /// Finds the first window of a script, or of a character, or both...  NULL is any script, and
    /// `MAX_CHARACTER` any character.
    pub fn find_window(&self, script: Ptr, character: i32) -> Ptr {
        let used = &self.object.main_window_order[..self.object.main_used_window_count as usize];
        let found = used.iter().find(|&&i| {
            let binding = self.mem.get(Window::nth(i as u32).binding()) as i32;
            (script == NULL || script == self.object.main_window_script_start[i as usize])
                && (character >= MAX_CHARACTER as i32 || character == binding)
        });
        found.map_or(NULL, |&i| Window::nth(i as u32).ptr())
    }

    /// Draws a window border on the screen...  With `border` the players can drag the window by it, or
    /// it's one of the borders of the editors.
    pub fn window_border(&mut self, border: u8, x: f32, y: f32, w: i32, h: i32, side_mask: u16) {
        let win = self.current_window();
        let scale = self.script.script_window_scale;
        let mut x = x * scale + self.mem.get(win.x());
        let mut y = y * scale + self.mem.get(win.y());
        (self.script.script_window_x, self.script.script_window_y) = (x, y);
        let (scale_w, scale_h) = (w as f32 * scale, h as f32 * scale);
        if DEVTOOL {
            self.render.script_window_w = scale_w;
            self.render.script_window_h = scale_h;
        }

        // Allow the players to drag windows around...  Also check if the cursor is inside the window...
        let (last_x, last_y) = (self.input.mouse_last_x, self.input.mouse_last_y);
        if border != 0
            && self.input.mouse_down[BUTTON0] != 0
            && self.input.mouse_last_object == self.script.current_object_data
            && self.input.mouse_last_item == DRAG_ITEM
            && last_x > x - scale
            && last_y > y - scale
            && last_x < x + scale + scale_w
            && last_y < y + scale_h
        {
            if DEVTOOL && border != BORDER_DRAG {
                // Modeler tools...
                self.select_with_mouse(border, w, h);
            } else {
                // Allow dragging
                let (moved_x, moved_y) = (self.input.mouse_x - last_x, self.input.mouse_y - last_y);
                self.mem.set(win.x(), self.mem.get(win.x()) + moved_x);
                self.mem.set(win.y(), self.mem.get(win.y()) + moved_y);
                x += moved_x;
                y += moved_y;
                (self.script.script_window_x, self.script.script_window_y) = (x, y);
                if DEVTOOL {
                    self.render.selection_box_on = false;
                }
            }
        }
        if self.mouse_is_inside(x - scale, y - scale, x + scale + scale_w, y + scale + scale_h) {
            self.input.mouse_current_object = self.script.current_object_data;
            self.input.mouse_current_item = NO_ITEM;
            if self.input.mouse_pressed[BUTTON0] && self.input.mouse_last_object == self.script.current_object_data {
                self.promote_current_window();
            }
            if border != 0 && (self.input.mouse_pressed[BUTTON0] || self.input.mouse_last_item == DRAG_ITEM) {
                self.input.mouse_current_item = DRAG_ITEM;
            }
        }

        // Draw the window
        if side_mask != 0 && self.split.shown.is_none() {
            self.hints.avoid([x - scale, y - scale, x + scale + scale_w, y + scale + scale_h]);
        }
        // Reserved mask keeps the original compact combat HUD box.
        if side_mask == 65504 {
            self.display_window(x, y, w as f32, h as f32, scale, 65520);
        } else if DEVTOOL && border > BORDER_DRAG {
            self.display_window(x, y, w as f32, h as f32, scale, side_mask);
        } else {
            super::theme::panel(x, y, w as f32, h as f32, scale, side_mask);
        }
    }

    /// Draws a string within a window border...
    pub fn window_string(&mut self, color: i32, x: f32, y: f32, text: Ptr) {
        self.set_color_temp(color);
        self.display_color(COLOR_TEMP);
        if color == 0 {
            // Black text should use the book texture...
            display_pick_texture(self.display.texture_bookfnt);
        } else {
            // Normal text
            display_pick_texture(self.display.texture_ascii);
        }
        let (x, y) = self.window_place(x, y);
        self.display_string(text, x, y, self.script.script_window_scale);
    }

    /// Adds a mini list style input within a window border...  The script keeps its state: the selected
    /// option is in the high bits, and the low 8 tell how far it's open.
    pub fn window_mini_list(&mut self, x: f32, y: f32, w: i32, h: i32, state: i32, options: Ptr) -> i32 {
        const HIGHLIGHTED: u8 = 128;
        const OPEN: u8 = 255;
        let mut selected = 0;
        let mut expansion = 0;
        if h > 0 && w > 0 {
            let scale = self.script.script_window_scale;
            let (x, y) = self.window_place(x, y);
            let right = x + w as f32 * scale;
            self.display_mini_list(options, x, y, w as u8, h as u8, scale, state as u16);
            selected = state >> 8;
            expansion = state as u8;

            // Input handling...
            let touch = self.menu_widget(Kind::List, [x, y], [right, y + scale]);
            let picked = self.menu_list(touch, selected, h);
            let was_over = self.mouse_was_on_item() && !touch.is_covered;
            if let ListTouch::Open(option) = picked {
                expansion = expansion.max(HIGHLIGHTED + 1).saturating_add(16);
                if expansion == OPEN {
                    let top = y + (1.5 + option as f32) * scale;
                    self.display_highlight(x, top, right, top + scale);
                }
            } else if let ListTouch::Closed(option) = picked {
                selected = option.unwrap_or(selected);
                expansion = HIGHLIGHTED;
            } else if !was_over {
                // Mouse isn't over button, so make it shrink...  That's done below
            } else if self.input.mouse_pressed[BUTTON0] && expansion <= HIGHLIGHTED {
                expansion = HIGHLIGHTED + 1;
                // Delay window ordering effect until after all windows have been drawn...
                self.promote_current_window();
            } else if expansion <= HIGHLIGHTED {
                // Mouse is over button, so make it highlight...
                expansion = HIGHLIGHTED;
            } else if expansion < 239 {
                // List is expanding
                expansion += 16;
            } else {
                // List is fully expanded...  Check for selection...
                expansion = OPEN;
                let top = y + 1.5 * scale;
                let mut option = 255;
                if self.input.mouse_y > top {
                    option = ((self.input.mouse_y - top) / scale) as i32 as u8 as i32;
                    if option < h {
                        let top = top + scale * option as f32;
                        self.display_highlight(x, top, x + scale * w as f32, top + scale);
                    }
                }
                let pressed = self.input.mouse_pressed[BUTTON0];
                if pressed || self.input.mouse_unpressed[BUTTON0] != 0 {
                    // Did we pick something?
                    if option < h {
                        // Remember the selection, and make it shrink again...
                        self.input.mouse_current_item = self.script.current_object_item;
                        selected = option;
                        expansion = HIGHLIGHTED;
                    } else if pressed {
                        // Make it shrink again...  Unclick doesn't close on main entry...
                        expansion = HIGHLIGHTED;
                    }
                }
            }

            // Is it expanded???
            if expansion > HIGHLIGHTED {
                // Yup...  Need to check even if cursor isn't inside window...
                if self.mouse_is_inside(x, y, right, y + (h + 2) as f32 * scale) {
                    self.mouse_on_item();
                }
            } else if self.input.mouse_current_object == self.script.current_object_data
                && self.mouse_is_inside(x, y, right, y + scale)
            {
                // Nope...  Only check if cursor is inside window...
                self.input.mouse_current_item = self.script.current_object_item;
            }

            // Make the button shrink
            if !was_over && !matches!(picked, ListTouch::Open(_)) {
                expansion = expansion.min(HIGHLIGHTED).saturating_sub(4);
            }
        }
        self.script.current_object_item += 1;
        selected << 8 | expansion as i32
    }

    /// Adds a slider style input within a window border...  Its position goes from 0 to 255.
    pub fn window_slider(&mut self, x: f32, y: f32, w: i32, h: i32, mut position: i32) -> i32 {
        let scale = self.script.script_window_scale;
        let (mut x, mut y) = self.window_place(x, y);
        let area = [x, y, x + w as f32 * scale, y + h as f32 * scale];
        super::theme::slider(x, y, w as u8, h as u8, scale, position as f32 / 255.0);

        // Input handling...  The dinglethorpe moves inside of this
        let horizontal = w > h;
        let (mut right, mut bottom) = (x + scale, y + scale);
        let length = if horizontal { (w - 1) as f32 * scale } else { (h - 1) as f32 * scale };
        if horizontal {
            x += 0.5 * scale;
            right = x + length;
        } else {
            y += 0.5 * scale;
            bottom = y + length;
        }

        let kind = if horizontal { Kind::Slider } else { Kind::Scroll };
        let touch = self.menu_widget(kind, [area[0], area[1]], [area[2], area[3]]);
        position = self.menu_slide(touch, horizontal, position);
        if self.mouse_was_on_item() && !touch.is_covered {
            if self.input.mouse_down[BUTTON0] != 0 {
                self.mouse_on_item();
                let distance = if horizontal { self.input.mouse_x - x } else { self.input.mouse_y - y };
                position = ((distance / length * 255.0) as i32).clamp(0, 255);
            } else {
                self.input.mouse_last_item = NO_ITEM;
            }
        } else if self.mouse_is_inside(x, y, right, bottom) && self.input.mouse_pressed[BUTTON0] && !touch.is_covered {
            self.mouse_on_item();
            // Delay window ordering effect until after all windows have been drawn...
            self.promote_current_window();
        }

        self.script.current_object_item += 1;
        position
    }

    /// Draws an image that can be clicked...  Can pass NULL instead of a filename to act as a hotspot,
    /// and 1 to draw a kanji: then the state is its number.  The script keeps the state: it's 255 after
    /// a click, and up to 50 it's how long the mouse has been there.
    pub fn window_image(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        image: Ptr,
        mut alt_text: Ptr,
        mut state: i32,
    ) -> i32 {
        let scale = self.script.script_window_scale;
        let (x, y) = self.window_place(x, y);
        let (right, bottom) = (scale * w + x, scale * h + y);
        match image {
            NULL => {}
            1 => {
                // Kanji image...
                self.display_color(if alt_text != NULL { BLACK } else { WHITE });
                self.display_kanji(state as u16, x, y, right - x, bottom - y);
                state = 0;
                alt_text = NULL;
            }
            _ => {
                // Normal image...
                self.display_color(WHITE);
                display_image(x, y, right, bottom, self.mem.u32(image + 2));
            }
        }

        // Check mouse over...
        let touch = self.menu_widget(Kind::Button, [x, y], [right, bottom]);
        let mut is_pressed = self.menu_confirm(touch);
        let mut was_over = touch.is_focused;
        if self.mouse_is_inside(x, y, right, bottom) && !touch.is_covered {
            self.mouse_on_item();
            if self.mouse_was_on_item() {
                was_over = true;
                is_pressed |= self.input.mouse_pressed[BUTTON0];
            }
        }
        if was_over {
            // Cap the alt text timer at 50...
            if state < 50 {
                state = (state + ((self.engine.main_frame_skip as i32) << 1)).min(50);
            }

            // Draw the alternate text...  Allow scripts to use NULL for alt text...
            if state >= 50 && alt_text != NULL {
                // Display it later...  With cursor drawings...
                self.mem.strcpy(MOUSE_TEXT, alt_text);
            }

            // Handle clicks...
            if is_pressed {
                state = 255;
                // Delay window ordering effect until after all windows have been drawn...
                self.promote_current_window();
            }
        } else if state > 250 {
            // Kill alt text timer if there aren't any mice over it...
            state -= 1;
        } else {
            state = 0;
        }

        self.script.current_object_item += 1;
        state
    }

    /// Draws the top 2/3 pages of a book and the associated text...  The size of the file must be
    /// w*h*pages.  The low 5 bits of `turn` tell how far the page is turned, and the others are the
    /// number of the sheet of paper.
    pub fn window_book(&mut self, x: f32, y: f32, w: i32, h: i32, num_pages: i32, turn: i32, file: Ptr) {
        let (x, y) = self.window_place(x, y);
        let scale = self.script.script_window_scale * 0.75;
        // A parallel byte mask distinguishes translated accented text from legacy illustration tiles.
        // Ordinary books use the original path and texture, with no mask.
        let mask = if self.engine.user_language == 6 {
            [("PTGUIDE", "PTGUIDEM"), ("PTBEAST", "PTBEASTM"), ("PTARMS", "PTARMSM"),
             ("PTMAGIC", "PTMAGICM"), ("PTROGUE", "PTROGUEM")]
                .into_iter()
                .find_map(|(book, mask)| {
                    let index = self.sdf_find_filetype(book, SDF_FILE_IS_DAT);
                    if index == NULL || self.sdf_index_get_data(index) != file {
                        return None;
                    }
                    let index = self.sdf_find_filetype(mask, SDF_FILE_IS_DAT);
                    (index != NULL).then(|| self.sdf_index_get_data(index))
                })
                .unwrap_or(NULL)
        } else { NULL };
        let draw = |page: i32, shape: u32, is_back: bool| {
            let has_text = (0..num_pages).contains(&page);
            let offset = (w * h) as u32 * page.max(0) as u32;
            let text = if has_text { file + offset } else { NULL };
            let page_mask = if has_text && mask != NULL { mask + offset } else { NULL };
            self.display_book_page(text, page_mask, x, y, PAGE_XY + shape * 216, scale, w, h, is_back, page as u8);
        };

        let page = (((turn >> 5) as u8) << 1) as i32; // Always an even number...  Page to display on right side...
        let turned = turn as u32 & 31;
        draw(page - 1, PAGE_LEFT, true);
        if turned != 0 {
            draw(page + 2, 0, false);
            // Both sides of the turning page
            draw(page, turned, false);
            draw(page + 1, turned, true);
        } else {
            draw(page, 0, false);
        }
    }

    /// Adds a box where text can be written...  Enter goes to another item, `next_item` places after
    /// this one.  Returns where the cursor is, 255 after enter, or -1 if this isn't the active box.
    pub fn window_input(&mut self, x: f32, y: f32, w: i32, text: Ptr, next_item: i32) -> i32 {
        let scale = self.script.script_window_scale;
        let (x, y) = self.window_place(x, y);

        // Is this the active input box?
        let mut result = -1;
        if self.input.last_input_object == self.script.current_object_data
            && self.input.last_input_item == self.script.current_object_item
        {
            // Yup...  Draw cursor and check keyboard...
            self.input.input_active = 3;
            let mut cursor = self.input.last_input_cursor_pos;
            self.display_input(text, x, y, w as i8, scale, cursor as i8);
            if (0..w).contains(&cursor) {
                match self.input_read_key_buffer() {
                    0 => {}
                    8 | 127 => {
                        cursor = (cursor - 1).max(0);
                        self.mem[text + cursor as u32] = 0;
                    }
                    13 => {
                        // Enter key...
                        cursor = 255;
                        self.input.last_input_item += next_item as u16;
                    }
                    key if cursor < w - 1 => {
                        // Some other key...
                        self.mem[text + cursor as u32] = key;
                        cursor += 1;
                        self.mem[text + cursor as u32] = 0;
                    }
                    _ => {}
                }
            }
            result = cursor;
            self.input.last_input_cursor_pos = if cursor == 255 { 0 } else { cursor };
        } else {
            // Nope... Don't draw cursor
            self.display_input(text, x, y, w as i8, scale, -1);
        }

        // Check input handling...
        let (right, bottom) = (x + w as f32 * scale, y + scale);
        let touch = self.menu_widget(Kind::Text, [x, y], [right, bottom]);
        let is_confirmed = self.menu_confirm(touch);
        if is_confirmed {
            self.menu_write();
        }
        let is_over = self.mouse_is_inside(x, y, right, bottom) && !touch.is_covered;
        if is_over {
            self.mouse_on_item();
        }
        if is_over || is_confirmed {
            let is_clicked = is_over && self.mouse_was_on_item();
            let pressed = is_confirmed || is_clicked && self.input.mouse_pressed[BUTTON0];
            if pressed || is_clicked && self.input.mouse_pressed[1] {
                // Only allow one input box to take from the keyboard...
                self.input.last_input_object = self.script.current_object_data;
                self.input.last_input_item = self.script.current_object_item;
                self.input.key_buffer_read = 0;
                self.input.key_buffer_write = 0;
                if pressed {
                    // Keep the current string...
                    self.input.last_input_cursor_pos = self.mem.strlen(text);
                } else {
                    // Kill the current string...
                    self.mem[text] = 0;
                    self.input.last_input_cursor_pos = 0;
                }

                // Delay window ordering effect until after all windows have been drawn...
                self.promote_current_window();
            }
        }

        self.script.current_object_item += 1;
        result
    }

    /// Native long invitation field. The full bounded credential remains in Rust,
    /// not script strings or logs; Ctrl+V is an explicit foreground action.
    pub(crate) fn window_coop_invite_field(&mut self,hint:Ptr){
        let scale=self.script.script_window_scale;
        let (x,y)=self.window_place(1.,8.7);let (right,bottom)=(x+32.*scale,y+2.*scale);
        let touch=self.menu_widget(Kind::Text,[x,y],[right,bottom]);
        let confirmed=self.menu_confirm(touch);
        if confirmed{self.menu_write();}
        let is_over=self.mouse_is_inside(x,y,right,bottom)&&!touch.is_covered;
        if is_over{self.mouse_on_item();}
        if confirmed||is_over&&self.mouse_was_on_item()&&self.input.mouse_pressed[BUTTON0]{
            self.input.last_input_object=self.script.current_object_data;
            self.input.last_input_item=self.script.current_object_item;
            self.input_setup_key_buffer();self.network_invite_unselect();self.promote_current_window();
        }
        let active=self.input.last_input_object==self.script.current_object_data&&self.input.last_input_item==self.script.current_object_item;
        if active{
            self.input.input_active=3;
            let ctrl=self.input.key_down[SCANCODE_LCTRL]||self.input.key_down[SCANCODE_RCTRL];
            if ctrl&&self.input.window_key_pressed[SCANCODE_V]{self.network_invite_paste();self.input_setup_key_buffer();}
            else if ctrl&&self.input.window_key_pressed[SCANCODE_A]{self.network_invite_select_all();self.input_setup_key_buffer();}
            else{
                for _ in 0..128{
                    let key=self.input_read_key_buffer();if key==0{break;}
                    if key==13{self.input.last_input_object=NULL;break;}
                    if !ctrl{self.network_invite_key(key);}
                }
            }
        }
        super::theme::field([x,y,right,bottom],active);
        display_pick_texture(self.display.texture_ascii);self.display_color(WHITE);
        let text=self.network_invite_draft().as_bytes().to_vec();
        let font=scale*0.64;
        if text.is_empty(){
            let n=self.mem.strlen(hint).max(1)as f32;
            self.display_string(hint,x+scale*0.65,y+scale*0.55,(30.*scale/n).min(scale*0.82));
            if active{self.display_string("_",x+scale*0.35,y+scale*1.2,font);}
        }else{
            for (i,line) in text.chunks(47).enumerate(){
                self.display_string(line,x+0.65*scale,y+(0.18+i as f32*0.85)*scale,font);
            }
            if active&&text.len()<94{
                let row=text.len()/47;let column=text.len()%47;
                self.display_string("_",x+0.65*scale+column as f32*font,y+(0.18+row as f32*0.85)*scale,font);
            }
        }
        self.script.current_object_item+=1;
    }

    /// Draw a deformable, blendable, colorable image...  It has 4 corners, and the texture goes from its
    /// left, top corner to its right, bottom one.  Without an image it's just the color.
    pub fn window_mega_image(
        &mut self,
        corners: [[f32; 2]; 4],
        [left, top, right, bottom]: [f32; 4],
        color: i32,
        alpha: i32,
        image: Ptr,
    ) {
        let corners = corners.map(|[x, y]| self.window_place(x, y));
        self.set_color_temp(color);
        if alpha != 0 {
            self.mem[COLOR_TEMP + 3] = alpha as u8;
            self.display_color_alpha(COLOR_TEMP);
            if alpha & ALPHA_LIGHT != 0 {
                display_blend_light();
            }
        } else {
            self.display_color(COLOR_TEMP);
        }
        if image == NULL {
            display_texture_off();
        } else {
            display_pick_texture(self.mem.u32(image + 2));
        }

        // Draw the image
        display_start_fan();
        for ((x, y), (tx, ty)) in corners.into_iter().zip([(left, top), (right, top), (right, bottom), (left, bottom)])
        {
            if image != NULL {
                display_texpos_xy(tx, ty);
            }
            display_vertex_xy(x, y);
        }
        display_end();

        if image == NULL {
            display_texture_on();
        }
        if alpha & ALPHA_LIGHT != 0 {
            display_blend_trans();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_are_found_by_script_and_character() {
        let mut game = Box::<Game>::default();
        // Windows 4 and 2 are open, for characters 1 and 3, and window 6 was closed
        game.object.main_used_window_count = 2;
        for (place, (window, script, character)) in [(4, 1000, 1), (2, 2000, 3), (6, 3000, 5)].into_iter().enumerate() {
            game.object.main_window_order[place] = window;
            game.object.main_window_script_start[window as usize] = script;
            game.mem.set(Window::nth(window as u32).binding(), character);
        }
        let any = MAX_CHARACTER as i32;
        assert_eq!(game.find_window(NULL, any), Window::nth(4).ptr());
        assert_eq!(game.find_window(2000, any), Window::nth(2).ptr());
        assert_eq!(game.find_window(NULL, 3), Window::nth(2).ptr());
        assert_eq!(game.find_window(1000, 3), NULL);
        assert_eq!(game.find_window(3000, 5), NULL);
    }
}
