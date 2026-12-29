// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Checks of the dwarven fortress using the native room builder.
use super::test_room::TestRoom;
use crate::prelude::*;

#[test]
fn dwarf_city_native_paths() {
    for seed in [0, 19, 101, 7331] {
        let mut room = TestRoom::new();
        room.engine.main_video_frame = seed;
        room.call("MAPGEN.SETUP", &[]);
        let player = room.spawn_player([0.0, 0.0], 0);
        let srf = room.file("MINESTN0", SDF_FILE_IS_SRF);
        let number = (0..room.map.num_map_room as i32)
            .find(|&n| room.map_get(n, MAP_ROOM_SRF) == Some(srf as i32))
            .expect("city in campaign");
        let neighbors = super::forest_tests::neighbors(&room, number);
        assert_eq!(neighbors.len(), 2, "both original gates");
        for from in neighbors {
            room.call("MAPGEN.SETCURRENTROOM", &[from]);
            room.call("CDOOR.CHANGEROOM", &[number, 0]);
            let start = room.place(player);
            let floor = room.room_heightmap_height(room.common.roombuffer, start[X], start[Y]);
            println!("from {from}: {start:?}, z={}, floor={floor}", room.mem.get(player.z()));
            assert!((room.mem.get(player.z()) - floor).abs() < 1.0, "spawn floor");
            room.run(70);
            // The approved V33 statue is a native actor, attached to its carved pedestal.
            let statue_script = room.file("CDWFSTAT", SDF_FILE_IS_RUN);
            let statues = (0..MAX_CHARACTER as u32)
                .map(Character::nth)
                .filter(|ch| {
                    room.is_alive(*ch) && room.object.main_character_script_start[ch.number() as usize] == statue_script
                })
                .collect::<Vec<_>>();
            assert_eq!(statues.len(), 1, "one Hall sculpture after the native gate transition");
            assert_eq!(room.model_slot_get_ptr(statues[0].base_model().ptr()), room.file("DWFSTAT", SDF_FILE_IS_RDY));
            let script = room.file("CDOOR", SDF_FILE_IS_RUN);
            let gate = (0..MAX_CHARACTER as u32)
                .map(Character::nth)
                .filter(|&ch| {
                    room.is_alive(ch) && room.object.main_character_script_start[ch.number() as usize] == script
                })
                .min_by(|&a, &b| {
                    let d = |ch| {
                        let [x, y] = room.place(ch);
                        (x - start[X]).hypot(y - start[Y])
                    };
                    d(a).total_cmp(&d(b))
                })
                .unwrap();
            let direction = [-room.mem.get(gate.front_x()), -room.mem.get(gate.front_y())];
            let gate_position = room.place(gate);
            let inside = [gate_position[X] - direction[X] * 18.0, gate_position[Y] - direction[Y] * 18.0];
            // Sample the terrain along the native entrance. It must not abruptly rise.
            let mut zlast = floor;
            for t in 0..72 {
                let f = t as f32 / 71.0;
                let pt = [start[X] + (inside[X] - start[X]) * f, start[Y] + (inside[Y] - start[Y]) * f];
                let z = room.room_heightmap_height(room.common.roombuffer, pt[X], pt[Y]);
                assert!((z - zlast).abs() < 1.5, "blocked entrance at {pt:?} {zlast} -> {z}");
                zlast = z;
            }
            for _ in 0..200 {
                let [x, y] = room.place(player);
                let way = [gate_position[X] + direction[X] * 8.0 - x, gate_position[Y] + direction[Y] * 8.0 - y];
                room.point(way.map(|i| i / way[X].hypot(way[Y])));
                room.play(1);
                if room.map_get(0, MAP_ROOM_CURRENT) != Some(number) {
                    break;
                }
            }
            room.point([0.0; 2]);
            assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(from), "gate return");
            assert_eq!(room.map.dwarf_siege.stage(), 0);
        }
        println!("seed {seed}: both actual fortress entrance/exit paths");
    }
}

