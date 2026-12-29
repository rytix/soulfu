// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Room-local hostile pursuit. Its remembered target is a player slot, not a recycled actor index.
use crate::prelude::*;

#[derive(Clone, Copy)]
pub struct Aggro {
    player: usize,
    retaliating: bool,
}

impl Game {
    fn aggro_eligible(&self, ch: Character) -> bool {
        let team = self.mem[ch.team()];
        self.mem[ch.hits()] > 0
            && (team == TEAM_MONSTER || team == TEAM_EVIL)
            && self.mem.get(ch.owner()) >= MAX_CHARACTER
    }

    fn aggro_player(&self, slot: usize) -> Option<Character> {
        if self.input.player_device_type[slot] == 0 {
            return None;
        }
        let number = self.mem.u16(LOCAL_PLAYER_CHARACTER + 2 * slot as u32);
        if number >= MAX_CHARACTER || self.object.main_character_on[number as usize] == 0 {
            return None;
        }
        let ch = Character::nth(number as u32);
        (self.mem[ch.team()] == TEAM_GOOD
            && self.mem[ch.hits()] > 0
            && self.mem[ch.default_action()] != ACTION_KNOCK_OUT)
            .then_some(ch)
    }

    fn aggro_player_owner(&self, mut attacker: u16) -> Option<usize> {
        // Projectiles already name their owner. Follow an owned pet/summon one
        // level further to the actual local player without accepting another team.
        for _ in 0..3 {
            if attacker >= MAX_CHARACTER || self.object.main_character_on[attacker as usize] == 0 {
                return None;
            }
            let ch = Character::nth(attacker as u32);
            if self.mem[ch.team()] != TEAM_GOOD {
                return None;
            }
            if let Some(slot) = (0..MAX_LOCAL_PLAYER as usize).find(|&slot| self.aggro_player(slot) == Some(ch)) {
                return Some(slot);
            }
            let owner = self.mem.get(ch.owner());
            if owner == attacker {
                return None;
            }
            attacker = owner;
        }
        None
    }

    pub fn aggro_from_damage(&mut self, ch: Character, attacker: u16) {
        if !self.aggro_eligible(ch) {
            return;
        }
        let Some(player) = self.aggro_player_owner(attacker) else { return };
        let old = self.damage.hostile_aggro[ch.number() as usize];
        // The first real attacker can take over a proximity target. Repeated
        // damage from different players doesn't cause targets to oscillate.
        if old.is_some_and(|a| a.retaliating && self.aggro_player(a.player).is_some()) {
            return;
        }
        self.damage.hostile_aggro[ch.number() as usize] = Some(Aggro { player, retaliating: true });
        if let Some(hero) = self.aggro_player(player) {
            self.mem.set(ch.target(), hero.number());
            if matches!(self.mem[ch.action()], ACTION_STAND | ACTION_WALK) {
                self.mem.set(ch.ai_timer(), 1);
            }
        }
    }

    pub fn aggro_from_detection(&mut self, ch: Character, target: u16) {
        if !self.aggro_eligible(ch) {
            return;
        }
        if let Some(player) = (0..MAX_LOCAL_PLAYER as usize)
            .find(|&slot| self.aggro_player(slot).is_some_and(|hero| hero.number() == target))
        {
            self.damage.hostile_aggro[ch.number() as usize] = Some(Aggro { player, retaliating: false });
        }
    }

    /// Keep a living hostile player in the room even on the far side of an
    /// obstacle. Short proximity checks still respect their distance; the
    /// usual following long-range acquisition gets the remembered player.
    pub fn aggro_target(&mut self, ch: Character, radius: f32) -> Option<u16> {
        let index = ch.number() as usize;
        if !self.aggro_eligible(ch) {
            self.damage.hostile_aggro[index] = None;
            return None;
        }
        let mut state = self.damage.hostile_aggro[index]?;
        let hero = if let Some(hero) = self.aggro_player(state.player) {
            hero
        } else {
            let distance = |hero: Character| {
                (self.mem.get(hero.x()) - self.mem.get(ch.x())).hypot(self.mem.get(hero.y()) - self.mem.get(ch.y()))
            };
            let fallback = (0..MAX_LOCAL_PLAYER as usize)
                .filter_map(|slot| self.aggro_player(slot).map(|hero| (slot, hero)))
                .min_by(|(_, a), (_, b)| distance(*a).total_cmp(&distance(*b)));
            let Some((slot, hero)) = fallback else {
                self.damage.hostile_aggro[index] = None;
                return None;
            };
            state.player = slot;
            self.damage.hostile_aggro[index] = Some(state);
            hero
        };
        // A temporary protected player isn't a valid attack target, but
        // the player's identity stays remembered until protection expires.
        if self.mem.get(hero.invincible_timer()) >= 1000 {
            return Some(MAX_CHARACTER);
        }
        if radius < 8.0
            && (self.mem.get(hero.x()) - self.mem.get(ch.x())).hypot(self.mem.get(hero.y()) - self.mem.get(ch.y()))
                > radius
        {
            return Some(MAX_CHARACTER);
        }
        Some(hero.number())
    }
}

// Area IDs follow MAPGEN.SRC/DEFINE.TXT, not their numeric sort order:
// Lower Dungeon (5), Dwarven Mines (6), Tower (13), Abyss (7..10).
fn late_decision_cap(area: i32, flags: i32) -> Option<u16> {
    if flags & (MAP_ROOM_FLAG_TOWN | MAP_ROOM_FLAG_BOSS) as i32 != 0 {
        return None;
    }
    match area {
        5 => Some(18),
        6 => Some(14),
        13 => Some(6),
        7..=10 => Some(5),
        _ => None,
    }
}

