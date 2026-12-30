// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Native script and animation integration of the seven Wizard Tower enemies.
use super::test_room::TestRoom;
use crate::prelude::*;

const MOBS: [(&str, &str, u8, u8); 7] = [
    ("CWTFOLIO", "Runaway Grimoire", 25, 37),
    ("CWTINK", "Inkling", 23, 32),
    ("CWTNOVIC", "Arcane Apprentice", 34, 43),
    ("CWTPLATE", "Animated Armor", 43, 49),
    ("CWTSTRIX", "Astral Owl", 25, 37),
    ("CWTLECT", "Cursed Lectern", 35, 44),
    ("CWTLUMEN", "Arcane Wisp", 20, 34),
];

#[test]
fn tower_mobs_spawn_and_scale() {
    let mut room = TestRoom::new();
    for players in [1, 2, 3, 4] {
        for (script, name, hp, xp) in MOBS {
            room.obj_setup();
            room.input.player_device_type.fill(0);
            for device in room.input.player_device_type.iter_mut().take(players) {
                *device = PLAYER_DEVICE_KEYBOARD;
            }
            let mob = room.creature(script, [0.0, 0.0]);
            let expected = (hp as usize * (75 + players * 25) + 50) / 100;
            assert_eq!(room.mem[mob.hits_max()] as usize, expected, "{script}: {players}");
            assert_eq!(room.mem[mob.hits()], expected as u8);
            assert!(room.name(mob).contains(name), "{script} actual name: {}", room.name(mob));
            assert_eq!(room.mem.get(mob.experience_given()), xp as u16);
        }
    }
}

#[test]
fn tower_mobs_real_attacks_and_deaths() {
    let mut room = TestRoom::new();
    for (script, _, _, _) in MOBS {
        room.obj_setup();
        let victim = room.victim([0.0, 4.0]);
        let mob = room.creature(script, [0.0, 0.0]);
        let hit = room.frames_until(600, |r| r.hits_lost(victim) > 0);
        println!(
            "{script} {hit:?}, action={}, frame={}, place={:?}, target={}",
            room.mem[mob.action()],
            room.mem.get(mob.frame()),
            room.place(mob),
            room.mem.get(mob.target())
        );
        assert!(hit.is_some(), "{script} never hit");
        assert!((1..=8).contains(&room.hits_lost(victim)), "{script} damage");
        room.hurt(mob, victim, 250);
        room.run(100);
        assert!(!room.is_alive(mob), "{script} death");
    }
}

#[test]
fn tower_mobs_proximity_and_lectern_disguise() {
    let mut room = TestRoom::new();
    for (script, _, _, _) in MOBS {
        room.obj_setup();
        let victim = room.victim([0.0, 55.0]);
        let mob = room.creature(script, [0.0, 0.0]);
        room.run(50);
        assert_eq!(room.hits_lost(victim), 0);
        assert_eq!(room.mem.get(mob.target()), u16::MAX, "{script}: aggro at distance");
        if script == "CWTLECT" {
            assert!(room.place(mob).iter().all(|v| v.abs() < 0.1));
            assert_eq!(room.mem[mob.action()], ACTION_SPECIAL_0 as u8);
            room.mem.set(victim.y(), 4.0);
            room.mem.set(victim.goto_y(), 4.0);
            assert!(room.frames_until(120, |r| r.mem[mob.action()] == ACTION_SPECIAL_1 as u8).is_some());
        }
    }
}