#[test]
fn dwarf_city_internal_passages_and_shopfronts() {
    let mut room = TestRoom::new();
    let srf = room.file("MINESTN0", SDF_FILE_IS_SRF);
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    room.map_enter_room(srf, walls, -1);
    let height = |room: &TestRoom, x: f32, y: f32| room.room_heightmap_height(room.common.roombuffer, x, y);
    for x in [4.0, 5.5, 7.5, 9.0] {
        for side in [-1.0, 1.0] {
            for j in 0..100 {
                let y = side * (22.0 + j as f32 * 0.25);
                let z = height(&room, x, y);
                assert!((-14.7..-13.0).contains(&z), "arch at {x},{y}: {z}");
            }
        }
    }
    let player = room.spawn_player([6., -43.], 0);
    let window = room.open_status(player);
    let move_to = |room: &mut TestRoom, target: [f32; 2]| {
        for _ in 0..240 {
            let [x, y] = room.place(player);
            let way = [target[0] - x, target[1] - y];
            let dist = way[0].hypot(way[1]);
            if dist < 1.0 {
                break;
            }
            room.point(way.map(|v| v / dist));
            room.play(1);
        }
        room.point([0.; 2]);
        let [x, y] = room.place(player);
        assert!(
            (x - target[0]).hypot(y - target[1]) < 1.5,
            "blocked moving to {target:?}, ended {x},{y}, z={}",
            room.mem.get(player.z())
        );
    };
    for side in [-1., 1.] {
        let start = [6., side * 43.];
        let floor = height(&room, start[0], start[1]);
        room.mem.set_floats(player.ptr(), &[start[0], start[1], floor]);
        room.run(4);
        move_to(&mut room, [6., side * 22.]);
        move_to(&mut room, start);
    }
    let shops = room.particles("PSHOP");
    assert_eq!(shops.len(), 4);
    let mut board = vec![];
    for shop in shops {
        let [x, y] = [shop.x(), shop.y()].map(|p| room.mem.get(p));
        let sign = if x > 0.0 { -1.0 } else { 1.0 };
        let start = [x + sign * 7., y];
        let target = [x + sign * 4.3, y];
        let z = height(&room, start[0], start[1]);
        println!("shop {x},{y}: start {start:?} floor {z}, near {}", height(&room, target[0], target[1]));
        assert!(z < -12.0);
        room.mem.set_floats(player.ptr(), &[start[0], start[1], z]);
        room.call_as(window.ptr(), "WSTATUS.REFRESH", &[]);
        room.run(4);
        move_to(&mut room, target);
        room.run(35);
        let kind = room.mem[window.ptr() + 29];
        let open = room.mem[window.ptr() + 23];
        println!("shop kind {kind} open {open}");
        assert_ne!(open, 0, "shop inaccessible");
        board.push(kind);
    }
    board.sort();
    assert_eq!(board, vec![8, 9, 10, 11]);
}

