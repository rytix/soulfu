// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Isolated Wuff visual review: native scripts, rig, animation, and headless rendering.

use super::test_room::TestRoom;
use crate::prelude::*;

const CELLAR: u8 = 1;
const SEWERS: u8 = 2;
const CHEST: u32 = 2;
const HEAD: u32 = 6;
const ELF: u8 = 4;
const TAME_BUTTON: u8 = 3;
const DAMAGE_EDGE: u32 = 0;
const VIEW_IS_SPLIT: i32 = 1;
const VIEW_WANTED: i32 = 2;

// Same authored test arena, same seed/difficulty, two real map area labels.
// The scope check goes through MAPGEN, not a special test-only model selector.
fn scope(room: &mut TestRoom, area: u8) {
    room.map_clear();
    let arena = room.file("ARENA000", SDF_FILE_IS_SRF);
    assert!(room.map_add_room(arena, 0., 0., 0, 5, 0, 2, 0, 1, area, u16::MAX, 0));
    room.map_set(0, MAP_ROOM_CURRENT, 0);
    assert_eq!(room.call("MAPGEN.GETCURRENTAREA", &[]), i32::from(area));
}

fn model(room: &TestRoom, h: Character, slot: u32) -> Ptr {
    room.model_slot_get_ptr(h.model(slot).ptr())
}
fn texture(room: &TestRoom, h: Character, slot: u32, layer: u32) -> Ptr {
    room.model_slot_texture(h.model(slot).ptr(), layer)
}
fn v61_d() -> bool {
    std::env::var_os("WUFF_QA_V61_D").is_some()
}

fn assert_v6(room: &TestRoom, h: Character, calm: bool) {
    assert_eq!(model(room, h, 0), room.file("WUFFANIM", SDF_FILE_IS_RDY));
    assert_eq!(model(room, h, CHEST), room.file("WFCLBODY", SDF_FILE_IS_RDY));
    assert_eq!(model(room, h, HEAD), room.file("WFCLNOSE", SDF_FILE_IS_RDY));
    for (layer, name) in
        ["WFCLSKIN", "WFCLHAIR", if v61_d() { "WFCLSKIN" } else { "=WFCLFUR" }, "WFCLFORM"].iter().enumerate()
    {
        assert_eq!(texture(room, h, CHEST, layer as u32), room.file(name, SDF_FILE_IS_RGB));
    }
    assert_eq!(texture(room, h, HEAD, 1), room.file("WFCLNOS", SDF_FILE_IS_RGB));
    if v61_d() {
        assert_eq!(texture(room, h, HEAD, 2), room.file("=WFCLFUR", SDF_FILE_IS_RGB));
    }
    assert_eq!(texture(room, h, HEAD, 3), room.file(if calm { "=WFCLCAL" } else { "=WFCLANG" }, SDF_FILE_IS_RGB));
}

fn assert_classic(room: &TestRoom, h: Character, two_heads: bool) {
    assert_eq!(model(room, h, 0), room.file("WUFFANIM", SDF_FILE_IS_RDY));
    assert_eq!(model(room, h, CHEST), room.file(if two_heads { "WUFFBOD2" } else { "WUFFBODY" }, SDF_FILE_IS_RDY));
    assert_eq!(model(room, h, HEAD), room.file(if two_heads { "WUFFNOS2" } else { "WUFFNOSE" }, SDF_FILE_IS_RDY));
    assert_eq!(texture(room, h, CHEST, 2), room.file("=WUFF", SDF_FILE_IS_RGB));
    assert_eq!(texture(room, h, CHEST, 3), room.file("=WUFF", SDF_FILE_IS_RGB));
}

// Native RDY texture layers retain their source outline/alpha flags. Painted
// atlases must use texture coordinates rather than the old environment map.
fn material_flags(room: &TestRoom, file: Ptr) -> [Option<(u8, u8)>; 4] {
    let mut at = room.rdy_frame(file, 0, 0).texture_data;
    let mut flags = [None; 4];
    for entry in &mut flags {
        let mode = room.mem[at];
        at += 1;
        if mode == 0 {
            continue;
        }
        *entry = Some((room.mem[at], room.mem[at + 1]));
        at += 2;
        for _ in 0..2 {
            let count = room.mem.u16(at);
            at += 2;
            for _ in 0..count {
                let points = room.mem.u16(at);
                at += 2 + u32::from(points) * 4;
            }
        }
    }
    flags
}