#[test]
#[ignore = "native offscreen captures of the integrated authored motion"]
fn tower_mobs_native_capture() {
    use crate::graphics::{camera::Camera, gl};
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("tower-mobs-native");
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
    let cap = |room: &mut TestRoom, mob: Character, label: &str, turn: u16| {
        room.character_bone_frame_all();
        gl::skip(false);
        let pos = room.place(mob);
        let cam = Camera {
            turn: [turn, 4300],
            turn_add: [0; 2],
            distance: 16.0,
            wanted_distance: 16.0,
            target: [pos[0], pos[1], 2.4],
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
        if label.starts_with("CWTFOLIO") || label.starts_with("CWTSTRIX") {
            let frame = room.mem.get(mob.frame());
            let file = room.model_slot_get_ptr(mob.base_model().ptr());
            let model = room.rdy_frame(file, frame, 0);
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            for i in 0..model.num_vertex {
                let xyz: [f32; 3] = room.mem.floats(model.vertex_data + i as u32 * 64);
                assert!(xyz.iter().all(|c| c.is_finite()), "{label} nonfinite vertex");
                for axis in 0..3 {
                    min[axis] = min[axis].min(xyz[axis]);
                    max[axis] = max[axis].max(xyz[axis]);
                }
            }
            println!(
                "VIS,{label},frame={frame},action={},z={},bounds={min:?}..{max:?}",
                room.mem[mob.action()],
                room.mem.get(mob.z())
            );
        }
        gl::show::<()>(|_, _| Ok(())).unwrap();
        crate::playtest::drawing::save_picture(output.join(format!("{label}.bmp")).to_str().unwrap()).unwrap();
        gl::skip(true);
    };
    for (script, _, _, _) in MOBS {
        room.obj_setup();
        let mob = room.creature(script, [0.0, 0.0]);
        room.mem.set(mob.ai_timer(), 30_000);
        room.run(1);
        cap(&mut room, mob, &format!("{script}-idle"), 8000);
        if script == "CWTFOLIO" {
            for t in 0..5 {
                room.run(12);
                for turn in [0, 8000, 16384, 32768] {
                    cap(&mut room, mob, &format!("{script}-idle-{t}-{turn}"), turn);
                }
            }
            room.run(12);
            assert_eq!(room.mem.get(mob.frame()), 1);
            cap(&mut room, mob, &format!("{script}-idle-loop-frame1"), 8000);
        }
        let victim = room.victim([0.0, 4.0]);
        room.mem.set(mob.ai_timer(), 1);
        let hit = room.frames_until(600, |r| r.hits_lost(victim) > 0);
        assert!(hit.is_some(), "{script}");
        cap(&mut room, mob, &format!("{script}-attack"), 8000);
        if script == "CWTSTRIX" {
            let seen = room.frames_until(180, |r| r.mem[mob.action()] == ACTION_SPECIAL_0 as u8);
            assert!(seen.is_some(), "Owl lands after dive");
            room.run(8);
            assert!(room.mem.get(mob.z()) - room.mem.get(mob.floor_z()) < 0.15, "grounded owl cannot hover");
            cap(&mut room, mob, &format!("{script}-landed"), 8000);
        }
        room.hurt(mob, victim, 250);
        room.run(15);
        cap(&mut room, mob, &format!("{script}-defeat"), 8000);
    }
}

#[test]
fn tower_mobs_native_reward_comparison() {
    let mut room = TestRoom::new();
    let mut original = Vec::new();
    let mut tower = Vec::new();
    for (script, variant) in [
        ("CBAT", 2),
        ("CBAT", 3),
        ("CCARRION", 1),
        ("CCARRION", 2),
        ("CCARRION", 3),
        ("CDRAGON", 0),
        ("CDRAGON", 3),
        ("CEYEBAT", 0),
        ("CEYEBAT", 1),
        ("CEYEBAT", 2),
        ("CEYEBAT", 3),
        ("CGREMF", 3),
        ("CGRUBBUG", 2),
        ("CGRUBMUM", 2),
        ("CLIZZER", 3),
        ("CLUMPKIN", 2),
        ("CLUMPKIN", 3),
        ("CLURKER", 1),
        ("CLURKER", 3),
        ("COGRE", 0),
        ("COGRE", 1),
        ("CPORC", 1),
        ("CPORC", 2),
        ("CPORC", 3),
        ("CROACHIE", 3),
        ("CSKULTON", 1),
        ("CSKULTON", 2),
        ("CSKULTON", 3),
        ("CSLIME", 3),
        ("CSLIMETT", 3),
        ("CTRANCH", 2),
        ("CTRANCH", 3),
        ("CWARLOCK", 0),
        ("CWARLOCK", 1),
        ("CWARLOCK", 2),
        ("CWHELP", 1),
        ("CWRAITHE", 3),
        ("CWUFF", 1),
        ("CWUFF", 2),
        ("CWUFF", 3),
        ("CZOMBI", 2),
        ("CZOMBI", 3),
    ] {
        room.obj_setup();
        let victim = room.victim([0.0, 4.0]);
        let mob = room.spawn(script, [0.0, 0.0], TEAM_MONSTER, if variant == 3 { 207 } else { variant << 6 });
        let hp = room.mem[mob.hits_max()];
        let xp = room.mem.get(mob.experience_given());
        let gold = room.mem.get(mob.money());
        let edge = room.mem[mob.defense(0)];
        let bash = room.mem[mob.defense(1)];
        let fire = room.mem[mob.defense(3)];
        let hit = room.frames_until(480, |r| r.hits_lost(victim) > 0);
        let damage = if hit.is_some() { room.hits_lost(victim) } else { 0 };
        println!("LEGACY,{script},{variant},{hp},{xp},{gold},{edge},{bash},{fire},{damage}");
        original.push((hp, xp, gold));
    }
    for (script, _, _, _) in MOBS {
        room.obj_setup();
        let victim = room.victim([0.0, 4.0]);
        let mob = room.creature(script, [0.0, 0.0]);
        let hp = room.mem[mob.hits_max()];
        let xp = room.mem.get(mob.experience_given());
        let gold = room.mem.get(mob.money());
        let edge = room.mem[mob.defense(0)];
        let bash = room.mem[mob.defense(1)];
        let fire = room.mem[mob.defense(3)];
        let hit = room.frames_until(480, |r| r.hits_lost(victim) > 0);
        let damage = if hit.is_some() { room.hits_lost(victim) } else { 0 };
        println!("TOWER,{script},0,{hp},{xp},{gold},{edge},{bash},{fire},{damage}");
        tower.push((hp, xp, gold));
    }
    let average = |rows: &[(u8, u16, u16)]| {
        let n = rows.len() as f32;
        (
            rows.iter().map(|a| a.0 as f32).sum::<f32>() / n,
            rows.iter().map(|a| a.1 as f32).sum::<f32>() / n,
            rows.iter().map(|a| a.2 as f32).sum::<f32>() / n,
        )
    };
    println!("Legacy mean {:?}, Tower mean {:?}", average(&original), average(&tower));
    assert!(tower.iter().all(|a| a.0 > 0 && a.1 > 0));
}

#[test]
fn tower_mobs_native_audio() {
    let mut room = TestRoom::new();
    let groups = [("WFOC", 4), ("WINK", 4), ("WNOV", 5), ("WPLA", 5), ("WOWL", 5), ("WLEC", 4), ("WWIS", 4)];
    for (kind, (prefix, count)) in groups.into_iter().enumerate() {
        room.obj_setup();
        let victim = room.victim([0.0, 4.0]);
        let mob = room.creature(MOBS[kind].0, [0.0, 0.0]);
        for cue in 0..count {
            let sound = room.file(&format!("{prefix}{cue}"), SDF_FILE_IS_RAW);
            let samples = room.mem.u32(sound);
            assert!((5000..=25000).contains(&samples), "{prefix}{cue}: {samples}");
            let peak = (0..samples).map(|i| room.mem.i16(sound + 4 + i * 2).unsigned_abs()).max().unwrap();
            assert!(peak > 100 && peak < 32767, "{prefix}{cue} {peak}");
            room.sound.stop_sounds();
            room.sound.take_test_played();
            room.call_for(mob, "WTMOBS.CUE", &[kind as i32, cue]);
            assert_eq!(room.sound.take_test_played().iter().filter(|&&file| file == sound).count(), 1);
        }
        let attack = room.file(&format!("{prefix}1"), SDF_FILE_IS_RAW);
        room.sound.stop_sounds();
        room.sound.take_test_played();
        let mut heard = 0;
        for _ in 0..250 {
            room.run(1);
            heard += room.sound.take_test_played().iter().filter(|&&file| file == attack).count();
            room.sound.stop_sounds();
            if room.hits_lost(victim) > 0 {
                break;
            }
        }
        assert_eq!(heard, 1, "{prefix} one attack cue per strike");
        let death = room.file(&format!("{prefix}3"), SDF_FILE_IS_RAW);
        room.hurt(mob, victim, 250);
        let mut heard = room.sound.take_test_played().iter().filter(|&&file| file == death).count();
        room.sound.stop_sounds();
        for _ in 0..100 {
            room.run(1);
            heard += room.sound.take_test_played().iter().filter(|&&file| file == death).count();
            room.sound.stop_sounds();
        }
        assert_eq!(heard, 1, "{prefix} one death cue");
    }
}

fn tower_city_test_room() -> TestRoom {
    let mut room = TestRoom::new();
    let srf = room.file("WIZCITY0", SDF_FILE_IS_SRF);
    let wall = room.file("WALLSET0", SDF_FILE_IS_DDD);
    room.map_enter_room(srf, wall, -1);
    room.obj_setup();
    room
}

fn grounded(room: &mut TestRoom, character: Character) {
    let [x, y] = room.place(character);
    let height = room.room_heightmap_height(room.common.roombuffer, x, y);
    room.mem.set(character.z(), height);
    room.mem.set(character.floor_z(), height);
}

#[test]
fn tower_idle_patrol_recovers_deadzone_in_real_ring_room() {
    let mut room=TestRoom::new();
    let lab=room.file("WIZLAB00",SDF_FILE_IS_SRF);
    let walls=room.file("WALLSET0",SDF_FILE_IS_DDD);
    room.map_enter_room(lab,walls,-1);
    for (script,_,_,_) in MOBS {
        if script=="CWTLECT"{continue;} // disguised prop has its own wake test
        room.obj_setup();
        let mob=room.creature(script,[31.0,0.16796875]);
        grounded(&mut room,mob);
        let start=room.place(mob);
        let mut previous=start;
        let mut length=0.0f32;
        let mut far=0.0f32;
        room.mem.set(mob.goto_x(),start[X]);
        room.mem.set(mob.goto_y(),start[Y]+1.1);
        room.mem.set(mob.ai_timer(),1);
        for _ in 0..200 {
            room.run(1);
            let at=room.place(mob);
            length+=(at[X]-previous[X]).hypot(at[Y]-previous[Y]);
            far=far.max((at[X]-start[X]).hypot(at[Y]-start[Y]));
            previous=at;
            let floor=room.room_heightmap_height(room.common.roombuffer,at[X],at[Y]);
            assert!(floor>-60.0 && floor<75.0 && room.is_alive(mob),"{script} left native path");
        }
        assert_eq!(room.mem.get(mob.target()),u16::MAX,"{script} idle target");
        println!("{script}: real patrol length={length:.2}, displacement={far:.2}");
        assert!(length>4.0 && far>2.0,"{script} idle route remained frozen");
    }
}

#[test]
fn tower_hostiles_acquire_beyond_old_range_and_reacquire_coop() {
    let mut room=TestRoom::new();
    for (script,old) in [("CWTFOLIO",13.),("CWTINK",11.),("CWTNOVIC",17.),("CWTPLATE",13.),("CWTSTRIX",16.),("CWTLUMEN",15.)] {
        room.obj_setup();
        let hero=room.victim([0.,old+4.]);
        let mob=room.creature(script,[0.,0.]);
        assert!(room.frames_until(30,|r|r.mem.get(mob.target())==hero.number()).is_some(),"{script} never detected distant hero");
    }
    room.obj_setup();
    let hero=room.victim([0.,8.]);
    let lectern=room.creature("CWTLECT",[0.,0.]);
    assert!(room.frames_until(60,|r|r.mem[lectern.action()] == ACTION_SPECIAL_1 as u8).is_some(),"lectern should wake by nearby sight");
    assert_eq!(room.mem.get(lectern.target()),hero.number());

    room.obj_setup();
    let a=room.victim([0.,15.]);
    let b=room.spawn("CPLAYER",[21.,0.],TEAM_GOOD,0);
    room.make_strong(b);
    room.mem.set_u16(LOCAL_PLAYER_CHARACTER+2,b.number());
    room.input.player_device_type[1]=PLAYER_DEVICE_JOYSTICK_1;
    let mob=room.creature("CWTNOVIC",[0.,0.]);
    assert!(room.frames_until(30,|r|r.mem.get(mob.target())==a.number()).is_some());
    room.mem[a.hits()]=0;
    assert!(room.frames_until(80,|r|r.mem.get(mob.target())==b.number()).is_some(),"living coop target not reacquired");
}

#[test]
fn tower_fresh_detection_uses_native_wall_and_visible_coop_target() {
    let mut room=tower_city_test_room();
    let hidden=room.victim([-19.0,-29.0]);
    grounded(&mut room,hidden);
    let mob=room.creature("CWTNOVIC",[-9.75,-29.0]);
    grounded(&mut room,mob);
    let floor=|r:&TestRoom,x,y|r.room_heightmap_height(r.common.roombuffer,x,y);
    assert!(floor(&room,-12.,-29.)-floor(&room,-11.75,-29.)>3.0,"fixture must use actual stair-side wall");
    room.script.current_object_data=mob.ptr();
    let flags=ACQUIRE_SEE_ENEMY|ACQUIRE_SEE_BEHIND|ACQUIRE_STANDING_ONLY|256;
    assert_ne!(room.acquire_target(flags,NULL,30.),hidden.number(),"new detection through wall");
    room.run(1);
    assert_ne!(room.mem.get(mob.target()),hidden.number(),"native script acquired through wall");

    let visible=room.spawn("CPLAYER",[-3.0,-29.0],TEAM_GOOD,0);
    grounded(&mut room,visible);
    room.make_strong(visible);
    room.mem.set_u16(LOCAL_PLAYER_CHARACTER+2,visible.number());
    room.input.player_device_type[1]=PLAYER_DEVICE_JOYSTICK_1;
    room.mem.set(mob.ai_timer(),1);
    assert!(room.frames_until(20,|r|r.mem.get(mob.target())==visible.number()).is_some(),"visible coop alternative not found");
    assert_eq!(room.hits_lost(hidden),0,"attack through wall");
}

#[test]
fn tower_native_mobs_follow_players_around_city_stair_rails() {
    for players in [1usize, 2, 4] {
        for (script, _, _, _) in MOBS {
            let mut room = tower_city_test_room();
            let victim = room.victim([19.0, -18.0]);
            grounded(&mut room, victim);
            for slot in 1..players {
                let other = room.spawn("CPLAYER", [19.0 + slot as f32 * 3.0, -18.0], TEAM_GOOD, 0);
                grounded(&mut room, other);
                room.make_strong(other);
                room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2 * slot as u32, other.number());
                room.input.player_device_type[slot] = PLAYER_DEVICE_JOYSTICK_1;
            }
            let mob = room.creature(script, [0.0, -40.0]);
            grounded(&mut room, mob);
            room.hurt(mob, victim, 7);
            let start = room.distance(mob, victim);
            let mut minimum = start;
            for step in 0..150 {
                room.run(8);
                if step % 15 == 0 {
                    println!(
                        "{script}: step={step} pos={:?} z={} goto=[{},{}] path={}->{} action={} ai={} target={}",
                        room.place(mob),
                        room.mem.get(mob.z()),
                        room.mem.get(mob.goto_x()),
                        room.mem.get(mob.goto_y()),
                        room.mem[mob.last_waypoint()],
                        room.mem[mob.next_waypoint()],
                        room.mem[mob.action()],
                        room.mem.get(mob.ai_timer()),
                        room.mem.get(mob.target())
                    );
                }
                minimum = minimum.min(room.distance(mob, victim));
                if room.hits_lost(victim) > 0 {
                    break;
                }
            }
            println!(
                "{players} players {script}: initial {start:.2}, closest {minimum:.2}, hits {}",
                room.hits_lost(victim)
            );
            assert!(minimum < 13.0, "{script} remained blocked at {:?}", room.place(mob));
            assert_eq!(room.mem.get(mob.target()), victim.number(), "{script} lost damage aggro");
            assert!(room.hits_lost(victim) > 0, "{script} could not perform an actual attack");
        }
    }
}

