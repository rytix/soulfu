// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Targeted tests of the Castle Town port.
use super::test_room::TestRoom;
use crate::prelude::*;

// The room already exists: create the normal player status window without the
// progress-test helper that deliberately kills and respawns the player.
// Re-entering a prepared town would discard the marker and window handles.
fn castle_status(room: &mut TestRoom, player: Character) -> Window {
    let script = room.file("WSTATUS", SDF_FILE_IS_RUN);
    let ptr = room.obj_spawn(WINDOW, 0.0, 0.0, 0.0, script, 65535);
    let window = Window::from_ptr(ptr).unwrap();
    assert_eq!(room.mem.get(window.binding()), player.number());
    assert_eq!(room.find_window(script, player.number() as i32), ptr);
    window
}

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
    let window = castle_status(&mut room, player);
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
fn castle_open_portals_match_rear_arch_without_changing_door_actors() {
    let mut room = TestRoom::new();
    room.call("MAPGEN.SETUP", &[]);
    let srf = room.file("TOWN000", SDF_FILE_IS_SRF);
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    room.call("MAPGEN.SETCURRENTROOM", &[0]);
    room.obj_setup();
    room.map_enter_room(srf, walls, 0);
    assert_eq!(room.room.castle_portals.len(), 2);
    for portal in &room.room.castle_portals {
        // Each opening is wide enough for its gate and has the exact raised
        // arch above the lintel; its base is at ground level.
        assert_eq!(portal.opening[0][2], 0.0);
        assert_eq!(portal.opening[1][2], 0.0);
        assert!((portal.opening[0][0] - portal.opening[1][0]).hypot(portal.opening[0][1] - portal.opening[1][1]) > 13.7);
        assert!((portal.opening[10][2] - 14.1).abs() < 0.1);
    }
    let script = room.file("CDOOR", SDF_FILE_IS_RUN);
    let doors: Vec<_> = (0..MAX_CHARACTER as u32).map(Character::nth).filter(|ch| {
        room.is_alive(*ch) && room.object.main_character_script_start[ch.number() as usize] == script
    }).collect();
    assert_eq!(doors.len(), 2);
    let mut opened = 0;
    for door in doors {
        let old_pos = room.mem.get(door.position());
        let old_flags = room.mem.get(door.flags());
        let old_action = room.mem[door.default_action()];
        let old_frame = room.mem.get(door.frame());
        let model = room.model_slot_get_ptr(door.base_model().ptr());
        let open = room.file("OPENDOOR", SDF_FILE_IS_RDY);
        if model == open && old_action == ACTION_KNOCK_OUT {
            let portal = room.castle_open_portal(door).expect("rear visual opening");
            opened += 1;
            assert!((old_pos[0] - portal.center[0]).hypot(old_pos[1] - portal.center[1]) < 7.0);
            let [x, y]: [f32; 2] = std::array::from_fn(|i| (portal.opening[0][i] + portal.opening[1][i]) * 0.5);
            // CDOOR spawns 0.9 feet outward from the authored wall midpoint;
            // derive inward from those positions even before its first AI tick.
            let inward = [portal.center[0] - old_pos[0], portal.center[1] - old_pos[1]];
            let length = inward[0].hypot(inward[1]);
            assert!((length - 0.9).abs() < 0.05);
            let signed = ((x - portal.center[0]) * inward[0] + (y - portal.center[1]) * inward[1]) / length;
            assert!((signed + 4.92).abs() < 0.05, "black opening must be at the rear of the stone tunnel, not the front: {signed:.3}");
        }
        room.mem[door.default_action()] = ACTION_STAND;
        assert!(room.castle_open_portal(door).is_none(), "closed arena gate stays visible");
        room.mem[door.default_action()] = old_action;
        assert_eq!(room.mem.get(door.position()), old_pos);
        assert_eq!(room.mem.get(door.flags()), old_flags);
        assert_eq!(room.mem.get(door.frame()), old_frame);
    }
    assert!(opened > 0, "native campaign exit should use the rear black opening");
}

