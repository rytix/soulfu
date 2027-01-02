// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::platform::Event;
use crate::prelude::*;

pub const JOY_TOLERANCE: i32 = 5000; // Joystick must move so much before it activates...
pub const MAX_KEY: u16 = 512; // The number of keys
pub const MAX_KEY_BUFFER: i32 = 256; // Must be 256
pub const MAX_ASCII: i32 = 128; // Must be 128
pub const MOUSE_TEXT_TIME: u8 = 10; // Number of ticks mouse text should show after taking off of character...
pub const MAX_MOUSE_BUTTON: i32 = 4;
pub const BUTTON0: usize = 0;
pub const BUTTON1: usize = 1;
pub const BUTTON2: usize = 2;
pub const BUTTON3: usize = 3;
pub const MAX_JOYSTICK: u16 = 8;
pub const MAX_JOYSTICK_BUTTON: u16 = 30;

/// Fixed optional profile only; legacy keyboard bindings remain untouched.
// 250/251 are reserved internal key-name codes, never physical keyboard events.
pub const MOUSE_PROFILE_BINDINGS: [u16; 9] = [250, 251, SCANCODE_SPACE as u16, SCANCODE_LSHIFT as u16,
    SCANCODE_TAB as u16, SCANCODE_W as u16, SCANCODE_S as u16,
    SCANCODE_A as u16, SCANCODE_D as u16];

pub struct InputState {
    pub mouse_keyboard_profile: [bool; 4],
    mouse_profile_focused: bool,
    mouse_wheel_lines: f32,
    /// Mouse presses started in the world, not a window.
    mouse_combat_holds: [bool; 2],
    /// None, Keyboard, Joystick 1, Joystick 2, Joystick 3, Joystick 4...
    pub player_device_type: [u8; 4],
    /// Either keyboard scan codes or joystick button numbers...
    pub player_device_button: [[u16; 9]; 4],
    /// One if button was just pressed, zero if not...
    pub player_device_button_pressed: [[bool; 4]; 4],
    /// One if button was just let up, zero if not...
    pub player_device_button_unpressed: [[bool; 4]; 4],
    pub player_device_button_pressed_copy: [[bool; 4]; 4],
    /// Which buttons the character of the player was told about, and not yet that they were let go
    pub player_character_holds: [[bool; 4]; 4],
    /// TRUE if player pressed the inventory button (and script should toggle the gem)...
    pub player_device_inventory_toggle: [bool; 4],
    /// TRUE if player is holding the inventory button...
    pub player_device_inventory_down: [bool; 4],
    /// FALSE if player controls don't actually move character...  But script can still read 'em...  Used to access inventory...
    pub player_device_controls_active: [u8; 4],
    pub player_device_xy: [[f32; 2]; 4],
    /// TRUE if key is held down
    pub key_down: [bool; 512],
    /// TRUE if key was just pressed (updated once per timing cycle)
    pub key_pressed: [bool; 512],
    /// TRUE if key was just released (updated once per timing cycle)
    pub key_unpressed: [bool; 512],
    /// TRUE if key was just pressed (updated once per display)
    pub window_key_pressed: [bool; 512],
    /// For reading keyboard strings
    pub key_buffer: [u8; 256],
    /// FIFO read position
    pub key_buffer_read: u8,
    /// FIFO write position
    pub key_buffer_write: u8,
    /// Convert an SDLK_ to ASCII caps
    pub key_shift: [u8; 128],
    /// The sdlk value of the last key pressed...
    pub last_key_pressed: u16,
    pub last_btn_pressed: u16,
    /// Pointer to data of object last clicked on...
    pub mouse_last_click_object: Ptr,
    /// For names of mouse-over'd characters/items
    pub mouse_text_timer: u8,
    /// Left/Right cursor position, 0-399.99
    pub mouse_x: f32,
    /// Up/Down cursor position, 0-299.99
    pub mouse_y: f32,
    /// Last Left/Right cursor position, 0-399.99
    pub mouse_last_x: f32,
    /// Last Up/Down cursor position, 0-299.99
    pub mouse_last_y: f32,
    /// Something is drawn in the part of a player, and the mouse is in another one
    pub mouse_is_elsewhere: bool,
    /// Distance from highlighted character (for finding nearest)
    pub mouse_character_distance: f32,
    /// Time mouse has been unmoved...
    pub mouse_idle_timer: u16,
    /// Mouse transparency...
    pub mouse_alpha: u8,
    /// Current button states for the mouse
    pub mouse_down: [u8; 4],
    /// Button clicks...  like mouse_button
    pub mouse_pressed: [bool; 4],
    /// Button releases...  ditto
    pub mouse_unpressed: [u8; 4],
    /// Window the mouse cursor was last over
    pub mouse_last_object: Ptr,
    /// Last input item from that window...
    pub mouse_last_item: u16,
    /// Window the mouse cursor is currently over
    pub mouse_current_object: Ptr,
    /// Current input item from that window...
    pub mouse_current_item: u16,
    /// For WindowInput()
    pub last_input_object: Ptr,
    /// For WindowInput()
    pub last_input_item: u16,
    /// For WindowInput()
    pub last_input_cursor_pos: i32,
    pub mouse_draw: u8,
    pub mouse_camera_active: bool,
    pub num_joystick: i32,
    pub joystick_button_pressed: [[bool; 30]; 8],
    pub joystick_button_unpressed: [[bool; 30]; 8],
    pub joystick_button_down: [[bool; 30]; 8],
    /// -1.0 to 1.0...
    pub joystick_position_xy: [[f32; 5]; 8],
    /// = FALSE;
    pub input_active: u8,
    /// = 0;
    pub global_block_keyboard_timer: u16,
}

impl InputState {
    pub(crate) fn network_input_focused(&self)->bool{self.mouse_profile_focused}
    pub fn effective_bindings(&self, player: usize) -> [u16; 9] {
        if self.mouse_keyboard_profile[player] && self.player_device_type[player] == PLAYER_DEVICE_KEYBOARD {
            MOUSE_PROFILE_BINDINGS
        } else {
            self.player_device_button[player]
        }
    }
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            mouse_keyboard_profile: [false; 4],
            mouse_profile_focused: true,
            mouse_wheel_lines: 0.0,
            mouse_combat_holds: [false; 2],
            player_device_type: [0; 4],
            player_device_button: [[0; 9]; 4],
            player_device_button_pressed: [[false; 4]; 4],
            player_device_button_unpressed: [[false; 4]; 4],
            player_device_button_pressed_copy: [[false; 4]; 4],
            player_character_holds: [[false; 4]; 4],
            player_device_inventory_toggle: [false; 4],
            player_device_inventory_down: [false; 4],
            player_device_controls_active: [0; 4],
            player_device_xy: [[0.0; 2]; 4],
            key_down: [false; 512],
            key_pressed: [false; 512],
            key_unpressed: [false; 512],
            window_key_pressed: [false; 512],
            key_buffer: [0; 256],
            key_buffer_read: 0,
            key_buffer_write: 0,
            key_shift: [0; 128],
            last_key_pressed: 0,
            last_btn_pressed: 0,
            mouse_last_click_object: NULL,
            mouse_text_timer: 0,
            mouse_x: 0.0,
            mouse_y: 0.0,
            mouse_last_x: 0.0,
            mouse_last_y: 0.0,
            mouse_is_elsewhere: false,
            mouse_character_distance: 0.0,
            mouse_idle_timer: 0,
            mouse_alpha: 255,
            mouse_down: [0; 4],
            mouse_pressed: [false; 4],
            mouse_unpressed: [0; 4],
            mouse_last_object: NULL,
            mouse_last_item: 0,
            mouse_current_object: NULL,
            mouse_current_item: 0,
            last_input_object: NULL,
            last_input_item: NO_ITEM,
            last_input_cursor_pos: 0,
            mouse_draw: 1,
            mouse_camera_active: false,
            num_joystick: 0,
            joystick_button_pressed: [[false; 30]; 8],
            joystick_button_unpressed: [[false; 30]; 8],
            joystick_button_down: [[false; 30]; 8],
            joystick_position_xy: [[0.0; 5]; 8],
            input_active: 0,
            global_block_keyboard_timer: 0,
        }
    }
}

