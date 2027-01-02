// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Transient Mystic melee rhythm and frost guard. The selected art is the
//! existing class-specific chosen byte; all combat timers end with the room.

use crate::prelude::*;

const MYSTIC: u8 = 5;
const HIT_PAUSE: u32 = 24;
const COMBO_TIME: u32 = 240;
const CHILL_TIME: u32 = 90;
pub(crate) const RUNE_FIRST: u8 = 50;
pub(crate) const RUNE_LAST: u8 = 61;

#[derive(Clone, Copy, Debug, Default)]
struct RuneState {
    next_cast: u32,
    next_hit: u32,
    combo_end: u32,
    combo: u8,
    mana_hits: u8,
    guard_end: u32,
    chill_end: u32,
    counter_end: u32,
    pending_action: u8,
    pending_item: u16,
    impact_done: bool,
    step_remaining: u8,
    step_travelled: u8,
    step_paid: bool,
}

impl RuneState {
    fn clear_action(&mut self) {
        self.pending_action = 0;
        self.pending_item = 0;
        self.impact_done = false;
        self.step_remaining = 0;
        self.step_travelled = 0;
        self.step_paid = false;
    }

    fn landed(&mut self, frame: u32) -> bool {
        if frame < self.next_hit {
            return false;
        }
        if frame >= self.combo_end {
            self.combo = 0;
        }
        self.next_hit = frame.saturating_add(HIT_PAUSE);
        self.combo = self.combo.saturating_add(1).min(3);
        self.combo_end = frame.saturating_add(COMBO_TIME);
        self.mana_hits += 1;
        if self.mana_hits == 3 {
            self.mana_hits = 0;
            true
        } else {
            false
        }
    }

    fn guard(&mut self, frame: u32, amount: u16, rank: u16) -> u16 {
        if amount == 0 || frame >= self.guard_end {
            return amount;
        }
        self.guard_end = 0;
        amount.saturating_sub(1 + rank.min(3)).max(1)
    }
}

#[derive(Clone)]
pub struct MysticState {
    runes: [RuneState; MAX_CHARACTER as usize],
}

impl Default for MysticState {
    fn default() -> Self {
        Self { runes: [RuneState::default(); MAX_CHARACTER as usize] }
    }
}

impl MysticState {
    pub fn forget(&mut self, number: u16) {
        self.runes[number as usize] = RuneState::default();
    }

    pub fn forget_all(&mut self) {
        *self = Self::default();
    }

    pub(crate) fn delay_for_practice(&mut self, elapsed: u32) {
        for rune in &mut self.runes {
            for time in [
                &mut rune.next_cast,
                &mut rune.next_hit,
                &mut rune.combo_end,
                &mut rune.guard_end,
                &mut rune.chill_end,
                &mut rune.counter_end,
            ] {
                if *time != 0 {
                    *time = time.saturating_add(elapsed);
                }
            }
        }
    }
}

impl Game {
    fn mystic_player(&self, number: u16) -> bool {
        number < MAX_CHARACTER
            && self.object.main_character_on[number as usize] != 0
            && self.is_local_player(number as i32)
            && self.mem[Character::nth(number as u32).class()] == MYSTIC
            && self.mem[Character::nth(number as u32).hits()] > 0
    }

    fn mystic_enemy(&self, character: Character) -> bool {
        self.mem[character.team()] == TEAM_MONSTER
            && self.mem.get(character.owner()) >= MAX_CHARACTER
            && self.mem[character.hits_max()] < 255
            && self.mem[character.alpha()] >= 64
    }

    /// Only the original attached weapon hit particle qualifies, not missile,
    /// spell, free moving attack, reflected hit, pet or repeating aura.
    fn mystic_attached_strike(&self, victim: Character, damage_type: u8) -> Option<u16> {
        let attacker = self.damage.global_attacker;
        if damage_type == crate::world::damage::DAMAGE_WOUND
            || !self.mystic_player(attacker)
            || !self.mystic_enemy(victim)
            || attacker == victim.number()
        {
            return None;
        }
        let part = self.current_particle()?;
        let attack = self.sdf_find_filetype("PATTACK", SDF_FILE_IS_RUN);
        if attack == NULL
            || self.object.main_particle_script_start[part.number() as usize] != self.sdf_index_get_data(attack)
            || self.mem.get(part.flags()) & PART_STUCK_ON == 0
            || self.mem.get(part.owner()) != attacker
            || self.mem[part.team()] != TEAM_GOOD
        {
            return None;
        }
        Some(attacker)
    }

    /// The counter belongs to the one next attached strike, not an elemental proc.
    pub(crate) fn mystic_counter_bonus(&self, victim: Character, damage_type: u8) -> u16 {
        self.mystic_attached_strike(victim, damage_type)
            .filter(|&attacker| self.engine.main_game_frame < self.mystic.runes[attacker as usize].counter_end)
            .map_or(0, |_| 2)
    }

    pub(crate) fn mystic_weapon_hit(&mut self, victim: Character, damage_type: u8, start_hits: u8) {
        if start_hits <= self.mem[victim.hits()] {
            return;
        }
        let Some(attacker) = self.mystic_attached_strike(victim, damage_type) else { return };
        let frame = self.engine.main_game_frame;
        let rune = &mut self.mystic.runes[attacker as usize];
        rune.counter_end = 0;
        if rune.landed(frame) {
            let hero = Character::nth(attacker as u32);
            let max = self.mem[hero.mana_max()].saturating_sub(self.mem[hero.mana_tapped()]);
            if self.mem[hero.mana()] < max {
                self.mem[hero.mana()] += 1;
            }
        }
    }

