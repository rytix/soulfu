// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Pulls coins, hearts and dropped items to a player, for the Collector hat of G'nomes.
//!
//! They only come closer.  Touching and taking them is still what their scripts do.

use crate::prelude::*;

const RANGE: f32 = 7.0;
/// In each frame
const SPEED: f32 = 0.08;
/// Already there
const TOUCHING: f32 = 0.1;
/// Nothing is pulled up or down more than this
const HEIGHT: f32 = 1.0;
/// Floors can be this much higher or lower on the way
const STEP_UP: f32 = 0.15;
const FLOOR_CHANGE: f32 = 0.55;
/// How many places of the way are looked at
const PLACES: usize = 28;
const DOOR_SIZE: f32 = 2.0;
/// Like in DEFINE.TXT
const MAX_MONEY: u16 = 1000;

/// What can be pulled, by the script that it has.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Goody {
    Coin,
    Item,
    Heart,
}

/// If something at this place can slide on the floor to the other one.
fn is_way_free(from: [f32; 3], to: [f32; 2], doors: &[[f32; 2]], height: impl Fn(f32, f32) -> f32) -> bool {
    let way = [to[X] - from[X], to[Y] - from[Y]];
    let floor = height(from[X], from[Y]);
    let is_flat = (1..=PLACES).all(|i| {
        let part = i as f32 / PLACES as f32;
        let here = height(from[X] + way[X] * part, from[Y] + way[Y] * part);
        here <= from[Z] + STEP_UP && (here - floor).abs() <= FLOOR_CHANGE
    });
    let is_door_near = |door: &[f32; 2]| {
        let [x, y] = [door[X] - from[X], door[Y] - from[Y]];
        let part = ((x * way[X] + y * way[Y]) / (way[X] * way[X] + way[Y] * way[Y])).clamp(0.0, 1.0);
        length([x - way[X] * part, y - way[Y] * part]) < DOOR_SIZE
    };
    (from[Z] - floor).abs() <= HEIGHT && is_flat && !doors.iter().any(is_door_near)
}

fn length([x, y]: [f32; 2]) -> f32 {
    (x * x + y * y).sqrt()
}

impl Game {
    fn place_of(&self, object: Object) -> [f32; 3] {
        [object.x(), object.y(), object.z()].map(|field| self.mem.get(field))
    }

    /// If it lies there, for anybody to take.
    fn is_settled(&self, part: Particle, goody: Goody) -> bool {
        let flags = self.mem.get(part.flags());
        let is_still = flags & (PART_GRAVITY_ON | PART_WALL_COLLISION_ON | PART_STUCK_ON) == 0;
        // Things without an item only bounce around, and some are about to explode
        let is_item = goody != Goody::Item || self.mem.item(part.item()) != 0 && self.mem.get(part.event_timer()) == 0;
        flags & PART_SLOW_ON != 0 && flags & PART_CHAR_COLLISION_ON != 0 && is_still && is_item
    }

    fn can_take(&self, ch: Character, part: Particle, goody: Goody) -> bool {
        if self.mem[ch.team()] != TEAM_GOOD || self.mem[ch.hits()] == 0 || self.mem.get(ch.ai_timer()) != 0 {
            return false;
        }
        match goody {
            Goody::Coin => self.mem.get(ch.money()) + self.mem[part.number_shown()] as u16 <= MAX_MONEY,
            Goody::Item => self.mem.get(ch.petrify_timer()) == 0 && (0..16).any(|i| self.mem.item(ch.item(i)) == 0),
            Goody::Heart => {
                let is_hurt = self.mem[ch.hits()] < self.mem[ch.hits_max()];
                is_hurt && self.mem[ch.other_flags()] & OTHER_FLAG_NO_HEARTS as u8 == 0
            }
        }
    }

    /// How far a character is, if that isn't too much.
    fn distance_to_goody(&self, ch: Character, part: Particle) -> Option<f32> {
        let [from, to] = [ch.ptr(), part.ptr()].map(|object| self.place_of(Object::at(object)));
        let distance = length([to[X] - from[X], to[Y] - from[Y]]);
        (distance < RANGE && (to[Z] - from[Z]).abs() <= HEIGHT).then_some(distance)
    }