fn stats(room: &TestRoom, h: Character) -> [u32; 12] {
    [
        room.mem[h.hits_max()] as u32,
        room.mem[h.hits()] as u32,
        room.mem[h.strength()] as u32,
        room.mem[h.dexterity()] as u32,
        room.mem[h.intelligence()] as u32,
        room.mem[h.height()] as u32,
        room.mem.get(h.box_size()).to_bits(),
        room.mem.get(h.experience_given()) as u32,
        room.mem.get(h.money()) as u32,
        room.mem.get(h.flags()) as u32,
        room.mem.get(h.mount()) as u32,
        room.mem.get(h.rider()) as u32,
    ]
}

#[test]
fn wuff_native_scope_and_legacy_variants() {
    let mut room = TestRoom::new();
    scope(&mut room, CELLAR);
    let original = room.spawn("CWUFF", [0., 0.], TEAM_MONSTER, 0);
    assert_v6(&room, original, false);
    room.call_for(original, "CWUFF.CLASSICMODELSETUP", &[]);
    assert_classic(&room, original, false);
    let before = stats(&room, original);
    // A fresh seeded room makes randomized subtype/loot stats comparable.
    drop(room);
    let mut room = TestRoom::new();
    scope(&mut room, SEWERS);
    let revised = room.spawn("CWUFF", [0., 0.], TEAM_MONSTER, 0);
    assert_v6(&room, revised, false);
    assert_eq!(stats(&room, revised), before, "visual treatment must not affect gameplay stats");
    room.obj_destroy(revised.ptr());
    for (subtype, two_heads) in [(64, false), (128, false), (192, true)] {
        let h = room.spawn("CWUFF", [0., 0.], TEAM_MONSTER, subtype);
        assert_classic(&room, h, two_heads);
        room.obj_destroy(h.ptr());
    }
    for team in [TEAM_NEUTRAL, TEAM_GOOD] {
        let h = room.spawn("CWUFF", [0., 0.], team, 0);
        assert_v6(&room, h, true);
        room.obj_destroy(h.ptr());
    }
    println!(
        "Only ordinary single-headed Wuff globally changes; original rig, stats, all legacy subtypes and team routing verified"
    );
}

