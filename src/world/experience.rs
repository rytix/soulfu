// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::prelude::*;

pub const MAX_EXPERIENCE_TYPE: u8 = 8;
pub const EXPERIENCE_GET_NEEDED: u8 = 1;
pub const EXPERIENCE_VIRTUE_COMPASSION: u8 = 2;
pub const MAX_LEVEL: u8 = 10;

pub struct ExperienceState {
    pub level_experience_needed: [u16; 10],
    pub level_badges_needed: [u8; 10],
}

impl Default for ExperienceState {
    fn default() -> Self {
        Self {
            level_experience_needed: [0, 100, 250, 700, 1500, 2500, 4000, 5700, 7700, 10000],
            level_badges_needed: [0, 0, 0, 0, 0, 1, 2, 3, 4, 5],
        }
    }
}

impl Game {
    /// This function gives experience to a character.
    pub fn experience_function_character(
        &mut self,
        mut character: u16,
        experience_type: u8,
        mut experience_amount: i16,
        affecting_single_character: bool,
    ) -> u16 {
        // Find the character...
        if character < MAX_CHARACTER
            && experience_type < MAX_EXPERIENCE_TYPE
            && self.object.main_character_on[character as usize] != 0
        {
            // Check some stuff...
            let mut ch = Character::nth(character as u32);

            // Pass along effect to rider if target character is a mount...
            let rider = self.mem.get(ch.rider());
            if rider < MAX_CHARACTER {
                // Don't pass it along if it's a team effect (or rider would be hit twice)
                if self.object.main_character_on[rider as usize] != 0
                    && experience_type != EXPERIENCE_GET_NEEDED
                    && affecting_single_character
                {
                    character = rider;
                    ch = Character::nth(character as u32);
                }
            }

            // What type?
            if experience_type < EXPERIENCE_VIRTUE_COMPASSION {
                // Really giving experience, not virtue...  Check level...
                // Level 0 characters (monsters) aren't elligible for experience...
                let good_guy = self.mem[ch.team()] == TEAM_GOOD; // Bad guys don't worry about badges...
                let level = self.mem[ch.level()];
                if self.mem[ch.virtue(1)] == 255 {
                    // The character has the badge of dilligence...  Let's only give 'em half experience...
                    experience_amount = ((experience_amount as i32 + 1) >> 1) as i16;
                }
                if level > 0 && level < MAX_LEVEL && experience_amount > 0 {
                    // Figure out how much experience is needed for the character's next level...
                    let mut number_of_badges: u8 = 0;
                    for i in 0..5u8 {
                        if self.mem[ch.virtue(i as u32)] == 255 {
                            number_of_badges += 1;
                        }
                    }
                    let can_level_up =
                        number_of_badges >= self.experience.level_badges_needed[level as usize] || !good_guy;
                    if can_level_up {
                        // Were we really asking for how much we need?
                        if experience_type == EXPERIENCE_GET_NEEDED {
                            return self.experience.level_experience_needed[level as usize];
                        }

                        // Able to gain experience...  So gain it already...
                        // But first modify the amount by our intelligence...
                        let mut intelligence = self.mem[ch.intelligence()];
                        intelligence = if intelligence > 50 { 50 } else { intelligence };
                        intelligence += 10;
                        experience_amount = (experience_amount as i32 * intelligence as i32 / 25) as i16;
                        if affecting_single_character && experience_amount == 0 {
                            experience_amount += 1;
                        }
                        self.mem.set(ch.experience(), self.mem.get(ch.experience()) + experience_amount as u16);

                        // Check for level ups...
                        if self.mem.get(ch.experience()) >= self.experience.level_experience_needed[level as usize] {
                            // Character leveled up...  Reset experience to start of level...
                            self.mem.set(ch.experience(), self.experience.level_experience_needed[level as usize]);
                            self.mem[ch.level()] = level + 1;
                            if self.engine.paying_customer != 0 {
                                // Paying customers get 5 stat points per level...
                                self.mem[ch.stat_points()] += 5;
                            } else {
                                // Demo players only get 2 stat points per level...
                                self.mem[ch.stat_points()] += 2;
                            }
                            if self.mem[ch.stat_points()] > 100 {
                                self.mem[ch.stat_points()] = 100;
                            }

                            // Run the level up event...
                            let backup_data = self.script.current_object_data;
                            let backup_item = self.script.current_object_item;
                            self.mem[ch.event()] = EVENT_LEVEL_UP;
                            self.fast_run_script(
                                self.object.main_character_script_start[character as usize],
                                FAST_FUNCTION_EVENT,
                                ch.ptr(),
                            );
                            self.script.current_object_item = backup_item;
                            self.script.current_object_data = backup_data;
                        }
                    }
                }
            } else {
                // Giving virtue to the character...
                // Make sure we don't have a badge already...
                let virtue = ch.virtue((experience_type - EXPERIENCE_VIRTUE_COMPASSION) as u32);
                if self.mem[virtue] != 255 {
                    // The character doesn't have this badge yet...
                    experience_amount += self.mem[virtue] as i16;
                    experience_amount = if experience_amount < 0 { 0 } else { experience_amount };
                    experience_amount = if experience_amount > 100 { 100 } else { experience_amount };
                    self.mem[virtue] = experience_amount as u8;
                }
            }
        }
        65535
    }
}

// ---- what the scripts ask for

impl Game {
    /// Gives some experience to a character, or to all of its enemies (characters on different team).  With
    /// EXPERIENCE_GET_NEEDED it returns how much the character needs for its next level.
    pub fn give_experience(&mut self, target: i32, kind: u8, amount: i16, to_enemies: bool) -> i32 {
        if !to_enemies {
            return self.experience_function_character(target as u16, kind, amount, true) as i32;
        }
        if (target as u16) < MAX_CHARACTER && self.object.main_character_on[target as usize] != 0 {
            let team = self.mem[Character::nth(target as u32).team()];
            for i in 0..MAX_CHARACTER {
                if self.object.main_character_on[i as usize] != 0 && self.mem[Character::nth(i as u32).team()] != team {
                    self.experience_function_character(i, kind, amount, false);
                }
            }
        }
        0
    }
}
