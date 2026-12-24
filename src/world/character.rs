// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::prelude::*;

pub const CLIMB_HEIGHT: f32 = 1.75;
pub const WALL_COLLISION_DELAY: u8 = 20;
pub const BOUNCE_SCALE: f32 = -0.35;
pub const MAX_SHADOW_DISTANCE: f32 = 20.0;
pub const NUMBER_OF_COLLISION_ITERATIONS: u16 = 8;
pub const BUTTON_PRESS: u8 = 0;
pub const BUTTON_UNPRESS: u8 = 1;
pub const BUTTON_PRESS_AND_HOLD: u8 = 2;
pub const BUTTON_HANDLED: u8 = 3;

pub struct CharacterState {
    pub num_onscreen_joint: u16,
    pub onscreen_joint_character: u16,
    pub onscreen_joint_character_data: Character,
    pub temp_character_bone_frame: [Ptr; 128],
    pub temp_character_bone_number: [u8; 8],
    pub temp_character_frame_event: u8,
    pub character_collision_list: [u16; 128],
    pub character_door_collision_list: [u16; 128],
    pub action_can_turn: [bool; 128],
    pub character_draw_on_pass: [u8; 128],
    pub global_collision_vx: f32,
    pub global_collision_vy: f32,
    pub global_collision_z: f32,
    pub global_collision_fail_count: u8,
    pub global_collision_hit_wall: bool,
    /// = FALSE;
    pub onscreen_joint_active: bool,
    /// = 0;
    pub num_character_collision_list: u16,
    /// = 0;
    pub num_character_door_collision_list: u16,
}

impl Default for CharacterState {
    fn default() -> Self {
        Self {
            num_onscreen_joint: 0,
            onscreen_joint_character: 0,
            onscreen_joint_character_data: Character::nth(0),
            temp_character_bone_frame: [NULL; 128],
            temp_character_bone_number: [0; 8],
            temp_character_frame_event: 0,
            character_collision_list: [0; 128],
            character_door_collision_list: [0; 128],
            action_can_turn: [false; 128],
            character_draw_on_pass: [0; 128],
            global_collision_vx: 0.0,
            global_collision_vy: 0.0,
            global_collision_z: 0.0,
            global_collision_fail_count: 0,
            global_collision_hit_wall: false,
            onscreen_joint_active: false,
            num_character_collision_list: 0,
            num_character_door_collision_list: 0,
        }
    }
}

impl Game {
    /// Sets up an array...
    pub fn character_action_setup(&mut self) {
        for i in 0..ACTION_MAX as u16 {
            self.character.action_can_turn[i as usize] = true;
        }
        self.character.action_can_turn[ACTION_STUN_BEGIN] = false;
        self.character.action_can_turn[ACTION_STUN] = false;
        self.character.action_can_turn[ACTION_STUN_END] = false;
        self.character.action_can_turn[ACTION_KNOCK_OUT_BEGIN as usize] = false;
        self.character.action_can_turn[ACTION_KNOCK_OUT as usize] = false;
        self.character.action_can_turn[ACTION_KNOCK_OUT_STUN] = false;
        self.character.action_can_turn[ACTION_KNOCK_OUT_END as usize] = false;
        self.character.action_can_turn[ACTION_BLOCK_BEGIN] = false;
        self.character.action_can_turn[ACTION_BLOCK] = false;
        self.character.action_can_turn[ACTION_BLOCK_END] = false;
        self.character.action_can_turn[ACTION_SPECIAL_4] = false;

        self.character.action_can_turn[ACTION_SPECIAL_10] = false;
        self.character.action_can_turn[ACTION_SPECIAL_11] = false;
        self.character.action_can_turn[ACTION_SPECIAL_12] = false;
    }

