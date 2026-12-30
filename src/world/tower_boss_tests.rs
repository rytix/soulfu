// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.
//! Native Wizard Tower boss timeline and gate tests, with a temporary arena fixture.
use super::test_room::TestRoom;
use crate::prelude::*;

fn party(r: &mut TestRoom, count: u32) -> Vec<Character> {
    let heroes: Vec<_> = (0..count).map(|i| r.spawn_player([18.0 + i as f32 * 2.0, 16.0], 0)).collect();
    for (i, h) in heroes.iter().enumerate() {
        r.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, h.number());
        r.input.player_device_type[i] = PLAYER_DEVICE_KEYBOARD;
        r.mem[h.hits_max()] = 200;
        r.mem[h.hits()] = 200;
    }
    heroes
}
fn place(r: &mut TestRoom, h: Character, x: f32, y: f32) {
    let z = r.room_heightmap_height(r.common.roombuffer, x, y);
    r.mem.set_floats(h.ptr(), &[x, y, z, x, y]);
    r.mem.set_floats(h.velocity_x().ptr(), &[0.0; 3]);
    r.mem.set(h.invincible_timer(), 0);
}
fn ready(r: &mut TestRoom, b: Character, entry: u32) {
    for _ in 0..entry + 8 {
        if r.mem[b.ai_state()] == 1 {
            break;
        }
        r.run(1);
    }
    assert_eq!(r.mem[b.ai_state()], 1, "entry finished f{} action{}", r.mem.get(b.frame()), r.mem[b.action()]);
    r.mem.set(b.ai_timer(), 65535);
    r.run(5);
    r.mem.set(b.second_event_timer(), 0);
    r.mem.set(b.spin(), 16384);
    r.character_bone_frame_all();
}
#[test]
fn tower_boss_entry_and_scaling() {
    for count in [1, 2, 3, 4] {
        for (script, model, entry, base, _extra) in
            [("CWTSENT", "WTSENT", 108, 92, 20), ("CWTMAGUS", "WTMAGUS", 100, 80, 18)]
        {
            let mut r = TestRoom::new();
            let heroes = party(&mut r, count);
            let b = r.spawn(script, [0., 0.], TEAM_MONSTER, 0);
            assert_eq!(r.mem[b.hits_max()] as u32, (base*(100+50*(count-1))+50)/100);
            assert_eq!(r.model_slot_get_ptr(b.base_model().ptr()), r.file(model, SDF_FILE_IS_RDY));
            assert_eq!(r.mem.get(b.experience_given()), 0);
            ready(&mut r, b, entry);
            assert!(heroes.iter().all(|h| r.mem[h.hits()] == 200));
        }
    }
}
#[test]
fn tower_boss_sentinel_crush_timeline() {
    let mut r = TestRoom::new();
    let heroes = party(&mut r, 2);
    let b = r.spawn("CWTSENT", [0., 0.], TEAM_MONSTER, 0);
    ready(&mut r, b, 108);
    place(&mut r, heroes[0], 1.08, 6.0);
    place(&mut r, heroes[1], -10., 8.);
    assert_ne!(r.call_for(b, "CWTSENT.START", &[1]), 0);
    let mut damaged = Vec::new();
    for _ in 0..90 {
        let frame = r.mem.get(b.frame());
        let hp = r.mem[heroes[0].hits()];
        r.run(1);
        if r.mem[heroes[0].hits()] < hp {
            damaged.push(frame);
        }
    }
    eprintln!("crush frames {damaged:?}, hp {} / {}", r.mem[heroes[0].hits()], r.mem[heroes[1].hits()]);
    assert!(damaged.len() == 1 && (330..=331).contains(&damaged[0]), "{damaged:?}");
    assert_eq!(r.mem[heroes[1].hits()], 200);
}
#[test]
fn sentinel_real_arena_pursues_both_portal_corridors_without_escaping() {
    for exit in [false, true] {
        let mut r = TestRoom::new();
        r.call("MAPGEN.SETUP", &[]);
        let first = (0..r.map.num_map_room)
            .find(|&n| r.map_get(n as i32, crate::world::map::MAP_ROOM_AREA) == Some(13)).unwrap();
        let h = party(&mut r, 1)[0];
        let number = first + 5;
        r.call("MAPGEN.SETCURRENTROOM", &[(number - 1) as i32]);
        r.call("CDOOR.CHANGEROOM", &[number as i32, 0]);
        assert_eq!(r.map.map_current_room, number);
        assert_eq!(r.map_get(number as i32, crate::world::map::MAP_ROOM_SRF),
            Some(r.file("WIZBOSS0", SDF_FILE_IS_SRF) as i32));
        let actors = |r: &TestRoom, name: &str| {
            let script = r.file(name, SDF_FILE_IS_RUN);
            (0..MAX_CHARACTER as u32).map(Character::nth)
                .filter(|c| r.is_alive(*c) && r.object.main_character_script_start[c.number() as usize] == script)
                .collect::<Vec<_>>()
        };
        let b = actors(&r, "CWTSENT")[0];
        r.encounter_sync();
        let bars = r.encounter_boss_health();
        assert_eq!(bars.len(), 1);
        assert_eq!(bars[0].0, 20);
        assert_eq!(bars[0].1.hp, u32::from(r.mem[b.hits()]));
        assert_eq!(bars[0].1.max, u32::from(r.mem[b.hits_max()]));
        let doors = actors(&r, "CDOOR");
        assert_eq!(doors.len(), 2, "authored arena doors");
        let entrance = r.place(h);
        let mut gates: Vec<_> = doors.iter().map(|&door| r.place(door)).collect();
        gates.sort_by(|a,b| {
            let distance = |p: &[f32; 2]| (p[X]-entrance[X]).hypot(p[Y]-entrance[Y]);
            distance(a).total_cmp(&distance(b))
        });
        ready(&mut r, b, 108);
        let gate = gates[if exit { 1 } else { 0 }];
        let length = gate[X].hypot(gate[Y]);
        assert!(length > 39.0, "{gate:?}");
        let lane = [gate[X]*(length-6.5)/length, gate[Y]*(length-6.5)/length];
        place(&mut r, h, lane[X], lane[Y]);
        r.mem[h.hits()] = 200;
        r.mem.set(b.ai_timer(), 1);
        let mut furthest = 0.0f32;
        let mut hit = false;
        for _ in 0..900 {
            r.run(1);
            let pos = r.place(b);
            furthest = furthest.max(pos[X].hypot(pos[Y]));
            assert!(furthest < 39.0, "boss may never cross the gate: {pos:?}");
            if r.mem[h.hits()] < 200 {
                hit = true;
                break;
            }
        }
        assert!(furthest > 22.0, "old invisible radius was 13; native corridor pursuit reached {furthest}");
        assert!(hit, "a stationary player inside the authored corridor should be threatened");
        assert_eq!(r.map.map_current_room, number);
        assert_eq!(r.call("WTBOSS.ISCLOSED", &[number as i32, number as i32 + 1]), 1);
        assert_eq!(r.call("WTBOSS.ISCLOSED", &[number as i32, number as i32 - 1]), 0);
    }
}

#[test]
fn sentinel_larger_visual_strikes_keep_clear_dodge_lane_and_faster_contact() {
    for (attack, threatened, safe, earliest, latest) in [
        (1, [1.08, 10.0], [-5.4, 6.8], 20, 48),
        (2, [8.15, 0.0], [-10.0, 0.0], 20, 62),
        (3, [1.23, 9.0], [-11.0, 0.0], 30, 90),
    ] {
        let mut r = TestRoom::new();
        let heroes = party(&mut r, 2);
        let b = r.spawn("CWTSENT", [0., 0.], TEAM_MONSTER, 0);
        ready(&mut r, b, 108);
        place(&mut r, heroes[0], threatened[X], threatened[Y]);
        place(&mut r, heroes[1], safe[X], safe[Y]);
        assert_ne!(r.call_for(b, "CWTSENT.START", &[attack]), 0);
        assert_eq!(r.mem[b.dexterity()], 24);
        assert!(r.mem.get(b.second_event_timer()) <= 110);
        let mut contact = Vec::new();
        for tick in 0..100 {
            let before = r.mem[heroes[0].hits()];
            r.run(1);
            if r.mem[heroes[0].hits()] < before {
                contact.push(tick);
            }
        }
        assert_eq!(contact.len(), 1, "attack {attack}: {contact:?}");
        assert!((earliest..=latest).contains(&contact[0]), "attack {attack}: {contact:?}");
        assert_eq!(r.mem[heroes[1].hits()], 200, "attack {attack}: marked safe lane");
        assert_eq!(r.mem.get(b.box_size()), 2.7, "doorway movement hull unchanged");
    }
}