    /// If another player could take it, and is closer.
    fn is_for_somebody_else(&self, ch: Character, part: Particle, goody: Goody, distance: f32) -> bool {
        let players = (0..MAX_LOCAL_PLAYER as u32).map(|i| self.mem.u16(LOCAL_PLAYER_CHARACTER + i * 2));
        let mut others = players
            .filter(|i| *i < MAX_CHARACTER && *i != ch.number() && self.object.main_character_on[*i as usize] != 0)
            .map(|i| Character::nth(i as u32));
        others.any(|other| {
            self.can_take(other, part, goody)
                && self.distance_to_goody(other, part).is_some_and(|closer| closer < distance)
        })
    }

    fn closed_doors(&self) -> Vec<[f32; 2]> {
        let is_there = |i: &u16| self.object.main_character_on[*i as usize] != 0;
        (0..MAX_CHARACTER)
            .filter(is_there)
            .map(|i| Character::nth(i as u32))
            .filter(|ch| self.mem[ch.more_flags()] & MORE_FLAG_DOOR != 0)
            // Open ones lie on the floor
            .filter(|ch| self.mem[ch.default_action()] != ACTION_KNOCK_OUT)
            .map(|ch| [self.mem.get(ch.x()), self.mem.get(ch.y())])
            .collect()
    }
}

// ---- what the scripts ask for

impl Game {
    /// Pulls everything that this character can take, for a frame.
    pub fn pull_goodies(&mut self, character: i32) {
        let ch = Character::from_ptr(self.character_by_number(character));
        let Some(ch) = ch else { return };
        let goodies =
            [("PCOIN", Goody::Coin), ("PDROP", Goody::Item), ("PHEART", Goody::Heart)].map(|(name, goody)| {
                let index = self.sdf_find_filetype(name, SDF_FILE_IS_RUN);
                (if index == NULL { NULL } else { self.sdf_index_get_data(index) }, goody)
            });
        let doors = self.closed_doors();
        for i in (0..MAX_PARTICLE).filter(|i| self.object.main_particle_on[*i as usize] != 0).collect::<Vec<_>>() {
            let script = self.object.main_particle_script_start[i as usize];
            let Some((_, goody)) = goodies.iter().find(|(file, _)| *file == script && script != NULL) else { continue };
            let (part, goody) = (Particle::nth(i as u32), *goody);
            let Some(distance) = self.distance_to_goody(ch, part).filter(|distance| *distance > TOUCHING) else {
                continue;
            };
            if !self.is_settled(part, goody)
                || !self.can_take(ch, part, goody)
                || self.is_for_somebody_else(ch, part, goody, distance)
            {
                continue;
            }
            let from = self.place_of(Object::at(part.ptr()));
            let to = [self.mem.get(ch.x()), self.mem.get(ch.y())];
            let height = |x: f32, y: f32| self.room_heightmap_height(self.common.roombuffer, x, y);
            if is_way_free(from, to, &doors, height) {
                let step = f32::min(SPEED / distance, 1.0);
                self.mem.set(part.x(), from[X] + (to[X] - from[X]) * step);
                self.mem.set(part.y(), from[Y] + (to[Y] - from[Y]) * step);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walls_steps_and_doors_are_in_the_way() {
        let from = [0.0, 0.0, 0.2];
        let to = [6.0, 0.0];
        let flat = |_: f32, _: f32| 0.0;
        assert!(is_way_free(from, to, &[], flat));
        assert!(is_way_free(from, to, &[[3.0, 2.5], [-3.0, 0.0], [9.0, 0.0]], flat));
        assert!(!is_way_free(from, to, &[[3.0, 1.0]], flat));
        assert!(!is_way_free(from, to, &[], |x, _| if (2.0..2.5).contains(&x) { 5.0 } else { 0.0 }), "a wall");
        assert!(!is_way_free(from, to, &[], |x, _| if x > 3.0 { -1.0 } else { 0.0 }), "a hole");
        assert!(is_way_free(from, to, &[], |x, _| x * 0.05), "a small slope");
        assert!(!is_way_free([0.0, 0.0, 3.0], to, &[], flat), "it's in the air");
    }
}