/// Load the actual city assets through the room builder, then exercise the
/// normal viewport entry point rather than a synthetic collision box.
#[test]
fn six_city_building_camera_blocks_and_releases_native_orbit_without_moving_hero() {
    use crate::graphics::camera::Camera;
    let mut room = TestRoom::new();
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    let distance = |a: [f32; 3], b: [f32; 3]| {
        (a[0]-b[0]).hypot(a[1]-b[1]).hypot(a[2]-b[2])
    };
    for name in ["TOWN000", "ELFTWN0", "CAVESTN0", "DESTOWN0", "MINESTN0", "WIZCITY0"] {
        let srf = room.file(name, SDF_FILE_IS_SRF);
        room.obj_setup();
        room.map_enter_room(srf, walls, -1);
        let markers = room.particles("PSHOP");
        assert!(!markers.is_empty(), "{name}: native shops");
        let cache = room.room.city_camera.as_ref().expect("native city architecture cache");
        assert!(cache.test_triangle_count() > 20, "{name}: geometry coverage");
        println!("{name}: {} camera triangles",cache.test_triangle_count());
        // Select an actually accessible street point near a shop with a
        // real facade across the orbit, at least eight feet away.
        let mut blocked = None;
        'find: for marker in markers {
            let p = [room.mem.get(marker.x()), room.mem.get(marker.y()), room.mem.get(marker.z())];
            for [dx,dy] in [[0.,0.],[-4.,0.],[4.,0.],[0.,-4.],[0.,4.],[-8.,0.],[8.,0.],[0.,-8.],[0.,8.]] {
                let xy = [p[0]+dx,p[1]+dy];
                let z = room.room_heightmap_height(room.common.roombuffer,xy[0],xy[1]);
                if (z-p[2]).abs() > 2.0 { continue; }
                let target = [xy[0],xy[1],z+3.0];
                for n in 0..16u16 {
                    let cam = Camera { turn:[n*4096,4096], turn_add:[0;2], distance:26.,
                        wanted_distance:26., target };
                    let approach = Camera {distance:8., ..cam};
                    if cache.test_visible(target,approach.place()) && !cache.test_visible(target,cam.place()) {
                        blocked = Some((xy,z,cam)); break 'find;
                    }
                }
            }
        }
        let (xy,z,camera) = blocked.unwrap_or_else(||panic!("{name}: no native street to facade sample"));
        let player = room.spawn_player(xy,0);
        room.mem.set(player.z(),z);
        room.mem.set(player.floor_z(),z);
        let before = room.mem.get(player.position());
        room.engine.play_game_active = true;
        room.split.shown = None;
        room.set_shared_camera(&camera);
        let corrected: [f32;3] = room.mem.floats(CAMERA_XYZ);
        println!("{name}: target {:?}, wanted {:?}, corrected {:?}",camera.target,camera.place(),corrected);
        assert!(distance(corrected,camera.place()) > 0.05, "{name}: native shared camera is blocked");
        assert!(distance(corrected,camera.target) >= 3.99, "{name}: eye inside hero");
        assert!(room.room.city_camera.as_ref().unwrap().test_visible(camera.target,corrected),"{name}: eye beyond wall");
        assert_eq!(room.shared_camera(),camera,"{name}: stored orbit unchanged");
        // Split-camera history must not inherit the shared camera correction.
        room.split.shown = Some(0);
        room.set_shared_camera(&camera);
        let split: [f32;3] = room.mem.floats(CAMERA_XYZ);
        assert!(distance(split,corrected)<0.01,"{name}: independent split view");
        let mut clear = false;
        for n in 2..15u16 {
            let angle = Camera {turn:[camera.turn[0].wrapping_add(n*4096),camera.turn[1]],..camera};
            if !room.room.city_camera.as_ref().unwrap().test_visible(angle.target,angle.place()) {continue;}
            room.set_shared_camera(&angle);
            let result: [f32;3] = room.mem.floats(CAMERA_XYZ);
            if distance(result,angle.place()) < 0.01 {
                clear = true;
                assert_eq!(room.shared_camera(),angle);
                break;
            }
        }
        assert!(clear,"{name}: turn away from building restores requested distance");
        room.set_shared_camera(&camera);
        let result: [f32;3] = room.mem.floats(CAMERA_XYZ);
        assert!(distance(result,camera.place())>0.05,"{name}: returning angle blocks again");
        assert_eq!(room.mem.get(player.position()),before,"{name}: camera must never move hero");
        room.engine.play_game_active = false;
    }
    let cellar = room.file("CELLR000", SDF_FILE_IS_SRF);
    room.obj_setup();
    room.map_enter_room(cellar,walls,-1);
    assert!(room.room.city_camera.is_none(),"combat maps keep original camera");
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
            // The arena gate can only be opened by talking to its guard.
            let arena = room.file("ARENA000", SDF_FILE_IS_SRF);
            if room.map_get(from, MAP_ROOM_SRF) == Some(arena as i32) {
                room.call("MAPGEN.SETCURRENTROOM", &[city]);
                let gate = room.call("ARENAQ.FINDARENAGATE", &[]);
                let script = room.file("CNKGRDS", SDF_FILE_IS_RUN);
                let guard = (0..MAX_CHARACTER as u32)
                    .map(Character::nth)
                    .find(|ch| {
                        room.is_alive(*ch) && room.object.main_character_script_start[ch.number() as usize] == script
                    })
                    .unwrap();
                assert_ne!(gate, 0);
                let [x, y] = room.place(guard);
                let z = room.mem.get(guard.z());
                room.mem.set(player.x(), x - 1.0);
                room.mem.set(player.y(), y);
                room.mem.set(player.z(), z);
                assert_eq!(room.call("ARENAQ.CONFIRM", &[player.ptr() as i32, guard.ptr() as i32]), 1);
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
            // The open portal renderer and the native transition must agree
            // on the rear black plane, preserving the tunnel before it.
            let portal = room.castle_open_portal(gate).expect("open city gate visual");
            let black: [f32; 2] =
                std::array::from_fn(|i| (portal.opening[0][i] + portal.opening[1][i]) * 0.5);
            let mut crossing = None;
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
                    crossing = Some((pos[0] - black[0]) * inward[0] + (pos[1] - black[1]) * inward[1]);
                    break;
                }
            }
            room.point([0.0; 2]);
            assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(from), "can't return through gate");
            let depth = crossing.expect("native transition occurred while moving");
            println!("{vehicle:?} crossing at {depth:.3} ft from Castle's drawn black plane");
            // Record the position immediately before the physics step that
            // transitioned. Allow the movement covered by one update, but
            // reject early warps at the front and late ones after the portal.
            assert!((-1.0..=3.0).contains(&depth), "transition not at the rear black opening: {depth:.3} ft");
            // Finish any practice before using the fixture to load a different neighbor.
            if room.arena_training.active() {
                room.call("CDOOR.CHANGEROOM", &[city, 0]);
                room.arena_training_update();
                assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(city));
                assert!(!room.arena_training.active());
                assert!(room.is_alive(carrier));
                let at = room.place(carrier);
                assert!((room.mem.get(carrier.z()) - floor(&room, at)).abs() < 1.5);
                if vehicle.is_some() {
                    assert_eq!(room.mem.get(player.mount()), carrier.number());
                    assert_eq!(room.mem.get(carrier.rider()), player.number());
                }
            }
            if vehicle.is_some() {
                assert!(room.is_alive(carrier));
                room.dismount_from(carrier);
                room.object.main_character_on[carrier.number() as usize] = 0;
            }
        }
    }
}