#[test]
fn sentinel_native_arrow_can_hit_visible_shoulders_but_not_empty_space() {
    let mut r = TestRoom::new();
    for spin in [0u16, 16384] {
        for (offset, hit) in [
            ([0.0, 0.1, 6.0], true), // core control
            ([4.15, 0.1, 6.0], true),
            ([-4.15, 0.1, 6.0], true),
            ([5.2, 0.1, 6.0], false),
            ([4.15, 0.1, 0.5], false),
        ] {
            r.obj_setup();
            let h = party(&mut r, 1)[0];
            let b = r.spawn("CWTSENT", [0., 0.], TEAM_MONSTER, 0);
            ready(&mut r, b, 108);
            // Updating spin alone does not update the matrix that both the
            // rendered bones and particle collision read. Recompute it with
            // a real simulation tick, without chasing or forcing invulnerability off.
            let [bx, by] = r.place(b);
            r.mem.set(b.goto_x(), bx);
            r.mem.set(b.goto_y(), by);
            r.mem.set_floats(b.velocity_x().ptr(), &[0.0; 3]);
            r.mem.set(b.spin(), spin);
            r.run(1);
            let [bx, by] = r.place(b);
            let side = [r.mem.get(b.side_x()), r.mem.get(b.side_y())];
            let front = [r.mem.get(b.front_x()), r.mem.get(b.front_y())];
            assert!((side[X].hypot(side[Y]) - 1.0).abs() < 0.01);
            assert!((front[X].hypot(front[Y]) - 1.0).abs() < 0.01);
            assert_eq!(r.mem.get(b.invincible_timer()), 0, "intro must be complete");
            assert_eq!(r.mem.get(b.no_collision_timer()), 0);
            assert_eq!(r.mem.get(b.flags()) & CHAR_NO_COLLISION, 0);
            r.mem[h.dexterity()] = 50;
            let before = r.mem[b.hits()];
            let script = r.file("PARROW", SDF_FILE_IS_RUN);
            r.object.global_spawn_team = TEAM_GOOD;
            r.object.global_spawn_owner = h.number();
            r.object.global_spawn_target = MAX_CHARACTER;
            let z = r.mem.get(b.z()) + offset[Z];
            // Position in the real rendered actor basis (X=lateral, Y=front).
            // Launch a native arrow one foot outward; it enters the tested
            // shoulder slice during the same particle update used in combat.
            let direction = if offset[X] < 0.0 { -1.0 } else { 1.0 };
            let x = bx + side[X] * (offset[X] + direction) + front[X] * offset[Y];
            let y = by + side[Y] * (offset[X] + direction) + front[Y] * offset[Y];
            let part = Particle::from_ptr(r.obj_spawn(PARTICLE, x, y, z, script, MAX_PARTICLE)).unwrap();
            r.mem.set(part.width(), 0.3);
            r.mem.set(part.flags(), PART_CHAR_COLLISION_ON | PART_SPIN_ON);
            r.mem.set(part.velocity_x(), -side[X] * direction);
            r.mem.set(part.velocity_y(), -side[Y] * direction);
            r.mem.set(part.velocity_z(), 0.0);
            assert_eq!(r.mem.get(part.owner()), h.number());
            assert_eq!(r.mem[part.team()], TEAM_GOOD);
            r.character_collide_all();
            assert!(r.character.character_collision_list[..r.character.num_character_collision_list as usize]
                .contains(&b.number()));
            r.particle_update_all();
            assert_eq!(
                r.mem[b.hits()] < before,
                hit,
                "spin {spin} local {offset:?}, boss ({bx},{by}), side {side:?}, front {front:?}, particle event {}",
                r.mem[part.event()]
            );
            assert_eq!(r.mem.get(b.box_size()), 2.7);
        }
    }
}

#[test]
fn tower_boss_arcanist_circle_timeline() {
    let mut r = TestRoom::new();
    let heroes = party(&mut r, 2);
    let b = r.spawn("CWTMAGUS", [0., 0.], TEAM_MONSTER, 0);
    ready(&mut r, b, 100);
    place(&mut r, heroes[0], 0., 7.);
    place(&mut r, heroes[1], -12., 9.);
    assert_ne!(r.call_for(b, "CWTMAGUS.START", &[2]), 0);
    let mut damaged = Vec::new();
    for _ in 0..115 {
        let frame = r.mem.get(b.frame());
        let hp = r.mem[heroes[0].hits()];
        r.run(1);
        if r.mem[heroes[0].hits()] < hp {
            damaged.push(frame);
        }
    }
    eprintln!("circle frames {damaged:?}, hp {} / {}", r.mem[heroes[0].hits()], r.mem[heroes[1].hits()]);
    assert_eq!(damaged, vec![437]);
    assert_eq!(r.mem[heroes[1].hits()], 200);
}

#[test]
fn tower_boss_stomp_and_sweep() {
    let mut r = TestRoom::new();
    let heroes = party(&mut r, 4);
    let b = r.spawn("CWTSENT", [0., 0.], TEAM_MONSTER, 0);
    ready(&mut r, b, 108);
    place(&mut r, heroes[0], 4., 4.);
    place(&mut r, heroes[1], -4., 4.);
    place(&mut r, heroes[2], 0., -6.);
    place(&mut r, heroes[3], -12., 9.);
    assert_ne!(r.call_for(b, "CWTSENT.START", &[2]), 0);
    let mut damaged = Vec::new();
    for _ in 0..108 {
        let frame = r.mem.get(b.frame());
        let hp = r.mem[heroes[0].hits()];
        r.run(1);
        if r.mem[heroes[0].hits()] < hp {
            damaged.push(frame);
        }
    }
    assert!(damaged.len() == 1 && (427..=428).contains(&damaged[0]), "{damaged:?}");
    assert!(heroes[..3].iter().all(|h| r.mem[h.hits()] < 200));
    assert_eq!(r.mem[heroes[3].hits()], 200);
    r.run(40);
    r.mem.set(b.second_event_timer(), 0);
    for (i, h) in heroes.iter().enumerate() {
        r.mem[h.hits()] = 200;
        place(&mut r, *h, [4., -4., 0., -12.][i], [4., 4., -6., 9.][i]);
    }
    assert_ne!(r.call_for(b, "CWTSENT.START", &[3]), 0);
    let mut first = None;
    let mut wave_at = None;
    for _ in 0..100 {
        let frame = r.mem.get(b.frame());
        r.run(1);
        if wave_at.is_none() && !r.particles("PWTWAVE").is_empty() {
            wave_at = Some(frame);
        }
        if first.is_none() && r.mem[heroes[0].hits()] < 200 {
            first = Some(frame);
        }
    }
    eprintln!("stomp wave {wave_at:?} damage {first:?}");
    assert!(wave_at.is_some_and(|frame| (529..=530).contains(&frame)));
    assert!(first.is_some_and(|f| f > 529));
    assert_eq!(r.mem[heroes[3].hits()], 200);
}

#[test]
fn tower_boss_magic_bolt_blink_mirror() {
    let mut r = TestRoom::new();
    let heroes = party(&mut r, 2);
    let b = r.spawn("CWTMAGUS", [0., 0.], TEAM_MONSTER, 0);
    ready(&mut r, b, 100);
    place(&mut r, heroes[0], 0., 15.);
    place(&mut r, heroes[1], -15., 10.);
    r.mem.set(b.target(), heroes[0].number());
    assert_ne!(r.call_for(b, "CWTMAGUS.START", &[1]), 0);
    let mut released = None;
    for _ in 0..104 {
        let f = r.mem.get(b.frame());
        r.run(1);
        if released.is_none() && !r.particles("PWTBOLT").is_empty() {
            released = Some(f);
        }
    }
    assert_eq!(released, Some(337));
    eprintln!("bolt damage {}", 200 - r.mem[heroes[0].hits()]);
    assert!(r.mem[heroes[0].hits()] < 200);
    r.run(10);
    r.mem.set(b.second_event_timer(), 0);
    let before = r.place(b);
    assert_ne!(r.call_for(b, "CWTMAGUS.START", &[3]), 0);
    let mut van = None;
    let mut moved = None;
    let mut reappear = None;
    for _ in 0..86 {
        let f = r.mem.get(b.frame());
        r.run(1);
        if van.is_none() && r.mem[b.alpha()] == 0 {
            van = Some(f);
        }
        if moved.is_none() && (r.place(b)[0] - before[0]).abs() > 5. {
            moved = Some(f);
        }
        if van.is_some() && reappear.is_none() && r.mem[b.alpha()] == 255 {
            reappear = Some(f);
        }
    }
    assert_eq!((van, moved, reappear), (Some(524), Some(531), Some(539)));
    r.run(40);
    r.mem.set(b.second_event_timer(), 0);
    place(&mut r, b, 0., 0.);
    assert_ne!(r.call_for(b, "CWTMAGUS.START", &[4]), 0);
    let echo = r.file("CWTECHO", SDF_FILE_IS_RUN);
    let mut count_max = 0;
    let mut first_echo = None;
    let mut last_echo = None;
    let mut first_bolt = None;
    for _ in 0..120 {
        let f = r.mem.get(b.frame());
        r.run(1);
        let count = (0..MAX_CHARACTER as u32)
            .map(Character::nth)
            .filter(|c| r.is_alive(*c) && r.object.main_character_script_start[c.number() as usize] == echo)
            .count();
        if count > 0 {
            first_echo.get_or_insert(f);
            last_echo = Some(f);
        }
        count_max = count_max.max(count);
        if first_bolt.is_none() && !r.particles("PWTBOLT").is_empty() {
            first_bolt = Some(f);
        }
    }
    eprintln!("mirror first {first_echo:?} last {last_echo:?} max {count_max} bolt {first_bolt:?}");
    assert_eq!(count_max, 2);
    assert_eq!(first_echo, Some(621));
    assert_eq!(first_bolt, Some(639));
    assert!(last_echo.is_some());
    assert_eq!(mirror_copies(&r).len(), 2, "copies outlive the cast animation");
    assert!(r.mem.get(b.third_event_timer()) > 0);
}