impl Game {
    /// This function deletes all data in the key_buffer
    pub fn input_setup_key_buffer(&mut self) {
        self.input.key_buffer_read = 0;
        self.input.key_buffer_write = 0;
        for i in 0..MAX_KEY_BUFFER {
            self.input.key_buffer[i as usize] = 0;
        }
    }

    /// This function sets up a lookup table.  The table converts an SDLK_
    /// value into the corresponding ASCII value for a shifted key.
    pub fn input_setup_key_shift(&mut self) {
        // Fill the table
        for i in 0..MAX_ASCII {
            // Default value
            self.input.key_shift[i as usize] = i as u8;
            // Capital letters
            if i >= b'a' as i32 && i <= b'z' as i32 {
                self.input.key_shift[i as usize] = i as u8 - b'a' + b'A';
            }
        }
        // Shifted numbers
        self.input.key_shift[b'0' as usize] = b')';
        self.input.key_shift[b'1' as usize] = b'!';
        self.input.key_shift[b'2' as usize] = b'@';
        self.input.key_shift[b'3' as usize] = b'#';
        self.input.key_shift[b'4' as usize] = b'$';
        self.input.key_shift[b'5' as usize] = b'%';
        self.input.key_shift[b'6' as usize] = b'^';
        self.input.key_shift[b'7' as usize] = b'&';
        self.input.key_shift[b'8' as usize] = b'*';
        self.input.key_shift[b'9' as usize] = b'(';
        // Other symbols
        self.input.key_shift[b'`' as usize] = b'~';
        self.input.key_shift[b'-' as usize] = b'_';
        self.input.key_shift[b'=' as usize] = b'+';
        self.input.key_shift[b'[' as usize] = b'{';
        self.input.key_shift[b']' as usize] = b'}';
        self.input.key_shift[b';' as usize] = b':';
        self.input.key_shift[b',' as usize] = b'<';
        self.input.key_shift[b'.' as usize] = b'>';
        self.input.key_shift[b'/' as usize] = b'?';
        self.input.key_shift[b'\'' as usize] = b'"';
        self.input.key_shift[b'\\' as usize] = b'|';
    }

    /// This function helps in doing the mouse/window interface & stuff...
    pub fn input_update(&mut self) {
        // For WindowInput()...  Clicking outside the input box unsets it...
        if self.input.mouse_pressed[BUTTON0]
            && (self.input.mouse_current_object != self.input.last_input_object
                || self.input.mouse_current_item != self.input.last_input_item)
        {
            self.input.last_input_object = NULL;
            self.input.last_input_item = NO_ITEM;
        }
        if self.input.input_active > 0 {
            self.input.input_active -= 1;
        }
        self.input.mouse_idle_timer = self.input.mouse_idle_timer.saturating_add(1);

        // Capture physical mouse edges before they are consumed for window bookkeeping.
        let mouse_pressed = self.input.mouse_pressed;
        let mouse_released = self.input.mouse_unpressed;
        // For all the window functions...
        if self.input.mouse_pressed[BUTTON0] {
            self.input.mouse_last_click_object = self.input.mouse_current_object;
        }
        self.input.mouse_last_object = self.input.mouse_current_object;
        self.input.mouse_last_item = self.input.mouse_current_item;
        self.input.mouse_current_object = NULL;
        self.input.mouse_current_item = NO_ITEM;
        self.input.mouse_last_x = self.input.mouse_x;
        self.input.mouse_last_y = self.input.mouse_y;
        if self.input.mouse_character_distance > 999999.0 {
            let mut i = self.input.mouse_text_timer as u16;
            i -= self.engine.main_frame_skip;
            if i > 255 {
                self.input.mouse_text_timer = 0;
            } else {
                self.input.mouse_text_timer = i as u8;
            }
        }
        self.input.mouse_character_distance = 1000000.0;
        for i in 0..MAX_MOUSE_BUTTON as u16 {
            self.input.mouse_pressed[i as usize] = false;
            self.input.mouse_unpressed[i as usize] = 0;
        }
        let mut button: u16;

        // For player controls...
        for i in 0..MAX_LOCAL_PLAYER as u16 {
            self.input.player_device_inventory_toggle[i as usize] = false;
            self.input.player_device_inventory_down[i as usize] = false;
            if self.network.has_remote_slot(i as usize) { continue; }
            if self.input.player_device_type[i as usize] > 1 {
                // Joystick controls...
                let joystick = (self.input.player_device_type[i as usize] as u16 - 2) & (MAX_JOYSTICK - 1);
                self.input.player_device_xy[i as usize][X] = self.input.joystick_position_xy[joystick as usize][X];
                self.input.player_device_xy[i as usize][Y] = self.input.joystick_position_xy[joystick as usize][Y];

                // Fill in button presses...  Only set 'em (don't unset 'em here...  unset when used...)
                // buttons: LEFT, RIGHT, SPECIAL1, SPECIAL2...
                for j in 0..4u16 {
                    button = self.input.player_device_button[i as usize][j as usize];
                    self.input.player_device_button_pressed[i as usize][j as usize] = false;
                    self.input.player_device_button_unpressed[i as usize][j as usize] = false;
                    if button < MAX_JOYSTICK_BUTTON {
                        self.input.player_device_button_pressed[i as usize][j as usize] |=
                            self.input.joystick_button_pressed[joystick as usize][button as usize];
                        if self.input.joystick_button_pressed[joystick as usize][button as usize]
                            && self.input.player_device_button_unpressed[i as usize][j as usize]
                        {
                            self.input.player_device_button_unpressed[i as usize][j as usize] = false;
                        }
                        self.input.player_device_button_unpressed[i as usize][j as usize] |=
                            self.input.joystick_button_unpressed[joystick as usize][button as usize];
                    }
                }
                button = self.input.player_device_button[i as usize][PLAYER_DEVICE_BUTTON_ITEMS];
                if button < MAX_JOYSTICK_BUTTON {
                    self.input.player_device_inventory_toggle[i as usize] =
                        self.input.joystick_button_pressed[joystick as usize][button as usize];
                    self.input.player_device_inventory_down[i as usize] =
                        self.input.joystick_button_down[joystick as usize][button as usize];
                }
            } else {
                self.input.player_device_xy[i as usize][X] = 0.0;
                self.input.player_device_xy[i as usize][Y] = 0.0;
                if self.input.player_device_type[i as usize] == 1 && self.input.mouse_keyboard_profile[i as usize] {
                    self.input_mouse_profile(i as usize, mouse_pressed, mouse_released);
                } else if self.input.player_device_type[i as usize] == 1 {
                    if self.input.global_block_keyboard_timer > 0 || self.input.input_active > 0 {
                        // Keyboard controls don't work right now...  (Rogue book window is open or typing in a message window...)
                        for j in 0..4u16 {
                            self.input.player_device_button_unpressed[i as usize][j as usize] = false;
                            if self.input.player_device_button_pressed[i as usize][j as usize] {
                                self.input.player_device_button_unpressed[i as usize][j as usize] = true;
                            }
                            self.input.player_device_button_pressed[i as usize][j as usize] = false;
                        }
                    } else {
                        // Keyboard controls...
                        if self.input.key_down[(self.input.player_device_button[i as usize]
                            [PLAYER_DEVICE_BUTTON_MOVE_UP]
                            % MAX_KEY) as usize]
                        {
                            self.input.player_device_xy[i as usize][Y] -= 1.0;
                        }
                        if self.input.key_down[(self.input.player_device_button[i as usize]
                            [PLAYER_DEVICE_BUTTON_MOVE_DOWN]
                            % MAX_KEY) as usize]
                        {
                            self.input.player_device_xy[i as usize][Y] += 1.0;
                        }
                        if self.input.key_down[(self.input.player_device_button[i as usize]
                            [PLAYER_DEVICE_BUTTON_MOVE_LEFT]
                            % MAX_KEY) as usize]
                        {
                            self.input.player_device_xy[i as usize][X] -= 1.0;
                        }
                        if self.input.key_down[(self.input.player_device_button[i as usize]
                            [PLAYER_DEVICE_BUTTON_MOVE_RIGHT]
                            % MAX_KEY) as usize]
                        {
                            self.input.player_device_xy[i as usize][X] += 1.0;
                        }

                        // Button presses...
                        for j in 0..4u16 {
                            button = self.input.player_device_button[i as usize][j as usize] % MAX_KEY;
                            self.input.player_device_button_pressed[i as usize][j as usize] |=
                                self.input.key_pressed[button as usize];
                            if self.input.key_pressed[button as usize]
                                && self.input.player_device_button_unpressed[i as usize][j as usize]
                            {
                                self.input.player_device_button_unpressed[i as usize][j as usize] = false;
                            }
                            self.input.player_device_button_unpressed[i as usize][j as usize] |=
                                self.input.key_unpressed[button as usize];
                        }
                        button = self.input.player_device_button[i as usize][PLAYER_DEVICE_BUTTON_ITEMS] % MAX_KEY;
                        self.input.player_device_inventory_toggle[i as usize] = self.input.key_pressed[button as usize];
                        self.input.player_device_inventory_down[i as usize] = self.input.key_down[button as usize];
                    }
                }
            }
            self.input.player_device_button_pressed_copy[i as usize][0] =
                self.input.player_device_button_pressed[i as usize][0];
            self.input.player_device_button_pressed_copy[i as usize][1] =
                self.input.player_device_button_pressed[i as usize][1];
            self.input.player_device_button_pressed_copy[i as usize][2] =
                self.input.player_device_button_pressed[i as usize][2];
            self.input.player_device_button_pressed_copy[i as usize][3] =
                self.input.player_device_button_pressed[i as usize][3];
        }

        self.input_profile_scroll();

        // Block keyboard input for players...
        if self.input.global_block_keyboard_timer > 0 {
            self.input.global_block_keyboard_timer -= 1;
        }
    }

