// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Tests of the Forest with its scripts, in a complete map.

use super::test_room::TestRoom;
use crate::prelude::*;

const AREA_FOREST: i32 = 11;

pub(super) fn neighbors(room: &TestRoom, number: i32) -> Vec<i32> {
    let data = MAP_ROOM_DATA + number as u32 * 40;
    let next = (0..5).map(|door| room.mem.u16(data + 14 + door * 2) as i32);
    next.filter(|other| *other < room.map.num_map_room as i32).collect()
}

fn nearest_door(room: &TestRoom, [x, y]: [f32; 2]) -> Character {
    let script = room.file("CDOOR", SDF_FILE_IS_RUN);
    let all = (0..MAX_CHARACTER as u32).map(Character::nth);
    let doors =
        all.filter(|ch| room.is_alive(*ch) && room.object.main_character_script_start[ch.number() as usize] == script);
    let distance = |ch: &Character| (room.place(*ch)[X] - x).hypot(room.place(*ch)[Y] - y);
    doors.min_by(|a, b| distance(a).total_cmp(&distance(b))).unwrap()
}

/// A new map, with a player.
pub(super) fn new_map() -> (TestRoom, Character) {
    let mut room = TestRoom::new();
    room.call("MAPGEN.SETUP", &[]);
    let player = room.spawn_player([0.0, 0.0], 0);
    (room, player)
}

pub(super) fn forest_rooms(room: &mut TestRoom) -> Vec<i32> {
    let all = 0..room.map.num_map_room as i32;
    all.filter(|number| room.map_get(*number, MAP_ROOM_AREA) == Some(AREA_FOREST)).collect()
}

/// So that nobody attacks the player.
fn remove_monsters(room: &mut TestRoom) {
    for ch in (0..MAX_CHARACTER as u32).map(Character::nth) {
        if room.is_alive(ch) && room.mem[ch.team()] == TEAM_MONSTER {
            room.object.main_character_on[ch.number() as usize] = 0;
        }
    }
}

/// Comes from each room into the ones next to it, and walks back through the same gate.
#[test]
fn every_gate_can_be_used() {
    let (mut room, player) = new_map();
    // The gates behind the bosses open after their defeat
    room.map.forest_quest.set_stage(3, 2);
    room.map.forest_quest.set_stage(4, 2);
    let rooms = forest_rooms(&mut room);
    assert_eq!(rooms.len(), 18);
    for number in rooms {
        for from in neighbors(&room, number) {
            let gate = format!("from room {from} to {number}");
            room.call("MAPGEN.SETCURRENTROOM", &[from]);
            room.call("CDOOR.CHANGEROOM", &[number, 0]);
            remove_monsters(&mut room);
            let start = room.place(player);
            let floor = |room: &TestRoom, [x, y]: [f32; 2]| room.room_heightmap_height(room.common.roombuffer, x, y);
            assert!((room.mem.get(player.z()) - floor(&room, start)).abs() < 1.0, "{gate}: not on the ground");
            // Doors ignore them for a second, and nothing pushes them back
            room.run(70);
            let [x, y] = room.place(player);
            assert!((x - start[X]).hypot(y - start[Y]) < 1.0, "{gate}: doesn't stay there");
            assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(number), "{gate}");

            // Out again, like a player who aims at the gate
            let gate_at = nearest_door(&room, [x, y]);
            let spin = room.mem.get(player.spin());
            room.mem.set(player.spin(), spin.wrapping_add(32768));
            for _ in 0..200 {
                let [x, y] = room.place(player);
                let out = [-room.mem.get(gate_at.front_x()), -room.mem.get(gate_at.front_y())];
                let behind = [0, 1].map(|axis| room.place(gate_at)[axis] + out[axis] * 8.0);
                let way = [behind[X] - x, behind[Y] - y];
                room.point(way.map(|i| i / way[X].hypot(way[Y])));
                room.play(1);
                if room.map_get(0, MAP_ROOM_CURRENT) != Some(number) {
                    break;
                }
            }
            room.point([0.0; 2]);
            assert_eq!(
                room.map_get(0, MAP_ROOM_CURRENT),
                Some(from),
                "{gate}: no way back, at {:?}",
                room.place(player)
            );
        }
    }
}

fn base_model(room: &TestRoom, ch: Character) -> Ptr {
    room.model_slot_get_ptr(ch.base_model().ptr())
}

pub(super) fn damage(room: &mut TestRoom, target: Character) {
    room.damage_character(target.number(), 0, 32000, 0, TEAM_GOOD);
}

#[test]
fn its_containers_look_different_until_they_are_gone() {
    let mut room = TestRoom::new();
    let looks = [
        ("CELBARR", "ELBARREL", "ELBARBK"),
        ("CELURN", "ELURN", "ELURNBK"),
        ("CELCRATE", "ELCRATE", "ELCRATBK"),
        ("CELCLAY", "ELCLAY", "ELCLAYBK"),
        ("CELCHEST", "ELCHBASE", "ELCHSTBK"),
    ];
    for (script, whole, broken) in looks {
        // Without a trap
        let ch = room.spawn(script, [0.0, 0.0], TEAM_NEUTRAL, 64);
        assert_eq!(base_model(&room, ch), room.file(whole, SDF_FILE_IS_RDY), "{script}");
        room.run(30);
        damage(&mut room, ch);
        assert_eq!(base_model(&room, ch), room.file(broken, SDF_FILE_IS_RDY), "{script}");
        room.run(400);
        assert!(!room.is_alive(ch), "{script} fades away");
    }
}

#[test]
fn its_city_has_shops_at_the_doors() {
    let (mut room, player) = new_map();
    let window = room.open_status(player);
    room.call("MAPGEN.SETUP", &[]);
    let rooms = forest_rooms(&mut room);
    let city = rooms.into_iter().find(|number| {
        let srf = room.map_get(*number, MAP_ROOM_SRF).unwrap() as Ptr;
        room.forest_room_number(srf) == Some(0)
    });
    let city = city.unwrap();
    room.call("MAPGEN.SETCURRENTROOM", &[neighbors(&room, city)[0]]);

    // Players come back to life in the middle of it
    room.call("CDOOR.CHANGEROOM", &[city, 1]);
    let floor = room.room_heightmap_height(room.common.roombuffer, 0.0, 0.0);
    assert_eq!(room.place(player), [0.0; 2]);
    assert!((room.mem.get(player.z()) - floor).abs() < 0.1);

    let shops = room.particles("PSHOP");
    assert_eq!(shops.len(), 4);
    room.run(10);
    let first_item = |room: &TestRoom| room.mem[window.ptr() + 140];
    assert_eq!(first_item(&room), 0, "nobody is at a door");
    let mut goods = vec![];
    for shop in shops {
        let [x, y, z] = [shop.x(), shop.y(), shop.z()].map(|place| room.mem.get(place));
        room.mem.set_floats(player.ptr(), &[x + 1.0, y, z]);
        room.run(10);
        assert_eq!(room.mem.get(player.z()).max(z + 1.65), z + 1.65, "not on a roof");
        goods.push(first_item(&room));
        // The window closes the shop when they leave
        room.mem.set_floats(player.ptr(), &[0.0, 0.0, floor]);
        room.call_as(window.ptr(), "WSTATUS.REFRESH", &[]);
        room.run(10);
    }
    goods.sort();
    goods.dedup();
    assert_eq!(goods.len(), 4, "{goods:?}");
}