#[test]
fn dwarf_residents_walk_but_gate_sentries_stay_at_their_posts() {
    let mut room = TestRoom::new();
    let _player = room.spawn_player([0.0, 0.0], 0);
    room.call("MAPGEN.SETUP", &[]);
    let city = room.file("MINESTN0", SDF_FILE_IS_SRF);
    let city = (0..room.map.num_map_room as i32)
        .find(|&number| room.map_get(number, MAP_ROOM_SRF) == Some(city as i32))
        .unwrap();
    for wave in 1..=5 {
        assert!(room.map.dwarf_siege.advance(wave));
    }
    room.call("MAPGEN.SETCURRENTROOM", &[city]);
    let resident = room.file("CDWFTOWN", SDF_FILE_IS_RUN);
    let residents = (0..MAX_CHARACTER as u32)
        .map(Character::nth)
        .filter(|ch| room.is_alive(*ch) && room.object.main_character_script_start[ch.number() as usize] == resident)
        .collect::<Vec<_>>();
    assert_eq!(residents.len(), 10);
    room.run(5);
    let posts = residents.iter().map(|&ch| room.place(ch)).collect::<Vec<_>>();
    let headings = residents.iter().map(|ch| room.mem.get(ch.spin())).collect::<Vec<_>>();
    let guards = residents.iter().map(|ch| room.mem[ch.equip_colors(0)] == 35).collect::<Vec<_>>();
    assert_eq!(guards.iter().filter(|&&guard| guard).count(), 4);
    let mut farthest = vec![0.0f32; residents.len()];
    for tick in 0..120 {
        room.run(10);
        for (i, &ch) in residents.iter().enumerate() {
            assert!(room.is_alive(ch));
            assert_eq!(room.mem[ch.team()], TEAM_NEUTRAL);
            assert_eq!(room.mem[ch.hits()], 255);
            let [x, y] = room.place(ch);
            let [px, py] = posts[i];
            let distance = (x - px).hypot(y - py);
            farthest[i] = farthest[i].max(distance);
            assert!(distance < 3.6, "resident wandered from the courtyard post: {distance}");
            let floor = room.room_heightmap_height(room.common.roombuffer, x, y);
            let own_floor = room.mem.get(ch.floor_z());
            let object = room.mem[ch.room_object()];
            assert!(
                (floor - own_floor).abs() < 0.7,
                "resident {object} at {x:.2},{y:.2} climbed a prop in tick {tick}: {floor} / {own_floor}"
            );
            assert!((room.mem.get(ch.z()) - own_floor).abs() < 1.0, "resident floating above floor");
            if guards[i] {
                assert!(distance < 0.15, "sentry left the gate");
                assert_eq!(room.mem.get(ch.spin()), headings[i], "sentry turned from the gate");
            }
        }
    }
    for (i, &ch) in residents.iter().enumerate() {
        let object = room.mem[ch.room_object()];
        println!("dwarf {object} walked at most {:.2} feet", farthest[i]);
        if !guards[i] {
            assert!(farthest[i] > 0.7, "resident {object} never walked");
        }
    }
}

// Native fortress geometry, not an invented wall; static regression only until GPU is free.
#[test]
fn dwarf_city_cutaway_preserves_camera_orbit_per_local_view() {
    use crate::graphics::camera::Camera;
    let mut room = TestRoom::new();
    room.engine.play_game_active = true;
    let srf = room.file("MINESTN0", SDF_FILE_IS_SRF);
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    room.map_enter_room(srf, walls, -1);
    let heroes = [room.spawn_player([6., -43.], 0), room.spawn_player([6., 43.], 1)];
    for (i, hero) in heroes.iter().enumerate() {
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, hero.number());
        room.input.player_device_type[i] = PLAYER_DEVICE_KEYBOARD;
        // TestRoom spawns at z=0 before the native room's floor is applied.
        // Establish the actual surface before isolating camera-only changes.
        let [x, y] = room.place(*hero);
        let floor = room.room_heightmap_height(room.common.roombuffer, x, y);
        room.mem.set(hero.z(), floor);
        room.mem.set(hero.floor_z(), floor);
        assert_eq!(room.mem.get(hero.z()), floor);
    }
    assert!(room.room.wizard_camera.as_ref().unwrap().uses_cutaway());
    let mut cutaways = 0;
    for view in [Some(0), Some(1), None] {
        room.split.shown = view;
        let hero = heroes[view.unwrap_or(0)];
        let [x, y] = room.place(hero);
        let floor = room.mem.get(hero.z());
        for yaw in (0..=57344u16).step_by(4096) {
            for pitch in [1800, 4500, 8000] {
                let camera = Camera {
                    turn: [yaw, pitch], turn_add: [0; 2], distance: 35.,
                    wanted_distance: 35., target: [x, y, floor + 3.2],
                };
                room.set_shared_camera(&camera);
                assert_eq!(room.mem.floats::<3>(CAMERA_XYZ), camera.place());
                let cache = room.room.wizard_camera.as_ref().unwrap();
                cutaways += usize::from(!cache.hidden().is_empty());
            }
        }
    }
    assert!(cutaways > 0, "fortress walls must be masked on at least one real camera ray");
    // Drawing-only masks cannot change terrain collision at the actual player location.
    for hero in heroes {
        let [x, y] = room.place(hero);
        let floor = room.room_heightmap_height(room.common.roombuffer, x, y);
        assert!((room.mem.get(hero.z()) - floor).abs() < 1.0);
    }
}

