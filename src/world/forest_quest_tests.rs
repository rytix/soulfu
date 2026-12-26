// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The golems, the bosses and the altars of the Forest, with the scripts of `datadir`.

use super::forest_tests::{damage, forest_rooms, neighbors, new_map};
use super::test_room::TestRoom;
use crate::prelude::*;

const GUARDIAN: i32 = 3;
const JAGUAR: i32 = 4;

const DROPPED: i32 = 1;
const FOUND: i32 = 2;
const PLACED: i32 = 3;

const AWAKE: i32 = 1;
const DEFEATED: i32 = 2;

impl TestRoom {
    fn stage(&self, part: i32) -> i32 {
        self.map.forest_quest.stage(part)
    }

    fn all_of(&self, script: &str) -> Vec<Character> {
        let file = self.file(script, SDF_FILE_IS_RUN);
        let is_it = |ch: &Character| {
            self.is_alive(*ch) && self.object.main_character_script_start[ch.number() as usize] == file
        };
        (0..MAX_CHARACTER as u32).map(Character::nth).filter(is_it).collect()
    }

    fn only(&self, script: &str) -> Character {
        let all = self.all_of(script);
        assert_eq!(all.len(), 1, "{script}");
        all[0]
    }

    fn teleport(&mut self, ch: Character, [x, y]: [f32; 2]) {
        let floor = self.room_heightmap_height(self.common.roombuffer, x, y);
        self.mem.set_floats(ch.ptr(), &[x, y, floor, x, y]);
        self.mem.set_floats(ch.velocity_x().ptr(), &[0.0; 3]);
    }

    /// Hits it until it's defeated.
    fn defeat(&mut self, ch: Character) {
        for _ in 0..200 {
            self.mem.set(ch.invincible_timer(), 0);
            if self.mem[ch.hits()] == 0 {
                return;
            }
            damage(self, ch);
        }
        panic!("it can't be defeated");
    }

    /// Enters the room with this file from one next to it.
    fn enter(&mut self, file: &str) -> i32 {
        let srf = self.file(file, SDF_FILE_IS_SRF);
        let rooms = forest_rooms(self);
        let number = rooms.into_iter().find(|room| self.map_get(*room, MAP_ROOM_SRF) == Some(srf as i32)).unwrap();
        self.enter_room(number);
        number
    }

    fn enter_room(&mut self, number: i32) {
        let from = self.map_get(0, MAP_ROOM_CURRENT).unwrap();
        if !neighbors(self, number).contains(&from) {
            let from = neighbors(self, number)[0];
            self.call("MAPGEN.SETCURRENTROOM", &[from]);
        }
        self.call("CDOOR.CHANGEROOM", &[number, 0]);
        self.run(2);
    }
}

#[test]
fn a_golem_leaves_its_core() {
    let mut room = TestRoom::new();
    let player = room.victim([0.0, 8.0]);
    let golem = room.creature("CJPGOLEM", [0.0, 0.0]);
    let blow = room.frames_until(400, |room| room.hits_lost(player) > 0);
    assert!(blow.is_some_and(|frames| frames > 50), "it walks first: {blow:?}");
    assert_eq!(room.hits_lost(player), 5);

    room.teleport(player, [0.0, 30.0]);
    room.defeat(golem);
    assert_eq!(room.stage(0), DROPPED);
    room.run(60);
    assert!(room.is_alive(golem));
    assert_eq!(room.mem[golem.team()], TEAM_NEUTRAL);
    assert_eq!(room.model_slot_get_ptr(golem.base_model().ptr()), room.file("JCORE", SDF_FILE_IS_RDY));
    damage(&mut room, golem);
    room.run(300);
    assert!(room.is_alive(golem), "nobody can break it");

    let place = room.place(golem);
    room.teleport(player, [place[X] + 1.5, place[Y]]);
    room.run(3);
    assert!(!room.is_alive(golem));
    assert_eq!([0, 1, 2].map(|core| room.stage(core)), [FOUND, 0, 0]);
}

