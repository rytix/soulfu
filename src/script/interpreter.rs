// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::prelude::*;

pub const MODEL_BASE_FILE: i32 = 256;
pub const MODEL_RIDER_FILE: i32 = 496;
pub const MODEL_LEFT_FILE: i32 = 520;

pub struct ScriptState {
    pub enchant_cursor_character: u16,
    pub enchant_cursor_itemindex: u16,
    pub enchant_cursor_target: u16,
    pub enchant_cursor_target_item: u8,
    /// Should be filled before run_script...
    pub current_object_data: Ptr,
    /// Ditto
    pub current_object_item: u16,
    pub script_window_x: f32,
    pub script_window_y: f32,
    pub window3d_order: u8,
    pub fast_run_offset: i32,
    pub emacs_buffer_size: i32,
    pub emacs_buffer_write: i32,
    pub emacs_return_count: i32,
    pub global_luck_timer: u16,
    /// Set by run_script...  Only valid if return_int_is_set == TRUE
    pub return_int: i32,
    /// Set by run_script...  Only valid if return_int_is_set == FALSE
    pub return_float: f32,
    pub global_keep_item: i32,
    /// What was written to saved games.  It never goes back to 0, so it counts all of them...
    pub saved_bytes: i32,
    pub autoaim_velocity_xyz: [f32; 3],
    pub autoaim_target: u16,
    /// = FALSE;
    pub enchant_cursor_active: bool,
    /// = 6.0f;
    pub script_window_scale: f32,
    /// = FALSE;
    pub looking_for_fast_function: bool,
    /// = FALSE;
    pub fast_function_found: u8,
}

impl Default for ScriptState {
    fn default() -> Self {
        Self {
            enchant_cursor_character: 0,
            enchant_cursor_itemindex: 0,
            enchant_cursor_target: 0,
            enchant_cursor_target_item: 0,
            current_object_data: NULL,
            current_object_item: 0,
            script_window_x: 0.0,
            script_window_y: 0.0,
            window3d_order: 0,
            fast_run_offset: 0,
            emacs_buffer_size: 0,
            emacs_buffer_write: 0,
            emacs_return_count: 0,
            global_luck_timer: 0,
            return_int: 0,
            return_float: 0.0,
            global_keep_item: 0,
            saved_bytes: 0,
            autoaim_velocity_xyz: [0.0; 3],
            autoaim_target: 0,
            enchant_cursor_active: false,
            script_window_scale: 6.0,
            looking_for_fast_function: false,
            fast_function_found: 0,
        }
    }
}

impl Game {
    /// Runs a function of another script, in the middle of the current one.
    pub fn run_script_function(&mut self, script: Ptr, function: u32, object: Ptr) {
        let current_object = self.script.current_object_data;
        let current_item = self.script.current_object_item;
        self.fast_run_script(script, function, object);
        self.script.current_object_data = current_object;
        self.script.current_object_item = current_item;
    }

    /// Runs a function that the game knows, if the script has it.
    pub fn fast_run_script(&mut self, file_start: Ptr, fast_function: u32, object_data: Ptr) {
        self.script.current_object_data = object_data;
        self.script.current_object_item = 0;
        self.script.fast_run_offset = self.sdf_read_unsigned_short(file_start + fast_function) as i32;
        if self.script.fast_run_offset != 0 {
            if self.script.looking_for_fast_function {
                self.script.fast_function_found = 1;
            }
            self.script.looking_for_fast_function = false;
            self.run_script(file_start + self.script.fast_run_offset as u32, file_start, 0, NULL, 0, NULL);
            if self.script.current_object_data != object_data {
                self.mem.set_str(DEBUG_STRING, "CURRENT_OBJECT WAS CORRUPTED!!!");
            }
        }
    }

    /// What the current script is for.
    pub fn current_object(&self) -> Object {
        Object::at(self.script.current_object_data)
    }

    /// The window that the current script is for.  This is for the functions that draw windows, which
    /// only windows use, so it isn't checked.
    pub fn current_window(&self) -> Window {
        Window::at(self.script.current_object_data)
    }

    /// Brings the current window to the front, after all of them were drawn.
    pub fn promote_current_window(&mut self) {
        self.object.promotion_buffer[(self.object.promotion_count & 15) as usize] = self.current_window().number();
        self.object.promotion_count += 1;
    }

    /// The particle that the current script is for, if it's for one.
    pub fn current_particle(&self) -> Option<Particle> {
        Particle::from_ptr(self.script.current_object_data)
    }

    /// The character that the current script is for, if it's for one.
    pub fn current_character(&self) -> Option<Character> {
        Character::from_ptr(self.script.current_object_data)
    }