    pub(crate) fn mystic_guard(&mut self, victim: Character, attacker: u16, amount: u16) -> u16 {
        if !self.mystic_player(victim.number())
            || attacker >= MAX_CHARACTER
            || attacker == victim.number()
            || self.object.main_character_on[attacker as usize] == 0
        {
            return amount;
        }
        let enemy = Character::nth(attacker as u32);
        if !self.mystic_enemy(enemy) || self.mem[enemy.hits()] == 0 {
            return amount;
        }
        let frame = self.engine.main_game_frame;
        let rank = self.mem[victim.intelligence()] as u16 / 10;
        let rune = &mut self.mystic.runes[victim.number() as usize];
        let was_guarding = amount > 0 && frame < rune.guard_end;
        let reduced = rune.guard(frame, amount, rank);
        if was_guarding {
            rune.counter_end = frame.saturating_add(CHILL_TIME);
            // Only nearby ordinary enemies are chilled; a boss's movement
            // and animations must not be disabled by a cheap repeated guard.
            let dx = self.mem.get(enemy.x()) - self.mem.get(victim.x());
            let dy = self.mem.get(enemy.y()) - self.mem.get(victim.y());
            if dx * dx + dy * dy < 25.0
                && self.mem[enemy.script_flags()] & (2 | 16) == 0
                && self.mem[enemy.other_flags()] & OTHER_FLAG_NO_MORPH as u8 == 0
            {
                self.mystic.runes[attacker as usize].chill_end = frame.saturating_add(CHILL_TIME);
            }
        }
        reduced
    }

    pub(crate) fn mystic_tick(&mut self, ch: Character) {
        if self.mem[ch.class()] != MYSTIC || self.mem[ch.team()] != TEAM_GOOD {
            return;
        }
        if !self.mystic_player(ch.number()) {
            self.mystic.forget(ch.number());
            return;
        }
        let rune = &mut self.mystic.runes[ch.number() as usize];
        if rune.pending_action != 0 {
            let hand = ((rune.pending_action - RUNE_FIRST) & 1) as u32;
            if self.mem[ch.action()] != rune.pending_action
                || self.mem.item(ch.weapon(hand)) != rune.pending_item
                || self.mem.get(ch.petrify_timer()) != 0
                || self.mem.get(ch.mount()) < MAX_CHARACTER
            {
                rune.clear_action();
            }
        }
    }

    pub(crate) fn mystic_rune_action(&self, ch: Character) -> bool {
        self.mystic_player(ch.number()) && (RUNE_FIRST..=RUNE_LAST).contains(&self.mem[ch.action()])
    }

    pub(crate) fn mystic_chilled(&self, number: u16) -> bool {
        self.engine.main_game_frame < self.mystic.runes[number as usize].chill_end
    }
}

// ---- what the scripts ask for
impl Game {
    pub fn mystic_get(&self, number: i32, what: i32) -> i32 {
        // Reserved read-only subnumbers for Hubbin timers; Mystic values 0..9 unchanged.
        if (101..=104).contains(&what) {return self.hubbin_cooldown(number,what-100);}
        let Ok(number) = u16::try_from(number) else { return 0 };
        if !self.mystic_player(number) {
            return 0;
        }
        let rune = &self.mystic.runes[number as usize];
        let frame = self.engine.main_game_frame;
        match what {
            0 => rune.next_cast.saturating_sub(frame) as i32,
            1 => {
                if frame < rune.combo_end {
                    rune.combo as i32
                } else {
                    0
                }
            }
            2 => rune.guard_end.saturating_sub(frame) as i32,
            4 => rune.pending_action as i32,
            5 => rune.impact_done as i32,
            6 => rune.counter_end.saturating_sub(frame) as i32,
            7 => rune.step_remaining as i32,
            8 => rune.step_travelled as i32,
            9 => rune.step_paid as i32,
            _ => 0,
        }
    }

    pub fn mystic_set(&mut self, number: i32, what: i32, value: i32) {
        let Ok(number) = u16::try_from(number) else { return };
        if !self.mystic_player(number) {
            return;
        }
        let rune = &mut self.mystic.runes[number as usize];
        let frame = self.engine.main_game_frame;
        match what {
            0 => rune.next_cast = frame.saturating_add(value.clamp(0, 600) as u32),
            2 => rune.guard_end = frame.saturating_add(value.clamp(0, 120) as u32),
            3 => {
                rune.combo = 0;
                rune.combo_end = 0;
            }
            4 => {
                let hero = Character::nth(number as u32);
                if (RUNE_FIRST as i32..=RUNE_LAST as i32).contains(&value) && self.mem[hero.action()] == value as u8 {
                    rune.clear_action();
                    rune.pending_action = value as u8;
                    rune.pending_item = self.mem.item(hero.weapon(((value - RUNE_FIRST as i32) & 1) as u32));
                }
            }
            5 => rune.impact_done = true,
            7 => rune.step_remaining = value.clamp(0, 12) as u8,
            8 => rune.step_travelled = value.clamp(0, 12) as u8,
            9 => rune.step_paid = true,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rune_rhythm_is_bounded_and_guard_is_one_hit() {
        let mut rune = RuneState::default();
        assert!(!rune.landed(1));
        assert!(!rune.landed(1));
        assert!(!rune.landed(25));
        assert!(rune.landed(49));
        assert_eq!(rune.combo, 3);
        assert!(!rune.landed(290));
        assert_eq!(rune.combo, 1);
        rune.guard_end = 430;
        assert_eq!(rune.guard(301, 8, 3), 4);
        assert_eq!(rune.guard(302, 8, 3), 8);
        rune.guard_end = 430;
        assert_eq!(rune.guard(302, 2, 3), 1);
    }
}