#[test]
fn a_core_waits_until_somebody_takes_it() {
    let (mut room, player) = new_map();
    let number = room.enter("JUNGLE03");
    let golem = room.only("CJPGOLEM");
    assert_eq!(room.mem[golem.equip_colors(0)] >> 6, 1, "the second one");
    room.teleport(player, [-20.0, 0.0]);
    room.defeat(golem);
    room.enter_room(neighbors(&room, number)[0]);
    room.enter_room(number);
    let core = room.only("CJPGOLEM");
    assert_eq!(room.model_slot_get_ptr(core.base_model().ptr()), room.file("JCORE", SDF_FILE_IS_RDY));

    let place = room.place(core);
    room.teleport(player, place);
    room.run(3);
    assert_eq!(room.stage(1), FOUND);
    room.enter_room(neighbors(&room, number)[0]);
    room.enter_room(number);
    assert!(room.all_of("CJPGOLEM").is_empty());
}

/// Walks a player against the gate to a room, and tells whether they left.
fn can_leave(room: &mut TestRoom, player: Character, number: i32, next: i32) -> bool {
    let door = (0..5).find(|door| room.map_get(number | door << 16, MAP_ROOM_NEXT_ROOM) == Some(next)).unwrap();
    let is_it = |ch: &Character| (room.mem[ch.equip_colors(0)] & 15) as i32 == door;
    let gate = room.all_of("CDOOR").into_iter().find(is_it).unwrap();
    let front = [room.mem.get(gate.front_x()), room.mem.get(gate.front_y())];
    let place = room.place(gate);
    room.teleport(player, [0, 1].map(|axis| place[axis] + front[axis] * 6.0));
    room.run(70);
    for _ in 0..200 {
        room.point(front.map(|axis| -axis));
        room.play(1);
        if room.map_get(0, MAP_ROOM_CURRENT) != Some(number) {
            return true;
        }
    }
    room.point([0.0; 2]);
    false
}

#[test]
fn the_guardian_wakes_up_when_all_cores_are_there() {
    let (mut room, player) = new_map();
    room.make_strong(player);
    for core in 0..3 {
        room.map.forest_quest.set_stage(core, FOUND);
    }
    let number = room.enter("JUNGBOS1");
    let guardian = room.only("CJROOTBS");
    let chests = room.all_of("CELCHEST");
    assert_eq!(chests.len(), 6);
    let mut altars = room.all_of("CJALTAR");
    altars.sort_by_key(|altar| room.mem[altar.equip_colors(0)]);
    assert_eq!(altars.len(), 3);
    assert!(altars.iter().all(|altar| room.mem[altar.alpha()] == 0));

    // Neither the chests nor the pile of stones can be hurt
    for ch in chests.iter().chain([&guardian]) {
        damage(&mut room, *ch);
    }
    room.run(20);
    assert!(chests.iter().all(|ch| room.is_alive(*ch) && room.mem[ch.equip_colors(0)] & 32 == 0));
    assert_eq!(room.mem[guardian.team()], TEAM_NEUTRAL);

    for (i, altar) in altars.iter().enumerate() {
        assert_eq!(room.stage(GUARDIAN), 0, "{i}");
        let place = room.place(*altar);
        room.teleport(player, place);
        room.run(3);
        assert_eq!((room.stage(i as i32), room.mem[altar.alpha()]), (PLACED, 255), "{i}");
    }
    room.run(3);
    assert_eq!(room.stage(GUARDIAN), AWAKE);
    damage(&mut room, guardian);
    room.run(200);
    assert_eq!(room.mem[guardian.team()], TEAM_MONSTER);
    assert_eq!((room.mem[guardian.hits()], room.mem[guardian.hits_max()]), (55, 55));

    let experience = room.mem.get(player.experience());
    room.defeat(guardian);
    room.run(120);
    assert_eq!(room.stage(GUARDIAN), DEFEATED);
    assert!(room.mem.get(player.experience()) > experience);
    assert_eq!(room.mem[guardian.team()], TEAM_NEUTRAL, "a pile of stones again");
    room.run(20);
    assert!(chests.iter().all(|ch| room.mem.get(ch.invincible_timer()) < 100));

    // It stays that way
    room.enter_room(neighbors(&room, number)[0]);
    room.enter_room(number);
    room.run(200);
    let guardian = room.only("CJROOTBS");
    assert_eq!(room.mem[guardian.team()], TEAM_NEUTRAL);
}

