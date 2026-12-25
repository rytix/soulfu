// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Tests of the two dragons at the end of the Abyss (`BOSS000.SRF`, `PTWINS.SRC` and `MAPGEN.SRC`).

use super::test_room::TestRoom;
use crate::prelude::*;

const TWINS: [i32; 2] = [7, 8];

fn room_data(number: u32) -> Ptr {
    MAP_ROOM_DATA + number * 40
}

fn neighbors(room: &TestRoom, number: u32) -> Vec<u16> {
    let next = (0..5).map(|door| room.mem.u16(room_data(number) + 14 + door * 2));
    next.filter(|other| *other < room.map.num_map_room).collect()
}

/// A new map, and a player who just came into the arena at its end.
struct Arena {
    room: TestRoom,
    player: Character,
    number: u16,
    /// The only room next to it
    outside: u16,
    /// Where the player came in, far from the switch
    entrance: [f32; 2],
}

fn new_arena() -> Arena {
    let mut room = TestRoom::new();
    room.call("MAPGEN.SETUP", &[]);
    let number = room.map.num_map_room - 1;
    let outside = neighbors(&room, number as u32)[0];
    room.call("MAPGEN.SETCURRENTROOM", &[outside as i32]);
    let player = room.spawn_player([0.0, 0.0], 0);
    let mut arena = Arena { room, player, number, outside, entrance: [0.0; 2] };
    arena.enter(number);
    arena
}

impl Arena {
    fn enter(&mut self, number: u16) {
        self.room.call("CDOOR.CHANGEROOM", &[number as i32, 0]);
        // Some steps from the gate
        self.room.run(1);
        let [x, y] = self.room.place(self.player);
        self.entrance = [x * 0.8, y * 0.8];
        self.wait(80);
    }

    fn stay_away(&mut self) {
        self.stand(self.entrance);
        self.room.mem[self.player.hits()] = 200;
    }

    /// The player would walk through the gate as soon as it opens.
    fn wait(&mut self, frames: u32) {
        for _ in 0..frames {
            self.stay_away();
            self.room.run(1);
        }
    }

    fn stand(&mut self, [x, y]: [f32; 2]) {
        self.room.mem.set(self.player.x(), x);
        self.room.mem.set(self.player.y(), y);
    }

    fn step_on_the_switch(&mut self) {
        let trap = self.room.particles("PTRAP")[0];
        self.stand([self.room.mem.get(trap.x()), self.room.mem.get(trap.y())]);
        self.room.run(60);
        self.stay_away();
    }

    fn characters(&self, script: &str) -> Vec<Character> {
        let file = self.room.file(script, SDF_FILE_IS_RUN);
        let scripts = &self.room.object.main_character_script_start;
        let all = (0..MAX_CHARACTER as u32).map(Character::nth);
        all.filter(|ch| self.room.is_alive(*ch) && scripts[ch.number() as usize] == file).collect()
    }

    fn dragons(&self) -> Vec<Character> {
        self.characters("CDRAGON")
    }

    fn gate_is_open(&self) -> bool {
        let doors = self.characters("CDOOR");
        assert_eq!(doors.len(), 1, "the arena has one way in");
        self.room.mem[doors[0].default_action()] == ACTION_KNOCK_OUT
    }

    /// Which of the two dragons the map takes for defeated.
    fn defeated(&mut self) -> [i32; 2] {
        let number = self.number as i32;
        TWINS.map(|object| self.room.map_get(number | object << 16, MAP_ROOM_DEFEATED_CHARACTER).unwrap())
    }

    fn defeat(&mut self, dragon: Character) {
        self.room.damage_character(dragon.number(), 0, 32000, 0, TEAM_GOOD);
        self.wait(60);
    }

    fn said(&self, text: &str) -> bool {
        (0..16).any(|line| self.room.mem.str(self.room.message_line(line)).contains(text))
    }
}

#[test]
fn the_dragons_wait_until_somebody_finds_the_switch() {
    let mut arena = new_arena();
    assert!(arena.dragons().is_empty());
    assert!(!arena.gate_is_open());
    assert_eq!(arena.defeated(), [0, 0]);
    assert!(arena.said("Cross the bridge"));

    arena.step_on_the_switch();
    assert_eq!(arena.dragons().len(), 2);
    assert_eq!(arena.defeated(), [0, 0]);
}

#[test]
fn the_gate_opens_when_both_are_defeated() {
    let mut arena = new_arena();
    arena.step_on_the_switch();
    let dragons = arena.dragons();
    arena.defeat(dragons[0]);
    assert_eq!(arena.defeated().iter().sum::<i32>(), 1);
    assert!(arena.said("One dragon is left"));
    arena.wait(120);
    assert!(!arena.gate_is_open());

    arena.defeat(dragons[1]);
    assert_eq!(arena.defeated(), [1, 1]);
    assert!(arena.said("The Abyss is clear"));
    arena.wait(120);
    assert!(arena.gate_is_open());
}

#[test]
fn defeated_dragons_do_not_come_back() {
    let mut arena = new_arena();
    let [inside, outside] = [arena.number, arena.outside];
    arena.step_on_the_switch();
    arena.defeat(arena.dragons()[0]);
    let before = arena.defeated();
    arena.enter(outside);
    assert_eq!(arena.defeated(), before, "the map remembers");
    arena.enter(inside);
    assert_eq!(arena.defeated(), before);
    arena.step_on_the_switch();
    assert_eq!(arena.dragons().len(), 1);

    arena.defeat(arena.dragons()[0]);
    arena.enter(outside);
    arena.room.message_reset();
    arena.enter(inside);
    arena.wait(120);
    assert_eq!(arena.defeated(), [1, 1]);
    assert!(arena.dragons().is_empty() && arena.gate_is_open());
    assert!(!arena.said("Cross the bridge"));
}

#[test]
fn leaving_before_the_switch_keeps_both() {
    let mut arena = new_arena();
    let [inside, outside] = [arena.number, arena.outside];
    arena.enter(outside);
    assert_eq!(arena.defeated(), [0, 0]);
    arena.enter(inside);
    arena.step_on_the_switch();
    assert_eq!(arena.dragons().len(), 2);
}

#[test]
fn every_map_ends_with_the_arena() {
    let mut room = TestRoom::new();
    let arena = room.file("BOSS000", SDF_FILE_IS_SRF);
    let stairs = room.file("ABYSS000", SDF_FILE_IS_SRF);
    for seed in 0..6 {
        // It's where MAPGEN gets its seed from
        room.engine.main_video_frame = 1000 + seed * 77;
        room.call("MAPGEN.SETUP", &[]);
        let last = room.map.num_map_room as u32 - 1;
        let is = |room: &TestRoom, number: u32, file: Ptr| room.model_slot_get_ptr(room_data(number)) == file;
        let arenas: Vec<u32> = (0..=last).filter(|number| is(&room, *number, arena)).collect();
        assert_eq!(arenas, [last]);
        assert_ne!(room.mem[room_data(last) + 13] & MAP_ROOM_FLAG_BOSS, 0);
        let next = neighbors(&room, last);
        assert_eq!(next.len(), 1);
        assert_eq!(room.mem[room_data(next[0] as u32) + 12], room.mem[room_data(last) + 12], "same level");
        assert!(!is(&room, next[0] as u32, stairs));
    }
}