    /// This function fills in script_matrix from a bone's position...  Used to
    /// attach weapons/riders to bones.  Bone is the actual bone index...  Data_start is a pointer
    /// to the bone frame block of a character (generated...  without 11 byte header...)
    pub fn script_matrix_good_bone(&mut self, mut bone: u8, mut data_start: Ptr, ch: Character) {
        // Figure out how many bones we have, and what the joints are for our bone...
        let mut data = self.model_slot_get_ptr(ch.base_model().ptr()); // Data is now start of character's model data...
        let rdy_start = data;

        // Go to base model 0...  Count bones of that one...
        data += 6;
        data += 256;
        data += MAX_DDD_SHADOW_TEXTURE;
        let base_model_data = self.rdy_read_ptr(data, rdy_start) + 6;
        let num_bone = self.mem.u16(base_model_data);
        if bone as u16 > num_bone {
            bone = 0;
        }
        data = self.rdy_read_ptr(data + 16, rdy_start); // Bone data...
        data = data + ((bone as u32) << 3) + bone as u32 + 1;
        let mut joint: [u16; 2] = [0; 2];
        joint[0] = self.mem.u16(data);
        data += 2;
        joint[1] = self.mem.u16(data);

        // Skip to the bone normal data for our selected bone...
        data = data_start + ((bone as u32) << 4) + ((bone as u32) << 3);

        // Front normal...
        self.mem.set_f32(SCRIPT_MATRIX + 12, self.mem.f32(data));
        data += 4;
        self.mem.set_f32(SCRIPT_MATRIX + 16, self.mem.f32(data));
        data += 4;
        self.mem.set_f32(SCRIPT_MATRIX + 20, self.mem.f32(data));
        data += 4;

        // Side normal...
        self.mem.set_f32(SCRIPT_MATRIX, self.mem.f32(data));
        data += 4;
        self.mem.set_f32(SCRIPT_MATRIX + 4, self.mem.f32(data));
        data += 4;
        self.mem.set_f32(SCRIPT_MATRIX + 8, self.mem.f32(data));

        // Up normal...  Calculated from joint positions...
        data_start += ((num_bone as u32) << 4) + ((num_bone as u32) << 3);
        data = data_start + ((joint[1] as u32) << 3) + ((joint[1] as u32) << 2);
        self.mem.set_f32(SCRIPT_MATRIX + 24, self.mem.f32(data));
        data += 4;
        self.mem.set_f32(SCRIPT_MATRIX + 28, self.mem.f32(data));
        data += 4;
        self.mem.set_f32(SCRIPT_MATRIX + 32, self.mem.f32(data));
        data = data_start + ((joint[0] as u32) << 3) + ((joint[0] as u32) << 2);
        self.mem.set_f32(SCRIPT_MATRIX + 36, self.mem.f32(data));
        data += 4;
        self.mem.set_f32(SCRIPT_MATRIX + 40, self.mem.f32(data));
        data += 4;
        self.mem.set_f32(SCRIPT_MATRIX + 44, self.mem.f32(data));
        self.mem.set_f32(SCRIPT_MATRIX + 24, self.mem.f32(SCRIPT_MATRIX + 24) - self.mem.f32(SCRIPT_MATRIX + 36));
        self.mem.set_f32(SCRIPT_MATRIX + 28, self.mem.f32(SCRIPT_MATRIX + 28) - self.mem.f32(SCRIPT_MATRIX + 40));
        self.mem.set_f32(SCRIPT_MATRIX + 32, self.mem.f32(SCRIPT_MATRIX + 32) - self.mem.f32(SCRIPT_MATRIX + 44));
    }

    /// This is a yicky function that gets a grip matrix from a given bone...  The bone frame
    /// data is assumed to be in mainbuffer...
    pub fn script_matrix_from_bone(&mut self, bone_name: u8) {
        let mut data = self.render.global_bone_data;
        let mut bone = self.render.global_num_bone;
        let mut joint: [u16; 2] = [0; 2];
        let mut i: u16 = 0;
        while i < self.render.global_num_bone {
            if self.mem[data] == bone_name {
                bone = i;
                joint[0] = self.mem.u16(data + 1);
                joint[1] = self.mem.u16(data + 3);
                i = self.render.global_num_bone;
            }
            data += 9;
            i += 1;
        }
        if bone < self.render.global_num_bone {
            data = self.common.mainbuffer + ((bone as u32) << 4) + ((bone as u32) << 3);

            // Front normal...
            self.mem.set_f32(SCRIPT_MATRIX + 12, self.mem.f32(data));
            data += 4;
            self.mem.set_f32(SCRIPT_MATRIX + 16, self.mem.f32(data));
            data += 4;
            self.mem.set_f32(SCRIPT_MATRIX + 20, self.mem.f32(data));
            data += 4;

            // Side normal...
            self.mem.set_f32(SCRIPT_MATRIX, self.mem.f32(data));
            data += 4;
            self.mem.set_f32(SCRIPT_MATRIX + 4, self.mem.f32(data));
            data += 4;
            self.mem.set_f32(SCRIPT_MATRIX + 8, self.mem.f32(data));

            // Up normal...  Calculated from joint positions...
            let joint_data_start = self.common.mainbuffer
                + ((self.render.global_num_bone as u32) << 4)
                + ((self.render.global_num_bone as u32) << 3);
            data = joint_data_start + ((joint[1] as u32) << 3) + ((joint[1] as u32) << 2);
            self.mem.set_f32(SCRIPT_MATRIX + 24, self.mem.f32(data));
            data += 4;
            self.mem.set_f32(SCRIPT_MATRIX + 28, self.mem.f32(data));
            data += 4;
            self.mem.set_f32(SCRIPT_MATRIX + 32, self.mem.f32(data));
            data = joint_data_start + ((joint[0] as u32) << 3) + ((joint[0] as u32) << 2);
            self.mem.set_f32(SCRIPT_MATRIX + 36, self.mem.f32(data));
            data += 4;
            self.mem.set_f32(SCRIPT_MATRIX + 40, self.mem.f32(data));
            data += 4;
            self.mem.set_f32(SCRIPT_MATRIX + 44, self.mem.f32(data));
            self.mem.set_f32(SCRIPT_MATRIX + 24, self.mem.f32(SCRIPT_MATRIX + 24) - self.mem.f32(SCRIPT_MATRIX + 36));
            self.mem.set_f32(SCRIPT_MATRIX + 28, self.mem.f32(SCRIPT_MATRIX + 28) - self.mem.f32(SCRIPT_MATRIX + 40));
            self.mem.set_f32(SCRIPT_MATRIX + 32, self.mem.f32(SCRIPT_MATRIX + 32) - self.mem.f32(SCRIPT_MATRIX + 44));
        }
    }

