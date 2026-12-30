// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.
//! Native Tower models, new pages and their controls.
use super::*;
use crate::world::test_room::TestRoom;

const GEAR: [(u8, u16, &str, u32); 8] = [
    (1, 1800, "TWROBE", 2),
    (2, 1808, "TWVEST", 2),
    (5, 1816, "TWMAIL", 2),
    (2, 1824, "TWLEGS", 1),
    (2, 1832, "TWMACE", 12),
    (2, 1840, "TWAEGIS", 11),
    (5, 1848, "TWBLADE", 12),
    (3, 1856, "TWTOOLS", 2),
];
const DAMAGE_VOLT: u32 = 5;

#[test]
fn native_arcane_field_controls_ordinary_tower_armor_not_boss_or_allies() {
    let mut r=TestRoom::new();
    let (h,_)=prepare(&mut r,373);
    r.set_water(WATER_TYPE_WATER,-50.0);
    r.arcane_spell_click(h,2);
    let fields=r.particles("PARC");
    assert_eq!(fields.len(),1);
    let field=fields[0];
    let center=[r.mem.get(field.x()),r.mem.get(field.y()),r.mem.get(field.z())];
    let armor=r.spawn("CWTPLATE",[center[X]+2.,center[Y]],TEAM_MONSTER,0);
    let boss=r.spawn("CSOVJAG",[center[X]-3.,center[Y]],TEAM_MONSTER,0);
    let ally=r.spawn("CPORC",[center[X],center[Y]+3.],TEAM_GOOD,0);
    for f in [armor,boss,ally] {r.mem.set(f.ai_timer(),60000);}
    let armor_hp=r.mem[armor.hits()];
    r.run(6);
    assert!(r.arcane.0[armor.number() as usize].field_control_end>r.engine.main_game_frame);
    assert_eq!(r.arcane.0[boss.number() as usize].field_control_end,0);
    assert_eq!(r.arcane.0[ally.number() as usize].field_control_end,0);
    assert_eq!(r.mem[armor.hits()],armor_hp,"Singularity remains a control spell, no direct damage");
    r.mem[armor.action()]=ACTION_WALK;
    r.mem[armor.default_action()]=ACTION_WALK;
    r.mem.set(armor.goto(),[center[X]+15.,center[Y]]);
    r.character_update_all();
    let v=r.mem.get(armor.velocity());
    assert!(v[X].hypot(v[Y])<=0.06,"native scripted walk speed slowed: {v:?}");
    r.obj_destroy(field.ptr());
    r.run(13);
    assert!(r.engine.main_game_frame>=r.arcane.0[armor.number() as usize].field_control_end);
}
const SPELLS: [(u16, u8); 6] = [(234, 4), (241, 4), (253, 6), (254, 6), (255, 6), (375, 8)];

fn equip_tower(r: &mut TestRoom, h: Character, idx: usize) {
    let (class, _, _, _) = GEAR[idx];
    r.mem[h.class()] = class;
    r.mem[h.strength()] = 60;
    r.mem[h.dexterity()] = 60;
    r.mem[h.intelligence()] = 60;
    r.mem.set_item(
        h.body_armor(),
        match class {
            1 => 1800,
            2 => 1808,
            5 => 1816,
            _ => 1856,
        },
    );
    r.mem.set_item(h.leg_armor(), if class == 2 || class == 5 { 1824 } else { 0 });
    r.equip(
        h,
        0,
        if idx == 5 {
            1840
        } else if class == 1 {
            369
        } else {
            0
        },
    );
    r.equip(
        h,
        1,
        match idx {
            4 => 1832,
            6 => 1848,
            0 => 364,
            _ => 0,
        },
    );
    r.mem.set(h.spin(), 0);
    r.run(2);
}
#[test]
fn tower_items_keep_class_slots_and_held_models() {
    let mut r = TestRoom::new();
    let h = r.spawn_player([0., 0.], 1);
    for (idx, (class, id, name, slot)) in GEAR.into_iter().enumerate() {
        equip_tower(&mut r, h, idx);
        assert_eq!(r.model_slot_get_ptr(h.model(slot).ptr()), r.file(name, SDF_FILE_IS_RDY), "{id}");
        for other in 0..=8 {
            r.mem[h.class()] = other;
            assert_eq!(
                r.call_for(h, "CLASSES.CANUSE", &[h.ptr() as i32, id as i32]) != 0,
                other == class || (id == 1824 && other == 5),
                "item {id} class {other}"
            );
        }
        r.mem[h.class()] = class;
        // The Mystic mail and blade now require DEX30, not INT. Test the approved
        // exact thresholds, rather than assuming every Tower item requires intelligence.
        let (strength, dexterity, intelligence) = match id {
            1800 => (0, 0, 45),
            1808 => (0, 0, 35),
            1816 => (0, 30, 0),
            1824 => (0, 0, 30), // Healer; the Mystic alternative is checked below.
            1832 => (20, 0, 30),
            1840 => (15, 0, 35),
            1848 => (0, 30, 0),
            1856 => (0, 0, 35),
            _ => unreachable!(),
        };
        let args = [h.ptr() as i32, id as i32];
        assert_eq!(r.call_for(h, "CLASSES.REQUIREDDEX", &args), dexterity as i32);
        assert_eq!(r.call_for(h, "CLASSES.REQUIREDINT", &args), intelligence as i32);
        r.mem[h.strength()] = strength;
        r.mem[h.dexterity()] = dexterity;
        r.mem[h.intelligence()] = intelligence;
        assert_eq!(r.call_for(h, "WBAG.ISSTRONGENOUGH", &args), 1, "item {id} at exact threshold");
        if strength > 0 {
            r.mem[h.strength()] -= 1;
            assert_eq!(r.call_for(h, "WBAG.ISSTRONGENOUGH", &args), 0, "item {id} STR");
            r.mem[h.strength()] = strength;
        }
        if dexterity > 0 {
            r.mem[h.dexterity()] -= 1;
            assert_eq!(r.call_for(h, "WBAG.ISSTRONGENOUGH", &args), 0, "item {id} DEX");
            r.mem[h.dexterity()] = dexterity;
        }
        if intelligence > 0 {
            r.mem[h.intelligence()] -= 1;
            assert_eq!(r.call_for(h, "WBAG.ISSTRONGENOUGH", &args), 0, "item {id} INT");
            r.mem[h.intelligence()] = intelligence;
        }
        if id == 1824 {
            r.mem[h.class()] = 5;
            r.mem[h.intelligence()] = 0;
            r.mem[h.dexterity()] = 29;
            assert_eq!(r.call_for(h, "CLASSES.REQUIREDINT", &args), 0);
            assert_eq!(r.call_for(h, "CLASSES.REQUIREDDEX", &args), 30);
            assert_eq!(r.call_for(h, "WBAG.ISSTRONGENOUGH", &args), 0);
            r.mem[h.dexterity()] = 30;
            assert_eq!(r.call_for(h, "WBAG.ISSTRONGENOUGH", &args), 1);
        }
    }
}
#[test]
fn tower_catalogue_has_eight_unique_items() {
    let mut r = TestRoom::new();
    for (i, (_, id, _, _)) in GEAR.into_iter().enumerate() {
        assert_eq!(r.call("ITWGEAR.CATALOGUE", &[i as i32]), id as i32);
    }
    for invalid in [-1, 8, 9] {
        assert_eq!(r.call("ITWGEAR.CATALOGUE", &[invalid]), 0);
    }
    assert_eq!(r.call("ITWGEAR.ISGEAR", &[1801]), 0);
}