#[test]
fn tower_city_stair_sword_hits_up_and_down_without_wall_failure() {
    for [from, to, direction] in [[-29.0, -26.0, 16384.0], [-26.0, -29.0, 49152.0]] {
        let mut room = tower_city_test_room();
        let hero = room.victim([19.0, from]);
        grounded(&mut room, hero);
        let foe = room.creature("CSQUIRE", [19.0, to]);
        grounded(&mut room, foe);
        room.make_strong(foe);
        room.mem.set(foe.ai_timer(), 60000);
        room.mem.set(hero.spin(), direction as u16);
        room.mem[hero.strength()] = 40;
        room.mem[hero.dexterity()] = 30;
        room.equip(hero, 1, 152);
        room.run(8);
        room.hold_button(hero, 1);
        room.run(2);
        room.let_go_of(hero, 1);
        let mut fail = false;
        for _ in 0..60 {
            room.run(1);
            fail |= room.mem[hero.action()] == ACTION_ATTACK_FAIL as u8;
        }
        assert!(!fail, "walkable stair caused wall failure ({from}->{to})");
        assert!(room.hits_lost(foe) > 0, "sword did not hit on actual stair ({from}->{to})");
    }
}

#[test]
fn tower_city_real_wall_still_stops_attached_sword() {
    let mut room = tower_city_test_room();
    // Real wall begins at x=-12; the prior x=-7.5 was beyond sword-tip reach.
    let hero = room.victim([-9.75, -29.0]);
    grounded(&mut room, hero);
    room.mem.set(hero.spin(), 32768);
    room.mem[hero.strength()] = 40;
    room.mem[hero.dexterity()] = 30;
    room.equip(hero, 1, 152);
    room.run(8);
    room.hold_button(hero, 1);
    room.run(2);
    room.let_go_of(hero, 1);
    let floor = |r: &TestRoom, x, y| r.room_heightmap_height(r.common.roombuffer, x, y);
    assert!(
        floor(&room, -12.0, -29.0) - floor(&room, -11.75, -29.0) > 3.0,
        "fixture must touch a genuine abrupt 4ft wall"
    );
    println!(
        "wall fixture start {:?}, z={}, spin={}, west profile {:?}",
        room.place(hero),
        room.mem.get(hero.z()),
        room.mem.get(hero.spin()),
        (0..=24).map(|i| floor(&room, -9.75 - i as f32 * 0.25, -29.0)).collect::<Vec<_>>()
    );
    let mut failed = false;
    for tick in 0..80 {
        room.run(1);
        for p in room.particles("PATTACK") {
            let [x, y, z] = [p.x(), p.y(), p.z()].map(|v| room.mem.get(v));
            println!(
                "wall swing tick={tick} action={} hero={:?} tip=[{x},{y},{z}] floor={} collision={} flags={}",
                room.mem[hero.action()],
                room.place(hero),
                floor(&room, x, y),
                room.mem.get(p.collision_size()),
                room.mem.get(p.flags())
            );
        }
        if room.mem[hero.action()] == ACTION_ATTACK_FAIL as u8 {
            failed = true;
            break;
        }
    }
    assert!(failed, "an actual stair-side wall should stop the sword");
}

