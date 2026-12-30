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

/// Both shops previously had a real 7.515ft drop behind the rear fascia.
/// A player can jump over the fascia, so a blocker on its near edge is
/// insufficient. The entire enclosed strip must be a solid native floor.
#[test]
fn dwarf_city_both_stair_pockets_are_filled_to_the_rear_rampart() {
    let mut room=TestRoom::new();
    let srf=room.file("MINESTN0",SDF_FILE_IS_SRF);
    let walls=room.file("WALLSET0",SDF_FILE_IS_DDD);
    room.map_enter_room(srf,walls,-1);
    let height=|r:&TestRoom,x:f32,y:f32|r.room_heightmap_height(r.common.roombuffer,x,y);
    for (xmin,xmax,ymin,ymax) in [(27,34,102,161),(-23,-17,-141,-102)] {
        for xi in xmin*4..=(xmax*4) {
            for yi in ymin..=ymax {
                let [x,y]=[xi as f32/4.0,yi as f32/4.0];
                let z=height(&room,x,y);
                assert!(z>=-6.8 && z<10.0,"unfilled stair pocket at {x},{y}: {z}");
            }
        }
    }
    // The ground beyond the pocket is still ground, not a large raised floor.
    assert!(height(&room,25.5,28.5)< -10.0);
    assert!(height(&room,-16.0,-28.0)< -10.0);
    // Raised rear walls still form the actual boundaries.
    for x in [27.5,30.0,33.5] {assert!(height(&room,x,40.5)>-2.0);}
    for x in [-22.0,-20.0,-18.0] {assert!(height(&room,x,-35.25)>-2.0);}
}