fn prepare(r: &mut TestRoom, spell: u16) -> (Character, Character) {
    let h = r.spawn_player([-3., 0.], 1);
    let n = h.number() as i32;
    equip_tower(r, h, 0);
    r.mem[h.mana_max()] = 100;
    r.mem[h.mana()] = 100;
    r.mem.set(h.reload_left_timer(), 0);
    r.mem.set(h.reload_right_timer(), 0);
    r.mem[h.action()] = ACTION_STAND;
    r.input.player_device_controls_active[0] = 1;
    r.display.map_side_xy = [1., 0.];
    for op in [2, 10, 17] {
        assert!(r.arcane_set(n, op, spell as i32));
    }
    assert_eq!(r.arcane_get(n, 17), spell as i32);
    r.arcane.0[n as usize].mage_mode = true;
    let foe = r.spawn("CPORC", [3., 0.], TEAM_MONSTER, 0);
    r.mem[foe.hits_max()] = 90;
    r.mem[foe.hits()] = 90;
    r.mem.set(foe.ai_timer(), 600);
    r.mem.set(foe.invincible_timer(), 0);
    (h, foe)
}
fn cast(r: &mut TestRoom, h: Character, id: u16, foe: Character) {
    let mana = r.mem[h.mana()];
    r.arcane_spell_click(h, 2);
    if matches!(id, 241 | 253 | 254 | 375) {
        assert!(r.arcane_target_active(h), "preview {id}");
        assert_eq!(r.mem[h.mana()], mana);
        r.mem[h.last_waypoint()] = 158;
        r.mem[h.next_waypoint()] = 128;
        r.run(1);
        r.arcane_target_preview(h);
        if id == 253 || id == 375 {
            assert_eq!(r.mem.get(h.target()), foe.number());
        }
        r.arcane_spell_click(h, 2);
    }
}
#[test]
fn tower_pages_resolve_without_helpers_or_permanent_changes() {
    for (id, cost) in SPELLS {
        let mut r = TestRoom::new();
        let (h, foe) = prepare(&mut r, id);
        r.file("TWSPELL", SDF_FILE_IS_RUN);
        for i in 0..6 {
            r.file(&format!("ARCS0{i}"), SDF_FILE_IS_RAW);
        }
        assert_eq!(r.call_for(foe, "TWSPELL.LOCALWIZARD", &[]), 0);
        // The armored Porc normally absorbs a 3-point pulse. Exercise a neutral target too.
        if id == 234 {
            r.mem[foe.defense(DAMAGE_VOLT)] = 0;
        }
        let held = r.mem.item(h.weapon(1));
        let flags = r.mem[h.enchant_flags()];
        cast(&mut r, h, id, foe);
        assert_eq!(r.mem[h.mana()], 100 - cost + ((cost as u16 * 15) / 100) as u8, "staff V rebate {id}");
        if id == 234 {
            assert!(r.mem.get(foe.velocity_x()) > 0.0);
        }
        if id == 375 {
            assert_eq!(r.mem[foe.hits()], 90);
        }
        if id == 253 {
            assert!(r.mem.get(foe.reload_left_timer()) > 0);
        }
        r.run(48);
        println!(
            "page {id} mana {} hp {} flags {} held {}",
            r.mem[h.mana()],
            r.mem[foe.hits()],
            r.mem[h.enchant_flags()],
            r.mem.item(h.weapon(1))
        );
        assert_eq!(r.mem[h.enchant_flags()], flags);
        assert_eq!(r.mem.item(h.weapon(1)), held);
        if id == 253 {
            assert_eq!(r.mem[foe.hits()], 90);
        } else {
            assert!(r.mem[foe.hits()] < 90, "damage {id}");
        }
        if id == 375 || id == 241 {
            let hp = r.mem[foe.hits()];
            r.run(12);
            assert_eq!(r.mem[foe.hits()], hp);
        }
        if id == 255 {
            r.run(36);
        }
        assert!(r.particles("PTWSIGIL").is_empty());
    }
}

#[test]
fn tower_boss_resists_and_fire_pierces_two_targets() {
    let mut r = TestRoom::new();
    let (h, foe) = prepare(&mut r, 253);
    r.mem[foe.script_flags()] |= 16; // SCRIPT_BOSS_DEFEAT
    cast(&mut r, h, 253, foe);
    assert_eq!(r.mem.get(foe.reload_left_timer()), 8);
    assert_eq!(r.mem.get(foe.reload_right_timer()), 8);
    r.run(60);
    assert_eq!(r.mem.get(foe.reload_left_timer()), 0);
    let n = h.number() as i32;
    for op in [2, 17] {
        assert!(r.arcane_set(n, op, 254));
    }
    let second = r.spawn("CPORC", [10., 0.], TEAM_MONSTER, 0);
    r.mem[second.hits_max()] = 90;
    r.mem[second.hits()] = 90;
    r.mem.set(second.invincible_timer(), 0);
    cast(&mut r, h, 254, foe);
    assert!(r.mem[foe.hits()] < 90 && r.mem[second.hits()] < 90);
}

