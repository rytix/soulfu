// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::prelude::*;

pub const MAX_DAMAGE_TYPE: i32 = 7;
pub const DAMAGE_ACID: usize = 2;
pub const DAMAGE_FIRE: u32 = 3;
pub const DAMAGE_WOUND: u8 = 6;

pub struct DamageState {
    pub pnumber_file: Ptr,
    pub global_damage_amount: i16,
    pub damage_color_rgb: [[u8; 3]; 7],
    pub global_attack_spin: u16,
    pub global_attacker: u16,
    pub global_defense_rating: [i8; 7],
}

impl Default for DamageState {
    fn default() -> Self {
        Self {
            pnumber_file: NULL,
            global_damage_amount: 0,
            damage_color_rgb: [
                [200, 0, 0],
                [200, 0, 0],
                [117, 214, 0],
                [255, 128, 0],
                [142, 255, 255],
                [255, 255, 0],
                [200, 0, 0],
            ],
            global_attack_spin: 0,
            global_attacker: MAX_CHARACTER,
            global_defense_rating: [0; 7],
        }
    }
}

impl Game {
    /// Sets up stuff for damaging characters...
    pub fn damage_setup(&mut self) {
        self.damage.pnumber_file = self.sdf_find_filetype("PNUMBER", SDF_FILE_IS_RUN);
        if self.damage.pnumber_file != NULL {
            self.damage.pnumber_file = self.sdf_index_get_data(self.damage.pnumber_file);
        }
    }

