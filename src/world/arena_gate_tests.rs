// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The castle arena gate is opened by its guard, not by collisions or magic.

use super::test_room::TestRoom;
use crate::prelude::*;

fn current(room: &TestRoom) -> i32 {
    i32::from(room.map.map_current_room)
}

fn arena(room: &mut TestRoom) -> i32 {
    let file = room.file("ARENA000", SDF_FILE_IS_SRF);
    (0..room.map.num_map_room as i32).find(|n| room.map_get(*n, MAP_ROOM_SRF) == Some(file as i32)).unwrap()
}

fn arena_gate(room: &mut TestRoom) -> Character {
    Character::from_ptr(room.call("ARENAQ.FINDARENAGATE", &[]) as u32).expect("the actual arena door")
}

fn guards(room: &TestRoom) -> [Character; 2] {
    ["CNKGRDS", "CNKGRDN"].map(|name| {
        let script = room.file(name, SDF_FILE_IS_RUN);
        (0..MAX_CHARACTER as u32)
            .map(Character::nth)
            .find(|ch| room.is_alive(*ch) && room.object.main_character_script_start[ch.number() as usize] == script)
            .unwrap()
    })
}

fn guard(room: &mut TestRoom, gate: Character) -> Character {
    let [south, north] = guards(room);
    let is_guard = |room: &mut TestRoom, guard: Character| {
        room.call("ARENAQ.ISARENAGUARD", &[guard.ptr() as i32, gate.ptr() as i32]) != 0
    };
    let found = [is_guard(room, south), is_guard(room, north)];
    println!("south and north guards: {found:?}; real gate {:?}", room.place(gate));
    assert_ne!(found[0], found[1]);
    if found[0] {
        south
    } else {
        north
    }
}

fn put(room: &mut TestRoom, ch: Character, at: [f32; 2]) {
    let [x, y] = at;
    let z = room.room_heightmap_height(room.common.roombuffer, x, y);
    room.mem.set(ch.x(), x);
    room.mem.set(ch.y(), y);
    room.mem.set(ch.z(), z);
    room.mem.set(ch.floor_z(), z);
    room.mem.set(ch.goto_x(), x);
    room.mem.set(ch.goto_y(), y);
    room.mem.set(ch.velocity_x(), 0.0);
    room.mem.set(ch.velocity_y(), 0.0);
    room.mem.set(ch.velocity_z(), 0.0);
}

fn nearby(room: &mut TestRoom, hero: Character, guard: Character) {
    let [x, y] = room.place(guard);
    put(room, hero, [x - 1.5, y]);
}

fn dialogue(room: &mut TestRoom, hero: Character, guard: Character) -> Window {
    nearby(room, hero, guard);
    // This is the same call made by issuing the native Talk command without a direction.
    assert_eq!(room.call("KZNPC.TALKNEAREST", &[hero.ptr() as i32]), 1);
    let ptr = room.file("WARENA", SDF_FILE_IS_RUN);
    let window = (0..MAX_WINDOW)
        .map(Window::nth)
        .find(|w| {
            room.object.main_window_script_start[w.number() as usize] == ptr
                && room.mem.get(w.binding()) == hero.number()
        })
        .expect("guard started the confirmation window, bound to the speaker");
    assert_eq!(room.mem.get(window.stat(0)), guard.number());
    window
}

fn decide(room: &mut TestRoom, window: Window, accept: bool) -> i32 {
    room.call_as(window.ptr(), "WARENA.CHOOSE", &[window.ptr() as i32, i32::from(accept)])
}

fn new_town() -> (TestRoom, Character) {
    let (mut room, hero) = super::forest_tests::new_map();
    room.call("MAPGEN.SETCURRENTROOM", &[0]);
    room.run(3);
    assert!(room.is_alive(hero));
    (room, hero)
}

fn walk_until(room: &mut TestRoom, hero: Character, target: [f32; 2], until: impl Fn(&TestRoom) -> bool) {
    for _ in 0..260 {
        let [x, y] = room.place(hero);
        let [dx, dy] = [target[0] - x, target[1] - y];
        let dist = dx.hypot(dy);
        if dist < 0.3 || until(room) {
            break;
        }
        room.point([dx / dist, dy / dist]);
        room.play(1);
    }
    room.point([0.0; 2]);
}

fn approach(room: &mut TestRoom, hero: Character, gate: Character, feet: f32) -> [f32; 2] {
    let [x, y] = room.place(gate);
    let front = [room.mem.get(gate.front_x()), room.mem.get(gate.front_y())];
    put(room, hero, [x + front[0] * feet, y + front[1] * feet]);
    let spin = room.mem.get(gate.spin()).wrapping_add(32768);
    room.mem.set(hero.spin(), spin);
    room.character_bone_frame_all();
    [x - front[0] * 6.0, y - front[1] * 6.0]
}