#[test]
fn tower_actions_and_cancel_stay_with_each_local_player() {
    for count in [1usize, 2, 4] {
        let mut r = TestRoom::new();
        let mut chars = Vec::new();
        for p in 0..count {
            let h = r.spawn_player([0., (p as f32 - 1.5) * 10.], 1);
            equip_tower(&mut r, h, 0);
            chars.push(h);
        }
        for (p, &h) in chars.iter().enumerate() {
            r.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, h.number());
            r.input.player_device_type[p] = PLAYER_DEVICE_JOYSTICK_1 + p as u8;
            r.input.player_device_controls_active[p] = 1;
            r.mem[h.mana_max()] = 100;
            r.mem[h.mana()] = 100;
            let n = h.number() as i32;
            for op in [2, 10, 17] {
                assert!(r.arcane_set(n, op, if p == 0 { 241 } else { 255 }));
            }
            r.arcane.0[n as usize].mage_mode = true;
            r.mem[h.action()] = ACTION_STAND;
            r.mem.set(h.reload_left_timer(), 0);
            r.mem.set(h.reload_right_timer(), 0);
        }
        for &h in &chars {
            r.arcane_spell_click(h, 2);
        }
        assert!(r.arcane_target_active(chars[0]));
        r.arcane_target_cancel(chars[0]);
        for (p, &h) in chars.iter().enumerate() {
            assert_eq!(r.mem[h.mana()], if p == 0 { 100 } else { 94 });
            assert_eq!(r.arcane_get(h.number() as i32, 17), if p == 0 { 241 } else { 255 });
            assert!(!r.arcane_target_active(h));
        }
    }
}

#[test]
fn tower_keeps_legacy_scripts_and_practice_items() {
    let mut r = TestRoom::new();
    for script in ["PTRAP", "IMORPH", "IANIMATE", "IBRAND", "CAGUARD"] {
        r.file(script, SDF_FILE_IS_RUN);
    }
    for (i, script) in ["CSQUIRE", "CCARRION", "CWARLOCK"].into_iter().enumerate() {
        let ch = r.spawn(script, [12. + i as f32 * 7., 0.], if i == 0 { TEAM_GOOD } else { TEAM_MONSTER }, 0);
        assert_eq!(r.call_for(ch, "TWSPELL.LOCALWIZARD", &[]), 0);
    }
    for (class, body) in [(1, 1800), (2, 1808), (3, 1856), (5, 1816)] {
        let h = r.spawn_player([0., -15. + class as f32 * 5.], class);
        r.call_for(h, "WTEST.LEARN", &[h.ptr() as i32]);
        r.call_for(h, "WTEST.EQUIP", &[h.ptr() as i32]);
        assert_eq!(r.mem.item(h.item(11)), body);
        assert_ne!(r.call_for(h, "WBAG.ISSTRONGENOUGH", &[h.ptr() as i32, body as i32]), 0);
    }
}

fn camera(r: &mut TestRoom, path: &std::path::Path, angle: u16, dist: f32, at: [f32; 3]) {
    use crate::graphics::camera::Camera;
    r.character_bone_frame_all();
    gl::skip(false);
    display_zbuffer_write_on();
    r.display_clear_buffers();
    r.display_look_from(&Camera {
        turn: [angle, if dist > 20. { 6200 } else { 2900 }],
        turn_add: [0; 2],
        distance: dist,
        wanted_distance: dist,
        target: at,
    });
    display_texture_off();
    display_blend_off();
    display_shade_off();
    display_zbuffer_on();
    display_cull_on();
    r.draw_world();
    crate::playtest::drawing::save_picture(path.to_str().unwrap()).unwrap();
}
#[test]
#[ignore = "Offscreen art review"]
fn tower_native_gallery() {
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/tower-gallery");
    std::fs::create_dir_all(&out).unwrap();
    let input = out.join("inputs.txt");
    std::fs::write(&input, "seed 5\n999 end\n").unwrap();
    crate::playtest::start(input.to_str().unwrap(), out.join("frames.txt").to_str().unwrap()).unwrap();
    let mut r = TestRoom::new();
    r.engine.play_game_active = true;
    assert!(r.display_setup((1280, 720), false));
    r.display_load_all_textures();
    crate::playtest::stop_recording_for_benchmark();
    r.display.line_mode = 3;
    r.display.volumetric_shadows_on = false;
    for (i, (class, _, _, _)) in GEAR.into_iter().enumerate() {
        let h = r.spawn_player([0., 0.], class);
        equip_tower(&mut r, h, i);
        if i == 0 {
            camera(&mut r, &out.join("warmup.bmp"), 0, 11., [0., 0., 2.75]);
        }
        for (j, angle) in [0, 16384, 32768, 6500, 49152].into_iter().enumerate() {
            camera(&mut r, &out.join(format!("gear-{i}-{j}.bmp")), angle, 11., [0., 0., 2.75])
        }
        if (4..=6).contains(&i) {
            let button = if i == 5 { 0 } else { 1 };
            r.press(h, button);
            println!("gear {i} action {}", r.mem[h.action()]);
            for j in 0..12 {
                r.run(3);
                camera(&mut r, &out.join(format!("attack-{i}-{j:02}.bmp")), 7200, 14., [0., 0., 2.65]);
            }
            r.release(h, button);
        }
        r.object.main_character_on[h.number() as usize] = 0;
    }
    for (id, _) in SPELLS {
        r.arcane.0[0] = Default::default();
        let (h, foe) = prepare(&mut r, id);
        if id == 241 || id == 254 {
            r.mem.set(foe.x(), 8.);
        }
        if id == 234 {
            r.mem[foe.defense(DAMAGE_VOLT)] = 0;
        }
        cast(&mut r, h, id, foe);
        assert!(r.mem[h.mana()] < 100, "gallery {id}");
        println!("gallery {id} mana {}", r.mem[h.mana()]);
        for j in 0..22 {
            if id == 241 && (8..=12).contains(&j) {
                r.mem.set(foe.velocity_x(), -0.31);
            }
            camera(&mut r, &out.join(format!("spell-{id}-{j:02}.bmp")), 4400, 26., [0., 0., 2.25]);
            r.run(2)
        }
        r.object.main_character_on[h.number() as usize] = 0;
        r.object.main_character_on[foe.number() as usize] = 0;
        r.run(132);
    }
}