    fn input_mouse_profile(&mut self, player: usize, pressed: [bool; 4], released: [u8; 4]) {
        if !self.input.mouse_profile_focused {
            // Focus loss has already cancelled native gestures, not released them.
            self.input.player_device_button_pressed[player] = [false; 4];
            self.input.player_device_button_unpressed[player] = [false; 4];
            return;
        }
        let controls = self.engine.play_game_active
            && self.input.player_device_controls_active[player] != 0
            && !self.menu.is_busy(player)
            && !self.menu.is_open()
            && self.input.input_active == 0
            && self.input.global_block_keyboard_timer == 0;
        let keyboard = self.input.input_active == 0 && self.input.global_block_keyboard_timer == 0;
        if keyboard {
            self.input.player_device_xy[player] = [
                self.input.key_down[SCANCODE_D] as i32 as f32 - self.input.key_down[SCANCODE_A] as i32 as f32,
                self.input.key_down[SCANCODE_S] as i32 as f32 - self.input.key_down[SCANCODE_W] as i32 as f32,
            ];
            self.input.player_device_inventory_toggle[player] = self.input.key_pressed[SCANCODE_TAB];
            self.input.player_device_inventory_down[player] = self.input.key_down[SCANCODE_TAB];
        }
        let (size, point) = self.player_screen(player);
        let on_view = point[0] >= 0.0 && point[0] < size[0] && point[1] >= 0.0 && point[1] < size[1];
        let world_click = controls && on_view && self.input.mouse_last_object == NULL
            && !self.script.enchant_cursor_active && !self.input.mouse_camera_active;
        for (button, physical) in [BUTTON0, BUTTON2].into_iter().enumerate() {
            if self.input.mouse_combat_holds[button]
                && (!controls || released[physical] != 0 || self.input.mouse_down[physical] == 0)
            {
                self.input.mouse_combat_holds[button] = false;
                self.input.player_device_button_unpressed[player][button] = true;
            }
            if pressed[physical] && world_click {
                self.input.mouse_combat_holds[button] = self.input.mouse_down[physical] != 0;
                self.input.player_device_button_pressed[player][button] = true;
                if !self.input.mouse_combat_holds[button] {
                    self.input.player_device_button_unpressed[player][button] = true;
                }
            }
        }
        for (button, key) in [(2, SCANCODE_SPACE), (3, SCANCODE_LSHIFT)] {
            if controls && self.input.key_pressed[key] {
                self.input.player_device_button_pressed[player][button] = true;
            }
            if self.input.key_unpressed[key] || !controls {
                self.input.player_device_button_unpressed[player][button] = true;
            }
        }
    }

    /// Apply the accumulated scroll only after the current frame's windows were
    /// drawn. In particular a new mouse move over a window must not zoom the world.
    // Guest loop intentionally bypasses local gameplay input_update.
    pub(crate) fn network_guest_consume_scroll(&mut self,blocked:bool){
        let delta=std::mem::take(&mut self.input.mouse_wheel_lines);
        if !blocked && self.input.network_input_focused() && self.input.mouse_keyboard_profile[0] && !self.input.mouse_camera_active && !self.network_guest_ability().is_some_and(|(_,w,_)|w[0]>0) {
            self.network_guest_camera_scroll(delta);
        }
    }
    fn input_profile_scroll(&mut self) {
        let delta = std::mem::take(&mut self.input.mouse_wheel_lines);
        let Some(player) = self.input.mouse_keyboard_profile.iter().position(|active| *active) else { return };
        if delta == 0.0 || !delta.is_finite() || !self.input.mouse_profile_focused
            || !self.engine.play_game_active || self.menu.is_open() || self.menu.is_busy(player)
            || self.input.player_device_controls_active[player] == 0
            || self.input.input_active != 0 || self.input.global_block_keyboard_timer != 0
            || self.input.mouse_last_object != NULL || self.input.mouse_camera_active
            || self.script.enchant_cursor_active
        {
            return;
        }
        let (size, point) = self.player_screen(player);
        if point[0] < 0.0 || point[0] >= size[0] || point[1] < 0.0 || point[1] >= size[1] {
            return;
        }
        self.change_camera(Some(player), |camera| camera.zoom(-2.0 * CAMERA_ZOOM_RATE * delta.clamp(-8.0, 8.0)));
    }