#[test]
fn arena_gate_denies_walk_keys_spells_and_cancel() {
    let (mut room, hero) = new_town();
    let gate = arena_gate(&mut room);
    let guard = guard(&mut room, gate);
    let door = (room.mem[gate.equip_colors(0)] & 15) as i32;
    assert_eq!(room.mem[gate.default_action()], ACTION_STAND);
    assert!(!room.map_door_is_open(door));
    room.mem[hero.keys()] = 5;
    room.call_for(gate, "CDOOR.UNLOCKEFFECT", &[gate.ptr() as i32, hero.ptr() as i32, 0]);
    room.call_for(gate, "CDOOR.UNLOCKEFFECT", &[gate.ptr() as i32, hero.ptr() as i32, 1]);
    assert_eq!(room.mem[hero.keys()], 5);
    assert!(!room.map_door_is_open(door));
    let target = approach(&mut room, hero, gate, 8.0);
    walk_until(&mut room, hero, target, |r| current(r) != 0);
    assert_eq!(current(&room), 0);
    assert!(!room.map_door_is_open(door));
    let prompt = dialogue(&mut room, hero, guard);
    assert_eq!(decide(&mut room, prompt, false), 0);
    assert!(!room.map_door_is_open(door));
    let prompt = dialogue(&mut room, hero, guard);
    put(&mut room, hero, [0.0, 0.0]);
    assert_eq!(decide(&mut room, prompt, true), 0, "walking away cancels");
    assert!(!room.map_door_is_open(door));
    let other_guard = guards(&room).into_iter().find(|g| *g != guard).unwrap();
    nearby(&mut room, hero, other_guard);
    assert_eq!(room.call("ARENAQ.CONFIRM", &[hero.ptr() as i32, other_guard.ptr() as i32]), 0);
    assert!(!room.map_door_is_open(door));
}

#[test]
fn arena_gate_opens_for_party_returns_and_remembers_permission() {
    let (mut room, first) = new_town();
    let gate = arena_gate(&mut room);
    let guard = guard(&mut room, gate);
    let door = (room.mem[gate.equip_colors(0)] & 15) as i32;
    let arena = arena(&mut room);
    let second = room.spawn("CPLAYER", [0.0, 0.0], TEAM_GOOD, 0);
    room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2, second.number());
    room.input.player_device_type[1] = PLAYER_DEVICE_KEYBOARD;
    let prompt = dialogue(&mut room, second, guard);
    assert_eq!(room.mem.get(prompt.binding()), second.number());
    decide(&mut room, prompt, true);
    assert!(room.map_door_is_open(door));
    room.run(10);
    assert_eq!(room.mem[gate.default_action()], ACTION_STAND);
    let early_frame = room.mem.get(gate.frame());
    assert!(early_frame > 2 && early_frame < 28);
    room.call_for(gate, "CDOOR.UNLOCKEFFECT", &[gate.ptr() as i32, first.ptr() as i32, 1]);
    assert_eq!(room.mem.get(gate.frame()), early_frame, "a second unlock cannot restart the lift");
    let _ = approach(&mut room, first, gate, 1.0);
    room.run(8);
    assert_eq!(current(&room), 0, "opening the grille must not yet allow passage");
    assert_eq!(room.mem[gate.default_action()], ACTION_STAND);
    assert!(room.mem.get(gate.frame()) > early_frame);
    room.run(34);
    assert_eq!(room.mem[gate.default_action()], ACTION_KNOCK_OUT);
    assert_eq!(room.mem.get(gate.frame()), 28);
    let target = approach(&mut room, first, gate, 8.0);
    walk_until(&mut room, first, target, |r| current(r) != 0);
    assert_eq!(current(&room), arena);
    assert!(room.is_alive(first) && room.is_alive(second));
    assert!(room.place(first)[0].abs() < 100.0 && room.place(second)[0].abs() < 100.0);
    let back_script = room.file("CDOOR", SDF_FILE_IS_RUN);
    let back = (0..MAX_CHARACTER as u32)
        .map(Character::nth)
        .find(|c| room.is_alive(*c) && room.object.main_character_script_start[c.number() as usize] == back_script)
        .unwrap();
    room.run(75);
    let [bx, by] = room.place(back);
    let [fx, fy] = [room.mem.get(back.front_x()), room.mem.get(back.front_y())];
    put(&mut room, second, [bx + fx * 14.0 + fy * 5.0, by + fy * 14.0 - fx * 5.0]);
    println!(
        "back gate {:?}, z={}, front {:?}, default {}, door {}",
        room.place(back),
        room.mem.get(back.z()),
        [fx, fy],
        room.mem[back.default_action()],
        room.mem[back.equip_colors(0)]
    );
    let target = approach(&mut room, first, back, 8.0);
    println!("back start {:?}, target {target:?}, z {}", room.place(first), room.mem.get(first.z()));
    walk_until(&mut room, first, target, |r| current(r) != arena);
    println!("back end {:?} z {}; target {target:?}", room.place(first), room.mem.get(first.z()));
    assert_eq!(current(&room), 0);
    let gate = arena_gate(&mut room);
    assert!(room.map_door_is_open(door));
    assert_eq!(room.mem[gate.default_action()], ACTION_KNOCK_OUT);
    let target = approach(&mut room, first, gate, 8.0);
    walk_until(&mut room, first, target, |r| current(r) != 0);
    assert_eq!(current(&room), arena, "can return without asking twice");
}