/// Use the real standard Jump item (and its DEX>29 double jump), rather
/// than moving the actor's Z or ignoring collisions. Each side must be
/// safe when approached on foot and when jumping the historic fascia.
#[test]
fn dwarf_city_both_rear_stair_pockets_safe_for_walking_and_jumps() {
    let mut room=TestRoom::new();
    let srf=room.file("MINESTN0",SDF_FILE_IS_SRF);
    let walls=room.file("WALLSET0",SDF_FILE_IS_DDD);
    let height=|r:&TestRoom,x:f32,y:f32|r.room_heightmap_height(r.common.roombuffer,x,y);
    for (x,start,inside,direction) in [(28.5f32,23.0f32,29.0f32,1.0f32),
                                      (32.0,23.0,29.0,1.0),
                                      (-19.0,-24.5,-29.5,-1.0),
                                      (-22.0,-24.5,-29.5,-1.0)] {
        for double in [false,true] {
            room.obj_setup();
            room.map_enter_room(srf,walls,-1);
            room.obj_setup();
            let player=room.spawn_player([x,start],0);
            // The generic test spawn faces +Y. The southwest staircase faces -Y;
            // begin in its real approach direction instead of testing a 180-degree turning arc.
            room.mem.set(player.spin(),if direction>0.0 {16384}else{49152});
            room.character_bone_frame_all();
            let z=height(&room,x,start);
            room.mem.set_floats(player.ptr(),&[x,start,z,x,start]);
            room.mem.set(player.floor_z(),z);
            room.mem[player.dexterity()]=if double {40}else{10};
            // Ensure the native Jump model slot is equipped and refreshed, as on a real hero.
            let jump=PLAYER_DEVICE_BUTTON_SPECIAL1 as usize;
            room.equip(player,jump as u8,1);
            room.run(4);
            for _ in 0..45 {
                room.point([(x-room.place(player)[X]).clamp(-0.65,0.65),direction]);
                room.play(1);
                assert!(room.mem.get(player.z())>-9.0,"walk fell on intended stair lane x={x}, direction={direction}, at {:?}",room.place(player));
            }
            room.point([0.0;2]);
            room.play(4);
            for (target,dir) in [(inside,direction),(start,-direction)] {
                room.point([0.0;2]);
                for _ in 0..60 {
                    if room.mem.get(player.flags())&CHAR_ON_GROUND!=0 && matches!(room.mem[player.action()],ACTION_STAND|ACTION_WALK){break;}
                    room.play(1);
                }
                assert!(room.mem.get(player.flags())&CHAR_ON_GROUND!=0 && matches!(room.mem[player.action()],ACTION_STAND|ACTION_WALK),"not grounded and ready before native jump: {:?} z={} action={} flags={:#x}",room.place(player),room.mem.get(player.z()),room.mem[player.action()],room.mem.get(player.flags()));
                let before=room.mem.get(player.z());
                room.point([(x-room.place(player)[X]).clamp(-0.65,0.65),dir]);
                room.input.player_device_button_pressed[0][jump]=true;
                let mut highest=before;
                let mut doubled=false;
                let mut released_for_double=false;
                let mut second_press=false;
                let mut crossed=false;
                for frame in 0..240 {
                    if !crossed {room.point([(x-room.place(player)[X]).clamp(-0.65,0.65),dir]);}
                    room.play(1);
                    let now=room.mem.get(player.z());
                    highest=highest.max(now);
                    assert!(now>-9.0,"jump fell into pocket at {:?}",room.place(player));
                    if second_press && i32::from(room.mem[player.default_action()])==ACTION_DOUBLE {doubled=true;}
                    if double && !released_for_double && frame>=8 && room.mem[player.default_action()]==ACTION_JUMP {
                        room.input.player_device_button_unpressed[0][jump]=true;
                        released_for_double=true;
                    } else if released_for_double && !second_press {
                        room.input.player_device_button_pressed[0][jump]=true;
                        second_press=true;
                    }
                    if (room.place(player)[Y]-target)*dir>=-0.5 {
                        crossed=true;
                        room.point([0.0;2]);
                        if frame>20 && room.mem.get(player.flags())&CHAR_ON_GROUND!=0{break;}
                    }
                }
                room.input.player_device_button_unpressed[0][jump]=true;
                room.play(1);
                room.point([0.0;2]);
                assert!(highest>before+2.0,"native jump did not execute: x={x}, start={start}, target={target}, double={double}, before={before}, highest={highest}, position={:?}, action={}, default={}, flags={:#x}",room.place(player),room.mem[player.action()],room.mem[player.default_action()],room.mem.get(player.flags()));
                if double {assert!(doubled,"native double jump did not execute");}
                assert!(crossed,"cannot reach/retreat from rear stair pocket: {:?}, target={target}",room.place(player));
                // A jump retains horizontal inertia after release. The actual crossing and
                // a safe supported landing matter, not stopping on an arbitrary coordinate.
                // Native character collision samples the hull, not just the center:
                // the upper neighboring tread supports the feet when descending.
                // Settle with real neutral input before independently sampling the
                // same sixteen positions (character_check_walls) and the center.
                room.point([0.0;2]);
                for _ in 0..30 {
                    room.play(1);
                    assert!(room.mem.get(player.z())>-9.0,"fell while settling after jump");
                }
                let [px,py]=room.place(player);
                let center=height(&room,px,py);
                let flags=room.mem.get(player.flags());
                let radius=if flags&CHAR_LITTLE_BOX!=0 {1.0}else{room.mem.get(player.box_size())};
                let mut support=center;
                for i in (0..room.common.sine_table.len()).step_by(256) {
                    let x=px+room.common.sine_table[i]*radius;
                    let y=py+room.common.cosine_table[i]*radius;
                    support=support.max(height(&room,x,y));
                }
                let recorded=room.mem.get(player.floor_z());
                let z=room.mem.get(player.z());
                assert!(flags&CHAR_ON_GROUND!=0 && (z-recorded).abs()<=0.25 && (recorded-support).abs()<=0.25,
                    "unsafe landing at {px},{py}: center={center}, hull={support}, recorded={recorded}, z={z}, flags={flags:#x}");
                assert!(z>-9.0);
            }
            // After returning from the pocket, actually walk to the original
            // safe landing. This distinguishes an actor resting on one tread
            // from somebody who remains physically trapped in the staircase.
            let radius=room.mem.get(player.box_size());
            let mut returned=false;
            for _ in 0..160 {
                let [px,py]=room.place(player);
                let [dx,dy]=[x-px,start-py];
                let distance=dx.hypot(dy);
                if distance<=radius {returned=true;break;}
                room.point([dx/distance,dy/distance]);
                room.play(1);
                assert!(room.mem.get(player.z())>-9.0,"fell while walking out after retreat");
            }
            room.point([0.0;2]);
            assert!(returned,"cannot walk back onto original landing from {:?}",room.place(player));
        }
    }
    // The formerly exposed lateral trace now lies inside a visible building extension.
    // Confirm a
    // player on the remaining low courtyard outside the new masonry can still exit.
    room.obj_setup();
    room.map_enter_room(srf,walls,-1);
    room.obj_setup();
    // The exact old fall coordinate is now solid visible masonry. Preserve
    // the two legal stair lanes and the open courtyard beside the building.
    let former=height(&room,-14.900705,-24.866682);
    assert!((5.0..5.2).contains(&former),"side building has no physical roof at former gap: {former}");
    for x in [-16.5,-16.0,-15.5,-15.0] {
        for y in [-26.0,-25.25,-24.5,-23.5,-23.0] {
            assert!((5.0..5.2).contains(&height(&room,x,y)),"incomplete masonry at {x},{y}");
        }
    }
    assert!((-7.7..-7.4).contains(&height(&room,-19.0,-24.5)));
    assert!((-7.7..-7.4).contains(&height(&room,-22.0,-24.5)));
    assert!(height(&room,-13.25,-24.5)< -13.8);
    let start=[-13.25f32,-24.866682f32];
    let player=room.spawn_player(start,0);
    let floor=height(&room,start[X],start[Y]);
    assert!((-14.7..-13.8).contains(&floor),"native lateral courtyard floor={floor}");
    room.mem.set_floats(player.ptr(),&[start[X],start[Y],floor,start[X],start[Y]]);
    room.mem.set(player.floor_z(),floor);
    room.mem.set(player.spin(),0);
    room.character_bone_frame_all();
    let mut free=false;
    for _ in 0..160 {
        let [px,py]=room.place(player);
        let [dx,dy]=[-9.0-px,start[Y]-py];
        let d=dx.hypot(dy);
        if d<room.mem.get(player.box_size()) {free=true;break;}
        room.point([dx/d,dy/d]);
        room.play(1);
        assert!(room.mem.get(player.z())>-15.0,"lateral courtyard escape fell below the ground");
    }
    room.point([0.0;2]);
    assert!(free,"side building blocked original courtyard at {:?}",room.place(player));
    // Approach the blocked lateral opening from the actual upper tread.
    // Native movement must stop at the visible wall; trying a DEX50 double
    // jump must not enter the old low cavity. Roof landing is safe if reached.
    room.obj_setup();
    room.map_enter_room(srf,walls,-1);
    room.obj_setup();
    let player=room.spawn_player([-19.0,-24.5],0);
    let z=height(&room,-19.0,-24.5);
    room.mem.set_floats(player.ptr(),&[-19.0,-24.5,z,-19.0,-24.5]);
    room.mem.set(player.floor_z(),z);
    room.mem.set(player.spin(),0);
    room.mem[player.dexterity()]=50;
    let jump=PLAYER_DEVICE_BUTTON_SPECIAL1 as usize;
    room.equip(player,jump as u8,1);
    room.character_bone_frame_all();
    for _ in 0..45 {
        room.point([1.0,(-24.5-room.place(player)[Y]).clamp(-0.65,0.65)]);
        room.play(1);
        assert!(room.mem.get(player.z())>-9.0,"walk entered former lateral hole");
        assert!(room.place(player)[X]< -16.699,"walk crossed visible building wall");
    }
    room.point([0.0;2]);
    room.play(15);
    let before=room.mem.get(player.z());
    room.input.player_device_button_pressed[0][jump]=true;
    let mut first=false;
    let mut second=false;
    let mut doubled=false;
    let mut highest=before;
    for frame in 0..100 {
        room.point([1.0,(-24.5-room.place(player)[Y]).clamp(-0.65,0.65)]);
        room.play(1);
        let z=room.mem.get(player.z());
        highest=highest.max(z);
        assert!(z>-9.0,"double jump entered former lateral hole");
        if !first && frame>=8 && room.mem[player.default_action()]==ACTION_JUMP {
            room.input.player_device_button_unpressed[0][jump]=true;
            first=true;
        } else if first && !second {
            room.input.player_device_button_pressed[0][jump]=true;
            second=true;
        }
        doubled|=second && i32::from(room.mem[player.default_action()])==ACTION_DOUBLE;
        if frame>=35 && room.mem.get(player.flags())&CHAR_ON_GROUND!=0{break;}
    }
    room.point([0.0;2]);
    room.input.player_device_button_unpressed[0][jump]=true;
    room.play(15);
    assert!(doubled && highest>before+2.0,"actual double jump was not exercised");
    assert!(room.mem.get(player.z())>-9.0,"unsafe landing at the former opening");
}