#[test]
#[ignore = "Offscreen grimoire review"]
fn tower_native_book_review() {
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/tower-book");
    std::fs::create_dir_all(&out).unwrap();
    let inputs = out.join("inputs.txt");
    std::fs::write(&inputs, "seed 25\n999 end\n").unwrap();
    crate::playtest::start(inputs.to_str().unwrap(), out.join("frames.txt").to_str().unwrap()).unwrap();
    let mut r = TestRoom::new();
    r.engine.play_game_active = true;
    assert!(r.display_setup((1280, 720), false));
    r.display_load_all_textures();
    crate::playtest::stop_recording_for_benchmark();
    let h = r.spawn_player([0., 0.], 1);
    r.call_for(h, "WTEST.LEARN", &[h.ptr() as i32]);
    r.call_for(h, "WTEST.EQUIP", &[h.ptr() as i32]);
    r.input.player_device_type[0] = PLAYER_DEVICE_JOYSTICK_1;
    r.input.player_device_controls_active[0] = 1;
    r.input.player_device_button[0][..5].copy_from_slice(&[3, 2, 1, 4, 6]);
    r.input.mouse_is_elsewhere = true;
    let status = r.open_status(h);
    r.call_as(status.ptr(), "WSTATUS.OPENPANELS", &[status.ptr() as i32, h.ptr() as i32]);
    assert_eq!(r.call_as(status.ptr(), "IGRIM.OPEN", &[h.ptr() as i32]), 1);
    let script = r.file("WARC", SDF_FILE_IS_RUN);
    let panel = r.find_window(script, h.number() as i32);
    assert_ne!(panel, NULL);
    for (id, cost) in SPELLS {
        let p = (id - if id == 375 { 346 } else { 232 }) as u8;
        assert_eq!(r.arcane_get(h.number() as i32, 100 + p as i32), 3);
        assert_eq!(r.call_for(h, "ARCANE.COST", &[id as i32]), cost as i32);
        let window = Window::from_ptr(panel).unwrap();
        r.mem.set(window.stat(1), (p as u16 / 6) << 8);
        r.mem.set(window.stat(2), (p as u16 % 6) << 8);
        r.mem.set(window.stat(3), 0);
        for _ in 0..2 {
            gl::skip(false);
            r.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[21, 24, 43]);
            r.display_clear_buffers();
            r.gl_load_matrix(WINDOW_CAMERA_MATRIX);
            display_zbuffer_off();
            display_texture_on();
            display_blend_trans();
            display_cull_on();
            r.windows_update();
        }
        assert_eq!((r.mem.get(window.stat(1)) >> 8) * 6 + (r.mem.get(window.stat(2)) >> 8), p as u16);
        crate::playtest::drawing::save_picture(out.join(format!("page-{id}.bmp")).to_str().unwrap()).unwrap();
    }
}

#[test]
fn tower_delayed_mark_does_not_follow_a_reused_actor_slot() {
    let mut r = TestRoom::new();
    let (hero, foe) = prepare(&mut r, 375);
    cast(&mut r, hero, 375, foe);
    assert_eq!(r.particles("PTWSIGIL").len(), 1);
    let index = foe.number();
    let script = r.file("CPORC", SDF_FILE_IS_RUN);
    r.obj_destroy(foe.ptr());
    let replacement = r.obj_spawn(CHARACTER, 3., 0., 0., script, index);
    assert_eq!(replacement, foe.ptr());
    assert!(r.particles("PTWSIGIL").is_empty());
}

#[test]
fn tower_requirements_prices_and_slots_match_the_catalogue() {
    use crate::script::system::{SYS_ITEMREGISTRYDEX, SYS_ITEMREGISTRYINT, SYS_ITEMREGISTRYPRICE, SYS_ITEMREGISTRYSTR};
    let mut r = TestRoom::new();
    let requirements = [
        (0, 0, 45, 550, 247),
        (0, 0, 35, 450, 247),
        (0, 30, 0, 525, 247),
        (0, 0, 30, 325, 248),
        (20, 0, 30, 475, 243),
        (15, 0, 35, 350, 242),
        (0, 30, 0, 550, 243),
        (0, 0, 35, 425, 247),
    ];
    for ((class, id, _, _), (str_req, dex_req, int_req, price, slot)) in GEAR.into_iter().zip(requirements) {
        let h = r.spawn_player([0., 0.], class);
        equip_tower(&mut r, h, GEAR.iter().position(|g| g.1 == id).unwrap());
        for (sys, value) in [
            (SYS_ITEMREGISTRYSTR, str_req),
            (SYS_ITEMREGISTRYDEX, dex_req),
            (SYS_ITEMREGISTRYINT, int_req),
            (SYS_ITEMREGISTRYPRICE, price),
        ] {
            assert_eq!(r.system_get(sys, id as i32, 0), value, "item {id}");
        }
        assert_eq!(r.mem[h.class()], class);
        assert_ne!(r.call_for(h, "WBAG.FITS", &[h.ptr() as i32, id as i32, slot]), 0, "slot {slot} item {id}");
        // The current Mystic mail and blade use DEX30, INT0. Verify all
        // actual requirement boundaries, not an obsolete universal INT gate.
        let args = [h.ptr() as i32, id as i32, slot];
        r.mem[h.strength()] = str_req as u8;
        r.mem[h.dexterity()] = dex_req as u8;
        r.mem[h.intelligence()] = int_req as u8;
        assert_ne!(r.call_for(h, "WBAG.FITS", &args), 0, "item {id} exact threshold");
        if str_req > 0 {
            r.mem[h.strength()] -= 1;
            assert_eq!(r.call_for(h, "WBAG.FITS", &args), 0, "item {id} STR");
            r.mem[h.strength()] = str_req as u8;
        }
        if dex_req > 0 {
            r.mem[h.dexterity()] -= 1;
            assert_eq!(r.call_for(h, "WBAG.FITS", &args), 0, "item {id} DEX");
            r.mem[h.dexterity()] = dex_req as u8;
        }
        if int_req > 0 {
            r.mem[h.intelligence()] -= 1;
            assert_eq!(r.call_for(h, "WBAG.FITS", &args), 0, "item {id} INT");
            r.mem[h.intelligence()] = int_req as u8;
        }
        if id == 1800 {
            assert_eq!(r.call_for(h, "WBAG.FITS", &[h.ptr() as i32, id as i32, 246]), 0);
            assert_eq!(r.call_for(h, "WBAG.FITS", &[h.ptr() as i32, id as i32, 248]), 0);
        }
    }
}