impl Game {
    /// Think and reposition sooner in the campaign's late rooms, only after
    /// aggro and while in ordinary locomotion. Attack cooldown and animations
    /// remain owned by their scripts, as do cities, bosses and companions.
    pub fn late_hostile_decision(&mut self, ch: Character) {
        if !self.aggro_eligible(ch)
            || self.damage.hostile_aggro[ch.number() as usize].is_none()
            || !matches!(self.mem[ch.action()], ACTION_STAND | ACTION_WALK)
        {
            return;
        }
        let Some(current) = self.map_get(0, MAP_ROOM_CURRENT) else { return };
        let Some(area) = self.map_get(current, MAP_ROOM_AREA) else { return };
        let Some(flags) = self.map_get(current, MAP_ROOM_FLAGS) else { return };
        if let Some(cap) = late_decision_cap(area, flags) {
            let timer = self.mem.get(ch.ai_timer());
            if timer > cap {
                self.mem.set(ch.ai_timer(), cap);
            }
        }
    }
}

#[cfg(test)]
#[test]
fn late_aggression_preserves_early_towns_and_bosses() {
    for area in [0, 1, 2, 3, 4, 11, 12] {
        assert_eq!(late_decision_cap(area, 0), None);
    }
    assert_eq!(late_decision_cap(5, 0), Some(18));
    assert_eq!(late_decision_cap(6, 0), Some(14));
    assert_eq!(late_decision_cap(13, 0), Some(6));
    for area in 7..=10 {
        assert_eq!(late_decision_cap(area, 0), Some(5));
        assert_eq!(late_decision_cap(area, MAP_ROOM_FLAG_BOSS as i32), None);
        assert_eq!(late_decision_cap(area, MAP_ROOM_FLAG_TOWN as i32), None);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::test_room::TestRoom;

    fn party(room: &mut TestRoom, count: usize) -> Vec<Character> {
        let mut players = vec![room.victim([0.0, 5.0])];
        for slot in 1..count {
            let hero = room.spawn("CPLAYER", [slot as f32 * 10., 20.0], TEAM_GOOD, 0);
            room.make_strong(hero);
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2 * slot as u32, hero.number());
            room.input.player_device_type[slot] = PLAYER_DEVICE_JOYSTICK_1;
            players.push(hero);
        }
        players
    }

    #[test]
    fn actual_damage_beats_nearby_player_and_pursuit_survives_distance() {
        for count in [2usize, 4] {
            let mut room = TestRoom::new();
            let players = party(&mut room, count);
            let enemy = room.creature("CWTPLATE", [0., 0.]);
            let attacker = players[count - 1];
            room.hurt(enemy, attacker, 8);
            assert_eq!(room.aggro_target(enemy, 18.), Some(attacker.number()));
            room.hurt(enemy, players[0], 8);
            assert_eq!(room.aggro_target(enemy, 18.), Some(attacker.number()), "no target jitter");
            room.mem.set(attacker.x(), 40.);
            room.mem.set(attacker.y(), -35.);
            assert_eq!(room.aggro_target(enemy, 18.), Some(attacker.number()), "pursue beyond sight radius");
            room.mem[attacker.hits()] = 0;
            assert_eq!(room.aggro_target(enemy, 18.), Some(players[0].number()), "fallback to living player");
            room.obj_setup();
            assert!(room.damage.hostile_aggro.iter().all(Option::is_none));
        }
    }

    #[test]
    fn projectiles_and_pet_damage_resolve_to_real_owner() {
        for script in ["PARROW", "PMISSILE"] {
            let mut room = TestRoom::new();
            let players = party(&mut room, 2);
            let enemy = room.creature("CWTPLATE", [0., 0.]);
            let owner = players[1];
            let file = room.file(script, SDF_FILE_IS_RUN);
            room.object.global_spawn_team = TEAM_GOOD;
            room.object.global_spawn_owner = owner.number();
            let ptr = room.obj_spawn(PARTICLE, 0., 2., 2., file, MAX_PARTICLE);
            let particle = Particle::from_ptr(ptr).expect("real projectile");
            room.mem[particle.team()] = TEAM_GOOD;
            room.mem.set(particle.owner(), owner.number());
            room.mem.set(particle.target(), enemy.number());
            room.script.current_object_data = ptr;
            room.damage_target(0, 8, 0);
            assert_eq!(room.aggro_target(enemy, 18.), Some(owner.number()), "{script}");
        }
        let mut room = TestRoom::new();
        let players = party(&mut room, 2);
        let pet = room.spawn("CWUFF", [0., 2.], TEAM_GOOD, 0);
        room.mem.set(pet.owner(), players[1].number());
        let enemy = room.creature("CWTPLATE", [0., 0.]);
        room.hurt(enemy, pet, 8);
        assert_eq!(room.aggro_target(enemy, 18.), Some(players[1].number()));
    }

    #[test]
    fn no_retaliation_for_allies_neutrals_or_zero_damage() {
        let mut room = TestRoom::new();
        let players = party(&mut room, 2);
        for team in [TEAM_NEUTRAL, TEAM_GOOD] {
            let creature = room.spawn("CSQUIRE", [0., 0.], team, 0);
            room.hurt(creature, players[1], 8);
            assert_eq!(room.aggro_target(creature, 18.), None);
        }
        let enemy = room.creature("CWTPLATE", [0., 0.]);
        room.mem[enemy.defense(0)] = 30;
        room.hurt(enemy, players[1], 2);
        assert_eq!(room.aggro_target(enemy, 18.), None);
    }
}