#[test]
fn all_tower_waypoint_edges_follow_native_heightmap() {
    let mut room = TestRoom::new();
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    for name in [
        "WIZAPP0", "WIZTWN0", "WIZCITY0", "WIZARC00", "WIZAST00", "WIZAVY00", "WIZBOSS0", "WIZBOSS1", "WIZLAB00",
        "WIZREL00", "WIZRUN00", "WIZSCR00",
    ] {
        let srf = room.file(name, SDF_FILE_IS_SRF);
        room.map_enter_room(srf, walls, -1);
        let base = room.common.roombuffer + room.mem.u32(room.common.roombuffer + SRF_WAYPOINT_OFFSET);
        let count = room.mem[base] as u32;
        let position = |id: u32| -> [f32; 2] { room.mem.floats(base + 2 + id * 8) };
        let table = base + 2 + count * 8;
        let mut edges = std::collections::BTreeSet::new();
        for i in 0..count {
            for j in 0..count {
                let next = room.mem[table + i * count + j] as u32;
                assert!(next < count, "{name} invalid waypoint");
                if next != i {
                    edges.insert([i.min(next), i.max(next)]);
                } else {
                    assert_eq!(i, j, "{name} disconnected nodes");
                }
            }
        }
        for [a, b] in &edges {
            let from = position(*a);
            let to = position(*b);
            let length = (to[X] - from[X]).hypot(to[Y] - from[Y]);
            let samples = (length * 4.).ceil() as usize;
            let mut last = room.room_heightmap_height(room.common.roombuffer, from[X], from[Y]);
            for i in 1..=samples {
                let fraction = i as f32 / samples as f32;
                let p: [f32; 2] = std::array::from_fn(|axis| from[axis] + fraction * (to[axis] - from[axis]));
                let floor = room.room_heightmap_height(room.common.roombuffer, p[X], p[Y]);
                assert!(
                    (floor - last).abs() <= 1.55,
                    "{name} native edge {a}->{b} obstructed at {p:?}: {last}->{floor}"
                );
                last = floor;
            }
        }
        println!("{name}: {count} nodes, {} real heightmap edges", edges.len());
    }
}

