// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.
//! Approved Cellar art and native encounter regression, without game windows.
use crate::world::test_room::TestRoom;
use crate::prelude::*;

const BOSSES: [(&str, &str, &str, u32, u32); 2] =
    [("CKRATK", "K3KING", "CELLRBS0", 20, 6), ("CKGRAVE", "K3GRAV", "CELLRBS1", 26, 7)];
fn party(r: &mut TestRoom, n: u32) -> Vec<Character> {
    let heroes: Vec<_> = (0..n).map(|i| r.spawn_player([22. + i as f32 * 2., 18.], 0)).collect();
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
    r.mem.set(h.floor_z(), z);
    r.mem.set_floats(h.velocity_x().ptr(), &[0.; 3]);
    r.mem.set(h.invincible_timer(), 0);
}
fn ready(r: &mut TestRoom, b: Character) {
    for _ in 0..75 {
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
fn model(r: &TestRoom, h: Character, slot: u32) -> Ptr {
    r.model_slot_get_ptr(h.model(slot).ptr())
}
#[test]
fn cellar_boss_entry_and_scaled_hp() {
    for count in [1, 2, 4] {
        for (script, name, _, hp, extra) in BOSSES {
            let mut r = TestRoom::new();
            let heroes = party(&mut r, count);
            let b = r.spawn(script, [0., 0.], TEAM_MONSTER, 0);
            assert_eq!(r.mem[b.hits_max()] as u32, hp + extra * (count - 1));
            assert_eq!(model(&r, b, 0), r.file(name, SDF_FILE_IS_RDY));
            assert_eq!(r.mem.get(b.experience_given()), 0);
            assert_eq!(r.mem[b.keys()], 0);
            ready(&mut r, b);
            assert!(heroes.iter().all(|h| r.mem[h.hits()] == 200));
        }
    }
}
#[test]
fn cellar_boss_contact_on_artist_frames() {
    for (kind, (script, _, _, _, _)) in BOSSES.into_iter().enumerate() {
        let mut r = TestRoom::new();
        let heroes = party(&mut r, 2);
        let b = r.spawn(script, [0., 0.], TEAM_MONSTER, 0);
        ready(&mut r, b);
        let hits = if kind == 0 { [302, 353, 405] } else { [303, 347, 404] };
        let points =
            if kind == 0 { [[0.1, 3.63], [0., 3.5], [-1.2, 2.6]] } else { [[-2.1, 3.48], [0., 4.], [-1.68, 2.0]] };
        for attack in 1..=3 {
            place(&mut r, b, 0., 0.);
            r.mem.set(b.spin(), 16384);
            r.character_bone_frame_all();
            place(&mut r, heroes[0], points[attack - 1][0], points[attack - 1][1]);
            place(&mut r, heroes[1], -10., 10.);
            r.mem[heroes[0].hits()] = 200;
            r.mem[heroes[1].hits()] = 200;
            r.mem.set(b.second_event_timer(), 0);
            assert_eq!(r.call_for(b, &format!("{script}.START"), &[attack as i32]), 1);
            let mut damaged = vec![];
            for _ in 0..100 {
                let f = r.mem.get(b.frame());
                let hp = r.mem[heroes[0].hits()];
                r.run(1);
                if r.mem[heroes[0].hits()] < hp {
                    damaged.push(f);
                }
            }
            eprintln!("{script} attack{attack}: {damaged:?}");
            assert_eq!(damaged, vec![hits[attack - 1]]);
            assert_eq!(r.mem[heroes[1].hits()], 200);
        }
    }
}
#[test]
fn cellar_boss_ai_and_stagger_cancel() {
    for (script, _, _, _, _) in BOSSES {
        let mut r = TestRoom::new();
        let h = party(&mut r, 1)[0];
        let b = r.spawn(script, [0., 0.], TEAM_MONSTER, 0);
        ready(&mut r, b);
        place(&mut r, h, 0., 4.);
        r.mem.set(b.ai_timer(), 1);
        r.run(20);
        assert!(
            matches!(r.mem[b.action()], ACTION_BASH_LEFT | ACTION_SLASH_RIGHT | ACTION_THRUST_LEFT),
            "{script} AI action {}",
            r.mem[b.action()]
        );
        r.mem.set(b.ai_timer(), 65535);
        r.mem.set(b.invincible_timer(), 0);
        r.damage_character(b.number(), 0, 1, 0, TEAM_GOOD);
        r.run(100);
        assert_eq!(r.mem[h.hits()], 200, "stagger canceled the attack");
    }
}
fn enter(r: &mut TestRoom, room_name: &str) -> (i32, i32) {
    r.call("MAPGEN.SETUP", &[]);
    let f = r.file(room_name, SDF_FILE_IS_SRF);
    let room = (0..r.map.num_map_room as i32).find(|&i| r.map_get(i, MAP_ROOM_SRF) == Some(f as i32)).unwrap();
    let map = MAP_ROOM_DATA + room as u32 * 40;
    let from = (0..5).map(|i| r.mem.u16(map + 14 + i * 2) as i32).find(|&i| i < r.map.num_map_room as i32).unwrap();
    r.call("MAPGEN.SETCURRENTROOM", &[from]);
    r.call("CDOOR.CHANGEROOM", &[room, 0]);
    assert_eq!(r.map_get(0, MAP_ROOM_CURRENT), Some(room));
    (room, from)
}
fn actors(r: &TestRoom, script: &str) -> Vec<Character> {
    let file = r.file(script, SDF_FILE_IS_RUN);
    (0..MAX_CHARACTER as u32)
        .filter(|&i| {
            r.object.main_character_on[i as usize] != 0 && r.object.main_character_script_start[i as usize] == file
        })
        .map(Character::nth)
        .collect()
}
fn clear_horde(r: &mut TestRoom, h: Character, boss: &str) {
    // Trigger genuine spawn traps from their native ten-foot detection radius, avoiding door colliders.
    // Walking into a retreat door would leave the encounter rather than test its horde.
    let encounter = r.map.map_current_room;
    // The native transition gives all local heroes the door arrival position. In co-op,
    // move the idle test characters inward before the arrival collision grace expires.
    // Otherwise an idle hero can bump the retreat door while hero zero triggers traps.
    let doors = actors(r, "CDOOR");
    let mut positions = Vec::<[f32; 2]>::new();
    for i in 0..4 {
        let index = r.mem.u16(LOCAL_PLAYER_CHARACTER + i * 2);
        if index >= MAX_CHARACTER || index == h.number() {
            continue;
        }
        let ally = Character::nth(index as u32);
        if !r.is_alive(ally) {
            continue;
        }
        let at = (-5..=5)
            .flat_map(|ix| (-5..=5).map(move |iy| [ix as f32 * 3., iy as f32 * 3.]))
            .find(|&[x, y]| {
                let z = r.room_heightmap_height(r.common.roombuffer, x, y);
                z.abs() < 79.
                    && doors.iter().all(|&d| {
                        let [dx, dy] = r.place(d);
                        (x - dx).hypot(y - dy) > 8.
                    })
                    && positions.iter().all(|&[px, py]| (x - px).hypot(y - py) > 2.5)
            })
            .expect("co-op hero has a native safe interior position");
        place(r, ally, at[0], at[1]);
        positions.push(at);
    }
    for _ in 0..12 {
        let traps = r.particles("PTRAP");
        for p in traps {
            if !r.particles("PTRAP").contains(&p) || matches!(r.mem[p.misc(7)], 1 | 2 | 6) {
                continue;
            }
            let xy = r.mem.floats::<3>(p.ptr());
            let doors = actors(r, "CDOOR");
            let at = [0., 2., 4., 6., 8.]
                .into_iter()
                .flat_map(|radius| {
                    (0..16).map(move |k| {
                        let angle = k as f32 * std::f32::consts::TAU / 16.;
                        [xy[0] + radius * angle.cos(), xy[1] + radius * angle.sin()]
                    })
                })
                .find(|&[x, y]| {
                    let z = r.room_heightmap_height(r.common.roombuffer, x, y);
                    z.abs() < 79.
                        && doors.iter().all(|&d| {
                            let [dx, dy] = r.place(d);
                            (x - dx).hypot(y - dy) > 5.
                        })
                })
                .expect("spawn-trap trigger has a valid floor point away from doors");
            place(r, h, at[0], at[1]);
            r.run(40);
            assert_eq!(r.map.map_current_room, encounter, "trap fixture unexpectedly left room");
            assert!(r.is_alive(h) && r.mem[h.hits()] > 0);
        }
        for i in 0..MAX_CHARACTER as u32 {
            let a = Character::nth(i);
            if r.object.main_character_on[i as usize] != 0
                && r.mem[a.team()] == TEAM_MONSTER
                && r.mem[a.hits()] > 0
                && r.object.main_character_script_start[i as usize] != r.file(boss, SDF_FILE_IS_RUN)
            {
                r.mem.set(a.invincible_timer(), 0);
                r.damage_character(a.number(), 0, 1000, 0, TEAM_GOOD);
            }
        }
        r.run(100);
        assert_eq!(r.map.map_current_room, encounter, "horde fixture unexpectedly left room");
        assert!(r.is_alive(h) && r.mem[h.hits()] > 0);
        if !actors(r, boss).is_empty() {
            return;
        }
    }
    let room = r.map.map_current_room as i32;
    let rot = r.map_get(room, MAP_ROOM_ROTATION).unwrap();
    let angle = rot as f32 * std::f32::consts::TAU / 65536.;
    for n in 0..25 {
        let lx = 6. + (n % 5 - 2) as f32 * 3.;
        let ly = 17. + (n / 5 - 2) as f32 * 3.;
        let x = lx * angle.cos() - ly * angle.sin();
        let y = lx * angle.sin() + ly * angle.cos();
        let z = r.room_heightmap_height(r.common.roombuffer, x, y);
        let safe = r.call(
            "CELLBOSS.SAFEPLACE",
            &[x.to_bits() as i32, y.to_bits() as i32, (-2.61_f32).to_bits() as i32, 1.8_f32.to_bits() as i32],
        );
        let clear = r.call(
            "CELLBOSS.CLEARPLACE",
            &[x.to_bits() as i32, y.to_bits() as i32, z.to_bits() as i32, 3.8_f32.to_bits() as i32],
        );
        eprintln!("court {n} {x:.2} {y:.2} floor {z:.2} safe {safe} clear {clear}");
    }
    eprintln!("controller={} rotation={rot} hero={:?}", r.particles("PCELBOSS").len(), r.place(h));
    eprintln!(
        "remaining enemies {} traps {} guard {} clear {}",
        r.call("CELLBOSS.BOSSALIVE", &[]),
        r.particles("PTRAP").len(),
        r.call("CELLBOSS.GUARDED", &[r.map.map_current_room as i32]),
        r.call("CELLBOSS.HORDECLEAR", &[])
    );
}
#[test]
fn cellar_testgame_selects_the_two_original_horde_rooms() {
    let mut r = TestRoom::new();
    r.call("MAPGEN.SETUP", &[]);
    // Isolated Cellar uses 21-22. Integrating after Tower requires remapping to 33-34.
    for (scenario, name) in [(33, "CELLRBS0"), (34, "CELLRBS1")] {
        let room = r.call("WTEST.PICKROOM", &[scenario]);
        assert!((0..r.map.num_map_room as i32).contains(&room));
        assert_eq!(r.map_get(room, MAP_ROOM_SRF), Some(r.file(name, SDF_FILE_IS_SRF) as i32));
        assert_eq!(r.call("WTEST.ISFITTING", &[room, scenario]), 1);
    }
    for (scenario, name) in [(18, "DESBOSS0"), (19, "DESBOSS1")] {
        let room = r.call("WTEST.PICKROOM", &[scenario]);
        assert_eq!(r.map_get(room, MAP_ROOM_SRF), Some(r.file(name, SDF_FILE_IS_SRF) as i32));
    }
}

#[test]
fn cellar_real_horde_boss_reward_gates_reentry() {
    for count in [1, 2, 4] {
        for (script, _, room_name, hp, extra) in BOSSES {
            let mut r = TestRoom::new();
            let heroes = party(&mut r, count);
            let h = heroes[0];
            let (room, from) = enter(&mut r, room_name);
            eprintln!("native horde {room_name}, players {count}, current={room}, from={from}");
            assert_eq!(r.call("CELLBOSS.GUARDED", &[room]), 1);
            assert!(actors(&r, script).is_empty());
            let map = MAP_ROOM_DATA + room as u32 * 40;
            let exits: Vec<_> = (0..5)
                .map(|i| r.mem.u16(map + 14 + i * 2) as i32)
                .filter(|&i| i > room && i < r.map.num_map_room as i32)
                .collect();
            for exit in exits {
                assert_eq!(r.call("CDOOR.CHANGEROOM", &[exit, 0]), 0, "forward gate stays closed");
                assert_eq!(r.map_get(0, MAP_ROOM_CURRENT), Some(room));
            }
            let chests = actors(&r, "CCHEST");
            let reward = *chests.iter().find(|&&a| r.mem[a.equip_colors(0)] >> 6 == 3).expect("native reward chest");
            r.mem[h.keys()] = 10;
            r.mem.set(h.ai_timer(), 0);
            assert_eq!(r.call_for(reward, "CCHEST.UNLOCKEFFECT", &[reward.ptr() as i32, h.ptr() as i32, 0]), 0);
            assert_eq!(r.mem[h.keys()], 10);
            assert_eq!(r.mem[reward.equip_colors(0)] >> 6, 3);
            clear_horde(&mut r, h, script);
            let boss = actors(&r, script);
            assert_eq!(boss.len(), 1, "{room_name} boss after original horde");
            let b = boss[0];
            assert_eq!(r.mem[b.hits_max()] as u32, hp + extra * (count - 1));
            ready(&mut r, b);
            r.mem.set(b.invincible_timer(), 0);
            r.damage_character(b.number(), 0, 1000, 0, TEAM_GOOD);
            r.run(30);
            assert_eq!(r.call("CELLBOSS.GUARDED", &[room]), 1, "reward stays locked during collapse");
            r.run(60);
            assert_eq!(r.call("CELLBOSS.GUARDED", &[room]), 0);
            assert!(actors(&r, script).is_empty());
            r.run(50);
            r.mem.set(h.ai_timer(), 0);
            assert_eq!(
                r.call_for(reward, "CCHEST.UNLOCKEFFECT", &[reward.ptr() as i32, h.ptr() as i32, 0]),
                1,
                "native reward unlocked"
            );
            assert_ne!(r.mem[reward.equip_colors(0)] >> 6, 3);
            assert_eq!(r.call("CDOOR.CHANGEROOM", &[from, 1]), 1);
            assert_eq!(r.call("CDOOR.CHANGEROOM", &[room, 0]), 1);
            r.run(100);
            assert!(actors(&r, script).is_empty());
            assert_eq!(r.call("CELLBOSS.GUARDED", &[room]), 0);
            assert!(
                actors(&r, "CCHEST").iter().all(|&a| r.mem[a.equip_colors(0)] >> 6 != 3),
                "cannot farm native reward"
            );
        }
    }
}

const AUDIO: [(i32, i32, &str, u8, u32); 24] = [
    (1, 1, "CKRKEENT", 170, 22050),
    (1, 2, "CKRKST01", 105, 5513),
    (1, 3, "CKRKST02", 105, 5513),
    (1, 4, "CKRKBWND", 140, 8820),
    (1, 5, "CKRKBIT", 175, 6615),
    (1, 6, "CKRKTWND", 140, 8820),
    (1, 7, "CKRKTAIL", 185, 8820),
    (1, 8, "CKRKLEAP", 145, 8820),
    (1, 9, "CKRKLAND", 185, 8820),
    (1, 10, "CKRKHURT", 140, 6615),
    (1, 11, "CKRKSTUN", 140, 6615),
    (1, 12, "CKRKDEAD", 180, 26460),
    (2, 1, "CKGRENTR", 170, 26460),
    (2, 2, "CKGRST01", 105, 5513),
    (2, 3, "CKGRST02", 105, 5513),
    (2, 4, "CKGRDWND", 140, 8820),
    (2, 5, "CKGRSPAD", 185, 11025),
    (2, 6, "CKGRSWND", 140, 8820),
    (2, 7, "CKGRSWEP", 185, 8820),
    (2, 8, "CKGRSHWN", 140, 8820),
    (2, 9, "CKGRSHIT", 185, 8820),
    (2, 10, "CKGRHURT", 140, 6615),
    (2, 11, "CKGRSTUN", 140, 6615),
    (2, 12, "CKGRDEAD", 180, 26460),
];
fn cues(r: &TestRoom, kind: i32) -> Vec<(i32, Ptr)> {
    AUDIO.iter().filter(|c| c.0 == kind).map(|&(_, id, name, _, _)| (id, r.file(name, SDF_FILE_IS_RAW))).collect()
}
fn take_cues(r: &mut TestRoom, files: &[(i32, Ptr)]) -> Vec<i32> {
    let heard = r
        .sound
        .take_test_played()
        .iter()
        .filter_map(|p| files.iter().find(|(_, f)| f == p).map(|(id, _)| *id))
        .collect();
    r.sound.stop_sounds();
    heard
}
fn cue_timeline(r: &mut TestRoom, b: Character, files: &[(i32, Ptr)], ticks: u32) -> Vec<(u16, i32)> {
    let mut heard = vec![];
    for _ in 0..ticks {
        let f = r.mem.get(b.frame());
        r.run(1);
        heard.extend(take_cues(r, files).into_iter().map(|id| (f, id)));
    }
    heard
}
#[test]
fn cellar_audio_all_native_raw_and_gain() {
    let mut r = TestRoom::new();
    let b = r.spawn("CKRATK", [0., 0.], TEAM_MONSTER, 0);
    for (kind, id, name, volume, granule) in AUDIO {
        let file = r.file(name, SDF_FILE_IS_RAW);
        let samples = r.mem.u32(file);
        assert!(samples.abs_diff(granule) <= 512, "{name} granule {samples}/{granule}");
        let peak = r
            .mem
            .slice(file + 4, samples * 2)
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&x| i16::from_le_bytes(x).unsigned_abs())
            .max()
            .unwrap();
        assert!((100..23594).contains(&peak));
        r.sound.take_test_played();
        r.sound.stop_sounds();
        let _ = crate::sound::trace_test_effects(true);
        assert_eq!(r.call_for(b, "CELLSFX.PLAY", &[kind, id]), 1);
        let effects = crate::sound::trace_test_effects(false);
        assert_eq!(effects, [(b.ptr(), file, 256, ((u16::from(volume) * 255) >> 8) as u8)]);
        assert_eq!(r.sound.take_test_played(), [file]);
    }
}
#[test]
fn cellar_audio_timeline_native() {
    for (i, (script, _, _, _, _)) in BOSSES.into_iter().enumerate() {
        let mut r = TestRoom::new();
        let h = party(&mut r, 1)[0];
        // Keep the player out of the 30-foot AI acquisition radius during the entrance.
        // This tests the isolated entrance and then the separately initiated walk.
        place(&mut r, h, 45., 45.);
        let b = r.spawn(script, [0., 0.], TEAM_MONSTER, 0);
        let files = cues(&r, (i + 1) as i32);
        assert_eq!(take_cues(&mut r, &files), [1]);
        ready(&mut r, b);
        let ending = take_cues(&mut r, &files);
        eprintln!("{script} entry end cues {ending:?} frame{} action{}", r.mem.get(b.frame()), r.mem[b.action()]);
        assert!(ending.is_empty());
        r.mem.set(b.goto(), [0., 10.]);
        let heard = cue_timeline(&mut r, b, &files, 80);
        eprintln!("{script} footsteps {heard:?}");
        assert!(heard.iter().any(|&(_, cue)| cue == 2));
        assert!(heard.iter().any(|&(_, cue)| cue == 3));
        let expected = if i == 0 { [(290, 302), (338, 353), (389, 405)] } else { [(290, 303), (338, 347), (391, 404)] };
        for (j, (windup, impact)) in expected.into_iter().enumerate() {
            place(&mut r, b, 0., 0.);
            r.mem.set(b.spin(), 16384);
            r.character_bone_frame_all();
            place(&mut r, h, 0., 3.9);
            r.mem[h.hits()] = 200;
            r.mem.set(b.second_event_timer(), 0);
            let _ = take_cues(&mut r, &files);
            assert_eq!(r.call_for(b, &format!("{script}.START"), &[(j + 1) as i32]), 1);
            let heard = cue_timeline(&mut r, b, &files, 100);
            assert_eq!(heard, [(windup, (j * 2 + 4) as i32), (impact, (j * 2 + 5) as i32)], "{script} attack timing");
        }
        r.mem.set(b.invincible_timer(), 0);
        r.mem.set(b.damage_timer(), 0);
        r.damage_character(b.number(), 0, 1, 0, TEAM_GOOD);
        let heard = cue_timeline(&mut r, b, &files, 50);
        eprintln!("{script} hurt {heard:?}");
        assert_eq!(heard.iter().filter(|(_, id)| *id == 10).count(), 1);
        r.mem.set(b.second_event_timer(), 0);
        r.mem.set(b.invincible_timer(), 0);
        assert_eq!(r.call_for(b, &format!("{script}.START"), &[2]), 1);
        r.run(10);
        let _ = take_cues(&mut r, &files);
        r.damage_character(b.number(), 0, 1, 0, TEAM_GOOD);
        let heard = cue_timeline(&mut r, b, &files, 110);
        eprintln!("{script} stagger {heard:?}");
        assert_eq!(heard.iter().filter(|(_, id)| *id == 11).count(), 1);
        assert!(heard.iter().all(|(_, id)| *id != 7));
        r.mem.set(b.invincible_timer(), 0);
        r.damage_character(b.number(), 0, 1000, 0, TEAM_GOOD);
        let heard = cue_timeline(&mut r, b, &files, 70);
        assert_eq!(heard, [(477, 12)]);
        assert!(!r.is_alive(b));
    }
}