#[test]
fn the_way_on_is_closed_until_the_boss_is_defeated() {
    let (mut room, player) = new_map();
    room.make_strong(player);
    for (file, boss) in [("JUNGBOS0", JAGUAR), ("JUNGBOS1", GUARDIAN)] {
        let number = room.enter(file);
        let all = neighbors(&room, number);
        let (on, back): (Vec<_>, Vec<_>) = all.into_iter().partition(|next| *next > number);
        assert!(!on.is_empty() && !back.is_empty());
        for next in back {
            assert!(can_leave(&mut room, player, number, next), "{file}: back to {next}");
            room.enter_room(number);
        }
        for next in on {
            assert!(!can_leave(&mut room, player, number, next), "{file}: on to {next}");
            room.map.forest_quest.set_stage(boss, DEFEATED);
            assert!(can_leave(&mut room, player, number, next), "{file}: on to {next} after it");
            room.map.forest_quest.set_stage(boss, 0);
            room.enter_room(number);
        }
    }
}

/// What hits a player in front of the guardian, as the actions of the guardian and the lost hits.
fn attacks_of_the_guardian(room: &mut TestRoom, height: f32) -> Vec<(u8, u8)> {
    room.obj_setup();
    let player = room.victim([0.0, 6.0]);
    room.map.forest_quest.set_stage(GUARDIAN, AWAKE);
    let guardian = room.creature("CJROOTBS", [0.0, 0.0]);
    let mut seen = vec![];
    for _ in 0..900 {
        let before = room.hits_lost(player);
        let action = room.mem[guardian.action()];
        room.run(1);
        if room.hits_lost(player) > before {
            seen.push((action, room.hits_lost(player) - before));
            room.make_strong(player);
        }
        // So that it's always hit in the same place
        room.teleport(player, [0.0, 6.0]);
        room.mem[player.default_action()] = 1;
        let (flags, z) = (room.mem.get(player.flags()), room.mem.get(player.z()));
        room.mem.set(player.z(), z + height);
        let flags = if height > 0.0 { flags & !CHAR_ON_GROUND } else { flags | CHAR_ON_GROUND };
        room.mem.set(player.flags(), flags);
    }
    seen
}

#[test]
fn the_guardian_has_three_attacks() {
    let mut room = TestRoom::new();
    let seen = attacks_of_the_guardian(&mut room, 0.0);
    assert!(seen.len() >= 6, "{seen:?}");
    for (attack, hits) in [(10, 8), (11, 6), (15, 5)] {
        assert!(seen.contains(&(attack, hits)), "{seen:?}");
    }
    assert!(!room.particles("PJWARN").is_empty());

    let in_the_air = attacks_of_the_guardian(&mut room, 1.5);
    assert!(in_the_air.contains(&(10, 8)), "{in_the_air:?}");
    assert!(!in_the_air.iter().any(|(attack, _)| *attack == 15), "who jumps isn't hurt by it: {in_the_air:?}");
}

#[test]
fn the_guardian_does_not_stop_because_of_every_hit() {
    let mut room = TestRoom::new();
    let player = room.victim([0.0, 6.0]);
    room.map.forest_quest.set_stage(GUARDIAN, AWAKE);
    let guardian = room.creature("CJROOTBS", [0.0, 0.0]);
    let attacks = |room: &TestRoom| [10, 11, 15].contains(&room.mem[guardian.action()]);
    let mut interrupted = vec![];
    for _ in 0..2 {
        room.frames_until(300, attacks).unwrap();
        room.hurt(guardian, player, 3);
        room.run(1);
        interrupted.push(!attacks(&room));
    }
    assert_eq!(interrupted, [true, false]);
    assert!(room.mem[guardian.hits()] < room.mem[guardian.hits_max()]);
}