    fn input_profile_focus(&mut self, focused: bool) {
        self.input.mouse_profile_focused = focused;
        if focused {
            return;
        }
        let Some(player) = self.input.mouse_keyboard_profile.iter().position(|active| *active) else { return };
        self.input.mouse_wheel_lines = 0.0;
        self.input.mouse_camera_active = false;
        self.input.mouse_combat_holds = [false; 2];
        self.input.mouse_pressed.fill(false);
        self.input.mouse_unpressed.fill(0);
        self.input.mouse_down.fill(0);
        self.input.key_pressed.fill(false);
        self.input.key_unpressed.fill(false);
        self.input.key_down.fill(false);
        self.input.window_key_pressed.fill(false);
        self.input.player_device_xy[player] = [0.0; 2];
        self.input.player_device_button_pressed[player] = [false; 4];
        self.input.player_device_button_pressed_copy[player] = [false; 4];
        self.input.player_device_button_unpressed[player] = [false; 4];
        self.input.player_device_inventory_down[player] = false;
        self.input.player_device_inventory_toggle[player] = false;
        let held = std::mem::take(&mut self.input.player_character_holds[player]);
        self.aim_close(player);
        self.wheel_close(player);
        let character = self.mem.u16(LOCAL_PLAYER_CHARACTER + player as u32 * 2);
        if character < MAX_CHARACTER && self.object.main_character_on[character as usize] != 0 {
            self.cancel_mouse_gesture(Character::nth(character as u32), held);
        }
    }

    /// This function sets up all of our Human Interface Devices...
    pub fn input_setup(&mut self) {
        self.input.mouse_profile_focused = true;
        self.input.mouse_wheel_lines = 0.0;
        self.input.mouse_combat_holds = [false; 2];
        // Setup keyboard information
        for i in 0..MAX_KEY as i32 {
            self.input.key_down[i as usize] = false;
            self.input.key_pressed[i as usize] = false;
            self.input.key_unpressed[i as usize] = false;
            self.input.window_key_pressed[i as usize] = false;
        }
        self.input_setup_key_buffer();
        self.input_setup_key_shift();

        // Setup mouse information
        self.input.mouse_last_click_object = NULL;
        self.input.mouse_x = self.display.virtual_x / 2.0;
        self.input.mouse_y = self.display.virtual_y / 2.0;
        for i in 0..MAX_MOUSE_BUTTON {
            self.input.mouse_down[i as usize] = 0;
            self.input.mouse_pressed[i as usize] = false;
            self.input.mouse_unpressed[i as usize] = 0;
        }
        self.input.mouse_current_object = NULL;
        self.input.mouse_current_item = NO_ITEM;
        self.input.mouse_last_object = NULL;
        self.input.mouse_last_item = NO_ITEM;
        self.mem[MOUSE_TEXT] = 0;
        self.input.mouse_idle_timer = 0;
        self.input.mouse_alpha = 255;

        // Turn on the joysticks
        for i in 0..MAX_JOYSTICK as i32 {
            self.input.joystick_position_xy[i as usize][X] = 0.0;
            self.input.joystick_position_xy[i as usize][Y] = 0.0;
            for j in 0..MAX_JOYSTICK_BUTTON as i32 {
                self.input.joystick_button_pressed[i as usize][j as usize] = false;
                self.input.joystick_button_unpressed[i as usize][j as usize] = false;
                self.input.joystick_button_down[i as usize][j as usize] = false;
            }
        }

        self.input_open_joysticks();

        // Turn off all of the player devices...
        for i in 0..MAX_LOCAL_PLAYER {
            self.input.player_device_type[i as usize] = PLAYER_DEVICE_NONE;
            self.input.mouse_keyboard_profile[i as usize] = false;
            self.input.player_device_inventory_toggle[i as usize] = false;
            self.input.player_device_inventory_down[i as usize] = false;
            self.input.player_device_controls_active[i as usize] = 1;
            self.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, MAX_CHARACTER);
        }
    }

    /// This function returns the next character in the key_buffer, or 0 if there is
    /// is no data
    pub fn input_read_key_buffer(&mut self) -> u8 {
        // Is there data?
        let mut returnvalue: u8 = 0;
        if self.input.key_buffer_read != self.input.key_buffer_write {
            returnvalue = self.input.key_buffer[self.input.key_buffer_read as usize];
            self.input.key_buffer_read += 1;
        }
        returnvalue
    }

    /// This function adds a character to the key_buffer
    pub fn input_write_key_buffer(&mut self, keytowrite: u8) {
        self.input.key_buffer_write += 1;
        if self.input.key_buffer_read == self.input.key_buffer_write {
            // Wasn't room in the buffer, so back up
            self.input.key_buffer_write -= 1;
        } else {
            // Tested okay, so backup and add the key
            self.input.key_buffer_write -= 1;
            self.input.key_buffer[self.input.key_buffer_write as usize] = keytowrite;
            self.input.key_buffer_write += 1;
        }
    }

    /// This function clears out all of the keypresses for windows
    pub fn input_reset_window_key_pressed(&mut self) {
        // Unpress all of the keys
        for i in 0..MAX_KEY as i32 {
            self.input.window_key_pressed[i as usize] = false;
        }
    }

    /// Lets the players rotate their camera, and zoom in and out.
    pub fn input_camera_controls(&mut self) {
        if !self.engine.play_game_active {
            return;
        }
        if self.input.mouse_keyboard_profile.iter().any(|active| *active) && self.input.mouse_down[BUTTON1] == 0 {
            self.input.mouse_camera_active = false;
        }
        // Make sure the mouse isn't over a window...
        if self.input.mouse_last_object == NULL {
            self.input_mouse_camera();
        }
        if self.input.input_active == 0 && self.input.global_block_keyboard_timer == 0 {
            // Also 7 and 9 on keypad for rotation...
            let is_down = |keys: &[usize]| keys.iter().any(|key| self.input.key_down[*key]);
            let ways = [
                is_down(&[SCANCODE_KP_PLUS, SCANCODE_EQUALS]),
                is_down(&[SCANCODE_KP_MINUS, SCANCODE_MINUS]),
                is_down(&[SCANCODE_KP_7]),
                is_down(&[SCANCODE_KP_9]),
            ];
            self.move_camera(self.mouse_camera_player(), ways);
            // Camera rotation uses separate keys only for the optional mouse profile.
            if let Some(player) = self.input.mouse_keyboard_profile.iter().position(|active| *active) {
                if self.input.mouse_profile_focused
                    && self.input.player_device_controls_active[player] != 0
                    && !self.menu.is_busy(player)
                    && !self.script.enchant_cursor_active
                {
                    self.move_camera(Some(player), [false, false, self.input.key_down[SCANCODE_Q], self.input.key_down[SCANCODE_E]]);
                }
            }
        }
        for player in 0..MAX_LOCAL_PLAYER as usize {
            if self.input.player_device_type[player] >= PLAYER_DEVICE_JOYSTICK_1 {
                let joystick = (self.input.player_device_type[player] - PLAYER_DEVICE_JOYSTICK_1) as usize;
                let character = self.mem.u16(LOCAL_PLAYER_CHARACTER + player as u32 * 2);
                let wizard_wheel = character < MAX_CHARACTER
                    && self.mem[Character::nth(character as u32).class()] == 1
                    && self.wheel_get(character as i32, 0) == 5;
                let ways = [
                    PLAYER_DEVICE_BUTTON_MOVE_UP,
                    PLAYER_DEVICE_BUTTON_MOVE_DOWN,
                    PLAYER_DEVICE_BUTTON_MOVE_LEFT,
                    PLAYER_DEVICE_BUTTON_MOVE_RIGHT,
                ]
                .map(|way| {
                    let button = self.input.player_device_button[player][way];
                    button < MAX_JOYSTICK_BUTTON
                        && !(wizard_wheel && (20..=23).contains(&button))
                        && self.input.joystick_button_down[joystick][button as usize]
                });
                self.move_camera(Some(player), ways);
            }
        }
    }

    /// Clicking on an empty place and moving the mouse turns a camera, or zooms with two buttons.
    fn input_mouse_camera(&mut self) {
        let profile = self.input.mouse_keyboard_profile.iter().any(|active| *active);
        let buttons: &[usize] = if profile { &[BUTTON1] } else { &[BUTTON0, BUTTON1, BUTTON2] };
        if !self.input.mouse_camera_active {
            if buttons.iter().any(|button| self.input.mouse_pressed[*button]) {
                // Allow camera movement next time...
                self.input.mouse_camera_active = true;
                self.split.mouse_camera = self.mouse_camera_player();
            }
            return;
        }
        if buttons.iter().all(|button| self.input.mouse_down[*button] == 0) {
            // No buttons down means we're done moving the camera...
            self.input.mouse_camera_active = false;
            return;
        }
        let x = (self.input.mouse_x - self.input.mouse_last_x) as i32 as f32;
        let y = (self.input.mouse_y - self.input.mouse_last_y) as i32 as f32;

        // Keep the mouse in one spot...
        self.warp_mouse(self.input.mouse_last_x, self.input.mouse_last_y);
        self.input.mouse_x = self.input.mouse_last_x;
        self.input.mouse_y = self.input.mouse_last_y;

        let has_two_buttons = !profile && (BUTTON0..=BUTTON3).filter(|button| self.input.mouse_down[*button] != 0).count() > 1;
        self.change_camera(self.split.mouse_camera, |camera| {
            if has_two_buttons {
                camera.zoom(y * CAMERA_ZOOM_RATE);
            } else {
                camera.rotate([x, -y]);
            }
        });
    }

    /// What somebody holds: nearer, farther, left and right.
    fn move_camera(&mut self, player: Option<usize>, [nearer, farther, left, right]: [bool; 4]) {
        let frames = self.engine.main_frame_skip as f32;
        if nearer || farther || left || right {
            self.change_camera(player, |camera| {
                if nearer {
                    camera.zoom(-CAMERA_ZOOM_RATE * frames);
                }
                if farther {
                    camera.zoom(CAMERA_ZOOM_RATE * frames);
                }
                camera.rotate([(left as i32 - right as i32) as f32 * 3.0 * frames, 0.0]);
            });
        }
    }
}