#[test]
fn tower_no_ordinary_shop_has_early_gear() {
    let mut r = TestRoom::new();
    let h = r.spawn_player([0., 0.], 1);
    let w = r.open_status(h);
    for kind in 0..=9 {
        r.mem.set(w.stat(5), 0);
        r.call_as(w.ptr(), "PSHOP.SETUPSHOPINVENTORY", &[w.ptr() as i32, kind]);
        for i in 0..6 {
            let item = r.mem.item(w.shop_item(i));
            assert!(!GEAR.iter().any(|g| g.1 == item), "shop {kind} sells Tower gear too early: {item}");
        }
    }
}

#[test]
#[ignore = "isolated disposable profile actual save/load"]
fn tower_gear_and_wizard_page_indices_survive_save_reload() {
    let qa = std::env::var_os("HOME").unwrap();
    assert!(std::path::Path::new(&qa).ends_with("target/qa-home"));
    assert_eq!(Some(qa), std::env::var_os("USERPROFILE"));
    let mut r = TestRoom::new();
    let hero = r.spawn_player([0., 0.], 1);
    equip_tower(&mut r, hero, 0);
    let n = hero.number() as i32;
    for (index, (id, _)) in SPELLS.into_iter().enumerate() {
        assert!(r.arcane_set(n, 2, id as i32));
        if index < 5 {
            assert!(r.arcane_set(n, 10 + index as i32, id as i32));
        }
    }
    assert!(r.arcane_set(n, 15, 375));
    // The same learned journal also contains the three new Desert pages.
    for id in 355..=357 {
        assert!(r.arcane_set(n, 2, id));
    }
    assert!(r.arcane_set(n, 18, 357));
    let before = r.arcane.0[n as usize].encode();
    let healer = r.spawn_player([3., 0.], 2);
    let mystic = r.spawn_player([6., 0.], 5);
    let gnome = r.spawn_player([9., 0.], 3);
    let actors =
        [(hero, vec![1800]), (healer, vec![1808, 1824, 1832, 1840]), (mystic, vec![1816, 1848]), (gnome, vec![1856])];
    for (p, (actor, ids)) in actors.iter().enumerate() {
        r.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, actor.number());
        for (i, &id) in ids.iter().enumerate() {
            r.mem.set_item(actor.item(i as u32), id);
        }
    }
    r.save_game(973);
    r.arcane_set(n, 3, 0);
    r.load_game(973);
    assert_eq!(r.arcane.0[n as usize].encode(), before);
    assert_eq!(r.mem.item(hero.body_armor()), 1800);
    for (actor, ids) in actors {
        for (i, id) in ids.into_iter().enumerate() {
            assert_eq!(r.mem.item(actor.item(i as u32)), id);
        }
    }
}

#[test]
#[ignore = "native Tower revised equipment inventory screenshots"]
fn tower_inventory_native() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/tower-inventory");
    std::fs::create_dir_all(&dir).unwrap();
    for (class, items) in
        [(1, vec![1800]), (2, vec![1808, 1824, 1832, 1840]), (5, vec![1816, 1824, 1848]), (3, vec![1856])]
    {
        let mut r = TestRoom::new();
        let h = r.spawn_player([0., 0.], class);
        r.mem[h.intelligence()] = 60;
        r.mem[h.strength()] = 60;
        r.mem[h.dexterity()] = 60;
        for i in 0..16 {
            r.mem.set_item(h.item(i), 0);
        }
        for (i, &item) in items.iter().enumerate() {
            r.mem.set_item(h.item(i as u32), item);
        }
        let input = dir.join(format!("input-{class}.txt"));
        std::fs::write(&input, "seed 5\n999 end\n").unwrap();
        crate::playtest::start(input.to_str().unwrap(), dir.join(format!("frames-{class}.txt")).to_str().unwrap())
            .unwrap();
        r.engine.play_game_active = true;
        assert!(r.display_setup((1440, 900), false));
        r.display_load_all_textures();
        crate::playtest::stop_recording_for_benchmark();
        r.input.player_device_type[0] = PLAYER_DEVICE_JOYSTICK_1;
        r.input.player_device_controls_active[0] = 1;
        r.input.mouse_is_elsewhere = true;
        let w = r.open_status(h);
        r.call_as(w.ptr(), "WSTATUS.OPENPANELS", &[w.ptr() as i32, h.ptr() as i32]);
        r.mem.set(w.x(), 100.0);
        r.mem.set(w.y(), 20.0);
        for _ in 0..3 {
            gl::skip(false);
            r.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[40, 40, 40]);
            display_zbuffer_write_on();
            r.display_clear_buffers();
            r.gl_load_matrix(WINDOW_CAMERA_MATRIX);
            display_zbuffer_off();
            display_texture_on();
            display_blend_trans();
            display_cull_on();
            r.windows_update();
        }
        crate::playtest::drawing::save_picture(dir.join(format!("inventory-class-{class}.bmp")).to_str().unwrap())
            .unwrap();
    }
}

