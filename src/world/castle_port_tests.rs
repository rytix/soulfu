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

#[test]
fn castle_gate_passage_on_foot_and_on_vehicles() {
    for vehicle in [None, Some("CKART"), Some("CCOPTER")] {
        let (mut room, player) = super::forest_tests::new_map();
        let city_file = room.file("TOWN000", SDF_FILE_IS_SRF);
        let city = (0..room.map.num_map_room as i32)
            .find(|n| room.map_get(*n, MAP_ROOM_SRF) == Some(city_file as i32))
            .unwrap();
        let neighbors = super::forest_tests::neighbors(&room, city);
        assert_eq!(neighbors.len(), 2);
        for from in neighbors {
            let arena = room.file("ARENA000", SDF_FILE_IS_SRF);
            if room.map_get(from, MAP_ROOM_SRF) == Some(arena as i32) {
                // The arena now needs the guard's consent, including for vehicle routes.
                room.call("MAPGEN.SETCURRENTROOM", &[city]);
                let gate = Character::from_ptr(room.call("ARENAQ.FINDARENAGATE", &[]) as u32).unwrap();
                let door = (room.mem[gate.equip_colors(0)] & 15) as i32;
                assert!(!room.map_door_is_open(door));
                let guard_script = room.file("CNKGRDS", SDF_FILE_IS_RUN);
                let guard = (0..MAX_CHARACTER as u32)
                    .map(Character::nth)
                    .find(|ch| {
                        room.is_alive(*ch)
                            && room.object.main_character_script_start[ch.number() as usize] == guard_script
                    })
                    .unwrap();
                let [x, y] = room.place(guard);
                let z = room.mem.get(guard.z());
                room.mem.set(player.x(), x - 1.0);
                room.mem.set(player.y(), y);
                room.mem.set(player.z(), z);
                assert_eq!(room.call("ARENAQ.CONFIRM", &[player.ptr() as i32, guard.ptr() as i32]), 1);
                room.run(54);
                assert!(room.map_door_is_open(door));
                assert_eq!(room.mem[gate.default_action()], ACTION_KNOCK_OUT);
            }
            room.call("MAPGEN.SETCURRENTROOM", &[from]);
            let carrier = if let Some(script) = vehicle {
                room.object.global_spawn_owner = player.number();
                let mount = room.spawn(script, room.place(player), TEAM_GOOD, 0);
                room.mem.set(mount.owner(), player.number());
                room.mount(player, mount);
                // A test mount establishes the links; use the same saddle and riding
                // action that a player jumping on this vehicle acquires in collision.
                let model = room.model_slot_get_ptr(mount.base_model().ptr());
                room.render_fill_temp_character_bone_number(model);
                let saddle = room.character.temp_character_bone_number[SADDLE_BONE];
                assert_ne!(saddle, 255);
                room.mem[player.bone()] = saddle;
                room.mem[player.action()] = ACTION_RIDE;
                room.mem[player.default_action()] = ACTION_RIDE;
                mount
            } else {
                player
            };
            room.call("CDOOR.CHANGEROOM", &[city, 0]);
            let start = room.place(carrier);
            let floor = |room: &TestRoom, [x, y]: [f32; 2]| room.room_heightmap_height(room.common.roombuffer, x, y);
            println!(
                "{vehicle:?} gate {from}: {start:?}, z={}, floor={}",
                room.mem.get(carrier.z()),
                floor(&room, start)
            );
            assert!((room.mem.get(carrier.z()) - floor(&room, start)).abs() < 1.5, "arrival on wrong level");
            room.run(75);
            assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(city));
            assert!(room.is_alive(carrier));
            if vehicle.is_some() {
                assert_eq!(room.mem.get(player.mount()), carrier.number());
                assert_eq!(room.mem.get(carrier.rider()), player.number());
            }
            let gate_script = room.file("CDOOR", SDF_FILE_IS_RUN);
            let gate = (0..MAX_CHARACTER as u32)
                .map(Character::nth)
                .filter(|ch| {
                    room.is_alive(*ch) && room.object.main_character_script_start[ch.number() as usize] == gate_script
                })
                .min_by(|a, b| {
                    let dist = |ch: Character| {
                        let [x, y] = room.place(ch);
                        (x - start[0]).hypot(y - start[1])
                    };
                    dist(*a).total_cmp(&dist(*b))
                })
                .unwrap();
            let gate_position = room.place(gate);
            let inward = [room.mem.get(gate.front_x()), room.mem.get(gate.front_y())];
            let goal = [gate_position[0] + inward[0] * 24.0, gate_position[1] + inward[1] * 24.0];
            let outward = [gate_position[0] - inward[0] * 5.0, gate_position[1] - inward[1] * 5.0];
            let mut last = floor(&room, start);
            for j in 0..120 {
                let t = j as f32 / 119.0;
                let point = [goal[0] + t * (outward[0] - goal[0]), goal[1] + t * (outward[1] - goal[1])];
                let z = floor(&room, point);
                if j > 0 {
                    assert!((last - z).abs() < 1.0, "blocked approach at {point:?}: {last} -> {z}");
                }
                assert!((-3.0..5.0).contains(&z), "approach has invalid floor at {point:?}: {z}");
                last = z;
            }
            for _ in 0..360 {
                let pos = room.place(carrier);
                let way = [goal[0] - pos[0], goal[1] - pos[1]];
                let distance = way[0].hypot(way[1]);
                if distance < 2.0 {
                    break;
                }
                if vehicle == Some("CKART") {
                    room.input.player_device_controls_active[0] = 1;
                    room.display.map_side_xy = [-inward[1], inward[0]];
                    room.point([0.0, -1.0]);
                    room.character_local_player_control();
                    room.run(1);
                } else {
                    room.point(way.map(|v| v / distance));
                    room.play(1);
                }
            }
            let pos = room.place(carrier);
            println!("{vehicle:?} reached {pos:?}, goal {goal:?}");
            assert!((goal[0] - pos[0]).hypot(goal[1] - pos[1]) < 3.0, "can't enter town");
            room.point([0.0; 2]);
            room.run(35);
            if vehicle == Some("CKART") {
                let back = room.mem.get(gate.spin()).wrapping_add(32768);
                room.mem.set(carrier.spin(), back);
                room.mem.set(carrier.velocity_x(), 0.0);
                room.mem.set(carrier.velocity_y(), 0.0);
            }
            for _ in 0..500 {
                let pos = room.place(carrier);
                let way = [outward[0] - pos[0], outward[1] - pos[1]];
                let distance = way[0].hypot(way[1]);
                if vehicle == Some("CKART") {
                    room.input.player_device_controls_active[0] = 1;
                    room.display.map_side_xy = [inward[1], -inward[0]];
                    room.point([0.0, -1.0]);
                    room.character_local_player_control();
                    room.run(1);
                } else {
                    room.point(way.map(|v| v / distance.max(0.001)));
                    room.play(1);
                }
                if room.map_get(0, MAP_ROOM_CURRENT) != Some(city) {
                    break;
                }
            }
            room.point([0.0; 2]);
            assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(from), "can't return through gate");
            if vehicle.is_some() {
                assert!(room.is_alive(carrier));
                room.dismount_from(carrier);
                room.object.main_character_on[carrier.number() as usize] = 0;
            }
        }
    }
}