#[test]
fn kenzorn_party_health_scales_exactly_for_all_new_bosses_and_mobs() {
    let mut room=TestRoom::new();
    let bosses=[("CKRATK",40),("CKGRAVE",46),("CGURMFR",42),("CSOVJAG",52),
        ("CJROOTBS",55),("CDWEAVE",52),("CDTOMB",60),("CDWBRUTE",45),
        ("CWTSENT",92),("CWTMAGUS",80),("CHOLLOW",84)];
    let fixed=[("CJPFROG",0,9),("CJPCENT",0,12),("CJPDRAG",0,9),("CJPPLANT",0,14),("CJPGOLEM",0,20),
        ("CDSMOB",0,13),("CDSMOB",32,16),("CDSMOB",64,12),("CDSMOB",96,11),
        ("CDSMOB",128,14),("CDSMOB",160,16),("CDSMOB",192,19),("CDSMOB",224,15)];
    let mut variable_base=[0u8;3];
    for count in 1..=4usize {
        for (script,subtype,base,boss) in bosses.iter().map(|&(s,h)|(s,0u8,h,true))
            .chain(fixed.iter().map(|&(s,v,h)|(s,v,h,false))) {
            room.obj_setup();
            room.input.player_device_type.fill(0);
            for i in 0..4 {room.mem.set_u16(LOCAL_PLAYER_CHARACTER+2*i as u32,MAX_CHARACTER);}
            for i in 0..count {
                room.object.global_spawn_class=0;
                let h=room.spawn("CPLAYER",[25.+i as f32*3.,20.],TEAM_GOOD,0);
                room.mem.set_u16(LOCAL_PLAYER_CHARACTER+2*i as u32,h.number());
                room.input.player_device_type[i]=PLAYER_DEVICE_KEYBOARD;
            }
            // Guardian is a neutral one-HP quest statue until the real
            // FOREST_GUARDIAN state is AWAKE. Exercise its actual Fight()
            // Spawn branch, not synthetic HP writes or premature awakening.
            if script=="CJROOTBS" {
                room.map.forest_quest.set_stage(3,0);
                let dormant=room.spawn(script,[0.,0.],TEAM_NEUTRAL,subtype);
                assert_eq!((room.mem[dormant.team()],room.mem[dormant.hits_max()]),(TEAM_NEUTRAL,1));
                room.obj_destroy(dormant.ptr());
                assert!(room.map.forest_quest.set_stage(3,1));
            }
            let mob=room.spawn(script,[0.,0.],TEAM_MONSTER,subtype);
            let pct=if boss {50}else{25};
            let expected=(base*(100+pct*(count-1))+50)/100;
            assert_eq!(usize::from(room.mem[mob.hits_max()]),expected,"{script} variant {subtype} party{count}");
            assert_eq!(usize::from(room.mem[mob.hits()]),expected,"native spawn HP matches max");
            assert!(expected<255);
        }
        for (idx,script) in ["CJPJAG","CJPMONK","CJPTATU"].into_iter().enumerate() {
            room.obj_setup();
            room.input.player_device_type.fill(0);
            for device in room.input.player_device_type.iter_mut().take(count){*device=PLAYER_DEVICE_KEYBOARD;}
            assert!(room.random_setup(5));
            let mob=room.spawn(script,[0.,0.],TEAM_MONSTER,0);
            if count==1 {variable_base[idx]=room.mem[mob.hits_max()];}
            let expected=(usize::from(variable_base[idx])*(100+25*(count-1))+50)/100;
            assert_eq!(usize::from(room.mem[mob.hits_max()]),expected,"same subtype/seed {script} party {count}");
            assert_eq!(room.mem[mob.hits()],room.mem[mob.hits_max()]);
        }
        room.obj_setup();
        room.input.player_device_type.fill(0);
        for device in room.input.player_device_type.iter_mut().take(count){*device=PLAYER_DEVICE_KEYBOARD;}
        let summon=room.spawn("CAGUARD",[0.,0.],TEAM_GOOD,0);
        assert_eq!(usize::from(room.mem[summon.hits_max()]),(18*(100+15*(count-1))+50)/100,
            "friendly summon keeps its original scaling");
    }
}
