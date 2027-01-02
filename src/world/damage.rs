// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::prelude::*;

pub const MAX_DAMAGE_TYPE: i32 = 7;
pub const DAMAGE_BASH: u8 = 1;
pub const DAMAGE_ACID: usize = 2;
pub const DAMAGE_FIRE: u32 = 3;
pub const DAMAGE_WOUND: u8 = 6;

/// Opt-in CPU measurement only. Never exists in a shipping build.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
pub(super) struct BalanceProbeHit {
    pub tick: u32,
    pub victim: u16,
    pub attacker: u16,
    pub source_script: Ptr,
    pub kind: u8,
    pub requested: u16,
    pub requested_wound: u16,
    pub mitigated: u16,
    pub mitigated_wound: u16,
    pub hp_before: u8,
    pub hp_after: u8,
}

pub struct DamageState {
    #[cfg(test)]
    pub(super) balance_probe: Option<Vec<BalanceProbeHit>>,
    pub hostile_aggro: [Option<super::aggro::Aggro>; MAX_CHARACTER as usize],
    pub hostile_contact_last: [Option<u32>; MAX_CHARACTER as usize],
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
            #[cfg(test)]
            balance_probe: None,
            hostile_aggro: [None; MAX_CHARACTER as usize],
            hostile_contact_last: [None; MAX_CHARACTER as usize],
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
        #[cfg(test)]
        let requested = (damage_amount, wound_amount);