// ---- events

/// How far a stick must move before it does something...
pub const JOY_STICK_TOLERANCE: f32 = JOY_TOLERANCE as f32 / 32768.0;

impl Game {
    /// Looks for gamepads...
    pub fn input_open_joysticks(&mut self) {
        self.input_joysticks();
        log!("INFO:   Found {} joysticks...", self.input.num_joystick);
    }

    /// Puts the pointer somewhere, without that counting as a movement...
    pub fn warp_mouse(&mut self, x: f32, y: f32) {
        let x = x * self.display.screen_x as f32 / self.display.virtual_x;
        let y = y * self.display.screen_y as f32 / self.display.virtual_y;
        self.platform.warp_mouse(x as i32, y as i32);
    }

    /// This function asks the system what's happening, and translates that into something more
    /// useful.  It fills up lots of input arrays...
    pub fn input_read(&mut self) {
        self.input.key_pressed.fill(false);
        self.input.key_unpressed.fill(false);
        for i in 0..MAX_JOYSTICK as usize {
            self.input.joystick_button_pressed[i].fill(false);
            self.input.joystick_button_unpressed[i].fill(false);
        }
        if DEVTOOL {
            self.input_show_errors();
        }
        for event in self.platform.take_events() {
            match event {
                Event::Key { scancode, down, character } => self.input_key(scancode, down, character),
                Event::Typed(character) => self.input_write_key_buffer(character),
                Event::MouseMoved { x, y } => {
                    self.input.mouse_idle_timer = 0;
                    self.input.mouse_x = x * self.display.virtual_x / self.display.screen_x as f32;
                    self.input.mouse_y = y * self.display.virtual_y / self.display.screen_y as f32;
                }
                Event::MouseButton { button, down } => self.input_mouse_button(button, down),
                Event::Focused(focused) => self.input_profile_focus(focused),
                Event::MouseWheel(lines) => {
                    if lines.is_finite() {
                        self.input.mouse_wheel_lines = (self.input.mouse_wheel_lines + lines).clamp(-8.0, 8.0);
                    }
                }
                Event::Resized { w, h } => self.display_handle_resize(w, h),
                Event::Quit => self.engine.quitgame = 1,
            }
        }
        // Buttons are ignored while the pointer is hidden, so now and then check which ones are really
        // being held...
        if self.engine.main_video_frame & 15 == 8 {
            for button in 0..MAX_MOUSE_BUTTON as usize {
                let down = self.platform.mouse_button_down(button);
                if down as u8 != self.input.mouse_down[button] {
                    if !down {
                        self.input.mouse_unpressed[button] = 1;
                    } else if self.input.mouse_draw as i32 != 0 {
                        self.input.mouse_pressed[button] = true;
                    }
                    self.input.mouse_down[button] = down as u8;
                }
            }
        }
        self.input_joysticks();
    }