#[test]
fn tower_boss_gate_and_defeat_persist() {
    for (script, model, entry, fall) in [("CWTSENT", "WIZBOSS0", 108, 116), ("CWTMAGUS", "WIZBOSS1", 100, 120)] {
        let mut r = TestRoom::new();
        let heroes = party(&mut r, 1);
        let b = r.spawn(script, [0., 0.], TEAM_MONSTER, 0);
        ready(&mut r, b, entry);
        r.map.num_map_room = 3;
        r.map.map_current_room = 1;
        let file = r.file(model, SDF_FILE_IS_SRF);
        r.model_slot_set_ptr(MAP_ROOM_DATA + 40, file);
        r.mem[b.room_object()] = 0;
        assert_eq!(r.call("WTBOSS.ISGUARDED", &[1]), 1);
        assert_eq!(r.call("WTBOSS.ISCLOSED", &[1, 2]), 1);
        assert_eq!(r.call("WTBOSS.ISCLOSED", &[1, 0]), 0);
        // The actual transition entry point must reject the forward room too.
        assert_eq!(r.call_for(b, "CDOOR.CHANGEROOM", &[2, 0]), 0);
        assert_eq!(r.map.map_current_room, 1);
        let chest = r.spawn("CCHEST", [15., 15.], TEAM_NEUTRAL, 192);
        r.mem[chest.room_object()] = 1;
        assert_eq!(r.call_for(chest, "CCHEST.UNLOCKEFFECT", &[chest.ptr() as i32, heroes[0].ptr() as i32, 0]), 0);
        let victory = r.file("VICTORY", SDF_FILE_IS_MUS as u8);
        crate::sound::trace_test_music(true);
        let xp = r.mem.get(heroes[0].experience());
        let gold = r.mem.get(heroes[0].money());
        for _ in 0..250 {
            r.mem.set(b.invincible_timer(), 0);
            if r.mem[b.hits()] == 0 {
                break;
            }
            r.damage_character(b.number(), 0, 32000, 0, TEAM_GOOD);
        }
        assert_eq!(r.mem[b.hits()], 0);
        r.run(fall / 2);
        assert!(r.is_alive(b));
        assert_eq!(r.call("WTBOSS.ISGUARDED", &[1]), 1);
        assert!(!crate::sound::trace_test_music(true).iter().any(|e| e.0 == victory));
        r.run(fall + 5);
        assert!(!r.is_alive(b));
        assert_eq!(crate::sound::trace_test_music(true).iter().filter(|e| e.0 == victory).count(), 1);
        r.run(30);
        assert!(!crate::sound::trace_test_music(false).iter().any(|e| e.0 == victory));
        assert_eq!(r.call("WTBOSS.ISGUARDED", &[1]), 0);
        assert_eq!(r.mem.get(heroes[0].experience()), xp);
        assert_eq!(r.mem.get(heroes[0].money()), gold);
        // The original reward code must accept the very same special chest now.
        let h = heroes[0];
        r.mem.set(h.ai_timer(), 0);
        assert_eq!(r.call_for(chest, "CCHEST.UNLOCKEFFECT", &[chest.ptr() as i32, h.ptr() as i32, 0]), 1);
        assert_eq!(r.mem[chest.room_object()], 255);
        r.map_record_objects();
        r.map.map_current_room = 0;
        assert_eq!(r.map_get(1, MAP_ROOM_DEFEATED_CHARACTER), Some(1));
        assert_eq!(r.map_get(1 | (1 << 16), MAP_ROOM_DEFEATED_CHARACTER), Some(1));
    }
}

#[test]
#[ignore = "Offscreen native Wizard Tower boss animation gallery"]
fn tower_boss_native_capture() {
    use crate::graphics::{camera::Camera, gl};
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/tower-boss-native-v2");
    std::fs::create_dir_all(&out).unwrap();
    let input = out.join("inputs.txt");
    std::fs::write(&input, "seed 5\n99999 end\n").unwrap();
    crate::playtest::start(input.to_str().unwrap(), out.join("frames.txt").to_str().unwrap()).unwrap();
    let mut r = TestRoom::new();
    r.engine.play_game_active = true;
    assert!(r.display_setup((960, 540), false));
    r.display_load_all_textures();
    crate::playtest::stop_recording_for_benchmark();
    r.display.line_mode = 3;
    r.display.volumetric_shadows_on = false;
    let h = party(&mut r, 1)[0];
    let save = |r: &mut TestRoom, label: &str, angle: u16, distance: f32, pos: [f32; 3]| {
        r.character_bone_frame_all();
        gl::skip(false);
        display_zbuffer_write_on();
        r.display_clear_buffers();
        r.display_look_from(&Camera {
            turn: [angle, 4200],
            turn_add: [0; 2],
            distance,
            wanted_distance: distance,
            target: pos,
        });
        display_texture_off();
        display_blend_off();
        display_shade_off();
        display_zbuffer_on();
        display_cull_on();
        r.draw_world();
        gl::show::<()>(|_, _| Ok(())).unwrap();
        crate::playtest::drawing::save_picture(out.join(format!("{label}.bmp")).to_str().unwrap()).unwrap();
        gl::skip(true);
    };
    for (label, script, entry, attacks) in
        [("sentinel", "CWTSENT", 108, vec![84, 108, 96]), ("arcanist", "CWTMAGUS", 100, vec![84, 112, 84, 116])]
    {
        place(&mut r, h, 0., 14.);
        let b = r.spawn(script, [0., 0.], TEAM_MONSTER, 0);
        for tick in 0..entry + 4 {
            if tick % 8 == 0 {
                save(&mut r, &format!("{label}-entry-{tick:03}"), 6500, 27., [0., 1., 4.]);
            }
            r.run(1);
        }
        r.mem.set(b.ai_timer(), 65535);
        r.run(4);
        r.mem.set(b.second_event_timer(), 0);
        for (idx, angle) in [0, 6500, 16384, 32768].into_iter().enumerate() {
            save(&mut r, &format!("{label}-model-{idx}"), angle, 16., [0., 0., 4.8]);
        }
        for (i, frames) in attacks.into_iter().enumerate() {
            place(&mut r, b, 0., 0.);
            r.mem.set(b.spin(), 16384);
            r.character_bone_frame_all();
            place(&mut r, h, 0., if label == "sentinel" || (label == "arcanist" && i == 1) { 6.5 } else { 13. });
            r.mem[h.hits()] = 200;
            r.mem.set(h.invincible_timer(), 0);
            r.mem.set(b.target(), h.number());
            r.mem.set(b.second_event_timer(), 0);
            assert_ne!(r.call_for(b, &format!("{script}.START"), &[(i + 1) as i32]), 0);
            for tick in 0..frames + 8 {
                if tick % 8 == 0 {
                    save(
                        &mut r,
                        &format!("{label}-attack{}-{tick:03}", i + 1),
                        6500,
                        if label == "arcanist" && i == 3 { 36. } else { 29. },
                        [0., 2., 4.],
                    );
                }
                r.run(1);
            }
            r.run(65);
            if label == "arcanist" && i == 3 {
                r.run(720);
            }
        }
        // Also capture the native reactions and the entire defeat, without forcing model frames.
        place(&mut r, b, 0., 0.);
        place(&mut r, h, 0., 14.);
        r.mem.set(b.spin(), 16384);
        r.mem.set(b.goto(), [0., 8.]);
        for tick in 0..40 {
            if tick % 8 == 0 {
                save(&mut r, &format!("{label}-move-{tick:03}"), 6500, 27., [0., 2., 4.]);
            }
            r.run(1);
        }
        place(&mut r, b, 0., 0.);
        r.run(5);
        r.mem.set(b.invincible_timer(), 0);
        r.damage_character(b.number(), 0, 10, 0, TEAM_GOOD);
        for tick in 0..40 {
            if tick % 8 == 0 {
                save(&mut r, &format!("{label}-hurt-{tick:03}"), 6500, 22., [0., 1., 4.]);
            }
            r.run(1);
        }
        r.run(60);
        r.mem.set(b.second_event_timer(), 0);
        r.mem.set(b.invincible_timer(), 0);
        assert_ne!(r.call_for(b, &format!("{script}.START"), &[1]), 0);
        r.run(15);
        r.damage_character(b.number(), 0, 10, 0, TEAM_GOOD);
        for tick in 0..80 {
            if tick % 8 == 0 {
                save(&mut r, &format!("{label}-stun-{tick:03}"), 6500, 23., [0., 1., 4.]);
            }
            r.run(1);
        }
        r.mem.set(b.invincible_timer(), 0);
        r.damage_character(b.number(), 0, 200, 0, TEAM_GOOD);
        for tick in 0..130 {
            if tick % 8 == 0 {
                save(&mut r, &format!("{label}-fall-{tick:03}"), 6500, 27., [0., 1., 4.]);
            }
            r.run(1);
        }
        assert!(!r.is_alive(b));
        r.run(100);
    }
}

