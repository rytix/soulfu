// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::prelude::*;

pub const UPDATE_END: u8 = 1;
pub const UPDATE_RECOMPILE: u8 = 2;
pub const UPDATE_SDFSAVE: u8 = 3;
pub const UPDATE_SDFREORGANIZE: u8 = 4;
pub const WIN_CAMERA: u8 = 0;
pub const WIN_TARGET: u8 = 1;
pub const WIN_LIGHT: u8 = 2;
pub const WIN_ORTHO: u8 = 3;
pub const WIN_FRUSTUM: u8 = 4;
pub const POOF_SELF: i32 = 0;
pub const POOF_TARGET: i32 = 1;
pub const POOF_ALL_OTHER_WINDOWS: i32 = 2;
pub const WARN_ALL_OTHER_WINDOWS: i32 = 3;
pub const POOF_STUCK_PARTICLES: i32 = 4;
pub const POOF_TARGET_STUCK_PARTICLES: i32 = 5;
pub const POOF_ALL_PARTICLES: i32 = 6;
pub const POOF_ALL_CHARACTERS: i32 = 7;
pub const ALPHA_LIGHT: i32 = 512;
pub const FILE_EXPORT: i32 = 1;
pub const FILE_IMPORT: i32 = 2;
pub const FILE_DELETE: i32 = 3;
pub const FILE_MAKENEW: i32 = 4;
pub const FILE_SIZE: i32 = 5;
pub const AUTOAIM_TARGET: i32 = 3;
pub const AUTOAIM_CRUNCH: i32 = 4;
pub const AUTOAIM_CRUNCH_BALLISTIC: u8 = 5;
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
    pub window3d_x: f32,
    pub window3d_y: f32,
    pub window3d_w: f32,
    pub window3d_h: f32,
    pub window3d_order: u8,
    pub number_string: [u8; 256],
    pub fast_run_offset: i32,
    pub emacs_buffer_size: i32,
    pub emacs_buffer_write: i32,
    pub emacs_return_count: i32,
    pub global_luck_timer: u16,
    pub script_point: [[f32; 2]; 4],
    pub script_texpoint: [[f32; 2]; 4],
    /// Set by run_script...  Only valid if return_int_is_set == TRUE
    pub return_int: i32,
    /// Set by run_script...  Only valid if return_int_is_set == FALSE
    pub return_float: f32,
    pub global_keep_item: i32,
    /// What was written to saved games.  It never goes back to 0, so it counts all of them...
    pub saved_bytes: i32,
    pub autoaim_velocity_xyz: [f32; 3],
    pub autoaim_target: u16,
    pub script_temp_e: f32,
    pub script_temp_f: f32,
    pub script_temp_y: f32,
    pub script_temp_i: i32,
    pub script_temp_j: i32,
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
            window3d_x: 0.0,
            window3d_y: 0.0,
            window3d_w: 0.0,
            window3d_h: 0.0,
            window3d_order: 0,
            number_string: [0; 256],
            fast_run_offset: 0,
            emacs_buffer_size: 0,
            emacs_buffer_write: 0,
            emacs_return_count: 0,
            global_luck_timer: 0,
            script_point: [[0.0; 2]; 4],
            script_texpoint: [[0.0; 2]; 4],
            return_int: 0,
            return_float: 0.0,
            global_keep_item: 0,
            saved_bytes: 0,
            autoaim_velocity_xyz: [0.0; 3],
            autoaim_target: 0,
            script_temp_e: 0.0,
            script_temp_f: 0.0,
            script_temp_y: 0.0,
            script_temp_i: 0,
            script_temp_j: 0,
            enchant_cursor_active: false,
            script_window_scale: 6.0,
            looking_for_fast_function: false,
            fast_function_found: 0,
        }
    }
}