    /// Events collected during synchronous loading must not choose an item
    /// in the opening menu. Keep physical held state and pointer location;
    /// subsequent releases and new presses still work normally.
    pub(crate) fn discard_startup_input(&mut self) {
        self.input.mouse_wheel_lines = 0.0;
        self.input.key_pressed.fill(false);
        self.input.key_unpressed.fill(false);
        self.input.window_key_pressed.fill(false);
        self.input.mouse_pressed.fill(false);
        self.input.mouse_unpressed.fill(0);
        self.input.mouse_last_click_object = NULL;
        self.input.last_key_pressed = 0;
        self.input.last_btn_pressed = 0;
        for i in 0..MAX_JOYSTICK as usize {
            self.input.joystick_button_pressed[i].fill(false);
            self.input.joystick_button_unpressed[i].fill(false);
        }
        self.input_setup_key_buffer();
        self.ignore_startup_menu_input();
    }
    fn input_key(&mut self, scancode: usize, down: bool, character: Option<u8>) {
        if down {
            if !self.input.key_down[scancode] {
                self.input.key_down[scancode] = true;
                self.input.key_pressed[scancode] = true;
                self.input.window_key_pressed[scancode] = true;

                // Remember the key...
                self.input.last_key_pressed = scancode as u16;
            }
            if let Some(character) = character {
                self.input_write_key_buffer(character);
            }
        } else if self.input.key_down[scancode] {
            self.input.key_down[scancode] = false;
            self.input.key_unpressed[scancode] = true;
        }
    }

    fn input_mouse_button(&mut self, button: usize, down: bool) {
        self.input.mouse_idle_timer = 0;
        if down {
            if self.input.mouse_draw != 0 && self.input.mouse_down[button] == 0 {
                self.input.mouse_pressed[button] = true;
                self.input.mouse_down[button] = 1;
            }
        } else if self.input.mouse_down[button] != 0 {
            self.input.mouse_unpressed[button] = 1;
            self.input.mouse_down[button] = 0;
        }
    }

    fn input_joystick_button(&mut self, joystick: usize, button: usize, down: bool) {
        if self.input.joystick_button_down[joystick][button] == down {
            return;
        }
        self.input.joystick_button_down[joystick][button] = down;
        if down {
            self.input.joystick_button_pressed[joystick][button] = true;
            self.input.last_btn_pressed = button as u16;
        } else {
            self.input.joystick_button_unpressed[joystick][button] = true;
        }
    }

    /// Reads the gamepads...
    fn input_joysticks(&mut self) {
        let pads = self.platform.read_gamepads();
        self.input.num_joystick = pads.iter().rposition(Option::is_some).map_or(0, |last| last as i32 + 1);
        for (joystick, pad) in pads.into_iter().enumerate() {
            // A missing one is the same as one that nobody touches...
            let pad = pad.unwrap_or_default();
            for axis in 0..2 {
                let distance = (pad.left[axis].abs() - JOY_STICK_TOLERANCE).max(0.0) / (1.0 - JOY_STICK_TOLERANCE);
                self.input.joystick_position_xy[joystick][axis] = distance.copysign(pad.left[axis]);
            }
            let mut buttons = pad.buttons;
            for (value, low, high) in [(pad.right[X], 24, 27), (pad.right[Y], 25, 28)] {
                // The right stick acts like four buttons...
                buttons |= ((value < -JOY_STICK_TOLERANCE) as u32) << low;
                buttons |= ((value > JOY_STICK_TOLERANCE) as u32) << high;
            }
            for button in 1..MAX_JOYSTICK_BUTTON as usize {
                self.input_joystick_button(joystick, button, buttons >> button & 1 != 0);
            }
        }
    }

    /// Puts new errors from the log file in the message window...
    fn input_show_errors(&mut self) {
        let stack = self.mem.enter();
        let text = self.mem.alloca(80);
        for error in crate::base::logfile::take_errors() {
            self.mem.set_str(text, &error);
            self.message_add(text, NULL);
        }
        self.mem.leave(stack);
    }
}

// ---- what the scripts ask for

impl Game {
    /// Sets what a local player plays with (`PLAYER_DEVICE_TYPE`), or one of its buttons.  Returns false
    /// if the change wasn't accepted, because another player already has that...
    pub fn set_player_device(&mut self, player: i32, what: i32, value: i32) -> bool {
        let player = (player & (MAX_LOCAL_PLAYER - 1)) as usize;
        if self.network.has_remote_slot(player) {
            return false;
        }
        let mut others = (0..MAX_LOCAL_PLAYER as usize).filter(|i| *i != player);
        if what == PLAYER_DEVICE_MOUSE_PROFILE {
            if value != 0 && (self.input.player_device_type[player] != PLAYER_DEVICE_KEYBOARD
                || others.any(|i| self.input.player_device_type[i] == PLAYER_DEVICE_KEYBOARD))
            {
                return false;
            }
            if self.input.mouse_keyboard_profile[player] != (value != 0) {
                self.input.mouse_keyboard_profile[player] = value != 0;
                self.input.mouse_combat_holds = [false; 2];
                self.input.mouse_camera_active = false;
            }
            return true;
        }
        if what == PLAYER_DEVICE_TYPE {
            if value == PLAYER_DEVICE_KEYBOARD as i32
                && others.clone().any(|i| self.input.mouse_keyboard_profile[i])
            {
                return false;
            }
            // Need to check if the joystick exists, and is already used...
            if value >= PLAYER_DEVICE_JOYSTICK_1 as i32
                && (value - 1 > self.input.num_joystick
                    || others.any(|i| self.input.player_device_type[i] as i32 == value))
            {
                return false;
            }
            if value != PLAYER_DEVICE_KEYBOARD as i32 && self.input.mouse_keyboard_profile[player] {
                self.input.mouse_keyboard_profile[player] = false;
                self.input.mouse_combat_holds = [false; 2];
                self.input.mouse_camera_active = false;
            }
            self.input.player_device_type[player] = value as u8;
        } else if (0..MAX_PLAYER_DEVICE_BUTTON).contains(&what) {
            // Check for key conflicts for keyboard...
            if self.input.player_device_type[player] == PLAYER_DEVICE_KEYBOARD
                && others.any(|i| {
                    self.input.player_device_type[i] == PLAYER_DEVICE_KEYBOARD
                        && self.input.player_device_button[i].iter().any(|button| *button as i32 == value)
                })
            {
                return false;
            }
            self.input.player_device_button[player][what as usize] = value as u16;
        }
        true
    }

    /// What a local player plays with (`PLAYER_DEVICE_TYPE`), or one of its buttons.
    pub fn player_device(&self, player: i32, what: i32) -> Option<i32> {
        let player = (player & (MAX_LOCAL_PLAYER - 1)) as usize;
        if what == PLAYER_DEVICE_TYPE {
            return Some(self.input.player_device_type[player] as i32);
        }
        if what == PLAYER_DEVICE_MOUSE_PROFILE {
            return Some(self.input.mouse_keyboard_profile[player] as i32);
        }
        if what == PLAYER_DEVICE_CAMPAIGN_SLOT {
            return Some(self.campaign_slot_active(player) as i32);
        }
        if (32..41).contains(&what) {
            return Some(self.input.effective_bindings(player)[(what - 32) as usize] as i32);
        }
        self.input.player_device_button[player].get(what as usize).map(|button| *button as i32)
    }