#[test]
fn tower_boss_interruption_and_dodge() {
    let mut r = TestRoom::new();
    let h = party(&mut r, 1)[0];
    let b = r.spawn("CWTSENT", [0., 0.], TEAM_MONSTER, 0);
    let hp = r.mem[b.hits()];
    r.damage_character(b.number(), 0, 10, 0, TEAM_GOOD);
    assert_eq!(r.mem[b.hits()], hp, "entrance must not be interrupted");
    ready(&mut r, b, 108);
    place(&mut r, h, 1.08, 6.0);
    assert_ne!(r.call_for(b, "CWTSENT.START", &[1]), 0);
    r.run(15);
    r.damage_character(b.number(), 0, 8, 0, TEAM_GOOD);
    r.run(1);
    assert_eq!(r.mem[b.action()], ACTION_STUN as u8);
    r.run(100);
    assert_eq!(r.mem[h.hits()], 200, "a stagger cancels armed damage");
    r.mem.set(b.second_event_timer(), 0);
    assert_ne!(r.call_for(b, "CWTSENT.START", &[3]), 0);
    for _ in 0..140 {
        if (528..=529).contains(&r.mem.get(b.frame())) {
            break;
        }
        r.run(1);
    }
    assert!((528..=529).contains(&r.mem.get(b.frame())));
    // Jump with the standard local character button, then let the actual physics carry it over the ring.
    r.equip(h, 2, 1);
    r.press(h, 2);
    r.run(20);
    assert_eq!(r.mem[h.hits()], 200, "jumping over the wave is a valid dodge");
}

#[test]
fn tower_boss_ai_chooses_attacks_without_forcing_moves() {
    for (script, lo, hi) in [("CWTSENT", 1, 3), ("CWTMAGUS", 1, 4)] {
        let mut r = TestRoom::new();
        let h = party(&mut r, 1)[0];
        place(&mut r, h, 0., 7.);
        let b = r.spawn(script, [0., 0.], TEAM_MONSTER, 0);
        let mut chosen = std::collections::BTreeSet::new();
        for _ in 0..850 {
            r.run(1);
            let mode = r.mem[b.ai_mode()];
            if mode >= lo && mode <= hi {
                chosen.insert(mode);
            }
        }
        eprintln!("{script} AI chose {chosen:?}");
        assert!(chosen.len() >= 2, "boss must use multiple attacks naturally");
    }
}

#[test]
#[ignore = "uses disposable QA save slot 974"]
fn tower_boss_defeat_mask_survives_actual_saves() {
    let qa = std::env::var_os("HOME").unwrap();
    assert_eq!(std::path::Path::new(&qa), std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("qa-home"));
    assert_eq!(Some(qa), std::env::var_os("USERPROFILE"));
    let mut r = TestRoom::new();
    r.call("MAPGEN.SETUP", &[]);
    assert!(r.map.num_map_room > 2);
    let h = party(&mut r, 1)[0];
    let b = r.spawn("CWTSENT", [0., 0.], TEAM_MONSTER, 0);
    ready(&mut r, b, 108);
    r.map.map_current_room = 1;
    let file = r.file("WIZBOSS0", SDF_FILE_IS_SRF);
    r.model_slot_set_ptr(MAP_ROOM_DATA + 40, file);
    r.mem[b.room_object()] = 0;
    assert_eq!(r.call("WTBOSS.ISGUARDED", &[1]), 1);
    r.damage_character(b.number(), 0, 200, 0, TEAM_GOOD);
    r.run(125);
    assert!(!r.is_alive(b));
    assert_eq!(r.call("WTBOSS.ISGUARDED", &[1]), 0);
    r.map_record_objects();
    r.map.map_current_room = 0;
    let keys = r.mem[h.keys()];
    for _ in 0..2 {
        r.save_game(974);
        r.mem[MAP_ROOM_DATA + 40 + 32] = 0;
        r.load_game(974);
        assert_eq!(r.map_get(1, MAP_ROOM_DEFEATED_CHARACTER), Some(1));
        assert_eq!(r.map_get(1, MAP_ROOM_SRF), Some(file as i32));
        assert_eq!(r.mem[h.keys()], keys);
    }
}

// Cue ID, native archive stem, script volume, original OGG EOS granule in samples.
const BOSS_AUDIO: [(i32, &str, u8, u32); 28] = [
    (1, "WTSIGT", 185, 17640),
    (2, "WTSRISE", 185, 22050),
    (3, "WTSSTP1", 145, 6615),
    (4, "WTSSTP2", 145, 6615),
    (5, "WTSCHRG", 185, 13230),
    (6, "WTSCRSH", 215, 13230),
    (7, "WTSSWEP", 185, 11025),
    (8, "WTSSWIM", 205, 8820),
    (9, "WTSSTOP", 215, 11025),
    (10, "WTSWAVE", 175, 17640),
    (11, "WTSHURT", 155, 8820),
    (12, "WTSSTUN", 165, 8820),
    (13, "WTSDEAD", 215, 39690),
    (21, "WTMREV", 175, 17640),
    (22, "WTMBOOK", 145, 11025),
    (23, "WTMBCHG", 165, 11025),
    (24, "WTMBOLT", 185, 11025),
    (25, "WTMCIRC", 170, 17640),
    (26, "WTMCIMP", 200, 17640),
    (27, "WTMVAN", 170, 8820),
    (28, "WTMREAP", 170, 8820),
    (29, "WTMSPLT", 175, 13230),
    (30, "WTMECHO", 185, 13230),
    (31, "WTMRECL", 155, 13230),
    (32, "WTMHURT", 150, 8820),
    (33, "WTMSTUN", 165, 8820),
    (34, "WTMDEAD", 210, 33075),
    (35, "WTMSHUT", 145, 11025),
];

fn cue_files(r: &TestRoom) -> Vec<(i32, Ptr)> {
    BOSS_AUDIO.iter().map(|&(id, name, _, _)| (id, r.file(name, SDF_FILE_IS_RAW))).collect()
}
fn clear_cues(r: &mut TestRoom) {
    r.sound.take_test_played();
    r.sound.stop_sounds();
}
fn take_cues(r: &mut TestRoom, files: &[(i32, Ptr)]) -> Vec<i32> {
    let ids = r
        .sound
        .take_test_played()
        .iter()
        .filter_map(|ptr| files.iter().find(|(_, file)| file == ptr).map(|(id, _)| *id))
        .collect();
    // A headless room has no audio device. Free accepted channels each simulated tick.
    r.sound.stop_sounds();
    ids
}
fn audio_timeline(r: &mut TestRoom, boss: Character, files: &[(i32, Ptr)], ticks: u32) -> Vec<(u16, i32)> {
    let mut heard = Vec::new();
    for _ in 0..ticks {
        let frame = r.mem.get(boss.frame());
        r.run(1);
        heard.extend(take_cues(r, files).into_iter().map(|id| (frame, id)));
    }
    heard
}

