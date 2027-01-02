// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::prelude::*;

/// The kind of `CDOOR.SRC` that is only a hole in the wall.
const OPEN_DOOR: u8 = 0;
/// How far characters go into an open door before they leave the room.  Counted from their front.
pub const WAY_OUT: f32 = 6.0;
pub const MAX_SHADOW_DISTANCE: f32 = 20.0;
pub const BUTTON_PRESS: u8 = 0;
pub const BUTTON_UNPRESS: u8 = 1;
pub const BUTTON_PRESS_AND_HOLD: u8 = 2;
pub const BUTTON_HANDLED: u8 = 3;

fn mouse_weapon_family(family: u16) -> bool {
    // Regional weapons use these same registry families; thrown weapons
    // have separate native families and guns stand separately.
    matches!(family, 8 | 33 | 48..=63 | 136..=231 | 256 | 264 | 272 | 280 | 288 | 296 | 304)
}

fn mouse_weapon_heading([x, y]: [f32; 2]) -> Option<u16> {
    if !x.is_finite() || !y.is_finite() || x.hypot(y) < 0.25 {
        return None;
    }
    Some((atan2(y, x) * (65535.0 / (2.0 * PI))) as i32 as u16)
}

pub struct CharacterState {
    pub num_onscreen_joint: u16,
    pub onscreen_joint_character: u16,
    pub onscreen_joint_character_data: Character,
    pub temp_character_bone_frame: [Ptr; 128],
    pub temp_character_bone_number: [u8; 8],
    pub temp_character_frame_event: u8,
    pub grimoire_lift: [u8; 128],
    pub character_collision_list: [u16; 128],
    pub character_door_collision_list: [u16; 128],
    pub action_can_turn: [bool; 128],
    pub character_draw_on_pass: [u8; 128],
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
            grimoire_lift: [0; 128],
            character_collision_list: [0; 128],
            character_door_collision_list: [0; 128],
            action_can_turn: [false; 128],
            character_draw_on_pass: [0; 128],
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
        // Native Forest apertures (including their lateral lanes) need the
        // same early open-door trigger already used by the city/Tower.
        // The generic six-foot threshold can miss near the sides of the
        // circular 7ft CDOOR trigger. Closed/locked doors still take the
        // unmodified event and blocking path below; CDOOR validates graph.
        let way_out = if self.wizard_tower_current() || self.room.forest.as_ref().is_some_and(|f|!f.is_city()) {
            2.5
        } else {
            self.room.forest.as_ref().map_or(WAY_OUT, |forest| forest.way_out())
        };
        let mut check: u16 = 0;
        while check < MAX_CHARACTER {
            let check_ch = Character::nth(check as u32);
            if self.object.main_character_on[check as usize] != 0
                && self.mem[check_ch.more_flags()] & MORE_FLAG_DOOR != 0
            {
                // The check character is an open/closed door, and we need to make sure no character passes it...
                // Open doors stop characters from going through 'em if the character is too high up (like a
                // dragon flying through the wall above the door)...
                // Castle Town's authored black opening is on the rear arch, after the stone
                // tunnel. Test the same plane the renderer draws (not the legacy CDOOR origin) while
                // retaining the native CDOOR event, destination and arrival positions.
                let castle_portal = self.castle_open_portal(check_ch);
                let doorway = castle_portal.map_or(
                    [self.mem.get(check_ch.x()), self.mem.get(check_ch.y())],
                    |portal| std::array::from_fn(|i| (portal.opening[0][i] + portal.opening[1][i]) * 0.5),
                );
                let mut j: u16 = 0;
                while j < self.character.num_character_door_collision_list {
                    let character = self.character.character_door_collision_list[j as usize];
                    let ch = Character::nth(character as u32);
                    let mut collide_distance = self.mem.get(ch.box_size()) + self.mem.get(check_ch.box_size());

                    // Do a circular collision check...
                    let disx = self.mem.get(ch.x()) - doorway[0];
                    let disy = self.mem.get(ch.y()) - doorway[1];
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
                            // On Castle's rear open arch the character's center crosses the
                            // drawn black plane when distance == box_size + 0.5. All
                            // other doors, including a still-closed arena shutter, keep
                            // the unmodified native threshold.
                            let exit_depth = if castle_portal.is_some() { self.mem.get(ch.box_size()) + 0.5 } else { way_out };
                            if self.mem[check_ch.default_action()] != ACTION_KNOCK_OUT
                                || clearance < 0.0
                                || distance > exit_depth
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
                            let old_hits = (self.mem[ch.hits()], self.mem[check_ch.hits()]);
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

                            // Existing bump scripts have priority. Do not add another hit
                            // on a collision where an authored attack already hurt someone.
                            if !self.render.global_bump_abort
                                && old_hits == (self.mem[ch.hits()], self.mem[check_ch.hits()])
                            {
                                self.hostile_body_contact(ch, check_ch);
                                self.hostile_body_contact(check_ch, ch);
                            }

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

    /// Siege residents and its reward chests are deliberately completely hidden.
    /// Other invisible creatures keep the existing contact-shadow behavior.
    pub(super) fn hidden_siege_shadow(&self, ch: Character) -> bool {
        let name = self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + ch.number() as u32 * 8, 8);
        (name == b"CDWCHST\0" && self.mem[ch.equip_colors(1)] != 0)
            || (self.mem[ch.alpha()] == 0 && matches!(name, b"CDWFTOWN" | b"CDWLIFT\0"))
    }
    /// A native Desert container gets a small contact shadow, not extruded volume geometry.
    pub(crate) fn desert_item_contact_shadow(&self, ch: Character) -> bool {
        if !self.room.desert_backdrop {
            return false;
        }
        matches!(
            self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + ch.number() as u32 * 8, 8),
            b"CDSCRAT\0" | b"CDSCLAY\0" | b"CDSURN\0\0" | b"CDSCHEST"
        )
    }

    /// This function draws all of the character's shadows
    pub fn character_shadow_draw_all(&mut self) {
        self.character_contact_shadows(false);
    }

    pub(crate) fn character_shadow_draw_desert_items(&mut self) {
        self.character_contact_shadows(true);
    }

    fn character_contact_shadows(&mut self, only_desert_items: bool) {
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
                if self.hidden_siege_shadow(ch) {
                    continue;
                }
                let desert_item = self.desert_item_contact_shadow(ch);
                if only_desert_items && !desert_item {
                    continue;
                }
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
                    if desert_item {
                        self.desert_item_shadow(ch, alpha, scale, z);
                    } else {
                        self.render_rdy_character_shadow(self.model_slot_get_ptr(model_data), ch, alpha, scale, z);
                    }
                }
            }
        }

        display_zbuffer_write_on();
        display_cull_on();
    }

    /// Uses SoulFu's original circular alpha texture and a footprint that stays
    /// near the object. Subdivide on uneven ground rather than stretch a quad.
    fn desert_item_shadow(&mut self, ch: Character, alpha: u8, scale: f32, z: f32) {
        if self.render.shadow_texture[0] == 0 || alpha == 0 {
            return;
        }
        let x = self.mem.get(ch.x());
        let y = self.mem.get(ch.y());
        let radius = self.mem.get(ch.box_size()).clamp(0.45, 2.2) * 1.15 * scale;
        let alpha = (alpha as u32 * self.mem[ch.alpha()] as u32 * 170 / (255 * 255)) as u8;
        self.mem[SHADOW_COLOR + 3] = alpha;
        self.display_color_alpha(SHADOW_COLOR);
        display_pick_texture(self.render.shadow_texture[0]);
        use crate::graphics::gl;
        gl::begin(gl::QUADS);
        for row in 0..4 {
            for col in 0..4 {
                for (u, v) in [(col, row), (col + 1, row), (col + 1, row + 1), (col, row + 1)] {
                    let u = u as f32 / 4.0;
                    let v = v as f32 / 4.0;
                    let dx = (u * 2.0 - 1.0) * radius;
                    let dy = (v * 2.0 - 1.0) * radius;
                    let floor = self.room_heightmap_height(self.common.roombuffer, x + dx, y + dy);
                    // For an elevated prop the actual support is not the SRF heightmap.
                    let height = if (floor - z).abs() < 0.45 { floor } else { z };
                    gl::tex_coord2f(u, v);
                    gl::vertex3f(x + dx, y + dy, height + 0.10);
                }
            }
        }
        gl::end();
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
                if self.mem[ch.alpha()] == 0 {
                    // Nobody can see it, and that includes the outlines...
                    self.character.character_draw_on_pass[i as usize] = 255;
                }
            }
        }
    }

    /// This function draws all of the characters...  After_water should be TRUE if the
    /// function is called after drawing water (called twice now)...
    pub fn character_draw_all(&mut self, after_water: bool, draw_only_doors: bool) {
        let stack = self.mem.enter();
        let tex_block = self.mem.alloca(20); // [Ptr; 5]
        let druid_pose_buffer = self.mem.alloca(super::druid_transition::POSE_BYTES);
        let druid_wind_buffer = self.mem.alloca(super::druid_transition::WIND_BYTES);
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
                    if self.castle_draw_open_portal(ch) {
                        continue;
                    }
                    let shut = self.sdf_find_filetype("SHUTDOOR", SDF_FILE_IS_RDY);
                    let quest_shutter = self.room.desert_passages
                        && self.mem[ch.default_action()] != ACTION_KNOCK_OUT
                        && shut != NULL
                        && self.model_slot_get_ptr(ch.base_model().ptr()) == self.sdf_index_get_data(shut);
                    let wizard_portal = if self.room.wizard_approach_portals
                        && self.mem[ch.equip_colors(0)] >> 6 == OPEN_DOOR
                    {
                        let open = self.sdf_find_filetype("OPENDOOR", SDF_FILE_IS_RDY);
                        open != NULL && self.model_slot_get_ptr(ch.base_model().ptr()) == self.sdf_index_get_data(open)
                    } else {
                        false
                    };
                    let abyss_open_portal = self.room.wizard_abyss_portal
                        && self.mem[ch.default_action()] == ACTION_KNOCK_OUT
                        && self.mem.get(ch.frame()) == 28
                        && shut != NULL
                        && self.model_slot_get_ptr(ch.base_model().ptr()) == self.sdf_index_get_data(shut);
                    if wizard_portal
                        || abyss_open_portal
                        || (self.room.forest.is_some() || self.room.desert_passages)
                            && self.mem[ch.equip_colors(0)] >> 6 == OPEN_DOOR
                            && !quest_shutter
                    {
                        // The gate is a part of the room...
                        continue;
                    }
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
                        let alpha = self.shape_visible_alpha(ch);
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

                            let logical_bones = self.character.temp_character_bone_frame[i as usize];
                            let transition = if draw_only_doors {
                                None
                            } else {
                                self.druid_transition_draw_pose(ch, druid_pose_buffer)
                            };
                            let draw_bones = if transition.is_some() { druid_pose_buffer } else { logical_bones };
                            let old_light = self.render.global_render_light_color_rgb;
                            if let Some(route) = transition {
                                let visible = self.render_druid_logical_visibility(
                                    self.model_slot_get_ptr(model_data),
                                    frame,
                                    logical_bones,
                                );
                                self.character.onscreen_joint_active = false;
                                if visible {
                                    self.render.global_render_light_color_rgb = route.tinted(old_light);
                                    self.model_slot_resolve_textures(model_data, tex_block);
                                    self.render_rdy(
                                        self.model_slot_get_ptr(model_data),
                                        frame,
                                        WIN_3D_MODEL,
                                        tex_block,
                                        alpha,
                                        draw_bones,
                                        petrify,
                                        eye_frame,
                                    );
                                }
                                self.character.onscreen_joint_active = visible;
                            } else {
                                self.model_slot_resolve_textures(model_data, tex_block);
                                self.render_rdy(
                                    self.model_slot_get_ptr(model_data),
                                    frame,
                                    WIN_3D_MODEL,
                                    tex_block,
                                    alpha,
                                    draw_bones,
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
                                            draw_bones,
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
                                        draw_bones,
                                        petrify,
                                        eye_frame,
                                    );
                                }
                                model_data -= 24;

                                // Draw the animated eyes...
                                frame = self.mem.get(ch.eye_frame());
                                if self.model_slot_get_ptr(model_data) != NULL {
                                    self.model_slot_resolve_textures(model_data, tex_block);
                                    let original = self.model_slot_get_ptr(model_data);
                                    let model = self.avatar_eye_model(original, self.mem.u32(tex_block + 16), frame);
                                    self.render_rdy(
                                        model.unwrap_or(original),
                                        if model.is_some() { 0 } else { frame },
                                        WIN_3D_MODEL,
                                        tex_block,
                                        alpha,
                                        draw_bones,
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
                                        && !self.hubbin_hand_hidden(ch,u32::from(j))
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
                                            draw_bones,
                                            ch,
                                        );
                                        frame = self.grimoire_render_pose(ch, j, frame);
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

                                self.render.global_render_light_color_rgb = old_light;
                                if let Some(route) = transition {
                                    self.druid_transition_draw_effect(ch, route, druid_wind_buffer, tex_block);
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
        self.sync_gurmmeroff_parts();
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
        self.centipedes_bend();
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

    /// The local player who plays a character.
    pub fn character_player(&self, character: i32) -> Option<usize> {
        (0..MAX_LOCAL_PLAYER as usize)
            .find(|player| self.mem.u16(LOCAL_PLAYER_CHARACTER + *player as u32 * 2) as i32 == character)
    }

    /// Reset native pending input without executing Unpressed functions such as
    /// spell confirmation, command dispatch, short thrust or crafting.
    pub(crate) fn cancel_mouse_gesture(&mut self, ch: Character, held: [bool; 4]) {
        self.arcane_cancel_mouse_gesture(ch);
        self.hubbin.cancel_hold(ch.number());
        if self.mem[ch.class()]==7 && self.wheel_get(ch.number() as i32,0)==3 {self.wheel_set(ch.number() as i32,0,0);}
        let enchant = (OTHER_FLAG_ENCHANT_CENTER | OTHER_FLAG_ENCHANT_MOVED) as u8;
        if self.mem[ch.other_flags()] & enchant != 0 {
            self.mem[ch.other_flags()] &= !enchant;
            self.mem[ch.last_waypoint()] = 128;
            self.mem[ch.next_waypoint()] = 128;
            self.mem.set(ch.target(), MAX_CHARACTER);
        }
        self.mem[ch.button_flags()] = 0;
        self.mem[ch.button_axis()] = 0;
        for button in 0..4u32 {
            self.mem[ch.button_timer(button)] = 0;
        }
        // An already-launched throw is gameplay, not UI. Clear only the
        // pre-throw hold counter so Refresh cannot launch it after focus loss.
        for hand in 0..2 {
            if (1..30).contains(&self.mem[ch.throw_state(hand)]) {
                self.mem[ch.throw_state(hand)] = 0;
            }
        }
        // Release a held shield without calling a general item callback.
        if matches!(self.mem[ch.action()] as usize, ACTION_BLOCK | ACTION_BLOCK_BEGIN) {
            self.mem[ch.action()] = ACTION_BLOCK_END as u8;
            self.mem[ch.default_action()] = ACTION_STAND;
            self.mem[ch.enchant_flags()] &= !ENCHANT_FLAG_MIRROR_DEFLECT;
        }
        // Talk's release normally sends a command. End its animation instead.
        if self.mem[ch.action()] as usize == ACTION_SPECIAL_4
            && (0..4).any(|slot| held[slot] && self.mem.item(ch.weapon(slot as u32)) == 2)
        {
            self.mem[ch.default_action()] = ACTION_STAND;
        }
        if self.mem[ch.enchant_flags()] & ENCHANT_FLAG_LEVITATE != 0
            && (0..4).any(|slot| held[slot] && self.mem.item(ch.weapon(slot as u32)) == 1)
        {
            let flags = self.mem.get(ch.flags());
            self.mem.set(ch.flags(), (flags & !CHAR_HOVER_ON) | CHAR_GRAVITY_ON);
        }
        self.mem.set(ch.goto(), [self.mem.get(ch.x()), self.mem.get(ch.y())]);
    }

    /// Face the pointer for a new physical weapon action only. Normal movement
    /// and non-weapon abilities continue to use their existing inputs.
    fn face_mouse_weapon(&mut self, player: usize, ch: Character, button: u8) {
        if !self.effective_mouse_profile(player) || !self.character_is_free(ch)
            || self.arcane_get(ch.number() as i32, 5) != 0
            || self.arcane_target_active(ch)
        {
            return;
        }
        let item = self.mem.item(ch.weapon(u32::from(button)));
        let family = self.item.types.family(i32::from(item));
        if !mouse_weapon_family(family) {
            return;
        }
        let Some([x, y]) = self.mouse_floor_target(player) else { return };
        let offset = [x - self.mem.get(ch.x()), y - self.mem.get(ch.y())];
        let Some(spin) = mouse_weapon_heading(offset) else { return };
        self.mem.set(ch.spin(), spin);
        // The item Event runs before character_make_matrix. Update its
        // existing basis now, without advancing the native flatness animation.
        let width = (255 - self.mem[ch.flatness()]) as f32 * ONE_OVER_512 + 1.0;
        let angle = (spin >> 4) as usize;
        let sine = self.common.sine_table[angle] * width;
        let cosine = self.common.cosine_table[angle] * width;
        self.mem.set(ch.side(), [sine, -cosine, 0.0]);
        self.mem.set(ch.front(), [cosine, sine, 0.0]);
    }

    /// This function updates the characters controlled by the local players, so that
    /// their gotoxy's & stuff are set correctly...
    pub fn character_local_player_control(&mut self) {
        for i in 0..MAX_LOCAL_PLAYER as u16 {
            let remote = self.network_remote_control(i as usize);
            if remote == Some(false) { continue; }
            let character = self.mem.u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2);
            if character < MAX_CHARACTER {
                if self.object.main_character_on[character as usize] != 0 {
                    let ch = Character::nth(character as u32);
                    self.arcane_controls(i as usize, ch);
                    if (remote == Some(true) || self.input.player_device_controls_active[i as usize] != 0) && !self.menu.is_busy(i as usize) {
                        // Somebody who points a wheel or aims doesn't walk...
                        let is_busy = self.wheel_update(i as usize, ch)
                            | self.aim_update(i as usize, ch)
                            | self.tame_player(i as usize, ch)
                            | self.shape_player(i as usize, ch);
                        self.arcane_bind(i as usize, ch);
                        let direction = if is_busy { [0.0; 2] } else { self.input.player_device_xy[i as usize] };

                        // Generate gotoxy, based on camera rotation...  Map_side_xy shouldn't have gotten corrupted
                        // by window cameras...
                        let side = if remote == Some(true) { [1.0, 0.0] } else { self.player_side(i as usize) };
                        let mut x = self.mem.get(ch.x());
                        let mut y = self.mem.get(ch.y());
                        x += (direction[X] * side[X] - direction[Y] * side[Y]) * 10.0;
                        y += (direction[X] * side[Y] + direction[Y] * side[X]) * 10.0;
                        self.mem.set(ch.goto_x(), x);
                        self.mem.set(ch.goto_y(), y);

                        // Turn off the AI timer...
                        self.mem.set(ch.ai_timer(), 0);

                        // Transfer player button presses into character data...
                        let mut axis = ((direction[Y] < -0.10) as u8) << 3; // 8 = Up
                        axis |= ((direction[Y] > 0.10) as u8) << 2; // 4 = Down
                        axis |= ((direction[X] < -0.10) as u8) << 1; // 2 = Left
                        axis |= (direction[X] > 0.10) as u8; // 1 = Right
                        for button in 0..4u8 {
                            if self.input.player_device_button_pressed[i as usize][button as usize] {
                                if !is_busy {
                                    self.face_mouse_weapon(i as usize, ch, button);
                                }
                                self.character_button_function(character, BUTTON_PRESS, button, axis);
                                self.input.player_device_button_pressed[i as usize][button as usize] = false;
                                self.input.player_character_holds[i as usize][button as usize] = true;
                                self.mem[ch.button_timer(button as u32)] = 0;
                                // Make it not release right away...
                            }
                            if self.input.player_device_button_unpressed[i as usize][button as usize] {
                                if std::mem::take(&mut self.input.player_character_holds[i as usize][button as usize]) {
                                    self.character_button_function(character, BUTTON_UNPRESS, button, axis);
                                }
                                self.input.player_device_button_unpressed[i as usize][button as usize] = false;
                                self.input.player_device_button_pressed[i as usize][button as usize] = false;
                            }
                        }
                        self.mem[ch.button_axis()] = self.mem[ch.button_axis()] & 240 | axis & 15;
                        // Make sure baxis is always set for players...
                    } else {
                        self.wheel_close(i as usize);
                        self.aim_close(i as usize);

                        // Stop the character from moving...
                        let x = self.mem.get(ch.x());
                        let y = self.mem.get(ch.y());
                        self.mem.set(ch.goto_x(), x);
                        self.mem.set(ch.goto_y(), y);

                        // Turn off the AI timer...
                        self.mem.set(ch.ai_timer(), 0);

                        // Don't allow button presses just yet...
                        for button in 0..4u8 {
                            if std::mem::take(&mut self.input.player_character_holds[i as usize][button as usize]) {
                                self.character_button_function(character, BUTTON_UNPRESS, button, 0);
                            }
                            self.input.player_device_button_unpressed[i as usize][button as usize] = false;
                            self.input.player_device_button_pressed[i as usize][button as usize] = false;
                        }
                    }
                } else {
                    // Character is defeated...
                    self.aim_close(i as usize);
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
                        let item_type = self.mem.item(ch.weapon(slot as u32));
                        let item_script = self.item.types.script(item_type);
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
        let Some(ch) = self.current_character() else {
            return;
        };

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

#[cfg(test)]
mod mouse_weapon_tests {
    use super::*;
    use crate::world::test_room::TestRoom;

    #[test]
    fn mouse_weapon_heading_uses_native_cardinal_angles_and_ignores_center() {
        assert_eq!(mouse_weapon_heading([1.0, 0.0]), Some(0));
        assert_eq!(mouse_weapon_heading([0.0, 1.0]), Some(16383));
        assert_eq!(mouse_weapon_heading([0.0, 0.0]), None);
        assert_eq!(mouse_weapon_heading([f32::NAN, 1.0]), None);
        for family in [8, 33, 48, 56, 136, 231, 256, 272, 296] {
            assert!(mouse_weapon_family(family));
        }
        for family in [0, 1, 2, 7, 34, 133, 134, 232, 380] {
            assert!(!mouse_weapon_family(family));
        }
    }

    #[test]
    fn mouse_weapon_facing_only_changes_on_eligible_action() {
        let mut room = TestRoom::new();
        let hero = room.spawn_player([0.0, 0.0], 0);
        room.engine.play_game_active = true;
        room.input.player_device_controls_active[0] = 1;
        assert!(room.set_player_device(0, PLAYER_DEVICE_MOUSE_PROFILE, 1));
        room.display.virtual_x = 400.0;
        room.display.virtual_y = 300.0;
        room.set_floor(0.0, |x, y| x.abs() < 10.0 && y.abs() < 10.0);
        // A known projection selects (5,0) while pointer is at (300,150).
        let matrix = [0.1,0.,0.,0., 0.,0.1,0.,0., 0.,0.,-0.1,0., 0.,0.,0.,1.];
        room.mem.set_floats(ONSCREEN_MATRIX, &matrix);
        room.capture_cursor_projection();
        room.input.mouse_x = 300.0;
        room.input.mouse_y = 150.0;
        let ptr = hero.ptr();
        room.put_item(ptr + 242, 144);
        room.mem.set(hero.spin(), 16384);
        room.character_local_player_control();
        assert_eq!(room.mem.get(hero.spin()), 16384, "moving the pointer alone does not turn");
        room.input.player_device_button_pressed[0][0] = true;
        room.character_local_player_control();
        assert!(room.mem.get(hero.spin()) < 10, "weapon faces the cursor");
        assert!(room.mem.get(hero.front_x()) > 0.9);
        room.mem.set(hero.spin(), 16384);
        room.put_item(ptr + 242, 1);
        room.input.player_device_button_pressed[0][0] = true;
        room.character_local_player_control();
        assert_eq!(room.mem.get(hero.spin()), 16384, "jump does not face cursor");
    }
}