/// R39 analytic floor sampling found four closed low courtyards beside the
/// two staircases, not just the previously filled southwest entrance seam.
/// Three real stone volumes now cover every low cell, including the narrow
/// NE slit. All earlier room, shop and route data remain byte-identical.
#[test]
fn dwarf_city_stair_side_cavities_have_visible_solid_masonry() {
    let data=include_bytes!("../../datadir/MINESTN0.SRF");
    let u16_at=|i:usize|usize::from(u16::from_be_bytes([data[i],data[i+1]]));
    let u32_at=|i:usize|u32::from_be_bytes(data[i..i+4].try_into().unwrap()) as usize;
    let fnv=|bytes:&[u8]|bytes.iter().fold(0xcbf29ce484222325u64,|h,&v|(h^u64::from(v)).wrapping_mul(0x100000001b3));
    let vertices=u32_at(40);
    let texcoords=u32_at(44);
    let triangles=u32_at(48);
    let walls=u32_at(52);
    let materials=u32_at(56);
    assert_eq!(u16_at(vertices),15400);
    assert_eq!(u16_at(texcoords),18882);
    assert_eq!(fnv(&data[vertices+2..vertices+2+15220*6]),0x3647452e9111ffcc);
    assert_eq!(fnv(&data[walls..]),0xfb884cab4e70f3de);
    let mut read=triangles;
    let mut old=Vec::new();
    let mut additions=[0usize;32];
    for slot in 0..32 {
        let count=u16_at(read);
        read+=2;
        for _ in 0..count {
            let xyz=[u16_at(read),u16_at(read+4),u16_at(read+8)];
            let uv=[u16_at(read+2),u16_at(read+6),u16_at(read+10)];
            assert!(xyz.iter().all(|&i|i<15400) && uv.iter().all(|&i|i<18882));
            let flags=data[materials+slot];
            if xyz.iter().all(|&i|i<15220) {
                old.extend([slot as u8,flags]);
                for i in xyz.into_iter().chain(uv) {old.extend((i as u16).to_be_bytes());}
            } else {
                assert!(xyz.iter().all(|&i|i>=15220) && uv.iter().all(|&i|i>=18632));
                assert!(matches!(slot,7|8) && flags==33,"new visible collision-bearing stone");
                additions[slot]+=1;
            }
            read+=12;
        }
    }
    assert_eq!(read,walls);
    assert_eq!(old.len(),17401*14);
    assert_eq!(fnv(&old),0x76124feebd6c8ac3);
    assert_eq!(additions[7],180);
    assert_eq!(additions[8],168);
    assert_eq!(additions.iter().sum::<usize>(),348);
    let mut room=TestRoom::new();
    let srf=room.file("MINESTN0",SDF_FILE_IS_SRF);
    let wallset=room.file("WALLSET0",SDF_FILE_IS_DDD);
    room.map_enter_room(srf,wallset,-1);
    let height=|r:&TestRoom,x:f32,y:f32|r.room_heightmap_height(r.common.roombuffer,x,y);
    // Quarter-foot cells from the actual R39 low-floor raster, compressed
    // into contiguous row intervals. None belongs to the courtyard path.
    let rows=[
        (-97,-135,-97),(-96,-135,-97),(-95,-135,-97),(-94,-135,-97),(-93,-135,-97),(-92,-134,-97),
        (-91,-134,-97),(-90,-134,-97),(-89,-134,-97),(-88,-134,-97),(-87,-134,-97),(-86,-133,-97),
        (-85,-133,-97),(-84,-133,-97),(-83,-133,-97),(-82,-133,-97),(-81,-133,-97),(-80,-132,-97),
        (-79,-132,-97),(-78,-132,-97),(-77,-132,-97),(-76,-132,-97),(-75,-131,-97),(-74,-131,-97),
        (-73,-131,-97),(-72,-131,-97),(-71,-130,-97),(-70,-130,-97),(-69,-130,-97),(-68,-130,-97),
        (-67,-129,-97),(-66,-129,-97),(-65,-129,-97),(-64,-128,-104),(61,137,150),(62,137,149),
        (63,137,149),(64,137,149),(65,137,149),(66,137,149),(67,137,149),(68,137,148),
        (69,137,148),(70,137,148),(71,137,148),(72,137,148),(73,137,148),(74,137,149),
        (75,137,149),(76,137,150),(77,137,150),(78,137,151),(79,137,151),(80,137,151),
        (81,137,152),(82,137,152),(83,137,153),(84,137,153),(85,137,154),(86,137,154),
        (87,137,154),(88,137,155),(89,137,155),(90,137,156),(91,137,156),(92,137,157),
        (93,137,139),(94,137,139),(95,137,139),(96,137,139),(97,137,139),(98,137,139),
        (102,137,139),(103,137,139),(104,137,139),(105,137,139),(106,137,139),(107,137,139),
        (108,137,139),(109,137,139),(110,137,139),(111,137,139),(112,137,139),(113,137,139),
        (114,137,139),(115,137,139),(116,137,139),(117,137,139),(118,137,139),(119,137,139),
        (120,137,139),(121,137,139),(122,137,139),(123,137,139),(124,137,139),(125,137,139),
        (126,137,139),(127,137,139),(128,137,139),(129,137,139),(130,137,139),(133,137,139),
        (134,137,139),(135,137,139),(136,137,139),(137,137,139),(138,137,139),(139,137,168),
        (140,137,168),(141,137,168),(142,137,169),(143,137,169),(144,137,169),(145,137,168),
        (146,137,167),(147,137,166),(148,137,165),(149,137,164),(150,137,163),(151,137,162),
        (152,137,161),(153,137,160),(154,137,159),(155,137,158),(156,137,157),(157,137,155),
        (158,137,154),(159,137,153),(160,137,152),(161,137,148),
    ];
    let mut checked=0;
    for (iy,first,last) in rows {
        for ix in first..=last {
            let [x,y]=[ix as f32/4.0,iy as f32/4.0];
            let z=height(&room,x,y);
            assert!(z>-2.15 && z<20.0,"unsealed masonry cavity at {x},{y}, z={z}");
            checked+=1;
        }
    }
    assert_eq!(checked,2425);
    for [x,y] in [[22.25,28.95],[-12.25,-29.5],[25.5,28.5],[-16.,-28.]] {
        assert!(height(&room,x,y)< -10.0,"legitimate low shop courtyard blocked at {x},{y}");
    }
    // The already tested landing lanes on both staircases remain intact.
    for [x,y] in [[28.5,23.],[32.,23.],[-19.,-24.5],[-22.,-24.5]] {
        let z=height(&room,x,y);
        assert!((-8.0..-6.0).contains(&z),"legal stair lane blocked at {x},{y}: {z}");
    }
}