#[test]
fn tower_boss_audio_decodes_and_uses_exact_volume_channel() {
    let mut r = TestRoom::new();
    let b = r.spawn("CWTSENT", [0., 0.], TEAM_MONSTER, 0);
    let mut max_padding = 0;
    let mut max_peak = 0;
    for (id, name, volume, source_samples) in BOSS_AUDIO {
        let file = r.file(name, SDF_FILE_IS_RAW);
        let samples = r.mem.u32(file);
        max_padding = max_padding.max(samples.abs_diff(source_samples));
        assert!(samples.abs_diff(source_samples) <= 512, "{name}: {samples} samples versus granule {source_samples}");
        let values = r.mem.slice(file + 4, samples * 2);
        let peak = values.as_chunks::<2>().0.iter().map(|&x| i16::from_le_bytes(x).unsigned_abs()).max().unwrap();
        max_peak = max_peak.max(peak);
        assert!((100..23594).contains(&peak), "{name}: peak {peak}, not clipped or silent");
        clear_cues(&mut r);
        let _ = crate::sound::trace_test_effects(true);
        assert_eq!(r.call_for(b, "WTBOSFX.PLAY", &[id]), 1);
        let effects = crate::sound::trace_test_effects(false);
        assert_eq!(effects, [(b.ptr(), file, 256, ((u16::from(volume) * 255) >> 8) as u8)]);
        assert_eq!(r.sound.take_test_played(), [file], "{name} accepted exactly one native channel");
    }
    clear_cues(&mut r);
    assert_eq!(r.call_for(b, "WTBOSFX.PLAY", &[999]), 0);
    assert!(r.sound.take_test_played().is_empty());
    eprintln!("28 decoded RAWs, max granule delta {max_padding} samples, max peak {max_peak}/32767");
}

#[test]
fn tower_boss_audio_real_timelines() {
    for (script, entry, opening, attacks, hurt, stun, defeat) in [
        (
            "CWTSENT",
            108,
            vec![(33, 1), (59, 2)],
            vec![
                (vec![5], vec![(331, 6)], 84),
                (vec![], vec![(416, 7), (428, 8)], 108),
                (vec![], vec![(529, 9), (530, 10)], 96),
            ],
            (581, 11),
            12,
            vec![(759, 13)],
        ),
        (
            "CWTMAGUS",
            100,
            vec![(13, 21), (43, 22)],
            vec![
                (vec![23], vec![(337, 24)], 84),
                (vec![], vec![(409, 25), (437, 26)], 112),
                (vec![], vec![(524, 27), (539, 28)], 84),
                (vec![], vec![(621, 29), (639, 30), (666, 31)], 116),
            ],
            (702, 32),
            33,
            vec![(861, 35), (888, 34)],
        ),
    ] {
        let mut r = TestRoom::new();
        let h = party(&mut r, 1)[0];
        place(&mut r, h, 0., 30.);
        let b = r.spawn(script, [0., 0.], TEAM_MONSTER, 0);
        let files = cue_files(&r);
        clear_cues(&mut r);
        let opening_heard = audio_timeline(&mut r, b, &files, entry + 4);
        assert_eq!(opening_heard, opening, "{script} entry");
        r.mem.set(b.ai_timer(), 65535);
        r.run(8);
        r.mem.set(b.second_event_timer(), 0);
        clear_cues(&mut r);
        r.mem.set(b.goto(), [0., 20.]);
        let steps = audio_timeline(&mut r, b, &files, 80);
        if script == "CWTSENT" {
            assert!((2..=3).contains(&steps.len()), "faster walk still has one sound per foot contact: {steps:?}");
            for (index, (frame, cue)) in steps.iter().enumerate() {
                let (expected, expected_cue) = if index % 2 == 0 { (229, 3) } else { (269, 4) };
                assert_eq!(*cue, expected_cue);
                assert!((expected - 1..=expected).contains(frame), "{steps:?}");
            }
        } else {
            assert!(steps.is_empty(), "no repeating flight loop");
        }
        place(&mut r, b, 0., 0.);
        r.run(5);
        r.mem.set(b.spin(), 16384);
        r.character_bone_frame_all();
        for (i, (start, expected, frames)) in attacks.into_iter().enumerate() {
            place(&mut r, b, 0., 0.);
            r.mem.set(b.spin(), 16384);
            r.character_bone_frame_all();
            place(&mut r, h, 0., if script == "CWTSENT" { 6. } else { 13. });
            r.mem[h.hits()] = 200;
            r.mem.set(b.target(), h.number());
            r.mem.set(b.second_event_timer(), 0);
            clear_cues(&mut r);
            assert_eq!(r.call_for(b, &format!("{script}.START"), &[(i + 1) as i32]), 1);
            assert_eq!(take_cues(&mut r, &files), start, "{script} attack {i} anticipation");
            let heard = audio_timeline(&mut r, b, &files, frames + 5);
            if script == "CWTSENT" {
                // Native 1.25x animation playback merges adjacent frame flags;
                // the callback may be observed one frame before the authored flag.
                assert_eq!(heard.len(), expected.len(), "{script} attack {i}: {heard:?}");
                for ((frame, id), (expected_frame, expected_id)) in heard.iter().zip(&expected) {
                    assert_eq!(id, expected_id);
                    assert!((*expected_frame - 1..=*expected_frame).contains(frame), "{heard:?}");
                }
            } else {
                assert_eq!(heard, expected, "{script} attack {i} timed sounds");
            }
            r.run(65);
            if script == "CWTMAGUS" && i == 3 {
                r.run(720);
            }
        }
        r.mem.set(b.damage_timer(), 0);
        r.mem.set(b.invincible_timer(), 0);
        clear_cues(&mut r);
        r.damage_character(b.number(), 0, 8, 0, TEAM_GOOD);
        assert!(take_cues(&mut r, &files).is_empty(), "hurt cue waits for actual recoil frame");
        let hurt_heard = audio_timeline(&mut r, b, &files, 45);
        assert_eq!(hurt_heard, [hurt], "{script} recoil");
        r.run(60);
        r.mem.set(b.second_event_timer(), 0);
        r.mem.set(b.invincible_timer(), 0);
        clear_cues(&mut r);
        assert_eq!(r.call_for(b, &format!("{script}.START"), &[2]), 1);
        r.run(15);
        clear_cues(&mut r);
        r.damage_character(b.number(), 0, 8, 0, TEAM_GOOD);
        assert_eq!(take_cues(&mut r, &files), [stun], "{script} immediate stagger voice");
        r.damage_character(b.number(), 0, 8, 0, TEAM_GOOD);
        assert!(take_cues(&mut r, &files).is_empty(), "no duplicate stagger audio on rapid follow-up");
        assert!(audio_timeline(&mut r, b, &files, 100).is_empty(), "no repeating stun or cancelled attack sound");
        r.mem.set(b.invincible_timer(), 0);
        clear_cues(&mut r);
        r.damage_character(b.number(), 0, 200, 0, TEAM_GOOD);
        assert!(
            take_cues(&mut r, &files).is_empty(),
            "death audio starts at the documented cue, not the damage instant"
        );
        let heard = audio_timeline(&mut r, b, &files, 140);
        assert_eq!(heard, defeat, "{script} fall audio once");
        assert!(!r.is_alive(b));
        eprintln!("{script}: all native opening/attack/reaction/death audio timings; steps {steps:?}");
    }
}