    /// This function runs a script, starting with whatever opcode is at address.  Returns true if the result
    /// is in `return_int`, and false if it's in `return_float`.
    pub fn run_script(
        &mut self,
        mut address: Ptr,
        file_start: Ptr,
        num_int_args: u8,
        int_args: Ptr,
        num_float_args: u8,
        float_args: Ptr,
    ) -> bool {
        // Read in data from the arguments...
        let mut variables = Variables::default();
        for (i, value) in variables.ints.iter_mut().take(num_int_args as usize).enumerate() {
            *value = self.mem.i32(int_args + i as u32 * 4);
        }
        for (i, value) in variables.floats.iter_mut().take(num_float_args as usize).enumerate() {
            *value = self.mem.f32(float_args + i as u32 * 4);
        }

        // Reset the stacks...
        let mut int_stack = Stack::<i32>::new();
        let mut float_stack = Stack::<f32>::new();

        // Keep going until we hit a return...
        loop {
            // Read the opcode
            let opcode = self.mem[address];
            address += 1;
            // Handle what it does....
            match opcode {
                OPCODE_EQUALS => {
                    // Put top value from int stack into the given variable (1 byte extension)
                    let i = int_stack.peek();
                    let place = self.next_place(&mut address, &variables);
                    self.set_place(place, Number::Int(i), &mut variables);
                }
                OPCODE_ADD => {
                    // Add the top value on the stack to the next to top value
                    let i = int_stack.pop();
                    int_stack.apply(|v| v + i);
                }
                OPCODE_SUBTRACT => {
                    // Subtract the top value on the stack from the next to top value
                    let i = int_stack.pop();
                    int_stack.apply(|v| v - i);
                }
                OPCODE_MULTIPLY => {
                    // Multiply the top value on the stack with the next to top value
                    let i = int_stack.pop();
                    int_stack.apply(|v| v * i);
                }
                OPCODE_DIVIDE => {
                    // Divide the next to top value on the stack by the top value
                    let i = int_stack.pop();
                    if i != 0 {
                        int_stack.apply(|v| v / i);
                    }
                }
                OPCODE_INCREMENT => {
                    // Increment a variable...  1 byte extension follows...
                    let place = self.next_place(&mut address, &variables);
                    let i = self.step_place(place, 1, "increment", &mut variables).int();
                    int_stack.push(i);
                }
                OPCODE_DECREMENT => {
                    // Decrement a variable...  1 byte extension follows...
                    let place = self.next_place(&mut address, &variables);
                    let i = self.step_place(place, -1, "decrement", &mut variables).int();
                    int_stack.push(i);
                }
                OPCODE_ISEQUAL => {
                    // Leave a one on the stack if the top two values are equal
                    let i = int_stack.pop();
                    int_stack.apply(|v| (v == i) as u8 as i32);
                }
                OPCODE_ISNOTEQUAL => {
                    // Leave a one on the stack if the top two values are not equal
                    let i = int_stack.pop();
                    int_stack.apply(|v| (v != i) as u8 as i32);
                }
                OPCODE_ISGREATEREQUAL => {
                    // Leave a one on the stack if the next to top >= top value on the stack
                    let i = int_stack.pop();
                    int_stack.apply(|v| (v >= i) as u8 as i32);
                }
                OPCODE_ISLESSEREQUAL => {
                    // Leave a one on the stack if the next to top <= top value on the stack
                    let i = int_stack.pop();
                    int_stack.apply(|v| (v <= i) as u8 as i32);
                }
                OPCODE_ISGREATER => {
                    // Leave a one on the stack if the next to top > top value on the stack
                    let i = int_stack.pop();
                    int_stack.apply(|v| (v > i) as u8 as i32);
                }
                OPCODE_ISLESSER => {
                    // Leave a one on the stack if the next to top < top value on the stack
                    let i = int_stack.pop();
                    int_stack.apply(|v| (v < i) as u8 as i32);
                }
                OPCODE_LOGICALAND => {
                    // Leave a one on the stack if both of the values are positive
                    let i = int_stack.pop();
                    int_stack.apply(|v| (v != 0 && i != 0) as u8 as i32);
                }
                OPCODE_LOGICALOR => {
                    // Leave a one on the stack if either of the values are positive
                    let i = int_stack.pop();
                    int_stack.apply(|v| (v != 0 || i != 0) as u8 as i32);
                }
                OPCODE_LOGICALNOT => {
                    // Perform a logical not of the top value on the stack
                    int_stack.apply(|v| (v == 0) as u8 as i32);
                }
                OPCODE_NEGATE => {
                    // Negates the top value on the stack
                    int_stack.apply(|v| -v);
                }
                OPCODE_BITWISEAND => {
                    // AND the top value on the stack with the next to top value
                    let i = int_stack.pop();
                    int_stack.apply(|v| v & i);
                }
                OPCODE_BITWISEOR => {
                    // OR the top value on the stack with the next to top value
                    let i = int_stack.pop();
                    int_stack.apply(|v| v | i);
                }
                OPCODE_BITWISELEFT => {
                    // Shift left the next to top value on the stack by so many places
                    let i = int_stack.pop();
                    int_stack.apply(|v| v << i);
                }
                OPCODE_BITWISERIGHT => {
                    // Shift left the next to top value on the stack by so many places
                    let i = int_stack.pop();
                    int_stack.apply(|v| v >> i);
                }
                OPCODE_MODULUS => {
                    // Divide the next to top value on the stack by the top value, Keep the remainder
                    let i = int_stack.pop();
                    if i != 0 {
                        int_stack.apply(|v| v % i);
                    }
                }
                OPCODE_LOCALMESSAGE => {
                    // Spits a string into the message buffer...
                    let [speaker, message] = int_stack.take();
                    self.message_add(message as u32, speaker as u32, false); // No sanitize...
                    int_stack.push(1);
                }
                OPCODE_LOGMESSAGE => {
                    // Spits a string into the log file
                    let call_address = int_stack.pop() as u32; // String
                    log!("{}", self.mem.str(call_address));
                    int_stack.push(1);
                }
                OPCODE_FINDSELF => {
                    // Returns the address of the current object...  For property addressing...
                    int_stack.push(self.script.current_object_data as i32);
                }
                OPCODE_SYSTEMSET => {
                    // Write data to special system values
                    let [kind, number, sub_number, value] = int_stack.take();
                    int_stack.push(self.system_set(kind, number, sub_number, value) as i32);
                }
                OPCODE_SYSTEMGET => {
                    // Returns a requested value
                    let [kind, number, sub_number] = int_stack.take();
                    let i = self.system_get(kind, number, sub_number);
                    int_stack.push(i);
                }
                OPCODE_DEBUGMESSAGE => {
                    // Spits out a debug message...
                    let call_address = int_stack.pop() as u32; // String
                    self.message_add(call_address, TEXT_DEBUG, false);
                    int_stack.push(1);
                }
                OPCODE_TOFLOAT => {
                    // Transfer a value from the int stack to the float stack
                    let f = int_stack.pop() as f32;
                    float_stack.push(f);
                }
                OPCODE_TOINT => {
                    // Transfer a value from the float stack to the int stack
                    let i = float_stack.pop() as i32;
                    int_stack.push(i);
                }
                OPCODE_F_EQUALS => {
                    // Put top value from float stack into the given variable (1 byte extension)
                    let place = self.next_place(&mut address, &variables);
                    self.set_place(place, Number::Float(float_stack.peek()), &mut variables);
                }
                OPCODE_F_ADD => {
                    // Add the top value on the stack to the next to top value
                    let f = float_stack.pop();
                    float_stack.apply(|v| v + f);
                }
                OPCODE_F_SUBTRACT => {
                    // Subtract the top value on the stack from the next to top value
                    let f = float_stack.pop();
                    float_stack.apply(|v| v - f);
                }
                OPCODE_F_MULTIPLY => {
                    // Multiply the top value on the stack with the next to top value
                    let f = float_stack.pop();
                    float_stack.apply(|v| v * f);
                }
                OPCODE_F_DIVIDE => {
                    // Divide the next to top value on the stack by the top value
                    let f = float_stack.pop();
                    if f as f64 > 0.0001 || (f as f64) < -0.0001 {
                        float_stack.apply(|v| v / f);
                    }
                }
                OPCODE_F_INCREMENT => {
                    // Increment a variable...  1 byte extension follows...
                    let place = self.next_place(&mut address, &variables);
                    float_stack.push(self.step_place(place, 1, "f_increment", &mut variables).float());
                }
                OPCODE_F_DECREMENT => {
                    // Decrement a variable...  1 byte extension follows...
                    let place = self.next_place(&mut address, &variables);
                    float_stack.push(self.step_place(place, -1, "f_decrement", &mut variables).float());
                }
                OPCODE_F_ISEQUAL => {
                    // Leave a one on the stack if the top two values are equal
                    let f = float_stack.pop();
                    let e = float_stack.pop();
                    int_stack.push((e == f) as i32);
                }
                OPCODE_F_ISNOTEQUAL => {
                    // Leave a one on the stack if the top two values are not equal
                    let f = float_stack.pop();
                    let e = float_stack.pop();
                    int_stack.push((e != f) as i32);
                }
                OPCODE_F_ISGREATEREQUAL => {
                    // Leave a one on the stack if the next to top >= top value on the stack
                    let f = float_stack.pop();
                    let e = float_stack.pop();
                    int_stack.push((e >= f) as i32);
                }
                OPCODE_F_ISLESSEREQUAL => {
                    // Leave a one on the stack if the next to top <= top value on the stack
                    let f = float_stack.pop();
                    let e = float_stack.pop();
                    int_stack.push((e <= f) as i32);
                }
                OPCODE_F_ISGREATER => {
                    // Leave a one on the stack if the next to top > top value on the stack
                    let f = float_stack.pop();
                    let e = float_stack.pop();
                    int_stack.push((e > f) as i32);
                }
                OPCODE_F_ISLESSER => {
                    // Leave a one on the stack if the next to top < top value on the stack
                    let f = float_stack.pop();
                    let e = float_stack.pop();
                    int_stack.push((e < f) as i32);
                }
                OPCODE_F_LOGICALAND => {
                    // Leave a one on the stack if both of the values are positive
                    let f = float_stack.pop();
                    let e = float_stack.pop();
                    int_stack.push((e != 0.0 && f != 0.0) as i32);
                }
                OPCODE_F_LOGICALOR => {
                    // Leave a one on the stack if either of the values are positive
                    let f = float_stack.pop();
                    let e = float_stack.pop();
                    int_stack.push((e != 0.0 || f != 0.0) as i32);
                }
                OPCODE_F_LOGICALNOT => {
                    // Perform a logical not of the top value on the stack
                    let f = float_stack.pop();
                    int_stack.push(!(f != 0.0) as i32);
                }
                OPCODE_F_NEGATE => {
                    // Negates the top value on the stack
                    float_stack.apply(|v| -v);
                }
                OPCODE_STRING => {
                    // Returns a pointer to a string...
                    let number = int_stack.pop() as u8 & (MAX_STRING - 1);
                    int_stack.push(run_string(number as u32) as i32);
                }
                OPCODE_STRINGGETNUMBER => {
                    // Returns the first decimal value found in a string...  0 if it doesn't start with one
                    let text = int_stack.pop() as u32;
                    int_stack.push(self.mem.scan_int(text).unwrap_or(0));
                }
                OPCODE_STRINGCLEAR => {
                    // Clears a given string...  Should not be used with token strings...
                    let call_address = int_stack.pop() as u32;
                    self.mem[call_address] = 0;
                    int_stack.push(1);
                }
                OPCODE_STRINGCLEARALL => {
                    // Clears all of the string variables...
                    for number in 0..MAX_STRING as u32 {
                        self.mem[run_string(number)] = 0;
                    }
                    int_stack.push(1);
                }
                OPCODE_STRINGAPPEND => {
                    // Appends some data to a string variable...
                    let [to, from, size] = int_stack.take();
                    self.string_append(to as u32, from as u32, size);
                    int_stack.push(1);
                }
                OPCODE_STRINGCOMPARE => {
                    // Returns TRUE if the strings match
                    let [first, second] = int_stack.take();
                    int_stack.push(self.string_compare(first as u32, second as u32) as i32);
                }
                OPCODE_STRINGLENGTH => {
                    // Returns the length of the string
                    let call_address = int_stack.pop() as u32; // String
                    int_stack.push(self.mem.strlen(call_address));
                }
                OPCODE_STRINGCHOPLEFT => {
                    let [text, count] = int_stack.take();
                    self.string_chop_left(text as u32, count);
                    int_stack.push(1);
                }
                OPCODE_STRINGCHOPRIGHT => {
                    let [text, count] = int_stack.take();
                    self.string_chop_right(text as u32, count);
                    int_stack.push(1);
                }
                OPCODE_STRINGRANDOMNAME => {
                    // Prints a random name from a datafile into a given string location
                    let [to, file] = int_stack.take();
                    let name = self.random_name(file as u32);

                    // Copy the name into the string...  Should be safe to copy all 16 bytes...
                    self.mem.copy(to as u32, name, 16);
                    int_stack.push(1);
                }
                OPCODE_STRINGSANITIZE => {
                    // Removes naughty language from a string
                    // !!!BAD!!!
                    // !!!BAD!!!  Make this work (need for player names & chat text)...  (Chat text done automagically?)
                    // !!!BAD!!!
                    log!("ERROR:   StringSanitize()");
                }
                OPCODE_NETWORKMESSAGE => {
                    // Spits a string into the message buffer...
                    let [speaker, message, class] = int_stack.take();
                    self.network_send_chat(class as u8, speaker as u32, message as u32);
                    int_stack.push(1);
                }
                OPCODE_STRINGLANGUAGE => {
                    let number = int_stack.pop();
                    int_stack.push(self.language_text(number) as i32);
                }
                OPCODE_STRINGUPPERCASE => {
                    // Makes a string uppercase
                    let call_address = int_stack.pop() as u32; // String
                    self.make_uppercase(call_address);
                    int_stack.push(1);
                }
                OPCODE_STRINGAPPENDNUMBER => {
                    let [text, number, size] = int_stack.take();
                    self.string_append_number(text as u32, number, size);
                    int_stack.push(1);
                }
                OPCODE_CALLFUNCTION => {
                    address = self.call_function(address, file_start, &mut int_stack, &mut float_stack);
                }
                OPCODE_RETURNINT => {
                    // End of the script, but may return values for recursion
                    self.script.return_int = int_stack.pop();
                    break true;
                }
                OPCODE_RETURNFLOAT => {
                    // End of the script, but may return values for recursion
                    self.script.return_float = float_stack.pop();
                    break false;
                }
                OPCODE_IFFALSEJUMP => {
                    // Go to a new read address if the top integer isn't TRUE...
                    let i = int_stack.pop();
                    if i != 0 {
                        // Stay where we are...
                        address += 2;
                    } else {
                        // Skip to where the jump says to go
                        address = file_start + self.sdf_read_unsigned_short(address) as u32;
                    }
                }
                OPCODE_JUMP => {
                    // Go to a new read address...
                    address = file_start + self.sdf_read_unsigned_short(address) as u32;
                }
                OPCODE_SQRT => {
                    // Return the square root of the top float value...
                    float_stack.apply(sqrt);
                }
                OPCODE_FILEOPEN => {
                    let [name, mode] = int_stack.take();
                    int_stack.push(self.file_open(name as u32, mode) as i32);
                }
                OPCODE_FILEREADBYTE => {
                    // Returns a value from a file...  File must exist and be big enough...
                    let [file, offset] = int_stack.take();
                    int_stack.push(self.mem[file as u32 + offset as u32] as i32);
                }
                OPCODE_FILEWRITEBYTE => {
                    // Writes a value to a file...  File must exist and be big enough...
                    let [file, offset, value] = int_stack.take();
                    self.mem[file as u32 + offset as u32] = value as u8;
                    int_stack.push(1);
                }
                OPCODE_FILEINSERT => {
                    if DEVTOOL {
                        let [file, offset, data, size] = int_stack.take();
                        int_stack.push(self.sdf_insert_data(file as u32 + offset as u32, data as u32, size) as i32);
                    }
                }
                OPCODE_SPAWN => {
                    // Creates a new object and returns a pointer to its data (for property access)
                    let [kind, script] = int_stack.take();
                    let place = float_stack.take();
                    // No .RUN file given, assume duplicate of current...  Makes spawning particles easier...
                    let script = if script as u32 == NULL { file_start } else { script as u32 };
                    int_stack.push(self.spawn(kind as u8, place, script) as i32);
                }
                OPCODE_GOPOOF => {
                    let kind = int_stack.pop();
                    if kind == POOF_SELF {
                        // Ends the script like a return and destroys the current object...
                        self.script.return_int = 0;
                        self.go_poof(kind);
                        break true;
                    }
                    self.go_poof(kind);
                }
                OPCODE_DISMOUNT => {
                    self.dismount();
                }
                OPCODE_ROLLDICE => {
                    // Return the result of a random dice roll...
                    let [number, sides] = int_stack.take();
                    int_stack.push(self.random_dice(number as u8, sides as u16) as i32);
                }
                OPCODE_PLAYSOUND => {
                    let [file, pitch_skip, volume] = int_stack.take();
                    self.play_object_sound(file as u32, pitch_skip as u16, volume);
                    int_stack.push(1);
                }
                OPCODE_PLAYMEGASOUND => {
                    let [file, pitch_skip, volume, pan, loop_data] = int_stack.take();
                    self.play_mega_sound(file as u32, pitch_skip as u16, volume as u8, pan as u8, loop_data as u32);
                    int_stack.push(1);
                }
                OPCODE_DISTANCESOUND => {
                    let channel_and_volume = int_stack.pop();
                    self.distance_sound(channel_and_volume);
                    int_stack.push(1);
                }
                OPCODE_PLAYMUSIC => {
                    // Plays a music file
                    let [file, start_time, mode] = int_stack.take();
                    self.play_music(file as u32, start_time as u16, mode as u8);
                    int_stack.push(1);
                }
                OPCODE_UPDATEFILES => {
                    let what = int_stack.pop() as u8;
                    if !self.update_files(what) {
                        break false;
                    }
                }
                OPCODE_SIN => {
                    let angle = float_stack.pop(); // angle from 0 to 360...
                    float_stack.push(self.common.sine_table[((angle * 182.04444) as i32 as u16 >> 4) as usize]);
                }
                OPCODE_ACQUIRETARGET => {
                    // Should only be called by particles or characters...
                    let [flags, script] = int_stack.take();
                    let radius = float_stack.pop();
                    int_stack.push(self.acquire_target(flags, script as u32, radius) as i32);
                }
                OPCODE_FINDPATH => {
                    // Modify gotoxy to be better...
                    // Make sure we're dealin' with a character...
                    let mut result = 0;
                    if let Some(ch) = self.current_character() {
                        let (from, goto) = (ch.position().ptr(), ch.goto().ptr());
                        result = self.room_findpath(self.common.roombuffer, from, goto, goto, ch) as i32;
                    }
                    int_stack.push(result);
                }
                OPCODE_BUTTONPRESS => {
                    let [code, button, axis_or_time] = int_stack.take();
                    // Make sure we're dealin' with a character...
                    if let Some(ch) = self.current_character() {
                        self.character_button_function(ch.number(), code as u8, button as u8, axis_or_time as u8);
                    }
                }
                OPCODE_AUTOAIM => {
                    let [spin, team, dexterity, cone, what] = int_stack.take();
                    let speed = float_stack.take();
                    float_stack.push(self.autoaim(what, speed, spin as u16, cone as u16, team as u8, dexterity as u8));
                }
                OPCODE_ROOMHEIGHTXY => {
                    let [x, y] = float_stack.take();
                    float_stack.push(self.room_heightmap_height(self.common.roombuffer, x, y));
                }
                OPCODE_WINDOWBORDER => {
                    let [w, h, side_mask] = int_stack.take();
                    let [x, y] = float_stack.take();
                    let border = int_stack.peek() as u8; // draggable...
                    self.window_border(border, x, y, w, h, side_mask as u16);
                }
                OPCODE_WINDOWSTRING => {
                    let [color, text] = int_stack.take();
                    let [x, y] = float_stack.take();
                    self.window_string(color, x, y, text as u32);
                    int_stack.push(1);
                }
                OPCODE_WINDOWMINILIST => {
                    let [w, h, state, options] = int_stack.take();
                    let [x, y] = float_stack.take();
                    int_stack.push(self.window_mini_list(x, y, w, h, state, options as u32));
                }
                OPCODE_WINDOWSLIDER => {
                    let [w, h, position] = int_stack.take();
                    let [x, y] = float_stack.take();
                    int_stack.push(self.window_slider(x, y, w, h, position));
                }
                OPCODE_WINDOWIMAGE => {
                    let [image, alt_text, state] = int_stack.take();
                    let [x, y, w, h] = float_stack.take();
                    int_stack.push(self.window_image(x, y, w, h, image as u32, alt_text as u32, state));
                }
                OPCODE_WINDOWTRACKER => {
                    // The tracker tool for making .MUS files...
                    let [file, offset, seconds, instrument, volume, pan] = int_stack.take();
                    let [x, y, w, h] = float_stack.take();
                    let mut position = 0;
                    if DEVTOOL {
                        let scale = self.script.script_window_scale;
                        let (x, y) = self.window_place(x, y);
                        let (right, bottom) = (scale * w + x, scale * h + y);
                        position = self.tool_tracker(
                            x,
                            y,
                            right,
                            bottom,
                            file as u32,
                            offset,
                            seconds,
                            instrument,
                            volume,
                            pan as u8,
                        );
                    }
                    int_stack.push(position);
                    self.script.current_object_item += 1;
                }
                OPCODE_WINDOWBOOK => {
                    let [w, h, num_pages, turn, file] = int_stack.take();
                    let [x, y] = float_stack.take();
                    self.window_book(x, y, w, h, num_pages, turn, file as u32);
                    int_stack.push(1);
                }
                OPCODE_WINDOWINPUT => {
                    let [w, text, next_item] = int_stack.take();
                    let [x, y] = float_stack.take();
                    int_stack.push(self.window_input(x, y, w, text as u32, next_item));
                }
                OPCODE_WINDOWEMACS => {
                    if DEVTOOL {
                        let [w, h, cursor, file] = int_stack.take();
                        let [x, y] = float_stack.take();
                        int_stack.push(self.window_emacs(x, y, w, h, cursor, file as u32));
                    }
                }
                OPCODE_WINDOWMEGAIMAGE => {
                    let [color, alpha, image] = int_stack.take();
                    let texture = float_stack.take();
                    let corners = [(); 4].map(|_| float_stack.take());
                    let [last, third, second, first] = corners;
                    self.window_mega_image([first, second, third, last], texture, color, alpha, image as u32);
                    int_stack.push(1);
                }
                OPCODE_WINDOW3DSTART => {
                    int_stack.pop(); // Detail level override  !!!BAD!!!  Unused...
                    let [x, y, w, h] = float_stack.take();
                    self.window_3d_start(x, y, w, h);
                    int_stack.push(1);
                }
                OPCODE_WINDOW3DEND => {
                    self.window_3d_end();
                    int_stack.push(1);
                }
                OPCODE_WINDOW3DPOSITION => {
                    let kind = int_stack.pop() as u8;
                    let [x, y, z] = float_stack.take();
                    self.window_3d_position(kind, x, y, z);
                    int_stack.push(1);
                }
                OPCODE_WINDOW3DMODEL => {
                    let [mode, slot, frame, alpha] = int_stack.take();
                    if self.window_3d_model(mode as u8, slot, frame as u16, alpha as u8) {
                        int_stack.push(1);
                    }
                }
                OPCODE_MODELASSIGN => {
                    // Set the color and textures for a given character or window...
                    let [place, value] = int_stack.take();
                    let (place, value) = (place as u32, value as u32);
                    if value != NULL && self.sdf_find_index_by_data(value) != 65535 {
                        self.model_slot_set_ptr(place, value);
                    } else {
                        // Color or other non-pointer value — store raw
                        self.mem.set_u32(place, value);
                    }
                }
                OPCODE_PARTICLEBOUNCE => {
                    // Reflects a particle off collision_normal_xyz, changing its velocities...
                    // !!!BAD!!!
                    // !!!BAD!!!  Should probably axe this...
                    // !!!BAD!!!
                    int_stack.push(1);
                }
                OPCODE_WINDOWEDITKANJI => {
                    // Scripted vector font tool...
                    let [edit_mode, kanji] = int_stack.take();
                    let [x, y, scale] = float_stack.take();
                    if DEVTOOL {
                        let scale = scale * self.script.script_window_scale;
                        let (x, y) = self.window_place(x, y);
                        self.tool_kanjiedit(kanji as u16, x, y, scale, edit_mode as u16);
                    }
                }
                OPCODE_WINDOW3DROOM => {
                    let [srf_file, color, rotation, mode] = int_stack.take();
                    let center = float_stack.take();
                    self.window_3d_room(center, srf_file as u32, color, rotation as u16, mode);
                }
                OPCODE_INDEXISLOCALPLAYER => {
                    let character = int_stack.pop();
                    int_stack.push(self.is_local_player(character) as i32);
                }
                OPCODE_FINDBINDING => {
                    let number = self.mem.get(self.current_object().binding());
                    int_stack.push(self.character_by_number(number as i32) as i32);
                }
                OPCODE_FINDTARGET => {
                    let number = self.mem.get(self.current_object().target());
                    int_stack.push(self.character_by_number(number as i32) as i32);
                }
                OPCODE_FINDOWNER => {
                    let number = self.mem.get(self.current_object().owner());
                    int_stack.push(self.character_by_number(number as i32) as i32);
                }
                OPCODE_FINDINDEX => {
                    // Returns 0-MAX_CHARACTER, given a pointer to character data...
                    // Returns 0-MAX_PARTICLE, given a pointer to particle data...
                    // Returns 65535 if bad...
                    let object = int_stack.pop() as u32;
                    let character = Character::from_ptr(object).map(|ch| ch.number());
                    let number = character.or_else(|| Particle::from_ptr(object).map(|part| part.number()));
                    int_stack.push(number.map_or(65535, |number| number as i32));
                }
                OPCODE_FINDBYINDEX => {
                    let number = int_stack.pop();
                    int_stack.push(self.character_by_number(number) as i32);
                }
                OPCODE_FINDWINDOW => {
                    let [character, script] = int_stack.take();
                    int_stack.push(self.find_window(script as u32, character) as i32);
                }
                OPCODE_FINDPARTICLE => {
                    let number = int_stack.pop();
                    int_stack.push(self.particle_by_number(number) as i32);
                }
                OPCODE_ATTACHTOTARGET => {
                    // Attaches a particle to its target (for stickin' arrows in characters...)
                    // If bone_type is TRUE, the particle attaches to the best non-standard bone of the
                    // character (for stickin' attack particles to a weapon)
                    let bone_type = int_stack.pop(); // The bone type to attach to (0 for standard bones, 1 or 2 for left/right weapons, 255 for special attach-to-vertex thing...)
                    let mut result = 0;
                    if let Some(part) = self.current_particle() {
                        let target = self.mem.get(part.target());
                        if target < MAX_CHARACTER {
                            result = self.particle_attach_to_character(part.number(), target, bone_type as u8) as i32;
                        }
                    }
                    int_stack.push(result);
                }
                OPCODE_GETDIRECTION => {
                    let [x, y] = float_stack.take();
                    int_stack.push(self.direction_to(x, y));
                }
                OPCODE_DAMAGETARGET => {
                    let [kind, amount, wound] = int_stack.take();
                    self.damage_target(kind as u8, amount as u16, wound as u16);
                }
                OPCODE_EXPERIENCEFUNCTION => {
                    let [target, kind, amount, to_enemies] = int_stack.take();
                    int_stack.push(self.give_experience(target, kind as u8, amount as i16, to_enemies != 0));
                }
                _ => {
                    // If it got here, the opcode is an operand value of some type...
                    // Figure out what type and push it to the appropriate stack...
                    let value = if opcode & 224 == 224 {
                        self.script_number(opcode & 31, &mut address, file_start)
                    } else {
                        let place = self.script_place(opcode, &mut address, &variables);
                        if let Place::Invalid(_) = place {
                            log!("ERROR:  Invalid opcode 0x{:02x} at 0x{:04x}", opcode as u32, address - file_start);
                        }
                        self.place_value(place, &variables)
                    };
                    match value {
                        Some(Number::Int(value)) => int_stack.push(value),
                        Some(Number::Float(value)) => float_stack.push(value),
                        None => {}
                    }
                }
            }
        }
    }

