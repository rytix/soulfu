// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Targeted tests of the Castle Town port.
use super::test_room::TestRoom;
use crate::prelude::*;

#[test]
fn castle_town_native_markers_residents_and_shop_doors() {
    let mut room = TestRoom::new();
    room.call("MAPGEN.SETUP", &[]);
    let srf = room.file("TOWN000", SDF_FILE_IS_SRF);
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    room.call("MAPGEN.SETCURRENTROOM", &[0]);
    room.obj_setup();
    assert_eq!(room.map_get(0, MAP_ROOM_SRF), Some(srf as i32));
    room.map_enter_room(srf, walls, 0);
    assert_eq!(room.call("PSHOP.ISDOORSHOP", &[0]), 1);
    let initial_residents = [
        "CNKARMOR", "CNKELDR", "CNKELF", "CNKFARM", "CNKGRDN", "CNKGRDS", "CNKMANC", "CNKMANL", "CNKMARK", "CNKSMTH",
        "CNKTRAV",
    ];
    let mut actors = Vec::new();
    for name in initial_residents {
        let file = room.file(name, SDF_FILE_IS_RUN);
        let actor = (0..MAX_CHARACTER as u32)
            .map(Character::nth)
            .find(|ch| room.is_alive(*ch) && room.object.main_character_script_start[ch.number() as usize] == file)
            .unwrap_or_else(|| panic!("missing resident {name}"));
        println!("{name} starts {:?}, height {}", room.place(actor), room.mem.get(actor.z()));
        assert_eq!(room.mem[actor.team()], TEAM_NEUTRAL);
        actors.push((name, actor, room.place(actor)));
    }
    let doors = room.particles("PSHOP");
    assert_eq!(doors.len(), 6);
    let player = room.spawn_player([0.0, 0.0], 0);
    let window = room.open_status(player);
    room.run(10);
    for door in doors {
        let kind = room.mem[door.misc(7)];
        let [x, y, z] = [room.mem.get(door.x()), room.mem.get(door.y()), room.mem.get(door.z())];
        let floor = room.room_heightmap_height(room.common.roombuffer, x, y);
        println!("shop {kind}: ({x},{y},{z}); floor {floor}");
        assert_eq!(room.mem.get(door.flags()), 0, "door {kind} is not a roof");
        assert!((z - floor).abs() < 1.65, "door {kind} differs from accessible floor: marker={z} floor={floor}");
        room.mem.set(player.x(), x);
        room.mem.set(player.y(), y);
        room.mem.set(player.z(), floor);
        room.mem.set(player.floor_z(), floor);
        room.mem.set(player.goto_x(), x);
        room.mem.set(player.goto_y(), y);
        room.mem.set(window.stat(5), 0);
        let script = room.file("PSHOP", SDF_FILE_IS_RUN);
        room.fast_run_script(script, FAST_FUNCTION_REFRESH, door.ptr());
        let stat = room.mem.get(window.stat(5));
        println!("shop window raw flag {stat}");
        assert_ne!(stat, 0, "door {kind} did not activate");
        if kind < 4 {
            let item = room.mem.item(window.shop_item(0));
            assert_ne!(item, 0, "empty door {kind}");
            let price = room.item.types.get(item as i32).unwrap().price as u16;
            room.mem.set(player.money(), 1000);
            room.mem.set_item(player.item(0), 0);
            room.call_as(window.ptr(), "WSTATUS.ICONSWAP", &[140, 224]);
            assert_eq!(room.mem.item(player.item(0)), item);
            assert_eq!(room.mem.get(player.money()), 1000 - price);
        }
    }
    room.mem.set(player.x(), 0.0);
    room.mem.set(player.y(), 0.0);
    room.mem.set(player.goto_x(), 0.0);
    room.mem.set(player.goto_y(), 0.0);
    let (name, elder, _) = actors.iter().find(|(name, _, _)| *name == "CNKELDR").unwrap();
    let [x, y] = room.place(*elder);
    let z = room.mem.get(elder.z());
    room.mem.set(player.x(), x + 1.0);
    room.mem.set(player.y(), y);
    room.mem.set(player.z(), z);
    assert_eq!(room.call("KZNPC.TALKNEAREST", &[player.ptr() as i32]), 1, "{name}: native dialogue");
    room.run(300);
    for (name, actor, old) in actors {
        let now = room.place(actor);
        let moved = (now[0] - old[0]).hypot(now[1] - old[1]);
        println!("{name} moved {moved:.2} ft");
        assert!(room.is_alive(actor));
        if name == "CNKGRDN" || name == "CNKGRDS" {
            assert!(moved < 0.8, "guard moved: {moved}");
        }
        assert_eq!(room.mem[actor.team()], TEAM_NEUTRAL);
    }
}