    /// Makes a list of all the characters that need to be checked for collisions...
    /// Also does character-character collisions...
    pub fn character_collide_all(&mut self) {
        // Start by building our collision lists...
        self.character.num_character_collision_list = 0;
        self.character.num_character_door_collision_list = 0;
        for i in 0..MAX_CHARACTER {
            if self.object.main_character_on[i as usize] != 0 {
                // Check no collision flag...
                if self.mem.get(Character::nth(i as u32).flags()) & CHAR_NO_COLLISION == 0 {
                    // Check mounted character...
                    if self.mem.get(Character::nth(i as u32).mount()) >= MAX_CHARACTER {
                        // Character should collide with doors...
                        self.character.character_door_collision_list
                            [self.character.num_character_door_collision_list as usize] = i;
                        self.character.num_character_door_collision_list += 1;

                        // Check no collision timer...
                        if self.mem.get(Character::nth(i as u32).no_collision_timer()) == 0 {
                            self.character.character_collision_list
                                [self.character.num_character_collision_list as usize] = i;
                            self.character.num_character_collision_list += 1;
                        }
                    }
                }
            }
        }

        // Check each door against each normal character...  (Doors shouldn't be in collision list...  Should be flag'd as CHAR_NO_COLLISION)
        self.room.global_room_changed = false;
        let mut check: u16 = 0;
        while check < MAX_CHARACTER {
            let check_ch = Character::nth(check as u32);
            if self.object.main_character_on[check as usize] != 0
                && self.mem[check_ch.more_flags()] & MORE_FLAG_DOOR != 0
            {
                // The check character is an open/closed door, and we need to make sure no character passes it...
                // Open doors stop characters from going through 'em if the character is too high up (like a
                // dragon flying through the wall above the door)...
                let mut j: u16 = 0;
                while j < self.character.num_character_door_collision_list {
                    let character = self.character.character_door_collision_list[j as usize];
                    let ch = Character::nth(character as u32);
                    let mut collide_distance = self.mem.get(ch.box_size()) + self.mem.get(check_ch.box_size());

                    // Do a circular collision check...
                    let disx = self.mem.get(ch.x()) - self.mem.get(check_ch.x());
                    let disy = self.mem.get(ch.y()) - self.mem.get(check_ch.y());
                    let mut distance = disx * disx + disy * disy;
                    collide_distance *= collide_distance;
                    if distance < collide_distance {
                        // Then check the dot to divide the door in two (front and back)...
                        distance = disx * self.mem.get(check_ch.front_x()) + disy * self.mem.get(check_ch.front_y());
                        distance = self.mem.get(ch.box_size()) + 0.5 - distance;
                        if distance > 0.0 {
                            // Character is on the other side of the door...  Might be okay if the
                            // door is open (Knock Out)...  But character can bump an open door if
                            // far to the back (leaving room) or if too high up...
                            let clearance = self.mem.get(check_ch.z()) + self.mem[check_ch.height()] as f32
                                - (self.mem.get(ch.z()) + self.mem[ch.height()] as f32); // Distance between head and top of door passage (in feet)
                            if self.mem[check_ch.default_action()] != ACTION_KNOCK_OUT
                                || clearance < 0.0
                                || distance > 6.0
                            {
                                // We have a collision...
                                // Run the bump event for the door...
                                self.render.global_bump_char = character;
                                self.mem[check_ch.event()] = EVENT_HIT_CHARACTER;
                                self.fast_run_script(
                                    self.object.main_character_script_start[check as usize],
                                    FAST_FUNCTION_EVENT,
                                    check_ch.ptr(),
                                );
                                if self.room.global_room_changed {
                                    // We changed rooms...  Skip collisions for right now...
                                    j = MAX_CHARACTER;
                                    check = MAX_CHARACTER;
                                }

                                // Run the bump event for the character...  Pretend the door is a wall...
                                if self.mem[check_ch.default_action()] != ACTION_KNOCK_OUT {
                                    // Character only gets bump wall event if door is closed...
                                    self.render.global_bump_char = check;
                                    self.mem[ch.event()] = EVENT_HIT_WALL;
                                    self.fast_run_script(
                                        self.object.main_character_script_start[character as usize],
                                        FAST_FUNCTION_EVENT,
                                        ch.ptr(),
                                    );
                                }

                                if self.mem[check_ch.default_action()] != ACTION_KNOCK_OUT || clearance < 0.0 {
                                    // Bump head if well behind the door...
                                    if distance > 1.0 && clearance < 0.0 {
                                        self.mem.set(ch.z(), self.mem.get(ch.z()) + clearance);
                                        // But don't push 'em through floor...
                                        if self.mem.get(ch.z()) < self.mem.get(ch.floor_z()) {
                                            self.mem.set(ch.z(), self.mem.get(ch.floor_z()));
                                        }
                                    }

                                    // Stop character from moving towards door...  Don't restrict motion away from door...
                                    let disz = 0.000001
                                        - (self.mem.get(ch.velocity_x()) * self.mem.get(check_ch.front_x())
                                            + self.mem.get(ch.velocity_y()) * self.mem.get(check_ch.front_y()));
                                    if disz > 0.0 {
                                        self.mem.set(
                                            ch.velocity_x(),
                                            self.mem.get(ch.velocity_x()) + (self.mem.get(check_ch.front_x()) * disz),
                                        );
                                        self.mem.set(
                                            ch.velocity_y(),
                                            self.mem.get(ch.velocity_y()) + (self.mem.get(check_ch.front_y()) * disz),
                                        );
                                    }

                                    // Pushable characters are thrown back super hard so they don't get pushed through door...
                                    if self.mem[ch.more_flags()] & MORE_FLAG_PUSHABLE != 0 {
                                        self.mem.set(
                                            ch.x(),
                                            self.mem.get(ch.x()) + self.mem.get(check_ch.front_x()) * distance,
                                        );
                                        self.mem.set(
                                            ch.y(),
                                            self.mem.get(ch.y()) + self.mem.get(check_ch.front_y()) * distance,
                                        );
                                    } else {
                                        distance = if self.mem.get(ch.flags()) & CHAR_HOVER_ON != 0 {
                                            distance * 0.002
                                        } else {
                                            distance * 0.20
                                        };
                                        self.mem.set(
                                            ch.velocity_x(),
                                            self.mem.get(ch.velocity_x())
                                                + (self.mem.get(check_ch.front_x()) * distance),
                                        );
                                        self.mem.set(
                                            ch.velocity_y(),
                                            self.mem.get(ch.velocity_y())
                                                + (self.mem.get(check_ch.front_y()) * distance),
                                        );
                                    }
                                }
                            }
                        }
                    }
                    j += 1;
                }
            }
            check += 1;
        }

        // Now check each character in the list against every other one...
        if !self.room.global_room_changed {
            for i in 0..self.character.num_character_collision_list {
                check = self.character.character_collision_list[i as usize];
                let check_ch = Character::nth(check as u32);
                let mut j = i + 1;

                // Normal collision checks...
                while j < self.character.num_character_collision_list {
                    let character = self.character.character_collision_list[j as usize];
                    let ch = Character::nth(character as u32);
                    let mut collide_distance = self.mem.get(ch.box_size()) + self.mem.get(check_ch.box_size());

                    // Do a circular collision check...
                    let mut disx = self.mem.get(ch.x()) - self.mem.get(check_ch.x());
                    let mut disy = self.mem.get(ch.y()) - self.mem.get(check_ch.y());
                    let mut distance = disx * disx + disy * disy;
                    collide_distance *= collide_distance;
                    if distance < collide_distance {
                        collide_distance = if self.mem.get(ch.z()) < self.mem.get(check_ch.z()) {
                            self.mem[ch.height()] as f32 - self.mem.get(check_ch.velocity_z())
                        } else {
                            self.mem[check_ch.height()] as f32 - self.mem.get(ch.velocity_z())
                        };
                        let mut disz = self.mem.get(ch.z()) - self.mem.get(check_ch.z());
                        disz = disz.abs();
                        if disz < collide_distance {
                            // We have a collision...
                            // Run the bump event...
                            self.render.global_bump_abort = false;
                            self.render.global_bump_char = check;
                            self.mem[ch.event()] = EVENT_HIT_CHARACTER;
                            self.fast_run_script(
                                self.object.main_character_script_start[character as usize],
                                FAST_FUNCTION_EVENT,
                                ch.ptr(),
                            );

                            // Run the bump event for the other character...
                            self.render.global_bump_char = character;
                            self.mem[check_ch.event()] = EVENT_HIT_CHARACTER;
                            self.fast_run_script(
                                self.object.main_character_script_start[check as usize],
                                FAST_FUNCTION_EVENT,
                                check_ch.ptr(),
                            );

                            // Does the script say to keep goin'?
                            if !self.render.global_bump_abort {
                                // Disallow XY movement if overlapping, but not if one char is standin' on another...
                                collide_distance = if collide_distance > 6.0 {
                                    collide_distance - 3.0
                                } else {
                                    collide_distance * 0.5
                                };
                                if disz < collide_distance {
                                    // One character is well below the other...  Do bump collisions...
                                    disz = disx;
                                    disx = disy;
                                    disy = -disz;
                                    distance = sqrt(distance);
                                    distance += 0.01;
                                    disx /= distance;
                                    disy /= distance;
                                    distance = -disy * self.mem.get(check_ch.velocity_x())
                                        + disx * self.mem.get(check_ch.velocity_y());
                                    if distance > 0.0 {
                                        distance = disx * self.mem.get(check_ch.velocity_x())
                                            + disy * self.mem.get(check_ch.velocity_y());
                                        self.mem.set(check_ch.velocity_x(), distance * disx);
                                        self.mem.set(check_ch.velocity_y(), distance * disy);
                                    }

                                    distance =
                                        -disy * self.mem.get(ch.velocity_x()) + disx * self.mem.get(ch.velocity_y());
                                    if distance < 0.0 {
                                        distance =
                                            disx * self.mem.get(ch.velocity_x()) + disy * self.mem.get(ch.velocity_y());
                                        self.mem.set(ch.velocity_x(), distance * disx);
                                        self.mem.set(ch.velocity_y(), distance * disy);
                                    }
                                } else {
                                    // One char is standing on the other...  Check for platforms and mounting...
                                    if self.mem.get(check_ch.z()) < self.mem.get(ch.z()) {
                                        // Check for mounting...
                                        if self.mem.get(ch.velocity_z()) < 0.0
                                            && self.mem.get(check_ch.flags()) & CHAR_CAN_BE_MOUNTED != 0
                                            && self.mem.get(check_ch.rider()) >= MAX_CHARACTER
                                            && self.mem.get(ch.flags()) & CHAR_CAN_RIDE_MOUNT != 0
                                            && self.mem.get(ch.flags()) & CHAR_HOVER_ON == 0
                                            && self.mem.get(ch.mount()) >= MAX_CHARACTER
                                        {
                                            // Looks like character is trying to mount check...
                                            if (self.mem[check_ch.team()] == self.mem[ch.team()]
                                                || self.mem[check_ch.team()] == TEAM_NEUTRAL)
                                                && self.mem.get(check_ch.petrify_timer()) == 0
                                                && self.mem[ch.hits()] > 0
                                                && self.mem[check_ch.hits()] > 0
                                            {
                                                // Teams match...  Attach 'em and run their callbacks...
                                                let mount_rdy_file =
                                                    self.model_slot_get_ptr(check_ch.base_model().ptr());
                                                if mount_rdy_file != NULL
                                                    && (self.mem[check_ch.action()] < ACTION_KNOCK_OUT_BEGIN
                                                        || self.mem[check_ch.action()] > ACTION_KNOCK_OUT_END)
                                                {
                                                    self.render_fill_temp_character_bone_number(mount_rdy_file);
                                                    if self.character.temp_character_bone_number[SADDLE_BONE] < 255 {
                                                        // Saddle bone is valid...
                                                        self.mem.set(check_ch.rider(), character);
                                                        self.mem.set(ch.mount(), check);
                                                        self.mem[ch.bone()] =
                                                            self.character.temp_character_bone_number[SADDLE_BONE];
                                                        self.mem[ch.action()] = ACTION_RIDE;
                                                        self.mem[ch.default_action()] = ACTION_RIDE;

                                                        // Give each character a script event...
                                                        self.mem[ch.event()] = EVENT_MOUNTED;
                                                        self.fast_run_script(
                                                            self.object.main_character_script_start[character as usize],
                                                            FAST_FUNCTION_EVENT,
                                                            ch.ptr(),
                                                        );
                                                        self.mem[check_ch.event()] = EVENT_MOUNTED;
                                                        self.fast_run_script(
                                                            self.object.main_character_script_start[check as usize],
                                                            FAST_FUNCTION_EVENT,
                                                            check_ch.ptr(),
                                                        );

                                                        // Unpress buttons...
                                                        self.mem[ch.button_flags()] = 0;
                                                        self.mem[check_ch.button_flags()] = 0;
                                                    }
                                                }
                                            }
                                        }
                                        if self.mem.get(check_ch.flags()) & CHAR_PLATFORM_ON != 0
                                            && self.mem[ch.more_flags()] & MORE_FLAG_PLATFALL == 0
                                        {
                                            // Mount takes precedence over platform...
                                            if self.mem.get(check_ch.flags()) & CHAR_CAN_BE_MOUNTED == 0
                                                || self.mem.get(check_ch.rider()) < MAX_CHARACTER
                                            {
                                                // Smaller collision test for platforms stacked on platforms...
                                                collide_distance = self.mem.get(ch.box_size())
                                                    + self.mem.get(check_ch.box_size())
                                                    - 0.5;
                                                collide_distance *= collide_distance;
                                                if distance < collide_distance
                                                    || self.mem.get(ch.flags()) & CHAR_PLATFORM_ON == 0
                                                {
                                                    // Make the character stand on the platform
                                                    self.mem.set(
                                                        ch.z(),
                                                        self.mem.get(check_ch.z()) + self.mem[check_ch.height()] as f32
                                                            - 0.1,
                                                    );
                                                    if self.mem.get(ch.velocity_z()) < 0.01 {
                                                        self.mem.set(
                                                            ch.flags(),
                                                            self.mem.get(ch.flags()) | CHAR_ON_PLATFORM,
                                                        );
                                                        self.mem.set(ch.velocity_z(), -GRAVITY);
                                                        self.mem.set(
                                                            ch.velocity_x(),
                                                            self.mem.get(ch.velocity_x())
                                                                + self.mem.get(check_ch.velocity_x()),
                                                        );
                                                        self.mem.set(
                                                            ch.velocity_y(),
                                                            self.mem.get(ch.velocity_y())
                                                                + self.mem.get(check_ch.velocity_y()),
                                                        );

                                                        // Press event...
                                                        self.render.global_bump_char = character;
                                                        self.mem[check_ch.event()] = EVENT_JUMPED_ON;
                                                        self.fast_run_script(
                                                            self.object.main_character_script_start[check as usize],
                                                            FAST_FUNCTION_EVENT,
                                                            check_ch.ptr(),
                                                        );
                                                    }
                                                }
                                            }
                                        }
                                    } else {
                                        // Check for mounting...
                                        if self.mem.get(check_ch.velocity_z()) < 0.0
                                            && self.mem.get(ch.flags()) & CHAR_CAN_BE_MOUNTED != 0
                                            && self.mem.get(ch.rider()) >= MAX_CHARACTER
                                            && self.mem.get(check_ch.flags()) & CHAR_CAN_RIDE_MOUNT != 0
                                            && self.mem.get(check_ch.flags()) & CHAR_HOVER_ON == 0
                                            && self.mem.get(check_ch.mount()) >= MAX_CHARACTER
                                        {
                                            // Looks like check is trying to mount character...
                                            if (self.mem[check_ch.team()] == self.mem[ch.team()]
                                                || self.mem[ch.team()] == TEAM_NEUTRAL)
                                                && self.mem.get(ch.petrify_timer()) == 0
                                                && self.mem[ch.hits()] > 0
                                                && self.mem[check_ch.hits()] > 0
                                            {
                                                // Teams match...  Attach 'em and run their callbacks...
                                                let mount_rdy_file = self.model_slot_get_ptr(ch.base_model().ptr());
                                                if mount_rdy_file != NULL
                                                    && (self.mem[ch.action()] < ACTION_KNOCK_OUT_BEGIN
                                                        || self.mem[ch.action()] > ACTION_KNOCK_OUT_END)
                                                {
                                                    self.render_fill_temp_character_bone_number(mount_rdy_file);
                                                    if self.character.temp_character_bone_number[SADDLE_BONE] < 255 {
                                                        // Saddle bone is valid...
                                                        self.mem.set(ch.rider(), check);
                                                        self.mem.set(check_ch.mount(), character);
                                                        self.mem[check_ch.bone()] =
                                                            self.character.temp_character_bone_number[SADDLE_BONE];
                                                        self.mem[check_ch.action()] = ACTION_RIDE;
                                                        self.mem[check_ch.default_action()] = ACTION_RIDE;

                                                        // Give each character a script event...
                                                        self.mem[ch.event()] = EVENT_MOUNTED;
                                                        self.fast_run_script(
                                                            self.object.main_character_script_start[character as usize],
                                                            FAST_FUNCTION_EVENT,
                                                            ch.ptr(),
                                                        );
                                                        self.mem[check_ch.event()] = EVENT_MOUNTED;
                                                        self.fast_run_script(
                                                            self.object.main_character_script_start[check as usize],
                                                            FAST_FUNCTION_EVENT,
                                                            check_ch.ptr(),
                                                        );

                                                        // Unpress buttons...
                                                        self.mem[ch.button_flags()] = 0;
                                                        self.mem[check_ch.button_flags()] = 0;
                                                    }
                                                }
                                            }
                                        }
                                        if self.mem.get(ch.flags()) & CHAR_PLATFORM_ON != 0
                                            && self.mem[check_ch.more_flags()] & MORE_FLAG_PLATFALL == 0
                                        {
                                            // Mount takes precedence over platform...
                                            if self.mem.get(ch.flags()) & CHAR_CAN_BE_MOUNTED == 0
                                                || self.mem.get(ch.rider()) < MAX_CHARACTER
                                            {
                                                // Smaller collision test for platforms stacked on platforms...
                                                collide_distance = (self.mem.get(ch.box_size())
                                                    + self.mem.get(check_ch.box_size()))
                                                    * 0.5;
                                                collide_distance *= collide_distance;
                                                if distance < collide_distance
                                                    || self.mem.get(check_ch.flags()) & CHAR_PLATFORM_ON == 0
                                                {
                                                    // Make the character stand on the platform
                                                    self.mem.set(
                                                        check_ch.z(),
                                                        self.mem.get(ch.z()) + self.mem[ch.height()] as f32 - 0.1,
                                                    );
                                                    if self.mem.get(check_ch.velocity_z()) < 0.01 {
                                                        self.mem.set(
                                                            check_ch.flags(),
                                                            self.mem.get(check_ch.flags()) | CHAR_ON_PLATFORM,
                                                        );
                                                        self.mem.set(check_ch.velocity_z(), -GRAVITY);
                                                        self.mem.set(
                                                            check_ch.velocity_x(),
                                                            self.mem.get(check_ch.velocity_x())
                                                                + self.mem.get(ch.velocity_x()),
                                                        );
                                                        self.mem.set(
                                                            check_ch.velocity_y(),
                                                            self.mem.get(check_ch.velocity_y())
                                                                + self.mem.get(ch.velocity_y()),
                                                        );

                                                        // Press event...
                                                        self.render.global_bump_char = check;
                                                        self.mem[ch.event()] = EVENT_JUMPED_ON;
                                                        self.fast_run_script(
                                                            self.object.main_character_script_start[character as usize],
                                                            FAST_FUNCTION_EVENT,
                                                            ch.ptr(),
                                                        );
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    j += 1;
                }
            }
        }
    }

    /// This function draws all of the character's shadows
    pub fn character_shadow_draw_all(&mut self) {
        if self.display.fast_and_ugly_active != 0 {
            // No shadows in fast and ugly mode...
            return;
        }

        // !!!BAD!!!
        // !!!BAD!!!  Only do what needs to be done...
        // !!!BAD!!!
        self.display_color(WHITE);
        display_shade_off();
        display_texture_on();
        display_blend_trans();
        display_zbuffer_on();
        display_zbuffer_write_off();
        display_cull_off();
        let mut scale: f32;
        let mut distance: f32;
        let mut alpha: u8;
        // !!!BAD!!!
        // !!!BAD!!!
        // !!!BAD!!!
        // Render shadows...
        for i in 0..MAX_CHARACTER {
            if self.object.main_character_on[i as usize] != 0 {
                let ch = Character::nth(i as u32);
                let model_data = ch.base_model().ptr();
                let mut z = self.mem.get(ch.floor_z());
                if z < self.room.room_water_level {
                    // Character is over/under water...  Shadow should be on surface
                    z = self.room.room_water_level;
                    distance = self.mem.get(ch.z()) - z;
                    distance = if distance < 0.0 { distance * -5.0 } else { distance };
                } else {
                    // Normal shadow...
                    distance = self.mem.get(ch.z()) - z;
                }
                if distance < MAX_SHADOW_DISTANCE {
                    if distance < 0.0 {
                        alpha = 255;
                        scale = 1.0;
                    } else {
                        scale = (MAX_SHADOW_DISTANCE - distance) / MAX_SHADOW_DISTANCE;
                        alpha = (scale * 255.0) as i32 as u8;
                    }
                    self.render_rdy_character_shadow(self.model_slot_get_ptr(model_data), ch, alpha, scale, z);
                }
            }
        }

        display_zbuffer_write_on();
        display_cull_on();
    }

    /// This function sets up the array that tells us the order in which to draw our characters...
    pub fn character_draw_all_prime(&mut self) {
        for i in 0..MAX_CHARACTER {
            self.character.character_draw_on_pass[i as usize] = 255;
            if self.object.main_character_on[i as usize] != 0 {
                // Draw solid chars on first pass and fuzzy characters on second and transparent characters on third...
                // Water comes next...
                // Then draw chars that are flagged as "after water", then fuzzy chars that are flagged as "after water", then transparent characters flagged as "after water"...
                let ch = Character::nth(i as u32);
                self.character.character_draw_on_pass[i as usize] =
                    if self.mem.get(ch.flags()) & CHAR_FUZZY_ON != 0 { 1 } else { 0 };
                self.character.character_draw_on_pass[i as usize] =
                    if self.mem[ch.alpha()] < 255 { 2 } else { self.character.character_draw_on_pass[i as usize] };
                self.character.character_draw_on_pass[i as usize] =
                    if self.mem[ch.virtue_flags()] & VIRTUE_FLAG_AFTER_WATER != 0 {
                        self.character.character_draw_on_pass[i as usize] + 3
                    } else {
                        self.character.character_draw_on_pass[i as usize]
                    };
                self.character.character_draw_on_pass[i as usize] = if self.mem[ch.more_flags()] & MORE_FLAG_DOOR != 0 {
                    7
                } else {
                    self.character.character_draw_on_pass[i as usize]
                };
            }
        }
    }

    /// This function draws all of the characters...  After_water should be TRUE if the
    /// function is called after drawing water (called twice now)...
    pub fn character_draw_all(&mut self, after_water: bool, draw_only_doors: bool) {
        let stack = self.mem.enter();
        let tex_block = self.mem.alloca(20); // [Ptr; 5]
        if DEVTOOL && self.engine.debug_active != 0 && after_water {
            self.display_color(RED);
            display_texture_off();
            display_blend_off();
            for i in 0..MAX_CHARACTER {
                if self.object.main_character_on[i as usize] != 0 {
                    let ch = Character::nth(i as u32);
                    display_start_line();
                    display_vertex_xyz(self.mem.get(ch.goto_x()), self.mem.get(ch.goto_y()), 0.0);
                    display_vertex_xyz(self.mem.get(ch.goto_x()), self.mem.get(ch.goto_y()), 1000.0);
                    display_end();
                }
            }
            display_texture_on();
        }
        let mut num_door_list: u16 = 0;
        let mut door_list: [u16; 128] = [0; 128];
        let mut door_list_order: [u16; 128] = [0; 128];
        let mut door_list_final: [u16; 128] = [0; 128];
        let mut door_list_distance: [f32; 128] = [0.0; 128];

        if draw_only_doors {
            num_door_list = 0;
            for i in 0..MAX_CHARACTER {
                if self.character.character_draw_on_pass[i as usize] == 7 {
                    // It's a door...
                    let ch = Character::nth(i as u32);
                    let x = self.mem.f32(CAMERA_XYZ) - self.mem.get(ch.x());
                    let y = self.mem.f32(CAMERA_XYZ + 4) - self.mem.get(ch.y());
                    let z = self.mem.f32(CAMERA_XYZ + 8) - self.mem.get(ch.z());
                    door_list_distance[num_door_list as usize] = self.mem.f32(CAMERA_FORE_XYZ) * x
                        + self.mem.f32(CAMERA_FORE_XYZ + 4) * y
                        + self.mem.f32(CAMERA_FORE_XYZ + 8) * z;
                    door_list[num_door_list as usize] = i;
                    door_list_order[num_door_list as usize] = 0;
                    for j in 0..num_door_list {
                        if door_list_distance[j as usize] < door_list_distance[num_door_list as usize] {
                            // Current door character should be drawn after the one we're checking...
                            door_list_order[num_door_list as usize] += 1;
                        } else {
                            // Other way around...
                            door_list_order[j as usize] += 1;
                        }
                    }
                    num_door_list += 1;
                }
            }

            // Now figger the final door list...
            for i in 0..num_door_list {
                for j in 0..num_door_list {
                    if door_list_order[j as usize] == i {
                        door_list_final[i as usize] = door_list[j as usize];
                    }
                }
            }
        }
        let mut top_left_xyz: [f32; 3] = [0.0; 3];
        let mut bottom_right_xyz: [f32; 3] = [0.0; 3];

        if !(DEVTOOL && self.input.key_down[SCANCODE_F12]) {
            // Solid, Fuzzy, Transparent
            let mut num_character = MAX_CHARACTER;
            let mut pass: u8 = 0;
            let mut pass_end: u8 = 3;
            if after_water {
                // Solid after water, Fuzzy after water, Transparent after water
                pass = 3;
                pass_end = 6;
            }
            if draw_only_doors {
                num_character = num_door_list;
                pass = 7;
                pass_end = 8;
            }
            while pass < pass_end {
                for k in 0..num_character {
                    let mut i = k;
                    if draw_only_doors {
                        i = door_list_final[k as usize];
                    }
                    if self.character.character_draw_on_pass[i as usize] == pass {
                        let ch = Character::nth(i as u32);
                        let alpha = self.mem[ch.alpha()];
                        let mut model_data = ch.base_model().ptr();
                        let eye_frame = self.mem.get(ch.eye_frame()) as u8;
                        let mut frame = self.mem.get(ch.frame());

                        // Draw the base model...  (May just be bones)
                        if self.model_slot_get_ptr(model_data) != NULL {
                            self.character.onscreen_joint_active = true; // Figure out if all joints are onscreen before drawing...
                            self.character.onscreen_joint_character = i;
                            self.character.onscreen_joint_character_data = ch;

                            // Setup the lighting information...
                            self.render.global_render_light_color_rgb[0] = 255;
                            self.render.global_render_light_color_rgb[1] = 255;
                            self.render.global_render_light_color_rgb[2] = 255;
                            self.render.global_render_light_offset_xy[X] = 0.75; // 0.25
                            self.render.global_render_light_offset_xy[Y] = 0.60; // 0.38

                            // Modify lighting for poison...
                            let mut timer = self.mem.get(ch.poison_timer());
                            if timer > 0 {
                                if timer > 63 {
                                    self.render.global_render_light_color_rgb[0] = 0;
                                    self.render.global_render_light_color_rgb[2] = 0;
                                } else {
                                    timer = 255 - (timer << 2);
                                    self.render.global_render_light_color_rgb[0] = timer as u8;
                                    self.render.global_render_light_color_rgb[2] = timer as u8;
                                }
                            }

                            // Modify lighting for damage...
                            timer = self.mem.get(ch.damage_timer());
                            if timer > 0 {
                                self.render.global_render_light_color_rgb[0] = 255;
                                if timer > 15 {
                                    self.render.global_render_light_color_rgb[1] = 0;
                                    self.render.global_render_light_color_rgb[2] = 0;
                                } else {
                                    timer = 255 - (timer << 4);
                                    self.render.global_render_light_color_rgb[1] =
                                        ((self.render.global_render_light_color_rgb[1] as i32 * timer as u8 as i32)
                                            >> 8) as u8;
                                    self.render.global_render_light_color_rgb[2] =
                                        ((self.render.global_render_light_color_rgb[2] as i32 * timer as u8 as i32)
                                            >> 8) as u8;
                                }
                            }

                            // Modify lighting for character brightness (script value and falling in pits)...
                            let mut brightness = self.mem[ch.brightness()];
                            if self.mem.get(ch.z()) < ROOM_PIT_HIGH_LEVEL {
                                if self.mem.get(ch.z()) < ROOM_PIT_LOW_LEVEL {
                                    brightness = 0;
                                } else {
                                    brightness -=
                                        (0.0625 * (ROOM_PIT_HIGH_LEVEL - self.mem.get(ch.z())) * brightness as f32)
                                            as i32 as u8;
                                }
                            }
                            self.render.global_render_light_color_rgb[0] =
                                ((self.render.global_render_light_color_rgb[0] as i32 * brightness as i32) >> 8) as u8;
                            self.render.global_render_light_color_rgb[1] =
                                ((self.render.global_render_light_color_rgb[1] as i32 * brightness as i32) >> 8) as u8;
                            self.render.global_render_light_color_rgb[2] =
                                ((self.render.global_render_light_color_rgb[2] as i32 * brightness as i32) >> 8) as u8;

                            // Petrify stuff...
                            let petrify = self.mem.get(ch.petrify_timer()) > 0;

                            {
                                self.model_slot_resolve_textures(model_data, tex_block);
                                self.render_rdy(
                                    self.model_slot_get_ptr(model_data),
                                    frame,
                                    WIN_3D_MODEL,
                                    tex_block,
                                    alpha,
                                    self.character.temp_character_bone_frame[i as usize],
                                    petrify,
                                    eye_frame,
                                );
                            }
                            if self.character.onscreen_joint_active {
                                // Character base model (bones) was onscreen...  Go ahead and actually draw the
                                // character's parts now...
                                self.character.onscreen_joint_active = false;

                                // Draw all of the non-animated overlapped parts...  Arms, Head, etc...
                                model_data += 24;
                                frame = 0;
                                for _j in 0..7u16 {
                                    if self.model_slot_get_ptr(model_data) != NULL {
                                        self.model_slot_resolve_textures(model_data, tex_block);
                                        self.render_rdy(
                                            self.model_slot_get_ptr(model_data),
                                            frame,
                                            WIN_3D_MODEL,
                                            tex_block,
                                            alpha,
                                            self.character.temp_character_bone_frame[i as usize],
                                            petrify,
                                            eye_frame,
                                        );
                                    }
                                    model_data += 24;
                                }

                                // Draw the animated mouth...
                                frame = self.mem.get(ch.mouth_frame());
                                model_data += 24;
                                if self.model_slot_get_ptr(model_data) != NULL {
                                    self.model_slot_resolve_textures(model_data, tex_block);
                                    self.render_rdy(
                                        self.model_slot_get_ptr(model_data),
                                        frame,
                                        WIN_3D_MODEL,
                                        tex_block,
                                        alpha,
                                        self.character.temp_character_bone_frame[i as usize],
                                        petrify,
                                        eye_frame,
                                    );
                                }
                                model_data -= 24;

                                // Draw the animated eyes...
                                frame = self.mem.get(ch.eye_frame());
                                if self.model_slot_get_ptr(model_data) != NULL {
                                    self.model_slot_resolve_textures(model_data, tex_block);
                                    self.render_rdy(
                                        self.model_slot_get_ptr(model_data),
                                        frame,
                                        WIN_3D_MODEL,
                                        tex_block,
                                        alpha,
                                        self.character.temp_character_bone_frame[i as usize],
                                        petrify,
                                        eye_frame,
                                    );
                                }
                                model_data += 48;

                                // Draw the left and right and left2 and right2 weapons...  Only drawn if setup in character's model
                                // data, and if character's model has the required bone...
                                model_data += 24;
                                for j in 0..4u16 {
                                    if self.model_slot_get_ptr(model_data) != NULL
                                        && self.character.temp_character_bone_number[j as usize + 1] < 255
                                    {
                                        // Hand held weapons have 3 frames...  (should be 3 independent base models...)
                                        //    Frame 0 is when holstered.
                                        //    Frame 1 is when taken out (reversal for shields) or attacking (swipe for weapons)
                                        //    Frame 2 is when attacking (swipe thing) (shields don't need this...)
                                        if self.mem.get(ch.petrify_timer()) > 0 {
                                            // Petrified characters don't have swipe thing...  But do have weapon on back thing...
                                            self.character.temp_character_frame_event &= 128;
                                        }
                                        match j & 1 {
                                            0 => {
                                                frame = if self.character.temp_character_frame_event & FRAME_EVENT_LEFT
                                                    != 0
                                                {
                                                    2
                                                } else {
                                                    (self.character.temp_character_frame_event >> 7) as u16
                                                };
                                            }
                                            1 => {
                                                frame = if self.character.temp_character_frame_event & FRAME_EVENT_RIGHT
                                                    != 0
                                                {
                                                    2
                                                } else {
                                                    (self.character.temp_character_frame_event >> 7) as u16
                                                };
                                            }
                                            _ => {}
                                        }

                                        self.script_matrix_good_bone(
                                            self.character.temp_character_bone_number[j as usize + 1],
                                            self.character.temp_character_bone_frame[i as usize],
                                            ch,
                                        );
                                        self.render_generate_model_world_data(
                                            self.model_slot_get_ptr(model_data),
                                            frame,
                                            SCRIPT_MATRIX,
                                            self.common.fourthbuffer,
                                        ); // Generate new bone frame in fourthbuffer
                                        {
                                            self.model_slot_resolve_textures(model_data, tex_block);
                                            self.render_rdy(
                                                self.model_slot_get_ptr(model_data),
                                                frame,
                                                WIN_3D_MODEL,
                                                tex_block,
                                                alpha,
                                                self.common.fourthbuffer,
                                                petrify,
                                                0,
                                            );
                                        }
                                    }
                                    model_data += 24;
                                }

                                // Reset line color (may've changed if highlighted...)
                                self.mem[LINE_COLOR] = 0;
                                self.mem[LINE_COLOR + 1] = 0;
                                self.mem[LINE_COLOR + 2] = 0;
                            }
                        }
                    }
                }
                pass += 1;
            }
            self.character.onscreen_joint_active = false;
        } else {
            if after_water {
                for i in 0..MAX_CHARACTER {
                    if self.object.main_character_on[i as usize] != 0 {
                        let ch = Character::nth(i as u32);
                        if self.mem.get(ch.flags()) & CHAR_NO_COLLISION == 0 {
                            top_left_xyz[X] = self.mem.get(ch.x());
                            top_left_xyz[Y] = self.mem.get(ch.y());
                            top_left_xyz[Z] = self.mem.get(ch.z());
                            bottom_right_xyz[X] = self.mem.get(ch.x());
                            bottom_right_xyz[Y] = self.mem.get(ch.y());
                            bottom_right_xyz[Z] = self.mem.get(ch.z());
                            let boxsize = self.mem.get(ch.box_size());
                            let height = self.mem[ch.height()];
                            top_left_xyz[X] -= boxsize;
                            top_left_xyz[Y] -= boxsize;
                            top_left_xyz[Z] += height as f32;
                            bottom_right_xyz[X] += boxsize;
                            bottom_right_xyz[Y] += boxsize;
                            self.render_solid_box(
                                RED,
                                top_left_xyz[X],
                                top_left_xyz[Y],
                                top_left_xyz[Z],
                                bottom_right_xyz[X],
                                bottom_right_xyz[Y],
                                bottom_right_xyz[Z],
                            );
                        }
                    }
                }
            }
        }

        // Reset the depth buffer stuff (funky thing for making layer'd textures not blip...)
        display_depth_scene();
        self.mem.leave(stack);
    }

    pub fn char_collision_point(&mut self, ch: Character, x_offset: f32, y_offset: f32) {
        let x = self.mem.get(ch.x()) + x_offset + self.mem.get(ch.velocity_x());
        let y = self.mem.get(ch.y()) + y_offset + self.mem.get(ch.velocity_y());
        let z = self.room_heightmap_height(self.common.roombuffer, x, y);
        if z > self.character.global_collision_z {
            // Remember our highest floor level...
            self.character.global_collision_z = z;
        }
        if self.mem.get(ch.z()) < z - CLIMB_HEIGHT {
            // We hit a wall...
            self.character.global_collision_fail_count += 1;
            self.character.global_collision_hit_wall = true;
            self.character.global_collision_vx -= x_offset;
            self.character.global_collision_vy -= y_offset;
        }
    }

    pub fn char_floor_point(&mut self, ch: Character) {
        let x = self.mem.get(ch.x());
        let y = self.mem.get(ch.y());
        let z = self.room_heightmap_height(self.common.roombuffer, x, y);
        if z > self.character.global_collision_z {
            // Remember our highest floor level...
            self.character.global_collision_z = z;
        }
    }

    /// This function moves the characters around and stuff.
    pub fn character_update_all(&mut self) {
        let mut sine: f32;
        let mut cosine: f32;
        let mut x: f32;
        let mut y: f32;
        let mut data: Ptr = NULL;
        let mut next_frame_data: Ptr;
        let mut num_base_model: u16 = 0;
        let mut num_bone_frame: u16 = 0;
        let mut action: u8 = 0;
        let mut next_action: u8 = 0;
        let mut action_first_frame: Ptr = NULL;

        // Update all of the characters...
        for i in 0..MAX_CHARACTER {
            if self.object.main_character_on[i as usize] != 0 {
                // Make it more readable...
                let ch = Character::nth(i as u32);
                let height = self.mem[ch.height()] as f32;
                let mut dexterity = self.mem[ch.dexterity()];
                if self.mem[ch.enchant_flags()] & ENCHANT_FLAG_HASTE != 0 {
                    // Character is hasten'd...  Counts as +25 dexterity...
                    dexterity += 25;
                }

                // Model eye frame stuff...
                if self.mem[ch.eye_action()] != 0 {
                    // Do we have a valid eye model?  Do simple eye quad style animation (standard type)
                    // if the eye model only has 1 frame, or if there isn't a model...
                    let frame = self.mem.get(ch.eye_frame());
                    data = self.model_slot_get_ptr(ch.eyes_model().ptr());
                    let mut eye_model_valid = false;
                    if data != NULL {
                        // Have an eye model...  Start reading the header...
                        data += 3;
                        num_base_model = self.mem[data] as u16;
                        data += 1;
                        num_bone_frame = self.mem.u16(data);
                        data += 2;
                        if num_bone_frame > 1 {
                            // We have enough frames to do model style animation...
                            eye_model_valid = true;
                        }
                    }
                    if eye_model_valid {
                        // Continue reading the eye model header...
                        action_first_frame = data;
                        data += 256;
                        data += MAX_DDD_SHADOW_TEXTURE;
                        data += num_base_model as u32 * 20 * DETAIL_LEVEL_MAX;
                        if (frame as i32) < num_bone_frame as i32 - 1 {
                            next_frame_data = self.mem.u32(data + (frame as u32 + 1) * BONE_FRAME_ENTRY_SIZE);
                            data = self.mem.u32(data + frame as u32 * BONE_FRAME_ENTRY_SIZE);
                            action = self.mem[data];
                            next_action = self.mem[next_frame_data];
                            // Eye action animation
                            if action != self.mem[ch.eye_action()] {
                                // Start a new action...
                                self.mem.set(
                                    ch.eye_frame(),
                                    self.mem.u16(action_first_frame + self.mem[ch.eye_action()] as u32 * 2),
                                );
                                if self.mem.get(ch.eye_frame()) == 65535 {
                                    // Default to boning action if action not found...
                                    self.mem[ch.eye_action()] = 0;
                                    self.mem.set(ch.eye_frame(), self.mem.u16(action_first_frame));
                                }
                            } else {
                                // Increment the frame...
                                self.mem.set(ch.eye_frame(), self.mem.get(ch.eye_frame()) + 1);
                                if next_action != action {
                                    // Return to the default action...
                                    self.mem[ch.eye_action()] = 0;
                                    self.mem.set(ch.eye_frame(), self.mem.u16(action_first_frame));
                                }
                            }
                        } else {
                            // Return to the default action...
                            self.mem[ch.eye_action()] = 0;
                            self.mem.set(ch.eye_frame(), self.mem.u16(action_first_frame));
                        }
                    } else {
                        // No eye model, or not enough frames to be valid...
                        // Do special cased frame increment...  32 frames...
                        // Model probably has an eye texture that has a magic little flag on it
                        // to change tex vertex positions based on eye frame...
                        if self.mem[ch.action()] < ACTION_KNOCK_OUT_BEGIN
                            || self.mem[ch.action()] > ACTION_KNOCK_OUT_STUN as u8
                        {
                            // Character is awake...
                            if frame < 31 {
                                // Blinking...
                                self.mem.set(ch.eye_frame(), self.mem.get(ch.eye_frame()) + 1);
                            } else {
                                // Return to the default action...
                                self.mem[ch.eye_action()] = 0;
                                self.mem.set(ch.eye_frame(), 0);
                            }
                        } else {
                            // Character is knock'd out...  Close eyes...
                            self.mem.set(ch.eye_frame(), 7);
                        }
                    }
                }

                // Model mouth frame stuff...
                if self.mem[ch.mouth_action()] != 0 {
                    let frame = self.mem.get(ch.mouth_frame());
                    data = self.model_slot_get_ptr(ch.mouth_model().ptr());
                    if data != NULL {
                        data += 3;
                        num_base_model = self.mem[data] as u16;
                        data += 1;
                        num_bone_frame = self.mem.u16(data);
                        data += 2;
                        action_first_frame = data;
                        data += 256;
                        data += MAX_DDD_SHADOW_TEXTURE;
                        data += num_base_model as u32 * 20 * DETAIL_LEVEL_MAX;
                        if (frame as i32) < num_bone_frame as i32 - 1 {
                            next_frame_data = self.mem.u32(data + (frame as u32 + 1) * BONE_FRAME_ENTRY_SIZE);
                            data = self.mem.u32(data + frame as u32 * BONE_FRAME_ENTRY_SIZE);
                            action = self.mem[data];
                            next_action = self.mem[next_frame_data];
                            // Mouth action animation
                            if action != self.mem[ch.mouth_action()] {
                                // Start a new action...
                                self.mem.set(
                                    ch.mouth_frame(),
                                    self.mem.u16(action_first_frame + self.mem[ch.mouth_action()] as u32 * 2),
                                );
                                if self.mem.get(ch.mouth_frame()) == 65535 {
                                    // Default to boning action if action not found...
                                    self.mem[ch.mouth_action()] = 0;
                                    self.mem.set(ch.mouth_frame(), self.mem.u16(action_first_frame));
                                }
                            } else {
                                // Increment the frame...
                                self.mem.set(ch.mouth_frame(), self.mem.get(ch.mouth_frame()) + 1);
                                if next_action != action {
                                    // Return to the default action...
                                    self.mem[ch.mouth_action()] = 0;
                                    self.mem.set(ch.mouth_frame(), self.mem.u16(action_first_frame));
                                }
                            }
                        } else {
                            // Return to the default action...
                            self.mem[ch.mouth_action()] = 0;
                            self.mem.set(ch.mouth_frame(), self.mem.u16(action_first_frame));
                        }
                    }
                }

                // Model frame stuff...
                let mut frame_event_flags: u8 = 0;
                let mut skip: u8 = 1;
                if self.mem[ch.action()] != ACTION_BONING && self.mem.get(ch.petrify_timer()) == 0 {
                    // Character is unpetrified and doing a normal action...
                    if dexterity > 19 {
                        // Characters with high dexterity skip frames in animation to make it appear faster...
                        if dexterity > 39 {
                            if dexterity > 60 {
                                // 2.0x normal rate...
                                skip += 1;
                            } else {
                                // 1.5x normal rate...
                                skip += self.engine.main_game_frame as u8 & 1;
                            }
                        } else {
                            // 1.25x normal rate...
                            skip += (self.engine.main_game_frame & 3 == 3) as u8;
                        }
                    }
                }
                while skip > 0 {
                    let frame = self.mem.get(ch.frame());
                    data = self.model_slot_get_ptr(ch.base_model().ptr()) + 3;
                    num_base_model = self.mem[data] as u16;
                    data += 1;
                    num_bone_frame = self.mem.u16(data);
                    data += 2;
                    action_first_frame = data;
                    data += 256;
                    data += MAX_DDD_SHADOW_TEXTURE;
                    data += num_base_model as u32 * 20 * DETAIL_LEVEL_MAX;
                    if (frame as i32) < num_bone_frame as i32 - 1 {
                        next_frame_data = self.mem.u32(data + (frame as u32 + 1) * BONE_FRAME_ENTRY_SIZE);
                        data = self.mem.u32(data + frame as u32 * BONE_FRAME_ENTRY_SIZE);
                    } else {
                        next_frame_data = self.mem.u32(data);
                        if frame < num_bone_frame {
                            data = self.mem.u32(data + frame as u32 * BONE_FRAME_ENTRY_SIZE);
                        } else {
                            data = next_frame_data;
                        }
                    }
                    action = self.mem[data];
                    next_action = self.mem[next_frame_data];

                    // Get the frame events flag...
                    frame_event_flags |= self.mem[data + 1];

                    skip -= 1;
                    if skip > 0 && (frame as i32) < num_bone_frame as i32 - 1 && next_action == action {
                        self.mem.set(ch.frame(), self.mem.get(ch.frame()) + 1);
                    }
                }
                if self.mem.get(ch.petrify_timer()) > 0 {
                    // Petrified characters don't get frame events...
                    frame_event_flags = 0;
                }

                // Make sure self.rider is either valid or MAX_CHARACTER...
                let mut rider = self.mem.get(ch.rider());
                if rider < MAX_CHARACTER
                    && (self.object.main_character_on[rider as usize] as i32 == 0
                        || self.mem.get(Character::nth(rider as u32).mount()) != i)
                {
                    // Character we think is our rider doesn't recognize us as its mount...  Or rider has been poof'd...
                    self.mem.set(ch.rider(), MAX_CHARACTER);
                    self.mem[ch.event()] = EVENT_DISMOUNTED;
                    self.fast_run_script(
                        self.object.main_character_script_start[i as usize],
                        FAST_FUNCTION_EVENT,
                        ch.ptr(),
                    );
                }

                // Check if the character is mounted...
                let mut mount_ch = None;
                let mount = self.mem.get(ch.mount());
                if mount < MAX_CHARACTER {
                    if self.object.main_character_on[mount as usize] != 0 {
                        let found = Character::nth(mount as u32);
                        if self.mem.get(found.flags()) & CHAR_CAN_BE_MOUNTED == 0
                            || self.mem.get(found.petrify_timer()) > 0
                        {
                            // Uh oh...  Invalid mount (or mount is petrified)...  Knock 'em off...
                            self.mem.set(ch.mount(), 65535);
                            self.mem[ch.action()] = ACTION_STAND;
                            self.mem[ch.default_action()] = ACTION_STAND;

                            // Give the rider a dismount event...
                            self.mem[ch.event()] = EVENT_DISMOUNTED;
                            self.fast_run_script(
                                self.object.main_character_script_start[i as usize],
                                FAST_FUNCTION_EVENT,
                                ch.ptr(),
                            );
                        } else {
                            mount_ch = Some(found);
                        }
                    } else {
                        // Invalid mount...  Mount poof'd or somethin'...
                        self.mem.set(ch.mount(), 65535);
                        self.mem[ch.action()] = ACTION_STAND;
                        self.mem[ch.default_action()] = ACTION_STAND;

                        // Give the rider a dismount event...
                        self.mem[ch.event()] = EVENT_DISMOUNTED;
                        self.fast_run_script(
                            self.object.main_character_script_start[i as usize],
                            FAST_FUNCTION_EVENT,
                            ch.ptr(),
                        );
                    }
                }

                // Only do motion updates on characters who're not mounted...
                if let Some(mount_ch) = mount_ch {
                    // Copy the character's controls over to its mount...
                    if mount != self.mem.u16(LOCAL_PLAYER_CHARACTER)
                        && mount != self.mem.u16(LOCAL_PLAYER_CHARACTER + 2)
                        && mount != self.mem.u16(LOCAL_PLAYER_CHARACTER + 4)
                        && mount != self.mem.u16(LOCAL_PLAYER_CHARACTER + 6)
                    {
                        // But only if the mount is not a player...
                        if self.mem.get(ch.petrify_timer()) == 0 {
                            // Non-petrified characters only...
                            self.mem[mount_ch.button_timer(0)] =
                                if self.mem[ch.button_timer(0)] > self.mem[mount_ch.button_timer(0)] {
                                    self.mem[ch.button_timer(0)]
                                } else {
                                    self.mem[mount_ch.button_timer(0)]
                                };
                            self.mem[ch.button_timer(0)] = 0;
                            self.mem[mount_ch.button_timer(1)] =
                                if self.mem[ch.button_timer(1)] > self.mem[mount_ch.button_timer(1)] {
                                    self.mem[ch.button_timer(1)]
                                } else {
                                    self.mem[mount_ch.button_timer(1)]
                                };
                            self.mem[ch.button_timer(1)] = 0;
                            self.mem[mount_ch.button_timer(2)] =
                                if self.mem[ch.button_timer(2)] > self.mem[mount_ch.button_timer(2)] {
                                    self.mem[ch.button_timer(2)]
                                } else {
                                    self.mem[mount_ch.button_timer(2)]
                                };
                            self.mem[ch.button_timer(2)] = 0;
                            self.mem[mount_ch.button_timer(3)] =
                                if self.mem[ch.button_timer(3)] > self.mem[mount_ch.button_timer(3)] {
                                    self.mem[ch.button_timer(3)]
                                } else {
                                    self.mem[mount_ch.button_timer(3)]
                                };
                            self.mem[ch.button_timer(3)] = 0;
                            self.mem[mount_ch.button_flags()] |= self.mem[ch.button_flags()];
                            self.mem[ch.button_flags()] = 0;
                            self.mem[mount_ch.button_axis()] = self.mem[ch.button_axis()];
                            self.mem[ch.button_axis()] = 0;

                            // Goto xy also...
                            self.mem.set(
                                mount_ch.goto_x(),
                                (self.mem.get(ch.goto_x()) - self.mem.get(ch.x())
                                    + self.mem.get(mount_ch.x())
                                    + self.mem.get(mount_ch.goto_x()))
                                    * 0.5,
                            );
                            self.mem.set(
                                mount_ch.goto_y(),
                                (self.mem.get(ch.goto_y()) - self.mem.get(ch.y())
                                    + self.mem.get(mount_ch.y())
                                    + self.mem.get(mount_ch.goto_y()))
                                    * 0.5,
                            );
                        } else {
                            // Petrified characters don't make very good drivers...
                            self.mem[ch.button_timer(0)] = 0;
                            self.mem[ch.button_timer(1)] = 0;
                            self.mem[ch.button_timer(2)] = 0;
                            self.mem[ch.button_timer(3)] = 0;
                            self.mem[ch.button_flags()] = 0;
                            self.mem[ch.button_axis()] = 0;
                            self.mem[mount_ch.button_timer(0)] = self.mem[ch.button_timer(0)];
                            self.mem[mount_ch.button_timer(1)] = self.mem[ch.button_timer(1)];
                            self.mem[mount_ch.button_timer(2)] = self.mem[ch.button_timer(2)];
                            self.mem[mount_ch.button_timer(3)] = self.mem[ch.button_timer(3)];
                            self.mem[mount_ch.button_flags()] = self.mem[ch.button_flags()];
                            self.mem[mount_ch.button_axis()] = self.mem[ch.button_axis()];
                            self.mem.set(mount_ch.goto_x(), self.mem.get(mount_ch.x()));
                            self.mem.set(mount_ch.goto_y(), self.mem.get(mount_ch.y()));
                        }
                    }

                    // Drown timer for rider...
                    if ((self.mem.get(ch.z()) + height) < self.room.room_water_level
                        && self.room.room_water_type != WATER_TYPE_LAVA)
                        || (self.mem.get(ch.z()) < self.room.room_water_level
                            && self.room.room_water_type == WATER_TYPE_LAVA
                            && (self.mem[ch.defense(DAMAGE_FIRE)] as i8) < 4)
                    {
                        // DefFire of 4 prevents lava damage...
                        if self.mem[ch.hits()] > 0
                            && self.mem[ch.hits_max()] < 255
                            && (self.mem[ch.virtue_flags()] & VIRTUE_FLAG_NO_DROWN == 0
                                || self.room.room_water_type == WATER_TYPE_LAVA)
                        {
                            self.mem[ch.drown_timer()] += 1;
                            if self.mem[ch.drown_timer()]
                                >= self.water.drown_delay[self.mem[ch.defense(DAMAGE_FIRE)] as usize]
                            {
                                // Amount of time before damage based on DefFire for lava...
                                // Uh, oh...  We flipped the drown timer...  That means we gotta do some damage...
                                // Decrement Hits...  Increment Taps...
                                if self.mem[ch.hits()] > 0 {
                                    self.mem[ch.hits()] -= 1;
                                    self.mem[ch.hits_tapped()] += 1;
                                }

                                // Spawn a damage particle...
                                if self.room.room_water_type != WATER_TYPE_SAND {
                                    let child_data = self.obj_spawn(
                                        PARTICLE,
                                        self.mem.get(ch.x()),
                                        self.mem.get(ch.y()),
                                        self.mem.get(ch.z()) + (self.mem[ch.height()] as i32 - 1) as f32,
                                        self.damage.pnumber_file,
                                        MAX_PARTICLE,
                                    );
                                    if let Some(part) = Particle::from_ptr(child_data) {
                                        // Tint the number...
                                        if self.room.room_water_type == WATER_TYPE_WATER {
                                            self.mem[part.red()] = 255;
                                            self.mem[part.green()] = 255;
                                            self.mem[part.blue()] = 255;
                                        } else {
                                            self.mem[part.red()] = 255;
                                            self.mem[part.green()] = 50;
                                            self.mem[part.blue()] = 0;
                                            self.mem.set(ch.damage_timer(), self.mem[ch.drown_timer()] as u16 + 15);
                                        }
                                        self.mem[part.number_shown()] = 1;
                                    }
                                }

                                // Reset drown timer...
                                self.mem[ch.drown_timer()] = 0;

                                // Call the event function if the drowning killed the character...
                                if self.mem[ch.hits()] == 0 {
                                    self.mem[ch.event()] = EVENT_DAMAGED;
                                    self.damage.global_attacker = i;
                                    self.damage.global_attack_spin = self.mem.get(ch.spin()) + 32768;
                                    self.fast_run_script(
                                        self.object.main_character_script_start[i as usize],
                                        FAST_FUNCTION_EVENT,
                                        ch.ptr(),
                                    );
                                } else {
                                    // Otherwise call the drown event, so we know to spawn some bubbles...
                                    self.mem[ch.event()] = EVENT_DROWN;
                                    self.fast_run_script(
                                        self.object.main_character_script_start[i as usize],
                                        FAST_FUNCTION_EVENT,
                                        ch.ptr(),
                                    );
                                }
                            }
                        }
                    } else {
                        // Reset drown timer...
                        self.mem[ch.drown_timer()] = 0;
                    }

                    // Save our floor height for later...
                    self.character.global_collision_z = -9999.0;
                    self.char_floor_point(ch);
                    self.mem.set(ch.floor_z(), self.character.global_collision_z);
                } else {
                    // Do the button press/unpress/timers script calls...  Only if not petrified...
                    if self.mem.get(ch.petrify_timer()) == 0 {
                        for j in 0..4u16 {
                            // Button hold timer...  Unpress'd when it hits 0...
                            if self.mem[ch.button_timer(j as u32)] > 0 {
                                self.mem[ch.button_timer(j as u32)] -= 1;
                                if self.mem[ch.button_timer(j as u32)] == 0 {
                                    self.mem[ch.button_flags()] |= (16 << j) as u8;
                                }
                            }

                            // Button press scripts...
                            self.engine.global_button_handled = false;
                            if self.mem[ch.button_flags()] as i32 & 1 << j != 0 {
                                self.mem[ch.event()] = j as u8;
                                self.fast_run_script(
                                    self.object.main_character_script_start[i as usize],
                                    FAST_FUNCTION_BUTTONEVENT,
                                    ch.ptr(),
                                );
                                if self.engine.global_button_handled {
                                    self.mem[ch.button_flags()] &= 255 - (1 << j) as u8;
                                }
                            }

                            // Button release scripts...
                            self.engine.global_button_handled = false;
                            if self.mem[ch.button_flags()] as i32 & 16 << j != 0 {
                                // Turn off any presses to same button......
                                self.mem[ch.button_flags()] &= 255 - (1 << j) as u8;

                                self.mem[ch.event()] = j as u8 | 8;
                                self.fast_run_script(
                                    self.object.main_character_script_start[i as usize],
                                    FAST_FUNCTION_BUTTONEVENT,
                                    ch.ptr(),
                                );
                                if self.engine.global_button_handled {
                                    self.mem[ch.button_flags()] &= 255 - (16 << j) as u8;
                                }
                            }
                        }
                    }

                    // Rotate to face the desired x, y coordinates
                    let mut turning = false;
                    if self.character.action_can_turn[(self.mem[ch.action()] & (ACTION_MAX as u8 - 1)) as usize]
                        && self.mem.get(ch.petrify_timer()) == 0
                    {
                        // Character is able to turn...
                        x = self.mem.get(ch.goto_x());
                        y = self.mem.get(ch.goto_y());
                        x -= self.mem.get(ch.x());
                        y -= self.mem.get(ch.y());
                        if x * x + y * y > 1.00 {
                            // Gotoxy is at least a little bit away from our character...  Start doin' a
                            // walk action, if we're standing still...
                            if self.mem[ch.action()] == ACTION_STAND {
                                if self.mem.get(ch.flags()) & CHAR_FINISH_ACTION == 0 {
                                    // Some characters wait until current action is done before switchin'...
                                    self.mem[ch.action()] = ACTION_WALK;
                                }
                                self.mem[ch.default_action()] = ACTION_WALK;
                            }
                            if self.mem[ch.action()] == ACTION_SWIM {
                                self.mem[ch.action()] = ACTION_SWIM_FORWARD;
                                self.mem[ch.default_action()] = ACTION_SWIM;
                            }

                            // Gradually spin around to face the desired direction
                            // !!!BAD!!!
                            // !!!BAD!!!  Get rid of atan()...  Maybe do every 16 frames or so (save desired facing in character data)...  Maybe some lookup thing...
                            // !!!BAD!!!
                            let desired_facing = (atan2(y, x) * (65535.0 / (2.0 * PI))) as i32 as i16 as u16;
                            let current_facing = self.mem.get(ch.spin());
                            let spin_rate = self.mem.get(ch.spin_velocity());
                            let spin_difference = desired_facing as i16 - current_facing as i16;
                            if spin_difference > 0 {
                                if (spin_difference as i32) < spin_rate as i32 {
                                    self.mem.set(ch.spin(), desired_facing);
                                } else {
                                    self.mem.set(ch.spin(), self.mem.get(ch.spin()) + spin_rate);
                                    turning = true;
                                }
                            } else {
                                if -(spin_difference as i32) < spin_rate as i32 {
                                    self.mem.set(ch.spin(), desired_facing);
                                } else {
                                    self.mem.set(ch.spin(), self.mem.get(ch.spin()) - spin_rate);
                                    turning = true;
                                }
                            }
                        } else {
                            // Very close to goto point...  Should stop...
                            if self.mem[ch.action()] == ACTION_WALK {
                                if self.mem.get(ch.flags()) & CHAR_FINISH_ACTION == 0 {
                                    // Some characters wait until current action is done before switchin'...
                                    self.mem[ch.action()] = ACTION_STAND;
                                }
                                self.mem[ch.default_action()] = ACTION_STAND;

                                // Give us a hit waypoint event for the script to chew on...
                                rider = self.mem.get(ch.rider());
                                if rider >= MAX_CHARACTER {
                                    // Normal character...
                                    self.mem[ch.event()] = EVENT_HIT_WAYPOINT;
                                    self.fast_run_script(
                                        self.object.main_character_script_start[i as usize],
                                        FAST_FUNCTION_EVENT,
                                        ch.ptr(),
                                    );
                                } else {
                                    // A mount has reached its waypoint...  Give its rider the hit waypoint event...
                                    if self.object.main_character_on[rider as usize] != 0 {
                                        self.mem[Character::nth(rider as u32).event()] = EVENT_HIT_WAYPOINT;
                                        self.fast_run_script(
                                            self.object.main_character_script_start[rider as usize],
                                            FAST_FUNCTION_EVENT,
                                            Character::nth(rider as u32).ptr(),
                                        );
                                    } else {
                                        // Rider seems to be invalid...
                                        self.mem.set(ch.rider(), MAX_CHARACTER);
                                        self.mem[ch.event()] = EVENT_HIT_WAYPOINT;
                                        self.fast_run_script(
                                            self.object.main_character_script_start[i as usize],
                                            FAST_FUNCTION_EVENT,
                                            ch.ptr(),
                                        );
                                    }
                                }
                            }
                        }
                    }

                    // Update motion...  Gravity...
                    if self.mem.get(ch.flags()) & CHAR_GRAVITY_ON != 0 {
                        self.mem.set(ch.velocity_z(), self.mem.get(ch.velocity_z()) + GRAVITY);
                    }

                    // Get the size of the bounding box...
                    let mut boxsize = self.mem.get(ch.box_size());
                    if self.mem.get(ch.flags()) & CHAR_LITTLE_BOX != 0 {
                        boxsize = 1.0;
                    }

                    // Setup stuff...
                    let mut on_ground = ((self.mem.get(ch.flags()) & CHAR_ON_PLATFORM) >> 8) as u8; // Usually FALSE, unless we stood on a platform last collision update...
                    self.mem.set(ch.flags(), self.mem.get(ch.flags()) & !CHAR_ON_PLATFORM);

                    // Do the character-terrain collisions...
                    self.character.global_collision_hit_wall = false;
                    if self.mem[ch.other_flags()] & OTHER_FLAG_NO_WALL_COLLIDE != 0 {
                        // Oops...  Looks like we can pass through terrain...  Never mind...
                        self.character.global_collision_z = -999.0;
                    } else {
                        // Check the heightmap a bunch of times (several samples in concentric circles)...
                        let mut j: u16 = 0;
                        while j < NUMBER_OF_COLLISION_ITERATIONS {
                            self.character.global_collision_vx = 0.0;
                            self.character.global_collision_vy = 0.0;
                            self.character.global_collision_z = -9999.0;
                            self.character.global_collision_fail_count = 0;

                            let mut k: u16 = 0;
                            while k < NUM_SINE_ENTRIES as u16 {
                                sine = self.common.sine_table[k as usize] * boxsize;
                                cosine = self.common.cosine_table[k as usize] * boxsize;
                                self.char_collision_point(ch, sine, cosine);
                                k += 256;
                            }

                            // Did we hit a wall?
                            if self.character.global_collision_fail_count != 0 {
                                // Yup we did...  Now we'll have to modify our velocity and do the
                                // checks again until it works...
                                x = self.mem.get(ch.velocity_x()) * self.mem.get(ch.velocity_x())
                                    + self.mem.get(ch.velocity_y()) * self.mem.get(ch.velocity_y());
                                y = self.character.global_collision_vx * self.character.global_collision_vx
                                    + self.character.global_collision_vy * self.character.global_collision_vy;
                                // Scale the velocity correction amount (global_collision_v's) to match
                                // the old in magnitude (but not direction)...
                                x = sqrt(x / y);
                                self.character.global_collision_vx *= x;
                                self.character.global_collision_vy *= x;
                                // Then do a weighted average of 'em for our new velocity...
                                self.mem.set(
                                    ch.velocity_x(),
                                    self.mem.get(ch.velocity_x()) * 0.80 + self.character.global_collision_vx * 0.40,
                                );
                                self.mem.set(
                                    ch.velocity_y(),
                                    self.mem.get(ch.velocity_y()) * 0.80 + self.character.global_collision_vy * 0.40,
                                );
                            } else {
                                // Nope, we're okay to move this character...  Stop iterating through
                                // these collision checks...
                                j = NUMBER_OF_COLLISION_ITERATIONS;
                            }
                            j += 1;
                        }
                        if self.character.global_collision_fail_count != 0 {
                            // Even our last check failed...  Looks like we'll just have to stop movement...
                            self.mem.set(ch.velocity_x(), 0.0);
                            self.mem.set(ch.velocity_y(), 0.0);
                            self.character.global_collision_z = self.mem.get(ch.floor_z());
                            // Use floor height from last position...
                        }
                        // Save our floor height for later...
                        self.char_floor_point(ch);
                    }
                    self.mem.set(ch.floor_z(), self.character.global_collision_z);

                    // Actually move the character...  At this point our velocity has been approved...  Wherever we end up should be safe for our character to fit in (not bumping any walls)...  At least that's how it's supposed to work...
                    self.mem.set(ch.x(), self.mem.get(ch.x()) + self.mem.get(ch.velocity_x()));
                    self.mem.set(ch.y(), self.mem.get(ch.y()) + self.mem.get(ch.velocity_y()));
                    self.mem.set(ch.z(), self.mem.get(ch.z()) + self.mem.get(ch.velocity_z()));

                    // Stop character from passing through ceiling...
                    self.mem.set(
                        ch.z(),
                        if self.mem.get(ch.z()) > ROOM_CEILING_BUMP_Z {
                            ROOM_CEILING_BUMP_Z
                        } else {
                            self.mem.get(ch.z())
                        },
                    );

                    // Now check to see if the character hit the floor below 'em...
                    if self.mem.get(ch.z()) < self.character.global_collision_z - self.mem.get(ch.velocity_z()) + 0.25
                        && self.mem.get(ch.velocity_z()) < 0.0
                    {
                        // Character is below the ground and sinking...  Raise 'em up...
                        self.mem.set(
                            ch.z(),
                            if self.mem.get(ch.z()) - self.mem.get(ch.velocity_z()) + 0.25
                                > self.character.global_collision_z
                            {
                                self.character.global_collision_z
                            } else {
                                self.mem.get(ch.z()) - self.mem.get(ch.velocity_z()) + 0.25
                            },
                        );
                        on_ground = 1;
                    }

                    // Now check if the character is hovering...
                    if self.mem.get(ch.flags()) & CHAR_HOVER_ON != 0 {
                        y = if self.room.room_water_level > self.character.global_collision_z {
                            self.room.room_water_level
                        } else {
                            self.character.global_collision_z
                        };
                        y += 1.0;
                        self.mem.set(
                            ch.hover_z(),
                            if self.mem.get(ch.hover_z()) < y {
                                self.mem.get(ch.hover_z()) * 0.80 + y * 0.20
                            } else {
                                self.mem.get(ch.hover_z())
                            },
                        );

                        y = if self.mem.get(ch.petrify_timer()) == 0 {
                            0.5 * self.common.sine_table
                                [(((self.engine.main_game_frame + ((i as u32) << 3)) & 63) as usize) << 6]
                        } else {
                            0.0
                        }; // Waver amount, or 0.0 if petrified...
                        y += self.mem.get(ch.hover_z()); // plus hoverz...
                        self.mem.set(
                            ch.velocity_z(),
                            (y - self.mem.get(ch.z())) * 0.01 + self.mem.get(ch.velocity_z()) * 0.90,
                        );
                        self.mem.set(
                            ch.velocity_z(),
                            if on_ground != 0 && self.mem.get(ch.velocity_z()) < 0.0 {
                                0.0
                            } else {
                                self.mem.get(ch.velocity_z())
                            },
                        ); // Don't allow movement below ground...
                        on_ground = 0;
                    }

                    // Give the character a hit wall event...
                    if self.character.global_collision_hit_wall {
                        // Check the wall collision delay timer (only give an event if this is 0, to prevent getting lots of events)
                        if self.mem[ch.collision_delay()] == 0 {
                            self.mem[ch.collision_delay()] = WALL_COLLISION_DELAY;
                            self.mem[ch.event()] = EVENT_HIT_WALL;
                            self.fast_run_script(
                                self.object.main_character_script_start[i as usize],
                                FAST_FUNCTION_EVENT,
                                ch.ptr(),
                            );
                        }
                    }

                    // Do water checks...
                    let in_water = self.mem.get(ch.z()) < self.room.room_water_level;
                    if in_water {
                        // Character is in water/lava/sand area...
                        if self.mem.get(ch.flags()) & CHAR_IN_WATER == 0 {
                            self.mem.set(ch.flags(), self.mem.get(ch.flags()) | CHAR_IN_WATER);

                            // Call the water event for making splashes...
                            self.mem[ch.event()] = EVENT_HIT_WATER;
                            self.fast_run_script(
                                self.object.main_character_script_start[i as usize],
                                FAST_FUNCTION_EVENT,
                                ch.ptr(),
                            );
                            if self.room.room_water_type == WATER_TYPE_LAVA
                                && (self.mem[ch.defense(DAMAGE_FIRE)] as i8) < 4
                            {
                                self.mem.set(
                                    ch.damage_timer(),
                                    self.water.drown_delay[self.mem[ch.defense(DAMAGE_FIRE)] as usize] as u16 + 15,
                                );
                            }
                        }

                        // Drown timer...
                        if ((self.mem.get(ch.z()) + height - 1.0) < self.room.room_water_level
                            && self.room.room_water_type != WATER_TYPE_LAVA)
                            || (self.mem.get(ch.z()) < self.room.room_water_level
                                && self.room.room_water_type == WATER_TYPE_LAVA
                                && (self.mem[ch.defense(DAMAGE_FIRE)] as i8) < 4)
                        {
                            // DefFire of 4 prevents lava damage...
                            if self.mem[ch.hits()] > 0
                                && self.mem[ch.hits_max()] < 255
                                && (self.mem[ch.virtue_flags()] & VIRTUE_FLAG_NO_DROWN == 0
                                    || self.room.room_water_type == WATER_TYPE_LAVA)
                            {
                                self.mem[ch.drown_timer()] += 1;
                                if self.mem[ch.drown_timer()]
                                    >= self.water.drown_delay[self.mem[ch.defense(DAMAGE_FIRE)] as usize]
                                {
                                    // Amount of time before damage based on DefFire for lava...
                                    // Uh, oh...  We flipped the drown timer...  That means we gotta do some damage...
                                    // Decrement Hits...  Increment Taps...
                                    if self.mem[ch.hits()] > 0 {
                                        self.mem[ch.hits()] -= 1;
                                        self.mem[ch.hits_tapped()] += 1;
                                    }

                                    // Spawn a damage particle...
                                    if self.room.room_water_type != WATER_TYPE_SAND {
                                        let child_data = self.obj_spawn(
                                            PARTICLE,
                                            self.mem.get(ch.x()),
                                            self.mem.get(ch.y()),
                                            self.mem.get(ch.z()) + (self.mem[ch.height()] as i32 - 1) as f32,
                                            self.damage.pnumber_file,
                                            MAX_PARTICLE,
                                        );
                                        if let Some(part) = Particle::from_ptr(child_data) {
                                            // Tint the number...
                                            if self.room.room_water_type == WATER_TYPE_WATER {
                                                self.mem[part.red()] = 255;
                                                self.mem[part.green()] = 255;
                                                self.mem[part.blue()] = 255;
                                            } else {
                                                self.mem[part.red()] = 255;
                                                self.mem[part.green()] = 50;
                                                self.mem[part.blue()] = 0;
                                                self.mem.set(ch.damage_timer(), self.mem[ch.drown_timer()] as u16 + 15);
                                            }
                                            self.mem[part.number_shown()] = 1;
                                        }
                                    }

                                    // Reset drown timer...
                                    self.mem[ch.drown_timer()] = 0;

                                    // Call the event function if the drowning killed the character...
                                    if self.mem[ch.hits()] == 0 {
                                        self.mem[ch.event()] = EVENT_DAMAGED;
                                        self.damage.global_attacker = i;
                                        self.damage.global_attack_spin = self.mem.get(ch.spin()) + 32768;
                                        self.fast_run_script(
                                            self.object.main_character_script_start[i as usize],
                                            FAST_FUNCTION_EVENT,
                                            ch.ptr(),
                                        );
                                    } else {
                                        // Otherwise call the drown event, so we know to spawn some bubbles...
                                        self.mem[ch.event()] = EVENT_DROWN;
                                        self.fast_run_script(
                                            self.object.main_character_script_start[i as usize],
                                            FAST_FUNCTION_EVENT,
                                            ch.ptr(),
                                        );
                                    }
                                }
                            }
                        } else {
                            // Reset drown timer...
                            self.mem[ch.drown_timer()] = 0;

                            // Give us some ripples...
                            if ((self.engine.main_game_frame + i as u32) & 7) < 1 {
                                self.mem[ch.event()] = EVENT_RIPPLE;
                                self.fast_run_script(
                                    self.object.main_character_script_start[i as usize],
                                    FAST_FUNCTION_EVENT,
                                    ch.ptr(),
                                );
                            }
                        }

                        // Make the character sink or swim depending on flag...
                        if self.room.room_water_type == WATER_TYPE_LAVA {
                            self.mem.set(ch.velocity_z(), self.mem.get(ch.velocity_z()) * 0.60);
                            on_ground = 1;
                        } else if self.room.room_water_type == WATER_TYPE_SAND {
                            if self.mem.get(ch.velocity_z()) < GRAVITY * -0.5 {
                                self.mem.set(ch.velocity_z(), GRAVITY * -0.5);
                            }
                            on_ground = 1;
                        } else {
                            let can_swim = self.mem.u16(action_first_frame + 48) != 65535
                                && self.mem[ch.hits()] > 0
                                && self.mem.get(ch.petrify_timer()) == 0;
                            if can_swim {
                                // Swim action...
                                if on_ground == 0 && (self.mem.get(ch.z()) + height * 0.50) < self.room.room_water_level
                                {
                                    self.mem[ch.default_action()] = ACTION_SWIM;
                                }

                                // Float on surface...  Bouy'd up by percentage of height under water...
                                if height < 2.1 {
                                    y = self.room.room_water_level - self.mem.get(ch.z()) + 4.0;
                                } else {
                                    y = self.room.room_water_level - self.mem.get(ch.z()) + 2.20;
                                }
                                y += 0.25
                                    * self.common.sine_table
                                        [(((self.engine.main_game_frame + ((i as u32) << 3)) & 63) as usize) << 6]; // waver amount...
                                self.mem.set(ch.velocity_z(), self.mem.get(ch.velocity_z()) - (GRAVITY * y * 0.25));
                                if self.mem.get(ch.velocity_z()) > 2.0 {
                                    // Limit rise rate so characters don't go shooting out of the water...
                                    self.mem.set(ch.velocity_z(), 2.0);
                                }
                            }
                            self.mem.set(ch.velocity_z(), self.mem.get(ch.velocity_z()) * 0.90);
                        }
                    } else {
                        self.mem.set(ch.flags(), self.mem.get(ch.flags()) & !CHAR_IN_WATER);
                        if self.mem[ch.default_action()] == ACTION_SWIM {
                            self.mem[ch.action()] = ACTION_STAND;
                            self.mem[ch.default_action()] = ACTION_STAND;
                        }

                        // Reset drown timer...
                        self.mem[ch.drown_timer()] = 0;

                        // Pit hurt...
                        if self.mem.get(ch.z()) < ROOM_PIT_HURT_LEVEL && self.mem.get(ch.flags()) & CHAR_HOVER_ON == 0 {
                            // Call the pit event function...  Should poof character and play scream sound...
                            self.mem[ch.event()] = EVENT_FELL_IN_PIT;
                            self.fast_run_script(
                                self.object.main_character_script_start[i as usize],
                                FAST_FUNCTION_EVENT,
                                ch.ptr(),
                            );
                        }
                    }

                    if on_ground != 0 {
                        if self.mem.get(ch.flags()) & CHAR_FALL_ON != 0 {
                            self.mem.set(ch.flags(), self.mem.get(ch.flags()) & !CHAR_FALL_ON);
                            // Call the event function
                            self.mem[ch.event()] = EVENT_HIT_FLOOR;
                            self.fast_run_script(
                                self.object.main_character_script_start[i as usize],
                                FAST_FUNCTION_EVENT,
                                ch.ptr(),
                            );
                        }
                        self.mem.set(ch.flags(), self.mem.get(ch.flags()) | CHAR_ON_GROUND);
                    } else {
                        self.mem.set(ch.flags(), self.mem.get(ch.flags()) & !CHAR_ON_GROUND);
                    }

                    // Generate the character's matrix...
                    x = 1.0;
                    sine = self.common.sine_table[(self.mem.get(ch.spin()) >> 4) as usize];
                    cosine = self.common.cosine_table[(self.mem.get(ch.spin()) >> 4) as usize];

                    // Flatten'd characters...
                    if self.mem[ch.flatness()] < 255 {
                        x = (255 - self.mem[ch.flatness()] as i32) as f32 * ONE_OVER_512 + 1.0;
                        sine *= x;
                        cosine *= x;
                        x = self.mem[ch.flatness()] as f32 * ONE_OVER_256;
                        let mut j = self.mem[ch.flatness()] as u16 + (self.mem[ch.flatness()] >> 4) as u16 + 1;
                        if j > 255 {
                            j = 255;
                        }
                        self.mem[ch.flatness()] = j as u8;
                    }

                    // Side
                    self.mem.set(ch.side_x(), sine);
                    self.mem.set(ch.side_y(), -cosine);
                    self.mem.set(ch.side_z(), 0.0);

                    // Front
                    self.mem.set(ch.front_x(), cosine);
                    self.mem.set(ch.front_y(), sine);
                    self.mem.set(ch.front_z(), 0.0);

                    // Up
                    self.mem.set(ch.up_x(), 0.0);
                    self.mem.set(ch.up_y(), 0.0);
                    self.mem.set(ch.up_z(), x);

                    // Give character velocity for next time, based on frame...  If character isn't
                    // on the ground, velocity is kept from last frame...
                    if on_ground != 0 {
                        // Do we need to stop swimming?
                        if self.mem[ch.default_action()] == ACTION_SWIM {
                            self.mem[ch.default_action()] = ACTION_STAND;
                        }

                        // Get the movement offset from the current frame
                        let mut velx = self.mem.f32(data + 3);
                        let mut vely = self.mem.f32(data + 7);

                        velx = velx + velx * dexterity as f32 * 0.02;
                        vely = vely + vely * dexterity as f32 * 0.02;

                        self.mem
                            .set(ch.velocity_x(), self.mem.get(ch.side_x()) * velx + self.mem.get(ch.front_x()) * vely);
                        self.mem
                            .set(ch.velocity_y(), self.mem.get(ch.side_y()) * velx + self.mem.get(ch.front_y()) * vely);

                        if (turning && self.mem[ch.more_flags()] & MORE_FLAG_FAST_TURN == 0) || in_water {
                            self.mem.set(ch.velocity_x(), self.mem.get(ch.velocity_x()) * 0.5);
                            self.mem.set(ch.velocity_y(), self.mem.get(ch.velocity_y()) * 0.5);

                            if in_water && self.room.room_water_type != WATER_TYPE_WATER {
                                // Sand and lava slow us down more than water...
                                self.mem.set(ch.velocity_x(), self.mem.get(ch.velocity_x()) * 0.75);
                                self.mem.set(ch.velocity_y(), self.mem.get(ch.velocity_y()) * 0.75);
                            }
                        }

                        // Bounce off ground just a little bit...
                        if self.mem.get(ch.velocity_z()) < 0.0 && !in_water {
                            self.mem.set(ch.velocity_z(), self.mem.get(ch.velocity_z()) * BOUNCE_SCALE);
                        }
                    } else {
                        if (ACTION_JUMP_BEGIN..=ACTION_JUMP_END).contains(&action)
                            || (ACTION_DOUBLE_BEGIN..=ACTION_DOUBLE_END).contains(&action)
                        {
                            // Jumping creature...  Allow direct control with goto point...
                            let mut vely = self.mem.f32(data + 7) * 3.75;
                            vely = vely + vely * dexterity as f32 * 0.02;

                            x = self.mem.get(ch.goto_x());
                            y = self.mem.get(ch.goto_y());
                            x -= self.mem.get(ch.x());
                            y -= self.mem.get(ch.y());
                            let mut velx = x * x + y * y;
                            velx = sqrt(velx);
                            velx += 1.0; // Prevents divide by 0 and shakiness associated with small goto offset...
                            vely /= velx;
                            x *= vely;
                            y *= vely;
                            if self.mem.get(ch.flags()) & CHAR_HOVER_ON != 0 {
                                // Flying characters have custom friction and poor acceleration...
                                self.mem.set(ch.velocity_x(), self.mem.get(ch.velocity_x()) + (x * 0.1));
                                self.mem.set(ch.velocity_y(), self.mem.get(ch.velocity_y()) + (y * 0.1));
                                self.mem.set(
                                    ch.velocity_x(),
                                    self.mem.get(ch.velocity_x()) * self.mem.get(ch.flying_friction()),
                                ); // 0.95f;
                                self.mem.set(
                                    ch.velocity_y(),
                                    self.mem.get(ch.velocity_y()) * self.mem.get(ch.flying_friction()),
                                ); // 0.95f;
                            } else {
                                // Jumping characters have high friction for better control...
                                self.mem.set(ch.velocity_x(), self.mem.get(ch.velocity_x()) + x);
                                self.mem.set(ch.velocity_y(), self.mem.get(ch.velocity_y()) + y);
                                self.mem.set(ch.velocity_x(), self.mem.get(ch.velocity_x()) * 0.75);
                                self.mem.set(ch.velocity_y(), self.mem.get(ch.velocity_y()) * 0.75);
                            }
                        } else {
                            // Swimming or Hovering creature...
                            let mut velx = self.mem.f32(data + 3) * 0.025;
                            let mut vely = self.mem.f32(data + 7) * 0.025;
                            velx = velx + velx * dexterity as f32 * 0.02;
                            vely = vely + vely * dexterity as f32 * 0.02;
                            self.mem.set(
                                ch.velocity_x(),
                                self.mem.get(ch.velocity_x())
                                    + (self.mem.get(ch.side_x()) * velx + self.mem.get(ch.front_x()) * vely),
                            );
                            self.mem.set(
                                ch.velocity_y(),
                                self.mem.get(ch.velocity_y())
                                    + (self.mem.get(ch.side_y()) * velx + self.mem.get(ch.front_y()) * vely),
                            );
                            self.mem.set(ch.velocity_x(), self.mem.get(ch.velocity_x()) * 0.975);
                            self.mem.set(ch.velocity_y(), self.mem.get(ch.velocity_y()) * 0.975);
                        }
                    }
                }

                // Do frame events and callback...
                if frame_event_flags & 15 != 0 {
                    self.mem[ch.event()] = frame_event_flags;
                    self.fast_run_script(
                        self.object.main_character_script_start[i as usize],
                        FAST_FUNCTION_FRAMEEVENT,
                        ch.ptr(),
                    );
                }

                // Action animations...
                if self.mem[ch.action()] != ACTION_BONING {
                    // Start a new action if .action isn't what it was before...  Only allow if not petrified...
                    if action != self.mem[ch.action()] && self.mem.get(ch.petrify_timer()) == 0 {
                        // Start a new action...
                        self.mem.set(ch.frame(), self.mem.u16(action_first_frame + self.mem[ch.action()] as u32 * 2));
                        if self.mem.get(ch.frame()) == 65535 {
                            // Action wasn't found...
                            if self.mem[ch.action()] >= ACTION_BASH_LEFT && self.mem[ch.action()] <= ACTION_SLASH_RIGHT
                            {
                                // Tried to do an attack action...  Try a different attack instead...
                                let j = (self.mem[ch.action()] & 1) as u16;
                                if self.mem.u16(action_first_frame + (ACTION_BASH_LEFT as u32 | j as u32) * 2) != 65535
                                {
                                    // Bash action is valid...
                                    self.mem[ch.action()] = ACTION_BASH_LEFT | j as u8;
                                    self.mem.set(
                                        ch.frame(),
                                        self.mem.u16(action_first_frame + self.mem[ch.action()] as u32 * 2),
                                    );
                                } else if self.mem.u16(action_first_frame + (ACTION_THRUST_LEFT as u32 | j as u32) * 2)
                                    != 65535
                                {
                                    // Thrust action is valid...
                                    self.mem[ch.action()] = ACTION_THRUST_LEFT | j as u8;
                                    self.mem.set(
                                        ch.frame(),
                                        self.mem.u16(action_first_frame + self.mem[ch.action()] as u32 * 2),
                                    );
                                } else if self.mem.u16(action_first_frame + (ACTION_SLASH_LEFT as u32 | j as u32) * 2)
                                    != 65535
                                {
                                    // Slash action is valid...
                                    self.mem[ch.action()] = ACTION_SLASH_LEFT | j as u8;
                                    self.mem.set(
                                        ch.frame(),
                                        self.mem.u16(action_first_frame + self.mem[ch.action()] as u32 * 2),
                                    );
                                } else {
                                    // Default to stand or jump action...
                                    if self.mem.u16(action_first_frame + 2) != 65535 {
                                        self.mem[ch.action()] = ACTION_STAND;
                                    } else {
                                        self.mem[ch.action()] = ACTION_JUMP;
                                    }
                                    self.mem.set(
                                        ch.frame(),
                                        self.mem.u16(action_first_frame + self.mem[ch.action()] as u32 * 2),
                                    );
                                }
                            } else {
                                // Default to stand or jump action...
                                if self.mem.u16(action_first_frame + 2) != 65535 {
                                    self.mem[ch.action()] = ACTION_STAND;
                                } else {
                                    self.mem[ch.action()] = ACTION_JUMP;
                                }
                                self.mem.set(
                                    ch.frame(),
                                    self.mem.u16(action_first_frame + self.mem[ch.action()] as u32 * 2),
                                );
                            }
                        }
                    } else {
                        // Increment the frame...  Only if not petrified...
                        if self.mem.get(ch.petrify_timer()) == 0 {
                            self.mem.set(ch.frame(), self.mem.get(ch.frame()) + 1);
                            if next_action != self.mem[ch.action()] {
                                // Done with this action...  Return to the default action...
                                self.mem[ch.action()] = self.mem[ch.default_action()];
                                self.mem.set(
                                    ch.frame(),
                                    self.mem.u16(action_first_frame + self.mem[ch.action()] as u32 * 2),
                                );
                                if self.mem.get(ch.frame()) == 65535 {
                                    // Default to stand or jump action
                                    if self.mem.u16(action_first_frame + 2) != 65535 {
                                        self.mem[ch.action()] = ACTION_STAND;
                                    } else {
                                        self.mem[ch.action()] = ACTION_JUMP;
                                    }
                                    self.mem[ch.default_action()] = self.mem[ch.action()];
                                    self.mem.set(
                                        ch.frame(),
                                        self.mem.u16(action_first_frame + self.mem[ch.action()] as u32 * 2),
                                    );
                                }
                            }
                        }
                    }
                }
                // !!!BAD!!!
                // !!!BAD!!!
                // !!!BAD!!!
                // !!!BAD!!!
                // !!!BAD!!!
                // !!!BAD!!!
                // Wall collision delay timer
                if self.mem[ch.collision_delay()] != 0 {
                    self.mem[ch.collision_delay()] -= 1;
                }

                // Refresh timer
                if self.mem.get(ch.refresh_timer()) > 0 {
                    self.mem.set(ch.refresh_timer(), self.mem.get(ch.refresh_timer()) - 1);
                    if self.mem.get(ch.refresh_timer()) == 0 {
                        // Call the refresh function
                        self.fast_run_script(
                            self.object.main_character_script_start[i as usize],
                            FAST_FUNCTION_REFRESH,
                            ch.ptr(),
                        );
                    }
                }

                // Event timer
                if self.mem.get(ch.event_timer()) > 0 {
                    self.mem.set(ch.event_timer(), self.mem.get(ch.event_timer()) - 1);
                    if self.mem.get(ch.event_timer()) == 0 {
                        // Call the event handler...
                        self.mem[ch.event()] = EVENT_TIMER;
                        self.fast_run_script(
                            self.object.main_character_script_start[i as usize],
                            FAST_FUNCTION_EVENT,
                            ch.ptr(),
                        );
                    }
                }

                // Secondary event timer
                if self.mem.get(ch.second_event_timer()) > 0 {
                    self.mem.set(ch.second_event_timer(), self.mem.get(ch.second_event_timer()) - 1);
                    if self.mem.get(ch.second_event_timer()) == 0 {
                        // Call the event handler...
                        self.mem[ch.event()] = EVENT_SECONDARY_TIMER;
                        self.fast_run_script(
                            self.object.main_character_script_start[i as usize],
                            FAST_FUNCTION_EVENT,
                            ch.ptr(),
                        );
                    }
                }

                // Thirdiary event timer
                if self.mem.get(ch.third_event_timer()) > 0 {
                    self.mem.set(ch.third_event_timer(), self.mem.get(ch.third_event_timer()) - 1);
                    if self.mem.get(ch.third_event_timer()) == 0 {
                        // Call the event handler...
                        self.mem[ch.event()] = EVENT_THIRDIARY_TIMER;
                        self.fast_run_script(
                            self.object.main_character_script_start[i as usize],
                            FAST_FUNCTION_EVENT,
                            ch.ptr(),
                        );
                    }
                }

                // No collision timer
                if self.mem.get(ch.no_collision_timer()) > 0 {
                    self.mem.set(ch.no_collision_timer(), self.mem.get(ch.no_collision_timer()) - 1);
                }

                // Food timer (food of 0 means don't bother with hunger for this character...)
                if self.mem.get(ch.food()) > 0 {
                    self.mem.set(ch.food(), self.mem.get(ch.food()) - 1);

                    // Do hunger damage...
                    if self.mem.get(ch.food()) == 0 {
                        self.mem.set(ch.food(), 3600); // Give 'em a little while 'til we hurt 'em again...

                        if self.mem[ch.hits()] > 0 {
                            // Decrement Hits...  Increment Taps...
                            self.mem[ch.hits()] -= 1;
                            self.mem[ch.hits_tapped()] += 1;

                            // Spawn a damage particle...
                            let child_data = self.obj_spawn(
                                PARTICLE,
                                self.mem.get(ch.x()),
                                self.mem.get(ch.y()),
                                self.mem.get(ch.z()) + (self.mem[ch.height()] as i32 - 1) as f32,
                                self.damage.pnumber_file,
                                MAX_PARTICLE,
                            );
                            if let Some(part) = Particle::from_ptr(child_data) {
                                // Tint the number...
                                self.mem[part.red()] = 255;
                                self.mem[part.green()] = 0;
                                self.mem[part.blue()] = 0;
                                self.mem[part.number_shown()] = 1;
                            }

                            // Call the event function if the hunger killed the character...
                            if self.mem[ch.hits()] == 0 {
                                self.mem[ch.event()] = EVENT_DAMAGED;
                                self.damage.global_attacker = i;
                                self.damage.global_attack_spin = self.mem.get(ch.spin()) + 32768;
                                self.fast_run_script(
                                    self.object.main_character_script_start[i as usize],
                                    FAST_FUNCTION_EVENT,
                                    ch.ptr(),
                                );
                            } else {
                                // Otherwise they get a hunger damaged event...
                                self.mem[ch.event()] = EVENT_HUNGER_DAMAGED;
                                self.fast_run_script(
                                    self.object.main_character_script_start[i as usize],
                                    FAST_FUNCTION_EVENT,
                                    ch.ptr(),
                                );
                            }
                        }
                    }
                }

                // Poison (color) timer
                if self.mem.get(ch.poison_timer()) > 0 {
                    self.mem.set(ch.poison_timer(), self.mem.get(ch.poison_timer()) - 1);

                    // Do poison damage...  Every 256 frames...  About once every 4 seconds...
                    if self.mem.get(ch.poison_timer()) & 255 == 0
                        && self.mem[ch.hits()] > 0
                        && self.mem.get(ch.poison_timer()) > 64
                    {
                        // Decrement Hits...
                        self.mem[ch.hits()] -= 1;

                        // Spawn a damage particle...
                        let child_data = self.obj_spawn(
                            PARTICLE,
                            self.mem.get(ch.x()),
                            self.mem.get(ch.y()),
                            self.mem.get(ch.z()) + (self.mem[ch.height()] as i32 - 1) as f32,
                            self.damage.pnumber_file,
                            MAX_PARTICLE,
                        );
                        if let Some(part) = Particle::from_ptr(child_data) {
                            // Tint the number according to the damage type...
                            self.mem[part.red()] = self.damage.damage_color_rgb[DAMAGE_ACID][0];
                            self.mem[part.green()] = self.damage.damage_color_rgb[DAMAGE_ACID][1];
                            self.mem[part.blue()] = self.damage.damage_color_rgb[DAMAGE_ACID][2];
                            self.mem[part.number_shown()] = 1;
                        }

                        // Call the event function if the poison killed the character...
                        if self.mem[ch.hits()] == 0 {
                            self.mem[ch.event()] = EVENT_DAMAGED;
                            self.damage.global_attacker = self.mem.get(ch.last_hit_by()); // self.lasthit
                            self.damage.global_attack_spin = self.mem.get(ch.spin()) + 32768;
                            self.fast_run_script(
                                self.object.main_character_script_start[i as usize],
                                FAST_FUNCTION_EVENT,
                                ch.ptr(),
                            );
                        }
                    }
                }

                // Petrify (texture) timer
                if self.mem.get(ch.petrify_timer()) > 0 {
                    // Character is petrified...
                    self.mem.set(ch.petrify_timer(), self.mem.get(ch.petrify_timer()) - 1);

                    // Stop movement...
                    self.mem.set(ch.velocity_x(), 0.0);
                    self.mem.set(ch.velocity_y(), 0.0);
                } else {
                    // Character is not petrified...
                    // Increase the combo timer...
                    self.mem[ch.combo_timer()] += 1;
                    // Decrease the combo counter (number of times character has been hit) if the combo timer is high enough...
                    if self.mem[ch.combo_timer()] > 120 {
                        if self.mem[ch.combo()] > 0 {
                            self.mem[ch.combo()] -= 1;
                        }
                        self.mem[ch.combo_timer()] = 60;
                    }
                }

                // Petrify events...
                if self.mem[ch.more_flags()] & MORE_FLAG_PETRIFY_ON != 0 {
                    // Character was petrified last frame...
                    if self.mem.get(ch.petrify_timer()) == 0 {
                        // Character is no longer petrified...
                        self.mem[ch.event()] = EVENT_UNPETRIFIED;
                        self.fast_run_script(
                            self.object.main_character_script_start[i as usize],
                            FAST_FUNCTION_EVENT,
                            ch.ptr(),
                        );
                    }
                } else {
                    // Character wasn't petrified last frame...
                    if self.mem.get(ch.petrify_timer()) > 0 {
                        // Character is now petrified...
                        self.mem[ch.event()] = EVENT_PETRIFIED;
                        self.fast_run_script(
                            self.object.main_character_script_start[i as usize],
                            FAST_FUNCTION_EVENT,
                            ch.ptr(),
                        );
                    }
                }

                // Remember whether we're petrified or not for next frame...
                self.mem[ch.more_flags()] = if self.mem.get(ch.petrify_timer()) > 0 {
                    self.mem[ch.more_flags()] | MORE_FLAG_PETRIFY_ON
                } else {
                    self.mem[ch.more_flags()] & (255 - MORE_FLAG_PETRIFY_ON)
                };

                // Damage (color) timer
                if self.mem.get(ch.damage_timer()) > 0 {
                    self.mem.set(ch.damage_timer(), self.mem.get(ch.damage_timer()) - 1);
                }

                // Invincibility timer
                if self.mem.get(ch.invincible_timer()) > 0 {
                    self.mem.set(ch.invincible_timer(), self.mem.get(ch.invincible_timer()) - 1);
                }

                // Reload left timer (doubles as a reload timer for special 1)
                if self.mem.get(ch.reload_left_timer()) > 0 {
                    self.mem.set(ch.reload_left_timer(), self.mem.get(ch.reload_left_timer()) - 1);
                }

                // Reload right timer (doubles as a reload timer for special 2)
                if self.mem.get(ch.reload_right_timer()) > 0 {
                    self.mem.set(ch.reload_right_timer(), self.mem.get(ch.reload_right_timer()) - 1);
                }

                // AI timer
                if self.mem.get(ch.ai_timer()) > 0 {
                    self.mem.set(ch.ai_timer(), self.mem.get(ch.ai_timer()) - 1);
                    if self.mem.get(ch.ai_timer()) == 0 {
                        // Call the player function...
                        self.fast_run_script(
                            self.object.main_character_script_start[i as usize],
                            FAST_FUNCTION_AISCRIPT,
                            ch.ptr(),
                        );
                    }
                }
            }
        }
    }

    /// This function resets the bone frame list for each character to NULL...
    pub fn character_bone_frame_clear(&mut self) {
        for i in 0..MAX_CHARACTER {
            self.character.temp_character_bone_frame[i as usize] = NULL;
        }
    }

    /// This function generates world bone frame data for all the characters in the room.
    /// The bone frame data is stored in mainbuffer, and is used to generate vertex
    /// coordinates for object models.  Bone frames should be generated every game cycle...
    pub fn character_bone_frame_all(&mut self) {
        let mut place_to_stick_bone_frame = self.common.mainbuffer;
        // Handle unmounted characters in first pass...
        for i in 0..MAX_CHARACTER {
            self.character.temp_character_bone_frame[i as usize] = NULL;
            if self.object.main_character_on[i as usize] != 0 {
                let ch = Character::nth(i as u32);
                let model_data = ch.base_model().ptr();
                if self.model_slot_get_ptr(model_data) != NULL {
                    let mount = self.mem.get(ch.mount());
                    if mount >= MAX_CHARACTER || self.object.main_character_on[mount as usize] == 0 {
                        // We're a normal, unmounted character...
                        // Copy the position matrix from the character's data...
                        self.mem.set_f32(SCRIPT_MATRIX, self.mem.get(ch.side_x()));
                        self.mem.set_f32(SCRIPT_MATRIX + 4, self.mem.get(ch.side_y()));
                        self.mem.set_f32(SCRIPT_MATRIX + 8, self.mem.get(ch.side_z()));
                        self.mem.set_f32(SCRIPT_MATRIX + 12, self.mem.get(ch.front_x()));
                        self.mem.set_f32(SCRIPT_MATRIX + 16, self.mem.get(ch.front_y()));
                        self.mem.set_f32(SCRIPT_MATRIX + 20, self.mem.get(ch.front_z()));
                        self.mem.set_f32(SCRIPT_MATRIX + 24, self.mem.get(ch.up_x()));
                        self.mem.set_f32(SCRIPT_MATRIX + 28, self.mem.get(ch.up_y()));
                        self.mem.set_f32(SCRIPT_MATRIX + 32, self.mem.get(ch.up_z()));
                        self.mem.set_f32(SCRIPT_MATRIX + 36, self.mem.get(ch.x()));
                        self.mem.set_f32(SCRIPT_MATRIX + 40, self.mem.get(ch.y()));
                        self.mem.set_f32(SCRIPT_MATRIX + 44, self.mem.get(ch.z()) + CHARACTER_Z_FLOAT);

                        // Generate the bone frame data...
                        let frame = self.mem.get(ch.frame());
                        self.character.temp_character_bone_frame[i as usize] = place_to_stick_bone_frame;
                        place_to_stick_bone_frame = self.render_generate_model_world_data(
                            self.model_slot_get_ptr(model_data),
                            frame,
                            SCRIPT_MATRIX,
                            place_to_stick_bone_frame,
                        );
                    }
                }
            }
        }
        let mut bone: u8 = 0;
        // Handle mounted characters in second pass...
        for i in 0..MAX_CHARACTER {
            if self.object.main_character_on[i as usize] != 0 {
                let ch = Character::nth(i as u32);
                let model_data = ch.base_model().ptr();
                if self.model_slot_get_ptr(model_data) != NULL {
                    let mut mount_ch = None;
                    let mount = self.mem.get(ch.mount());
                    if mount < MAX_CHARACTER {
                        if self.object.main_character_on[mount as usize] != 0 {
                            mount_ch = Some(Character::nth(mount as u32));
                        }
                        bone = self.mem[ch.bone()]; // Should've been set when we first mounted other character...
                    }
                    if let Some(mount_ch) = mount_ch {
                        // We're a mounted character...
                        // Generate the position matrix from the mount's saddle bone...
                        self.script_matrix_good_bone(
                            bone,
                            self.character.temp_character_bone_frame[mount as usize],
                            mount_ch,
                        );

                        // Set the character's position based on the saddle matrix...
                        self.mem.set(ch.x(), self.mem.f32(SCRIPT_MATRIX + 36));
                        self.mem.set(ch.y(), self.mem.f32(SCRIPT_MATRIX + 40));
                        self.mem.set(ch.z(), self.mem.f32(SCRIPT_MATRIX + 44));
                        self.mem.set(ch.spin(), self.mem.get(mount_ch.spin()));

                        // Update the character's matrix...
                        self.mem.set(ch.side_x(), self.mem.f32(SCRIPT_MATRIX));
                        self.mem.set(ch.side_y(), self.mem.f32(SCRIPT_MATRIX + 4));
                        self.mem.set(ch.side_z(), self.mem.f32(SCRIPT_MATRIX + 8));
                        self.mem.set(ch.front_x(), self.mem.f32(SCRIPT_MATRIX + 12));
                        self.mem.set(ch.front_y(), self.mem.f32(SCRIPT_MATRIX + 16));
                        self.mem.set(ch.front_z(), self.mem.f32(SCRIPT_MATRIX + 20));
                        self.mem.set(ch.up_x(), self.mem.f32(SCRIPT_MATRIX + 24));
                        self.mem.set(ch.up_y(), self.mem.f32(SCRIPT_MATRIX + 28));
                        self.mem.set(ch.up_z(), self.mem.f32(SCRIPT_MATRIX + 32));

                        // Generate the bone frame data...
                        let frame = self.mem.get(ch.frame());
                        self.character.temp_character_bone_frame[i as usize] = place_to_stick_bone_frame;
                        place_to_stick_bone_frame = self.render_generate_model_world_data(
                            self.model_slot_get_ptr(model_data),
                            frame,
                            SCRIPT_MATRIX,
                            place_to_stick_bone_frame,
                        );
                    }
                }
            }
        }
    }

    /// This function stores button press information (for players or AI's) in a character's
    /// data block...  Character's ButtonEvent() script should be called at a later point to
    /// actually use items and set actions and stuff...
    pub fn character_button_function(&mut self, character: u16, mut code: u8, mut button: u8, axis: u8) {
        if character < MAX_CHARACTER {
            let ch = Character::nth(character as u32);
            button &= 3;
            code &= 3;
            match code {
                BUTTON_PRESS => {
                    self.mem[ch.button_flags()] |= (1 << button) as u8;
                    self.mem[ch.button_axis()] = axis | (16 << button) as u8 | self.mem[ch.button_axis()] & 240;
                    self.mem[ch.button_timer(button as u32)] = 1; // Release right away...
                }
                BUTTON_UNPRESS => {
                    self.mem[ch.button_flags()] |= (16 << button) as u8;
                    self.mem[ch.button_axis()] = axis | self.mem[ch.button_axis()] & (255 - (16 << button) as u8);
                }
                BUTTON_PRESS_AND_HOLD => {
                    // Axis parameter is really time to hold...  0 means until unpressed...
                    self.mem[ch.button_flags()] |= (1 << button) as u8;
                    self.mem[ch.button_axis()] = (16 << button) as u8 | self.mem[ch.button_axis()] & 240;
                    self.mem[ch.button_timer(button as u32)] = axis; // Really duration...
                }
                BUTTON_HANDLED => {
                    self.engine.global_button_handled = true;
                }
                _ => {}
            }
        }
    }

    /// This function updates the characters controlled by the local players, so that
    /// their gotoxy's & stuff are set correctly...
    pub fn character_local_player_control(&mut self) {
        for i in 0..MAX_LOCAL_PLAYER as u16 {
            let character = self.mem.u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2);
            if character < MAX_CHARACTER {
                if self.object.main_character_on[character as usize] != 0 {
                    let ch = Character::nth(character as u32);
                    if self.input.player_device_controls_active[i as usize] != 0 {
                        // Generate gotoxy, based on camera rotation...  Map_side_xy shouldn't have gotten corrupted
                        // by window cameras...
                        let mut x = self.mem.get(ch.x());
                        let mut y = self.mem.get(ch.y());
                        x += (self.input.player_device_xy[i as usize][X] * self.display.map_side_xy[X]
                            - self.input.player_device_xy[i as usize][Y] * self.display.map_side_xy[Y])
                            * 10.0;
                        y += (self.input.player_device_xy[i as usize][X] * self.display.map_side_xy[Y]
                            + self.input.player_device_xy[i as usize][Y] * self.display.map_side_xy[X])
                            * 10.0;
                        self.mem.set(ch.goto_x(), x);
                        self.mem.set(ch.goto_y(), y);

                        // Turn off the AI timer...
                        self.mem.set(ch.ai_timer(), 0);

                        // Transfer player button presses into character data...
                        let mut axis = ((self.input.player_device_xy[i as usize][Y] < -0.10) as u8) << 3; // 8 = Up
                        axis |= ((self.input.player_device_xy[i as usize][Y] > 0.10) as u8) << 2; // 4 = Down
                        axis |= ((self.input.player_device_xy[i as usize][X] < -0.10) as u8) << 1; // 2 = Left
                        axis |= (self.input.player_device_xy[i as usize][X] > 0.10) as u8; // 1 = Right
                        for button in 0..4u8 {
                            if self.input.player_device_button_pressed[i as usize][button as usize] {
                                self.character_button_function(character, BUTTON_PRESS, button, axis);
                                self.input.player_device_button_pressed[i as usize][button as usize] = false;
                                self.mem[ch.button_timer(button as u32)] = 0;
                                // Make it not release right away...
                            }
                            if self.input.player_device_button_unpressed[i as usize][button as usize] {
                                self.character_button_function(character, BUTTON_UNPRESS, button, axis);
                                self.input.player_device_button_unpressed[i as usize][button as usize] = false;
                                self.input.player_device_button_pressed[i as usize][button as usize] = false;
                            }
                        }
                        self.mem[ch.button_axis()] = self.mem[ch.button_axis()] & 240 | axis & 15;
                        // Make sure baxis is always set for players...
                    } else {
                        // Stop the character from moving...
                        let x = self.mem.get(ch.x());
                        let y = self.mem.get(ch.y());
                        self.mem.set(ch.goto_x(), x);
                        self.mem.set(ch.goto_y(), y);

                        // Turn off the AI timer...
                        self.mem.set(ch.ai_timer(), 0);

                        // Don't allow button presses just yet...
                        for button in 0..4u8 {
                            self.input.player_device_button_unpressed[i as usize][button as usize] = false;
                            self.input.player_device_button_pressed[i as usize][button as usize] = false;
                        }
                    }
                } else {
                    // Character is defeated...
                    for button in 0..4u8 {
                        self.input.player_device_button_unpressed[i as usize][button as usize] = false;
                        self.input.player_device_button_pressed[i as usize][button as usize] = false;
                    }
                }
            }
        }
    }

    /// Calls the Refresh() script for each of a character's 4 items (weapons & actions)...
    pub fn character_refresh_items_all(&mut self) {
        for i in 0..MAX_CHARACTER {
            if self.object.main_character_on[i as usize] != 0 {
                // Call the refresh function for each of the character's four weapons/specials...
                let ch = Character::nth(i as u32);

                // Only allow if not petrified and not mounted and not in deep water...
                if self.mem.get(ch.petrify_timer()) == 0
                    && self.mem.get(ch.mount()) >= MAX_CHARACTER
                    && (self.mem.get(ch.z()) > self.room.room_water_level
                        || self.room.room_water_type != WATER_TYPE_WATER
                        || (self.mem.get(ch.z()) + self.mem[ch.height()] as f32 * 0.50 > self.room.room_water_level
                            && self.mem.get(ch.flags()) & CHAR_ON_GROUND != 0))
                {
                    for slot in 0..4u8 {
                        let item_type = self.mem[ch.weapon(slot as u32)] as u16;
                        let item_script = self.item.item_type_script[item_type as usize];
                        if item_script != NULL {
                            // Call the refresh function...  Used to make flame effects & stuff on weapons...
                            self.item.global_item_index = item_type;
                            self.item.global_item_bone_name = slot + 1;
                            self.fast_run_script(item_script, FAST_FUNCTION_REFRESH, ch.ptr());
                        }
                    }
                }
            }
        }
    }
}

// ---- what the scripts ask for

impl Game {
    /// Knocks the rider off its mount...  The current character is one of them.
    pub fn dismount(&mut self) {
        // Make sure we're dealin' with a character...
        let Some(ch) = self.current_character() else { return };

        // Figger if mount is kickin' rider off, or if rider is jumpin' off...
        let mut rider = self.mem.get(ch.rider());
        let mut mount = ch.number();
        if rider >= MAX_CHARACTER {
            // Self.rider is invalid, so current char must be the rider jumpin' off the mount...
            (rider, mount) = (mount, self.mem.get(ch.mount()));
        }
        if [rider, mount].iter().any(|i| *i >= MAX_CHARACTER || self.object.main_character_on[*i as usize] == 0) {
            return;
        }

        for number in [rider, mount] {
            let ch = Character::nth(number as u32);
            self.mem[ch.event()] = EVENT_DISMOUNTED;
            let script = self.object.main_character_script_start[number as usize];
            self.run_script_function(script, FAST_FUNCTION_EVENT, ch.ptr());
        }
        let (rider, mount) = (Character::nth(rider as u32), Character::nth(mount as u32));
        for ch in [rider, mount] {
            self.mem.set(ch.rider(), 65535);
            self.mem.set(ch.mount(), 65535);
        }

        // Set actions & velocities for rider...
        self.mem[rider.action()] = ACTION_JUMP_BEGIN;
        self.mem[rider.default_action()] = ACTION_JUMP;
        let flags = self.mem.get(rider.flags());
        if flags & CHAR_IN_WATER != 0 {
            // Rider is in water, so make sure we don't get stuck unable to dismount...
            self.mem.set(rider.no_collision_timer(), 30);
        }
        // Make sure rider isn't flag'd to stand on platform (in case mount is also a platform)
        self.mem.set(rider.flags(), (flags | CHAR_FALL_ON) & !CHAR_ON_PLATFORM);
        self.mem.set(rider.velocity_x(), 0.0);
        self.mem.set(rider.velocity_y(), 0.0);
        self.mem.set(rider.velocity_z(), 0.65);
    }
}