/// Actually approach each repaired cavity with regular walking and DEX50
/// double jump. Landing on a solid roof is legal; falling into a cavity
/// beneath the stair/outer wall or teleporting out is not.
#[test]
fn dwarf_city_stair_side_masonry_stops_falls_on_foot_and_double_jump() {
    let mut room=TestRoom::new();
    let srf=room.file("MINESTN0",SDF_FILE_IS_SRF);
    let wallset=room.file("WALLSET0",SDF_FILE_IS_DDD);
    let height=|r:&TestRoom,p:[f32;2]|r.room_heightmap_height(r.common.roombuffer,p[X],p[Y]);
    let aim=|room:&mut TestRoom,player:Character,target:[f32;2]| {
        let p=room.place(player);
        let d=[target[X]-p[X],target[Y]-p[Y]];
        let len=d[X].hypot(d[Y]);
        room.point(if len>0.65 {[d[X]/len,d[Y]/len]} else {[0.0;2]});
    };
    for (label,start,target) in [
        ("SW west",[-22.0,-22.0],[-27.0,-20.0]),
        ("NE front",[32.0,20.0],[36.0,19.0]),
        ("NE slit",[32.0,29.0],[34.5,29.0]),
        ("NE rear",[32.0,37.0],[38.0,37.0]),
    ] {
        room.obj_setup();
        room.map_enter_room(srf,wallset,-1);
        room.obj_setup();
        let player=room.spawn_player(start,0);
        let floor=height(&room,start);
        assert!(floor>-9.0 && floor< -4.0,"valid original stair approach {label}: {floor}");
        room.mem.set_floats(player.ptr(),&[start[X],start[Y],floor,start[X],start[Y]]);
        room.mem.set(player.floor_z(),floor);
        let direction=[target[X]-start[X],target[Y]-start[Y]];
        let spin=(direction[Y].atan2(direction[X])*65536.0/std::f32::consts::TAU) as i32 as u16;
        room.mem.set(player.spin(),spin);
        room.mem[player.dexterity()]=50;
        let jump=PLAYER_DEVICE_BUTTON_SPECIAL1 as usize;
        room.equip(player,jump as u8,1);
        room.character_bone_frame_all();
        room.run(4);
        for _ in 0..45 {
            aim(&mut room,player,target);
            let before=room.place(player);
            room.play(1);
            let now=room.place(player);
            assert!((now[X]-before[X]).hypot(now[Y]-before[Y])<1.5,"unexpected teleport");
            assert!(room.mem.get(player.z())>-9.0,"walk fell into {label} {now:?}");
        }
        room.point([0.0;2]);
        room.play(15);
        let before=room.mem.get(player.z());
        assert!(room.mem.get(player.flags())&CHAR_ON_GROUND!=0,"not grounded at {label}");
        room.input.player_device_button_pressed[0][jump]=true;
        let mut first=false;
        let mut second=false;
        let mut doubled=false;
        let mut highest=before;
        for frame in 0..120 {
            aim(&mut room,player,target);
            let p=room.place(player);
            room.play(1);
            let now=room.place(player);
            let z=room.mem.get(player.z());
            highest=highest.max(z);
            assert!((now[X]-p[X]).hypot(now[Y]-p[Y])<1.5,"unexpected jump teleport");
            assert!(z>-9.0,"jump fell into {label} at {now:?}, z={z}");
            if !first && frame>=8 && room.mem[player.default_action()]==ACTION_JUMP {
                room.input.player_device_button_unpressed[0][jump]=true;
                first=true;
            } else if first && !second {
                room.input.player_device_button_pressed[0][jump]=true;
                second=true;
            }
            doubled|=second && i32::from(room.mem[player.default_action()])==ACTION_DOUBLE;
            if frame>35 && room.mem.get(player.flags())&CHAR_ON_GROUND!=0 {break;}
        }
        room.point([0.0;2]);
        room.input.player_device_button_unpressed[0][jump]=true;
        room.play(20);
        assert!(doubled && highest>before+2.0,"real double jump missing at {label}");
        assert!(room.mem.get(player.z())>-9.0 && room.mem.get(player.flags())&CHAR_ON_GROUND!=0,
            "unsafe landing at {label}, {:?}",room.place(player));
    }
}