#[test]
fn tower_arcanist_mirage_has_one_real_and_two_harmless_bolts() {
    for count in [1, 2, 4] {
        let mut r = TestRoom::new();
        let heroes = party(&mut r, count);
        let b = r.spawn("CWTMAGUS", [0., 0.], TEAM_MONSTER, 0);
        ready(&mut r, b, 100);
        place(&mut r, heroes[0], 0., 15.);
        r.mem.set(b.target(), heroes[0].number());
        assert_ne!(r.call_for(b, "CWTMAGUS.START", &[4]), 0);
        let echo = r.file("CWTECHO", SDF_FILE_IS_RUN);
        let model = r.file("WTMAGUS", SDF_FILE_IS_RDY);
        let mut saw_three = false;
        let mut saw_volley = false;
        let mut volley_tick = None;
        let mut final_bolt_tick = None;
        // Release around tick 58; PWTBOLT expires after 91 refreshes.
        for tick in 0..155 {
            r.run(1);
            let copies: Vec<_> = (0..MAX_CHARACTER as u32)
                .map(Character::nth)
                .filter(|&c| r.is_alive(c) && r.object.main_character_script_start[c.number() as usize] == echo)
                .collect();
            if copies.len() == 2 {
                saw_three = true;
                for &c in &copies {
                    assert_eq!(r.model_slot_get_ptr(c.base_model().ptr()), model);
                    assert_eq!(r.mem[c.alpha()], 255);
                    assert_eq!(r.mem[c.team()], TEAM_MONSTER);
                    assert_eq!(r.mem.get(c.owner()), b.number());
                    assert_eq!(r.mem.get(c.experience_given()), 0);
                    assert_ne!(r.place(c), r.place(b));
                }
                assert_ne!(r.place(copies[0]), r.place(copies[1]));
            }
            let bolts = r.particles("PWTBOLT");
            if !bolts.is_empty() {
                final_bolt_tick = Some(tick);
            }
            if bolts.len() >= 3 {
                volley_tick.get_or_insert(tick);
                saw_volley = true;
                let real = bolts.iter().filter(|p| r.mem[p.misc(2)] == 0).count();
                assert_eq!(real, 1, "only the true mage may deal projectile damage");
            }
            if let Some(release) = volley_tick {
                // All bolts retain the same collision/flight behavior, even the harmless copies.
                if tick <= release + 92 {
                    assert!(bolts.iter().all(|p| r.mem.get(p.flags()) & PART_CHAR_COLLISION_ON != 0));
                }
            }
        }
        assert!(saw_three);
        assert!(saw_volley);
        assert!(heroes.iter().all(|&h| r.mem[h.hits()] >= 193));
        assert!(r.particles("PWTBOLT").is_empty());
        let release = volley_tick.unwrap();
        let last = final_bolt_tick.unwrap();
        println!("{count} players: volley tick {release}, final projectile tick {last}");
        assert!(last <= release + 92, "actual declared 90-tick projectile lifetime plus refresh boundary");
        assert_eq!(mirror_copies(&r).len(), 2);
        r.run(720);
        assert!(mirror_copies(&r).is_empty());
        // Repeat the split, kill the true boss while the volley is still active,
        // and ensure the same genuine owner/death cleanup clears every copy and bolt.
        r.mem.set(b.second_event_timer(), 0);
        r.mem.set(b.target(), heroes[0].number());
        assert_ne!(r.call_for(b, "CWTMAGUS.START", &[4]), 0);
        for _ in 0..65 {
            r.run(1);
            if r.particles("PWTBOLT").len() >= 3 {
                break;
            }
        }
        assert!(r.particles("PWTBOLT").len() >= 3);
        r.mem[b.hits()] = 1;
        r.mem.set(b.invincible_timer(), 0);
        r.damage_character(b.number(), 0, 10, 0, TEAM_GOOD);
        assert_eq!(r.mem[b.hits()], 0);
        assert!(mirror_copies(&r).is_empty(), "fatal hit removes both echoes synchronously");
        r.run(3);
        assert!(r.particles("PWTBOLT").is_empty());
        assert!((0..MAX_CHARACTER as u32)
            .map(Character::nth)
            .all(|c| { !r.is_alive(c) || r.object.main_character_script_start[c.number() as usize] != echo }));
    }
}
/// Enter the actual generated WIZBOSS1 campaign room, retaining its authored chests and doors.
fn triangle_arena(mut r: TestRoom, count: u32) -> (TestRoom, Vec<Character>, Character) {
    r.call("MAPGEN.SETUP", &[]);
    let first =
        (0..r.map.num_map_room).find(|&n| r.map_get(n as i32, crate::world::map::MAP_ROOM_AREA) == Some(13)).unwrap();
    let heroes = party(&mut r, count);
    let number = first + 11;
    r.call("MAPGEN.SETCURRENTROOM", &[(number - 1) as i32]);
    r.call("CDOOR.CHANGEROOM", &[number as i32, 0]);
    assert_eq!(r.map.map_current_room, number);
    assert_eq!(
        r.map_get(number as i32, crate::world::map::MAP_ROOM_SRF),
        Some(r.file("WIZBOSS1", SDF_FILE_IS_SRF) as i32)
    );
    let actors = |r: &TestRoom, name: &str| {
        let script = r.file(name, SDF_FILE_IS_RUN);
        (0..MAX_CHARACTER as u32)
            .map(Character::nth)
            .filter(|c| r.is_alive(*c) && r.object.main_character_script_start[c.number() as usize] == script)
            .collect::<Vec<_>>()
    };
    let bosses = actors(&r, "CWTMAGUS");
    assert_eq!(bosses.len(), 1);
    let b = bosses[0];
    r.encounter_sync();
    let bars = r.encounter_boss_health();
    assert_eq!(bars.len(), 1);
    assert_eq!(bars[0].0, 21);
    assert_eq!(bars[0].1.hp, u32::from(r.mem[b.hits()]));
    assert_eq!(bars[0].1.max, u32::from(r.mem[b.hits_max()]));
    assert_eq!(actors(&r, "CCHEST").len(), 4);
    assert_eq!(r.call("WTBOSS.ISGUARDED", &[number as i32]), 1);
    ready(&mut r, b, 100);
    let spots = [[0., 4.], [-4., 2.], [4., -3.], [-3., -5.]];
    for (i, &h) in heroes.iter().enumerate() {
        place(&mut r, h, spots[i][0], spots[i][1]);
    }
    r.mem.set(b.target(), heroes[0].number());
    (r, heroes, b)
}

#[test]
fn arcanist_triangle_spreads_three_casts_in_real_arena_1_2_4() {
    for count in [1, 2, 4] {
        let (mut r, heroes, b) = triangle_arena(TestRoom::new(), count);
        let before_hp = r.mem[b.hits()];
        let echo = r.file("CWTECHO", SDF_FILE_IS_RUN);
        assert_ne!(r.call_for(b, "CWTMAGUS.START", &[4]), 0);
        let mut saw_triangle = false;
        let mut saw_volley = false;
        for _ in 0..120 {
            r.run(1);
            let copies: Vec<_> = (0..MAX_CHARACTER as u32)
                .map(Character::nth)
                .filter(|&c| r.is_alive(c) && r.object.main_character_script_start[c.number() as usize] == echo)
                .collect();
            if !saw_triangle && copies.len() == 2 {
                saw_triangle = true;
                let three = [b, copies[0], copies[1]];
                let points = three.map(|c| r.place(c));
                let distance = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
                let sides =
                    [distance(points[0], points[1]), distance(points[1], points[2]), distance(points[2], points[0])];
                let twice_area = ((points[1][0] - points[0][0]) * (points[2][1] - points[0][1])
                    - (points[1][1] - points[0][1]) * (points[2][0] - points[0][0]))
                    .abs();
                println!("{count} players real arena triangle {points:?}; sides {sides:?}, area {}", twice_area * 0.5);
                assert!(sides.iter().all(|&s| s > 14.0), "each image needs its own distant point");
                assert!(sides.iter().all(|&s| (s - sides[0]).abs() < 0.25), "balanced triangle");
                assert!(twice_area > 150., "not a row or bunched grouping");
                let floor = |x, y| r.room_heightmap_height(r.common.roombuffer, x, y);
                for &c in &three {
                    let [x, y] = r.place(c);
                    let z = floor(x, y);
                    assert!((r.mem.get(c.z()) - z).abs() < 0.9, "actual native arena floor");
                    for [dx, dy] in [
                        [2.3, 0.],
                        [-2.3, 0.],
                        [0., 2.3],
                        [0., -2.3],
                        [1.6, 1.6],
                        [1.6, -1.6],
                        [-1.6, 1.6],
                        [-1.6, -1.6],
                    ] {
                        assert!((floor(x + dx, y + dy) - z).abs() < 0.91, "clear original body footprint");
                    }
                    for o in (0..MAX_CHARACTER as u32).map(Character::nth) {
                        if !r.is_alive(o) || three.contains(&o) || r.mem.get(o.flags()) & CHAR_NO_COLLISION != 0 {
                            continue;
                        }
                        assert!(
                            distance(r.place(o), [x, y]) >= 2.3 + r.mem.get(o.box_size()),
                            "no overlap with living actor {:?}",
                            r.place(o)
                        );
                    }
                }
                assert!(copies.iter().all(|&c| r.mem[c.alpha()] == 255 && r.mem[c.team()] == TEAM_MONSTER));
                assert!(copies.iter().all(|&c| r.mem.get(c.experience_given()) == 0));
                assert_eq!(r.mem[b.hits()], before_hp);
                r.encounter_sync();
                let bars = r.encounter_boss_health();
                assert_eq!(bars.len(), 1, "mirror clones never add bars");
                assert_eq!(bars[0].0, 21);
                assert_eq!(bars[0].1.count, 1);
                assert_eq!(bars[0].1.hp, u32::from(before_hp));
                assert_eq!(bars[0].1.max, u32::from(r.mem[b.hits_max()]));
                let current = r.map.map_current_room as i32;
                assert_eq!(r.call("WTBOSS.ISGUARDED", &[current]), 1);
            }
            let bolts = r.particles("PWTBOLT");
            if bolts.len() >= 3 {
                saw_volley = true;
                assert_eq!(bolts.iter().filter(|p| r.mem[p.misc(2)] == 0).count(), 1);
            }
        }
        assert!(saw_triangle && saw_volley, "three distant mages cast a real and two harmless bolts");
        assert!(heroes.iter().all(|h| r.mem[h.hits()] >= 193));
        assert_eq!(r.mem[b.hits()], before_hp);
        assert_eq!(mirror_copies(&r).len(), 2);
        r.run(720);
        assert!(mirror_copies(&r).is_empty());
    }
}