    /// Used by WSTATUS window to read player inputs for inventory control via joystick/keyboard...
    pub fn player_input(&self, player: i32, button: i32) -> i32 {
        let player = (player & (MAX_LOCAL_PLAYER - 1)) as usize;
        if self.menu.is_open() {
            return 0;
        }
        // The inventory refresh precedes input_update, unlike character
        // controls. Read the current physical press, not last frame's copy.
        if (16..20).contains(&button) {
            let slot = (button - 16) as usize;
            let key = self.input.effective_bindings(player)[slot] as usize;
            let device = self.input.player_device_type[player];
            if device == PLAYER_DEVICE_KEYBOARD && self.input.input_active == 0 {
                return self.input.key_pressed[key % MAX_KEY as usize] as i32;
            }
            if device >= PLAYER_DEVICE_JOYSTICK_1 {
                let joystick = (device - PLAYER_DEVICE_JOYSTICK_1) as usize;
                return self
                    .input
                    .joystick_button_pressed
                    .get(joystick)
                    .and_then(|keys| keys.get(key))
                    .copied()
                    .unwrap_or(false) as i32;
            }
            return 0;
        }
        match button as usize {
            button @ 0..=3 => self.input.player_device_button_pressed_copy[player][button] as i32,
            PLAYER_DEVICE_BUTTON_ITEMS => self.input.player_device_inventory_toggle[player] as i32,
            PLAYER_DEVICE_BUTTON_MOVE_UP | PLAYER_DEVICE_BUTTON_MOVE_DOWN => {
                (self.input.player_device_xy[player][Y] * 100.0) as i32
            }
            PLAYER_DEVICE_BUTTON_MOVE_LEFT | PLAYER_DEVICE_BUTTON_MOVE_RIGHT => {
                (self.input.player_device_xy[player][X] * 100.0) as i32
            }
            _ if button == PLAYER_DEVICE_BUTTON_ITEMS_DOWN => self.input.player_device_inventory_down[player] as i32,
            _ => 0,
        }
    }

    /// A host-authoritative campaign slot, distinct from a physical input device.
    pub(crate) fn campaign_slot_active(&self, player: usize) -> bool {
        if self.network.has_remote_slot(player) {
            self.remote_actor_valid(player)
        } else {
            self.input.player_device_type.get(player).is_some_and(|&device| device != PLAYER_DEVICE_NONE)
        }
    }