#[test]
fn tower_defense_and_enchantment_variants_are_explicit() {
    use crate::script::system::{SYS_DEFENSERATING, SYS_ITEMVARIANT};
    let mut r = TestRoom::new();
    let hero = r.spawn_player([0., 0.], 2);
    r.script.current_object_data = hero.ptr();
    for (id, expected) in [
        (1800, [2, 1, 0, 0, 1, 1, 0]),
        (1808, [2, 2, 0, 1, 0, 0, 0]),
        (1816, [3, 1, 0, 0, 0, 1, 0]),
        (1824, [2, 1, 0, 0, 1, 0, 0]),
        (1840, [2, 1, 0, 0, 0, 1, 0]),
        (1856, [2, 1, 1, 1, 0, 0, 0]),
    ] {
        r.damage.global_defense_rating.fill(0);
        r.item_run_function(id, FAST_FUNCTION_DEFENSERATING);
        for (kind, amount) in expected.into_iter().enumerate() {
            assert_eq!(r.system_get(SYS_DEFENSERATING, 0, kind as i32), amount, "{id} defense {kind}");
        }
    }
    for (_, id, _, _) in GEAR {
        for variant in 0..8 {
            assert_eq!(
                r.system_get(SYS_ITEMVARIANT, id as i32, variant),
                id as i32,
                "unregistered variant {id}/{variant}"
            );
        }
    }
    // Existing legacy enchant variants still exist.
    assert_ne!(r.system_get(SYS_ITEMVARIANT, 144, 1), 144);
}

#[test]
fn tower_native_weapon_attacks_land_and_aegis_blocks() {
    for (class, id) in [(2, 1832), (5, 1848)] {
        let mut r = TestRoom::new();
        let hero = r.spawn_player([0., 0.], class);
        r.mem[hero.strength()] = 40;
        r.mem[hero.dexterity()] = 30;
        r.mem[hero.intelligence()] = 50;
        r.mem.set(hero.spin(), 0);
        r.equip(hero, 0, 0);
        r.equip(hero, 1, id);
        let foe = r.spawn("CSQUIRE", [3., 0.], TEAM_MONSTER, 0);
        r.mem.set(foe.ai_timer(), 600);
        r.mem.set(foe.invincible_timer(), 0);
        r.mem[foe.hits_max()] = 100;
        r.mem[foe.hits()] = 100;
        for k in 0..7 {
            r.mem[foe.defense(k)] = 0;
        }
        r.press(hero, 1);
        r.run(35);
        r.release(hero, 1);
        r.run(10);
        assert!(r.mem[foe.hits()] < 100, "weapon {id} never hit");
        assert_eq!(r.mem.item(hero.weapon(1)), id);
    }
    let mut r = TestRoom::new();
    let hero = r.spawn_player([0., 0.], 2);
    r.mem[hero.strength()] = 40;
    r.mem[hero.intelligence()] = 50;
    r.equip(hero, 0, 1840);
    r.press(hero, 0);
    r.run(4);
    assert_ne!(r.mem[hero.action()], ACTION_STAND, "Aegis enters native block");
    r.release(hero, 0);
}

#[test]
fn tower_wizard_icons_animate_and_ordinary_orbs_keep_their_overlay() {
    use crate::script::system::SYS_ITEMREGISTRYOVERLAY;
    let mut r = TestRoom::new();
    for (i, (id, _)) in SPELLS.into_iter().enumerate() {
        let a = r.file(&format!("=TWS{i}"), SDF_FILE_IS_RGB);
        let b = r.file(&format!("=TWF{i}"), SDF_FILE_IS_RGB);
        assert_ne!(a, b);
        r.engine.main_game_frame = 0;
        assert_eq!(r.call("ARCANE.ICON", &[id as i32]) as u32, a);
        r.engine.main_game_frame = 16;
        assert_eq!(r.call("ARCANE.ICON", &[id as i32]) as u32, b);
        if id < 256 {
            let legacy = r.system_get(SYS_ITEMREGISTRYOVERLAY, id as i32, 0) as u32;
            assert_ne!(legacy, a);
            assert_ne!(legacy, b);
        }
    }
}

#[test]
fn tower_legacy_mystic_can_still_enchant_an_original_weapon() {
    let mut r = TestRoom::new();
    let hero = r.spawn_player([0., 0.], 5);
    r.mem[hero.intelligence()] = 0; // Mystic enchantments require no INT.
    r.mem[hero.dexterity()] = 50;
    r.mem[hero.mana()] = 60;
    r.mem[hero.mana_max()] = 60;
    r.mem[hero.mana_tapped()] = 0;
    r.mem.set(hero.money(), 110); // Approved tier-one sword enchant price.
    r.mem.set(hero.ai_timer(), 0);
    r.mem[hero.action()] = ACTION_STAND;
    r.input.player_device_controls_active[0] = 1;
    r.equip(hero, 1, 144);
    r.equip(hero, 0, 241);
    r.press(hero, 0);
    r.run(2);
    r.release(hero, 0);
    assert_eq!(r.mem.item(hero.weapon(1)), 145, "legacy enchantment upgrades the original sword");
    assert_eq!(r.mem[hero.mana()], 52, "Mystic legacy enchant costs 8 ordinary mana");
    assert_eq!(r.mem[hero.mana_tapped()], 0);
    assert_eq!(r.mem.get(hero.money()), 0, "exactly 110 gold spent");
    r.run(6);
    assert!(r.particles("PTWSIGIL").is_empty(), "Mystic must not use Wizard Rune Mine");
}

#[test]
fn tower_delayed_spell_fails_free_when_no_particle_can_be_allocated() {
    let mut r = TestRoom::new();
    let (hero, foe) = prepare(&mut r, 375);
    r.mem.set(hero.target(), foe.number());
    r.object.main_unused_particle_count = 0;
    let mana = r.mem[hero.mana()];
    assert_eq!(r.call_for(hero, "TWSPELL.CAST", &[hero.ptr() as i32, 375, 8]), 0);
    assert_eq!(r.mem[hero.mana()], mana);
    assert_eq!(r.mem.get(hero.reload_left_timer()), 0);
    assert!(r.particles("PTWSIGIL").is_empty());
}