#[test]
#[ignore = "native actual WIZBOSS1 arena visual capture, no visible window"]
fn arcanist_triangle_native_real_arena_capture() {
    use crate::graphics::{camera::Camera, gl};
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/grand-arcanist-triangle-native");
    std::fs::create_dir_all(&out).unwrap();
    let input = out.join("inputs.txt");
    std::fs::write(&input, "seed 5\n99999 end\n").unwrap();
    crate::playtest::start(input.to_str().unwrap(), out.join("frames.txt").to_str().unwrap()).unwrap();
    let mut r = TestRoom::new();
    r.engine.play_game_active = true;
    assert!(r.display_setup((1280, 720), false));
    r.display_load_all_textures();
    crate::playtest::stop_recording_for_benchmark();
    for i in 0..32 {
        let wave = r.file(&format!("MPWAWA{i:02}"), SDF_FILE_IS_RGB);
        let shimmer = r.file(&format!("MPSHIM{i:02}"), SDF_FILE_IS_RGB);
        r.water.texture_water[i] = r.mem.u32(wave + 2);
        r.water.texture_shimmer[i] = r.mem.u32(shimmer + 2);
    }
    // The room material table is generated after GL textures are loaded.
    let (mut r, _, b) = triangle_arena(r, 1);
    r.display.line_mode = 3;
    r.display.volumetric_shadows_on = false;
    assert_ne!(r.call_for(b, "CWTMAGUS.START", &[4]), 0);
    for tick in 0..105 {
        r.run(1);
        if !(621..=660).contains(&r.mem.get(b.frame())) || tick % 4 != 0 {
            continue;
        }
        r.character_bone_frame_all();
        gl::skip(false);
        display_zbuffer_write_on();
        r.display_clear_buffers();
        r.display_look_from(&Camera {
            turn: [11500, 6400],
            turn_add: [0; 2],
            distance: 50.,
            wanted_distance: 50.,
            target: [0., 0., 3.5],
        });
        display_texture_off();
        display_blend_off();
        display_shade_off();
        display_zbuffer_on();
        display_cull_on();
        r.draw_world();
        gl::show::<()>(|_, _| Ok(())).unwrap();
        crate::playtest::drawing::save_picture(out.join(format!("triangle-{tick:03}.bmp")).to_str().unwrap()).unwrap();
        gl::skip(true);
    }
}

fn mirror_copies(r: &TestRoom) -> Vec<Character> {
    let file = r.file("CWTECHO", SDF_FILE_IS_RUN);
    (0..MAX_CHARACTER as u32)
        .map(Character::nth)
        .filter(|&c| r.is_alive(c) && r.object.main_character_script_start[c.number() as usize] == file)
        .collect()
}

fn start_mirror(r: &mut TestRoom, boss: Character) {
    r.mem.set(boss.second_event_timer(), 0);
    assert_ne!(r.call_for(boss, "CWTMAGUS.START", &[4]), 0);
    for _ in 0..120 {
        r.run(1);
        if mirror_copies(r).len() == 2 {
            break;
        }
    }
    assert_eq!(mirror_copies(r).len(), 2);
    assert_eq!(r.mem.get(boss.third_event_timer()), 720, "12 seconds begin on the split frame");
}

#[test]
fn arcanist_mirror_persists_until_real_hit_or_exact_timeout() {
    for count in [1, 2, 4] {
        let (mut r, heroes, boss) = triangle_arena(TestRoom::new(), count);
        let hero = heroes[0];
        let room = r.map.map_current_room as i32;
        let hp = r.mem[boss.hits()];
        let xp = r.mem.get(hero.experience());
        let gold = r.mem.get(hero.money());
        start_mirror(&mut r, boss);
        // Each copy is an ordinary aimable enemy at a matching scale and HP, but
        // only the genuine mage has persistent room/quest identity.
        for c in mirror_copies(&r) {
            assert_eq!(r.mem[c.team()], TEAM_MONSTER);
            assert_eq!(r.mem.get(c.owner()), boss.number());
            assert_eq!(r.mem[c.room_object()], 255);
            assert_eq!(r.mem[c.hits()], hp);
            assert_eq!(r.mem[c.hits_max()], r.mem[boss.hits_max()]);
            assert_eq!(r.mem.get(c.box_size()), r.mem.get(boss.box_size()));
            assert_eq!(r.mem.get(c.flags()) & CHAR_NO_COLLISION, 0);
            assert_eq!(r.mem.get(c.invincible_timer()), 0);
            assert_eq!(r.mem.get(c.no_collision_timer()), 0);
            assert_eq!(r.mem.get(c.experience_given()), 0);
            // Approach this image, facing it; acquisition must not prefer the true mage.
            let [x, y] = r.place(c);
            let d = x.hypot(y);
            place(&mut r, hero, x - x / d * 4.0, y - y / d * 4.0);
            r.script.current_object_data = hero.ptr();
            assert_eq!(
                r.acquire_target(ACQUIRE_SEE_ENEMY | ACQUIRE_SEE_BEHIND | ACQUIRE_STANDING_ONLY, NULL, 6.0),
                c.number()
            );
            r.damage_character(c.number(), 0, 200, 200, TEAM_GOOD);
            assert_eq!(r.mem[c.hits()], hp);
            assert_eq!(r.mem[c.hits_tapped()], r.mem[boss.hits_tapped()]);
            assert_eq!(r.mem[boss.hits()], hp);
            assert_eq!(mirror_copies(&r).len(), 2);
        }
        assert_eq!(r.mem.get(hero.experience()), xp);
        assert_eq!(r.mem.get(hero.money()), gold);
        assert_eq!(r.call("WTBOSS.ISGUARDED", &[room]), 1);
        r.damage_character(boss.number(), 0, 1, 0, TEAM_GOOD);
        assert_eq!(r.mem[boss.hits()], hp, "resisted damage is not a real hit");
        assert_eq!(mirror_copies(&r).len(), 2);
        // Survive well beyond the original 666 frame, all three still present.
        r.run(300);
        assert_eq!(mirror_copies(&r).len(), 2);
        assert_eq!(r.mem.get(boss.third_event_timer()), 420);
        r.damage_character(boss.number(), 0, 8, 0, TEAM_GOOD);
        assert!(r.mem[boss.hits()] < hp);
        assert!(mirror_copies(&r).is_empty(), "real nonfatal hit ends the phase immediately");
        assert_eq!(r.mem.get(boss.third_event_timer()), 0);
        assert_eq!(r.call("WTBOSS.ISGUARDED", &[room]), 1);

        // Re-enter the attack normally, then verify 719 complete ticks and the
        // expiry boundary, not merely a long-enough wait.
        r.run(180);
        place(&mut r, boss, 0., 0.);
        place(&mut r, hero, 0., 4.);
        r.mem.set(boss.target(), hero.number());
        start_mirror(&mut r, boss);
        r.run(719);
        assert_eq!(mirror_copies(&r).len(), 2);
        assert_eq!(r.mem.get(boss.third_event_timer()), 1);
        r.run(1);
        assert!(mirror_copies(&r).is_empty());
        assert_eq!(r.mem.get(boss.third_event_timer()), 0);
        assert_eq!(r.call("WTBOSS.ISGUARDED", &[room]), 1);
    }
}

#[test]
fn arcanist_challenge_keeps_cast_warning_fixed_and_shortens_downtime() {
    let (mut r, heroes, b) = triangle_arena(TestRoom::new(), 1);
    let h = heroes[0];
    place(&mut r, b, 0., 0.);
    place(&mut r, h, 0., 12.);
    r.mem.set(b.target(), h.number());
    assert_ne!(r.call_for(b, "CWTMAGUS.START", &[2]), 0);
    assert_eq!(r.mem.get(b.second_event_timer()), 120);
    assert_eq!([r.mem.get(b.goto_x()), r.mem.get(b.goto_y())], [0., 12.]);
    // Evade after the warning. The circle does not follow the actor.
    place(&mut r, h, -12., 0.);
    r.run(110);
    assert_eq!(r.mem[h.hits()], 200);
    r.run(15);
    r.mem.set(b.second_event_timer(), 0);
    assert_ne!(r.call_for(b, "CWTMAGUS.START", &[1]), 0);
    assert_eq!(r.mem.get(b.second_event_timer()), 92);
    assert_eq!(r.mem[b.hits_max()], 80);
}