    /// Reads which variable or property a command is about.
    fn next_place(&self, address: &mut Ptr, variables: &Variables) -> Place {
        let code = self.mem[*address];
        *address += 1;
        self.script_place(code, address, variables)
    }

    /// Adds something to a variable or property, and gives back what it was before.
    fn step_place(&mut self, place: Place, amount: i32, command: &str, variables: &mut Variables) -> Number {
        self.add_to_place(place, amount, variables).unwrap_or_else(|| {
            log!("ERROR:  Invalid variable for {command} command");
            Number::Int(0)
        })
    }

    /// Calls a function, maybe of another file, and leaves its result on the stack.  After the command there's
    /// where the function starts, where to go on, which arguments the function has, and the number of the file.
    /// Returns where to go on.
    fn call_function(
        &mut self,
        address: Ptr,
        file_start: Ptr,
        int_stack: &mut Stack<i32>,
        float_stack: &mut Stack<f32>,
    ) -> Ptr {
        let [function, next, kinds, file] = [0, 4, 8, 12].map(|i| self.sdf_read_unsigned_int(address + i));
        let file = if file < 65535 { self.sdf_get_file_data(file as i32) } else { NULL };
        let in_file = |offset| if offset != 0 && file != NULL { file + offset } else { NULL };
        let function = in_file(function);

        // Count args in argument list...  A function that wasn't found doesn't have one
        let mut num_int_args = 0;
        let mut num_float_args = 0;
        let kinds = in_file(kinds);
        if kinds != NULL {
            for kind in self.mem.cstr(kinds) {
                if *kind == VAR_INT {
                    num_int_args += 1;
                } else {
                    num_float_args += 1;
                }
            }
        }

        // Decrease stacks as if we were popping args
        int_stack.drop(num_int_args);
        float_stack.drop(num_float_args);

        // Copy arguments to a seperate data area...
        let stack = self.mem.enter();
        let int_args = self.mem.alloca(64); // [i32; 16]
        let float_args = self.mem.alloca(64); // [f32; 16]
        for i in 0..num_int_args {
            self.mem.set_i32(int_args + i as u32 * 4, int_stack.above(i));
        }
        for i in 0..num_float_args {
            self.mem.set_f32(float_args + i as u32 * 4, float_stack.above(i));
        }

        // Call function with information about the arguments it was given...
        if function == NULL {
            // Not the best way to handle an error...
            int_stack.push(0);
            float_stack.push(0.0);
        } else if self.run_script(function, file, num_int_args, int_args, num_float_args, float_args) {
            int_stack.push(self.script.return_int);
        } else {
            float_stack.push(self.script.return_float);
        }
        self.mem.leave(stack);
        file_start + next
    }
}