        // Find the character...
        if character < MAX_CHARACTER
            && damage_type < MAX_DAMAGE_TYPE as u8
            && self.object.main_character_on[character as usize] != 0
        {
            // Make sure script doesn't blow up...
            let backup_data = self.script.current_object_data;
            let backup_item = self.script.current_object_item;
            let ch = Character::nth(character as u32);
            // Arcanist mirrors must be aimable like the real mage. Reject damage
            // before HP, wound, aggro, XP, particles or script effects can change.
            if self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + u32::from(character) * 8, 8) == b"CWTECHO\0" {
                return;
            }
            // Hollow King has one HP pool across three native animation banks.
            // Protect only dormant/cinematic frames, including direct magic
            // damage paths which do not enter the particle collision list.
            let hollow = self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + u32::from(character) * 8, 8) == b"CHOLLOW\0";
            if hollow && self.mem[ch.ai_state()] != 3 {
                return;
            }
            let devourer=self.devourer_phase(ch);
            if devourer.is_some() && self.mem[ch.ai_state()]!=1 {return;}
            let friendly_fire = attacker_team == self.mem[ch.team()] || self.mem[ch.team()] == TEAM_NEUTRAL;
            // Neutral characters are able to damage others because explodie barrels need to
            // deal damage...
            let start_hits = self.mem[ch.hits()];

            if !friendly_fire && start_hits > 0 && damage_amount > 0 {
                damage_amount = damage_amount.saturating_add(self.mystic_counter_bonus(ch, damage_type));
            }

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
                    damage_amount = self.mystic_guard(ch, attacker, damage_amount);
                    if hollow && damage_amount>0 && self.hollow_front_guard(ch,attacker) {
                        damage_amount=damage_amount.div_ceil(2);
                    }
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

            // Clamp before the native damage number/aggro/death bookkeeping:
            // a single oversized blow cannot skip either visible bank change.
            // This never changes another actor or the final form's lethal damage.
            if hollow {
                let percent = match self.mem[ch.chosen()] { 1 => 65, 2 => 30, _ => 0 };
                let threshold = (u16::from(self.mem[ch.hits_max()]) * percent / 100) as u8;
                if threshold > 0 && self.mem[ch.hits()] < threshold && start_hits >= threshold {
                    self.mem[ch.hits()] = threshold;
                    self.mem[ch.hits_tapped()] = 0;
                }
            }
            // A lethal or simultaneous blow cannot bypass the native split.
            // All native damage numbers, aggro and death rewards see only
            // the actual clamped HP, including repeated hits at the boundary.
            if devourer==Some(0) {
                let threshold=self.mem[ch.hits_max()].div_ceil(2);
                if self.mem[ch.hits()]<threshold {
                    self.mem[ch.hits()]=threshold;
                    self.mem[ch.hits_tapped()]=0;
                }
            }
            // Capture the native, post-defense and post-phase-clamp health
            // transition before any damage callback, only for opted-in tests.
            #[cfg(test)]
            if !friendly_fire && start_hits > 0 && self.damage.balance_probe.is_some() {
                let source_script = Particle::from_ptr(backup_data)
                    .filter(|p| self.object.main_particle_on[p.number() as usize]!=0)
                    .map_or(NULL, |p| self.object.main_particle_script_start[p.number() as usize]);
                let sample=BalanceProbeHit {
                    tick:self.engine.main_game_frame,
                    victim:character,
                    attacker:self.damage.global_attacker,
                    source_script,
                    kind:damage_type,
                    requested:requested.0,
                    requested_wound:requested.1,
                    mitigated:damage_amount,
                    mitigated_wound:wound_amount,
                    hp_before:start_hits,
                    hp_after:self.mem[ch.hits()],
                };
                self.damage.balance_probe.as_mut().unwrap().push(sample);
            }
            if !friendly_fire {
                self.mystic_weapon_hit(ch, damage_type, start_hits);
            }

            // Only actual hostile damage can establish retaliation.
            if !friendly_fire
                && self.mem[ch.hits()] < start_hits
                && self.mem[ch.hits()] > 0
                && damage_type != DAMAGE_WOUND
            {
                self.aggro_from_damage(ch, self.damage.global_attacker, start_hits-self.mem[ch.hits()]);
            }
            if self.mem[ch.hits()] == 0 {
                self.damage.hostile_aggro[character as usize] = None;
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
                self.mystic.forget(character);
                self.hubbin.forget(character);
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

// Keep the native bumpers, mimics, mounts, traps and the two Desert bosses
// in their existing event handlers. Add ordinary contact only where absent.
fn hostile_body_contact_kind(script: &[u8]) -> u8 {
    match script {
        b"CCARRION"
        | b"CFLYWEP\0"
        | b"CGOLEM\0\0"
        | b"CGREMF\0\0"
        | b"CGRUBMUM"
        | b"CLIZZER\0"
        | b"CLUMPKIN"
        | b"CMEDUSA\0"
        | b"COGRE\0\0\0"
        | b"CPORC\0\0\0"
        | b"CROACHIE"
        | b"CSKULTON"
        | b"CSQUIRE\0"
        | b"CVINMAGE"
        | b"CWARLOCK"
        | b"CWATCHER"
        | b"CWISP\0\0\0"
        | b"CZOMBI\0\0"
        | b"CJPCENT\0"
        | b"CJPDRAG\0"
        | b"CJPFROG\0"
        | b"CJPGOLEM"
        | b"CJPJAG\0\0"
        | b"CJPMONK\0"
        | b"CJPPLANT"
        | b"CJPTATU\0"
        | b"CDSMOB\0\0"
        | b"CWTFOLIO"
        | b"CWTINK\0\0"
        | b"CWTLECT\0"
        | b"CWTLUMEN"
        | b"CWTNOVIC"
        | b"CWTPLATE"
        | b"CWTSTRIX"
        | b"CDRAGON\0"
        | b"CWHELP\0\0"
        | b"CWUFF\0\0\0"
        | b"CTRANCH\0"
        | b"CLURKER\0" => 1,
        b"CSOVJAG\0"
        | b"CJROOTBS"
        | b"CDWBRUTE"
        | b"CWTSENT\0"
        | b"CWTMAGUS"
        | b"CKRATK\0\0" => 2,
        _ => 0,
    }
}

impl Game {
    /// Called after both ordinary character collision events, never for doors
    /// or particles. Does not consume weapon reloads or interrupt authored attacks.
    pub(super) fn hostile_body_contact(&mut self, source: Character, target: Character) {
        if self.object.main_character_on[source.number() as usize] == 0
            || self.object.main_character_on[target.number() as usize] == 0
            || self.mem[source.team()] != TEAM_MONSTER
            || !matches!(self.mem[target.team()], TEAM_GOOD | TEAM_EVIL)
            || self.mem[source.hits()] == 0 || self.mem[target.hits()] == 0
            || self.mem[source.alpha()] < 64
            || self.mem.get(source.owner()) < MAX_CHARACTER
            || self.mem.get(source.rider()) < MAX_CHARACTER
            || self.mem.get(source.mount()) < MAX_CHARACTER
            || self.mem.get(source.flags()) & CHAR_NO_COLLISION != 0
            || self.mem.get(target.flags()) & CHAR_NO_COLLISION != 0
            || self.mem.get(source.no_collision_timer()) != 0
            || self.mem.get(target.no_collision_timer()) != 0
            || self.mem.get(source.petrify_timer()) != 0
            || self.mem.get(source.invincible_timer()) != 0
            || self.mem.get(target.invincible_timer()) != 0
            || self.mem.get(target.damage_timer()) != 0
            || self.tame_holding(source)
        {
            return;
        }
        let script = self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + source.number() as u32 * 8, 8);
        let kind = hostile_body_contact_kind(script);
        // DWBRFITE.BR_ENTRY = 3: the entry is cinematic. Its animation
        // reaches STAND before the script's timed reveal fully ends.
        let brute_cinematic_entry = script == b"CDWBRUTE" && self.mem[source.ai_state()] == 3;
        // CELLBOSS.CELLAR_READY = 1; the Rat King has no native scripted
        // bump damage of its own. Never hit during the entrance or fall.
        let ratking_not_ready = script == b"CKRATK\0\0" && self.mem[source.ai_state()] != 1;
        if kind == 0 || brute_cinematic_entry || ratking_not_ready
            || (script == b"CWTMAGUS" && self.mem[source.chosen()] != 0)
        {
            return;
        }
        // Contact in locomotion, never a second hit on a scripted attack.
        let action = self.mem[source.action()];
        let locomotion = matches!(action, ACTION_STAND | ACTION_WALK | ACTION_SWIM | ACTION_SWIM_FORWARD);
        let ordinary_hover = matches!(script, b"CWISP\0\0\0" | b"CFLYWEP\0") && action == ACTION_JUMP;
        if !(locomotion || ordinary_hover)
            || (self.mem[source.default_action()] == ACTION_STUN as u8 || self.mem[source.default_action()] == ACTION_KNOCK_OUT)
            || (script == b"CLURKER\0" && self.mem.get(source.flags()) & CHAR_FALL_ON != 0)
        {
            return;
        }
        // Only heroes and their owned helpers, not neutral NPCs or scenery.
        let is_hero = |ch: Character| {
            self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + ch.number() as u32 * 8, 8) == b"CPLAYER\0"
        };
        let owner = self.mem.get(target.owner());
        let hero_owned = owner < MAX_CHARACTER
            && self.object.main_character_on[owner as usize] != 0
            && is_hero(Character::nth(owner as u32));
        if !is_hero(target) && !hero_owned {
            return;
        }
        let dx = self.mem.get(target.x()) - self.mem.get(source.x());
        let dy = self.mem.get(target.y()) - self.mem.get(source.y());
        let radius = self.mem.get(source.box_size()) + self.mem.get(target.box_size());
        let z = self.mem.get(source.z());
        let target_z = self.mem.get(target.z());
        // The actual hulls must overlap, including the classic jump-over rule.
        if dx * dx + dy * dy >= radius * radius
            || z >= target_z + self.mem[target.height()] as f32
            || target_z >= z + self.mem[source.height()] as f32 * 0.5
        {
            return;
        }
        let immune = VIRTUE_FLAG_BUMP_IMMUNE as u8;
        if (self.mem[target.virtue_flags()] & immune) > (self.mem[source.virtue_flags()] & immune) {
            return;
        }
        let now = self.engine.main_game_frame;
        let last = self.damage.hostile_contact_last[source.number() as usize];
        if last.is_some_and(|last| now.wrapping_sub(last) < 60) {
            return;
        }
        self.damage.hostile_contact_last[source.number() as usize] = Some(now);
        if self.mem[target.default_action()] == ACTION_BLOCK as u8 && self.mem.get(target.petrify_timer()) == 0
            && -(dx * self.mem.get(target.front_x()) + dy * self.mem.get(target.front_y())) > 0.0
        {
            return;
        }
        let amount = if kind == 2 { 2 } else { 1 + (self.mem[source.strength()] / 20).min(2) };
        self.damage.global_attacker = source.number();
        self.damage.global_attack_spin = (atan2(dy, dx) * (65535.0 / (2.0 * PI))) as i32 as i16 as u16;
        self.damage_character(target.number(), 1, amount as u16, 0, TEAM_MONSTER);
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

#[cfg(test)]
mod hostile_contact_tests {
    use super::*;
    use crate::world::test_room::TestRoom;

    fn ready(room: &mut TestRoom, ch: Character) {
        room.mem[ch.action()] = ACTION_STAND;
        room.mem[ch.default_action()] = ACTION_STAND;
        room.mem.set(ch.no_collision_timer(), 0);
        room.mem.set(ch.invincible_timer(), 0);
        room.mem.set(ch.damage_timer(), 0);
        room.mem.set(ch.petrify_timer(), 0);
        room.mem.set(ch.box_size(), 1.0);
        room.mem.set(ch.z(), 0.0);
        room.mem.set(ch.flags(), CHAR_GRAVITY_ON);
        room.mem[ch.alpha()] = 255;
        room.mem[ch.height()] = 5;
        room.mem[ch.virtue_flags()] = 0;
        room.mem[ch.hits_max()] = 100;
        room.mem[ch.hits()] = 100;
        for kind in 0..7 {
            room.mem[ch.defense(kind)] = 0;
        }
    }

    fn touching(room: &mut TestRoom, hero: Character, foe: Character) {
        room.mem.set(hero.x(), 0.0);
        room.mem.set(hero.y(), 0.0);
        room.mem.set(foe.x(), 0.75);
        room.mem.set(foe.y(), 0.0);
        room.character_collide_all();
    }

    fn fixture() -> (TestRoom, Character, Character) {
        let mut room = TestRoom::new();
        let hero = room.spawn_player([0.0, 0.0], 0);
        let foe = room.spawn("CDSMOB", [0.75, 0.0], TEAM_MONSTER, 0);
        ready(&mut room, hero);
        ready(&mut room, foe);
        room.mem[foe.strength()] = 20;
        (room, hero, foe)
    }

    #[test]
    fn new_monster_real_body_collision_has_classic_cooldown() {
        let (mut room, hero, foe) = fixture();
        touching(&mut room, hero, foe);
        assert_eq!(room.mem[hero.hits()], 98);
        assert_eq!(room.damage.global_attacker, foe.number());
        assert_eq!(room.mem[hero.hits_tapped()], 0, "ordinary contact does not wound");
        for advance in [0, 59] {
            room.engine.main_game_frame = advance;
            ready(&mut room, hero);
            room.mem[hero.hits()] = 98;
            touching(&mut room, hero, foe);
            assert_eq!(room.mem[hero.hits()], 98);
        }
        room.engine.main_game_frame = 60;
        touching(&mut room, hero, foe);
        assert_eq!(room.mem[hero.hits()], 96);
    }

    #[test]
    fn new_body_damage_needs_real_height_and_hostile_living_actor() {
        let (mut room, hero, foe) = fixture();
        room.mem.set(foe.z(), 10.0);
        touching(&mut room, hero, foe);
        room.mem.set(foe.z(), 0.0);
        room.mem.set(hero.invincible_timer(), 40);
        touching(&mut room, hero, foe);
        room.mem.set(hero.invincible_timer(), 0);
        room.mem[foe.team()] = TEAM_GOOD;
        touching(&mut room, hero, foe);
        room.mem[foe.team()] = TEAM_MONSTER;
        room.mem.set(foe.owner(), hero.number());
        touching(&mut room, hero, foe);
        room.mem.set(foe.owner(), MAX_CHARACTER);
        room.mem[foe.action()] = ACTION_BASH_LEFT;
        touching(&mut room, hero, foe);
        room.mem[foe.action()] = ACTION_STAND;
        room.mem[foe.alpha()] = 0;
        touching(&mut room, hero, foe);
        room.mem[foe.alpha()] = 255;
        room.mem[foe.hits()] = 0;
        touching(&mut room, hero, foe);
        assert_eq!(room.mem[hero.hits()], 100);
    }

    #[test]
    fn native_and_special_bumps_are_not_added_again() {
        for script in [b"CRAT\0\0\0\0", b"CBAT\0\0\0\0", b"CSLIME\0\0", b"CSNAKE\0\0", b"CWRAITHE",
                       b"CCHEST\0\0", b"CDWEAVE\0", b"CDTOMB\0\0", b"CWTECHO\0", b"CPLAYER\0",
                       b"CNKGRDS\0", b"CDOOR\0\0\0", b"CSTATUE\0", b"CAGUARD\0"] {
            assert_eq!(hostile_body_contact_kind(script), 0);
        }
        for script in [b"CJROOTBS", b"CSOVJAG\0", b"CWTMAGUS", b"CWTSENT\0", b"CDWBRUTE", b"CKRATK\0\0"] {
            assert_eq!(hostile_body_contact_kind(script), 2);
        }
        for script in [b"CDSMOB\0\0", b"CPORC\0\0\0", b"CTRANCH\0", b"CJPCENT\0", b"CWTLECT\0"] {
            assert_eq!(hostile_body_contact_kind(script), 1);
        }
    }

    #[test]
    fn distinct_monster_cooldowns_do_not_share_a_player_slot() {
        let (mut room, first, enemy) = fixture();
        room.object.global_spawn_class = 0;
        let second = room.spawn("CPLAYER", [12.0, 0.0], TEAM_GOOD, 0);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2, second.number());
        let other = room.spawn("CDSMOB", [12.75, 0.0], TEAM_MONSTER, 0);
        ready(&mut room, second);
        ready(&mut room, other);
        room.mem[other.strength()] = 20;
        room.character_collide_all();
        assert_eq!(room.mem[first.hits()], 98);
        assert_eq!(room.mem[second.hits()], 98);
    }
}