#[test]
fn dwarf_city_stair_rear_gap_has_a_walkable_landing_extension() {
    let mut room = TestRoom::new();
    let srf = room.file("MINESTN0", SDF_FILE_IS_SRF);
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    room.map_enter_room(srf, walls, -1);
    let terrain = |r: &TestRoom, x, y| r.room_heightmap_height(r.common.roombuffer, x, y);
    for ix in 108..136 {
        let x = ix as f32 * 0.25;
        // Native rasterization uses half-open triangle rows at 4 samples/ft.
        // The actual missing floor was y=24.25, old z=-14.272 near x=28.
        // The next row already belongs to existing masonry fascia (slot 28,
        // triangle 76); its source y=24.699 rounds down to y=24.5 and
        // its z=-4.350586 intentionally blocks walking INTO the shop roof.
        let tread = terrain(&room, x, 24.0);
        let closed = terrain(&room, x, 24.25);
        let wall = terrain(&room, x, 24.5);
        assert!((-7.0..-6.5).contains(&closed), "rear gap at {x}: {closed}");
        assert!((tread - closed).abs() < 0.15, "mismatched landing at {x}: {tread} vs {closed}");
        assert!(wall > closed + 1.85, "masonry should stop the player before the roof at {x}: {wall}");
    }
    // Actually try to walk into the former gap beside the stair. The existing
    // higher shop masonry is the end of the path, not a surface to climb onto.
    let player = room.spawn_player([28.5, 22.5], 0);
    let z = terrain(&room, 28.5, 22.5);
    room.mem.set_floats(player.ptr(), &[28.5, 22.5, z, 28.5, 22.5]);
    room.mem.set(player.floor_z(), z);
    room.run(4);
    let mut nearest = room.place(player)[Y];
    for _ in 0..90 {
        let [x, y] = room.place(player);
        let dx = 28.5 - x;
        let dy = 25.0 - y;
        let d = dx.hypot(dy);
        if d > 0.01 {
            room.point([dx / d, dy / d]);
        }
        room.play(1);
        nearest = nearest.max(room.place(player)[Y]);
        assert!(room.mem.get(player.z()) > -9.0, "fell into the rear shop gap");
    }
    room.point([0.0; 2]);
    assert!(nearest > 22.8 && nearest < 24.6, "wrong rear wall contact: {nearest}");
    // Step back out of the dead-end, then traverse the neighboring flight.
    // A trapped player cannot complete both routes using ordinary control.
    for target in [[28.5_f32, 22.0_f32], [32.0, 23.0]] {
        for _ in 0..180 {
            let [x, y] = room.place(player);
            let dx = target[X] - x;
            let dy = target[Y] - y;
            let d = dx.hypot(dy);
            if d < 0.65 {
                break;
            }
            room.point([dx / d, dy / d]);
            room.play(1);
            assert!(room.mem.get(player.z()) > -9.0, "fell while escaping the wall");
        }
        room.point([0.0; 2]);
        let [x, y] = room.place(player);
        assert!((target[X] - x).hypot(target[Y] - y) < 1.25, "trapped near {x},{y}; cannot reach {target:?}");
    }
}