#[test]
fn the_jaguar_comes_when_somebody_enters_the_arena() {
    let (mut room, player) = new_map();
    room.make_strong(player);
    let number = room.enter("JUNGBOS0");
    let hidden = |room: &TestRoom| room.all_of("CELCHEST").iter().filter(|ch| room.mem[ch.alpha()] == 0).count();
    assert_eq!((room.all_of("CELCHEST").len(), hidden(&room)), (7, 3));
    room.run(100);
    assert!(room.all_of("CSOVJAG").is_empty());

    let gate = room.only("CJAGGAT");
    let place = room.place(gate);
    room.teleport(player, place);
    room.run(8);
    let jaguar = room.only("CSOVJAG");
    assert!(room.distance(jaguar, player) > 20.0);
    let before = room.place(jaguar);
    room.run(130);
    assert_eq!(room.hits_lost(player), 0, "the first jump is only for show");
    let after = room.place(jaguar);
    assert!((after[X] - before[X]).hypot(after[Y] - before[Y]) > 4.0, "{before:?} {after:?}");
    assert!(room.frames_until(900, |room| room.hits_lost(player) > 0).is_some());

    // It isn't there anymore after the players leave, and the next time it comes again
    room.enter_room(neighbors(&room, number)[0]);
    room.enter_room(number);
    assert!(room.all_of("CSOVJAG").is_empty());
    let place = room.place(room.only("CJAGGAT"));
    room.teleport(player, place);
    room.run(200);
    let jaguar = room.only("CSOVJAG");
    room.defeat(jaguar);
    assert_eq!(room.stage(JAGUAR), 0, "not before the end of its show");
    room.run(500);
    assert!(!room.is_alive(jaguar));
    assert_eq!((room.stage(JAGUAR), hidden(&room)), (DEFEATED, 0));
    room.enter_room(neighbors(&room, number)[0]);
    room.enter_room(number);
    let place = room.place(room.only("CJAGGAT"));
    room.teleport(player, place);
    room.run(30);
    assert!(room.all_of("CSOVJAG").is_empty());
    assert_eq!(hidden(&room), 0);
}

#[test]
fn the_jaguar_bites_and_jumps() {
    let mut room = TestRoom::new();
    for (distance, damage, action) in [(5.0, 5, 14), (10.0, 7, 10)] {
        room.obj_setup();
        let player = room.victim([0.0, distance]);
        let jaguar = room.creature("CSOVJAG", [0.0, 0.0]);
        let mut last = 0;
        let mut frames = 0;
        while room.hits_lost(player) == 0 && frames < 300 {
            last = room.mem[jaguar.action()];
            room.run(1);
            frames += 1;
        }
        assert_eq!((room.hits_lost(player), last), (damage, action));
    }
}

#[test]
fn who_jumps_or_leaves_is_not_hurt() {
    let mut room = TestRoom::new();
    let player = room.victim([0.0, 10.0]);
    let jaguar = room.creature("CSOVJAG", [0.0, 0.0]);
    room.frames_until(200, |room| room.mem[jaguar.action()] == 10).unwrap();
    room.teleport(player, [20.0, 10.0]);
    room.run(60);
    assert_eq!(room.hits_lost(player), 0);
    assert!(room.place(jaguar)[Y] > 5.0, "it jumps to the place where they were: {:?}", room.place(jaguar));
}

#[test]
fn prayers_at_the_shrine_give_compassion() {
    let (mut room, player) = new_map();
    room.enter("JUNGSHRN");
    let shrine = room.only("CJALTAR");
    let place = room.place(shrine);
    room.mem[player.virtue(0)] = 20;
    let pray = |room: &mut TestRoom, place| {
        room.teleport(player, place);
        room.mem[player.action()] = 1;
        room.call_for(player, "IPRAY.EFFECT", &[player.ptr() as i32]);
        room.mem[player.virtue(0)]
    };
    assert_eq!(pray(&mut room, [place[X] + 15.0, place[Y] - 10.0]), 20, "too far away");
    assert_eq!(pray(&mut room, [place[X] + 2.0, place[Y]]), 255);
}