#[test]
fn arcanist_mirror_recasts_without_new_clones_or_resetting_the_timeout() {
    for count in [1, 2, 4] {
        let (mut r, heroes, b) = triangle_arena(TestRoom::new(), count);
        start_mirror(&mut r, b);
        let initial = mirror_copies(&r);
        assert_eq!(initial.len(), 2);
        let hp = r.mem[b.hits()];
        let mut volleys = 0;
        let mut prior = false;
        for _ in 0..340 {
            r.run(1);
            assert_eq!(mirror_copies(&r), initial);
            assert_eq!(r.mem[b.alpha()], 255);
            let bolts = r.particles("PWTBOLT");
            let volley = bolts.len() >= 3;
            if volley && !prior {
                assert_eq!(bolts.iter().filter(|p| r.mem[p.misc(2)] == 0).count(), 1);
                volleys += 1;
            }
            prior = volley;
        }
        assert!(volleys >= 2, "the mirror cannot remain idle for the rest of the search");
        assert_eq!(r.mem.get(b.third_event_timer()), 380);
        assert_eq!(r.mem[b.hits()], hp);
        assert!(heroes.iter().all(|h| r.mem[h.hits()] > 0));
        r.damage_character(b.number(), 0, 8, 0, TEAM_GOOD);
        assert!(mirror_copies(&r).is_empty());
        assert_eq!(r.mem.get(b.third_event_timer()), 0);
    }
}

#[test]
fn arcanist_reposition_stays_vulnerable_and_uses_safe_native_floor() {
    let (mut r, heroes, b) = triangle_arena(TestRoom::new(), 1);
    let h = heroes[0];
    place(&mut r, b, 0., 0.);
    place(&mut r, h, 0., 5.);
    r.mem.set(b.second_event_timer(), 40);
    assert_ne!(r.call_for(b, "CWTMAGUS.REPOSITION", &[h.ptr() as i32, 1]), 0);
    let [x, y] = [r.mem.get(b.goto_x()), r.mem.get(b.goto_y())];
    assert!(x*x+y*y <= 144.01 && x*x+y*y > 4.);
    assert!((x*x+(y-5.)*(y-5.)).sqrt() > 5.);
    assert_eq!(r.mem[b.alpha()], 255);
    assert_eq!(r.mem.get(b.invincible_timer()), 0);
    let hp = r.mem[b.hits()];
    r.damage_character(b.number(), 0, 8, 0, TEAM_GOOD);
    assert!(r.mem[b.hits()] < hp);
}

/// Model-pose proof, not a timed fight: each R0/R1 pose is rendered at the
/// same native angle, lighting, position, and absolute frame. Run only in a
/// disposable project with either the eleven R18 or eleven R19 banks installed.
#[test]
#[ignore = "Explicit native old/new boss pose capture, offscreen device required"]
fn boss_animation_r18_r19_native_matched_poses() {
    use crate::graphics::{camera::Camera, gl};
    let variant=std::env::var("BOSS_CAPTURE_VARIANT").unwrap();
    assert!(matches!(variant.as_str(),"R0"|"R1"));
    let out=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/boss-animation-ab").join(variant);
    std::fs::create_dir_all(&out).unwrap();
    let input=out.join("inputs.txt");
    std::fs::write(&input,"seed 5\n99999 end\n").unwrap();
    crate::playtest::start(input.to_str().unwrap(),out.join("frames.txt").to_str().unwrap()).unwrap();
    let mut r=TestRoom::new();
    r.engine.play_game_active=true;
    assert!(r.display_setup((960,540),false));
    r.display_load_all_textures();
    crate::playtest::stop_recording_for_benchmark();
    r.display.line_mode=3;
    r.display.volumetric_shadows_on=false;
    for (label,script,model,frames,distance,target) in [
        ("gurm-tail","CGURMFR","GURFORE",[397u16,406,416,425],37.,[0.,-3.,5.]),
        ("guardian-fists","CJROOTBS","JROOTBOS",[104u16,109,116,122],28.,[0.,1.,5.]),
        ("brute-hammer","CDWBRUTE","KBRANIM",[160u16,169,180,190],23.,[0.,0.,4.]),
    ] {
        let b=r.spawn(script,[0.,0.],TEAM_MONSTER,0);
        if script=="CJROOTBS" { r.call_for(b,"CJROOTBS.FIGHT",&[]); }
        assert_eq!(r.model_slot_get_ptr(b.base_model().ptr()),r.file(model,SDF_FILE_IS_RDY));
        place(&mut r,b,0.,0.);
        r.mem.set(b.spin(),16384);
        r.mem.set(b.front(),[0.,1.,0.]);
        r.mem.set(b.side(),[1.,0.,0.]);
        r.mem.set(b.up(),[0.,0.,1.]);
        r.mem[b.alpha()]=255;
        let rear=if script=="CGURMFR" {
            let sc=r.file("CGURMHD",SDF_FILE_IS_RUN);
            let parts=(0..MAX_CHARACTER as u32).map(Character::nth).filter(|c|
                r.is_alive(*c)&&r.object.main_character_script_start[c.number() as usize]==sc).collect::<Vec<_>>();
            assert_eq!(parts.len(),1);
            Some(parts[0])
        }else{None};
        for frame in frames {
            r.mem.set(b.frame(),frame);
            for angle in [6500u16,16384] {
                // Bone reconstruction invokes native rear sync; never create a
                // second mesh visualization with a guessed manual offset.
                r.character_bone_frame_all();
                assert_eq!(r.mem.get(b.frame()),frame);
                if let Some(hind)=rear { assert_eq!(r.mem.get(hind.frame()),frame); }
                gl::skip(false);
                display_zbuffer_write_on();
                r.display_clear_buffers();
                r.display_look_from(&Camera{turn:[angle,4200],turn_add:[0;2],
                    distance,wanted_distance:distance,target});
                display_texture_off();display_blend_off();display_shade_off();
                display_zbuffer_on();display_cull_on();
                r.draw_world();
                gl::show::<()>(|_,_|Ok(())).unwrap();
                crate::playtest::drawing::save_picture(out.join(format!("{label}-{frame:03}-{angle:05}.bmp")).to_str().unwrap()).unwrap();
                gl::skip(true);
            }
        }
        if let Some(hind)=rear { r.obj_destroy(hind.ptr()); }
        r.obj_destroy(b.ptr());
    }
}

#[test]
fn tower_campaign_actual_death_retires_only_the_registered_boss_bar() {
    for (arena, script, label, offset, arrival) in [
        ("WIZBOSS0", "CWTSENT", 20, 5, 108),
        ("WIZBOSS1", "CWTMAGUS", 21, 11, 100),
    ] {
        let mut r = TestRoom::new();
        r.call("MAPGEN.SETUP", &[]);
        let first = (0..r.map.num_map_room)
            .find(|&n| r.map_get(n as i32, MAP_ROOM_AREA) == Some(13)).unwrap();
        party(&mut r, 1);
        let number = first + offset;
        r.call("MAPGEN.SETCURRENTROOM", &[(number - 1) as i32]);
        r.call("CDOOR.CHANGEROOM", &[number as i32, 0]);
        assert_eq!(r.map_get(number as i32, MAP_ROOM_SRF), Some(r.file(arena, SDF_FILE_IS_SRF) as i32));
        let run = r.file(script, SDF_FILE_IS_RUN);
        let b = (0..MAX_CHARACTER as u32).map(Character::nth)
            .find(|ch| r.is_alive(*ch) && r.object.main_character_script_start[ch.number() as usize] == run).unwrap();
        ready(&mut r, b, arrival);
        r.encounter_sync();
        let initial = r.encounter_boss_health();
        assert_eq!(initial.len(), 1);
        assert_eq!(initial[0].0, label);
        assert_eq!(initial[0].1.hp, u32::from(r.mem[b.hits()]));
        for _ in 0..250 {
            if r.mem[b.hits()] == 0 { break; }
            r.mem.set(b.invincible_timer(), 0);
            r.damage_character(b.number(), 0, 32000, 0, TEAM_GOOD);
        }
        assert_eq!(r.mem[b.hits()], 0);
        r.encounter_sync();
        assert!(r.encounter_boss_health().is_empty());
        r.run(130);
        assert!(!r.is_alive(b), "actual death animation completes");
        assert!(r.encounter_boss_health().is_empty());
        assert_eq!(r.call("WTBOSS.ISGUARDED", &[number as i32]), 0);
    }
}