#[test]
fn tower_untriggered_mine_expires_without_creating_an_actor() {
    let mut r = TestRoom::new();
    let (hero, foe) = prepare(&mut r, 241);
    r.mem.set(foe.x(), 25.);
    let active = r.object.main_character_on.iter().filter(|&&n| n != 0).count();
    cast(&mut r, hero, 241, foe);
    assert_eq!(r.particles("PTWSIGIL").len(), 1);
    r.run(260);
    assert!(r.particles("PTWSIGIL").is_empty());
    assert_eq!(r.object.main_character_on.iter().filter(|&&n| n != 0).count(), active);
}

#[test]
fn tower_enemy_target_confirmation_without_enemy_is_free() {
    for id in [253, 375] {
        let mut r = TestRoom::new();
        let (hero, foe) = prepare(&mut r, id);
        r.obj_destroy(foe.ptr());
        let mana = r.mem[hero.mana()];
        r.arcane_spell_click(hero, 2);
        assert!(r.arcane_target_active(hero));
        r.run(1);
        r.arcane_spell_click(hero, 2);
        assert!(!r.arcane_target_active(hero));
        assert_eq!(r.mem[hero.mana()], mana);
        assert!(r.particles("PTWSIGIL").is_empty());
    }
}

// Each torso uses its own approved atlas; the shared atlas stays on legs and held gear.
fn check_tower_atlas(r: &TestRoom, h: Character, slot: u32, atlas: &str) {
    let expected = r.file(atlas, SDF_FILE_IS_RGB);
    for layer in 0..4 {
        assert_eq!(r.model_slot_texture(h.model(slot).ptr(), layer), expected, "slot {slot} layer {layer}");
    }
}

#[test]
#[ignore = "native isolated four-class A5d equipped motion and texture capture"]
fn tower_a5d_atlases_and_equipped_movement() {
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/tower-a5d");
    std::fs::create_dir_all(&out).unwrap();
    let input = out.join("inputs.txt");
    std::fs::write(&input, "seed 5\n999 end\n").unwrap();
    crate::playtest::start(input.to_str().unwrap(), out.join("frames.txt").to_str().unwrap()).unwrap();
    let mut r = TestRoom::new();
    r.engine.play_game_active = true;
    assert!(r.display_setup((1280, 720), false));
    r.display_load_all_textures();
    crate::playtest::stop_recording_for_benchmark();
    r.display.line_mode = 3;
    r.display.volumetric_shadows_on = false;
    for (idx, texture) in [(0, "TWRBART"), (4, "TWVTART"), (6, "TWMLART"), (7, "TWGNART")] {
        let (class, _, _, _) = GEAR[idx];
        let h = r.spawn_player([0., 0.], class);
        equip_tower(&mut r, h, idx);
        if class == 2 {
            r.equip(h, 0, 1840);
        }
        check_tower_atlas(&r, h, 2, texture);
        if class == 2 || class == 5 {
            check_tower_atlas(&r, h, 1, "TWLOOM");
            check_tower_atlas(&r, h, 12, "TWLOOM");
        }
        if class == 2 {
            check_tower_atlas(&r, h, 11, "TWLOOM");
        }
        // Let the actual player dispatcher walk the equipped actor, not just change a pose.
        for (i, angle) in [0, 6500, 16384, 32768].into_iter().enumerate() {
            camera(&mut r, &out.join(format!("class-{class}-idle-{i}.bmp")), angle, 11., [0., 0., 2.75]);
        }
        let before = r.place(h);
        r.point([0., 1.]);
        r.play(24);
        let [x, y] = r.place(h);
        assert!((x - before[0]).hypot(y - before[1]) > 0.2, "class {class} walking");
        check_tower_atlas(&r, h, 2, texture);
        camera(&mut r, &out.join(format!("class-{class}-walk.bmp")), 6500, 11., [x, y, 2.75]);
        r.point([0., 0.]);
        r.play(4);
        r.obj_destroy(h.ptr());
    }
}

#[test]
fn tower_city_shops_stock_actual_door_markers_and_preserve_legacy_shelves() {
    use crate::world::map::MAP_ROOM_SRF;
    let mut room = TestRoom::new();
    assert_eq!(room.call("PSHOP.ARCANETIER", &[8, 6]), 4);
    assert_eq!(room.call("PSHOP.ARCANETIER", &[9, 6]), 5);
    room.call("MAPGEN.SETUP", &[]);
    assert_eq!(room.call("PSHOP.TOWERTOWNEXISTS", &[]), 1);
    assert_eq!(room.call("PSHOP.ARCANETIER", &[8, 6]), 0);
    assert_eq!(room.call("PSHOP.ARCANETIER", &[9, 6]), 0);
    let player = room.spawn_player([0., 0.], 1);
    let window = room.open_status(player);
    let city = room.file("WIZCITY0", SDF_FILE_IS_SRF);
    let n = (0..room.map.num_map_room)
        .find(|&n| room.map_get(n as i32, MAP_ROOM_SRF) == Some(city as i32))
        .expect("Tower city must exist in generated campaign");
    let data = MAP_ROOM_DATA + n as u32 * 40;
    let from = (0..5)
        .map(|i| room.mem.u16(data + 14 + i * 2))
        .find(|&i| i < room.map.num_map_room)
        .expect("Tower city must have a real connected gate");
    room.call("MAPGEN.SETCURRENTROOM", &[from as i32]);
    room.call("CDOOR.CHANGEROOM", &[n as i32, 1]);
    assert_eq!(room.call("PSHOP.ISTOWERSHOP", &[]), 1);
    let shops = room.particles("PSHOP");
    assert_eq!(shops.len(), 4);
    let stock = [
        [370, 371, 372, 373, 374, 375],
        [364, 1832, 1840, 1848, 0, 0],
        [369, 368, 367, 366, 365, 0],
        [1800, 1808, 1816, 1824, 1856, 0],
    ];
    let mut kinds = std::collections::BTreeSet::new();
    let spawn = room.place(player);
    let spawn_floor = room.room_heightmap_height(room.common.roombuffer, spawn[0], spawn[1]);
    for shop in shops {
        let kind = room.mem[shop.misc(7)];
        kinds.insert(kind);
        assert_eq!(room.call("PSHOP.ISDOORSHOP", &[kind as i32]), 1);
        assert_eq!(room.call("PSHOP.ARCANETIER", &[kind as i32, 13]), 0);
        let [x, y, z] = [shop.x(), shop.y(), shop.z()].map(|field| room.mem.get(field));
        let floor = room.room_heightmap_height(room.common.roombuffer, x, y);
        assert!((floor - z).abs() < 1.65, "Tower shop {kind} marker must lie on its entrance floor");
        room.mem.set_floats(player.ptr(), &[x, y, floor]);
        room.run(15);
        let items = (0..6).map(|i| room.mem.item(window.shop_item(i))).collect::<Vec<_>>();
        if kind == 3 {
            assert_eq!(&items[..5], &stock[kind as usize][..5]);
            assert_ne!(items[5], 0);
        } else {
            assert_eq!(items, stock[kind as usize]);
        }
        room.mem.set_floats(player.ptr(), &[spawn[0], spawn[1], spawn_floor]);
        room.call_as(window.ptr(), "WSTATUS.REFRESH", &[]);
        room.run(10);
    }
    assert_eq!(kinds, [0, 1, 2, 3].into_iter().collect());
}