#[test]
#[ignore = "a native visual proof"]
fn arena_gate_native_visual() {
    use crate::graphics::{camera::Camera, gl};
    use crate::ui::focus::Action;
    use crate::world::room::RoomPlace;

    let (mut room, hero) = new_town();
    let gate = arena_gate(&mut room);
    let guard = guard(&mut room, gate);
    let door = (room.mem[gate.equip_colors(0)] & 15) as i32;
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("arena-native");
    std::fs::create_dir_all(&output).unwrap();
    let inputs = output.join("input.txt");
    let frames = output.join("frames.txt");
    std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
    crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    assert!(room.display_setup((1440, 900), false));
    room.display_load_all_textures();
    let city = room.file("TOWN000", SDF_FILE_IS_SRF);
    room.call("MAPGEN.TEXTURESET", &[city as i32, 1, 0]);
    for index in 0..32 {
        let wave = room.file(&format!("MPWAWA{index:02}"), SDF_FILE_IS_RGB);
        let shimmer = room.file(&format!("MPSHIM{index:02}"), SDF_FILE_IS_RGB);
        room.water.texture_water[index] = room.mem.u32(wave + 2);
        room.water.texture_shimmer[index] = room.mem.u32(shimmer + 2);
    }
    crate::playtest::stop_recording_for_benchmark();
    room.menu = Default::default();
    room.engine.play_game_active = true;
    room.input.mouse_is_elsewhere = true;
    room.display.line_mode = 3;
    room.display.volumetric_shadows_on = true;
    nearby(&mut room, hero, guard);
    room.run(3);
    room.character_bone_frame_all();
    let rotation = room.map_get(0, MAP_ROOM_ROTATION).unwrap() as u16;
    let target = RoomPlace::new([0.; 3], rotation).apply([60.28, -33.61, 5.0]);
    let distance = 30.0;
    let picture = |room: &mut TestRoom, name: &str| {
        gl::skip(false);
        room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[44, 65, 34]);
        display_zbuffer_write_on();
        room.display_clear_buffers();
        room.display_look_from(&Camera {
            turn: [57344u16.wrapping_sub(rotation), 5500],
            turn_add: [0; 2],
            distance,
            wanted_distance: distance,
            target,
        });
        display_texture_off();
        display_blend_off();
        display_shade_off();
        display_zbuffer_on();
        display_cull_on();
        room.draw_world();
        room.gl_load_matrix(WINDOW_CAMERA_MATRIX);
        display_zbuffer_off();
        display_texture_on();
        display_blend_trans();
        room.windows_update();
        crate::playtest::drawing::save_picture(output.join(name).to_str().unwrap()).unwrap();
    };
    picture(&mut room, "00-warmup.bmp");
    picture(&mut room, "01-closed.bmp");
    let prompt = dialogue(&mut room, hero, guard);
    picture(&mut room, "02-dialogue.bmp");
    assert!(room.action_at_widget_for_test(0, prompt.ptr(), 11, Action::Confirm));
    let script = room.file("WARENA", SDF_FILE_IS_RUN);
    room.fast_run_script(script, FAST_FUNCTION_REFRESH, prompt.ptr());
    // ButtonImage animates from 255 down to 250 before delivering the click.
    for _ in 0..8 {
        if room.map_door_is_open(door) {
            break;
        }
        room.windows_update();
    }
    assert!(room.map_door_is_open(door), "native Confirm opens the gate");
    for frame in 0..=26 {
        if frame > 0 {
            room.run(2);
        }
        picture(&mut room, &format!("lift-{frame:03}.bmp"));
    }
    assert_eq!(room.mem[gate.default_action()], ACTION_KNOCK_OUT);
    picture(&mut room, "03-open.bmp");
}