/// Operands of a running script.  The head wraps around, like the original byte sized index.
struct Stack<T> {
    values: [T; 256],
    head: u8,
}

impl<T: Copy + Default + std::fmt::Display> Stack<T> {
    fn new() -> Self {
        Stack { values: [T::default(); 256], head: 0 }
    }

    fn push(&mut self, value: T) {
        self.values[self.head as usize] = value;
        self.head += 1;
    }

    fn pop(&mut self) -> T {
        self.head -= 1;
        self.values[self.head as usize]
    }

    /// Takes several values out, in the order in which they were put in.
    fn take<const N: usize>(&mut self) -> [T; N] {
        let mut values = [T::default(); N];
        for value in values.iter_mut().rev() {
            *value = self.pop();
        }
        values
    }

    fn peek(&self) -> T {
        self.values[(self.head - 1) as usize]
    }

    /// Replaces the top value.
    fn apply(&mut self, f: impl FnOnce(T) -> T) {
        let top = (self.head - 1) as usize;
        self.values[top] = f(self.values[top]);
    }

    /// Removes the top values.  They can still be read with [`Stack::above`].
    fn drop(&mut self, count: u8) {
        self.head -= count;
    }

    /// A value that's past the top.
    fn above(&self, offset: u8) -> T {
        self.values[(self.head + offset) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_function_of_another_script_keeps_the_item_number() {
        // A script whose Event() looks for a window
        let mut game = Box::<Game>::default();
        let script = game.mem.malloc(128);
        game.mem[script + FAST_FUNCTION_EVENT + 1] = 64;
        let code = [128, 128, OPCODE_FINDWINDOW, OPCODE_RETURNINT];
        game.mem.slice_mut(script + 64, 4).copy_from_slice(&code);

        let window = Window::nth(2).ptr();
        game.script.current_object_data = window;
        game.script.current_object_item = 101;
        game.script.return_int = -1;
        game.run_script_function(script, FAST_FUNCTION_EVENT, Window::nth(5).ptr());

        assert_eq!(game.script.return_int, 0, "the function has to run");
        assert_eq!(game.script.current_object_data, window);
        assert_eq!(game.script.current_object_item, 101);
    }

    #[test]
    fn a_text_without_a_number_is_0() {
        let mut game = Box::<Game>::default();
        let script = game.mem.malloc(64);
        let code = [227, 42, OPCODE_EQUALS, 129, 128, OPCODE_STRINGGETNUMBER, OPCODE_RETURNINT];
        game.mem.slice_mut(script, code.len() as u32).copy_from_slice(&code);
        let text = game.mem.malloc(16);
        let argument = game.mem.malloc(4);
        game.mem.set_i32(argument, text as i32);
        for (value, number) in [("", 0), ("abc", 0), ("7", 7), ("-12 a", -12)] {
            game.mem.set_str(text, value);
            assert!(game.run_script(script, script, 1, argument, 0, NULL));
            assert_eq!(game.script.return_int, number, "from {value:?}");
        }
    }

    #[test]
    fn a_function_that_isnt_there_takes_nothing() {
        let mut game = Box::<Game>::default();
        let script = game.mem.malloc(64);
        let mut code = vec![192, OPCODE_CALLFUNCTION];
        for number in [0u32, 18, 0, 65535] {
            code.extend(number.to_be_bytes());
        }
        code.extend([OPCODE_F_ADD, OPCODE_RETURNFLOAT]);
        game.mem.slice_mut(script, code.len() as u32).copy_from_slice(&code);
        let float = game.mem.malloc(4);
        game.mem.set_f32(float, 2.5);

        assert!(!game.run_script(script, script, 0, NULL, 1, float), "it has to return a float");
        assert_eq!(game.script.return_float, 2.5, "the result is a 0 on top of what was there");
    }

    /// 20 characters, each with 2 particles stuck to it, and some windows.
    fn full_game(windows: u16) -> Box<Game> {
        let mut game = Box::<Game>::default();
        game.object.main_character_on[..20].fill(1);
        game.object.main_particle_on[..40].fill(1);
        for i in 0..40 {
            game.mem.set(Particle::nth(i).flags(), PART_STUCK_ON);
            game.mem.set(Particle::nth(i).stuck_to(), i as u16 / 2);
        }
        let script = game.mem.malloc(128);
        for i in 0..windows as usize {
            game.object.main_window_order[i] = i as _;
            game.object.main_window_script_start[i] = script;
        }
        game.object.main_used_window_count = windows as _;
        game
    }

    /// Runs GoPoof(), and tells which characters and particles are gone, and how many windows are left.
    fn poof(game: &mut Game, kind: i32, object: Ptr) -> (Vec<usize>, Vec<usize>, usize) {
        let script = game.mem.malloc(16);
        game.mem.set_i32(script, kind);
        let code = [128, OPCODE_GOPOOF, 128, OPCODE_RETURNINT];
        game.mem.slice_mut(script + 4, 4).copy_from_slice(&code);
        game.script.current_object_data = object;
        game.run_script(script + 4, script, 1, script, 0, NULL);
        let gone = |on: &[u8]| (0..on.len()).filter(|i| on[*i] == 0).collect();
        let object = &game.object;
        let (characters, particles) = (&object.main_character_on[..20], &object.main_particle_on[..40]);
        (gone(characters), gone(particles), object.main_used_window_count as usize)
    }

    #[test]
    fn go_poof_only_destroys_what_it_is_told_to() {
        // Whatever the number of the character is
        for i in 0..20 {
            let stuck = vec![i * 2, i * 2 + 1];
            let object = Character::nth(i as u32);
            assert_eq!(poof(&mut full_game(5), POOF_STUCK_PARTICLES, object.ptr()), (vec![], stuck.clone(), 5));

            let mut game = full_game(5);
            let other = Character::nth(30);
            game.mem.set(other.target(), i as u16);
            assert_eq!(poof(&mut game, POOF_TARGET_STUCK_PARTICLES, other.ptr()), (vec![], stuck.clone(), 5));
            assert_eq!(poof(&mut game, POOF_TARGET, other.ptr()), (vec![i], stuck, 5));
        }
        // And however many windows there are
        for windows in 1..=MAX_WINDOW as u16 {
            let window = Window::nth(0).ptr();
            let result = poof(&mut full_game(windows), WARN_ALL_OTHER_WINDOWS, window);
            assert_eq!(result, (vec![], vec![], windows as usize));
            assert_eq!(poof(&mut full_game(windows), POOF_ALL_OTHER_WINDOWS, window), (vec![], vec![], 1));
        }
    }
}