fn native_positions(room: &mut TestRoom, file: Ptr, skeleton: Ptr) -> Vec<[f32; 3]> {
    let pose = room.rdy_frame(file, 0, 0);
    assert_eq!((pose.num_bone, pose.num_joint), (22, 30));
    room.render_bone_frame(pose.base_model_data, pose.bone_data, skeleton);
    (0..u32::from(pose.num_vertex)).map(|i| [0, 4, 8].map(|at| room.mem.f32(pose.vertex_data + i * 64 + at))).collect()
}
fn bounds(points: impl Iterator<Item = [f32; 3]>) -> [[f32; 3]; 2] {
    let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for p in points {
        assert!(p.iter().all(|v| v.is_finite()));
        for k in 0..3 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    [lo, hi]
}

#[test]
fn wuff_native_all_302_rig_poses_and_exact_v5_proportions() {
    let mut room = TestRoom::new();
    // The historical art is not part of the playable archive. Decode its exact
    // test fixtures into this disposable room only, using the native pipeline.
    room.sdf_flag_clear(SDF_FLAG_WAS_UPDATED);
    let stack = room.mem.enter();
    let name = room.mem.alloca(9);
    for (key, bytes) in [
        ("WFCLV5", include_bytes!("../../tests/fixtures/wuff/WFCLV5.DDD").as_slice()),
        ("WFCLV6", include_bytes!("../../tests/fixtures/wuff/WFCLV6.DDD").as_slice()),
        ("WFCLN6", include_bytes!("../../tests/fixtures/wuff/WFCLN6.DDD").as_slice()),
    ] {
        assert_eq!(room.sdf_find_filetype(key, SDF_FILE_IS_DDD), NULL);
        room.mem.set_str(name, key);
        assert!(room.sdf_add_decoded(name, SDF_FILE_IS_DDD, bytes));
        let index = room.sdf_find_filetype(key, SDF_FILE_IS_DDD);
        assert!(room.decode_ddd(index, name));
    }
    room.mem.leave(stack);
    room.ddd_magic_update_thing(SDF_FLAG_WAS_UPDATED);
    room.render_crunch_all(SDF_FLAG_WAS_UPDATED);
    let anim = room.file("WUFFANIM", SDF_FILE_IS_RDY);
    let classic = room.file("WUFFBODY", SDF_FILE_IS_RDY);
    let v5 = room.file("WFCLV5", SDF_FILE_IS_RDY); // Test-only V5 source geometry.
    let v6 = room.file("WFCLBODY", SDF_FILE_IS_RDY);
    let head = room.file("WFCLNOSE", SDF_FILE_IS_RDY);
    assert_eq!(room.mem.u16(anim + 4), 302);
    assert_eq!(material_flags(&room, classic), [Some((24, 255)), Some((24, 255)), Some((198, 255)), Some((68, 239))]);
    assert_eq!(
        material_flags(&room, v6),
        [Some((16, 255)), Some((16, 255)), Some((if v61_d() { 80 } else { 198 }, 255)), Some((16, 255))]
    );
    assert_eq!(
        material_flags(&room, head),
        [None, Some((0, 255)), if v61_d() { Some((198, 255)) } else { None }, Some((98, 246))]
    );
    let baseline_body = room.file("WFCLV6", SDF_FILE_IS_RDY);
    let baseline_head = room.file("WFCLN6", SDF_FILE_IS_RDY);
    let mut max_attachment_delta: f32 = 0.;

    let mut max_pos: f32 = 0.;
    let mut max_envelope: f32 = 0.;
    let mut max_classic: f32 = 0.;
    let mut actions = std::collections::BTreeSet::new();
    for frame in 0..302u16 {
        let source = room.rdy_frame(anim, frame, 0);
        actions.insert(room.mem[source.frame_data]);
        let skeleton = source.frame_data + 11;
        let a = native_positions(&mut room, v5, skeleton);
        let b = native_positions(&mut room, v6, skeleton);
        let old = native_positions(&mut room, classic, skeleton);
        let h = native_positions(&mut room, head, skeleton);
        assert_eq!((a.len(), b.len(), old.len(), h.len()), (841, 1096, 285, if v61_d() { 39 } else { 27 }));
        let old_b = native_positions(&mut room, baseline_body, skeleton);
        let old_h = native_positions(&mut room, baseline_head, skeleton);
        assert_eq!(old_b, b, "all accepted body positions remain identical at frame {frame}");
        assert_eq!(&old_h[..], &h[..27], "all accepted head positions remain identical at frame {frame}");
        if v61_d() {
            for (head_id, body_id) in
                [128, 129, 130, 126, 127, 125, 123, 124, 122, 119, 121, 120].into_iter().enumerate()
            {
                for k in 0..3 {
                    max_attachment_delta = max_attachment_delta.max((h[27 + head_id][k] - b[body_id][k]).abs());
                }
            }
        }
        for (p, q) in a.iter().zip(&b) {
            for k in 0..3 {
                max_pos = max_pos.max((p[k] - q[k]).abs());
            }
        }
        for (p, q) in old.iter().zip(&b) {
            for k in 0..3 {
                max_classic = max_classic.max((p[k] - q[k]).abs());
            }
        }
        let [la, ha] = bounds(a.iter().chain(&h).copied());
        let [lb, hb] = bounds(b.iter().chain(&h).copied());
        for k in 0..3 {
            max_envelope = max_envelope.max((la[k] - lb[k]).abs()).max((ha[k] - hb[k]).abs());
        }
    }
    assert!(actions.len() >= 17);
    assert!(max_attachment_delta <= 0.006, "moved cutout pose delta={max_attachment_delta}ft");
    println!("V6.1 exact accepted body/head poses; relocated mouth cutout max delta={max_attachment_delta}ft");
    assert!(max_pos <= 0.0001, "native V5 vertex pose difference {max_pos}");
    assert!(max_envelope <= 0.001, "native overall V5 envelope difference {max_envelope}");
    assert!(max_classic <= 0.0001, "classic body original vertex prefix {max_classic}");
    println!(
        "302 native poses, actions={}, V5 retained vertex max delta={}ft, original body max delta={}ft, envelope max delta={}ft",
        actions.len(),
        max_pos,
        max_classic,
        max_envelope
    );
}

#[test]
fn wuff_native_tame_refreshes_the_real_eye_texture() {
    let mut room = TestRoom::new();
    scope(&mut room, SEWERS);
    let elf = room.spawn_player([0., 0.], ELF);
    room.mem[elf.level()] = 10;
    room.mem[elf.strength()] = 50;
    room.mem[elf.dexterity()] = 50;
    room.mem[elf.intelligence()] = 50;
    room.mem[elf.hits_max()] = 30;
    room.mem[elf.hits()] = 30;
    let animal = room.spawn("CWUFF", [0., 4.], TEAM_MONSTER, 0);
    room.mem[animal.hits_max()] = 8;
    room.mem[animal.hits()] = 8;
    room.mem[animal.strength()] = 5;
    room.mem.set(animal.ai_timer(), 30000);
    assert_v6(&room, animal, false);
    room.push(TAME_BUTTON);
    room.play(30);
    room.let_go(TAME_BUTTON);
    room.play(80);
    assert_eq!(room.mem[animal.team()], TEAM_GOOD);
    assert_eq!(room.mem.get(animal.owner()), elf.number());
    assert_v6(&room, animal, true);
    let old_hits = room.mem[animal.hits()];
    room.call("MAPGEN.SETUP", &[]);
    room.call("MAPGEN.SETCURRENTROOM", &[0]);
    let arena = room.file("ARENA000", SDF_FILE_IS_SRF) as i32;
    let dest = super::forest_tests::neighbors(&room, 0)
        .into_iter()
        .find(|n| room.map_get(*n, MAP_ROOM_SRF) != Some(arena))
        .expect("Castle campaign exit");
    for next in [dest, 0, dest, 0] {
        room.call("CDOOR.CHANGEROOM", &[next, 0]);
        assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(next));
        assert_eq!(room.mem.get(animal.owner()), elf.number());
        assert_eq!(room.mem[animal.hits()], old_hits);
        assert_v6(&room, animal, true);
    }
    let path = std::env::temp_dir().join(format!("wuff-global-save-{}.dat", std::process::id()));
    assert!(!path.exists());
    let file = room.fopen(path.to_str().unwrap(), "wb");
    assert_ne!(file, 0);
    room.save_campaign_data(file, 0);
    room.files.close(file);
    for _ in 0..2 {
        let file = room.fopen(path.to_str().unwrap(), "rb");
        assert_ne!(file, 0);
        room.load_campaign_data(file, 0);
        room.files.close(file);
        assert_eq!(room.mem.get(animal.owner()), elf.number());
        assert_eq!(room.mem[animal.hits()], old_hits);
        assert_v6(&room, animal, true);
    }
    std::fs::remove_file(path).unwrap();
    println!(
        "Actual Elf tame, 4 native campaign transfers, 2 real save reloads; approved calm atlas/owner/HP retained"
    );
}

