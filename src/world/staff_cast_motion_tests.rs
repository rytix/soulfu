// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Native casting timeline and visual comparison for the dedicated Wizard staff rig.
use super::test_room::TestRoom;
use crate::prelude::*;

fn wizard(room: &mut TestRoom, p: usize, tier: u16) -> Character {
    room.object.global_spawn_class = 1;
    let h = room.spawn("CPLAYER", [p as f32 * 16.0, -8.0], TEAM_GOOD, 0);
    room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, h.number());
    room.input.player_device_type[p] = PLAYER_DEVICE_KEYBOARD + p as u8;
    room.input.player_device_controls_active[p] = 1;
    room.mem[h.intelligence()] = 60;
    room.mem[h.dexterity()] = 10;
    room.mem[h.mana_max()] = 60;
    room.mem[h.mana()] = 60;
    room.mem.set(h.spin(), 16384);
    room.equip(h, 0, 365 + tier);
    room.equip(h, 1, 360 + tier);
    let n = h.number() as i32;
    assert!(room.arcane_set(n, 2, 232));
    assert!(room.arcane_set(n, 15, 232));
    room.display.map_side_xy = [1.0, 0.0];
    h
}

fn tick(room: &mut TestRoom) {
    room.character_local_player_control();
    room.run(1);
}

fn tap(room: &mut TestRoom, count: usize, button: usize) {
    for buttons in room.input.player_device_button_pressed.iter_mut().take(count) {
        buttons[button] = true;
    }
    tick(room);
    for buttons in room.input.player_device_button_unpressed.iter_mut().take(count) {
        buttons[button] = true;
    }
    tick(room);
}

#[test]
fn staff_cast_native_timeline_five_tiers() {
    for tier in 0..5 {
        let mut room = TestRoom::new();
        let h = wizard(&mut room, 0, tier);
        for _ in 0..5 {
            tick(&mut room);
        }
        let start_mana = room.mem[h.mana()];
        tap(&mut room, 1, 0);
        assert_eq!(room.mem[h.mana()], start_mana - 1);
        let mut release = None;
        let mut action_frames = 0;
        let mut action_indices = Vec::new();
        for t in 0..40 {
            if room.mem[h.action()] == ACTION_MAGIC as u8 {
                action_frames += 1;
                action_indices.push(room.mem.get(h.frame()));
            }
            if release.is_none() && !room.particles("PMISSILE").is_empty() {
                release = Some(t);
            }
            tick(&mut room);
        }
        println!(
            "tier={} mana={} action_frames={} action_indices={:?} missile_tick={:?}",
            tier + 1,
            room.mem[h.mana()],
            action_frames,
            action_indices,
            release
        );
        assert_eq!(action_frames, 36);
        assert_eq!(release, Some(19));
        assert_eq!(room.mem[h.action()], ACTION_STAND);
    }
}