    /// Whether a character is one of the campaign's player characters.
    /// Legacy scripts use this predicate for loot, XP and doors, not viewport ownership.
    pub fn is_local_player(&self, character: i32) -> bool {
        (0..MAX_CHARACTER as i32).contains(&character)
            && (0..MAX_LOCAL_PLAYER as u32).any(|i| {
                self.campaign_slot_active(i as usize)
                    && self.mem.u16(LOCAL_PLAYER_CHARACTER + i * 2) == character as u16
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_dont_share_devices_or_keys() {
        let mut game = Box::<Game>::default();
        game.input.num_joystick = 1;
        let joystick = PLAYER_DEVICE_JOYSTICK_1 as i32;
        assert!(game.set_player_device(0, PLAYER_DEVICE_TYPE, joystick));
        assert!(!game.set_player_device(1, PLAYER_DEVICE_TYPE, joystick), "it's taken");
        assert!(!game.set_player_device(1, PLAYER_DEVICE_TYPE, joystick + 1), "it isn't connected");

        let keyboard = PLAYER_DEVICE_KEYBOARD as i32;
        assert!(game.set_player_device(1, PLAYER_DEVICE_TYPE, keyboard));
        assert!(game.set_player_device(2, PLAYER_DEVICE_TYPE, keyboard));
        assert!(game.set_player_device(1, PLAYER_DEVICE_BUTTON_LEFT, 65));
        assert!(!game.set_player_device(2, PLAYER_DEVICE_BUTTON_RIGHT, 65), "the other keyboard has it");
        assert!(game.set_player_device(0, PLAYER_DEVICE_BUTTON_LEFT, 65), "a joystick has its own buttons");
        assert_eq!(game.player_device(1, PLAYER_DEVICE_BUTTON_LEFT), Some(65));
        assert_eq!(game.player_device(1, MAX_PLAYER_DEVICE_BUTTON), None);
    }

    #[test]
    fn optional_mouse_keyboard_profile_preserves_legacy_bindings_and_owns_one_keyboard() {
        let mut game = Box::<Game>::default();
        let keyboard = PLAYER_DEVICE_KEYBOARD as i32;
        assert!(game.set_player_device(0, PLAYER_DEVICE_TYPE, keyboard));
        assert!(game.set_player_device(0, PLAYER_DEVICE_BUTTON_LEFT, 65));
        assert!(game.set_player_device(0, PLAYER_DEVICE_MOUSE_PROFILE, 1));
        assert_eq!(game.input.effective_bindings(0), MOUSE_PROFILE_BINDINGS);
        assert_eq!(game.player_device(0, PLAYER_DEVICE_BUTTON_LEFT), Some(65));
        assert_eq!(game.player_device(0, 32), Some(250));
        assert!(!game.set_player_device(1, PLAYER_DEVICE_TYPE, keyboard));
        assert!(!game.set_player_device(1, PLAYER_DEVICE_MOUSE_PROFILE, 1));
        assert!(game.set_player_device(0, PLAYER_DEVICE_MOUSE_PROFILE, 0));
        assert_eq!(game.input.effective_bindings(0)[0], 65);
        assert!(game.set_player_device(1, PLAYER_DEVICE_TYPE, keyboard));
        assert!(!game.set_player_device(0, PLAYER_DEVICE_MOUSE_PROFILE, 1));
    }

    #[test]
    fn optional_mouse_keyboard_profile_uses_world_click_edges_not_menu_clicks() {
        let mut game = Box::<Game>::default();
        assert!(game.set_player_device(0, PLAYER_DEVICE_TYPE, PLAYER_DEVICE_KEYBOARD as i32));
        assert!(game.set_player_device(0, PLAYER_DEVICE_MOUSE_PROFILE, 1));
        game.engine.play_game_active = true;
        game.input.player_device_controls_active[0] = 1;
        game.display.virtual_x = 400.0;
        game.display.virtual_y = 300.0;
        game.input.mouse_x = 100.0;
        game.input.mouse_y = 100.0;
        game.input.key_down[SCANCODE_W] = true;
        game.input.key_pressed[SCANCODE_SPACE] = true;
        game.input.key_pressed[SCANCODE_LSHIFT] = true;
        game.input.key_pressed[SCANCODE_TAB] = true;
        game.input.mouse_pressed[BUTTON0] = true;
        game.input.mouse_down[BUTTON0] = 1;
        game.input_update();
        assert_eq!(game.input.player_device_xy[0], [0.0, -1.0]);
        assert!(game.input.player_device_inventory_toggle[0]);
        assert!(game.input.player_device_button_pressed[0][0]);
        assert!(game.input.player_device_button_pressed[0][2]);
        assert!(game.input.player_device_button_pressed[0][3]);
        game.input.mouse_down[BUTTON0] = 0;
        game.input.mouse_unpressed[BUTTON0] = 1;
        game.input.mouse_current_object = 100;
        game.input.mouse_pressed[BUTTON2] = true;
        game.input.mouse_down[BUTTON2] = 1;
        game.input_update();
        assert!(game.input.player_device_button_unpressed[0][0], "release despite crossing UI");
        assert!(!game.input.player_device_button_pressed[0][1], "no attack on UI");
        game.input.mouse_current_object = NULL;
        game.input.mouse_pressed[BUTTON2] = true;
        game.input_update();
        assert!(game.input.player_device_button_pressed[0][1]);
    }

    #[test]
    fn mouse_profile_focus_loss_cancels_aim_and_releases_held_defense_without_casting() {
        use crate::world::test_room::TestRoom;
        let mut room = TestRoom::new();
        let hero = room.spawn_player([0.0, 0.0], 0);
        room.engine.play_game_active = true;
        room.input.player_device_controls_active[0] = 1;
        assert!(room.set_player_device(0, PLAYER_DEVICE_MOUSE_PROFILE, 1));
        let n = hero.number() as i32;
        room.aim_set(n, 1, 12000);
        assert_eq!(room.aim_get(n, 0), 1);
        room.mem[hero.other_flags()] |= (OTHER_FLAG_ENCHANT_CENTER | OTHER_FLAG_ENCHANT_MOVED) as u8;
        room.mem[hero.last_waypoint()] = 170;
        room.mem[hero.next_waypoint()] = 180;
        room.mem[hero.button_flags()] = 255;
        room.mem[hero.button_timer(0)] = 12;
        room.mem[hero.throw_state(0)] = 20;
        room.mem[hero.throw_state(1)] = 255;
        room.mem[hero.action()] = ACTION_BLOCK as u8;
        room.mem[hero.default_action()] = ACTION_BLOCK as u8;
        room.mem[hero.enchant_flags()] |= ENCHANT_FLAG_MIRROR_DEFLECT;
        room.input.player_character_holds[0] = [true; 4];
        room.input.mouse_combat_holds = [true; 2];
        room.input.mouse_unpressed[BUTTON0] = 1; // synthetic window release
        let mana = room.mem[hero.mana()];
        room.input_profile_focus(false);
        assert_eq!(room.aim_get(n, 0), 0);
        assert_eq!(room.mem[hero.mana()], mana);
        assert_eq!(room.mem[hero.button_flags()], 0);
        assert_eq!(room.mem[hero.button_timer(0)], 0);
        assert_eq!(room.mem[hero.throw_state(0)], 0);
        assert_eq!(room.mem[hero.throw_state(1)], 255, "already thrown weapon returns naturally");
        assert_eq!(room.mem[hero.action()], ACTION_BLOCK_END as u8);
        assert_eq!(room.mem[hero.default_action()], ACTION_STAND);
        assert_eq!(room.mem[hero.enchant_flags()] & ENCHANT_FLAG_MIRROR_DEFLECT, 0);
        assert_eq!(room.mem[hero.other_flags()] & (OTHER_FLAG_ENCHANT_CENTER | OTHER_FLAG_ENCHANT_MOVED) as u8, 0);
        assert_eq!([room.mem[hero.last_waypoint()], room.mem[hero.next_waypoint()]], [128, 128]);
        assert_eq!(room.input.player_character_holds[0], [false; 4]);
        room.input_update();
        assert_eq!(room.input.player_device_button_unpressed[0], [false; 4]);
        room.input_profile_focus(true);
        assert_eq!(room.input.player_device_button_pressed[0], [false; 4]);
    }

    #[test]
    fn mouse_profile_scroll_respects_window_and_profile_state() {
        use crate::world::test_room::TestRoom;
        let mut room = TestRoom::new();
        room.spawn_player([0.0, 0.0], 0);
        room.engine.play_game_active = true;
        room.input.player_device_controls_active[0] = 1;
        room.display.virtual_x = 400.0;
        room.display.virtual_y = 300.0;
        room.input.mouse_x = 200.0;
        room.input.mouse_y = 150.0;
        let mut camera = room.shared_camera();
        camera.wanted_distance = 35.0;
        room.set_shared_camera(&camera);
        room.input.mouse_wheel_lines = 2.0;
        room.input_profile_scroll();
        assert_eq!(room.shared_camera().wanted_distance, 35.0, "legacy scroll ignored");
        assert!(room.set_player_device(0, PLAYER_DEVICE_MOUSE_PROFILE, 1));
        room.input.mouse_wheel_lines = 2.0;
        room.input_profile_scroll();
        assert_eq!(room.shared_camera().wanted_distance, 32.0, "wheel up zooms in");
        room.input.mouse_wheel_lines = -2.0;
        room.input.mouse_last_object = 100;
        room.input_profile_scroll();
        assert_eq!(room.shared_camera().wanted_distance, 32.0, "windows consume scroll");
        room.input.mouse_last_object = NULL;
        room.input_profile_scroll();
        assert_eq!(room.shared_camera().wanted_distance, 32.0, "consumed scroll not replayed");
        room.input.mouse_wheel_lines = -2.0;
        room.input_profile_scroll();
        assert_eq!(room.shared_camera().wanted_distance, 35.0, "wheel down zooms out");
    }

    #[test]
    fn mouse_profile_keyboard_camera_is_independent_of_jump_and_special() {
        use crate::world::test_room::TestRoom;
        let mut room = TestRoom::new();
        let hero = room.spawn_player([0.0, 0.0], 0);
        room.engine.play_game_active = true;
        room.engine.main_frame_skip = 1;
        room.input.player_device_controls_active[0] = 1;
        assert_eq!(room.mem.item(hero.weapon(2)), 1, "default third action is Jump");
        let mut camera = room.shared_camera();
        camera.turn_add = [0, 0];
        room.set_shared_camera(&camera);
        room.input.key_down[SCANCODE_Q] = true;
        room.input_camera_controls();
        assert_eq!(room.shared_camera().turn_add, [0, 0], "legacy profile unchanged");
        assert!(room.set_player_device(0, PLAYER_DEVICE_MOUSE_PROFILE, 1));
        assert_eq!(room.input.effective_bindings(0)[2], SCANCODE_SPACE as u16);
        assert_eq!(room.input.effective_bindings(0)[3], SCANCODE_LSHIFT as u16);
        room.input_camera_controls();
        let left = room.shared_camera().turn_add[0];
        assert!(left > 0);
        room.input.key_down[SCANCODE_Q] = false;
        room.input.key_down[SCANCODE_E] = true;
        room.input_camera_controls();
        assert_eq!(room.shared_camera().turn_add, [0, 0], "opposite key rotates equally");
        room.input.key_down[SCANCODE_E] = false;
        room.input.key_pressed[SCANCODE_SPACE] = true;
        room.input.key_pressed[SCANCODE_LSHIFT] = true;
        room.input_update();
        assert!(room.input.player_device_button_pressed[0][2]);
        assert!(room.input.player_device_button_pressed[0][3]);
        room.input.key_pressed[SCANCODE_SPACE] = false;
        room.input.key_pressed[SCANCODE_LSHIFT] = false;
        room.input.key_unpressed[SCANCODE_SPACE] = true;
        room.input.key_unpressed[SCANCODE_LSHIFT] = true;
        room.input_update();
        assert!(room.input.player_device_button_unpressed[0][2]);
        assert!(room.input.player_device_button_unpressed[0][3]);
        // No camera rotation while the owner navigates inventory or shop.
        room.input.player_device_controls_active[0] = 0;
        room.input.key_down[SCANCODE_Q] = true;
        room.input_camera_controls();
        assert_eq!(room.shared_camera().turn_add, [0, 0]);
    }
}