fn party(room: &mut TestRoom, count: usize) -> Vec<Character> {
    for p in 0..4 {
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p * 2, MAX_CHARACTER);
        room.input.player_device_type[p as usize] = 0;
    }
    let places = [[0., 8.], [-12., 8.], [12., 8.], [0., 19.]];
    let players: Vec<_> = (0..count)
        .map(|p| {
            room.object.global_spawn_class = 0;
            room.spawn("CPLAYER", places[p], TEAM_GOOD, 0)
        })
        .collect();
    for (p, player) in players.iter().enumerate() {
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, player.number());
        room.input.player_device_type[p] = PLAYER_DEVICE_KEYBOARD + p as u8;
        room.mem[player.hits_max()] = 200;
        room.mem[player.hits()] = 200;
        room.mem[player.defense(DAMAGE_EDGE)] = 0;
        room.mem.set(player.ai_timer(), 60000);
    }
    players
}

fn motion_case(area: u8, count: usize) -> (Vec<[u32; 8]>, bool, bool, bool) {
    let mut room = TestRoom::new();
    scope(&mut room, area);
    let players = party(&mut room, count);
    assert_eq!(room.split_players().len(), count);
    let h = room.spawn("CWUFF", [0., 0.], TEAM_MONSTER, 0);
    if area == SEWERS {
        assert_v6(&room, h, false);
    } else {
        room.call_for(h, "CWUFF.CLASSICMODELSETUP", &[]);
        assert_classic(&room, h, false);
    }
    room.mem.set(h.ai_timer(), 60000);
    room.mem.set(h.goto(), [0., 3.]);
    let mut trace = vec![];
    let mut walked = false;
    let mut leaped = false;
    let mut damaged = false;
    let mut sample = |r: &TestRoom| {
        let [x, y] = r.place(h);
        trace.push([
            x.to_bits(),
            y.to_bits(),
            r.mem.get(h.z()).to_bits(),
            r.mem[h.action()] as u32,
            r.mem.get(h.frame()) as u32,
            r.mem[h.charge()] as u32,
            r.mem[players[0].hits()] as u32,
            r.mem.get(h.spin()) as u32,
        ]);
        walked |= r.mem[h.action()] == ACTION_WALK as u8;
        leaped |= r.mem[h.action()] == ACTION_BASH_LEFT;
        damaged |= players.iter().any(|p| r.mem[p.hits()] < 200);
    };
    for _ in 0..20 {
        room.run(1);
        sample(&room);
    }
    assert!(room.place(h)[1] > 0.5, "Wuff actually moves under its original locomotion");
    room.mem.set(h.goto(), [0., 8.]);
    // Original charge/release button path, not forced animation frames.
    for _ in 0..45 {
        room.press(h, 0);
        room.run(1);
        sample(&room);
    }
    assert!(room.mem[h.charge()] > 0);
    room.release(h, 0);
    for _ in 0..50 {
        room.run(1);
        sample(&room);
    }
    (trace, walked, leaped, damaged)
}