#[test]
#[ignore = "explicit native smith forge capture and cadence probe"]
fn castle_blacksmith_forge_native() {
    use crate::graphics::{camera::Camera, gl};
    use std::path::Path;
    let project = Path::new(env!("CARGO_MANIFEST_DIR"));
    let qa_home = project.join("target/smith-qa-home").canonicalize().unwrap();
    for name in ["HOME", "USERPROFILE"] {
        assert_eq!(std::path::PathBuf::from(std::env::var_os(name).unwrap()).canonicalize().unwrap(), qa_home);
    }
    let final_version = std::env::var_os("SOULFU_SMITH_FINAL").is_some();
    let output = project.join("target/smith-forge").join(if final_version { "after" } else { "before" });
    std::fs::create_dir_all(&output).unwrap();
    let inputs = output.join("inputs.txt");
    let frames = output.join("frames.txt");
    std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
    let mut room = TestRoom::new();
    crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    assert!(crate::playtest::active());
    assert!(room.display_setup((1280, 720), false));
    room.display_load_all_textures();
    for index in 0..32 {
        let wave = room.file(&format!("MPWAWA{index:02}"), SDF_FILE_IS_RGB);
        let shimmer = room.file(&format!("MPSHIM{index:02}"), SDF_FILE_IS_RGB);
        room.water.texture_water[index] = room.mem.u32(wave + 2);
        room.water.texture_shimmer[index] = room.mem.u32(shimmer + 2);
    }
    crate::playtest::stop_recording_for_benchmark();
    room.display.line_mode = 3;
    room.display.volumetric_shadows_on = true;
    room.call("MAPGEN.SETUP", &[]);
    let srf = room.file("TOWN000", SDF_FILE_IS_SRF);
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    room.call("MAPGEN.SETCURRENTROOM", &[0]);
    room.obj_setup();
    room.map_enter_room(srf, walls, 0);
    room.call("MAPGEN.TEXTURESET", &[srf as i32, 0, 0]);
    let script = room.file("CNKSMTH", SDF_FILE_IS_RUN);
    let actor = (0..MAX_CHARACTER as u32)
        .map(Character::nth)
        .find(|ch| room.is_alive(*ch) && room.object.main_character_script_start[ch.number() as usize] == script)
        .expect("native smith");
    let [x, y] = room.place(actor);
    let z = room.mem.get(actor.z());
    let floor = room.room_heightmap_height(room.common.roombuffer, x, y);
    println!("smith spawn {x:.3},{y:.3},{z:.3} floor {floor:.3} spin {}", room.mem.get(actor.spin()));
    let rotation = room.mem.u16(MAP_ROOM_DATA + 8);
    let angle = rotation as f32 * std::f32::consts::TAU / 65536.0;
    let (sin, cos) = angle.sin_cos();
    let rotate = |[x, y]: [f32; 2]| [cos * x - sin * y, sin * x + cos * y];
    let target = rotate([-35.0, -25.5]);
    let named = |room: &TestRoom, name: &str| {
        let file = room.file(name, SDF_FILE_IS_RUN);
        (0..MAX_CHARACTER as u32)
            .map(Character::nth)
            .find(|ch| room.is_alive(*ch) && room.object.main_character_script_start[ch.number() as usize] == file)
            .unwrap()
    };
    let farmer = named(&room, "CNKFARM");
    let merchant = named(&room, "CNKMARK");
    let elder = named(&room, "CNKELDR");
    let player = room.spawn_player(rotate([-40.0, -18.5]), 0);
    let window = castle_status(&mut room, player);
    room.run(6);
    let render = |room: &mut TestRoom, label: &str, turn: u16, distance: f32, center: [f32; 2], height: f32| {
        gl::skip(false);
        room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[44, 65, 34]);
        display_zbuffer_write_on();
        room.display_clear_buffers();
        room.display_look_from(&Camera {
            turn: [turn.wrapping_sub(rotation), 4500],
            turn_add: [0; 2],
            distance,
            wanted_distance: distance,
            target: [center[0], center[1], height],
        });
        display_texture_off();
        display_blend_off();
        display_shade_off();
        display_zbuffer_on();
        display_cull_on();
        room.draw_world();
        gl::show::<()>(|_, _| Ok(())).unwrap();
        crate::playtest::drawing::save_picture(output.join(format!("{label}-{turn}.bmp")).to_str().unwrap()).unwrap();
    };
    render(&mut room, "stand", 0, 20.0, target, 2.4);
    render(&mut room, "stand", 6000, 20.0, target, 2.4);
    let elder_position = room.place(elder);
    render(&mut room, "elder", 0, 9.0, elder_position, 3.7);
    render(&mut room, "elder", 17000, 9.0, elder_position, 3.7);
    let mut farmer_pts = Vec::new();
    let mut merchant_pts = Vec::new();
    let mut strikes = Vec::new();
    let block = room.file("BLOCK", SDF_FILE_IS_RAW);
    let mut previous = u16::MAX;
    let mut saved_swing = false;
    for tick in 0..840 {
        let _ = crate::sound::trace_test_effects(true);
        room.run(1);
        let effects = crate::sound::trace_test_effects(false);
        if tick % 60 == 0 {
            for (name, npc, points) in [("farmer", farmer, &mut farmer_pts), ("merchant", merchant, &mut merchant_pts)]
            {
                let [px, py] = room.place(npc);
                let p = [cos * px + sin * py, -sin * px + cos * py];
                points.push(p);
                println!(
                    "{name} tick {tick}, pos {p:?}, z {:.2}, floor {:.2}, step {}",
                    room.mem.get(npc.z()),
                    room.mem.get(npc.floor_z()),
                    room.mem[npc.ai_state()]
                );
                if final_version {
                    assert!((room.mem.get(npc.z()) - room.mem.get(npc.floor_z())).abs() < 0.4);
                }
            }
            if tick == 480 || tick == 720 {
                let pos = room.place(farmer);
                render(&mut room, &format!("farmer-{tick}"), 0, 22.0, pos, 2.0);
                let pos = room.place(merchant);
                render(&mut room, &format!("merchant-{tick}"), 0, 20.0, pos, 2.0);
            }
        }
        let frame = room.mem.get(actor.frame());
        let action = room.mem[actor.action()] as i32;
        if action == ACTION_BASH_RIGHT && frame != previous && !saved_swing {
            println!("swing frame {frame}, ai {}", room.mem[actor.ai_state()]);
            render(&mut room, "swing", 0, 20.0, target, 2.4);
            saved_swing = true;
        }
        for (speaker, file, pitch, volume) in effects {
            if speaker != actor.ptr() || file != block {
                continue;
            }
            strikes.push((tick, pitch, volume));
            let model = room.model_slot_get_ptr(actor.base_model().ptr());
            room.render_fill_temp_character_bone_number(model);
            let bone = room.character.temp_character_bone_number[RIGHT_BONE as usize];
            let bone_frame = room.character.temp_character_bone_frame[actor.number() as usize];
            room.script_matrix_good_bone(bone, bone_frame, actor);
            let matrix: [f32; 12] = room.mem.floats(SCRIPT_MATRIX);
            let weapon = room.model_slot_get_ptr(actor.right_model().ptr());
            let meta = room.rdy_read_ptr(weapon + 6 + 256 + MAX_DDD_SHADOW_TEXTURE, weapon);
            let joints = room.mem.u16(meta + 4);
            let bones = room.mem.u16(meta + 6);
            let scratch = room.common.fourthbuffer;
            room.render_generate_model_world_data(weapon, 0, SCRIPT_MATRIX, scratch);
            let world_joints = (0..joints)
                .map(|i| room.mem.floats::<3>(scratch + bones as u32 * 24 + i as u32 * 12))
                .collect::<Vec<_>>();
            let weapon_frame = room.rdy_frame(weapon, 0, 0);
            room.render_bone_frame(weapon_frame.base_model_data, weapon_frame.bone_data, scratch);
            let hammer_xyz = (0..weapon_frame.num_vertex)
                .map(|i| room.mem.floats::<3>(weapon_frame.vertex_data + i as u32 * 64))
                .collect::<Vec<_>>();
            let hammer_low = hammer_xyz.iter().map(|p| p[2]).fold(f32::INFINITY, f32::min);
            let shoes = room.file("PLRSHOE0", SDF_FILE_IS_RDY);
            let shoe_frame = room.rdy_frame(shoes, 0, 0);
            room.render_bone_frame(shoe_frame.base_model_data, shoe_frame.bone_data, bone_frame);
            let shoe_xyz = (0..shoe_frame.num_vertex)
                .map(|i| room.mem.floats::<3>(shoe_frame.vertex_data + i as u32 * 64))
                .collect::<Vec<_>>();
            let shoe_low = shoe_xyz.iter().map(|p| p[2]).fold(f32::INFINITY, f32::min);
            println!("shoe sole {shoe_low:.4}, support {floor:.4}, hammer lowest {hammer_low:.4}, anvil 3.62; shoe bounds {shoe_xyz:?}");
            println!("hammer joints {world_joints:?}");
            println!("strike {tick} frame {frame} pitch {pitch} volume {volume}, right matrix {matrix:?}, front {:?}, side {:?}", room.mem.floats::<3>(actor.front().ptr()), room.mem.floats::<3>(actor.side().ptr()));
            if strikes.len() == 1 {
                render(&mut room, "impact", 0, 20.0, target, 2.4);
                render(&mut room, "impact", 6000, 20.0, target, 2.4);
                render(&mut room, "impact-wide", 4000, 28.0, target, 2.4);
            }
        }
        previous = frame;
    }
    println!("strikes over 840 ticks: {strikes:?}");
    assert!(!strikes.is_empty(), "smith never struck");
    assert!((room.place(actor)[0] - x).hypot(room.place(actor)[1] - y) < 0.2, "smith left post");
    if final_version {
        assert!((room.mem.get(actor.z()) - floor).abs() < 0.2, "smith is not grounded");
        let front = rotate([0., 1.]);
        assert!(
            room.mem.get(actor.front_x()) * front[0] + room.mem.get(actor.front_y()) * front[1] > 0.95,
            "smith faces away from street"
        );
        assert!(strikes.len() <= 5, "too many clangs in 840 ticks");
        assert!(strikes.iter().all(|&(_, pitch, volume)| (230..=275).contains(&pitch) && volume < 40));
        assert!(strikes.windows(2).all(|pair| pair[1].0 - pair[0].0 > 120), "strikes are repetitive");
    }
    // Activate the farmer in the opposite district by taking the player near the field.
    let fp = rotate([55.6, 19.0]);
    let fz = room.room_heightmap_height(room.common.roombuffer, fp[0], fp[1]);
    room.mem.set_floats(player.ptr(), &[fp[0], fp[1], fz]);
    room.mem.set(player.floor_z(), fz);
    room.mem.set(player.goto_x(), fp[0]);
    room.mem.set(player.goto_y(), fp[1]);
    farmer_pts.clear();
    for tick in 0..1800 {
        room.run(1);
        if tick % 120 == 0 {
            let [px, py] = room.place(farmer);
            let p = [cos * px + sin * py, -sin * px + cos * py];
            farmer_pts.push(p);
            println!(
                "active farmer tick {tick}: {p:?}, z {:.2}, floor {:.2}, step {}",
                room.mem.get(farmer.z()),
                room.mem.get(farmer.floor_z()),
                room.mem[farmer.ai_state()]
            );
            if final_version {
                assert!((room.mem.get(farmer.z()) - room.mem.get(farmer.floor_z())).abs() < 0.4);
            }
            if tick == 480 || tick == 960 || tick == 1440 {
                render(&mut room, &format!("farm-active-{tick}"), 0, 26.0, [px, py], 1.8);
            }
        }
    }
    if final_version {
        assert!(farmer_pts.iter().any(|p| p[1] < 9.0 && (53.0..59.5).contains(&p[0])), "farmer never reaches field");
        assert!(
            merchant_pts.iter().any(|p| p[0] > -10.5 && (-46.0..-39.0).contains(&p[1])),
            "merchant never visits second post"
        );
    }
    let shop =
        room.particles("PSHOP").into_iter().find(|door| room.mem[door.misc(7)] == 1).expect("blacksmith store marker");
    let sx = room.mem.get(shop.x());
    let sy = room.mem.get(shop.y());
    let floor = room.room_heightmap_height(room.common.roombuffer, sx, sy);
    room.mem.set_floats(player.ptr(), &[sx, sy, floor]);
    room.mem.set(player.floor_z(), floor);
    room.mem.set(player.goto_x(), sx);
    room.mem.set(player.goto_y(), sy);
    room.mem.set(window.stat(5), 0);
    let shop_script = room.file("PSHOP", SDF_FILE_IS_RUN);
    room.fast_run_script(shop_script, FAST_FUNCTION_REFRESH, shop.ptr());
    assert_ne!(room.mem.get(window.stat(5)), 0, "smith shop did not open");
    let item = room.mem.item(window.shop_item(0));
    assert_ne!(item, 0, "smith shop stock missing");
    println!("native shop marker {sx:.3},{sy:.3}, floor {floor:.3}, item {item}");
}

#[test]
fn castle_elder_hood_uses_dedicated_native_cloth() {
    let mut r=TestRoom::new();
    let h=r.spawn("CNKELDR",[0.,0.],TEAM_NEUTRAL,0);
    assert_eq!(r.model_slot_get_ptr(h.model(7).ptr()),r.file("KZELDHD",SDF_FILE_IS_RDY));
    let texture=r.file("KZELDCL",SDF_FILE_IS_RGB);
    assert_ne!(texture,NULL);
    // A native model slot's first texture follows the model pointer.
    assert_eq!(r.model_slot_texture(h.model(7).ptr(),0),texture);
}