    /// This function does damage to a character.
    pub fn damage_character(
        &mut self,
        character: u16,
        damage_type: u8,
        mut damage_amount: u16,
        mut wound_amount: u16,
        attacker_team: u8,
    ) {
        let mut spawn_xyz: [f32; 3] = [0.0; 3];

        // Find the character...
        if character < MAX_CHARACTER
            && damage_type < MAX_DAMAGE_TYPE as u8
            && self.object.main_character_on[character as usize] != 0
        {
            // Make sure script doesn't blow up...
            let backup_data = self.script.current_object_data;
            let backup_item = self.script.current_object_item;
            let ch = Character::nth(character as u32);
            let friendly_fire = attacker_team == self.mem[ch.team()] || self.mem[ch.team()] == TEAM_NEUTRAL;
            // Neutral characters are able to damage others because explodie barrels need to
            // deal damage...
            let start_hits = self.mem[ch.hits()];

            // Do the damage...  Reduce amounts by defense...  Tap wounds...
            let mut resistance = self.mem[ch.defense(damage_type as u32)] as i8;
            if resistance < 0 {
                // Character is susceptible to damage...  Character takes an extra point
                // for a point, up to the limit marked by the resistance...
                resistance = -resistance;
                damage_amount = if damage_amount as i32 > resistance as i32 {
                    damage_amount + resistance as u16
                } else {
                    damage_amount << 1
                };
            } else {
                // Character resists damage...  Damage amount is reduced by the resistance
                // amount.
                damage_amount =
                    if damage_amount as i32 > resistance as i32 { damage_amount - resistance as u16 } else { 0 };
            }
            resistance = self.mem[ch.defense(DAMAGE_WOUND as u32)] as i8;
            if resistance < 0 {
                // Character is susceptible to wounding...  Character takes an extra point
                // for a point, up to the limit marked by the resistance...
                resistance = -resistance;
                wound_amount = if wound_amount as i32 > resistance as i32 {
                    wound_amount + resistance as u16
                } else {
                    wound_amount << 1
                };
            } else {
                // Character resists wounding...  Wound amount is reduced by the resistance
                // amount.
                wound_amount =
                    if wound_amount as i32 > resistance as i32 { wound_amount - resistance as u16 } else { 0 };
            }

            // Modify damage for petrification...
            if self.mem.get(ch.petrify_timer()) > 0 {
                damage_amount >>= 1;
            }
            // Apply damage...
            if friendly_fire {
                if self.mem[ch.team()] == TEAM_NEUTRAL && self.mem.get(ch.flags()) & CHAR_CAN_BE_MOUNTED == 0 {
                    // Friendly fire against neutral target (that isn't a mount)...  Don't lower hits below half of max...
                    damage_amount += wound_amount; // No wound damage...
                    let mut min_hits = self.mem[ch.hits_max()] >> 1;
                    if min_hits == 0 {
                        // Should never kill...
                        min_hits += 1;
                    }
                    if self.mem[ch.hits()] < min_hits {
                        // Hmmm...  That's weird...  Let's not do anything...
                    } else {
                        let temp = self.mem[ch.hits()] as i16 - damage_amount as i16;
                        self.mem[ch.hits()] = temp as u8;
                        if temp < min_hits as i16 {
                            self.mem[ch.hits()] = min_hits;
                        }
                    }
                }
            } else {
                let attacker = self.damage.global_attacker;
                if damage_type != DAMAGE_WOUND && attacker < MAX_CHARACTER && attacker != character {
                    damage_amount = self.blessing_absorb(ch, damage_amount);
                    let shield = &mut self.arcane.0[character as usize].shield;
                    if *shield > 0 && damage_amount > 0 {
                        let spent = damage_amount.div_ceil(2).min(self.mem[ch.mana()] as u16);
                        self.mem[ch.mana()] -= spent as u8;
                        damage_amount -= spent;
                        if self.mem[ch.mana()] == 0 {
                            *shield = 0;
                        }
                    }
                }
                // Apply normal damage...
                self.mem[ch.hits()] = if self.mem[ch.hits()] as u16 > damage_amount {
                    self.mem[ch.hits()] - damage_amount as u8
                } else {
                    0
                };
            }

            // Apply wound damage...
            if !friendly_fire {
                self.mem[ch.hits()] = if self.mem[ch.hits()] as u16 > wound_amount {
                    self.mem[ch.hits()] - wound_amount as u8
                } else {
                    0
                };
                if (self.mem[ch.hits_tapped()] as i32 + wound_amount as i32) < self.mem[ch.hits_max()] as i32 {
                    self.mem[ch.hits_tapped()] += wound_amount as u8;
                } else {
                    self.mem[ch.hits_tapped()] = self.mem[ch.hits_max()];
                }
            }

            // Spawn the bouncing number particle, but only for things that aren't invincible (255 max hits)
            if self.mem[ch.hits_max()] < 255 {
                // Okay to spawn it...
                if self.damage.pnumber_file != NULL && damage_type != DAMAGE_WOUND {
                    damage_amount = start_hits as u16 - self.mem[ch.hits()] as u16;
                    self.damage.global_damage_amount = damage_amount as i16;
                    spawn_xyz[X] = self.mem.get(ch.x());
                    spawn_xyz[Y] = self.mem.get(ch.y());
                    spawn_xyz[Z] = self.mem.get(ch.z()) + (self.mem[ch.height()] as i32 - 1) as f32;

                    let child_data = self.obj_spawn(
                        PARTICLE,
                        spawn_xyz[X],
                        spawn_xyz[Y],
                        spawn_xyz[Z],
                        self.damage.pnumber_file,
                        MAX_PARTICLE,
                    );
                    self.script.current_object_item = backup_item;
                    self.script.current_object_data = backup_data;
                    if let Some(part) = Particle::from_ptr(child_data) {
                        // Tint the number according to the damage type...
                        self.mem[part.red()] = self.damage.damage_color_rgb[damage_type as usize][0];
                        self.mem[part.green()] = self.damage.damage_color_rgb[damage_type as usize][1];
                        self.mem[part.blue()] = self.damage.damage_color_rgb[damage_type as usize][2];
                        self.mem[part.number_shown()] = damage_amount as u8;
                    }
                }
            }

            if self.mem[ch.hits()] == 0 {
                self.blessing.forget(character);
                self.arcane.0[character as usize].shield = 0;
                let killer = self.damage.global_attacker;
                if start_hits > 0
                    && !friendly_fire
                    && self.mem[ch.team()] == TEAM_MONSTER
                    && self.mem[ch.room_object()] != 255
                    && self.mem.get(ch.owner()) >= MAX_CHARACTER
                    && killer < MAX_CHARACTER
                    && self.object.main_character_on[killer as usize] != 0
                    && self.arcane_get(killer as i32, 1) == 5
                {
                    let hero = Character::nth(killer as u32);
                    let max = self.mem[hero.mana_max()];
                    let gain = (3 * max as u16 + 50) / 100;
                    self.mem[hero.mana()] = self.mem[hero.mana()]
                        .saturating_add(gain as u8)
                        .min(max.saturating_sub(self.mem[hero.mana_tapped()]));
                }
            }

            // Run the damage event on the target
            self.mem[ch.event()] = EVENT_DAMAGED;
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

// ---- what the scripts ask for

impl Game {
    /// Damages a character.  `damage` is (damage type<<16), (damage amount<<8), and (wound amount)
    pub fn damage_character_by(&mut self, attacker: i32, character: i32, damage: i32) {
        self.damage.global_attacker = attacker as u16;
        let mut team = TEAM_NEUTRAL;
        if (0..MAX_CHARACTER as i32).contains(&attacker) && self.object.main_character_on[attacker as usize] != 0 {
            team = self.mem[Character::nth(attacker as u32).team()];
            if attacker == character {
                // character is attacking itself...
                team = if team == TEAM_GOOD { TEAM_MONSTER } else { TEAM_GOOD };
            }
        }
        let (kind, amount, wound) = ((damage >> 16) as u8, (damage >> 8) as u16 & 255, damage as u16 & 255);
        self.damage_character(character as u16, kind, amount, wound, team);
    }

    /// The current object, a character or a particle, damages its target.
    pub fn damage_target(&mut self, kind: u8, amount: u16, wound: u16) {
        let object = self.current_object();
        let mut team = self.mem[object.team()];
        let number = self.mem.get(object.target());
        if number >= MAX_CHARACTER || self.object.main_character_on[number as usize] == 0 {
            return;
        }

        // Looks like target is valid...  Find out who the attacker is...
        let mut attacker = MAX_CHARACTER;
        let mut from_particle = false;
        if let Some(part) = self.current_particle() {
            // Thing doin' damage is a particle...  Its owner is doing attack...
            attacker = self.mem.get(part.owner());
            from_particle = self.mem.get(part.flags()) & PART_ATTACK_SPIN_ON != 0;
        } else if let Some(ch) = self.current_character() {
            // Thing doin' damage is a character...
            attacker = ch.number();
            if attacker == number {
                // Character is hurting itself...  We'll allow that as non-friendly fire...
                team = if team == TEAM_GOOD { TEAM_MONSTER } else { TEAM_GOOD };
            }
        }

        // And where the attack comes from...
        let target = Character::nth(number as u32);
        if attacker < MAX_CHARACTER && self.object.main_character_on[attacker as usize] != 0 {
            let from = if from_particle { object } else { Object::at(Character::nth(attacker as u32).ptr()) };
            let x = self.mem.get(target.x()) - self.mem.get(from.x());
            let y = self.mem.get(target.y()) - self.mem.get(from.y());
            self.damage.global_attacker = attacker;
            self.damage.global_attack_spin = (atan2(y, x) * (65535.0 / (2.0 * PI))) as i32 as i16 as u16;
        } else {
            self.damage.global_attacker = MAX_CHARACTER;
            self.damage.global_attack_spin = self.mem.get(target.spin()) + 32768;
        }
        self.damage_character(number, kind, amount, wound, team);
    }
}