#[test]
fn wuff_native_1_2_4_actual_walk_and_leap_match_classic() {
    for count in [1, 2, 4] {
        let old = motion_case(CELLAR, count);
        let new = motion_case(SEWERS, count);
        assert_eq!(old, new, "old/revised movement, action frames and party health diverged with {count} players");
        assert!(
            new.1 && new.2 && new.3,
            "real walk, leap and hit need to occur for {count} players: {:?}",
            (new.1, new.2, new.3)
        );
        println!("{count} players: {} identical frames, actual walk/leap/contact damage", new.0.len());
    }
}

#[test]
#[ignore = "isolated native art review, headless software capture"]
fn wuff_native_visual_capture() {
    use crate::graphics::{camera::Camera, gl};
    let home = std::env::var("WUFF_QA_HOME").unwrap();
    for v in ["HOME", "USERPROFILE"] {
        assert_eq!(std::env::var(v).unwrap(), home);
    }
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(std::env::var("WUFF_QA_CAPTURE_DIR").unwrap_or_else(|_| "wuff-native".into()));
    std::fs::create_dir_all(&output).unwrap();
    let input = output.join("inputs.txt");
    std::fs::write(&input, "seed 5\n99999 end\n").unwrap();
    crate::playtest::start(input.to_str().unwrap(), output.join("frames.txt").to_str().unwrap()).unwrap();
    let mut room = TestRoom::new();
    room.engine.play_game_active = true;
    assert!(room.display_setup((1280, 960), false));
    room.display_load_all_textures();
    crate::playtest::stop_recording_for_benchmark();
    room.display.line_mode = if std::env::var_os("WUFF_QA_LINES_OFF").is_some() { 2 } else { 3 };
    room.display.volumetric_shadows_on = true;
    // Real decoded RGBs must be on the card, size-supported, and correctly keyed.
    for (name, size, alpha) in [
        ("WFCLSKIN", 512, 0),
        ("WFCLHAIR", 512, 0),
        ("WFCLNOS", 512, 0),
        ("WFCLFORM", 512, 0),
        ("=WFCLFUR", 128, 2),
        ("=WFCLANG", 512, 2),
        ("=WFCLCAL", 512, 2),
    ] {
        let data = room.file(name, SDF_FILE_IS_RGB);
        assert_eq!([room.sdf_read_unsigned_short(data + 6), room.sdf_read_unsigned_short(data + 8)], [size, size]);
        let flags = room.sdf_read_unsigned_short(data);
        assert_eq!(flags & 3, alpha, "{name} alpha");
        assert_ne!(flags & 4, 0, "{name} texture was not uploaded");
    }
    let capture = |r: &mut TestRoom, label: &str, turn: u16, tilt: u16, distance: f32, target: [f32; 3]| {
        r.character_bone_frame_all();
        gl::skip(false);
        display_zbuffer_write_on();
        r.display_clear_buffers();
        r.display_look_from(&Camera {
            turn: [turn, tilt],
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
        r.draw_world();
        gl::show::<()>(|_, _| Ok(())).unwrap();
        crate::playtest::drawing::save_picture(output.join(format!("{label}.bmp")).to_str().unwrap()).unwrap();
        gl::skip(true);
    };
    let diagnosis = std::env::var_os("WUFF_QA_FACE_ONLY").is_some();
    for (area, version) in [(CELLAR, "classic"), (SEWERS, "v6")] {
        if diagnosis && area == CELLAR {
            continue;
        }
        room.obj_setup();
        scope(&mut room, area);
        let h = room.spawn("CWUFF", [0., 0.], TEAM_MONSTER, 0);
        // Compare both original and revised actors in the same Sewers lighting and room.
        // For the original, its actual classic script binding was selected in the other
        // area; changing only map metadata doesn't change the already spawned model.
        if area == CELLAR {
            scope(&mut room, SEWERS);
            room.call_for(h, "CWUFF.CLASSICMODELSETUP", &[]);
            assert_classic(&room, h, false);
        } else {
            assert_v6(&room, h, false);
        }
        room.mem.set(h.ai_timer(), 60000);
        room.run(1);
        room.mem.set(h.spin(), 16384);
        room.mem.set(h.frame(), 1);
        room.mem.set(h.eye_frame(), 0);
        for (label, turn) in [("front", 16384), ("quarter", 8192), ("profile", 0), ("rear-quarter", 57344)] {
            capture(&mut room, &format!("{version}-{label}"), turn, 3600, 15., [0., 0., 1.65]);
        }
        capture(&mut room, &format!("{version}-face"), 8192, 2500, 9., [0., 1.8, 2.1]);
        if diagnosis {
            return;
        }
        capture(&mut room, &format!("{version}-game"), 8192, 10500, 45., [0., 0., 1.6]);
        for e in [0, 4, 7, 16] {
            room.mem.set(h.eye_frame(), e);
            capture(&mut room, &format!("{version}-blink-{e}"), 8192, 2500, 9., [0., 1.8, 2.1]);
        }
        room.mem.set(h.eye_frame(), 0);
        room.mem.set(h.goto(), [0., 4.]);
        for i in 0..3 {
            room.run(7);
            let [x, y] = room.place(h);
            let z = room.mem.get(h.z());
            capture(&mut room, &format!("{version}-walk-{i}"), 8192, 3600, 15., [x, y, z + 1.65]);
            println!("{version} walk {i}: action={} frame={}", room.mem[h.action()], room.mem.get(h.frame()));
        }
        room.mem.set(h.goto(), [0., 16.]);
        for _ in 0..45 {
            room.press(h, 0);
            room.run(1);
        }
        room.release(h, 0);
        for i in 0..5 {
            room.run(3);
            let [x, y] = room.place(h);
            let z = room.mem.get(h.z());
            capture(&mut room, &format!("{version}-leap-{i}"), 8192, 3600, 16., [x, y, z + 1.8]);
            println!("{version} leap {i}: action={} frame={}", room.mem[h.action()], room.mem.get(h.frame()));
        }
    }
    room.obj_setup();
    scope(&mut room, SEWERS);
    let calm = room.spawn("CWUFF", [0., 0.], TEAM_GOOD, 0);
    assert_v6(&room, calm, true);
    room.mem.set(calm.frame(), 1);
    room.mem.set(calm.eye_frame(), 0);
    capture(&mut room, "v6-good-face", 8192, 2500, 9., [0., 1.8, 2.1]);
    // Actual local view setup, including real independent split views for 2/4.
    for count in [1, 2, 4] {
        room.obj_setup();
        scope(&mut room, SEWERS);
        let _players = party(&mut room, count);
        let h = room.spawn("CWUFF", [0., 3.], TEAM_MONSTER, 0);
        assert_v6(&room, h, false);
        room.mem.set(h.ai_timer(), 60000);
        room.run(4);
        room.view_set(VIEW_WANTED, 1);
        room.split_update();
        assert_eq!(room.split_players().len(), count);
        if count == 1 {
            capture(&mut room, "v6-party-1", 8192, 10500, 45., [0., 5., 1.6]);
        } else {
            assert_eq!(room.view_get(VIEW_IS_SPLIT), 1);
            gl::skip(false);
            display_zbuffer_write_on();
            room.display_clear_buffers();
            room.draw_views();
            gl::show::<()>(|_, _| Ok(())).unwrap();
            crate::playtest::drawing::save_picture(output.join(format!("v6-party-{count}.bmp")).to_str().unwrap())
                .unwrap();
            gl::skip(true);
        }
    }
}

fn live_wuffs(room: &TestRoom) -> Vec<Character> {
    let file = room.file("CWUFF", SDF_FILE_IS_RUN);
    (0..MAX_CHARACTER as u32)
        .map(Character::nth)
        .filter(|ch| room.is_alive(*ch) && room.object.main_character_script_start[ch.number() as usize] == file)
        .collect()
}

#[test]
fn wuff_native_global_all_area_teams_and_borrowed_rig_negatives() {
    let mut room = TestRoom::new();
    for area in 0..=12u8 {
        scope(&mut room, area);
        for (subtype, team) in [(0, TEAM_MONSTER), (1, TEAM_GOOD), (8, TEAM_EVIL), (63, TEAM_NEUTRAL)] {
            let h = room.spawn("CWUFF", [0., 0.], team, subtype);
            assert_v6(&room, h, team == TEAM_GOOD || team == TEAM_NEUTRAL);
            assert_eq!(room.mem[h.equip_colors(0)] >> 6, 0);
            assert_eq!(room.mem[h.equip_colors(0)] & 8, 0);
            room.obj_destroy(h.ptr());
        }
        for (subtype, heads) in [(64, false), (128, false), (192, true)] {
            let h = room.spawn("CWUFF", [0., 0.], TEAM_MONSTER, subtype);
            assert_classic(&room, h, heads);
            if heads {
                room.mem[h.equip_colors(0)] &= !8;
                room.run_function(h, FAST_FUNCTION_MODELSETUP);
                assert_classic(&room, h, false);
            }
            room.obj_destroy(h.ptr());
        }
    }
    for area in [SEWERS, 4] {
        scope(&mut room, area);
        let statue = room.spawn("CSTATUE", [0., 0.], TEAM_NEUTRAL, 64);
        assert_classic(&room, statue, false);
        room.obj_destroy(statue.ptr());
        for shape in [1u8, 3u8] {
            let druid = room.spawn_player([0., 0.], 8);
            room.mem[druid.level()] = 1;
            for field in [druid.strength(), druid.dexterity(), druid.intelligence()] {
                room.mem[field] = 50;
            }
            room.mem[druid.hits_max()] = 50;
            room.mem[druid.hits()] = 50;
            room.play(5);
            room.push(3);
            room.play(16);
            assert_eq!(room.wheel_get(druid.number() as i32, 0), 5);
            room.wheel_set(druid.number() as i32, 1, shape as i32);
            room.let_go(3);
            room.play(14);
            assert_eq!(room.mem[druid.chosen()], shape);
            if shape == 1 {
                assert_eq!(model(&room, druid, 0), room.file("KDF1", SDF_FILE_IS_RDY));
                assert_eq!(model(&room, druid, CHEST), room.file("KDF1B", SDF_FILE_IS_RDY));
                assert_eq!(model(&room, druid, HEAD), room.file("KDF1H", SDF_FILE_IS_RDY));
                assert_eq!(texture(&room, druid, CHEST, 2), room.file("=KDF1T", SDF_FILE_IS_RGB));
                assert_eq!(texture(&room, druid, CHEST, 3), room.file("KDF1D", SDF_FILE_IS_RGB));
                assert_eq!(texture(&room, druid, HEAD, 3), room.file("=KDF1E", SDF_FILE_IS_RGB));
            } else {
                assert_eq!(model(&room, druid, 0), room.file("KDF3", SDF_FILE_IS_RDY));
                assert_eq!(model(&room, druid, CHEST), NULL);
                assert_eq!(model(&room, druid, HEAD), NULL);
                assert_eq!(texture(&room, druid, 0, 0), room.file("KDF3A", SDF_FILE_IS_RGB));
            }
            for slot in 0..15 {
                assert_ne!(model(&room, druid, slot), room.file("WFCLBODY", SDF_FILE_IS_RDY));
                assert_ne!(model(&room, druid, slot), room.file("WFCLNOSE", SDF_FILE_IS_RDY));
            }
            room.obj_destroy(druid.ptr());
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER, MAX_CHARACTER);
            room.obj_setup();
        }
    }
    println!(
        "13 area labels: actual common/4 teams preserved; all Dire/Winter/Hot Dog classical, head-loss classical; real Druid Wolf/Bear exclusive KDF rigs and Wuff/Gremf statues classical in Sewers/Upper"
    );
}

#[test]
fn wuff_native_global_authored_room_and_random_slots() {
    let mut room = TestRoom::new();
    for (name, group, area, count, common) in [
        ("SEWERBS1", 0, 2, 1, true),
        ("SEWERBS1", 1, 2, 3, true),
        ("UPPER008", 0, 4, 1, true),
        ("MINESBS1", 0, 6, 1, false),
    ] {
        room.obj_setup();
        scope(&mut room, area);
        room.room.global_room_active_group = group;
        let (srf, wall) = (room.file(name, SDF_FILE_IS_SRF), room.file("WALLSET0", SDF_FILE_IS_DDD));
        room.map_enter_room(srf, wall, -1);
        let mobs = live_wuffs(&room);
        assert_eq!(mobs.len(), count, "{name} group{group}");
        for mob in mobs {
            if common {
                assert_v6(&room, mob, matches!(room.mem[mob.team()], TEAM_NEUTRAL | TEAM_GOOD));
            } else {
                assert_eq!(room.mem[mob.equip_colors(0)] >> 6, 2);
                assert_classic(&room, mob, false);
            }
        }
        println!("authored {name} group{group}: {count} real Wuff, common={common}");
    }
    room.obj_setup();
    let file = room.file("CWUFF", SDF_FILE_IS_RUN) as i32;
    for (area, slot, mask) in [(0, 6, 3), (0, 9, 12), (4, 3, 3), (4, 15, 3), (5, 5, 7), (5, 11, 14), (6, 6, 14)] {
        scope(&mut room, area as u8);
        let mut seen = 0;
        for low in 0..16 {
            let seed = slot * 16 + low;
            assert_eq!(room.call("CRANDOM.GETSCRIPT", &[seed, area]), file);
            let sub = room.call("CRANDOM.GETSUBTYPE", &[seed, area]) as u8;
            seen |= 1 << (sub >> 6);
            assert_ne!(mask & (1 << (sub >> 6)), 0);
            let h = room.spawn("CWUFF", [0., 0.], TEAM_MONSTER, sub);
            if sub >> 6 == 0 {
                assert_v6(&room, h, false);
            } else {
                assert_classic(&room, h, sub >> 6 == 3);
            }
            room.obj_destroy(h.ptr());
        }
        assert_eq!(seen, mask);
    }
    println!("112 actual CRANDOM seed choices from all seven Wuff slots verified; approved regional variants retained");
}

#[test]
fn wuff_native_global_dire_helper_and_real_preview_hooks() {
    let mut room = TestRoom::new();
    scope(&mut room, 4);
    let parent = room.spawn("CWUFF", [0., 0.], TEAM_MONSTER, 64);
    assert_classic(&room, parent, false);
    room.mem[parent.action()] = ACTION_EXTRA as u8;
    room.mem[parent.event()] = 8;
    room.run_function(parent, FAST_FUNCTION_FRAMEEVENT);
    let kids: Vec<_> = live_wuffs(&room).into_iter().filter(|ch| *ch != parent).collect();
    assert_eq!(kids.len(), 1);
    assert_eq!(room.mem.get(kids[0].owner()), parent.number());
    assert_v6(&room, kids[0], false);
    assert_classic(&room, parent, false);
    room.obj_setup();
    for name in ["WLOAD", "WSPAWN"] {
        let file = room.file(name, SDF_FILE_IS_RUN);
        let ptr = room.obj_spawn(WINDOW, 0., 0., 0., file, 65535);
        let win = Window::from_ptr(ptr).unwrap();
        for sub in [0u8, 64, 128, 192] {
            room.mem[win.equip_colors(0)] = sub;
            assert_eq!(
                room.call_as(ptr, &format!("{name}.MONSTERSETUP"), &[21, 1]),
                room.file("CWUFF", SDF_FILE_IS_RUN) as i32
            );
            assert_eq!(
                room.call_as(ptr, &format!("{name}.MONSTERSETUP"), &[21, 0]),
                room.file("WUFFANIM", SDF_FILE_IS_RDY) as i32
            );
            let chest = room.model_slot_get_ptr(win.model(CHEST).ptr());
            let head = room.model_slot_get_ptr(win.model(HEAD).ptr());
            assert_eq!(chest, room.file(if sub == 0 { "WFCLBODY" } else { "WUFFBODY" }, SDF_FILE_IS_RDY));
            assert_eq!(head, room.file(if sub == 0 { "WFCLNOSE" } else { "WUFFNOSE" }, SDF_FILE_IS_RDY));
        }
        room.obj_destroy(ptr);
    }
    println!(
        "Dire native frame event spawned common helper with same owner/team; actual WLOAD/WSPAWN class21 preview scripts use exact subtype art"
    );
}