#[test]
fn rare_wizard_staff_loot_stays_on_the_actual_campaign_tier() {
    let mut room = crate::world::test_room::TestRoom::new();
    for (area, old, current) in [
        (0, 0, 0), (1, 360, 360), (2, 360, 360), (11, 361, 361),
        (3, 362, 362), (12, 363, 363), (4, 362, 363), (5, 363, 363),
        (6, 363, 363), (13, 364, 364), (7, 364, 364),
    ] {
        assert_eq!(room.call("RANDOM.WIZARDSTAFFFORAREA", &[area, 0]), old);
        assert_eq!(room.call("RANDOM.WIZARDSTAFFFORAREA", &[area, 1]), current);
    }
}

#[test]
fn tier_v_mana_cost_matches_registry_book_and_actual_native_cast() {
    for (id,cost) in [(370u16,8u8),(371,7),(372,5),(373,5),(374,5),(375,8)] {
        let mut r=TestRoom::new();
        let (h,foe)=prepare(&mut r,id);
        r.equip(h,1,360); // Staff I has no mana rebate; measure the exact gross cost.
        r.mem[h.intelligence()]=50;
        r.mem[h.mana_max()]=50;
        assert_eq!(r.item.types.get(i32::from(id)).unwrap().mana,cost);
        assert_eq!(r.call("IARC.COST",&[i32::from(id)]),i32::from(cost));
        assert_eq!(r.call("ARCANE.COST",&[i32::from(id)]),i32::from(cost));
        assert_eq!(r.call_for(h,"CLASSES.REQUIREDMANA",&[h.ptr() as i32,i32::from(id)]),i32::from(cost));
        r.mem[h.mana()]=cost-1;
        assert_eq!(r.call_for(h,"TWSPELL.LEGAL",&[h.ptr() as i32,i32::from(id),i32::from(cost)]),0);
        r.mem[h.mana()]=cost;
        assert_eq!(r.call_for(h,"TWSPELL.LEGAL",&[h.ptr() as i32,i32::from(id),i32::from(cost)]),1);
        cast(&mut r,h,id,foe);
        assert_eq!(r.mem[h.mana()],0,"native cast {id} spends precisely its advertised gross cost");
        assert!(!r.arcane_target_active(h),"native spell {id} completes without a stuck confirmation");
    }
}


#[test]
#[ignore = "Native equipment R1 before/after captures; run deliberately in isolated offscreen fixture"]
fn classic_equipment_r1_native_capture() {
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/equipment-r1-native");
    std::fs::create_dir_all(&out).unwrap();
    let input = out.join("inputs.txt");
    std::fs::write(&input, "seed 5\n999 end\n").unwrap();
    crate::playtest::start(input.to_str().unwrap(), out.join("frames.txt").to_str().unwrap()).unwrap();
    let mut r = TestRoom::new();
    r.engine.play_game_active = true;
    assert!(r.display_setup((1280, 720), false));
    r.display_load_all_textures();
    crate::playtest::stop_recording_for_benchmark();
    r.display.line_mode = 3;
    r.display.volumetric_shadows_on = false;

    // Each row is a native classic equipment tier, plus three Chain dye variants.
    for (name, body, legs, helmet, sword, dye) in [
        ("tier-1", 84, 104, 64, 144, 0),
        ("tier-2", 88, 108, 68, 152, 8),
        ("tier-3", 92, 112, 72, 160, 2),
        ("tier-4", 96, 116, 76, 168, 4),
        ("tier-5", 100, 120, 80, 176, 9),
        ("chain-dye-2", 88, 108, 68, 152, 2),
        ("chain-dye-4", 88, 108, 68, 152, 4),
        ("chain-dye-7", 88, 108, 68, 152, 7),
    ] {
        let h = r.spawn_player([0., 0.], 0);
        r.mem[h.strength()] = 60;
        r.mem[h.dexterity()] = 60;
        r.mem[h.intelligence()] = 60;
        r.mem[h.equip_colors(1)] = dye;
        r.mem.set_item(h.body_armor(), body);
        r.mem.set_item(h.leg_armor(), legs);
        r.mem.set_item(h.helmet(), helmet);
        r.equip(h, 0, 48);
        r.equip(h, 1, sword);
        r.mem.set(h.spin(), 0);
        r.run(2);
        let face = r.model_slot_get_ptr(h.model(6).ptr());
        let cover = r.model_slot_get_ptr(h.model(7).ptr());
        camera(&mut r, &out.join(format!("{name}-after.bmp")), 6500, 11., [0., 0., 2.75]);
        // Only verified material pointers are temporarily reversed. Same actor,
        // camera, bones, pose, geometry, item IDs and original colours.
        let count = r.equipment_r1_capture_revert(h);
        assert!(count > 0, "{name}: R1 materials actually bound");
        assert_eq!(r.model_slot_get_ptr(h.model(6).ptr()), face);
        assert_eq!(r.model_slot_get_ptr(h.model(7).ptr()), cover);
        camera(&mut r, &out.join(format!("{name}-before.bmp")), 6500, 11., [0., 0., 2.75]);
        r.run_function(h, FAST_FUNCTION_MODELSETUP);
        r.obj_destroy(h.ptr());
    }
}