impl Game {
    /// Runs a function of another script, in the middle of the current one.
    ///
    /// The other script may change `script_temp_i` too, and then the current script gets back a wrong
    /// item number.  The original did the same.
    pub fn run_script_function(&mut self, script: Ptr, function: u32, object: Ptr) {
        let current_object = self.script.current_object_data;
        self.script.script_temp_i = self.script.current_object_item as i32;
        self.fast_run_script(script, function, object);
        self.script.current_object_data = current_object;
        self.script.current_object_item = self.script.script_temp_i as u16;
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

    pub fn autoaim_helper(
        &mut self,
        speed_xy: f32,
        mut speed_z: f32,
        spin: u16,
        team: u8,
        mut dexterity: u8,
        cone: u16,
        height: u8,
        function: u8,
    ) {
        // !!!BAD!!!
        // !!!BAD!!!
        // !!!BAD!!! Replace all sin() and cos() calls...
        // !!!BAD!!!
        // !!!BAD!!!
        // First find the random velocity...  Do that by picking a random angle within the cone...
        let mut i = self.random_number() as u16;
        i <<= 8;
        i |= self.random_number() as u16;
        let mut random_angle: u16;
        if cone > 0 {
            random_angle = i % cone;
        } else {
            random_angle = 0;
        }
        random_angle = spin + random_angle - (cone >> 1);
        // We've now got our random angle...  Convert to cartesian and scale...
        let mut float_angle = random_angle as f32 * 0.0000958737992429;
        let mut random_velocity_xyz: [f32; 3] = [0.0; 3];
        random_velocity_xyz[X] = cos(float_angle) * speed_xy;
        random_velocity_xyz[Y] = sin(float_angle) * speed_xy;
        if function == AUTOAIM_CRUNCH_BALLISTIC {
            speed_z *= 0.01745329; // Speed Z specifies maximum angle (in degrees...)
            float_angle = 0.78539805; // 45 degrees...
            if float_angle > speed_z {
                float_angle = speed_z;
            }
            random_velocity_xyz[Z] = speed_xy * sin(float_angle);
            float_angle = cos(float_angle);
            random_velocity_xyz[X] *= float_angle;
            random_velocity_xyz[Y] *= float_angle;
        } else {
            random_velocity_xyz[Z] = 0.0;
        }
        self.script.autoaim_target = MAX_CHARACTER;
        let mut distance_xyz: [f32; 3] = [0.0; 3];
        let mut precise_velocity_xyz: [f32; 3] = [0.0; 3];
        let mut left_normal_xy: [f32; 2] = [0.0; 2];
        let mut right_normal_xy: [f32; 2] = [0.0; 2];

        // Now find the precise angle...
        if dexterity == 0 {
            // Don't do funky thing, since our dexterity is so low...
            precise_velocity_xyz[X] = 0.0;
            precise_velocity_xyz[Y] = 0.0;
            precise_velocity_xyz[Z] = 0.0;
        } else {
            // Find the best target within the cone of attack...
            let mut best_distance: f32 = 99999999.0;
            let object = self.current_object();

            // Define the cone as two planes passing through our start location...  Each
            // plane has a different x,y normal...  Target is within' cone if dot product
            // is positive for each plane...  More like a wedge than a cone...
            let left_angle = spin - (cone >> 1);
            float_angle = left_angle as f32 * 0.0000958737992429;
            left_normal_xy[X] = -sin(float_angle);
            left_normal_xy[Y] = cos(float_angle);

            let right_angle = spin + (cone >> 1);
            float_angle = right_angle as f32 * 0.0000958737992429;
            right_normal_xy[X] = sin(float_angle);
            right_normal_xy[Y] = -cos(float_angle);

            // Now go through all characters in the room, looking for a target...
            for i in 0..MAX_CHARACTER {
                if self.object.main_character_on[i as usize] != 0 {
                    let target_ch = Character::nth(i as u32);
                    if self.mem[target_ch.team()] != team
                        && self.mem[target_ch.action()] != ACTION_RIDE
                        && (self.mem[target_ch.action()] < ACTION_KNOCK_OUT_BEGIN
                            || self.mem[target_ch.action()] > ACTION_KNOCK_OUT_END
                            || team != TEAM_GOOD)
                        && self.mem.get(target_ch.flags()) & CHAR_NO_COLLISION == 0
                    {
                        // Looks like a valid character, but is it closer than our best one?
                        distance_xyz[X] = self.mem.get(target_ch.x()) - self.mem.get(object.x());
                        distance_xyz[Y] = self.mem.get(target_ch.y()) - self.mem.get(object.y());
                        distance_xyz[Z] = self.mem.get(target_ch.z()) - self.mem.get(object.z());
                        let mut distance = distance_xyz[X] * distance_xyz[X]
                            + distance_xyz[Y] * distance_xyz[Y]
                            + distance_xyz[Z] * distance_xyz[Z] * 0.2; // Actually distance squared, but that should be good enough for what we're doin'...
                        if self.mem[target_ch.team()] == TEAM_NEUTRAL {
                            // Neutral targets are not as important as enemies...
                            distance += 4.0;
                            distance *= 4.0;
                        }
                        if (self.mem.get(target_ch.z()) + self.mem[target_ch.height()] as f32)
                            < self.room.room_water_level
                            && self.mem.get(object.z()) > self.room.room_water_level
                        {
                            // Targets below water are not important if character is above water...
                            distance = best_distance + 1.0;
                        }
                        if distance < best_distance {
                            // It's pretty darn close, but is it within our cone?
                            let left_dot = distance_xyz[X] * left_normal_xy[X] + distance_xyz[Y] * left_normal_xy[Y];
                            let right_dot = distance_xyz[X] * right_normal_xy[X] + distance_xyz[Y] * right_normal_xy[Y];
                            if left_dot > 0.0 && right_dot > 0.0 {
                                // It is...  In fact, it's our best so far...
                                self.script.autoaim_target = i;
                                best_distance = distance;
                            }
                        }
                    }
                }
            }

            precise_velocity_xyz[Z] = random_velocity_xyz[Z];
            if self.script.autoaim_target < MAX_CHARACTER {
                // We found a target to aim at...
                let target_ch = Character::nth(self.script.autoaim_target as u32);

                distance_xyz[X] = self.mem.get(target_ch.x()) - self.mem.get(object.x());
                distance_xyz[Y] = self.mem.get(target_ch.y()) - self.mem.get(object.y());
                distance_xyz[Z] = self.mem.get(target_ch.z()) - self.mem.get(object.z())
                    + (self.mem[target_ch.height()] as i16 as i32 - height as i16 as i32) as f32 * 0.5;
                let mut distance = sqrt(
                    distance_xyz[X] * distance_xyz[X]
                        + distance_xyz[Y] * distance_xyz[Y]
                        + distance_xyz[Z] * distance_xyz[Z],
                );

                // Figger number of frames til we hit...
                let mut frames: f32 = 1.0;
                if speed_xy > 0.0 {
                    // Determine number of frames...
                    frames = distance / speed_xy;

                    // Lead the target by that many frames...  Only lead in xy...
                    distance_xyz[X] = self.mem.get(target_ch.x()) - self.mem.get(object.x())
                        + self.mem.get(target_ch.velocity_x()) * frames;
                    distance_xyz[Y] = self.mem.get(target_ch.y()) - self.mem.get(object.y())
                        + self.mem.get(target_ch.velocity_y()) * frames;
                    distance = sqrt(
                        distance_xyz[X] * distance_xyz[X]
                            + distance_xyz[Y] * distance_xyz[Y]
                            + distance_xyz[Z] * distance_xyz[Z],
                    );

                    // Recalculate number of frames to hit lead position
                    frames = distance / speed_xy;
                }

                // Find the xy velocity vector...
                distance = sqrt(distance_xyz[X] * distance_xyz[X] + distance_xyz[Y] * distance_xyz[Y]);
                if distance > 0.0 {
                    distance_xyz[X] /= distance;
                    distance_xyz[Y] /= distance;
                }
                precise_velocity_xyz[X] = distance_xyz[X] * speed_xy;
                precise_velocity_xyz[Y] = distance_xyz[Y] * speed_xy;

                // Now figger the z velocity...
                if distance > 0.0 && speed_xy > 0.0 {
                    if function == AUTOAIM_CRUNCH_BALLISTIC {
                        // Simple ballistics calculation...  More complicated ones seemed to not
                        // work as well...
                        float_angle = distance_xyz[Z] / distance;
                        float_angle = atan(float_angle);
                        float_angle += frames * 0.030 / speed_xy;
                        if distance_xyz[Z] < distance && float_angle > 0.78539805 {
                            // Arc at 45' for maximum range...
                            float_angle = 0.78539805;
                        }

                        // Limit our firing angle based on the supplied argument...
                        // Also calculate the final xyz velocities...
                        if float_angle > speed_z {
                            float_angle = speed_z;
                        }
                        if float_angle < -speed_z {
                            float_angle = -speed_z;
                        }
                        precise_velocity_xyz[Z] = speed_xy * sin(float_angle);
                        float_angle = cos(float_angle);
                        precise_velocity_xyz[X] *= float_angle;
                        precise_velocity_xyz[Y] *= float_angle;
                    } else {
                        // Simple z velocity calculation...
                        // Z velocity is z distance over number of game frames it'll take to hit...
                        precise_velocity_xyz[Z] = distance_xyz[Z] / frames;

                        // Limit the z velocity...
                        precise_velocity_xyz[Z] = precise_velocity_xyz[Z].max(-speed_z).min(speed_z);
                    }
                }
            } else {
                // No target, so just try to shoot as straight as possible...
                float_angle = spin as f32 * 0.0000958737992429;
                precise_velocity_xyz[X] = cos(float_angle) * speed_xy;
                precise_velocity_xyz[Y] = sin(float_angle) * speed_xy;
                if function == AUTOAIM_CRUNCH_BALLISTIC {
                    // We're arc'ing at 45' for maximum range...
                    float_angle = 0.78539805; // 45 degrees...
                    if float_angle > speed_z {
                        float_angle = speed_z;
                    }
                    precise_velocity_xyz[Z] = speed_xy * sin(float_angle);
                    float_angle = cos(float_angle);
                    precise_velocity_xyz[X] *= float_angle;
                    precise_velocity_xyz[Y] *= float_angle;
                }
            }
        }

        // Now use our dexterity to give us a weighted average between random and precise...
        // 50 dexterity is as good as it gets for aiming...
        if dexterity > 50 {
            dexterity = 50;
        }
        let percent = dexterity as f32 / 50.0;
        let inverse = 1.0 - percent;
        self.script.autoaim_velocity_xyz[X] = random_velocity_xyz[X] * inverse + precise_velocity_xyz[X] * percent;
        self.script.autoaim_velocity_xyz[Y] = random_velocity_xyz[Y] * inverse + precise_velocity_xyz[Y] * percent;
        self.script.autoaim_velocity_xyz[Z] = precise_velocity_xyz[Z];
        // Don't do randomized z vel...  Makes it too hard...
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

    /// This function runs a script, starting with whatever opcode is at address.
    pub fn run_script(
        &mut self,
        mut address: Ptr,
        file_start: Ptr,
        mut num_int_args: u8,
        int_arg_stack: Ptr,
        mut num_float_args: u8,
        float_arg_stack: Ptr,
    ) -> bool {
        let stack = self.mem.enter();
        let int_argument = self.mem.alloca(64); // [i32; 16]
        let float_argument = self.mem.alloca(64); // [f32; 16]
        let tex_block = self.mem.alloca(20); // [Ptr; 5]
        let mut int_variable: [i32; 32] = [0; 32];

        // Read in data from the arguments...
        for i in 0..num_int_args as i32 {
            int_variable[i as usize] = self.mem.i32(int_arg_stack + i as u32 * 4);
        }
        let mut float_variable: [f32; 32] = [0.0; 32];
        let mut i: i32 = 0;
        while i < num_float_args as i32 {
            float_variable[i as usize] = self.mem.f32(float_arg_stack + i as u32 * 4);
            i += 1;
        }

        // Reset the stacks...
        let mut int_stack = Stack::<i32>::new();
        let mut float_stack = Stack::<f32>::new();

        // Keep going until we hit a return...
        let mut keepgoing: i8 = 1;
        let mut f: f32;
        let mut e: f32;
        let mut return_int_is_set: bool = false;
        let mut call_address: Ptr;
        let mut return_address: Ptr;
        let mut arg_address: Ptr;
        let mut file_address: Ptr;
        while keepgoing != 0 {
            // Read the opcode
            let mut opcode = self.mem[address];
            address += 1;
            // Handle what it does....
            'sw1: {
                match opcode {
                    OPCODE_EQUALS => {
                        // Put top value from int stack into the given variable (1 byte extension)
                        i = int_stack.peek();
                        opcode = self.mem[address];
                        address += 1;
                        // Put the data into one of the variables...
                        match opcode & 224 {
                            128 => {
                                // Left operand is an integer variable...
                                int_variable[(opcode & (MAX_VARIABLE - 1)) as usize] = i;
                            }
                            160 => {
                                // It's a property...  Get our memory address from the variable...
                                arg_address = int_variable[(opcode & (MAX_VARIABLE - 1)) as usize] as u32;

                                // Then get the property number from the extension...
                                opcode = self.mem[address];
                                address += 1;

                                // Offset the arg_address to the correct memory location...
                                arg_address += self.object.property_offset[opcode as usize] as u32;
                                match self.object.property_type[opcode as usize] {
                                    VAR_INT => {
                                        // Change the integer value at arg_address...
                                        self.mem.set_i32(arg_address, i);
                                    }
                                    b'P' => {
                                        // 64-bit: store file data pointer as model_slot (file_num+1)
                                        self.model_slot_set_ptr(arg_address, i as u32);
                                    }
                                    VAR_FLOAT => {
                                        // Change the float value at arg_address...
                                        self.mem.set_f32(arg_address, i as f32);
                                    }
                                    VAR_BYTE => {
                                        // Change the byte value at arg_address...
                                        self.mem[arg_address] = i as u8;
                                    }
                                    VAR_WORD => {
                                        // Change the word value at arg_address...
                                        self.mem.set_u16(arg_address, i as u16);
                                    }
                                    VAR_STRING => {
                                        // Copy up to 15 bytes from a string token/variable
                                        call_address = i as u32;

                                        // Now read the values...
                                        i = 0;
                                        while i < 15 && self.mem[call_address] != 0 {
                                            self.mem[arg_address] = self.mem[call_address];
                                            arg_address += 1;
                                            call_address += 1;
                                            i += 1;
                                        }
                                        self.mem[arg_address] = 0;
                                    }
                                    VAR_TEXT => {
                                        // Copy up to 63 bytes from a string token/variable
                                        call_address = i as u32;

                                        // Now read the values...
                                        i = 0;
                                        while i < 63 && self.mem[call_address] != 0 {
                                            self.mem[arg_address] = self.mem[call_address];
                                            arg_address += 1;
                                            call_address += 1;
                                            i += 1;
                                        }
                                        self.mem[arg_address] = 0;
                                    }
                                    _ => {}
                                }
                            }
                            192 => {
                                // Left operand is a float variable...
                                float_variable[(opcode & (MAX_VARIABLE - 1)) as usize] = i as f32;
                            }
                            _ => {
                                // It shouldn't ever get here...
                                log!("ERROR:  Invalid variable {} for equals command", opcode);
                            }
                        }
                    }
                    OPCODE_ADD => {
                        // Add the top value on the stack to the next to top value
                        i = int_stack.pop();
                        int_stack.apply(|v| v + i);
                    }
                    OPCODE_SUBTRACT => {
                        // Subtract the top value on the stack from the next to top value
                        i = int_stack.pop();
                        int_stack.apply(|v| v - i);
                    }
                    OPCODE_MULTIPLY => {
                        // Multiply the top value on the stack with the next to top value
                        i = int_stack.pop();
                        int_stack.apply(|v| v * i);
                    }
                    OPCODE_DIVIDE => {
                        // Divide the next to top value on the stack by the top value
                        i = int_stack.pop();
                        if i != 0 {
                            int_stack.apply(|v| v / i);
                        }
                    }
                    OPCODE_INCREMENT => {
                        // Increment a variable...  1 byte extension follows...
                        opcode = self.mem[address];
                        address += 1;
                        // Put the data into one of the variables...
                        match opcode & 224 {
                            128 => {
                                // Integer variable...
                                i = {
                                    let t1 = int_variable[(opcode & (MAX_VARIABLE - 1)) as usize];
                                    int_variable[(opcode & (MAX_VARIABLE - 1)) as usize] += 1;
                                    t1
                                };
                            }
                            160 => {
                                // It's a property...  Get our memory address from the variable...
                                arg_address = int_variable[(opcode & (MAX_VARIABLE - 1)) as usize] as u32;

                                // Then get the property number from the extension...
                                opcode = self.mem[address];
                                address += 1;

                                // Offset the arg_address to the correct memory location...
                                arg_address += self.object.property_offset[opcode as usize] as u32;
                                match self.object.property_type[opcode as usize] {
                                    VAR_INT => {
                                        // Change the integer value at arg_address...
                                        i = {
                                            let t2 = self.mem.i32(arg_address);
                                            self.mem.set_i32(arg_address, self.mem.i32(arg_address) + 1);
                                            t2
                                        };
                                    }
                                    VAR_FLOAT => {
                                        // Change the float value at arg_address...
                                        i = {
                                            let t3 = self.mem.f32(arg_address) as i32;
                                            self.mem.set_f32(arg_address, self.mem.f32(arg_address) + 1.0);
                                            t3
                                        };
                                    }
                                    VAR_BYTE => {
                                        // Change the byte value at arg_address...
                                        i = {
                                            let t4 = self.mem[arg_address] as i32;
                                            self.mem[arg_address] += 1;
                                            t4
                                        };
                                    }
                                    VAR_WORD => {
                                        // Change the word value at arg_address...
                                        i = {
                                            let t5 = self.mem.u16(arg_address) as i32;
                                            self.mem.set_u16(arg_address, self.mem.u16(arg_address) + 1);
                                            t5
                                        };
                                    }
                                    _ => {
                                        // No effect on strings and text...
                                        log!("ERROR:  Invalid variable for increment command");
                                        i = 0;
                                    }
                                }
                            }
                            192 => {
                                // Float variable...
                                i = {
                                    let t6 = float_variable[(opcode & (MAX_VARIABLE - 1)) as usize] as i32;
                                    float_variable[(opcode & (MAX_VARIABLE - 1)) as usize] += 1.0;
                                    t6
                                };
                            }
                            _ => {
                                // It shouldn't ever get here...
                                log!("ERROR:  Invalid variable for increment command");
                                i = 0;
                            }
                        }
                        int_stack.push(i);
                    }
                    OPCODE_DECREMENT => {
                        // Decrement a variable...  1 byte extension follows...
                        opcode = self.mem[address];
                        address += 1;
                        // Put the data into one of the variables...
                        match opcode & 224 {
                            128 => {
                                // Integer variable...
                                i = {
                                    let t7 = int_variable[(opcode & (MAX_VARIABLE - 1)) as usize];
                                    int_variable[(opcode & (MAX_VARIABLE - 1)) as usize] -= 1;
                                    t7
                                };
                            }
                            160 => {
                                // It's a property...  Get our memory address from the variable...
                                arg_address = int_variable[(opcode & (MAX_VARIABLE - 1)) as usize] as u32;

                                // Then get the property number from the extension...
                                opcode = self.mem[address];
                                address += 1;

                                // Offset the arg_address to the correct memory location...
                                arg_address += self.object.property_offset[opcode as usize] as u32;
                                match self.object.property_type[opcode as usize] {
                                    VAR_INT => {
                                        // Change the integer value at arg_address...
                                        i = {
                                            let t8 = self.mem.i32(arg_address);
                                            self.mem.set_i32(arg_address, self.mem.i32(arg_address) - 1);
                                            t8
                                        };
                                    }
                                    VAR_FLOAT => {
                                        // Change the float value at arg_address...
                                        i = {
                                            let t9 = self.mem.f32(arg_address) as i32;
                                            self.mem.set_f32(arg_address, self.mem.f32(arg_address) - 1.0);
                                            t9
                                        };
                                    }
                                    VAR_BYTE => {
                                        // Change the byte value at arg_address...
                                        i = {
                                            let t10 = self.mem[arg_address] as i32;
                                            self.mem[arg_address] -= 1;
                                            t10
                                        };
                                    }
                                    VAR_WORD => {
                                        // Change the word value at arg_address...
                                        i = {
                                            let t11 = self.mem.u16(arg_address) as i32;
                                            self.mem.set_u16(arg_address, self.mem.u16(arg_address) - 1);
                                            t11
                                        };
                                    }
                                    _ => {
                                        // No effect on strings and text...
                                        log!("ERROR:  Invalid variable for decrement command");
                                        i = 0;
                                    }
                                }
                            }
                            192 => {
                                // Float variable...
                                i = {
                                    let t12 = float_variable[(opcode & (MAX_VARIABLE - 1)) as usize] as i32;
                                    float_variable[(opcode & (MAX_VARIABLE - 1)) as usize] -= 1.0;
                                    t12
                                };
                            }
                            _ => {
                                // It shouldn't ever get here...
                                log!("ERROR:  Invalid variable for decrement command");
                                i = 0;
                            }
                        }
                        int_stack.push(i);
                    }
                    OPCODE_ISEQUAL => {
                        // Leave a one on the stack if the top two values are equal
                        i = int_stack.pop();
                        int_stack.apply(|v| (v == i) as u8 as i32);
                    }
                    OPCODE_ISNOTEQUAL => {
                        // Leave a one on the stack if the top two values are not equal
                        i = int_stack.pop();
                        int_stack.apply(|v| (v != i) as u8 as i32);
                    }
                    OPCODE_ISGREATEREQUAL => {
                        // Leave a one on the stack if the next to top >= top value on the stack
                        i = int_stack.pop();
                        int_stack.apply(|v| (v >= i) as u8 as i32);
                    }
                    OPCODE_ISLESSEREQUAL => {
                        // Leave a one on the stack if the next to top <= top value on the stack
                        i = int_stack.pop();
                        int_stack.apply(|v| (v <= i) as u8 as i32);
                    }
                    OPCODE_ISGREATER => {
                        // Leave a one on the stack if the next to top > top value on the stack
                        i = int_stack.pop();
                        int_stack.apply(|v| (v > i) as u8 as i32);
                    }
                    OPCODE_ISLESSER => {
                        // Leave a one on the stack if the next to top < top value on the stack
                        i = int_stack.pop();
                        int_stack.apply(|v| (v < i) as u8 as i32);
                    }
                    OPCODE_LOGICALAND => {
                        // Leave a one on the stack if both of the values are positive
                        i = int_stack.pop();
                        int_stack.apply(|v| (v != 0 && i != 0) as u8 as i32);
                    }
                    OPCODE_LOGICALOR => {
                        // Leave a one on the stack if either of the values are positive
                        i = int_stack.pop();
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
                        i = int_stack.pop();
                        int_stack.apply(|v| v & i);
                    }
                    OPCODE_BITWISEOR => {
                        // OR the top value on the stack with the next to top value
                        i = int_stack.pop();
                        int_stack.apply(|v| v | i);
                    }
                    OPCODE_BITWISELEFT => {
                        // Shift left the next to top value on the stack by so many places
                        i = int_stack.pop();
                        int_stack.apply(|v| v << i);
                    }
                    OPCODE_BITWISERIGHT => {
                        // Shift left the next to top value on the stack by so many places
                        i = int_stack.pop();
                        int_stack.apply(|v| v >> i);
                    }
                    OPCODE_MODULUS => {
                        // Divide the next to top value on the stack by the top value, Keep the remainder
                        i = int_stack.pop();
                        if i != 0 {
                            int_stack.apply(|v| v % i);
                        }
                    }
                    OPCODE_LOCALMESSAGE => {
                        // Spits a string into the message buffer...
                        call_address = int_stack.pop() as u32; // Message string
                        arg_address = int_stack.pop() as u32; // Speaker name string
                        self.message_add(call_address, arg_address, false); // No sanitize...
                        int_stack.push(1);
                    }
                    OPCODE_LOGMESSAGE => {
                        // Spits a string into the log file
                        call_address = int_stack.pop() as u32; // String
                        log!("{}", self.mem.str(call_address));
                        int_stack.push(1);
                    }
                    OPCODE_FINDSELF => {
                        // Returns the address of the current object...  For property addressing...
                        int_stack.push(self.script.current_object_data as i32);
                    }
                    OPCODE_SYSTEMSET => {
                        // Write data to special system values
                        let value = int_stack.pop(); // New value...
                        let sub_number = int_stack.pop(); // SubNumber...  like Button 5
                        let number = int_stack.pop(); // Number...  like Player 2
                        i = int_stack.pop(); // Type...
                        int_stack.push(self.system_set(i, number, sub_number, value) as i32);
                    }
                    OPCODE_SYSTEMGET => {
                        // Returns a requested value
                        let sub_number = int_stack.pop(); // SubNumber...  like Button 5
                        let number = int_stack.pop(); // Number...  like Cursor 2
                        i = int_stack.pop(); // Type...
                        i = self.system_get(i, number, sub_number);
                        int_stack.push(i);
                    }
                    OPCODE_DEBUGMESSAGE => {
                        // Spits out a debug message...
                        call_address = int_stack.pop() as u32; // String
                        self.message_add(call_address, TEXT_DEBUG, false);
                        int_stack.push(1);
                    }
                    OPCODE_TOFLOAT => {
                        // Transfer a value from the int stack to the float stack
                        f = int_stack.pop() as f32;
                        float_stack.push(f);
                    }
                    OPCODE_TOINT => {
                        // Transfer a value from the float stack to the int stack
                        i = float_stack.pop() as i32;
                        int_stack.push(i);
                    }
                    OPCODE_F_EQUALS => {
                        // Put top value from float stack into the given variable (1 byte extension)
                        f = float_stack.peek();
                        opcode = self.mem[address];
                        address += 1;
                        // Put the data into one of the variables...
                        match opcode & 224 {
                            128 => {
                                // Left operand is an integer variable...
                                int_variable[(opcode & (MAX_VARIABLE - 1)) as usize] = f as i32;
                            }
                            160 => {
                                // It's a property...  Get our memory address from the variable...
                                arg_address = int_variable[(opcode & (MAX_VARIABLE - 1)) as usize] as u32;

                                // Then get the property number from the extension...
                                opcode = self.mem[address];
                                address += 1;

                                // Offset the arg_address to the correct memory location...
                                arg_address += self.object.property_offset[opcode as usize] as u32;
                                match self.object.property_type[opcode as usize] {
                                    VAR_INT => {
                                        // Change the integer value at arg_address...
                                        self.mem.set_i32(arg_address, f as i32);
                                    }
                                    VAR_FLOAT => {
                                        // Change the float value at arg_address...
                                        self.mem.set_f32(arg_address, f);
                                    }
                                    VAR_BYTE => {
                                        // Change the byte value at arg_address...
                                        self.mem[arg_address] = f as i32 as u8;
                                    }
                                    VAR_WORD => {
                                        // Change the word value at arg_address...
                                        self.mem.set_u16(arg_address, f as i32 as u16);
                                    }
                                    _ => {
                                        // Strings and text can't get a float copied into 'em...
                                        log!(
                                            "ERROR:  Invalid property {}-{} for f_equals command",
                                            opcode,
                                            self.object.property_type[opcode as usize] as char
                                        );
                                    }
                                }
                            }
                            192 => {
                                // Left operand is an float variable...
                                float_variable[(opcode & (MAX_VARIABLE - 1)) as usize] = f;
                            }
                            _ => {
                                // It shouldn't ever get here...
                                log!("ERROR:  Invalid variable {} for f_equals command", opcode);
                            }
                        }
                    }
                    OPCODE_F_ADD => {
                        // Add the top value on the stack to the next to top value
                        f = float_stack.pop();
                        float_stack.apply(|v| v + f);
                    }
                    OPCODE_F_SUBTRACT => {
                        // Subtract the top value on the stack from the next to top value
                        f = float_stack.pop();
                        float_stack.apply(|v| v - f);
                    }
                    OPCODE_F_MULTIPLY => {
                        // Multiply the top value on the stack with the next to top value
                        f = float_stack.pop();
                        float_stack.apply(|v| v * f);
                    }
                    OPCODE_F_DIVIDE => {
                        // Divide the next to top value on the stack by the top value
                        f = float_stack.pop();
                        if f as f64 > 0.0001 || (f as f64) < -0.0001 {
                            float_stack.apply(|v| v / f);
                        }
                    }
                    OPCODE_F_INCREMENT => {
                        // Decrement a variable...  1 byte extension follows...
                        opcode = self.mem[address];
                        address += 1;
                        // Put the data into one of the variables...
                        match opcode & 224 {
                            128 => {
                                // Integer variable...
                                f = {
                                    let t13 = int_variable[(opcode & (MAX_VARIABLE - 1)) as usize] as f32;
                                    int_variable[(opcode & (MAX_VARIABLE - 1)) as usize] += 1;
                                    t13
                                };
                            }
                            160 => {
                                // It's a property...  Get our memory address from the variable...
                                arg_address = int_variable[(opcode & (MAX_VARIABLE - 1)) as usize] as u32;

                                // Then get the property number from the extension...
                                opcode = self.mem[address];
                                address += 1;

                                // Offset the arg_address to the correct memory location...
                                arg_address += self.object.property_offset[opcode as usize] as u32;
                                match self.object.property_type[opcode as usize] {
                                    VAR_INT => {
                                        // Change the integer value at arg_address...
                                        f = {
                                            let t14 = self.mem.i32(arg_address) as f32;
                                            self.mem.set_i32(arg_address, self.mem.i32(arg_address) + 1);
                                            t14
                                        };
                                    }
                                    VAR_FLOAT => {
                                        // Change the float value at arg_address...
                                        f = {
                                            let t15 = self.mem.f32(arg_address);
                                            self.mem.set_f32(arg_address, self.mem.f32(arg_address) + 1.0);
                                            t15
                                        };
                                    }
                                    VAR_BYTE => {
                                        // Change the byte value at arg_address...
                                        f = {
                                            let t16 = self.mem[arg_address] as f32;
                                            self.mem[arg_address] += 1;
                                            t16
                                        };
                                    }
                                    VAR_WORD => {
                                        // Change the word value at arg_address...
                                        f = {
                                            let t17 = self.mem.u16(arg_address) as f32;
                                            self.mem.set_u16(arg_address, self.mem.u16(arg_address) + 1);
                                            t17
                                        };
                                    }
                                    _ => {
                                        // No effect on strings and text...
                                        log!("ERROR:  Invalid variable for f_increment command");
                                        f = 0.0;
                                    }
                                }
                            }
                            192 => {
                                // Float variable...
                                f = {
                                    let t18 = float_variable[(opcode & (MAX_VARIABLE - 1)) as usize];
                                    float_variable[(opcode & (MAX_VARIABLE - 1)) as usize] += 1.0;
                                    t18
                                };
                            }
                            _ => {
                                // It shouldn't ever get here...
                                log!("ERROR:  Invalid variable for f_increment command");
                                f = 0.0;
                            }
                        }
                        float_stack.push(f);
                    }
                    OPCODE_F_DECREMENT => {
                        // Decrement a variable...  1 byte extension follows...
                        opcode = self.mem[address];
                        address += 1;
                        // Put the data into one of the variables...
                        match opcode & 224 {
                            128 => {
                                // Integer variable...
                                f = {
                                    let t19 = int_variable[(opcode & (MAX_VARIABLE - 1)) as usize] as f32;
                                    int_variable[(opcode & (MAX_VARIABLE - 1)) as usize] -= 1;
                                    t19
                                };
                            }
                            160 => {
                                // It's a property...  Get our memory address from the variable...
                                arg_address = int_variable[(opcode & (MAX_VARIABLE - 1)) as usize] as u32;

                                // Then get the property number from the extension...
                                opcode = self.mem[address];
                                address += 1;

                                // Offset the arg_address to the correct memory location...
                                arg_address += self.object.property_offset[opcode as usize] as u32;
                                match self.object.property_type[opcode as usize] {
                                    VAR_INT => {
                                        // Change the integer value at arg_address...
                                        f = {
                                            let t20 = self.mem.i32(arg_address) as f32;
                                            self.mem.set_i32(arg_address, self.mem.i32(arg_address) - 1);
                                            t20
                                        };
                                    }
                                    VAR_FLOAT => {
                                        // Change the float value at arg_address...
                                        f = {
                                            let t21 = self.mem.f32(arg_address);
                                            self.mem.set_f32(arg_address, self.mem.f32(arg_address) - 1.0);
                                            t21
                                        };
                                    }
                                    VAR_BYTE => {
                                        // Change the byte value at arg_address...
                                        f = {
                                            let t22 = self.mem[arg_address] as f32;
                                            self.mem[arg_address] -= 1;
                                            t22
                                        };
                                    }
                                    VAR_WORD => {
                                        // Change the word value at arg_address...
                                        f = {
                                            let t23 = self.mem.u16(arg_address) as f32;
                                            self.mem.set_u16(arg_address, self.mem.u16(arg_address) - 1);
                                            t23
                                        };
                                    }
                                    _ => {
                                        // No effect on strings and text...
                                        log!("ERROR:  Invalid variable for f_decrement command");
                                        f = 0.0;
                                    }
                                }
                            }
                            192 => {
                                // Float variable...
                                f = {
                                    let t24 = float_variable[(opcode & (MAX_VARIABLE - 1)) as usize];
                                    float_variable[(opcode & (MAX_VARIABLE - 1)) as usize] -= 1.0;
                                    t24
                                };
                            }
                            _ => {
                                // It shouldn't ever get here...
                                log!("ERROR:  Invalid variable for f_decrement command");
                                f = 0.0;
                            }
                        }
                        float_stack.push(f);
                    }
                    OPCODE_F_ISEQUAL => {
                        // Leave a one on the stack if the top two values are equal
                        f = float_stack.pop();
                        e = float_stack.pop();
                        int_stack.push((e == f) as i32);
                    }
                    OPCODE_F_ISNOTEQUAL => {
                        // Leave a one on the stack if the top two values are not equal
                        f = float_stack.pop();
                        e = float_stack.pop();
                        int_stack.push((e != f) as i32);
                    }
                    OPCODE_F_ISGREATEREQUAL => {
                        // Leave a one on the stack if the next to top >= top value on the stack
                        f = float_stack.pop();
                        e = float_stack.pop();
                        int_stack.push((e >= f) as i32);
                    }
                    OPCODE_F_ISLESSEREQUAL => {
                        // Leave a one on the stack if the next to top <= top value on the stack
                        f = float_stack.pop();
                        e = float_stack.pop();
                        int_stack.push((e <= f) as i32);
                    }
                    OPCODE_F_ISGREATER => {
                        // Leave a one on the stack if the next to top > top value on the stack
                        f = float_stack.pop();
                        e = float_stack.pop();
                        int_stack.push((e > f) as i32);
                    }
                    OPCODE_F_ISLESSER => {
                        // Leave a one on the stack if the next to top < top value on the stack
                        f = float_stack.pop();
                        e = float_stack.pop();
                        int_stack.push((e < f) as i32);
                    }
                    OPCODE_F_LOGICALAND => {
                        // Leave a one on the stack if both of the values are positive
                        f = float_stack.pop();
                        e = float_stack.pop();
                        int_stack.push((e != 0.0 && f != 0.0) as i32);
                    }
                    OPCODE_F_LOGICALOR => {
                        // Leave a one on the stack if either of the values are positive
                        f = float_stack.pop();
                        e = float_stack.pop();
                        int_stack.push((e != 0.0 || f != 0.0) as i32);
                    }
                    OPCODE_F_LOGICALNOT => {
                        // Perform a logical not of the top value on the stack
                        f = float_stack.pop();
                        int_stack.push(!(f != 0.0) as i32);
                    }
                    OPCODE_F_NEGATE => {
                        // Negates the top value on the stack
                        float_stack.apply(|v| -v);
                    }
                    OPCODE_STRING => {
                        // Returns a pointer to a string...
                        opcode = int_stack.pop() as u8;
                        int_stack.push(run_string((opcode & (MAX_STRING - 1)) as u32) as i32);
                    }
                    OPCODE_STRINGGETNUMBER => {
                        // Returns the first decimal value found in a string...
                        call_address = int_stack.pop() as u32;
                        if let Some(t25) = self.mem.scan_int(call_address) {
                            i = t25;
                        }
                        int_stack.push(i);
                    }
                    OPCODE_STRINGCLEAR => {
                        // Clears a given string...  Should not be used with token strings...
                        call_address = int_stack.pop() as u32;
                        self.mem[call_address] = 0;
                        int_stack.push(1);
                    }
                    OPCODE_STRINGCLEARALL => {
                        // Clears all of the string variables...
                        i = 0;
                        while i < MAX_STRING as i32 {
                            self.mem[run_string(i as u32)] = 0;
                            i += 1;
                        }
                        int_stack.push(1);
                    }
                    OPCODE_STRINGAPPEND => {
                        // Appends some data to a string variable...
                        let mut k = int_stack.pop(); // max destination size
                        arg_address = int_stack.pop() as u32; // source
                        call_address = int_stack.pop() as u32; // destination

                        // Now read the values...
                        k -= 1;
                        let mut j = self.mem.strlen(call_address);
                        while j < k && self.mem[arg_address] != 0 {
                            self.mem[call_address + j as u32] = self.mem[arg_address];
                            arg_address += 1;
                            j += 1;
                        }
                        self.mem[call_address + j as u32] = 0;
                        int_stack.push(1);
                    }
                    OPCODE_STRINGCOMPARE => {
                        // Returns TRUE if the strings match
                        arg_address = int_stack.pop() as u32; // String 2
                        call_address = int_stack.pop() as u32; // String 1

                        // Now compare the values...
                        while self.mem[arg_address] == self.mem[call_address] && self.mem[arg_address] != 0 {
                            arg_address += 1;
                            call_address += 1;
                        }
                        if self.mem[arg_address] == 0 && self.mem[call_address] == 0 {
                            int_stack.push(1);
                        } else {
                            int_stack.push(0);
                        }
                    }
                    OPCODE_STRINGLENGTH => {
                        // Returns the length of the string
                        call_address = int_stack.pop() as u32; // String
                        int_stack.push(self.mem.strlen(call_address));
                    }
                    OPCODE_STRINGCHOPLEFT => {
                        // Chops some characters off the left side of a string
                        let j = int_stack.pop(); // Amount to chop
                        call_address = int_stack.pop() as u32; // String

                        // Stick a null terminator at the end...
                        i = self.mem.strlen(call_address);
                        if i > j {
                            // Copy data from further ahead back to the start of the string...
                            arg_address = call_address + j as u32;
                            while self.mem[arg_address] != 0 {
                                self.mem[call_address] = self.mem[arg_address];
                                arg_address += 1;
                                call_address += 1;
                            }
                        }
                        self.mem[call_address] = 0;

                        int_stack.push(1);
                    }
                    OPCODE_STRINGCHOPRIGHT => {
                        // Chops some characters off the right side of a string
                        let j = int_stack.pop(); // Amount to chop
                        call_address = int_stack.pop() as u32; // String

                        // Stick a null terminator at the end...
                        i = self.mem.strlen(call_address);
                        if i > j {
                            self.mem[call_address + i as u32 - j as u32] = 0;
                        } else {
                            self.mem[call_address] = 0;
                        }
                        int_stack.push(1);
                    }
                    OPCODE_STRINGRANDOMNAME => {
                        // Prints a random name from a datafile into a given string location
                        arg_address = int_stack.pop() as u32; // File data
                        call_address = int_stack.pop() as u32; // Place to write
                        arg_address = self.random_name(arg_address);

                        // Copy the name into the string...  Should be safe to copy all 16 bytes...
                        self.mem.copy(call_address, arg_address, 16);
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
                        i = int_stack.pop(); // Speaker's class
                        call_address = int_stack.pop() as u32; // Message string
                        arg_address = int_stack.pop() as u32; // Speaker name string
                        self.network_send_chat(i as u8, arg_address, call_address);
                        int_stack.push(1);
                    }
                    OPCODE_STRINGLANGUAGE => {
                        // Gives a string from the current .LAN file...  Multilingual support...
                        let mut j = int_stack.pop(); // Index requested
                        if j <= self.engine.user_language_phrases && j > 0 {
                            call_address =
                                self.engine.language_file[self.engine.user_language as usize] + ((j as u32) << 2) + 1;
                            j = self.mem[call_address] as i32;
                            j <<= 8;
                            call_address += 1;
                            j += self.mem[call_address] as i32;
                            j <<= 8;
                            call_address += 1;
                            j += self.mem[call_address] as i32;
                            j += self.engine.language_file[self.engine.user_language as usize] as i32;
                        } else {
                            j = BAD_STRING as i32;
                        }
                        int_stack.push(j);
                    }
                    OPCODE_STRINGUPPERCASE => {
                        // Makes a string uppercase
                        call_address = int_stack.pop() as u32; // String
                        self.make_uppercase(call_address);
                        int_stack.push(1);
                    }
                    OPCODE_STRINGAPPENDNUMBER => {
                        // Appends a number to the end of a string...
                        let mut k = int_stack.pop(); // String length
                        let mut j = int_stack.pop(); // Number to append
                        call_address = int_stack.pop() as u32; // String

                        // Generate the number string...  Backwards...
                        let mut m: i32 = 0;
                        opcode = 0;
                        if j < 0 {
                            opcode = b'-';
                            j = -j;
                        } else if j == 0 {
                            opcode = b'0';
                        }
                        while j > 0 {
                            self.script.number_string[m as usize] = (j % 10) as u8 + b'0';
                            j /= 10;
                            m += 1;
                        }

                        // Append the number string to the string...
                        if opcode != 0 {
                            self.script.number_string[m as usize] = opcode;
                            m += 1;
                        }
                        i = self.mem.strlen(call_address);
                        k -= 1;
                        while m > 0 && i < k {
                            m -= 1;
                            self.mem[call_address + i as u32] = self.script.number_string[m as usize];
                            i += 1;
                        }
                        self.mem[call_address + i as u32] = 0;

                        int_stack.push(1);
                    }
                    OPCODE_CALLFUNCTION => {
                        // Read in the addresses...
                        {
                            let file_num = self.sdf_read_unsigned_int(address + 12);
                            file_address =
                                if file_num < 65535 { self.sdf_get_file_data(file_num as i32) } else { NULL };
                            let call_off = self.sdf_read_unsigned_int(address);
                            call_address =
                                if call_off != 0 && file_address != NULL { file_address + call_off } else { NULL };
                            let return_off = self.sdf_read_unsigned_int(address + 4);
                            return_address = file_start + return_off;
                            let arg_off = self.sdf_read_unsigned_int(address + 8);
                            arg_address =
                                if arg_off != 0 && file_address != NULL { file_address + arg_off } else { NULL };
                        }

                        // Count args in argument list...
                        num_int_args = 0;
                        num_float_args = 0;
                        opcode = self.mem[arg_address];
                        while opcode != 0 {
                            if opcode == VAR_INT {
                                num_int_args += 1;
                            } else {
                                num_float_args += 1;
                            }
                            arg_address += 1;
                            opcode = self.mem[arg_address];
                        }

                        // Decrease stacks as if we were popping args
                        int_stack.drop(num_int_args);
                        float_stack.drop(num_float_args);

                        //  Old code didn't wrap edge
                        // Copy arguments to a seperate data area...  Needed in case the stack header
                        // is lying on the edge, about to wrap around, and some of the arguments fall
                        // on one side, some on the other...  Otherwise we could just use the stacks
                        // as they are...
                        for opcode in 0..num_int_args {
                            self.mem.set_i32(int_argument + opcode as u32 * 4, int_stack.above(opcode));
                        }
                        for opcode in 0..num_float_args {
                            self.mem.set_f32(float_argument + opcode as u32 * 4, float_stack.above(opcode));
                        }

                        // Call function with information about the arguments it was given...
                        if call_address != NULL {
                            if self.run_script(
                                call_address,
                                file_address,
                                num_int_args,
                                int_argument,
                                num_float_args,
                                float_argument,
                            ) {
                                // The subfunction returned an int...  Push it onto the stack...
                                int_stack.push(self.script.return_int);
                            } else {
                                // The subfunction returned a float...  Push it onto the stack...
                                float_stack.push(self.script.return_float);
                            }
                        //  Old code...  Didn't wrap around edge...
                        } else {
                            // Not the best way to handle an error...
                            int_stack.push(0);
                            float_stack.push(0.0);
                        }

                        // Now jump to our next opcode
                        address = return_address;
                    }
                    OPCODE_RETURNINT => {
                        // End of the script, but may return values for recursion
                        self.script.return_int = int_stack.pop();
                        return_int_is_set = true;
                        keepgoing = 0;
                    }
                    OPCODE_RETURNFLOAT => {
                        // End of the script, but may return values for recursion
                        self.script.return_float = float_stack.pop();
                        return_int_is_set = false;
                        keepgoing = 0;
                    }
                    OPCODE_IFFALSEJUMP => {
                        // Go to a new read address if the top integer isn't TRUE...
                        i = int_stack.pop();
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
                        // Returns the starting location of the given file...
                        // Converts "TEST.TXT" into "FILE:TEST.TXT"
                        // Returns NULL if not found...
                        // Used for dynamic file opening (for tools)...
                        // Very slow...  Should not be used for game things...
                        i = int_stack.pop(); // mode
                        call_address = int_stack.pop() as u32; // Filename string
                        if i == FILE_EXPORT {
                            self.sdf_export_file(call_address, NULL);
                        }
                        if i == FILE_IMPORT {
                            self.sdf_add_file(call_address, NULL);
                        }
                        if i == FILE_DELETE {
                            self.sdf_delete_file(call_address);
                        }
                        if i == FILE_MAKENEW {
                            self.sdf_new_file(call_address);
                        }

                        call_address = self.sdf_find_index(call_address);
                        if call_address != NULL {
                            if i == FILE_SIZE {
                                call_address = self.sdf_read_unsigned_int(call_address + 4) & 0x00ffffff;
                            } else {
                                call_address = self.sdf_index_get_data(call_address);
                            }
                        }
                        int_stack.push(call_address as i32);
                    }
                    OPCODE_FILEREADBYTE => {
                        // Returns a value from a file...  File must exist and be big enough...
                        let j = int_stack.pop(); // Offset
                        call_address = int_stack.pop() as u32; // File/String start

                        // Figure where we're reading from...
                        int_stack.push(self.mem[call_address + j as u32] as i32);
                    }
                    OPCODE_FILEWRITEBYTE => {
                        // Writes a value to a file...  File must exist and be big enough...
                        opcode = int_stack.pop() as u8; // Value
                        i = int_stack.pop(); // Offset
                        call_address = int_stack.pop() as u32; // File/String start
                        call_address += i as u32;
                        self.mem[call_address] = opcode;
                        int_stack.push(1);
                    }
                    OPCODE_FILEINSERT => {
                        if DEVTOOL {
                            let j = int_stack.pop(); // Bytes to insert
                            arg_address = int_stack.pop() as u32; // Data to insert
                            i = int_stack.pop(); // Offset into file
                            call_address = int_stack.pop() as u32; // File data
                            call_address += i as u32;
                            int_stack.push(self.sdf_insert_data(call_address, arg_address, j) as i32);
                        }
                    }
                    OPCODE_SPAWN => {
                        // Creates a new object and returns a pointer to its data (for property access)
                        call_address = int_stack.pop() as u32; // Script start
                        self.script.script_temp_e = float_stack.pop(); // z
                        f = float_stack.pop(); // y
                        e = float_stack.pop(); // x
                        opcode = int_stack.pop() as u8; // type

                        arg_address = self.script.current_object_data; // Backup...
                        let j = self.script.current_object_item as i32; // Backup...
                        if call_address == NULL {
                            // No .RUN file given, assume duplicate of current...  Makes spawning particles easier...
                            call_address = file_start;
                        }
                        i = self.obj_spawn(opcode, e, f, self.script.script_temp_e, call_address, 65535) as i32;
                        if opcode == CHARACTER {
                            // Set the current frame to be the first frame of the current action...
                            if let Some(ch) = Character::from_ptr(i as u32) {
                                call_address = self.model_slot_get_ptr(ch.base_model().ptr());
                                if call_address != NULL {
                                    file_address = call_address + 6 + ((self.mem[ch.action()] as u32) << 1);
                                    self.mem.set(ch.frame(), self.mem.u16(file_address));
                                    if self.mem.get(ch.frame()) == 65535 {
                                        // Desired action from Spawn() not found, so default to stand action...
                                        self.mem[ch.action()] = ACTION_STAND;
                                        self.mem[ch.default_action()] = ACTION_STAND;
                                        file_address = call_address + 6 + ((self.mem[ch.action()] as u32) << 1);
                                        self.mem.set(ch.frame(), self.mem.u16(file_address));
                                    }
                                }
                            }
                        }
                        self.script.current_object_item = j as u16; // Restore...
                        self.script.current_object_data = arg_address; // Restore...
                        int_stack.push(i);
                    }
                    OPCODE_GOPOOF => {
                        // Ends the script like a return and destroys the current object...
                        i = int_stack.pop(); // Type
                        if i == POOF_SELF {
                            self.obj_destroy(self.script.current_object_data);
                            self.script.return_int = 0;
                            return_int_is_set = true;
                            keepgoing = 0;
                        }
                        if i == POOF_TARGET {
                            i = self.mem.get(self.current_object().target()) as i32;
                            if i < MAX_CHARACTER as i32 {
                                self.obj_destroy(Character::nth(i as u32).ptr());
                            }
                        }
                        if i == POOF_ALL_OTHER_WINDOWS {
                            // Destroy all windows, except self (for menus)
                            i = 0;
                            while i < self.object.main_used_window_count as i32 {
                                let j = self.object.main_window_order[i as usize] as i32;
                                call_address = Window::nth(j as u32).ptr();
                                if call_address != self.script.current_object_data {
                                    self.obj_destroy(call_address);
                                } else {
                                    i += 1;
                                }
                            }
                        }
                        if i == WARN_ALL_OTHER_WINDOWS {
                            // Give an Event() to all windows, except self (for menus)...
                            // Since windows don't have an event byte, it's assumed that
                            // the event function means that they're gonna be poof'd soon...
                            i = 0;
                            while i < self.object.main_used_window_count as i32 {
                                let j = self.object.main_window_order[i as usize] as i32;
                                if Window::nth(j as u32).ptr() != self.script.current_object_data {
                                    call_address = self.script.current_object_data;
                                    self.script.script_temp_i = self.script.current_object_item as i32;
                                    self.fast_run_script(
                                        self.object.main_window_script_start[j as usize],
                                        FAST_FUNCTION_EVENT,
                                        Window::nth(j as u32).ptr(),
                                    );
                                    self.script.current_object_data = call_address;
                                    self.script.current_object_item = self.script.script_temp_i as u16;
                                }
                                i += 1;
                            }
                        }
                        if i == POOF_STUCK_PARTICLES || i == POOF_TARGET_STUCK_PARTICLES {
                            // Find the character we're dealin' with...
                            if i == POOF_STUCK_PARTICLES {
                                if let Some(ch) = self.current_character() {
                                    i = ch.number() as i32;
                                }
                            } else {
                                i = self.mem.get(self.current_object().target()) as i32;
                            }
                            if i < MAX_CHARACTER as i32 {
                                // Destroy all of the particles that are stuck to this character...
                                for j in 0..MAX_PARTICLE as i32 {
                                    let part = Particle::nth(j as u32);
                                    if self.object.main_particle_on[j as usize] != 0
                                        && self.mem.get(part.flags()) & PART_STUCK_ON != 0
                                        && self.mem.get(part.stuck_to()) as i32 == i
                                    {
                                        self.object.main_unused_particle_count += 1;
                                        self.object.main_particle_on[j as usize] = 0;
                                    }
                                }
                            }
                        }
                        if i == POOF_ALL_PARTICLES {
                            self.obj_poof_all(PARTICLE);
                            self.script.enchant_cursor_active = false;
                        }
                        if i == POOF_ALL_CHARACTERS {
                            self.obj_poof_all(CHARACTER);
                            self.script.enchant_cursor_active = false;
                        }
                    }
                    OPCODE_DISMOUNT => {
                        // Knock the rider off its mount...
                        // Make sure we're dealin' with a character...
                        if let Some(ch) = self.current_character() {
                            // Figger if mount is kickin' rider off, or if rider is jumpin' off...
                            let mut j = ch.number() as i32;
                            i = self.mem.get(ch.rider()) as i32;
                            if i >= MAX_CHARACTER as i32 {
                                // Self.rider is invalid, so current char must be the rider jumpin' off the mount...
                                i = j;
                                j = self.mem.get(ch.mount()) as i32;
                            }

                            // i should be rider and j should be mount...
                            if i < MAX_CHARACTER as i32
                                && j < MAX_CHARACTER as i32
                                && self.object.main_character_on[i as usize] != 0
                                && self.object.main_character_on[j as usize] != 0
                            {
                                let rider = Character::nth(i as u32);
                                let mount = Character::nth(j as u32);
                                call_address = self.script.current_object_data;
                                self.script.script_temp_i = self.script.current_object_item as i32;
                                self.mem[rider.event()] = EVENT_DISMOUNTED;
                                self.fast_run_script(
                                    self.object.main_character_script_start[i as usize],
                                    FAST_FUNCTION_EVENT,
                                    rider.ptr(),
                                );
                                self.mem[mount.event()] = EVENT_DISMOUNTED;
                                self.fast_run_script(
                                    self.object.main_character_script_start[j as usize],
                                    FAST_FUNCTION_EVENT,
                                    mount.ptr(),
                                );
                                self.script.current_object_data = call_address;
                                self.script.current_object_item = self.script.script_temp_i as u16;
                                self.mem.set(rider.rider(), 65535);
                                self.mem.set(rider.mount(), 65535);
                                self.mem.set(mount.rider(), 65535);
                                self.mem.set(mount.mount(), 65535);

                                // Set actions & velocities for rider...
                                self.mem[rider.action()] = ACTION_JUMP_BEGIN;
                                self.mem[rider.default_action()] = ACTION_JUMP;
                                if self.mem.get(rider.flags()) & CHAR_IN_WATER != 0 {
                                    // Rider is in water, so make sure we don't get stuck unable to dismount...
                                    self.mem.set(rider.no_collision_timer(), 30);
                                }

                                self.mem.set(rider.flags(), self.mem.get(rider.flags()) | CHAR_FALL_ON);
                                self.mem.set(rider.velocity_x(), 0.0);
                                self.mem.set(rider.velocity_y(), 0.0);
                                self.mem.set(rider.velocity_z(), 0.65);

                                // Make sure rider isn't flag'd to stand on platform (in case mount is also a platform)
                                self.mem.set(rider.flags(), self.mem.get(rider.flags()) & !CHAR_ON_PLATFORM);
                            }
                        }
                    }
                    OPCODE_ROLLDICE => {
                        // Return the result of a random dice roll...
                        let j = int_stack.pop(); // Sides on dice
                        i = int_stack.pop(); // Number of dice
                        i = self.random_dice(i as u8, j as u16) as i32;
                        int_stack.push(i);
                    }
                    OPCODE_PLAYSOUND => {
                        // Plays a sound
                        let mut j = int_stack.pop(); // Volume
                        i = int_stack.pop(); // Pitch skip
                        call_address = int_stack.pop() as u32; // Raw file start

                        // Setup volume and pan...
                        opcode = 128; // Pan
                        if self.current_character().is_some() || self.current_particle().is_some() {
                            // We're dealing with a character or particle, so do volume falloff with distance...
                            e = self.mem.get(self.current_object().x()) - self.mem.f32(TARGET_XYZ);
                            f = self.mem.get(self.current_object().y()) - self.mem.f32(TARGET_XYZ + 4);
                            self.script.script_temp_e =
                                self.mem.get(self.current_object().z()) - self.mem.f32(TARGET_XYZ + 8);
                            self.script.script_temp_e =
                                e * e + f * f + self.script.script_temp_e * self.script.script_temp_e;

                            // Should be full volume at 50 feet...
                            self.script.script_temp_e = j as f32 * 2500.0 / self.script.script_temp_e;
                            self.script.script_temp_e = self.script.script_temp_e.max(0.0).min(j as f32);
                            j = self.script.script_temp_e as i32 as u8 as i32;

                            // Now figger pan based on side dot...
                            self.script.script_temp_e = 128.0
                                + (self.display.camera_side_xyz[X] * e + self.display.camera_side_xyz[Y] * f) * 5.0;
                            self.script.script_temp_e = self.script.script_temp_e.max(0.0).min(255.0);
                            opcode = self.script.script_temp_e as i32 as u8;
                        }

                        self.play_sound(
                            0,
                            call_address,
                            ((j as u8 as i32 * self.sound.master_sfx_volume as i32) >> 8) as u8,
                            opcode,
                            i as u16,
                            NULL,
                        );
                        int_stack.push(1);
                    }
                    OPCODE_PLAYMEGASOUND => {
                        // Plays a sound in a fully specified way
                        arg_address = int_stack.pop() as u32; // Loop data
                        opcode = int_stack.pop() as u8; // Pan
                        let j = int_stack.pop(); // Volume
                        i = int_stack.pop(); // Pitch skip
                        call_address = int_stack.pop() as u32; // Raw file start

                        let m = self.sound.music_tempo;
                        self.sound.music_tempo = 1378; // Duration in 16th seconds...
                        self.play_sound(
                            0,
                            call_address,
                            ((j as u8 as i32 * self.sound.master_sfx_volume as i32) >> 8) as u8,
                            opcode,
                            i as u16,
                            arg_address,
                        );
                        self.sound.music_tempo = m;
                        int_stack.push(1);
                    }
                    OPCODE_DISTANCESOUND => {
                        // Changes the volume of an infinite looped sound, based on distance to camera
                        i = int_stack.pop(); // Channel

                        // !!!BAD!!!
                        // !!!BAD!!!  Finish me...  Distance check for new_volume...  All new_volume stuff should be taken care of...  Just set i and j correctly depending on distance (instead of hacked into argument)...
                        // !!!BAD!!!
                        opcode = i as u8 & (MAX_CHANNEL - 1); // Channel
                        i >>= 6; // Left volume
                        let j = i; // Right volume
                        if (self.sound.channel_new_volume[opcode as usize][LEFT] as i32) < i {
                            self.sound.channel_new_volume[opcode as usize][LEFT] = i as u8;
                        }
                        if (self.sound.channel_new_volume[opcode as usize][RIGHT] as i32) < j {
                            self.sound.channel_new_volume[opcode as usize][RIGHT] = j as u8;
                        }
                        int_stack.push(1);
                    }
                    OPCODE_PLAYMUSIC => {
                        // Plays a music file
                        opcode = int_stack.pop() as u8; // Mode
                        i = int_stack.pop(); // Start time
                        call_address = int_stack.pop() as u32; // Mus file start
                        self.play_music(call_address, i as u16, opcode);
                        int_stack.push(1);
                    }
                    OPCODE_UPDATEFILES => {
                        // Begins the file update process...
                        opcode = int_stack.pop() as u8; // Mode
                        if opcode == UPDATE_END {
                            if self.datafile.update_performed {
                                // Unload all of the textures from the graphics card
                                self.display_unload_all_textures();

                                // Stop playing any sounds
                                self.sound_reset_channels();

                                // Decompress any changed data files (ogg, jpg, pcx, etc...)  Overwrites old RAW and RGB and EKO files...
                                self.sdf_decode(SDF_FLAG_WAS_UPDATED, false);
                                self.ddd_magic_update_thing(SDF_FLAG_WAS_UPDATED);
                                self.render_crunch_all(SDF_FLAG_WAS_UPDATED);
                                if !DEVTOOL {
                                    self.compiler.compiler_error = false;
                                }
                                while !self.src_stage_compile(SRC_FUNCTIONIZE, SDF_ALL) {}

                                // Twiddle this and that
                                self.datafile.update_active = false;
                                self.sdf_flag_clear(SDF_FLAG_WAS_UPDATED);
                                self.message.sanitize_file = NULL;
                                if !DEVTOOL {
                                    self.message_reset();
                                }
                                self.message_setup();

                                // Update addresses so things don't explode...
                                self.damage_setup();
                                self.display_kanji_setup();

                                // Find and run LANGUAGE.Setup() and ITEMREG.Setup()...
                                arg_address = self.sdf_find_filetype("LANGUAGE", SDF_FILE_IS_RUN);
                                if arg_address != NULL {
                                    arg_address = self.sdf_index_get_data(arg_address);
                                    call_address = self.script.current_object_data;
                                    self.script.script_temp_i = self.script.current_object_item as i32;
                                    self.fast_run_script(arg_address, FAST_FUNCTION_SETUP, self.common.mainbuffer);
                                    self.script.current_object_data = call_address;
                                    self.script.current_object_item = self.script.script_temp_i as u16;
                                }
                                arg_address = self.sdf_find_filetype("ITEMREG", SDF_FILE_IS_RUN);
                                if arg_address != NULL {
                                    arg_address = self.sdf_index_get_data(arg_address);
                                    call_address = self.script.current_object_data;
                                    self.script.script_temp_i = self.script.current_object_item as i32;
                                    self.fast_run_script(arg_address, FAST_FUNCTION_SETUP, self.common.mainbuffer);
                                    self.script.current_object_data = call_address;
                                    self.script.current_object_item = self.script.script_temp_i as u16;
                                }

                                // Reload the new textures
                                self.display_load_all_textures();
                            }
                        } else if opcode == UPDATE_RECOMPILE {
                            // Get script names for each object
                            self.obj_recompile_start();

                            // Recompile all of the SRC files that've been updated...
                            crate::base::logfile::reset_errors();
                            self.src_define_setup();
                            self.compiler.compiler_error = false;
                            self.src_stage_compile(SRC_HEADERIZE, SDF_FLAG_WAS_UPDATED);
                            self.src_stage_compile(SRC_COMPILERIZE, SDF_FLAG_WAS_UPDATED);

                            // Relink the RUN files...
                            while !self.src_stage_compile(SRC_FUNCTIONIZE, SDF_ALL) {}
                            self.damage_setup(); // Need to keep track of PNUMBER.RUN...

                            // Fill in the object script addresses based on the names...
                            self.obj_recompile_end();
                            keepgoing = 0;

                            // Find and run LANGUAGE.Setup() and ITEMREG.Setup()...
                            arg_address = self.sdf_find_filetype("LANGUAGE", SDF_FILE_IS_RUN);
                            if arg_address != NULL {
                                arg_address = self.sdf_index_get_data(arg_address);
                                call_address = self.script.current_object_data;
                                self.script.script_temp_i = self.script.current_object_item as i32;
                                self.fast_run_script(arg_address, FAST_FUNCTION_SETUP, self.common.mainbuffer);
                                self.script.current_object_data = call_address;
                                self.script.current_object_item = self.script.script_temp_i as u16;
                            }
                            arg_address = self.sdf_find_filetype("ITEMREG", SDF_FILE_IS_RUN);
                            if arg_address != NULL {
                                arg_address = self.sdf_index_get_data(arg_address);
                                call_address = self.script.current_object_data;
                                self.script.script_temp_i = self.script.current_object_item as i32;
                                self.fast_run_script(arg_address, FAST_FUNCTION_SETUP, self.common.mainbuffer);
                                self.script.current_object_data = call_address;
                                self.script.current_object_item = self.script.script_temp_i as u16;
                            }
                        } else if opcode == UPDATE_SDFSAVE {
                            // Save the datafile
                            self.sdf_save(SDF_PATH);
                        } else if opcode == UPDATE_SDFREORGANIZE {
                            // Reorganize the datafile
                            self.sdf_reorganize_index();
                        } else {
                            // Reload all of the textures...
                            self.display_unload_all_textures();
                            self.display_load_all_textures();
                        }
                    }
                    OPCODE_SIN => {
                        e = float_stack.pop(); // angle from 0 to 360...
                        e = self.common.sine_table[((e * 182.04444) as i32 as u16 >> 4) as usize];
                        float_stack.push(e);
                    }
                    OPCODE_ACQUIRETARGET => {
                        // Should only be called by particles or characters...
                        self.script.script_temp_e = float_stack.pop(); // Radius...
                        call_address = int_stack.pop() as u32; // Script File pointer...
                        let j = int_stack.pop(); // Flags...

                        self.script.script_temp_i = MAX_CHARACTER as i32; // The best character we've found...
                        self.script.script_temp_e = self.script.script_temp_e * self.script.script_temp_e; // The best distance we've found...  Square'd actually...
                        self.script.script_temp_f = self.script.script_temp_e; // The original radius square'd...
                        i = 0;
                        while i < MAX_CHARACTER as i32 {
                            // Is this character on?
                            if self.object.main_character_on[i as usize] != 0 {
                                let target = Character::nth(i as u32);

                                // First check team...
                                if (self.mem[target.team()] == TEAM_NEUTRAL && j & ACQUIRE_SEE_NEUTRAL != 0)
                                    || (self.mem[target.team()] > TEAM_NEUTRAL
                                        && self.mem[target.team()] != self.mem[self.current_object().team()]
                                        && j & ACQUIRE_SEE_ENEMY != 0)
                                    || (self.mem[target.team()] == self.mem[self.current_object().team()]
                                        && j & ACQUIRE_SEE_FRIENDLY != 0)
                                {
                                    // Team is valid...  Now check specified script...
                                    if call_address == NULL
                                        || self.object.main_character_script_start[i as usize] == call_address
                                    {
                                        // Script is okay or not specified...  But let's check for some other miscellaneous stuff...
                                        if self.mem[target.action()] != ACTION_RIDE
                                            && self.mem.get(target.invincible_timer()) < 1000
                                            && (j & ACQUIRE_IGNORE_COLLISION != 0
                                                || self.mem.get(target.flags()) & CHAR_NO_COLLISION == 0)
                                        {
                                            // Check for mimic hiding...
                                            if !(self.mem[target.virtue_flags()] & VIRTUE_FLAG_STILL_HIDE != 0
                                                && self.mem[target.action()] == ACTION_STAND)
                                                || j & ACQUIRE_SEE_INVISIBLE != 0
                                            {
                                                // Limit to open mounts if that's what we're after...
                                                if (self.mem.get(target.flags()) & CHAR_CAN_BE_MOUNTED != 0
                                                    && self.mem.get(target.petrify_timer()) == 0
                                                    && self.mem[target.default_action()] != ACTION_KNOCK_OUT
                                                    && self.mem.get(target.rider()) >= MAX_CHARACTER)
                                                    || j & ACQUIRE_OPEN_MOUNT_ONLY == 0
                                                {
                                                    // Limit to standing characters if that's what we're after...
                                                    if self.mem[target.action()] < ACTION_KNOCK_OUT_BEGIN
                                                        || self.mem[target.action()] > ACTION_KNOCK_OUT_END
                                                        || j & ACQUIRE_STANDING_ONLY == 0
                                                    {
                                                        // Looks like a valid character, but is it in front of us (or can we see behind us)?
                                                        e = self.mem.get(target.x())
                                                            - self.mem.get(self.current_object().x());
                                                        f = self.mem.get(target.y())
                                                            - self.mem.get(self.current_object().y());
                                                        self.script.script_temp_j = j & ACQUIRE_SEE_BEHIND;
                                                        if let Some(ch) = self.current_character() {
                                                            // We're dealing with a character, so do a dot product with our matrix...
                                                            self.script.script_temp_j |=
                                                                (e * self.mem.get(ch.front_x())
                                                                    + f * self.mem.get(ch.front_y())
                                                                    > 0.0)
                                                                    as i32;
                                                            // Also make sure we don't return our own mount or ourself...
                                                            if i == self.mem.get(ch.mount()) as i32 || target == ch {
                                                                self.script.script_temp_j = 0;
                                                            }
                                                        } else {
                                                            // We're dealing with a particle, so dot with our velocity vector...
                                                            self.script.script_temp_j |= (e * self
                                                                .mem
                                                                .get(self.current_object().velocity_x())
                                                                + f * self.mem.get(self.current_object().velocity_y())
                                                                > 0.0)
                                                                as i32;
                                                        }
                                                        if self.script.script_temp_j != 0 {
                                                            // It's either in front of us, or we've got wrap-around eyes...
                                                            e = e * e + f * f;
                                                            if !(self.mem[target.alpha()] > 100
                                                                || j & ACQUIRE_SEE_INVISIBLE != 0)
                                                            {
                                                                // Our target is invisible, and we can't see 'em...  But we can still smell 'em at close range...
                                                                self.script.script_temp_f = 225.0;
                                                                // 15 foot radius...
                                                            }
                                                            // But is it within the specified radius?
                                                            if e < self.script.script_temp_f {
                                                                // Shorten the distance depending on max hits of opponent
                                                                e /= (self.mem[target.hits_max()] as u16 as i32 + 1)
                                                                    as f32;

                                                                // Is it our best distance yet?
                                                                if e < self.script.script_temp_e {
                                                                    // Looks like we've got a new best character...
                                                                    self.script.script_temp_i = i;
                                                                    self.script.script_temp_e = e;
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                            i += 1;
                        }
                        int_stack.push(self.script.script_temp_i); // Return the best character we found...
                    }
                    OPCODE_FINDPATH => {
                        // Modify gotoxy to be better...
                        // Make sure we're dealin' with a character...
                        let mut m: i32 = 0; // return code...
                        if let Some(ch) = self.current_character() {
                            m = self.room_findpath(
                                self.common.roombuffer,
                                ch.position().ptr(),
                                ch.goto().ptr(),
                                ch.goto().ptr(),
                                ch,
                            ) as i32;
                        }
                        int_stack.push(m);
                    }
                    OPCODE_BUTTONPRESS => {
                        let k = int_stack.pop(); // axis (or time)
                        let j = int_stack.pop(); // button
                        i = int_stack.pop(); // code...
                                             // Make sure we're dealin' with a character...
                        if let Some(ch) = self.current_character() {
                            self.script.script_temp_i = ch.number() as i32;
                            self.character_button_function(self.script.script_temp_i as u16, i as u8, j as u8, k as u8);
                        }
                    }
                    OPCODE_AUTOAIM => {
                        let k = int_stack.pop(); // function return type (X, Y, Z, or CRUNCH...  Must do CRUNCH first)
                        let j = int_stack.pop(); // cone angle (0-65535...  16384 is 90'...)
                        i = int_stack.pop(); // aimer's dexterity (dexterity of 0 is completely random angle, dexterity 50 is aimed precisely at a target enemy, dexterity 25 is a 50-50 mix)
                        self.script.script_temp_j = int_stack.pop(); // aimer's team
                        self.script.script_temp_i = int_stack.pop(); // aimer's spin
                        f = float_stack.pop(); // speed z
                        e = float_stack.pop(); // speed xy

                        // Are we crunchin', or just returning values?
                        if k < AUTOAIM_CRUNCH && k > -1 {
                            // Just returning values...
                            if k == AUTOAIM_TARGET {
                                // I hope this works...  Converting a short to a float...
                                // !!!BAD!!!
                                // !!!BAD!!!  Check this...  May need a +0.5 or somethin'...
                                // !!!BAD!!!
                                float_stack.push(self.script.autoaim_target as f32);
                            } else {
                                float_stack.push(self.script.autoaim_velocity_xyz[k as usize]);
                            }
                        } else {
                            // Doin' the big bad crunch...  Or trying anyway...  Make sure we're dealin' with a character first...
                            if let Some(ch) = self.current_character() {
                                self.autoaim_helper(
                                    e,
                                    f,
                                    self.script.script_temp_i as u16,
                                    self.script.script_temp_j as u8,
                                    i as u8,
                                    j as u16,
                                    self.mem[ch.height()],
                                    k as u8,
                                );
                            } else {
                                // Looks like we've got a particle...  0 for height...
                                self.autoaim_helper(
                                    e,
                                    f,
                                    self.script.script_temp_i as u16,
                                    self.script.script_temp_j as u8,
                                    i as u8,
                                    j as u16,
                                    0,
                                    k as u8,
                                );
                            }
                            float_stack.push(0.0);
                        }
                    }
                    OPCODE_ROOMHEIGHTXY => {
                        f = float_stack.pop(); // y position
                        e = float_stack.pop(); // x position
                        self.script.script_temp_e = self.room_heightmap_height(self.common.roombuffer, e, f);
                        float_stack.push(self.script.script_temp_e);
                    }
                    OPCODE_WINDOWBORDER => {
                        // Draws a window border on the screen...
                        let k = int_stack.pop(); // border flags
                        let j = int_stack.pop(); // h
                        i = int_stack.pop(); // w
                        self.script.script_window_y = float_stack.pop(); // y
                        self.script.script_window_x = float_stack.pop(); // x
                        opcode = int_stack.peek() as u8; // get_nopop_int_stack(opcode)...  // draggable...
                        let win = self.current_window();
                        self.script.script_window_x =
                            self.script.script_window_x * self.script.script_window_scale + self.mem.get(win.x());
                        self.script.script_window_y =
                            self.script.script_window_y * self.script.script_window_scale + self.mem.get(win.y());
                        if DEVTOOL {
                            self.render.script_window_w = i as f32 * self.script.script_window_scale;
                            self.render.script_window_h = j as f32 * self.script.script_window_scale;
                        }

                        // Allow the players to drag windows around...  Also check if the cursor is inside the window...
                        if opcode != 0
                            && self.input.mouse_down[BUTTON0] != 0
                            && self.input.mouse_last_object == self.script.current_object_data
                            && self.input.mouse_last_item == DRAG_ITEM
                            && self.input.mouse_last_x > self.script.script_window_x - self.script.script_window_scale
                            && self.input.mouse_last_y > self.script.script_window_y - self.script.script_window_scale
                            && self.input.mouse_last_x
                                < self.script.script_window_x
                                    + self.script.script_window_scale
                                    + i as f32 * self.script.script_window_scale
                            && self.input.mouse_last_y
                                < self.script.script_window_y + j as f32 * self.script.script_window_scale
                        {
                            if DEVTOOL && opcode != BORDER_DRAG {
                                // Modeler tools...
                                self.select_with_mouse(opcode, i, j);
                            } else {
                                // Allow dragging
                                self.mem.set(
                                    win.x(),
                                    self.mem.get(win.x()) + (self.input.mouse_x - self.input.mouse_last_x),
                                );
                                self.mem.set(
                                    win.y(),
                                    self.mem.get(win.y()) + (self.input.mouse_y - self.input.mouse_last_y),
                                );
                                self.script.script_window_x += self.input.mouse_x - self.input.mouse_last_x;
                                self.script.script_window_y += self.input.mouse_y - self.input.mouse_last_y;
                                if DEVTOOL {
                                    self.render.selection_box_on = false;
                                }
                            }
                        }
                        if self.input.mouse_x > self.script.script_window_x - self.script.script_window_scale
                            && self.input.mouse_y > self.script.script_window_y - self.script.script_window_scale
                            && self.input.mouse_x
                                < self.script.script_window_x
                                    + self.script.script_window_scale
                                    + i as f32 * self.script.script_window_scale
                            && self.input.mouse_y
                                < self.script.script_window_y
                                    + self.script.script_window_scale
                                    + j as f32 * self.script.script_window_scale
                        {
                            self.input.mouse_current_object = self.script.current_object_data;
                            self.input.mouse_current_item = NO_ITEM;
                            if self.input.mouse_pressed[BUTTON0]
                                && self.input.mouse_last_object == self.script.current_object_data
                            {
                                self.promote_current_window();
                            }
                            if opcode != 0
                                && (self.input.mouse_pressed[BUTTON0] || self.input.mouse_last_item == DRAG_ITEM)
                            {
                                self.input.mouse_current_item = DRAG_ITEM;
                            }
                        }

                        // Draw the window
                        self.display_window(
                            self.script.script_window_x,
                            self.script.script_window_y,
                            i as f32,
                            j as f32,
                            self.script.script_window_scale,
                            k as u16,
                        );
                    }
                    OPCODE_WINDOWSTRING => {
                        // Draws a string within a window border...
                        arg_address = int_stack.pop() as u32; // string
                        f = float_stack.pop(); // y
                        e = float_stack.pop(); // x
                        i = int_stack.pop(); // color
                        self.mem[COLOR_TEMP] = (i >> 16) as u8;
                        self.mem[COLOR_TEMP + 1] = (i >> 8) as u8;
                        self.mem[COLOR_TEMP + 2] = i as u8;
                        self.display_color(COLOR_TEMP);
                        if i == 0 {
                            // Black text should use the book texture...
                            display_pick_texture(self.display.texture_bookfnt);
                        } else {
                            // Normal text
                            display_pick_texture(self.display.texture_ascii);
                        }
                        e = e * self.script.script_window_scale + self.script.script_window_x;
                        f = f * self.script.script_window_scale + self.script.script_window_y;
                        self.display_string(arg_address, e, f, self.script.script_window_scale);
                        int_stack.push(1);
                    }
                    OPCODE_WINDOWMINILIST => {
                        // Adds a mini list style input within a window border...
                        arg_address = int_stack.pop() as u32; // option string
                        let k = int_stack.pop(); // expansion state
                        let j = int_stack.pop(); // h
                        i = int_stack.pop(); // w
                        f = float_stack.pop(); // y
                        e = float_stack.pop(); // x

                        let mut m: i32 = 0;
                        opcode = 0;
                        if j > 0 && i > 0 {
                            e = e * self.script.script_window_scale + self.script.script_window_x;
                            f = f * self.script.script_window_scale + self.script.script_window_y;
                            self.display_mini_list(
                                arg_address,
                                e,
                                f,
                                i as u8,
                                j as u8,
                                self.script.script_window_scale,
                                k as u16,
                            );

                            // Input handling...
                            opcode = k as u8; // The expansion information
                            keepgoing = 0; // Count of mice not over item
                            m = k >> 8; // The selected list item...

                            if self.input.mouse_last_object == self.script.current_object_data
                                && self.input.mouse_last_item == self.script.current_object_item
                            {
                                // Able to handle input clicks...
                                if self.input.mouse_pressed[BUTTON0] && opcode < 129 {
                                    opcode = 129;
                                    // Delay window ordering effect until after all windows have been drawn...
                                    self.promote_current_window();
                                } else {
                                    if opcode > 128 {
                                        // List is expanding
                                        if opcode < 239 {
                                            opcode += 16;
                                        } else {
                                            // List is fully expanded...  Check for selection...
                                            self.script.script_temp_f = f + 1.5 * self.script.script_window_scale;
                                            opcode = 255;
                                            if self.input.mouse_y > self.script.script_temp_f {
                                                opcode = ((self.input.mouse_y - self.script.script_temp_f)
                                                    / self.script.script_window_scale)
                                                    as i32
                                                    as u8;
                                                if (opcode as i32) < j {
                                                    self.script.script_temp_e =
                                                        e + self.script.script_window_scale * i as f32;
                                                    self.script.script_temp_f +=
                                                        self.script.script_window_scale * opcode as f32;
                                                    self.script.script_temp_y =
                                                        self.script.script_temp_f + self.script.script_window_scale;
                                                    self.display_highlight(
                                                        e,
                                                        self.script.script_temp_f,
                                                        self.script.script_temp_e,
                                                        self.script.script_temp_y,
                                                    );
                                                }
                                            }
                                            if self.input.mouse_pressed[BUTTON0]
                                                || self.input.mouse_unpressed[BUTTON0] != 0
                                            {
                                                // Did we pick something?
                                                if (opcode as i32) < j {
                                                    // Remember the selection, and make it shrink again...
                                                    self.input.mouse_current_item = self.script.current_object_item;
                                                    m = opcode as i32;
                                                    opcode = 128;
                                                } else {
                                                    if self.input.mouse_pressed[BUTTON0] {
                                                        // Make it shrink again...
                                                        opcode = 128;
                                                    } else {
                                                        // Unclick doesn't close on main entry...
                                                        opcode = 255;
                                                    }
                                                }
                                            } else {
                                                // Stay expanded
                                                opcode = 255;
                                            }
                                        }
                                    } else {
                                        // Mouse is over button, so make it highlight...
                                        opcode = 128;
                                    }
                                }
                            } else {
                                // Mouse isn't over button, so make it shrink...
                                keepgoing += 1;
                            }

                            // Is it expanded???
                            if opcode > 128 {
                                // Yup...  Need to check even if cursor isn't inside window...
                                if self.input.mouse_x > e
                                    && self.input.mouse_y > f
                                    && self.input.mouse_x < e + i as f32 * self.script.script_window_scale
                                    && self.input.mouse_y < f + (j + 2) as f32 * self.script.script_window_scale
                                {
                                    self.input.mouse_current_object = self.script.current_object_data;
                                    self.input.mouse_current_item = self.script.current_object_item;
                                }
                            } else {
                                // Nope...  Only check if cursor is inside window...
                                if self.input.mouse_current_object == self.script.current_object_data
                                    && self.input.mouse_x > e
                                    && self.input.mouse_y > f
                                    && self.input.mouse_x < e + i as f32 * self.script.script_window_scale
                                    && self.input.mouse_y < f + self.script.script_window_scale
                                {
                                    self.input.mouse_current_item = self.script.current_object_item;
                                }
                            }

                            // Make the button shrink
                            if keepgoing != 0 {
                                if opcode > 128 {
                                    opcode = 128;
                                }
                                opcode -= 4;
                                if opcode > 128 {
                                    opcode = 0;
                                }
                            }
                            keepgoing = 1; // so we don't kill the script...
                        }

                        self.script.current_object_item += 1;
                        m = m << 8 | opcode as i32;
                        int_stack.push(m);
                    }
                    OPCODE_WINDOWSLIDER => {
                        // Adds a slider style input within a window border...
                        let mut k = int_stack.pop(); // dinglethorpe position
                        let j = int_stack.pop(); // h
                        i = int_stack.pop(); // w
                        f = float_stack.pop(); // y
                        e = float_stack.pop(); // x
                        e = e * self.script.script_window_scale + self.script.script_window_x;
                        f = f * self.script.script_window_scale + self.script.script_window_y;
                        self.display_slider(e, f, i as u8, j as u8, self.script.script_window_scale, k as f32 / 255.0);

                        // Input handling...
                        if i > j {
                            e += 0.5 * self.script.script_window_scale;
                        } else {
                            f += 0.5 * self.script.script_window_scale;
                        }

                        if self.input.mouse_last_item == self.script.current_object_item
                            && self.input.mouse_last_object == self.script.current_object_data
                        {
                            if self.input.mouse_down[BUTTON0] != 0 {
                                self.input.mouse_current_item = self.script.current_object_item;
                                self.input.mouse_current_object = self.script.current_object_data;
                                if i > j {
                                    // Horizontal...
                                    self.script.script_temp_e = (i - 1) as f32 * self.script.script_window_scale;
                                    k = ((self.input.mouse_x - e) / self.script.script_temp_e * 255.0) as i32;
                                    if k < 0 {
                                        k = 0;
                                    }
                                    if k > 255 {
                                        k = 255;
                                    }
                                } else {
                                    // Vertical...
                                    self.script.script_temp_f = (j - 1) as f32 * self.script.script_window_scale;
                                    k = ((self.input.mouse_y - f) / self.script.script_temp_f * 255.0) as i32;
                                    if k < 0 {
                                        k = 0;
                                    }
                                    if k > 255 {
                                        k = 255;
                                    }
                                }
                            } else {
                                self.input.mouse_last_item = NO_ITEM;
                            }
                        } else {
                            // Is the mouse inside the slider?
                            if self.input.mouse_x > e && self.input.mouse_y > f {
                                if i > j {
                                    // Horizontal...
                                    self.script.script_temp_e = e + (i - 1) as f32 * self.script.script_window_scale;
                                    if self.input.mouse_x < self.script.script_temp_e
                                        && self.input.mouse_y < f + self.script.script_window_scale
                                        && self.input.mouse_pressed[BUTTON0]
                                    {
                                        self.input.mouse_current_item = self.script.current_object_item;
                                        self.input.mouse_current_object = self.script.current_object_data;
                                        // Delay window ordering effect until after all windows have been drawn...
                                        self.promote_current_window();
                                    }
                                } else {
                                    // Vertical
                                    self.script.script_temp_f = f + (j - 1) as f32 * self.script.script_window_scale;
                                    if self.input.mouse_x < e + self.script.script_window_scale
                                        && self.input.mouse_y < self.script.script_temp_f
                                        && self.input.mouse_pressed[BUTTON0]
                                    {
                                        self.input.mouse_current_item = self.script.current_object_item;
                                        self.input.mouse_current_object = self.script.current_object_data;
                                        // Delay window ordering effect until after all windows have been drawn...
                                        self.promote_current_window();
                                    }
                                }
                            }
                        }

                        self.script.current_object_item += 1;
                        int_stack.push(k);
                    }
                    OPCODE_WINDOWIMAGE => {
                        let mut k = int_stack.pop(); // current state
                        arg_address = int_stack.pop() as u32; // alt text string
                        call_address = int_stack.pop() as u32; // image file
                        self.script.script_temp_f = float_stack.pop(); // h
                        self.script.script_temp_e = float_stack.pop(); // w
                        f = float_stack.pop(); // y
                        e = float_stack.pop(); // x
                        e = e * self.script.script_window_scale + self.script.script_window_x; // Top left x
                        f = f * self.script.script_window_scale + self.script.script_window_y; // Top left y
                        self.script.script_temp_e = self.script.script_window_scale * self.script.script_temp_e + e; // Bottom right x
                        self.script.script_temp_f = self.script.script_window_scale * self.script.script_temp_f + f; // Bottom right y

                        // Draw the image...  Can pass NULL instead of a filename to act as a hotspot...
                        if call_address != NULL {
                            if call_address == 1 {
                                // Kanji image...
                                if arg_address != NULL {
                                    self.display_color(BLACK);
                                } else {
                                    self.display_color(WHITE);
                                }
                                self.display_kanji(
                                    k as u16,
                                    e,
                                    f,
                                    self.script.script_temp_e - e,
                                    self.script.script_temp_f - f,
                                );
                                k = 0;
                                arg_address = NULL;
                            } else {
                                // Normal image...
                                self.display_color(WHITE);
                                call_address += 2;
                                display_image(
                                    e,
                                    f,
                                    self.script.script_temp_e,
                                    self.script.script_temp_f,
                                    self.mem.u32(call_address),
                                );
                            }
                        }

                        // Check mouse over...
                        let mut m: i32 = 0;
                        if self.input.mouse_x > e
                            && self.input.mouse_y > f
                            && self.input.mouse_x < self.script.script_temp_e
                            && self.input.mouse_y < self.script.script_temp_f
                        {
                            self.input.mouse_current_object = self.script.current_object_data;
                            self.input.mouse_current_item = self.script.current_object_item;
                            if self.input.mouse_last_object == self.script.current_object_data
                                && self.input.mouse_last_item == self.script.current_object_item
                            {
                                // Cap the alt text timer at 50...
                                if k < 50 {
                                    k += (self.engine.main_frame_skip as i32) << 1;
                                    if k > 50 {
                                        k = 50;
                                    }
                                }
                                m += 1;

                                // Draw the alternate text...
                                if k >= 50 {
                                    // Allow scripts to use NULL for alt text...
                                    if arg_address != NULL {
                                        // Display it later...  With cursor drawings...
                                        self.mem.strcpy(MOUSE_TEXT, arg_address);
                                    }
                                }

                                // Handle clicks...
                                if self.input.mouse_pressed[BUTTON0] {
                                    k = 255;
                                    // Delay window ordering effect until after all windows have been drawn...
                                    self.promote_current_window();
                                }
                            }
                        }

                        // Kill alt text timer if there aren't any mice over it...
                        if m == 0 {
                            if k > 250 {
                                k -= 1;
                            } else {
                                k = 0;
                            }
                        }

                        self.script.current_object_item += 1;
                        int_stack.push(k);
                    }
                    OPCODE_WINDOWTRACKER => {
                        // The tracker tool for making .MUS files...
                        opcode = int_stack.pop() as u8; // pan
                        let m = int_stack.pop(); // volume
                        let k = int_stack.pop(); // instrument
                        let j = int_stack.pop(); // seconds to display
                        i = int_stack.pop(); // time offset
                        call_address = int_stack.pop() as u32; // MUS file data
                        self.script.script_temp_f = float_stack.pop(); // h
                        self.script.script_temp_e = float_stack.pop(); // w
                        f = float_stack.pop(); // y
                        e = float_stack.pop(); // x
                        if DEVTOOL {
                            e = e * self.script.script_window_scale + self.script.script_window_x; // Top left x
                            f = f * self.script.script_window_scale + self.script.script_window_y; // Top left y
                            self.script.script_temp_e = self.script.script_window_scale * self.script.script_temp_e + e; // Bottom right x
                            self.script.script_temp_f = self.script.script_window_scale * self.script.script_temp_f + f; // Bottom right y
                            int_stack.push(self.tool_tracker(
                                e,
                                f,
                                self.script.script_temp_e,
                                self.script.script_temp_f,
                                call_address,
                                i,
                                j,
                                k,
                                m,
                                opcode,
                            ));
                        } else {
                            int_stack.push(0);
                        }
                        self.script.current_object_item += 1;
                    }
                    OPCODE_WINDOWBOOK => {
                        // Draws the top 2/3 pages of a book and the associated text...
                        call_address = int_stack.pop() as u32; // filedata
                        let mut m = int_stack.pop(); // pageturn
                        let k = int_stack.pop(); // number of pages
                        let j = int_stack.pop(); // h (15)
                        i = int_stack.pop(); // w (25)
                        f = float_stack.pop(); // y
                        e = float_stack.pop(); // x

                        opcode = (m >> 5) as u8; // The current page (must be less than number of pages...  0 if one page... )
                        opcode <<= 1; // Always an even number...  Page to display on right side...
                        m &= 31; // The current frame
                        e = e * self.script.script_window_scale + self.script.script_window_x; // Top left x
                        f = f * self.script.script_window_scale + self.script.script_window_y; // Top left y
                        self.script.script_temp_e = self.script.script_window_scale * 0.75;
                        self.script.script_temp_i = i * j; // Page skip...

                        // Filesize must be w*h*pages
                        // Draw the pages...
                        if m != 0 {
                            // Left page
                            if opcode != 0 && (opcode as i32 - 1) < k {
                                self.display_book_page(
                                    call_address + self.script.script_temp_i as u32 * (opcode as u32 - 1),
                                    e,
                                    f,
                                    PAGE_XY + 6696,
                                    self.script.script_temp_e,
                                    i,
                                    j,
                                    true,
                                    opcode - 1,
                                );
                            } else {
                                self.display_book_page(
                                    NULL,
                                    e,
                                    f,
                                    PAGE_XY + 6696,
                                    self.script.script_temp_e,
                                    i,
                                    j,
                                    true,
                                    opcode - 1,
                                );
                            }

                            // Right page
                            if (opcode as i32 + 2) < k {
                                self.display_book_page(
                                    call_address + self.script.script_temp_i as u32 * (opcode as u32 + 2),
                                    e,
                                    f,
                                    PAGE_XY,
                                    self.script.script_temp_e,
                                    i,
                                    j,
                                    false,
                                    opcode + 2,
                                );
                            } else {
                                self.display_book_page(
                                    NULL,
                                    e,
                                    f,
                                    PAGE_XY,
                                    self.script.script_temp_e,
                                    i,
                                    j,
                                    false,
                                    opcode + 2,
                                );
                            }

                            // Turning page
                            if (opcode as i32) < k {
                                self.display_book_page(
                                    call_address + self.script.script_temp_i as u32 * opcode as u32,
                                    e,
                                    f,
                                    PAGE_XY + m as u32 * 216,
                                    self.script.script_temp_e,
                                    i,
                                    j,
                                    false,
                                    opcode,
                                );
                            } else {
                                self.display_book_page(
                                    NULL,
                                    e,
                                    f,
                                    PAGE_XY + m as u32 * 216,
                                    self.script.script_temp_e,
                                    i,
                                    j,
                                    false,
                                    opcode,
                                );
                            }
                            if (opcode as i32 + 1) < k {
                                self.display_book_page(
                                    call_address + self.script.script_temp_i as u32 * (opcode as u32 + 1),
                                    e,
                                    f,
                                    PAGE_XY + m as u32 * 216,
                                    self.script.script_temp_e,
                                    i,
                                    j,
                                    true,
                                    opcode + 1,
                                );
                            } else {
                                self.display_book_page(
                                    NULL,
                                    e,
                                    f,
                                    PAGE_XY + m as u32 * 216,
                                    self.script.script_temp_e,
                                    i,
                                    j,
                                    true,
                                    opcode + 1,
                                );
                            }
                        } else {
                            // Left page
                            if opcode != 0 && (opcode as i32 - 1) < k {
                                self.display_book_page(
                                    call_address + self.script.script_temp_i as u32 * (opcode as u32 - 1),
                                    e,
                                    f,
                                    PAGE_XY + 6696,
                                    self.script.script_temp_e,
                                    i,
                                    j,
                                    true,
                                    opcode - 1,
                                );
                            } else {
                                self.display_book_page(
                                    NULL,
                                    e,
                                    f,
                                    PAGE_XY + 6696,
                                    self.script.script_temp_e,
                                    i,
                                    j,
                                    true,
                                    opcode - 1,
                                );
                            }

                            // Right page
                            if (opcode as i32) < k {
                                self.display_book_page(
                                    call_address + self.script.script_temp_i as u32 * opcode as u32,
                                    e,
                                    f,
                                    PAGE_XY,
                                    self.script.script_temp_e,
                                    i,
                                    j,
                                    false,
                                    opcode,
                                );
                            } else {
                                self.display_book_page(
                                    NULL,
                                    e,
                                    f,
                                    PAGE_XY,
                                    self.script.script_temp_e,
                                    i,
                                    j,
                                    false,
                                    opcode,
                                );
                            }
                        }
                        int_stack.push(1);
                    }
                    OPCODE_WINDOWINPUT => {
                        let k = int_stack.pop(); // next item offset
                        call_address = int_stack.pop() as u32; // string
                        i = int_stack.pop(); // w
                        f = float_stack.pop(); // y
                        e = float_stack.pop(); // x

                        // Draw the box...
                        e = e * self.script.script_window_scale + self.script.script_window_x; // Top left x
                        f = f * self.script.script_window_scale + self.script.script_window_y; // Top left y

                        // Is this the active input box?
                        if self.input.last_input_object == self.script.current_object_data
                            && self.input.last_input_item == self.script.current_object_item
                        {
                            // Yup...  Draw cursor and check keyboard...
                            self.input.input_active = 3;
                            self.display_input(
                                call_address,
                                e,
                                f,
                                i as i8,
                                self.script.script_window_scale,
                                self.input.last_input_cursor_pos as i8,
                            );
                            if self.input.last_input_cursor_pos >= 0 && self.input.last_input_cursor_pos < i {
                                opcode = self.input_read_key_buffer();
                                if opcode != 0 {
                                    // We have input...
                                    if opcode == 8 || opcode == 127 {
                                        self.input.last_input_cursor_pos -= 1;
                                        if self.input.last_input_cursor_pos < 0 {
                                            self.input.last_input_cursor_pos = 0;
                                        }
                                        self.mem[call_address + self.input.last_input_cursor_pos as u32] = 0;
                                    } else {
                                        if opcode == 13 {
                                            // Enter key...
                                            self.input.last_input_cursor_pos = 255;
                                            self.input.last_input_item += k as u16;
                                            // Offset to next item
                                        } else if self.input.last_input_cursor_pos < i - 1 {
                                            // Some other key...
                                            self.mem[call_address + self.input.last_input_cursor_pos as u32] = opcode;
                                            self.input.last_input_cursor_pos += 1;
                                            self.mem[call_address + self.input.last_input_cursor_pos as u32] = 0;
                                        }
                                    }
                                }
                            }
                            int_stack.push(self.input.last_input_cursor_pos);
                            if self.input.last_input_cursor_pos == 255 {
                                self.input.last_input_cursor_pos = 0;
                            }
                        } else {
                            // Nope... Don't draw cursor
                            self.display_input(call_address, e, f, i as i8, self.script.script_window_scale, -1);
                            int_stack.push(-1);
                        }

                        // Check input handling...
                        self.script.script_temp_e = e + i as f32 * self.script.script_window_scale;
                        self.script.script_temp_f = f + self.script.script_window_scale;

                        if self.input.mouse_x > e
                            && self.input.mouse_y > f
                            && self.input.mouse_x < self.script.script_temp_e
                            && self.input.mouse_y < self.script.script_temp_f
                        {
                            self.input.mouse_current_object = self.script.current_object_data;
                            self.input.mouse_current_item = self.script.current_object_item;
                            if (self.input.mouse_pressed[BUTTON0] || self.input.mouse_pressed[1])
                                && self.input.mouse_last_object == self.script.current_object_data
                                && self.input.mouse_last_item == self.script.current_object_item
                            {
                                // Only allow one input box to take from the keyboard...
                                self.input.last_input_object = self.script.current_object_data;
                                self.input.last_input_item = self.script.current_object_item;
                                {
                                    self.input.key_buffer_read = 0;
                                    self.input.key_buffer_write = 0;
                                }
                                if self.input.mouse_pressed[BUTTON0] {
                                    // Keep the current string...
                                    self.input.last_input_cursor_pos = self.mem.strlen(call_address);
                                } else {
                                    // Kill the current string...
                                    self.mem[call_address] = 0;
                                    self.input.last_input_cursor_pos = 0;
                                }

                                // Delay window ordering effect until after all windows have been drawn...
                                self.promote_current_window();
                            }
                        }

                        self.script.current_object_item += 1;
                    }
                    OPCODE_WINDOWEMACS => {
                        if DEVTOOL {
                            call_address = int_stack.pop() as u32; // file
                            let m = int_stack.pop(); // cursorx,cursory,scrolldown
                            let k = int_stack.pop(); // h
                            i = int_stack.pop(); // w
                            f = float_stack.pop(); // y
                            e = float_stack.pop(); // x
                            int_stack.push(self.window_emacs(e, f, i, k, m, call_address));
                        }
                    }
                    OPCODE_WINDOWMEGAIMAGE => {
                        // Draw a deformable, blendable, colorable image...
                        call_address = int_stack.pop() as u32; // Image file
                        let k = int_stack.pop(); // Alpha + Blend mode
                        i = int_stack.pop(); // Color

                        // Texture coordinates
                        f = float_stack.pop(); // ty
                        e = float_stack.pop(); // tx
                        self.script.script_texpoint[2][Y] = f; // t2y
                        self.script.script_texpoint[2][X] = e; // t2x
                        self.script.script_texpoint[3][Y] = f; // t3y
                        self.script.script_texpoint[1][X] = e; // t1x
                        f = float_stack.pop(); // ty
                        e = float_stack.pop(); // tx
                        self.script.script_texpoint[0][Y] = f; // t0y
                        self.script.script_texpoint[0][X] = e; // t0x
                        self.script.script_texpoint[1][Y] = f; // t1y
                        self.script.script_texpoint[3][X] = e; // t3x

                        // Shape coordinates
                        f = float_stack.pop(); // p3y
                        e = float_stack.pop(); // p3x
                        self.script.script_point[3][Y] =
                            f * self.script.script_window_scale + self.script.script_window_y;
                        self.script.script_point[3][X] =
                            e * self.script.script_window_scale + self.script.script_window_x;
                        f = float_stack.pop(); // p3y
                        e = float_stack.pop(); // p3x
                        self.script.script_point[2][Y] =
                            f * self.script.script_window_scale + self.script.script_window_y;
                        self.script.script_point[2][X] =
                            e * self.script.script_window_scale + self.script.script_window_x;
                        f = float_stack.pop(); // p3y
                        e = float_stack.pop(); // p3x
                        self.script.script_point[1][Y] =
                            f * self.script.script_window_scale + self.script.script_window_y;
                        self.script.script_point[1][X] =
                            e * self.script.script_window_scale + self.script.script_window_x;
                        f = float_stack.pop(); // p3y
                        e = float_stack.pop(); // p3x
                        self.script.script_point[0][Y] =
                            f * self.script.script_window_scale + self.script.script_window_y;
                        self.script.script_point[0][X] =
                            e * self.script.script_window_scale + self.script.script_window_x;

                        self.mem[COLOR_TEMP] = (i >> 16) as u8;
                        self.mem[COLOR_TEMP + 1] = (i >> 8) as u8;
                        self.mem[COLOR_TEMP + 2] = i as u8;
                        if k != 0 {
                            self.mem[COLOR_TEMP + 3] = k as u8;
                            self.display_color_alpha(COLOR_TEMP);
                            if k & ALPHA_LIGHT != 0 {
                                display_blend_light();
                            }
                        } else {
                            self.display_color(COLOR_TEMP);
                        }
                        if call_address == NULL {
                            display_texture_off();
                            // Draw the image
                            display_start_fan();
                            display_vertex_xy(self.script.script_point[0][X], self.script.script_point[0][Y]);
                            display_vertex_xy(self.script.script_point[1][X], self.script.script_point[1][Y]);
                            display_vertex_xy(self.script.script_point[2][X], self.script.script_point[2][Y]);
                            display_vertex_xy(self.script.script_point[3][X], self.script.script_point[3][Y]);
                            display_end();
                            display_texture_on();
                        } else {
                            call_address += 2;
                            display_pick_texture(self.mem.u32(call_address));
                            // Draw the image
                            display_start_fan();
                            display_texpos_xy(self.script.script_texpoint[0][X], self.script.script_texpoint[0][Y]);
                            display_vertex_xy(self.script.script_point[0][X], self.script.script_point[0][Y]);
                            display_texpos_xy(self.script.script_texpoint[1][X], self.script.script_texpoint[1][Y]);
                            display_vertex_xy(self.script.script_point[1][X], self.script.script_point[1][Y]);
                            display_texpos_xy(self.script.script_texpoint[2][X], self.script.script_texpoint[2][Y]);
                            display_vertex_xy(self.script.script_point[2][X], self.script.script_point[2][Y]);
                            display_texpos_xy(self.script.script_texpoint[3][X], self.script.script_texpoint[3][Y]);
                            display_vertex_xy(self.script.script_point[3][X], self.script.script_point[3][Y]);
                            display_end();
                        }
                        if k & ALPHA_LIGHT != 0 {
                            display_blend_trans();
                        }
                        int_stack.push(1);
                    }
                    OPCODE_WINDOW3DSTART => {
                        int_stack.pop(); // Detail level override  !!!BAD!!!  Unused...
                        self.script.script_temp_f = float_stack.pop(); // H
                        self.script.script_temp_e = float_stack.pop(); // W
                        f = float_stack.pop(); // Y
                        e = float_stack.pop(); // X

                        e = e * self.script.script_window_scale + self.script.script_window_x; // Top left x (0 - 400)
                        f = f * self.script.script_window_scale + self.script.script_window_y; // Top left y (0 - 300)
                        self.script.script_temp_e *= self.script.script_window_scale; // W (0 - 400)
                        self.script.script_temp_f *= self.script.script_window_scale; // H (0 - 300)

                        // Setup default lighting...
                        self.render.global_render_light_color_rgb[0] = 255;
                        self.render.global_render_light_color_rgb[1] = 255;
                        self.render.global_render_light_color_rgb[2] = 255;
                        self.render.global_render_light_offset_xy[X] = 0.75; // 0.25f;
                        self.render.global_render_light_offset_xy[Y] = 0.60; // 0.38f;

                        // Remember the position of the new viewport...
                        self.script.window3d_x = e;
                        self.script.window3d_y = f;
                        self.script.window3d_w = self.script.script_temp_e;
                        self.script.window3d_h = self.script.script_temp_f;

                        // 400x300 notation to true screen coordinates
                        self.script.return_float = self.display.screen_x as f32 / self.display.virtual_x;
                        e *= self.script.return_float;
                        self.script.script_temp_e *= self.script.return_float;
                        self.script.return_float = self.display.screen_y as f32 / self.display.virtual_y;
                        f *= self.script.return_float;
                        self.script.script_temp_f *= self.script.return_float;

                        // GL Likes lower left corner...  Cartesian coordinates
                        f = self.display.screen_y as f32 - f - self.script.script_temp_f;

                        // Set viewport
                        display_viewport(
                            e as i32,
                            f as i32,
                            self.script.script_temp_e as i32,
                            self.script.script_temp_f as i32,
                        );
                        display_zbuffer_on();

                        // Make depth work...
                        e = self.script.window3d_order as f32 * (0.5 / MAX_WINDOW as f32);
                        display_depth_overlay(e);
                        int_stack.push(1);
                    }
                    OPCODE_WINDOW3DEND => {
                        self.gl_load_matrix(WINDOW_CAMERA_MATRIX);
                        display_viewport(0, 0, self.display.screen_x, self.display.screen_y);
                        display_zbuffer_off();
                        display_depth_scene();
                        display_blend_trans();
                        int_stack.push(1);
                    }
                    OPCODE_WINDOW3DPOSITION => {
                        opcode = int_stack.pop() as u8; // Position type
                        self.script.script_temp_e = float_stack.pop(); // Z
                        f = float_stack.pop(); // Y
                        e = float_stack.pop(); // X
                        if opcode == WIN_CAMERA {
                            self.mem.set_f32(WINDOW3D_CAMERA_XYZ, e);
                            self.mem.set_f32(WINDOW3D_CAMERA_XYZ + 4, f);
                            self.mem.set_f32(WINDOW3D_CAMERA_XYZ + 8, self.script.script_temp_e);
                            self.display_look_at(WINDOW3D_CAMERA_XYZ, WINDOW3D_TARGET_XYZ);
                        } else if opcode == WIN_TARGET {
                            self.mem.set_f32(WINDOW3D_TARGET_XYZ, e);
                            self.mem.set_f32(WINDOW3D_TARGET_XYZ + 4, f);
                            self.mem.set_f32(WINDOW3D_TARGET_XYZ + 8, self.script.script_temp_e);
                        } else if opcode == WIN_LIGHT {
                            // !!!BAD!!!
                            // !!!BAD!!!
                            // !!!BAD!!!
                            // !!!BAD!!!
                            // !!!BAD!!!
                            // !!!BAD!!!
                            // !!!BAD!!!
                        } else if opcode == WIN_ORTHO {
                            // Special for modeler...
                            gl::matrix_mode(gl::PROJECTION);
                            gl::load_identity();
                            gl::ortho(
                                -(e as f64),
                                e as f64,
                                -(f as f64),
                                f as f64,
                                ZNEAR as f64,
                                self.script.script_temp_e as f64,
                            );
                            gl::matrix_mode(gl::MODELVIEW);
                        } else if opcode == WIN_FRUSTUM {
                            // Special for modeler...
                            gl::matrix_mode(gl::PROJECTION);
                            gl::load_identity();
                            gl::frustum(
                                -(e as f64),
                                e as f64,
                                -(f as f64),
                                f as f64,
                                ZNEAR as f64,
                                self.script.script_temp_e as f64,
                            );
                            self.display.screen_frustum_x = e;
                            self.display.screen_frustum_y = f;
                            gl::matrix_mode(gl::MODELVIEW);
                        } else if DEVTOOL {
                            // Special for modeler...
                            gl::scalef(e, f, self.script.script_temp_e);
                        }
                        int_stack.push(1);
                    }
                    OPCODE_WINDOW3DMODEL => {
                        let k = int_stack.pop(); // Main alpha
                        let j = int_stack.pop(); // Current frame
                        i = int_stack.pop(); // Character model data block offset...  First entry is RDY filestart...
                        call_address = self.script.current_object_data + i as u32; // Actual position of model data block...
                        opcode = int_stack.pop() as u8; // Mode
                        {
                            let rdy_ptr = self.model_slot_get_ptr(call_address);
                            if rdy_ptr == NULL {
                                break 'sw1;
                            }
                            self.model_slot_resolve_textures(call_address, tex_block);
                            match opcode & 240 {
                                WIN_3D_SHADOW => {
                                    display_blend_trans();
                                    display_cull_off();
                                    self.render_rdy_shadow(rdy_ptr, j as u16, 0.0, 0.0, 0.0, opcode);
                                    display_cull_on();
                                }
                                WIN_3D_MODEL => {
                                    // Figure out the matrix to use...
                                    if i == MODEL_BASE_FILE {
                                        // Clear the base matrix...
                                        {
                                            self.mem.set_f32(SCRIPT_MATRIX, 1.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 4, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 8, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 12, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 16, 1.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 20, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 24, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 28, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 32, 1.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 36, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 40, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 44, 0.0);
                                        }
                                        self.render_generate_model_world_data(
                                            rdy_ptr,
                                            j as u16,
                                            SCRIPT_MATRIX,
                                            self.common.mainbuffer,
                                        ); // Generate new bone frame in mainbuffer
                                        self.render_rdy(
                                            rdy_ptr,
                                            j as u16,
                                            opcode,
                                            tex_block,
                                            k as u8,
                                            self.common.mainbuffer,
                                            false,
                                            0,
                                        );
                                    } else if i == MODEL_RIDER_FILE {
                                        // Set the base matrix to attach to the saddle bone...
                                        {
                                            self.mem.set_f32(SCRIPT_MATRIX, 1.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 4, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 8, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 12, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 16, 1.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 20, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 24, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 28, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 32, 1.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 36, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 40, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 44, 0.0);
                                        }
                                        self.script_matrix_from_bone(SADDLE_BONE as u8); // Uses data in mainbuffer from last base...
                                        self.render_generate_model_world_data(
                                            rdy_ptr,
                                            j as u16,
                                            SCRIPT_MATRIX,
                                            self.common.mainbuffer,
                                        ); // Generate new bone frame in mainbuffer
                                        self.render_rdy(
                                            rdy_ptr,
                                            j as u16,
                                            opcode,
                                            tex_block,
                                            k as u8,
                                            self.common.mainbuffer,
                                            false,
                                            0,
                                        );
                                    } else if i >= MODEL_LEFT_FILE {
                                        // Use a temporary matrix to attach to the desired weapon bone...
                                        {
                                            self.mem.set_f32(SCRIPT_MATRIX, 1.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 4, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 8, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 12, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 16, 1.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 20, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 24, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 28, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 32, 1.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 36, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 40, 0.0);
                                            self.mem.set_f32(SCRIPT_MATRIX + 44, 0.0);
                                        }
                                        self.script_matrix_from_bone(1 + ((i - MODEL_LEFT_FILE) / 24) as u8); // Uses data in mainbuffer from last base...
                                        self.render_generate_model_world_data(
                                            rdy_ptr,
                                            j as u16,
                                            SCRIPT_MATRIX,
                                            self.common.subbuffer,
                                        ); // Generate new bone frame in subbuffer
                                        i = self.render.global_num_bone as i32;
                                        arg_address = self.render.global_bone_data;
                                        self.render_rdy(
                                            rdy_ptr,
                                            j as u16,
                                            opcode,
                                            tex_block,
                                            k as u8,
                                            self.common.subbuffer,
                                            false,
                                            0,
                                        );
                                        self.render.global_bone_data = arg_address;
                                        self.render.global_num_bone = i as u16;
                                    } else {
                                        // Overlaps base bones...
                                        self.render_rdy(
                                            rdy_ptr,
                                            j as u16,
                                            opcode,
                                            tex_block,
                                            k as u8,
                                            self.common.mainbuffer,
                                            false,
                                            0,
                                        );
                                    }
                                }
                                WIN_3D_AXIS => {
                                    display_texture_off();
                                    self.render_axis();
                                    self.render_bounding_box();
                                    display_texture_on();
                                }
                                WIN_3D_BONE => {
                                    self.render_rdy(rdy_ptr, j as u16, opcode, tex_block, k as u8, NULL, false, 0);
                                }
                                WIN_3D_VERTEX => {
                                    self.render_rdy(rdy_ptr, j as u16, opcode, tex_block, k as u8, NULL, false, 0);
                                }
                                WIN_3D_BONE_UPDATE => {
                                    self.render_rdy(rdy_ptr, j as u16, opcode, tex_block, k as u8, NULL, false, 0);
                                }
                                WIN_3D_TEXVERTEX => {
                                    self.render_rdy(rdy_ptr, j as u16, opcode, tex_block, k as u8, NULL, false, 0);
                                }
                                WIN_3D_SKIN_FROM_CAMERA => {
                                    self.render_rdy(rdy_ptr, j as u16, opcode, tex_block, k as u8, NULL, false, 0);
                                }
                                WIN_3D_MODEL_EDIT => {
                                    {
                                        self.mem.set_f32(SCRIPT_MATRIX, 1.0);
                                        self.mem.set_f32(SCRIPT_MATRIX + 4, 0.0);
                                        self.mem.set_f32(SCRIPT_MATRIX + 8, 0.0);
                                        self.mem.set_f32(SCRIPT_MATRIX + 12, 0.0);
                                        self.mem.set_f32(SCRIPT_MATRIX + 16, 1.0);
                                        self.mem.set_f32(SCRIPT_MATRIX + 20, 0.0);
                                        self.mem.set_f32(SCRIPT_MATRIX + 24, 0.0);
                                        self.mem.set_f32(SCRIPT_MATRIX + 28, 0.0);
                                        self.mem.set_f32(SCRIPT_MATRIX + 32, 1.0);
                                        self.mem.set_f32(SCRIPT_MATRIX + 36, 0.0);
                                        self.mem.set_f32(SCRIPT_MATRIX + 40, 0.0);
                                        self.mem.set_f32(SCRIPT_MATRIX + 44, 0.0);
                                    }
                                    self.render_generate_model_world_data(
                                        rdy_ptr,
                                        j as u16,
                                        SCRIPT_MATRIX,
                                        self.common.mainbuffer,
                                    ); // Generate new bone frame in mainbuffer (so others attach correctly)
                                    self.render_rdy(
                                        rdy_ptr,
                                        j as u16,
                                        WIN_3D_MODEL,
                                        tex_block,
                                        k as u8,
                                        NULL,
                                        false,
                                        0,
                                    );
                                }
                                _ => {}
                            }
                        }
                        int_stack.push(1);
                    }
                    OPCODE_MODELASSIGN => {
                        // Set the color and textures for a given character or window...
                        let j = int_stack.pop(); // Color or Texture filestart
                        i = int_stack.pop(); // Location to stick the color or texture...
                        {
                            let slot_ptr = j as u32;
                            if slot_ptr != NULL && self.sdf_find_index_by_data(slot_ptr) != 65535 {
                                self.model_slot_set_ptr(i as u32, slot_ptr);
                            } else {
                                // Color or other non-pointer value — store raw
                                self.mem.set_u32(i as u32, j as u32);
                            }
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
                        let j = int_stack.pop(); // Font to edit
                        self.script.script_temp_f = float_stack.pop(); // Scale
                        f = float_stack.pop(); // y
                        e = float_stack.pop(); // x
                        i = int_stack.pop(); // Edit mode
                        if DEVTOOL {
                            self.script.script_temp_f *= self.script.script_window_scale;
                            e = e * self.script.script_window_scale + self.script.script_window_x; // Top left x
                            f = f * self.script.script_window_scale + self.script.script_window_y; // Top left y
                            self.tool_kanjiedit(j as u16, e, f, self.script.script_temp_f, i as u16);
                        }
                    }
                    OPCODE_WINDOW3DROOM => {
                        let k = int_stack.pop(); // The ROOM_MODE_??? thing
                        let j = int_stack.pop(); // The rotation (0-65535)
                        i = int_stack.pop(); // The RGB color
                        call_address = int_stack.pop() as u32; // The start of the SRF file...
                        self.script.script_temp_e = float_stack.pop(); // z center position
                        f = float_stack.pop(); // y center position
                        e = float_stack.pop(); // x center position

                        self.mem[COLOR_TEMP] = (i >> 16) as u8; // Red
                        self.mem[COLOR_TEMP + 1] = (i >> 8) as u8; // Green
                        self.mem[COLOR_TEMP + 2] = i as u8; // Blue
                        self.mem[COLOR_TEMP + 3] = 255; // Alpha
                        if k == ROOM_MODE_MINIMAP as i32 {
                            display_texture_off();
                        }
                        self.room_draw_srf(
                            e,
                            f,
                            self.script.script_temp_e,
                            call_address,
                            COLOR_TEMP,
                            j as u16,
                            k as u8,
                        );
                        if k == ROOM_MODE_MINIMAP as i32 {
                            display_texture_on();
                        }
                    }
                    OPCODE_INDEXISLOCALPLAYER => {
                        // Return TRUE if argument is one of the player characters
                        let j = int_stack.pop(); // Character index
                        i = 0;
                        if j < MAX_CHARACTER as i32 {
                            let mut k: i32 = 0;
                            while k < MAX_LOCAL_PLAYER {
                                if self.input.player_device_type[k as usize] != 0
                                    && self.mem.u16(LOCAL_PLAYER_CHARACTER + k as u32 * 2) == j as u16
                                {
                                    i = 1;
                                    k = MAX_LOCAL_PLAYER;
                                }
                                k += 1;
                            }
                        }
                        int_stack.push(i);
                    }
                    OPCODE_FINDBINDING => {
                        i = self.mem.get(self.current_object().binding()) as i32;
                        if i < MAX_CHARACTER as i32 {
                            if self.object.main_character_on[i as usize] != 0 {
                                i = Character::nth(i as u32).ptr() as i32;
                            } else {
                                i = 0;
                            }
                        } else {
                            i = 0;
                        }
                        int_stack.push(i);
                    }
                    OPCODE_FINDTARGET => {
                        i = self.mem.get(self.current_object().target()) as i32;
                        if i < MAX_CHARACTER as i32 {
                            if self.object.main_character_on[i as usize] != 0 {
                                i = Character::nth(i as u32).ptr() as i32;
                            } else {
                                i = 0;
                            }
                        } else {
                            i = 0;
                        }
                        int_stack.push(i);
                    }
                    OPCODE_FINDOWNER => {
                        i = self.mem.get(self.current_object().owner()) as i32;
                        if i < MAX_CHARACTER as i32 {
                            if self.object.main_character_on[i as usize] != 0 {
                                i = Character::nth(i as u32).ptr() as i32;
                            } else {
                                i = 0;
                            }
                        } else {
                            i = 0;
                        }
                        int_stack.push(i);
                    }
                    OPCODE_FINDINDEX => {
                        // Returns 0-MAX_CHARACTER, given a pointer to character data...
                        // Returns 0-MAX_PARTICLE, given a pointer to particle data...
                        // Returns 65535 if bad...
                        call_address = int_stack.pop() as u32;
                        i = 65535;
                        if let Some(ch) = Character::from_ptr(call_address) {
                            i = ch.number() as i32;
                        } else if let Some(part) = Particle::from_ptr(call_address) {
                            i = part.number() as i32;
                        }
                        int_stack.push(i);
                    }
                    OPCODE_FINDBYINDEX => {
                        // Returns a pointer to a character, given the character's index number
                        i = int_stack.pop();
                        if i < MAX_CHARACTER as i32 {
                            if self.object.main_character_on[i as usize] != 0 {
                                i = Character::nth(i as u32).ptr() as i32;
                            } else {
                                i = 0;
                            }
                        } else {
                            i = 0;
                        }
                        int_stack.push(i);
                    }
                    OPCODE_FINDWINDOW => {
                        // Returns a pointer to a window's data, given either (or both) the window's binding character index,
                        // or the window's script data start...  Returns first match, or NULL if none was found...
                        call_address = int_stack.pop() as u32; // Window script data start...
                        let k = int_stack.pop(); // Window's binding character index...

                        i = 0;
                        self.script.script_temp_i = 0;
                        while self.script.script_temp_i < self.object.main_used_window_count as i32 {
                            let j = self.object.main_window_order[self.script.script_temp_i as usize] as i32;
                            if (call_address == self.object.main_window_script_start[j as usize]
                                || call_address == NULL)
                                && (k == self.mem.get(Window::nth(j as u32).binding()) as i32
                                    || k >= MAX_CHARACTER as i32)
                            {
                                i = Window::nth(j as u32).ptr() as i32;
                                self.script.script_temp_i = self.object.main_used_window_count as i32;
                            }
                            self.script.script_temp_i += 1;
                        }
                        int_stack.push(i);
                    }
                    OPCODE_FINDPARTICLE => {
                        // Returns a pointer to a particle, given the particle's index number
                        i = int_stack.pop();
                        if i < MAX_PARTICLE as i32 {
                            if self.object.main_particle_on[i as usize] != 0 {
                                i = Particle::nth(i as u32).ptr() as i32;
                            } else {
                                i = 0;
                            }
                        } else {
                            i = 0;
                        }
                        int_stack.push(i);
                    }
                    OPCODE_ATTACHTOTARGET => {
                        // Attaches a particle to its target (for stickin' arrows in characters...)
                        // If m is TRUE, the particle attaches to the best non-standard bone of the
                        // character (for stickin' attack particles to a weapon)
                        let m = int_stack.pop(); // The bone type to attach to (0 for standard bones, 1 or 2 for left/right weapons, 255 for special attach-to-vertex thing...)

                        i = 0;
                        if let Some(part) = self.current_particle() {
                            let j = self.mem.get(part.target()) as i32;
                            if j < MAX_CHARACTER as i32 {
                                i = self.particle_attach_to_character(part.number(), j as u16, m as u8) as i32;
                            }
                        }
                        int_stack.push(i);
                    }
                    OPCODE_GETDIRECTION => {
                        // Returns the direction from a character to an XY spot...  Returns 0 - 3,
                        // For Front, Back, Left, Right...
                        f = float_stack.pop(); // Y
                        e = float_stack.pop(); // X

                        // Make sure we're dealin' with a character...
                        i = 0;
                        if let Some(ch) = self.current_character() {
                            // XY Vector to spot...
                            e -= self.mem.get(ch.x());
                            f -= self.mem.get(ch.y());

                            // Dot vector with front and side normals...
                            self.script.script_temp_e = e * self.mem.get(ch.front_x()) + f * self.mem.get(ch.front_y()); // Front dot...
                            self.script.script_temp_f = e * self.mem.get(ch.side_x()) + f * self.mem.get(ch.side_y()); // Side dot...
                            e = self.script.script_temp_e;
                            f = self.script.script_temp_f;
                            e = e.abs();
                            f = f.abs();
                            if e > f {
                                // Forward or backwards...
                                i = if self.script.script_temp_e > 0.0 { DIRECTION_FRONT } else { DIRECTION_BACK };
                            } else {
                                // Left or right...
                                i = if self.script.script_temp_f > 0.0 { DIRECTION_LEFT } else { DIRECTION_RIGHT };
                            }
                        }

                        int_stack.push(i);
                    }
                    OPCODE_DAMAGETARGET => {
                        // Does some damage to the target character...
                        let k = int_stack.pop(); // wound_amount
                        let j = int_stack.pop(); // damage_amount
                        i = int_stack.pop(); // damage_type

                        opcode = self.mem[self.current_object().team()]; // The team...
                        let m = self.mem.get(self.current_object().target()) as i32; // The target
                        if m < MAX_CHARACTER as i32 && self.object.main_character_on[m as u16 as usize] != 0 {
                            // Looks like target is valid...  Find out who the attacker is...
                            let target = Character::nth(m as u32);
                            self.damage.global_attacker = MAX_CHARACTER;
                            self.damage.global_attack_spin = self.mem.get(target.spin()) + 32768;
                            self.script.script_temp_i = 1;
                            if let Some(part) = self.current_particle() {
                                // Thing doin' damage is a particle...
                                self.damage.global_attacker = self.mem.get(part.owner()); // particle's owner is doing attack...
                                if self.mem.get(part.flags()) & PART_ATTACK_SPIN_ON != 0 {
                                    // Set global attack spin from particle's location instead of owner's...
                                    self.script.script_temp_i = 0;
                                }
                            } else if let Some(ch) = self.current_character() {
                                // Thing doin' damage is a character...
                                self.damage.global_attacker = ch.number(); // character is doing attack...
                                if self.damage.global_attacker as i32 == m {
                                    // Character is hurting itself...  We'll allow that as non-friendly fire...
                                    if opcode == TEAM_GOOD {
                                        opcode = TEAM_MONSTER;
                                    } else {
                                        opcode = TEAM_GOOD;
                                    }
                                }
                            }
                            if self.damage.global_attacker < MAX_CHARACTER {
                                if self.object.main_character_on[self.damage.global_attacker as usize] != 0 {
                                    if self.script.script_temp_i != 0 {
                                        // Direction from attacker's position relative to target...
                                        let attacker = Character::nth(self.damage.global_attacker as u32);
                                        e = self.mem.get(target.x()) - self.mem.get(attacker.x());
                                        f = self.mem.get(target.y()) - self.mem.get(attacker.y());
                                    } else {
                                        // Direction from particle's position relative to target...
                                        e = self.mem.get(target.x()) - self.mem.get(self.current_object().x());
                                        f = self.mem.get(target.y()) - self.mem.get(self.current_object().y());
                                    }
                                    self.damage.global_attack_spin =
                                        (atan2(f, e) * (65535.0 / (2.0 * PI))) as i32 as i16 as u16;
                                } else {
                                    self.damage.global_attacker = MAX_CHARACTER;
                                }
                            } else {
                                self.damage.global_attacker = MAX_CHARACTER;
                            }
                            self.damage_character(m as u16, i as u8, j as u16, k as u16, opcode);
                        }
                    }
                    OPCODE_EXPERIENCEFUNCTION => {
                        // Gives some experience to a character...
                        let mut k = int_stack.pop(); // affect entire team
                        let j = int_stack.pop(); // experience_amount
                        i = int_stack.pop(); // experience_type
                        let m = int_stack.pop(); // target of function (character index number)
                        if k != 0 {
                            // Give experience to all of target's enemies (characters on different team than target)...
                            if (m as u16) < MAX_CHARACTER && self.object.main_character_on[m as usize] != 0 {
                                k = self.mem[Character::nth(m as u32).team()] as i32; // k is now target's team...
                                for m in 0..MAX_CHARACTER as i32 {
                                    if self.object.main_character_on[m as usize] != 0
                                        && self.mem[Character::nth(m as u32).team()] != k as u8
                                    {
                                        // Character is active and on different team than target...
                                        self.experience_function_character(m as u16, i as u8, j as i16, false);
                                    }
                                }
                            }
                            i = 0;
                        } else {
                            // Give experience to just target...
                            i = self.experience_function_character(m as u16, i as u8, j as i16, true) as i32;
                        }
                        int_stack.push(i);
                    }
                    _ => {
                        // If it got here, the opcode is an operand value of some type...
                        // Figure out what type and push it to the appropriate stack...
                        match opcode & 224 {
                            128 => {
                                // It's an integer variable
                                int_stack.push(int_variable[(opcode & (MAX_VARIABLE - 1)) as usize]);
                            }
                            160 => {
                                // It's a property...  Get our memory address from the variable...
                                arg_address = int_variable[(opcode & (MAX_VARIABLE - 1)) as usize] as u32;

                                // Then get the property number from the extension...
                                opcode = self.mem[address];
                                address += 1;

                                // Offset the arg_address to the correct memory location...
                                arg_address += self.object.property_offset[opcode as usize] as u32;
                                match self.object.property_type[opcode as usize] {
                                    VAR_INT => {
                                        // Push the integer value at arg_address...
                                        int_stack.push(self.mem.i32(arg_address));
                                    }
                                    b'P' => {
                                        // 64-bit: read file data pointer from model_slot (file_num+1)
                                        int_stack.push(self.model_slot_get_ptr(arg_address) as i32);
                                    }
                                    VAR_FLOAT => {
                                        // Push the float value at arg_address...
                                        float_stack.push(self.mem.f32(arg_address));
                                    }
                                    VAR_BYTE => {
                                        // Push the byte value at arg_address...
                                        int_stack.push(self.mem[arg_address] as i32);
                                    }
                                    VAR_WORD => {
                                        // Push the word value at arg_address...
                                        int_stack.push(self.mem.u16(arg_address) as i32);
                                    }
                                    _ => {
                                        // Strings and text are put on stack as a pointer...  Can be used with FileWriteByte...
                                        int_stack.push(arg_address as i32);
                                    }
                                }
                            }
                            192 => {
                                // It's a float variable
                                float_stack.push(float_variable[(opcode & (MAX_VARIABLE - 1)) as usize]);
                            }
                            224 => {
                                // It's an extended opcode...
                                match opcode & 31 {
                                    0 => {
                                        // Integer 0
                                        int_stack.push(0);
                                    }
                                    1 => {
                                        // Integer 1
                                        int_stack.push(1);
                                    }
                                    2 => {
                                        // Float 1.0
                                        float_stack.push(1.0);
                                    }
                                    3 => {
                                        // Integer token, 1 byte signed
                                        i = self.mem.i8(address) as i32;
                                        address += 1;
                                        int_stack.push(i);
                                    }
                                    4 => {
                                        // Integer token, 2 byte signed
                                        i = self.sdf_read_unsigned_short(address) as i16 as i32;
                                        address += 2;
                                        int_stack.push(i);
                                    }
                                    5 => {
                                        // Integer token, 4 byte signed
                                        i = self.sdf_read_unsigned_int(address) as i32;
                                        address += 4;
                                        int_stack.push(i);
                                    }
                                    6 => {
                                        // Float token, 4 byte IEEE
                                        f = self.sdf_read_float(address);
                                        address += 4;
                                        float_stack.push(f);
                                    }
                                    7 => {}
                                    8 => {
                                        // File-relative pointer offset, 4 bytes
                                        {
                                            let ptr_off = self.sdf_read_unsigned_int(address);
                                            address += 4;
                                            int_stack.push(if ptr_off != 0 {
                                                (file_start + ptr_off) as i32
                                            } else {
                                                0
                                            });
                                        }
                                    }
                                    9 => {
                                        // File data reference by SDF file number, 4 bytes
                                        {
                                            let file_num = self.sdf_read_unsigned_int(address);
                                            address += 4;
                                            int_stack.push(if file_num < 65535 {
                                                self.sdf_get_file_data(file_num as i32) as i32
                                            } else {
                                                0
                                            });
                                        }
                                    }
                                    _ => {
                                        // Invalid opcode
                                        log!("ERROR:  Invalid extended at 0x{:04x}", opcode as u32);
                                    }
                                }
                            }
                            _ => {
                                // Invalid opcode
                                log!(
                                    "ERROR:  Invalid opcode 0x{:02x} at 0x{:04x}",
                                    opcode as u32,
                                    address - file_start
                                );
                            }
                        }
                    }
                }
            }
        }

        // Return TRUE if return_int is set, FALSE if return_float is set
        self.mem.leave(stack);
        return_int_is_set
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