#[test]
#[ignore = "native offscreen casting pose sequence"]
fn staff_cast_native_capture() {
    use crate::graphics::{camera::Camera, gl};
    let variant = std::env::var("CAST_CAPTURE").unwrap_or_else(|_| "new".into());
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join(format!("cast-{variant}"));
    std::fs::create_dir_all(&output).unwrap();
    let input = output.join("inputs.txt");
    let frames = output.join("frames.txt");
    std::fs::write(&input, "seed 5\n999 end\n").unwrap();
    crate::playtest::start(input.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    let mut room = TestRoom::new();
    room.engine.play_game_active = true;
    assert!(room.display_setup((1120, 840), false));
    room.display_load_all_textures();
    crate::playtest::stop_recording_for_benchmark();
    room.display.line_mode = 3;
    room.display.volumetric_shadows_on = false;
    let h = wizard(&mut room, 0, 4);
    let cap = |room: &mut TestRoom, label: &str, turn: u16| {
        room.character_bone_frame_all();
        gl::skip(false);
        let pos = room.place(h);
        let cam = Camera {
            turn: [turn, 4300],
            turn_add: [0; 2],
            distance: 12.5,
            wanted_distance: 12.5,
            target: [pos[0], pos[1], 2.5],
        };
        display_zbuffer_write_on();
        room.display_clear_buffers();
        room.display_look_from(&cam);
        display_texture_off();
        display_blend_off();
        display_shade_off();
        display_zbuffer_on();
        display_cull_on();
        room.draw_world();
        gl::show::<()>(|_, _| Ok(())).unwrap();
        crate::playtest::drawing::save_picture(output.join(format!("{label}.bmp")).to_str().unwrap()).unwrap();
        gl::skip(true);
    };
    for tier in 0..5 {
        room.equip(h, 0, 365 + tier);
        room.equip(h, 1, 360 + tier);
        assert!(room.arcane_set(h.number() as i32, 15, 232));
        room.mem[h.mana()] = 60;
        for _ in 0..5 {
            tick(&mut room);
        }
        cap(&mut room, &format!("tier{}-idle", tier + 1), 8000);
        tap(&mut room, 1, 0);
        for t in 0..40 {
            if t % 2 == 0 {
                cap(&mut room, &format!("tier{}-cast-{t:02}", tier + 1), 8000);
            }
            if tier == 4 && [4, 8, 12, 18, 20, 22, 30].contains(&t) {
                cap(&mut room, &format!("tier5-front-{t:02}"), 0);
                cap(&mut room, &format!("tier5-side-{t:02}"), 16384);
            }
            tick(&mut room);
        }
        for _ in 0..40 {
            tick(&mut room);
        }
    }
    // Targeted Teleport: prepare with normal click; actual confirmation uses the same native action.
    assert!(room.arcane_set(h.number() as i32, 2, 240));
    assert!(room.arcane_set(h.number() as i32, 15, 240));
    room.mem[h.mana()] = 60;
    tap(&mut room, 1, 0);
    assert!(room.arcane_target_active(h));
    room.input.player_device_xy[0] = [0., 1.];
    for _ in 0..8 {
        tick(&mut room);
    }
    room.input.player_device_xy[0] = [0., 0.];
    cap(&mut room, "target-aim", 8000);
    tap(&mut room, 1, 0);
    assert!(!room.arcane_target_active(h));
    for t in 0..38 {
        if t % 2 == 0 {
            cap(&mut room, &format!("target-cast-{t:02}"), 8000);
        }
        tick(&mut room);
    }
}

#[test]
fn staff_cast_area_and_immediate_effects() {
    let mut room = TestRoom::new();
    let h = wizard(&mut room, 0, 4);
    let n = h.number() as i32;
    for _ in 0..5 {
        tick(&mut room);
    }
    assert!(room.arcane_set(n, 2, 238));
    assert!(room.arcane_set(n, 15, 238));
    let mana = room.mem[h.mana()];
    tap(&mut room, 1, 0);
    assert!(room.mem[h.mana()] < mana);
    let mut area = None;
    for t in 0..40 {
        if area.is_none() && !room.particles("PFWALL").is_empty() {
            area = Some(t);
        }
        tick(&mut room);
    }
    println!("Flame Wall: native effect tick={area:?}");
    assert_eq!(area, Some(19));
    for _ in 0..90 {
        tick(&mut room);
    }
    room.mem[h.action()] = ACTION_STAND;
    room.mem[h.mana()] = 60;
    for op in [0, 1, 15] {
        assert!(room.arcane_set(n, op, 370));
    }
    tap(&mut room, 1, 0);
    println!(
        "Tier V instant: mana={} action={} particles={}",
        room.mem[h.mana()],
        room.mem[h.action()],
        room.particles("PARC").len()
    );
    // The Tier V staff refunds one mana through its existing 15 percent credit.
    assert_eq!(room.mem[h.mana()], 53);
    assert_eq!(room.mem[h.action()], ACTION_MAGIC as u8);
    assert!(!room.particles("PARC").is_empty());
}
