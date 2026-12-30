// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Enter the native fortress through a campaign gate and exercise its siege.
use super::forest_tests::{damage, neighbors, new_map};
use super::test_room::TestRoom;
use crate::prelude::*;

const WIZARD_CLASS: u8 = 1;

fn city(room: &mut TestRoom) -> i32 {
    let file = room.file("MINESTN0", SDF_FILE_IS_SRF);
    (0..room.map.num_map_room as i32).find(|&n| room.map_get(n, MAP_ROOM_SRF) == Some(file as i32)).unwrap()
}

fn enter(room: &mut TestRoom, number: i32) -> i32 {
    let from = neighbors(room, number)[0];
    room.call("MAPGEN.SETCURRENTROOM", &[from]);
    room.call("CDOOR.CHANGEROOM", &[number, 0]);
    from
}

fn move_here(room: &mut TestRoom, hero: Character, [x, y]: [f32; 2]) {
    let z = room.room_heightmap_height(room.common.roombuffer, x, y);
    room.mem.set_floats(hero.ptr(), &[x, y, z, x, y]);
    room.mem.set(hero.floor_z(), z);
    room.mem.set_floats(hero.velocity_x().ptr(), &[0.0; 3]);
}

fn rotation(room: &mut TestRoom) -> u16 {
    let current = room.map_get(0, MAP_ROOM_CURRENT).unwrap();
    room.map_get(current, MAP_ROOM_ROTATION).unwrap() as u16
}

fn rotate([x, y]: [f32; 2], turn: u16) -> [f32; 2] {
    let (s, c) = (turn as f32 * std::f32::consts::TAU / 65536.0).sin_cos();
    [c * x - s * y, s * x + c * y]
}

fn approach_shop(room: &mut TestRoom, player: Character, window: Window, shop: Particle) {
    let turn = rotation(room);
    let [world_x, world_y] = [shop.x(), shop.y()].map(|p| room.mem.get(p));
    let [lx, ly] = rotate([world_x, world_y], 0u16.wrapping_sub(turn));
    let sign = if lx > 0. { -1. } else { 1. };
    let cy = if ly < 0. { -14. } else { 14. };
    local_move(room, player, [6., cy]);
    room.call_as(window.ptr(), "WSTATUS.REFRESH", &[]);
    room.run(4);
    for target in [[lx + sign * 7., cy], [lx + sign * 7., ly], [lx + sign * 4.3, ly]] {
        let target = rotate(target, turn);
        for _ in 0..300 {
            let p = room.place(player);
            let way = [target[0] - p[0], target[1] - p[1]];
            let dist = way[0].hypot(way[1]);
            if dist < 1. {
                break;
            }
            room.point(way.map(|v| v / dist));
            room.play(1);
        }
        room.point([0.; 2]);
        let p = room.place(player);
        assert!(
            (p[0] - target[0]).hypot(p[1] - target[1]) < 1.6,
            "shop route blocked: target {target:?} actual {p:?}, floor {}",
            room.mem.get(player.floor_z())
        );
    }
    room.run(35);
}

fn local_move(room: &mut TestRoom, hero: Character, local: [f32; 2]) {
    let world = rotate(local, rotation(room));
    move_here(room, hero, world);
}
fn residents(room: &TestRoom) -> Vec<Character> {
    let file = room.file("CDWFTOWN", SDF_FILE_IS_RUN);
    (0..MAX_CHARACTER as u32)
        .map(Character::nth)
        .filter(|&c| room.is_alive(c) && room.object.main_character_script_start[c.number() as usize] == file)
        .collect()
}

fn enemies(room: &TestRoom) -> Vec<Character> {
    (0..MAX_CHARACTER as u32)
        .map(Character::nth)
        .filter(|&c| room.is_alive(c) && room.mem[c.team()] == TEAM_MONSTER && room.mem[c.hits()] > 0)
        .collect()
}

fn rewards(room: &TestRoom) -> Vec<Character> {
    let file = room.file("CDWCHST", SDF_FILE_IS_RUN);
    (0..MAX_CHARACTER as u32)
        .map(Character::nth)
        .filter(|&c| room.is_alive(c) && room.object.main_character_script_start[c.number() as usize] == file)
        .collect()
}

fn lift_parts(room: &TestRoom) -> Vec<Character> {
    let file = room.file("CDWLIFT", SDF_FILE_IS_RUN);
    let mut parts = (0..MAX_CHARACTER as u32)
        .map(Character::nth)
        .filter(|&c| room.is_alive(c) && room.object.main_character_script_start[c.number() as usize] == file)
        .collect::<Vec<_>>();
    parts.sort_by_key(|&c| room.mem[c.equip_colors(0)] >> 6);
    assert_eq!(parts.len(), 3);
    parts
}
fn lift_is_closed(room: &TestRoom) {
    let parts = lift_parts(room);
    let [x, y] = room.place(parts[0]);
    let top = room.room_heightmap_height(room.common.roombuffer, x, y);
    assert!((room.mem.get(parts[0].z()) - (top - 3.4)).abs() < 0.2, "deck below grate");
    assert!(parts[1..].iter().all(|&p| room.mem[p.alpha()] == 255));
}

fn lift_is_ready(room: &TestRoom) {
    let parts = lift_parts(room);
    let [x, y] = room.place(parts[0]);
    let top = room.room_heightmap_height(room.common.roombuffer, x, y);
    assert!((room.mem.get(parts[0].z()) - top).abs() < 0.2, "lift flush with original walkable floor");
    assert!(parts[1..].iter().all(|&p| room.mem[p.alpha()] == 0 && room.hidden_siege_shadow(p)));
    grate_clearance(room, true);
}

/// Every native phase is clipped to the stone opening. There is no sideways
/// extension, hinge, new wall, or penetration of the platform or prizes.
fn grate_clearance(room: &TestRoom, open: bool) {
    let parts = lift_parts(room);
    let center = room.place(parts[0]);
    let top = room.room_heightmap_height(room.common.roombuffer, center[0], center[1]);
    let cos = room.mem.get(parts[0].side_x());
    let sin = room.mem.get(parts[0].side_y());
    let rim = [
        [-6.01171875, 2.44140625],
        [-6.37890625, -1.05078125],
        [-4.890625, -3.41015625],
        [-1.21875, -5.05859375],
        [2.0703125, -4.91015625],
        [4.26953125, -3.5390625],
        [5.19140625, -0.3515625],
        [5.1796875, 2.19140625],
        [3.16015625, 4.91015625],
        [-0.3203125, 5.4296875],
        [-3.62109375, 4.94921875],
    ]
    .map(|p| [(p[0] + 0.421875) * 0.965, (p[1] - 0.56640625) * 0.965]);
    for (i, &ch) in parts[1..].iter().enumerate() {
        let hidden = room.mem[ch.alpha()] == 0;
        if open {
            assert!(hidden);
        }
        if hidden {
            assert!(room.map.dwarf_siege.lift() >= 33, "grate vanished too early");
            continue;
        }
        let phase = room.mem[ch.equip_colors(1)];
        assert!(phase < 11);
        let name = format!("DWG{}{:02}", if i == 0 { "L" } else { "R" }, phase);
        assert_eq!(
            room.model_slot_get_ptr(ch.base_model().ptr()),
            room.file(&name, SDF_FILE_IS_RDY),
            "wrong native phase"
        );
        let bytes =
            std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("datadir").join(format!("{name}.DDD")))
                .unwrap();
        let count = u16::from_be_bytes([bytes[12], bytes[13]]) as usize;
        assert!(count > 0);
        let origin = [room.mem.get(ch.x()), room.mem.get(ch.y()), room.mem.get(ch.z())];
        let side = [room.mem.get(ch.side_x()), room.mem.get(ch.side_y()), room.mem.get(ch.side_z())];
        let front = [room.mem.get(ch.front_x()), room.mem.get(ch.front_y()), room.mem.get(ch.front_z())];
        let up = [room.mem.get(ch.up_x()), room.mem.get(ch.up_y()), room.mem.get(ch.up_z())];
        for k in 0..count {
            let at = 20 + 9 * k;
            let v = [0, 2, 4].map(|a| i16::from_be_bytes([bytes[at + a], bytes[at + a + 1]]) as f32 / 2500.0);
            let p: [f32; 3] = std::array::from_fn(|j| origin[j] + side[j] * v[0] + front[j] * v[1] + up[j] * v[2]);
            let local_x = (p[0] - center[0]) * cos + (p[1] - center[1]) * sin;
            let local_y = -(p[0] - center[0]) * sin + (p[1] - center[1]) * cos;
            assert!(p[2] >= top + 0.003 && p[2] <= top + 0.5, "grate moved vertically: {name} {p:?}");
            for j in 0..rim.len() {
                let a = rim[j];
                let b = rim[(j + 1) % rim.len()];
                let cross = (b[0] - a[0]) * (local_y - a[1]) - (b[1] - a[1]) * (local_x - a[0]);
                assert!(cross >= -0.04, "grate outside existing circular opening: {name} {local_x} {local_y}");
            }
        }
    }
}
fn reward_hidden(room: &TestRoom) {
    assert_eq!(rewards(room).len(), 4);
    for chest in rewards(room) {
        assert_eq!(room.mem[chest.alpha()], 255);
        assert!(room.hidden_siege_shadow(chest));
        assert_eq!(room.mem[chest.equip_colors(1)], 255);
        assert!(room.mem[chest.more_flags()] & MORE_FLAG_NOSHADOW != 0);
        assert_eq!(room.mem[chest.more_flags()] & MORE_FLAG_PUSHABLE, 0);
        let [x, y] = room.place(chest);
        let floor = room.room_heightmap_height(room.common.roombuffer, x, y);
        assert!((room.mem.get(chest.z()) - (floor - 3.4)).abs() < 0.25);
        assert!((room.mem.get(chest.z()) - room.mem.get(lift_parts(room)[0].z())).abs() < 0.25);
        assert!(room.mem.get(chest.flags()) & CHAR_NO_COLLISION != 0);
    }
}

fn reward_ready(room: &TestRoom) {
    assert_eq!(rewards(room).len(), 4);
    for chest in rewards(room) {
        let [x, y] = room.place(chest);
        let floor = room.room_heightmap_height(room.common.roombuffer, x, y);
        assert_eq!(room.mem[chest.alpha()], 255);
        assert!(!room.hidden_siege_shadow(chest));
        assert_eq!(room.mem[chest.equip_colors(1)], 0);
        assert!(room.mem.get(chest.flags()) & CHAR_NO_COLLISION == 0);
        assert!(
            (room.mem.get(chest.z()) - floor).abs() < 0.4,
            "chest final height {} / {floor}",
            room.mem.get(chest.z())
        );
    }
}

fn sentinel(room: &TestRoom) -> Option<Character> {
    let file = room.file("CDWSENT", SDF_FILE_IS_RUN);
    let mut characters = (0..MAX_CHARACTER as u32)
        .map(Character::nth)
        .filter(|&c| room.is_alive(c) && room.object.main_character_script_start[c.number() as usize] == file);
    let first = characters.next();
    assert!(characters.next().is_none(), "more than one warning guard");
    first
}

fn siege_dialogue(room: &TestRoom, hero: Character) -> Ptr {
    room.find_window(room.file("WDSIEGE", SDF_FILE_IS_RUN), hero.number() as i32)
}

fn accept_siege(room: &mut TestRoom, hero: Character) {
    if room.map.dwarf_siege.warning() == 0 {
        assert!(room.frames_until(100, |room| siege_dialogue(room, hero) != NULL).is_some());
        assert_eq!(room.map.dwarf_siege.warning(), 0, "approaching is not consent");
        let panel = siege_dialogue(room, hero);
        room.call_as(panel, "WDSIEGE.CHOOSE", &[panel as i32, 1]);
    }
    assert_eq!(room.map.dwarf_siege.warning(), 1);
}

fn trigger_sentinel(room: &mut TestRoom, hero: Character) {
    if room.map.dwarf_siege.warning() < 2 {
        assert!(room.frames_until(100, |room| sentinel(room).is_some()).is_some(), "sentinel missing");
        let guard = sentinel(room).unwrap();
        let [x, y] = room.place(guard);
        move_here(room, hero, [x + 3., y]);
        accept_siege(room, hero);
        assert!(enemies(room).is_empty(), "wave before shelter");
        assert!(
            room.frames_until(1200, |room| room.map.dwarf_siege.warning() == 2).is_some(),
            "guard failed to retreat"
        );
        assert!(sentinel(room).is_none(), "guard visible after taking shelter");
    }
}

#[test]
fn dwarf_siege_sentinel_warns_only_when_approached_and_runs_before_enemies() {
    let (mut room, hero) = new_map();
    capture_setup(&mut room);
    let number = city(&mut room);
    let from = enter(&mut room, number);
    room.run(50);
    room.point([0.0; 2]);
    room.play(2);
    let guard = sentinel(&room).expect("one visible sentinel");
    assert_eq!(room.map.dwarf_siege.warning(), 0);
    assert_eq!(room.mem[guard.alpha()], 255);
    assert!(residents(&room).iter().all(|&r| room.mem[r.alpha()] == 0));
    assert!(enemies(&room).is_empty());
    let origin = room.place(guard);
    let side = if rotate(origin, 0u16.wrapping_sub(rotation(&mut room)))[1] > 0. { 1. } else { -1. };
    let cam = [5.5, 23. * side, -12.];
    let yaw = std::env::var("SIEGE_SENTINEL_YAW").ok().and_then(|v| v.parse().ok()).unwrap_or(9000u16);
    let pitch = std::env::var("SIEGE_SENTINEL_PITCH").ok().and_then(|v| v.parse().ok()).unwrap_or(14000u16);
    capture_view(&mut room, "sentinel-000", "lane", cam, yaw, pitch, 39.);
    let mut approached = false;
    for _ in 0..600 {
        let [x, y] = room.place(hero);
        let d = [origin[0] - x, origin[1] - y];
        let len = d[0].hypot(d[1]).max(0.001);
        room.point(d.map(|p| p / len));
        room.play(1);
        if siege_dialogue(&room, hero) != NULL {
            approached = true;
            break;
        }
    }
    room.point([0., 0.]);
    assert!(approached, "actual entry player could not approach guard");
    assert_eq!(room.map.dwarf_siege.warning(), 0);
    let panel = siege_dialogue(&room, hero);
    room.call_as(panel, "WDSIEGE.CHOOSE", &[panel as i32, 0]);
    room.run(180);
    assert_eq!(room.map.dwarf_siege.warning(), 0);
    assert!(enemies(&room).is_empty());
    assert_eq!(siege_dialogue(&room, hero), NULL);
    local_move(&mut room, hero, [6., 0.]);
    room.run(35);
    move_here(&mut room, hero, [origin[0] + 3., origin[1]]);
    accept_siege(&mut room, hero);
    capture_view(&mut room, "sentinel-001", "lane", cam, yaw, pitch, 39.);
    let mut previous = room.place(guard);
    let mut traveled = 0.;
    let mut frames = 0;
    let mut last = previous;
    while room.map.dwarf_siege.warning() == 1 && frames < 1200 {
        assert!(enemies(&room).is_empty(), "enemies before warning guard hides");
        room.play(1);
        if let Some(guard) = sentinel(&room) {
            let here = room.place(guard);
            let step = (here[0] - previous[0]).hypot(here[1] - previous[1]);
            assert!(step < 1.5, "teleport: {step}");
            traveled += step;
            previous = here;
            last = here;
        }
        frames += 1;
        if frames % 8 == 0 {
            let turn = rotation(&mut room);
            let [lx, ly] = rotate(last, 0u16.wrapping_sub(turn));
            capture_view(&mut room, &format!("sentinel-{:03}", frames + 2), "lane", [lx, ly, -12.], yaw, pitch, 25.);
        }
    }
    println!("Guard native path {origin:?} -> {last:?}, {traveled:.2}ft, {frames} frames");
    assert_eq!(room.map.dwarf_siege.warning(), 2);
    assert!(traveled > 15., "guard did not run to shelter");
    let [lx, ly] = rotate(last, 0u16.wrapping_sub(rotation(&mut room)));
    assert!(lx > 34.1 && ly.abs() < 0.8, "guard vanished before Hall threshold: {lx},{ly}");
    assert!(sentinel(&room).is_none());
    capture_view(&mut room, "sentinel-950", "lane", [31.5, 0., -12.], yaw, pitch, 32.);
    assert!(room.frames_until(500, |room| enemies(room).len() >= 3).is_some());
    capture_view(&mut room, "sentinel-999", "lane", [5.5, 24. * side, -12.], yaw, pitch, 39.);
    assert_eq!(room.map.dwarf_siege.stage(), 0);
    room.call("CDOOR.CHANGEROOM", &[from, 0]);
    room.call("CDOOR.CHANGEROOM", &[number, 0]);
    room.run(50);
    assert!(sentinel(&room).is_none(), "warning guard repeated after re-entry");
    assert_eq!(room.map.dwarf_siege.warning(), 2);
}

#[test]
fn dwarf_siege_sentinel_two_gate_rotations_and_local_parties() {
    for (case, count) in [1usize, 2, 4, 1, 2, 4].into_iter().enumerate() {
        let mut room = TestRoom::new();
        room.engine.main_video_frame = (case as u32 + 1) * 77;
        room.random_setup((case as i32 + 1) * 77);
        room.call("MAPGEN.SETUP", &[]);
        let hero = room.spawn_player([0., 0.], 0);
        let mut heroes = vec![hero];
        for i in 1..count {
            let c = room.spawn("CPLAYER", [i as f32, 0.], TEAM_GOOD, 0);
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2 * i as u32, c.number());
            room.input.player_device_type[i] = PLAYER_DEVICE_JOYSTICK_1;
            heroes.push(c);
        }
        let number = city(&mut room);
        let gates = neighbors(&room, number);
        let from = gates[case % gates.len()];
        room.call("MAPGEN.SETCURRENTROOM", &[from]);
        room.call("CDOOR.CHANGEROOM", &[number, 0]);
        room.run(45);
        let guard = sentinel(&room).unwrap();
        let origin = room.place(guard);
        assert_eq!(room.map.dwarf_siege.warning(), 0);
        assert!(enemies(&room).is_empty());
        // A different local player can be first to approach. Other players stay
        // at their real arrivals; the same guard is shared by the whole party.
        let approver = heroes[count - 1];
        move_here(&mut room, approver, [origin[0] + 3., origin[1]]);
        accept_siege(&mut room, approver);
        if case == 1 {
            // A disposable save during the warning must restore the same
            // guard and phase, not spawn a second guard or repeat the warning.
            room.save_game(987);
            room.load_game(987);
            assert_eq!(room.map.dwarf_siege.warning(), 1);
            assert!(sentinel(&room).is_some());
        }
        let mut last = room.place(sentinel(&room).unwrap());
        let mut traveled = 0.;
        let mut frames = 0;
        while room.map.dwarf_siege.warning() == 1 && frames < 1200 {
            assert!(enemies(&room).is_empty());
            room.play(1);
            if let Some(c) = sentinel(&room) {
                let p = room.place(c);
                let step = (p[0] - last[0]).hypot(p[1] - last[1]);
                assert!(step < 1.5);
                traveled += step;
                last = p;
            }
            frames += 1;
        }
        let turn = rotation(&mut room);
        let local = rotate(last, 0u16.wrapping_sub(turn));
        println!("party {count}, gate {from}, rotation {turn}, guard {traveled:.2}ft, {frames}f, final {local:?}");
        assert_eq!(room.map.dwarf_siege.warning(), 2);
        assert!(traveled > 15. && local[0] > 34.1 && local[1].abs() < 0.8);
        assert!(sentinel(&room).is_none());
        assert!(room.frames_until(500, |room| enemies(room).len() == count + 2).is_some(), "scaled wave");
        room.encounter_sync();
        let health = room.encounter_wave_health().expect("native staged siege roster");
        assert_eq!(health.count, count + 2);
        assert_eq!(health.max, enemies(&room).iter().map(|c| u32::from(room.mem[c.hits_max()])).sum());
        assert_eq!(room.map.dwarf_siege.stage(), 0);
    }
}

#[test]
fn reinforcement_origins_are_the_two_connected_portals() {
    let (mut room, player) = new_map();
    let number = city(&mut room);
    enter(&mut room, number);
    local_move(&mut room, player, [6., 0.]);
    room.run(35);
    let controller = room.particles("PDWFSIEG")[0];
    let mut centers = Vec::new();
    room.map_set(0, MAP_ROOM_DOOR_PUSHBACK, 250);
    for door in 0..5 {
        let key = number | (door << 16);
        let next = room.map_get(key, MAP_ROOM_NEXT_ROOM).unwrap();
        if next >= 0 && next < room.map.num_map_room as i32 && next != number {
            centers.push([
                room.map_get(key, MAP_ROOM_DOOR_X).unwrap() as f32 * 0.01,
                room.map_get(key, MAP_ROOM_DOOR_Y).unwrap() as f32 * 0.01,
            ]);
        }
    }
    assert_eq!(centers.len(), 2);
    assert_eq!(room.call_as(controller.ptr(), "PDWFSIEG.ATTACKER", &[1, 0]), 1);
    assert_eq!(room.call_as(controller.ptr(), "PDWFSIEG.ATTACKER", &[2, 0]), 1);
    let attackers = enemies(&room);
    assert_eq!(attackers.len(), 2);
    let origins: Vec<_> = attackers.iter().map(|&c| room.place(c)).collect();
    for center in centers {
        assert!(origins.iter().any(|origin| (center[0] - origin[0]).hypot(center[1] - origin[1]) < 0.25));
    }
    room.mem.set(player.invincible_timer(), 600);
    room.run(180);
    for (attacker, origin) in attackers.into_iter().zip(origins) {
        let p = room.place(attacker);
        assert!((p[0] - origin[0]).hypot(p[1] - origin[1]) > 3., "reinforcement must move from its portal");
    }
}

fn wave_ready(room: &mut TestRoom, size: usize) {
    let hero = Character::nth(room.mem.u16(LOCAL_PLAYER_CHARACTER) as u32);
    let warning = room.map.dwarf_siege.warning();
    trigger_sentinel(room, hero);
    // Existing combat assertions use the courtyard after the guard shelters.
    if warning < 2 {
        local_move(room, hero, [6., 0.]);
    }
    let ready = room.frames_until(550, |room| enemies(room).len() >= size);
    assert!(ready.is_some(), "wave expected {size}, actual {}", enemies(room).len());
    assert_eq!(enemies(room).len(), size);
    assert_eq!(room.particles("PDWFSIEG").len(), 1, "one controller");
    for enemy in enemies(room) {
        let [x, y] = room.place(enemy);
        let z = room.mem.get(enemy.z());
        let floor = room.room_heightmap_height(room.common.roombuffer, x, y);
        let own_floor = room.mem.get(enemy.floor_z());
        assert!(
            own_floor.is_finite() && z >= floor - 1.0 && z - floor < 9.0,
            "attacker floor at {x},{y} {z}/{floor}/{own_floor}"
        );
        assert_eq!(room.mem.get(enemy.experience_given()), 0);
        assert_eq!(room.mem[enemy.team()], TEAM_MONSTER);
    }
}

// The full-party traversal fixture must distinguish a serialized incoming
// roster from a missed spawn, premature death or an actual blocked portal.
fn wave_ready_for_party(room: &mut TestRoom, size: usize, heroes: &[Character]) {
    let first = heroes[0];
    let warning = room.map.dwarf_siege.warning();
    trigger_sentinel(room, first);
    if warning < 2 {
        local_move(room, first, [6., 0.]);
    }
    let controller = room.particles("PDWFSIEG");
    assert_eq!(controller.len(), 1, "one live siege controller");
    let p = controller[0];
    let turn = rotation(room);
    let log = |r: &TestRoom, tick: u32| {
        let state = r.mem[p.misc(5)];
        let spawned = r.mem[p.misc(6)];
        let planned = r.mem[p.misc(7)];
        let party: Vec<_> = heroes.iter().map(|&h| (
            h.number(), r.is_alive(h), r.mem[h.hits()], r.mem.get(h.invincible_timer()),
            rotate(r.place(h), 0u16.wrapping_sub(turn)),
        )).collect();
        let monsters: Vec<_> = enemies(r).iter().map(|&m| (
            m.number(), r.mem[m.hits()], r.mem.get(m.target()), r.mem.get(m.ai_timer()),
            rotate(r.place(m), 0u16.wrapping_sub(turn)),
            rotate(r.mem.get(m.goto()), 0u16.wrapping_sub(turn)),
        )).collect();
        println!("siege arrival tick {tick} state={state} spawned={spawned}/{planned} expected={size} party={party:?} monsters={monsters:?}");
    };
    let mut previous = (room.mem[p.misc(5)], room.mem[p.misc(6)]);
    let mut last_progress = 0;
    let mut ready = false;
    for tick in 0..1000u32 {
        for &hero in heroes {
            if !room.is_alive(hero) || room.mem[hero.hits()] == 0 {
                log(room, tick);
                panic!("party member {} was lost before the full wave could arrive", hero.number());
            }
            // Classic direct bump damage can lower the contact protection
            // to 20 ticks. Preserve the fixture's existing particle immunity
            // below the acquisition threshold on every native arrival tick.
            // Actual direct damage, falls, knockback and KO still run normally.
            room.mem.set(hero.invincible_timer(), 600);
        }
        room.run(1);
        let state = room.mem[p.misc(5)];
        let spawned = room.mem[p.misc(6)];
        let planned = room.mem[p.misc(7)];
        let actual = enemies(room).len();
        if previous != (state, spawned) {
            previous = (state, spawned);
            last_progress = tick;
        }
        if state == 1 || state == 2 {
            if planned as usize != size {
                log(room, tick);
                panic!("wrong native roster: expected {size}, planned {planned}");
            }
            if actual != spawned as usize {
                log(room, tick);
                panic!("attacker died/disappeared during arrival: spawned {spawned}, alive {actual}");
            }
        }
        if state == 2 && spawned as usize == size && actual == size {
            ready = true;
            if tick >= 550 {
                println!("full siege wave of {size} arrived after {tick} native ticks");
            }
            break;
        }
        // Preserve a bounded blocked-portal failure. Additional time is
        // granted after the older 550-tick deadline ONLY for an exact roster
        // still in progress, never to hide a completed wrong-sized wave.
        if state == 1 && tick - last_progress >= 240 {
            log(room, tick);
            panic!("portal arrival stopped advancing for 240 ticks");
        }
        if tick == 549 {
            log(room, tick);
            assert!(state == 1 && planned as usize == size && spawned < planned,
                "wave is not a still-arriving complete roster at the original deadline");
        }
    }
    if !ready {
        log(room, 1000);
    }
    assert!(ready, "exact party roster of {size} did not finish arrival");
    assert_eq!(room.mem[p.misc(6)] as usize, size);
    assert_eq!(room.mem[p.misc(7)] as usize, size);
    assert_eq!(enemies(room).len(), size);
    for enemy in enemies(room) {
        let [x, y] = room.place(enemy);
        let z = room.mem.get(enemy.z());
        let floor = room.room_heightmap_height(room.common.roombuffer, x, y);
        let own_floor = room.mem.get(enemy.floor_z());
        assert!(own_floor.is_finite() && z >= floor - 1.0 && z - floor < 9.0,
            "attacker floor at {x},{y}: {z}/{floor}/{own_floor}");
        assert_eq!(room.mem.get(enemy.experience_given()), 0);
        assert_eq!(room.mem[enemy.team()], TEAM_MONSTER);
    }
}
fn clear_wave(room: &mut TestRoom) {
    for enemy in enemies(room) {
        for _ in 0..100 {
            if !room.is_alive(enemy) || room.mem[enemy.hits()] == 0 {
                break;
            }
            room.mem.set(enemy.invincible_timer(), 0);
            damage(room, enemy);
        }
        assert!(!room.is_alive(enemy) || room.mem[enemy.hits()] == 0, "unable to defeat an attacker");
    }
    room.run(35);
}

fn capture_setup(room: &mut TestRoom) {
    if std::env::var_os("SIEGE_CAPTURE").is_none() {
        return;
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("siege-native-v6");
    std::fs::create_dir_all(&dir).unwrap();
    let inputs = dir.join("inputs.txt");
    let frames = dir.join("frames.txt");
    std::fs::write(&inputs, "seed 9\n999 end\n").unwrap();
    crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    assert!(room.display_setup((1280, 720), false));
    room.display_load_all_textures();
    for index in 0..32 {
        let wave = room.file(&format!("MPWAWA{index:02}"), SDF_FILE_IS_RGB);
        let shimmer = room.file(&format!("MPSHIM{index:02}"), SDF_FILE_IS_RGB);
        room.water.texture_water[index] = room.mem.u32(wave + 2);
        room.water.texture_shimmer[index] = room.mem.u32(shimmer + 2);
    }
    crate::playtest::stop_recording_for_benchmark();
}

fn capture_view(room: &mut TestRoom, label: &str, name: &str, pos: [f32; 3], turn: u16, pitch: u16, distance: f32) {
    if std::env::var_os("SIEGE_CAPTURE").is_none() {
        return;
    }
    use crate::graphics::{camera::Camera, gl};
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("siege-native-v6");
    room.character_bone_frame_all();
    gl::skip(false);
    let rotation = rotation(room);
    let [x, y] = rotate([pos[0], pos[1]], rotation);
    let camera = Camera {
        turn: [turn.wrapping_sub(rotation), pitch],
        turn_add: [0; 2],
        distance,
        wanted_distance: distance,
        target: [x, y, pos[2]],
    };
    room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[44, 40, 35]);
    display_zbuffer_write_on();
    room.display_clear_buffers();
    room.display_look_from(&camera);
    display_texture_off();
    display_blend_off();
    display_shade_off();
    display_zbuffer_on();
    display_cull_on();
    room.draw_world();
    gl::show::<()>(|_, _| Ok(())).unwrap();
    crate::playtest::drawing::save_picture(dir.join(format!("{label}-{name}.bmp")).to_str().unwrap()).unwrap();
    gl::skip(true);
}

fn capture(room: &mut TestRoom, label: &str) {
    for (name, pos, turn, pitch, distance) in [
        ("courtyard", [6.0, 0.0, -12.0], 10000, 12500, 34.0),
        ("shop", [-21.0, 28.0, -11.0], 16000, 12500, 22.0),
        ("reward", [-0.6, 0.0, -12.5], 5000, 12500, 20.0),
        ("reward-side", [-0.6, 0.0, -12.5], 5000, 8500, 22.0),
    ] {
        capture_view(room, label, name, pos, turn, pitch, distance);
    }
}

fn capture_lift_clock(room: &mut TestRoom, tick: i32) {
    if std::env::var_os("SIEGE_SEQUENCE").is_some() {
        capture_view(room, &format!("liftseq-{tick:02}"), "side", [-0.6, 0.0, -12.5], 5000, 8500, 22.0);
    }
}
#[test]
fn dwarf_siege_gate_spawns_are_grounded_before_physics() {
    for turn in [0u16, 8192, 16384, 32768, 49152, 64512] {
        let (mut room, _hero) = new_map();
        let number = city(&mut room);
        room.mem.set_u16(MAP_ROOM_DATA + number as u32 * 40 + 8, turn);
        room.call("MAPGEN.SETCURRENTROOM", &[number]);
        room.map_set(0, MAP_ROOM_DOOR_PUSHBACK, 250);
        let mut gates = Vec::new();
        for door in 0..5 {
            let key = number | (door << 16);
            let next = room.map_get(key, MAP_ROOM_NEXT_ROOM).unwrap();
            if next >= 0 && next < room.map.num_map_room as i32 && next != number {
                let world = [
                    room.map_get(key, MAP_ROOM_DOOR_X).unwrap() as f32 * 0.01,
                    room.map_get(key, MAP_ROOM_DOOR_Y).unwrap() as f32 * 0.01,
                ];
                gates.push(rotate(world, 0u16.wrapping_sub(turn)));
            }
        }
        assert_eq!(gates.len(), 2);
        gates.sort_by(|a, b| a[1].total_cmp(&b[1]));
        for wave in 1..=5 {
            for n in 0..(wave + 5) {
                let before = enemies(&room).iter().map(|e| e.number()).collect::<Vec<_>>();
                assert_ne!(room.call("PDWFSIEG.ATTACKER", &[wave, n]), 0);
                let enemy = enemies(&room).into_iter().find(|c| !before.contains(&c.number())).unwrap();
                let world = room.place(enemy);
                let [x, y] = rotate(world, 0u16.wrapping_sub(turn));
                let z = room.mem.get(enemy.z());
                let floor = room.room_heightmap_height(room.common.roombuffer, world[0], world[1]);
                let mut side = if wave & 1 == 0 { -1.0 } else { 1.0 };
                if wave >= 4 && n & 1 != 0 {
                    side *= -1.0;
                }
                let expected = gates[usize::from(side > 0.)];
                assert!(
                    (x - expected[0]).hypot(y - expected[1]) < 0.15,
                    "turn {turn} wave {wave} index {n} origin {x},{y} expected {expected:?}"
                );
                assert!(
                    (z - floor).abs() < 0.1 && floor < -10.0 && floor > -16.0,
                    "spawn before physics turn {turn} wave {wave} index {n}: {x},{y} {z}/{floor}"
                );
                // Isolate each creation from the previous test actor, not a real overlapping reinforcement.
                room.object.main_character_on[enemy.number() as usize] = 0;
            }
        }
        println!("rotation {turn}: 40 grounded spawns");
    }
}
#[test]
fn five_waves_open_the_shops_and_return_the_residents_once() {
    let (mut room, player) = new_map();
    capture_setup(&mut room);
    let number = city(&mut room);
    let from = enter(&mut room, number);
    let window = room.open_status(player);
    room.mem.set(player.invincible_timer(), 600);
    room.run(70);
    assert!(enemies(&room).is_empty(), "safe entrance");
    reward_hidden(&room);
    lift_is_closed(&room);
    for chest in rewards(&room) {
        assert_eq!(
            room.call_for(chest, "CCHEST.UNLOCKEFFECT", &[chest.ptr() as i32, player.ptr() as i32, 0]),
            0,
            "cannot open reward using Knock before victory"
        );
    }
    capture(&mut room, "before");
    assert_eq!(residents(&room).len(), 10);
    assert!(residents(&room).iter().all(|&r| room.mem[r.alpha()] == 0 && room.hidden_siege_shadow(r)));
    assert_ne!(room.map_get(0, MAP_ROOM_LAST_TOWN), Some(number), "not a respawn town during siege");
    for shop in 8..=11 {
        room.call("PSHOP.SETUPSHOPINVENTORY", &[window.ptr() as i32, shop]);
        assert_eq!((room.mem.get(window.stat(5)) >> 8), 0, "shop {shop} is closed");
    }
    // The forward V7 storefronts have a paved route from the courtyard.
    room.mem.set(player.invincible_timer(), 0);
    for shop in room.particles("PSHOP") {
        approach_shop(&mut room, player, window, shop);
        assert_eq!((room.mem.get(window.stat(5)) >> 8), 0, "sealed shops cannot open via real collision");
    }

    let victory = room.file("VICTORY", SDF_FILE_IS_MUS as u8);
    crate::sound::trace_test_music(true);
    local_move(&mut room, player, [6.0, 0.0]);
    for wave in 1..=5 {
        room.mem.set(player.invincible_timer(), 600);
        wave_ready(&mut room, (wave + 2) as usize);
        assert_eq!(room.map.dwarf_siege.stage(), wave - 1);
        let brute = brute_in(&room);
        assert_eq!(brute.is_some(), wave == 5, "exclusive final-wave champion");
        room.encounter_sync();
        let health = room.encounter_wave_health().expect("all scheduled spawns enrolled");
        assert_eq!(health.count, (wave + 2) as usize - usize::from(wave == 5));
        assert_eq!(room.encounter_boss_health().len(), usize::from(wave == 5));
        println!("wave {wave}: {} attackers", enemies(&room).len());
        room.run(180);
        assert!(enemies(&room).iter().all(|&e| !room.hidden_siege_shadow(e)));
        let [hx, hy] = room.place(player);
        let nearest = enemies(&room)
            .iter()
            .map(|&e| {
                let [x, y] = room.place(e);
                (x - hx).hypot(y - hy)
            })
            .fold(f32::INFINITY, f32::min);
        println!("wave {wave}: nearest attacker {nearest:.2} ft after pursuit");
        assert!(nearest < 18.0, "no attacker approached the courtyard");
        if wave == 4 {
            capture(&mut room, "wave4");
        }
        if wave == 5 {
            local_move(&mut room, player, [-0.42, 0.57]);
        }
        clear_wave(&mut room);
        if let Some(brute) = brute {
            assert_eq!(room.map.dwarf_siege.stage(), 4, "victory waits for Brute collapse");
            assert!(room.is_alive(brute) && room.mem[brute.hits()] == 0 && room.mem[brute.charge()] == 3);
            assert!(room.frames_until(90, |room| room.map.dwarf_siege.stage() == 5).is_some());
            assert!(!room.is_alive(brute));
        }
        assert_eq!(room.map.dwarf_siege.stage(), wave);
        assert_eq!(crate::sound::trace_test_music(true).iter().filter(|e| e.0 == victory).count(), usize::from(wave == 5));
        if wave < 5 {
            reward_hidden(&room);
            assert!(residents(&room).iter().all(|&r| room.mem[r.alpha()] == 0 && room.hidden_siege_shadow(r)));
            room.call("PSHOP.SETUPSHOPINVENTORY", &[window.ptr() as i32, 9]);
            assert_eq!((room.mem.get(window.stat(5)) >> 8), 0);
        }
        if wave == 1 {
            // Re-enter through the normal room transition and resume wave 2.
            room.call("CDOOR.CHANGEROOM", &[from, 0]);
            room.call("CDOOR.CHANGEROOM", &[number, 0]);
            room.run(65);
            assert_eq!(room.map.dwarf_siege.stage(), 1);
            assert!(enemies(&room).is_empty());
            local_move(&mut room, player, [6.0, 0.0]);
        }
    }
    assert!(!crate::sound::trace_test_music(false).iter().any(|e| e.0 == victory));
    // The player remained on the grate when the final attacker fell; the
    // mechanism waits. Move to safety, then sample the actual animated frames.
    assert_eq!(room.map.dwarf_siege.lift(), 0);
    lift_is_closed(&room);
    local_move(&mut room, player, [8.0, 7.0]);
    capture_lift_clock(&mut room, 0);
    for tick in (6..=60).step_by(6) {
        assert!(room.frames_until(110, |room| room.map.dwarf_siege.lift() >= tick).is_some());
        capture_lift_clock(&mut room, tick);
        if tick == 18 {
            capture(&mut room, "opening");
        }
        if tick == 36 {
            capture(&mut room, "open");
        }
    }
    let rising = rewards(&room)
        .into_iter()
        .filter(|&ch| room.mem[ch.equip_colors(1)] > 0 && room.mem[ch.equip_colors(1)] < 255)
        .collect::<Vec<_>>();
    assert_eq!(rising.len(), 4, "four prizes rising during the shared lift motion");
    let deck = lift_parts(&room)[0];
    let z = room.mem.get(deck.z());
    for chest in rising {
        assert_eq!(
            room.call_for(chest, "CCHEST.UNLOCKEFFECT", &[chest.ptr() as i32, player.ptr() as i32, 0]),
            0,
            "cannot open before complete rise"
        );
        assert!(room.mem.get(chest.flags()) & CHAR_NO_COLLISION != 0);
        assert!((room.mem.get(chest.z()) - z).abs() < 0.25, "prize and platform rise together");
    }
    capture(&mut room, "rising");
    for tick in (66..=84).step_by(6) {
        assert!(room.frames_until(110, |room| room.map.dwarf_siege.lift() >= tick).is_some());
        capture_lift_clock(&mut room, tick);
    }
    room.run(20);
    reward_ready(&room);
    lift_is_ready(&room);
    assert!(room.frames_until(1200, |room| room.particles("PDWFSIEG").is_empty()).is_some());
    assert_eq!(room.map.dwarf_siege.victory_clock(), -1);
    assert!(residents(&room).iter().all(|&r| room.mem[r.alpha()] == 255 && !room.hidden_siege_shadow(r)));
    capture(&mut room, "after");
    assert_eq!(room.map_get(0, MAP_ROOM_LAST_TOWN), Some(number));
    let found = room.find_window(room.file("WSTATUS", SDF_FILE_IS_RUN), player.number() as i32);
    let window = if found == NULL { room.open_status(player) } else { Window::from_ptr(found).unwrap() };
    println!("status after siege {} binding {}", window.ptr(), room.mem.get(window.binding()));
    room.mem.set(player.invincible_timer(), 0);
    let mut kinds = Vec::new();
    for shop in room.particles("PSHOP") {
        let [x, y] = [shop.x(), shop.y()].map(|p| room.mem.get(p));
        approach_shop(&mut room, player, window, shop);

        let open = room.mem.get(window.stat(5)) >> 8;
        println!(
            "shop {x},{y} z={} player {:?} z={} hp={} local={} binding={} open {open} kind {}",
            room.mem.get(shop.z()),
            room.place(player),
            room.mem.get(player.z()),
            room.mem[player.hits()],
            room.mem.u16(LOCAL_PLAYER_CHARACTER),
            room.mem.get(window.binding()),
            (room.mem.get(window.stat(8)) >> 8)
        );
        assert_ne!(open, 0, "shop at {x},{y} reopens");
        kinds.push(room.mem.get(window.stat(8)) >> 8);
    }
    kinds.sort();
    println!("reopened shop kinds {kinds:?}");
    assert_eq!(kinds, [8, 9, 10, 11], "all original four kinds");
    let chest = rewards(&room)[0];
    assert_ne!(room.call_for(chest, "CCHEST.UNLOCKEFFECT", &[chest.ptr() as i32, player.ptr() as i32, 0]), 0);
    assert_eq!(room.mem[chest.hits()], 0);
    room.call("CDOOR.CHANGEROOM", &[from, 0]);
    room.call("CDOOR.CHANGEROOM", &[number, 0]);
    local_move(&mut room, player, [6.0, 0.0]);
    room.run(200);
    assert!(enemies(&room).is_empty(), "victory doesn't repeat");
    assert_eq!(room.map.dwarf_siege.stage(), 5);
    let remaining = rewards(&room);
    assert_eq!(remaining.len(), 3, "claimed chest is not duplicated after re-entry");
    assert!(remaining.iter().all(|&ch| room.mem[ch.alpha()] == 255 && room.mem[ch.equip_colors(1)] == 0));
}

#[test]
fn two_players_scale_the_wave_and_retreat_does_not_advance_it() {
    let (mut room, first) = new_map();
    let second = room.spawn("CPLAYER", [2.0, 0.0], TEAM_GOOD, 0);
    room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2, second.number());
    room.input.player_device_type[1] = PLAYER_DEVICE_JOYSTICK_1;
    let number = city(&mut room);
    let from = enter(&mut room, number);
    local_move(&mut room, first, [6.0, 0.0]);
    local_move(&mut room, second, [7.0, 0.0]);
    room.mem.set(first.invincible_timer(), 600);
    room.mem.set(second.invincible_timer(), 600);
    wave_ready(&mut room, 4);
    assert_eq!(room.map.dwarf_siege.stage(), 0);
    room.call("CDOOR.CHANGEROOM", &[from, 0]);
    room.call("CDOOR.CHANGEROOM", &[number, 0]);
    room.run(65);
    assert!(enemies(&room).is_empty());
    assert_eq!(room.map.dwarf_siege.stage(), 0);
    local_move(&mut room, first, [6.0, 0.0]);
    local_move(&mut room, second, [7.0, 0.0]);
    room.mem.set(first.invincible_timer(), 600);
    room.mem.set(second.invincible_timer(), 600);
    wave_ready(&mut room, 4);
    clear_wave(&mut room);
    assert_eq!(room.map.dwarf_siege.stage(), 1);
    reward_hidden(&room);
    // Exercise the shared victory/reward transition with two local players.
    for wave in 2..=5 {
        assert!(room.map.dwarf_siege.advance(wave));
    }
    local_move(&mut room, first, [8.0, 7.0]);
    local_move(&mut room, second, [-8.0, -7.0]);
    room.run(100);
    reward_ready(&room);
    let chests = rewards(&room);
    for (hero, chest) in [first, second].into_iter().zip(chests) {
        assert_ne!(room.call_for(chest, "CCHEST.UNLOCKEFFECT", &[chest.ptr() as i32, hero.ptr() as i32, 0]), 0);
    }
    room.call("CDOOR.CHANGEROOM", &[from, 0]);
    room.call("CDOOR.CHANGEROOM", &[number, 0]);
    room.run(65);
    assert_eq!(rewards(&room).len(), 2, "one shared reward inventory across both players and no duplicates");
}

#[test]
fn dwarf_siege_lift_waits_and_safely_guards_four_local_players() {
    let (mut room, first) = new_map();
    let mut players = vec![first];
    for i in 1..4 {
        let hero = room.spawn("CPLAYER", [i as f32 * 2.0, 0.0], TEAM_GOOD, 0);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER + i * 2, hero.number());
        room.input.player_device_type[i as usize] = PLAYER_DEVICE_JOYSTICK_1 + (i as u8) - 1;
        players.push(hero);
    }
    let number = city(&mut room);
    enter(&mut room, number);
    local_move(&mut room, players[0], [-0.42, 0.57]);
    for (hero, point) in players[1..].iter().zip([[8.0, 0.0], [0.0, 8.0], [-8.0, 0.0]]) {
        local_move(&mut room, *hero, point);
    }
    for wave in 1..=5 {
        assert!(room.map.dwarf_siege.advance(wave));
    }
    room.run(25);
    assert_eq!(room.map.dwarf_siege.lift(), 0, "grade waits while a living player is standing in the center");
    lift_is_closed(&room);
    reward_hidden(&room);
    local_move(&mut room, players[0], [0.0, -8.0]);
    room.run(10);
    assert!(room.map.dwarf_siege.lift() > 0);
    local_move(&mut room, players[1], [-0.42, 0.57]);
    room.run(4);
    let [x, y] = room.place(players[1]);
    let [cx, cy] = room.place(lift_parts(&room)[0]);
    let floor = room.room_heightmap_height(room.common.roombuffer, x, y);
    assert!((x - cx).hypot(y - cy) >= 6.5, "cannot stand on moving mechanism");
    assert!(room.mem.get(players[1].z()) >= floor - 0.15, "cannot fall into the lift");
    room.run(100);
    lift_is_ready(&room);
    reward_ready(&room);
}
#[test]
fn dwarf_siege_old_town_save_upgrades_unopened_rewards_only() {
    let (mut room, player) = new_map();
    let number = city(&mut room);
    enter(&mut room, number);
    local_move(&mut room, player, [8.0, 7.0]);
    for wave in 1..=5 {
        assert!(room.map.dwarf_siege.advance(wave));
    }
    room.run(105);
    let claimed = rewards(&room)[0];
    assert_ne!(room.call_for(claimed, "CCHEST.UNLOCKEFFECT", &[claimed.ptr() as i32, player.ptr() as i32, 0]), 0);
    room.run(300);
    assert_eq!(rewards(&room).len(), 3);
    // Mimic the records an old save restores over the current room mesh.
    room.map.dwarf_siege = super::dwarf_siege::DwarfSiege::default();
    for part in lift_parts(&room) {
        room.object.main_character_on[part.number() as usize] = 0;
    }
    let old_script = room.file("CCHEST", SDF_FILE_IS_RUN);
    let remaining = rewards(&room);
    let before = remaining
        .iter()
        .map(|&c| (c.number(), room.mem[c.room_object()], room.mem[c.equip_colors(0)]))
        .collect::<Vec<_>>();
    for c in remaining {
        room.object.main_character_script_start[c.number() as usize] = old_script;
        room.mem.slice_mut(MAIN_CHARACTER_SCRIPT_NAME + c.number() as u32 * 8, 8).copy_from_slice(b"CCHEST\0\0");
    }
    let position = room.place(player);
    let hp = room.mem[player.hits()];
    assert!(room.repair_dwarf_siege_loaded());
    assert_eq!(room.place(player), position);
    assert_eq!(room.mem[player.hits()], hp);
    assert_eq!(rewards(&room).len(), 3);
    for (num, object, tier) in before {
        let c = Character::nth(num as u32);
        assert_eq!(room.mem[c.room_object()], object);
        assert_eq!(room.mem[c.equip_colors(0)], tier);
        assert_eq!(room.mem[c.alpha()], 255);
    }
    room.run(3);
    lift_is_closed(&room);
    assert!(room.repair_dwarf_siege_loaded());
    assert_eq!(rewards(&room).len(), 3);
    assert_eq!(lift_parts(&room).len(), 3);
}
#[test]
fn losing_the_party_does_not_complete_an_unfinished_wave() {
    let (mut room, hero) = new_map();
    let number = city(&mut room);
    enter(&mut room, number);
    local_move(&mut room, hero, [6.0, 0.0]);
    room.mem.set(hero.invincible_timer(), 60000);
    wave_ready(&mut room, 3);
    for _ in 0..100 {
        if !room.is_alive(hero) || room.mem[hero.hits()] == 0 {
            break;
        }
        room.mem.set(hero.invincible_timer(), 0);
        room.damage_character(hero.number(), 0, 32000, 0, TEAM_MONSTER);
    }
    assert!(!room.is_alive(hero) || room.mem[hero.hits()] == 0, "the hero was defeated by native damage");
    room.run(40);
    assert_eq!(room.map.dwarf_siege.stage(), 0, "defeat doesn't complete the wave");
    assert_ne!(room.map_get(0, MAP_ROOM_LAST_TOWN), Some(number));
    if room.map_get(0, MAP_ROOM_CURRENT) == Some(number) {
        assert!(enemies(&room).is_empty(), "the failed wave is cleared");
    }
}

#[test]
fn dwarf_siege_visible_sealed_prizes_and_clean_animation() {
    let (mut room, player) = new_map();
    capture_setup(&mut room);
    let number = city(&mut room);
    enter(&mut room, number);
    local_move(&mut room, player, [8.0, 7.0]);
    room.run(3);
    reward_hidden(&room);
    lift_is_closed(&room);
    capture(&mut room, "sealed");
    grate_clearance(&room, false);
    capture_lift_clock(&mut room, 0);
    for wave in 1..=5 {
        assert!(room.map.dwarf_siege.advance(wave));
    }
    for tick in 1..=84 {
        assert!(room.frames_until(110, |room| room.map.dwarf_siege.lift() >= tick).is_some());
        grate_clearance(&room, tick > 36);
        if tick % 6 == 0 {
            capture_lift_clock(&mut room, tick);
        }
        if tick < 36 {
            reward_hidden(&room);
        }
        if tick == 42 {
            capture(&mut room, "open");
        }
        if tick == 60 {
            capture(&mut room, "rising");
        }
    }
    room.run(3);
    reward_ready(&room);
    lift_is_ready(&room);
    capture(&mut room, "raised");
}

fn brute_in(room: &TestRoom) -> Option<Character> {
    let script = room.file("CDWBRUTE", SDF_FILE_IS_RUN);
    (0..MAX_CHARACTER as u32)
        .map(Character::nth)
        .find(|&ch| room.is_alive(ch) && room.object.main_character_script_start[ch.number() as usize] == script)
}

fn brute_duel(distance: f32) -> (TestRoom, Character, Character) {
    let mut room = TestRoom::new();
    // The genuine arrival has up to 9.18ft of native root steps before
    // collision. Stage the test victim outside the entry path so passive
    // body contact at the end cannot contaminate the measured attack.
    let hero = room.victim([20.0, 0.0]);
    let brute = room.creature("CDWBRUTE", [0.0, 0.0]);
    room.mem.set(brute.spin(), 16384);
    room.mem.set(brute.ai_timer(), 60000);
    assert!(room.frames_until(190, |r| r.mem[brute.ai_state()] != 3).is_some(),
        "the native arrival must finish normally");
    assert_eq!(room.hits_lost(hero), 0, "staging outside entry cannot lose HP");
    assert_eq!(room.mem[brute.charge()], 0, "staging cannot arm an early attack");
    room.mem.set(brute.ai_timer(), 60000);
    move_here(&mut room, brute, [0.0, 0.0]);
    move_here(&mut room, hero, [0.0, distance]);
    room.mem.set(brute.spin(), 16384);
    room.mem[brute.action()] = ACTION_STAND;
    room.mem[brute.default_action()] = ACTION_STAND;
    room.mem.set(brute.frame(), 1);
    room.run(1);
    room.mem.set(brute.second_event_timer(), 0);
    assert_eq!(room.hits_lost(hero), 0, "attack starts at full original HP");
    assert_eq!(room.mem[brute.charge()], 0);
    assert!(room.mem.get(brute.front_y()) > 0.8);
    assert!(room.name(brute).contains("Siege Brute"));
    (room, hero, brute)
}

// The universal locomotion fallback has its own native frame record and
// exactly 2 raw HP with no wound. Do not confuse it with a special attack,
// and do not suppress it using invincibility, moving the target or edits.
// Both hero and Brute keep their real collision radii and damage response.
fn brute_contact_tick(room: &TestRoom, brute: Character, previous: Option<u32>) -> bool {
    let now = room.damage.hostile_contact_last[brute.number() as usize];
    now != previous && now == Some(room.engine.main_game_frame.wrapping_sub(1))
}

fn assert_brute_only_passive_recovery(
    room: &mut TestRoom, brute: Character, hero: Character, frames: u32,
) {
    for _ in 0..frames {
        let hp = room.mem[hero.hits()];
        let previous = room.damage.hostile_contact_last[brute.number() as usize];
        room.run(1);
        let lost = hp.saturating_sub(room.mem[hero.hits()]);
        if lost != 0 {
            assert_eq!(lost, 2, "another special hit during recovery");
            assert!(brute_contact_tick(room, brute, previous),
                "recovery damage must be an actual universal locomotion contact");
        }
        assert_eq!(room.mem[brute.charge()], 2, "the original special remains spent");
    }
}

#[test]
fn siege_brute_remake_binds_new_art_without_changing_native_action_contract() {
    let (room, _, brute) = brute_duel(12.0);
    for (slot, file) in [(0, "KBRANIM"), (2, "KBRBODY"), (6, "KBRHEAD"), (12, "KBRRAM")] {
        assert_eq!(room.model_slot_get_ptr(brute.model(slot).ptr()), room.file(file, SDF_FILE_IS_RDY));
    }
    let atlas = room.file("KBRSIEGE", SDF_FILE_IS_RGB);
    for (slot, texture) in [(2, 2), (2, 3), (6, 0), (6, 1), (12, 0)] {
        assert_eq!(room.model_slot_texture(brute.model(slot).ptr(), texture), atlas);
    }
    let old = room.file("DWBRANIM", SDF_FILE_IS_RDY);
    let new = room.file("KBRANIM", SDF_FILE_IS_RDY);
    let frame_table = |file: Ptr| {
        file + 6 + 256 + MAX_DDD_SHADOW_TEXTURE + room.mem[file + 3] as u32 * 20 * DETAIL_LEVEL_MAX
    };
    assert_eq!(room.mem.u16(old + 4), 604);
    assert_eq!(room.mem.u16(new + 4), 604);
    for frame in 0..604u32 {
        let a = room.mem.u32(frame_table(old) + frame * BONE_FRAME_ENTRY_SIZE);
        let b = room.mem.u32(frame_table(new) + frame * BONE_FRAME_ENTRY_SIZE);
        assert_eq!(room.mem.slice(a, 11), room.mem.slice(b, 11), "action, event flags, root movement at {frame}");
    }
    assert!((room.mem.get(brute.box_size()) - 2.8).abs() < 0.001);
    assert_eq!(room.mem[brute.height()], 8);
    assert_eq!(room.mem[brute.hits_max()], 45);
    // The weapon's original three model variants are still decoded.
    assert_eq!(room.mem[room.file("KBRRAM", SDF_FILE_IS_RDY) + 3], 3);
}

/// The art has a wider trunk and arms than the retained movement hull.
/// Run this visual acceptance probe explicitly; it must report actual impacts
/// at visible overhang and reject empty air. Do not enlarge the movement hull.
#[test]
#[ignore = "native review of new Brute art receiving surface"]
fn siege_brute_remake_receiving_volume_probe() {
    for (offset, expected) in [
        ([0.0, 0.0, 4.0], true),
        ([3.8, 0.95, 4.0], true),
        ([-3.8, 0.65, 4.0], true),
        ([5.2, 0.0, 4.0], false),
        ([3.8, 0.0, 0.5], false),
    ] {
        let (mut room, hero, brute) = brute_duel(12.0);
        let [bx, by] = room.place(brute);
        let fx = room.mem.get(brute.front_x());
        let fy = room.mem.get(brute.front_y());
        let len = fx.hypot(fy);
        let [fx, fy] = [fx / len, fy / len];
        let [sx, sy] = [fy, -fx];
        let direction = if offset[X] < 0.0 { -1.0 } else { 1.0 };
        let x = bx + sx * (offset[X] + direction) + fx * offset[Y];
        let y = by + sy * (offset[X] + direction) + fy * offset[Y];
        let z = room.mem.get(brute.z()) + offset[Z];
        let script = room.file("PARROW", SDF_FILE_IS_RUN);
        room.mem[hero.dexterity()] = 50;
        room.mem.set(brute.invincible_timer(), 0);
        let before = room.mem[brute.hits()];
        room.object.global_spawn_team = TEAM_GOOD;
        room.object.global_spawn_owner = hero.number();
        room.object.global_spawn_target = MAX_CHARACTER;
        let arrow = Particle::from_ptr(room.obj_spawn(PARTICLE, x, y, z, script, MAX_PARTICLE)).unwrap();
        room.mem.set(arrow.width(), 0.3);
        room.mem.set(arrow.flags(), PART_CHAR_COLLISION_ON | PART_SPIN_ON);
        room.mem.set(arrow.velocity_x(), -sx * direction);
        room.mem.set(arrow.velocity_y(), -sy * direction);
        room.mem.set(arrow.velocity_z(), 0.0);
        room.character_collide_all();
        room.particle_update_all();
        assert_eq!(room.mem[brute.hits()] < before, expected, "visible-body receiving probe {offset:?}");
        assert!((room.mem.get(brute.box_size()) - 2.8).abs() < 0.001);
    }
}

#[test]
fn siege_brute_smash_and_sweep_use_real_contact_frames_once() {
    for (attack, expected) in [(1, 8), (2, 6)] {
        let (mut room, hero, brute) = brute_duel(5.5);
        let behind = room.creature("CSQUIRE", [0.0, -5.5]);
        room.mem[behind.team()] = TEAM_GOOD;
        room.mem.set(behind.ai_timer(), 60000);
        room.make_strong(behind);
        assert_ne!(room.call_for(brute, "DWBRFITE.START", &[attack]), 0);
        room.run(5);
        assert!(room.hits_lost(hero) == 0 && room.hits_lost(behind) == 0);
        assert!(!room.particles("PJWARN").is_empty(), "attack was warned");
        assert!(room.frames_until(100, |room| room.hits_lost(hero) > 0).is_some(), "contact frame attack {attack}");
        let dealt = room.hits_lost(hero);
        assert!(dealt <= expected + 2 && dealt > 0, "attack {attack} dealt {dealt}");
        assert_eq!(room.mem[brute.charge()], 2, "first damage consumes actual authored contact");
        assert_eq!(room.damage.hostile_contact_last[brute.number() as usize], None,
            "first damage is not passive body touch");
        assert_brute_only_passive_recovery(&mut room, brute, hero, 75);
        assert_eq!(room.hits_lost(behind), 0, "behind the marked attack");
        assert_eq!(room.mem[brute.charge()], 2);
    }
}

#[test]
fn siege_brute_repositions_when_actual_smash_is_recovering() {
    let (mut room, hero, brute) = brute_duel(5.5);
    assert_ne!(room.call_for(brute, "DWBRFITE.START", &[1]), 0);
    room.frames_until(100, |r| r.mem[brute.charge()] == 2).expect("native smash contact");
    let before = room.place(brute);
    // Leave the hammer arc and stand at a flank: the Brute should walk
    // to pressure an angle before its actual next attack timer is ready.
    move_here(&mut room, hero, [before[X]+4.0, before[Y]+3.5]);
    room.mem.set(brute.ai_timer(), 1);
    let mut distance = 0.0f32;
    let mut walk_count = 0;
    while room.mem.get(brute.second_event_timer()) > 1 {
        room.run(1);
        let p = room.place(brute);
        distance = distance.max((p[X]-before[X]).hypot(p[Y]-before[Y]));
        if room.mem[brute.action()] == ACTION_WALK as u8 {
            walk_count += 1;
        }
        assert_ne!(room.mem[brute.charge()], 1, "must not arm a second blow during recovery");
    }
    assert!(distance > 1.0 && walk_count > 5, "distance={distance}, walk_count={walk_count}");
}

#[test]
fn siege_brute_charge_has_warning_travel_impact_and_dodge() {
    for dodge in [false, true] {
        let (mut room, hero, brute) = brute_duel(12.0);
        let start = room.place(brute);
        assert_ne!(room.call_for(brute, "DWBRFITE.START", &[3]), 0);
        room.run(20);
        assert_eq!(room.hits_lost(hero), 0);
        assert_eq!(room.mem[brute.ai_state()], 1);
        assert!(room.particles("PJWARN").len() >= 4);
        assert!((room.place(brute)[1] - start[1]).abs() < 0.4, "windup was stationary");
        if dodge {
            move_here(&mut room, hero, [7.0, 12.0]);
        }
        assert!(room.frames_until(70, |room| room.mem[brute.charge()] == 2).is_some(), "rush finishes");
        let y = room.place(brute)[1] - start[1];
        assert!(y > 3.0 && y < 16.0, "rush travels {y}ft");
        let hit = room.hits_lost(hero);
        if dodge {
            assert_eq!(hit, 0);
        } else {
            assert!(hit > 0 && hit <= 9, "rush damage {hit}");
        }
        assert_eq!(room.damage.hostile_contact_last[brute.number() as usize], None,
            "warned rush impact is not incidental locomotion contact");
        // FinishRush sets aitimer=10 and may legitimately arm another
        // attack before this observation ends. Isolate only the completed
        // special, as in the native AI charge fixture; locomotion contact
        // and damage remain enabled throughout the full recovery window.
        room.mem.set(brute.ai_timer(), 60000);
        assert_brute_only_passive_recovery(&mut room, brute, hero, 65);
        if dodge {
            assert_eq!(room.hits_lost(hero), 0, "side escape remains outside body contact");
        }
        println!("charge dodge={dodge}, travel={y:.2}, damage={hit}");
    }
}

#[test]
fn siege_brute_health_scales_and_collapse_is_native() {
    for players in [1u32, 2, 3, 4] {
        let (mut room, hero, _) = brute_duel(12.0);
        for i in 1..players {
            let other = room.spawn("CPLAYER", [20.0 + i as f32 * 3.0, 0.0], TEAM_GOOD, 0);
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2 * i, other.number());
        }
        let brute = room.creature("CDWBRUTE", [-12.0, 0.0]);
        assert_eq!(room.mem[brute.hits_max()], ((45*(100+50*(players-1))+50)/100) as u8);
        room.mem.set(brute.invincible_timer(), 0);
        damage(&mut room, brute);
        assert_eq!(room.mem[brute.hits()], 0);
        assert_eq!(room.mem[brute.charge()], 3);
        assert!(room.is_alive(brute));
        room.run(20);
        assert!(room.is_alive(brute), "native collapse remains visible");
        assert!(room.frames_until(90, |r| !r.is_alive(brute)).is_some());
        assert!(room.is_alive(hero));
    }
}

#[test]
#[ignore = "explicit native visual capture of the approved siege champion"]
fn siege_brute_capture_native_attacks_and_death() {
    let (mut room, hero) = new_map();
    capture_setup(&mut room);
    let number = city(&mut room);
    enter(&mut room, number);
    for controller in room.particles("PDWFSIEG") {
        room.object.main_particle_on[controller.number() as usize] = 0;
    }
    room.make_strong(hero);
    let turn = rotation(&mut room);
    let brute = room.creature("CDWBRUTE", rotate([0.0, -15.0], turn));
    let mut counter = 0;
    for (attack, name, from, to, mid, frames) in [
        (1, "smash", [0.0, -15.0], [0.0, -9.5], -12.0, 75),
        (2, "sweep", [0.0, -15.0], [0.0, -9.5], -12.0, 75),
        (3, "charge", [0.0, -23.0], [0.0, -11.0], -17.0, 66),
    ] {
        local_move(&mut room, brute, from);
        local_move(&mut room, hero, to);
        room.mem.set(brute.spin(), 16384u16.wrapping_add(turn));
        room.mem[brute.action()] = ACTION_STAND;
        room.mem[brute.default_action()] = ACTION_STAND;
        room.mem.set(brute.frame(), 1);
        room.mem[brute.charge()] = 0;
        room.mem[brute.ai_state()] = 0;
        room.mem.set(brute.ai_timer(), 60000);
        room.mem.set(brute.second_event_timer(), 0);
        room.mem.set(brute.third_event_timer(), 0);
        room.mem[hero.hits()] = 200;
        room.mem.set(hero.invincible_timer(), 0);
        room.run(3);
        assert_ne!(room.call_for(brute, "DWBRFITE.START", &[attack]), 0);
        for tick in 0..=frames {
            if tick % 3 == 0 {
                capture_view(
                    &mut room,
                    &format!("brute-{name}-{tick:02}"),
                    "arena",
                    [0.0, mid, -11.6],
                    5000,
                    8500,
                    30.0,
                );
                counter += 1;
            }
            room.run(1);
        }
    }
    local_move(&mut room, brute, [0.0, -15.0]);
    local_move(&mut room, hero, [0.0, -9.5]);
    room.mem.set(brute.spin(), 16384u16.wrapping_add(turn));
    room.mem.set(brute.invincible_timer(), 0);
    damage(&mut room, brute);
    assert_eq!(room.mem[brute.hits()], 0);
    for tick in 0..=57 {
        if tick % 3 == 0 {
            capture_view(&mut room, &format!("brute-death-{tick:02}"), "arena", [0.0, -12.0, -11.6], 5000, 8500, 30.0);
            counter += 1;
        }
        room.run(1);
    }
    assert!(!room.is_alive(brute));
    println!("{counter} native frames captured");
}

// The entrance, rest pose, movement and turn are actual native RDY actions;
// not separate rendered models or arbitrary motion of the character position.
#[test]
fn siege_brute_native_entry_idle_walk_turn_and_stagger() {
    let mut room = TestRoom::new();
    let hero = room.victim([0.0, 6.0]);
    let brute = room.creature("CDWBRUTE", [0.0, 0.0]);
    room.mem.set(brute.spin(), 16384);
    let start = room.place(brute);
    room.run(5);
    assert_eq!(room.mem[brute.ai_state()], 3);
    assert_eq!(room.mem[brute.action()], ACTION_SPECIAL_4 as u8);
    let entry_frame = room.mem.get(brute.frame());
    room.run(20);
    assert_ne!(room.mem.get(brute.frame()), entry_frame);
    let now = room.place(brute);
    assert!(
        (now[0] - start[0]).abs() < 0.5 && now[1] - start[1] > 0.5 && now[1] - start[1] < 4.0,
        "short grounded entry displacement: {now:?}"
    );
    room.run(115);
    assert_eq!(room.mem[brute.ai_state()], 3);
    assert_eq!(room.hits_lost(hero), 0, "arrival blow does not damage");
    assert!((room.place(brute)[1] - now[1]).abs() < 0.6, "planted hammer and roar");
    room.run(19);
    room.mem.set(brute.ai_timer(), 60000);
    assert_eq!(room.mem[brute.ai_state()], 0);
    room.mem[brute.action()] = ACTION_STAND;
    room.mem[brute.default_action()] = ACTION_STAND;
    let rest = room.place(brute);
    // The nearby player was deliberately within the harmless arrival strike. Move them
    // away now so the locomotion measurement does not run directly into their box.
    move_here(&mut room, hero, [rest[0], rest[1] + 25.0]);
    room.mem.set(brute.goto(), rest);
    room.run(3);
    let idle_frame = room.mem.get(brute.frame());
    room.run(8);
    assert_ne!(room.mem.get(brute.frame()), idle_frame, "breathing loop advances");
    room.mem.set(brute.goto(), [rest[0], rest[1] + 12.0]);
    room.run(15);
    assert_eq!(room.mem[brute.action()], ACTION_WALK);
    let walking = room.place(brute);
    assert!(walking[1] > rest[1] + 0.8, "unobstructed native walk: {rest:?} -> {walking:?}");
    room.mem.set(brute.goto(), [walking[0] + 10.0, walking[1]]);
    for _ in 0..45 {
        room.run(1);
    }
    assert!(room.place(brute)[0] > walking[0] + 0.5, "native turn and locomotion");
    room.mem[brute.action()] = ACTION_STUN_BEGIN as u8;
    room.mem[brute.default_action()] = ACTION_STAND;
    room.run(4);
    let first = room.mem.get(brute.frame());
    room.run(3);
    assert_ne!(room.mem.get(brute.frame()), first, "stagger frames advance");
}

#[test]
#[ignore = "native Brute V11 locomotion and entry capture"]
fn siege_brute_capture_v11_movement() {
    let (mut room, hero) = new_map();
    capture_setup(&mut room);
    let number = city(&mut room);
    enter(&mut room, number);
    for controller in room.particles("PDWFSIEG") {
        room.object.main_particle_on[controller.number() as usize] = 0;
    }
    room.make_strong(hero);
    local_move(&mut room, hero, [4.5, 7.0]);
    let turn = rotation(&mut room);
    // The actual Wave 5 gate: PDWFSIEG.Attacker(5, 0), 4.5, 24, faces the court.
    let brute = room.creature("CDWBRUTE", rotate([4.5, 24.0], turn));
    local_move(&mut room, brute, [4.5, 24.0]);
    room.mem.set(brute.spin(), 49152u16.wrapping_add(turn));
    room.run(1); // Initialize the native rig before the first screenshot.
    for tick in 0..=160 {
        if tick % 3 == 0 {
            let [wx, wy] = room.place(brute);
            let [x, y] = rotate([wx, wy], turn.wrapping_neg());
            let ground = room.room_heightmap_height(room.common.roombuffer, wx, wy);
            capture_view(&mut room, &format!("v125-entry-{tick:03}"), "arena", [x, y, ground + 3.5], 41768, 8500, 29.0);
        }
        room.run(1);
    }
    room.mem.set(brute.ai_timer(), 60000);
    room.mem[brute.action()] = ACTION_STAND;
    room.mem[brute.default_action()] = ACTION_STAND;
    local_move(&mut room, brute, [0.0, -20.0]);
    for tick in 0..=36 {
        if tick % 3 == 0 {
            capture_view(&mut room, &format!("v11-idle-{tick:02}"), "arena", [0.0, -20.0, -9.3], 5000, 8500, 24.0);
        }
        room.run(1);
    }
    room.mem.set(brute.goto(), rotate([0.0, -12.0], turn));
    for tick in 0..=48 {
        if tick == 26 {
            room.mem.set(brute.goto(), rotate([7.0, -13.0], turn));
        }
        if tick % 3 == 0 {
            capture_view(&mut room, &format!("v11-walk-{tick:02}"), "arena", [2.0, -16.0, -11.6], 5000, 8500, 27.0);
        }
        room.run(1);
    }
    room.mem[brute.action()] = ACTION_STUN_BEGIN as u8;
    room.mem[brute.default_action()] = ACTION_STAND;
    let stopped = room.place(brute);
    room.mem.set(brute.goto(), stopped);
    for tick in 0..=12 {
        if tick % 2 == 0 {
            capture_view(&mut room, &format!("v11-stagger-{tick:02}"), "arena", [4.0, -13.0, -11.6], 5000, 8500, 24.0);
        }
        room.run(1);
    }
}

#[test]
fn siege_brute_native_audio_events() {
    let mut room = TestRoom::new();
    let hero = room.victim([0.0, 6.0]);
    let brute = room.creature("CDWBRUTE", [0.0, 0.0]);
    room.mem.set(brute.spin(), 16384);
    let entries = ["BRSTEP1", "BRSTEP2", "BRSMIMP", "BRROAR"];
    let sounds: Vec<_> = entries.iter().map(|name| room.file(name, SDF_FILE_IS_RAW)).collect();
    let mut heard = Vec::new();
    room.sound.take_test_played();
    room.sound.stop_sounds();
    for tick in 0..157 {
        let hp = room.mem[hero.hits()];
        let previous = room.damage.hostile_contact_last[brute.number() as usize];
        room.run(1);
        let lost = hp.saturating_sub(room.mem[hero.hits()]);
        for sound in room.sound.take_test_played() {
            if let Some(index) = sounds.iter().position(|&file| file == sound) {
                if index == 2 {
                    assert_eq!(lost, 0, "cinematic hammer impact is strictly harmless");
                }
                heard.push((tick, entries[index]));
            }
        }
        room.sound.stop_sounds();
        if room.mem[brute.ai_state()] == 3 {
            assert_eq!(lost, 0, "entry itself hurt the nearby hero at tick {tick}");
            assert_eq!(room.damage.hostile_contact_last[brute.number() as usize], None,
                "cinematic entry must not even stamp a body-contact attempt");
        }
        if lost != 0 {
            assert_ne!(room.mem[brute.ai_state()], 3, "entry itself hurt the nearby hero at tick {tick}");
            assert!(matches!(room.mem[brute.action()], ACTION_STAND | ACTION_WALK),
                "only subsequent ordinary locomotion can touch-damage");
            assert_eq!(lost, 2, "entry inflicted an extra special hit");
            assert!(brute_contact_tick(&room, brute, previous), "not a native passive contact");
        }
    }
    println!("entry events: {heard:?}");
    assert_eq!(heard.len(), 4);
    assert!(heard[0].1.starts_with("BRSTEP") && heard[1].1.starts_with("BRSTEP"));
    assert_ne!(heard[0].1, heard[1].1);
    assert!(heard[0].0 < 5 && (10..16).contains(&heard[1].0));
    assert_eq!(heard[2].1, "BRSMIMP");
    assert!((54..60).contains(&heard[2].0));
    assert_eq!(heard[3].1, "BRROAR");
    assert!((91..97).contains(&heard[3].0));
    for (attack, wind, impact) in [(1, "BRSMWND", "BRSMIMP"), (2, "BRSWWND", "BRSWWOO")] {
        let (mut room, hero, brute) = brute_duel(5.5);
        let wind = room.file(wind, SDF_FILE_IS_RAW);
        let impact = room.file(impact, SDF_FILE_IS_RAW);
        room.sound.take_test_played();
        room.sound.stop_sounds();
        assert_ne!(room.call_for(brute, "DWBRFITE.START", &[attack]), 0);
        assert_eq!(room.sound.take_test_played().iter().filter(|&&file| file == wind).count(), 1);
        let mut heard_contact = Vec::new();
        let mut hit_tick = None;
        for tick in 0..100 {
            room.sound.stop_sounds();
            let hp = room.mem[hero.hits()];
            let previous = room.damage.hostile_contact_last[brute.number() as usize];
            room.run(1);
            let lost = hp.saturating_sub(room.mem[hero.hits()]);
            if lost != 0 {
                if brute_contact_tick(&room, brute, previous) {
                    assert!(hit_tick.is_some(), "passive damage cannot precede warned attack");
                    assert_eq!(lost, 2, "only body contact can follow a spent attack");
                } else {
                    assert!(hit_tick.replace(tick).is_none(), "second special attack damage");
                }
            }
            for sound in room.sound.take_test_played() {
                if sound == impact {
                    heard_contact.push(tick);
                }
            }
        }
        println!("attack {attack}: contact audio {heard_contact:?}, damage {hit_tick:?}");
        assert_eq!(heard_contact, vec![hit_tick.expect("attack must hit")]);
    }
}
// The sound trace records accepted native sound channels, not merely script calls.
fn brute_voice(room: &mut TestRoom, sounds: &[(&str, Ptr)]) -> Vec<String> {
    room.sound
        .take_test_played()
        .iter()
        .filter_map(|&file| sounds.iter().find(|(_, ptr)| *ptr == file).map(|(name, _)| name.to_string()))
        .collect()
}

#[test]
fn siege_brute_secondary_audio_events() {
    let (mut room, hero, brute) = brute_duel(25.0);
    let names = ["BRIDLE", "BRSTEP1", "BRSTEP2", "BRSTAG", "BRHURT1", "BRHURT2", "BRDEATH"];
    let sounds: Vec<_> = names.iter().map(|&name| (name, room.file(name, SDF_FILE_IS_RAW))).collect();
    let rest = room.place(brute);
    move_here(&mut room, hero, [0.0, 25.0]);
    room.mem.set(brute.goto(), rest);
    room.mem[brute.action()] = ACTION_STAND;
    room.mem[brute.default_action()] = ACTION_STAND;
    room.mem.set(brute.reload_left_timer(), 1);
    room.sound.stop_sounds();
    room.sound.take_test_played();
    let mut idle = Vec::new();
    for tick in 0..120 {
        room.run(1);
        idle.extend(brute_voice(&mut room, &sounds).into_iter().map(|name| (tick, name)));
        room.sound.stop_sounds();
    }
    println!("idle events: {idle:?}");
    assert_eq!(idle.len(), 1);
    assert_eq!(idle[0].1, "BRIDLE");
    assert!(idle[0].0 < 5);
    assert!(room.mem.get(brute.reload_left_timer()) > 200);

    room.mem.set(brute.goto(), [rest[0], rest[1] + 12.0]);
    let mut steps = Vec::new();
    for tick in 0..48 {
        room.run(1);
        steps.extend(brute_voice(&mut room, &sounds).into_iter().map(|name| (tick, name)));
        room.sound.stop_sounds();
    }
    println!("walking events: {steps:?}");
    assert!(steps.len() >= 3);
    assert!(steps.iter().all(|(_, name)| name.starts_with("BRSTEP")));
    for pair in steps.windows(2) {
        assert_ne!(pair[0].1, pair[1].1);
        assert!((10..=14).contains(&(pair[1].0 - pair[0].0)), "foot contacts are a 12-frame half-cycle");
    }

    // Real non-lethal hits send native EVENT_DAMAGED through the damage system.
    let stopped = room.place(brute);
    room.mem.set(brute.goto(), stopped);
    room.mem[brute.action()] = ACTION_STAND;
    room.mem[brute.default_action()] = ACTION_STAND;
    room.mem.set(brute.damage_timer(), 0);
    room.sound.take_test_played();
    room.sound.stop_sounds();
    let mut voices = Vec::new();
    let hp0 = room.mem[brute.hits()];
    for (i, delay) in [0, 1, 21, 21].into_iter().enumerate() {
        room.run(delay);
        room.sound.take_test_played();
        room.sound.stop_sounds();
        room.mem.set(brute.invincible_timer(), 0);
        room.damage_character(brute.number(), 0, 4, 0, TEAM_GOOD);
        let now = room.mem[brute.hits()];
        assert_eq!(now, hp0 - i as u8 - 1, "each light hit loses exactly 1 HP");
        assert_eq!(room.mem[brute.default_action()], ACTION_STUN as u8);
        let spoken = brute_voice(&mut room, &sounds);
        println!("damage hit={i}, HP={now}, voice={spoken:?}");
        voices.push(spoken);
    }
    assert_eq!(voices[0], ["BRSTAG"]);
    assert!(voices[1].is_empty(), "rapid follow-up must not spam voice");
    assert_eq!(voices[2].len(), 1);
    assert_eq!(voices[3].len(), 1);
    assert!(voices[2][0].starts_with("BRHURT") && voices[3][0].starts_with("BRHURT"));
    assert_ne!(voices[2][0], voices[3][0]);

    room.sound.stop_sounds();
    room.mem.set(brute.invincible_timer(), 0);
    damage(&mut room, brute);
    assert_eq!(room.mem[brute.hits()], 0);
    assert_eq!(brute_voice(&mut room, &sounds), ["BRDEATH"]);
    assert_eq!(room.mem[brute.charge()], 3);
    let mut repeated = Vec::new();
    for _ in 0..65 {
        room.run(1);
        repeated.extend(brute_voice(&mut room, &sounds));
        room.sound.stop_sounds();
    }
    assert!(repeated.is_empty(), "death vocalization is played once");
    assert!(!room.is_alive(brute));

    for dodge in [false, true] {
        let (mut room, hero, brute) = brute_duel(12.0);
        let names = ["BRCHROR", "BRRUN1", "BRRUN2", "BRCHIMP", "BRCHSTP"];
        let sounds: Vec<_> = names.iter().map(|&name| (name, room.file(name, SDF_FILE_IS_RAW))).collect();
        room.sound.take_test_played();
        room.sound.stop_sounds();
        assert_ne!(room.call_for(brute, "DWBRFITE.START", &[3]), 0);
        assert_eq!(brute_voice(&mut room, &sounds), ["BRCHROR"]);
        let mut heard = Vec::new();
        let mut hit_tick = None;
        for tick in 0..90 {
            if tick == 20 && dodge {
                move_here(&mut room, hero, [7.0, 12.0]);
            }
            room.sound.stop_sounds();
            let hp = room.mem[hero.hits()];
            let previous = room.damage.hostile_contact_last[brute.number() as usize];
            room.run(1);
            let lost = hp.saturating_sub(room.mem[hero.hits()]);
            if lost != 0 {
                if brute_contact_tick(&room, brute, previous) {
                    assert!(hit_tick.is_some(), "passive damage cannot precede warned rush");
                    assert_eq!(lost, 2, "only locomotion contact may follow the finished rush");
                } else {
                    assert!(hit_tick.replace(tick).is_none(), "rush special dealt damage twice");
                }
            }
            heard.extend(brute_voice(&mut room, &sounds).into_iter().map(|name| (tick, name)));
        }
        println!("charge dodge={dodge}, audio={heard:?}, damage={hit_tick:?}");
        assert_eq!(heard.iter().filter(|(_, name)| name == "BRRUN1").count(), 1);
        assert_eq!(heard.iter().filter(|(_, name)| name == "BRRUN2").count(), 1);
        let finish: Vec<_> = heard.iter().filter(|(_, name)| name == "BRCHIMP" || name == "BRCHSTP").collect();
        assert_eq!(finish.len(), 1, "charge impact and brake are mutually exclusive");
        if dodge {
            assert_eq!(finish[0].1, "BRCHSTP");
            assert_eq!(hit_tick, None);
            assert_eq!(room.hits_lost(hero), 0, "side escape misses special and passive touch");
        } else {
            assert_eq!(finish[0].1, "BRCHIMP");
            assert_eq!(Some(finish[0].0), hit_tick);
        }
    }
}

#[test]
fn siege_brute_selects_charge_with_native_ai_and_hits_on_contact() {
    let (mut room, hero, brute) = brute_duel(12.0);
    let start = room.place(brute);
    room.mem.set(brute.ai_timer(), 1);
    assert!(
        room.frames_until(45, |room| room.mem[brute.ai_state()] == 1 && room.mem[brute.charge()] == 1).is_some(),
        "native AI did not select a charge"
    );
    assert_eq!(room.hits_lost(hero), 0, "windup must warn before damage");
    assert!(room.frames_until(70, |room| room.hits_lost(hero) > 0).is_some(), "native charge failed to hit");
    let distance = room.place(brute)[Y] - start[Y];
    assert!(distance > 3.0 && distance < 16.0, "charge travel {distance}");
    let damage = room.hits_lost(hero);
    assert!(damage > 0 && damage <= 9);
    assert_eq!(room.mem[brute.charge()], 2, "the first native rush damage consumes its attack");
    assert_eq!(room.damage.hostile_contact_last[brute.number() as usize], None,
        "contact from locomotion did not substitute for the warned special");
    room.mem.set(brute.ai_timer(), 60000);
    assert_brute_only_passive_recovery(&mut room, brute, hero, 60);
}

#[test]
fn siege_native_waypoints_follow_courtyard_floor() {
    let (mut room, _hero) = new_map();
    let number = city(&mut room);
    enter(&mut room, number);
    let srf = room.file("MINESTN0", SDF_FILE_IS_SRF);
    let way = srf + room.sdf_read_unsigned_int(srf + SRF_WAYPOINT_OFFSET);
    let count = room.mem[way] as u32;
    assert!(count > 0, "fortress needs waypoints");
    let links = way + 2 + count * 4 + count * count;
    let num_links = room.sdf_read_unsigned_short(links);
    assert!(num_links >= count as u16 - 1);
    let turn = rotation(&mut room);
    let location = |id: u8| {
        let ptr = way + 2 + id as u32 * 4;
        rotate(
            [
                room.sdf_read_unsigned_short(ptr) as i16 as f32 / 256.,
                room.sdf_read_unsigned_short(ptr + 2) as i16 as f32 / 256.,
            ],
            turn,
        )
    };
    for i in 0..num_links as u32 {
        let from = location(room.mem[links + 2 + i * 2]);
        let to = location(room.mem[links + 3 + i * 2]);
        let length = (to[X] - from[X]).hypot(to[Y] - from[Y]);
        let samples = (length * 4.).ceil() as usize;
        let mut last = room.room_heightmap_height(room.common.roombuffer, from[X], from[Y]);
        for j in 1..=samples {
            let fraction = j as f32 / samples as f32;
            let p: [f32; 2] = std::array::from_fn(|axis| from[axis] + fraction * (to[axis] - from[axis]));
            let floor = room.room_heightmap_height(room.common.roombuffer, p[X], p[Y]);
            assert!((floor - last).abs() < 0.85, "blocked waypoint edge {i} at {p:?}: {last} -> {floor}");
            last = floor;
        }
    }
}

#[test]
fn siege_all_attackers_traverse_to_local_parties() {
    for count in [1usize, 2, 4] {
        if std::env::var("SIEGE_PARTY").ok().and_then(|s| s.parse::<usize>().ok()).is_some_and(|n| n != count) {
            continue;
        }
        let (mut room, first) = new_map();
        let mut heroes = vec![first];
        for i in 1..count {
            let hero = room.spawn("CPLAYER", [i as f32, 0.], TEAM_GOOD, 0);
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2 * i as u32, hero.number());
            room.input.player_device_type[i] = PLAYER_DEVICE_JOYSTICK_1;
            heroes.push(hero);
        }
        if std::env::var_os("SIEGE_MAGIC_PARTY").is_some() {
            for hero in &heroes {
                room.mem[hero.class()] = WIZARD_CLASS;
            }
        }
        let number = city(&mut room);
        enter(&mut room, number);
        // This is a movement/arrival fixture, not a survival-balance test.
        // Give every genuinely living hero the same durable target HP once
        // (200 is the native TestRoom target-dummy convention), before the
        // first wave. Do not heal/respawn any hero during or between waves.
        // Legacy direct bump damage ignores intimer; keep real damage,
        // wounds, knockback, collision, KO and death intact.
        for &hero in &heroes {
            assert!(room.is_alive(hero) && room.mem[hero.hits()] > 0);
            room.mem[hero.hits_max()] = 200;
            room.mem[hero.hits()] = 200;
        }
        for wave in 1..=5 {
            for (i, hero) in heroes.iter().copied().enumerate() {
                local_move(&mut room, hero, [9., (i as f32 - (count - 1) as f32 / 2.) * 5.]);
                room.mem.set(hero.invincible_timer(), 600);
            }
            wave_ready_for_party(&mut room, wave as usize + count + 1, &heroes);
            let attackers = enemies(&room);
            let mut closest = vec![f32::INFINITY; attackers.len()];
            for tick in 0..100 {
                for &hero in &heroes {
                    assert!(room.is_alive(hero) && room.mem[hero.hits()] > 0,
                        "party lost hero {} before wave {wave} movement tick {tick}", hero.number());
                    // Native damage reaction can shorten an existing intimer.
                    // Keep particle immunity targetable; no HP adjustments.
                    room.mem.set(hero.invincible_timer(), 600);
                }
                room.run(8);
                for &hero in &heroes {
                    assert!(room.is_alive(hero) && room.mem[hero.hits()] > 0,
                        "party lost hero {} during wave {wave} movement tick {tick}", hero.number());
                }
                for (i, attacker) in attackers.iter().copied().enumerate() {
                    let [x, y] = room.place(attacker);
                    for hero in heroes.iter().copied() {
                        let [hx, hy] = room.place(hero);
                        closest[i] = closest[i].min((x - hx).hypot(y - hy));
                    }
                }
            }
            println!("{count} players, wave {wave}, closest attacker distances {closest:?}");
            let turn = rotation(&mut room);
            for (i, attacker) in attackers.iter().copied().enumerate() {
                if closest[i] >= 16. {
                    let position = rotate(room.place(attacker), 0u16.wrapping_sub(turn));
                    let goto = rotate(room.mem.get(attacker.goto()), 0u16.wrapping_sub(turn));
                    let name = room.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + attacker.number() as u32 * 8, 8);
                    println!("blocked {:?} id {} position {position:?} goto {goto:?} action {} aistate {} timer {} target {}",
                        String::from_utf8_lossy(name), attacker.number(), room.mem[attacker.action()],
                        room.mem[attacker.ai_state()], room.mem.get(attacker.ai_timer()), room.mem.get(attacker.target()));
                }
            }
            assert!(closest.iter().all(|&distance| distance < 16.), "attacker was blocked: {closest:?}");
            clear_wave(&mut room);
            // Preserve party size with living players, not a forced roster.
            // Report consumed HP; never restore it before the next wave.
            let hp: Vec<_> = heroes.iter().map(|&h| room.mem[h.hits()]).collect();
            println!("{count} players, wave {wave}, party HP after clear {hp:?}");
            for &hero in &heroes {
                assert!(room.is_alive(hero) && room.mem[hero.hits()] > 0,
                    "party lost hero {} while clearing wave {wave}", hero.number());
            }
            // The champion's full native collapse precedes the victory commit.
            if wave == 5 {
                assert!(room.frames_until(150, |room| room.map.dwarf_siege.stage() == 5).is_some());
            }
            assert_eq!(room.map.dwarf_siege.stage(), wave);
        }
    }
}

#[test]
#[ignore = "offscreen native siege cinematic and physical controller review"]
fn dwarf_siege_cinematic_native_capture() {
    use crate::graphics::gl;
    assert!(std::env::var_os("SIEGE_CAPTURE").is_some());
    let (mut room, player) = new_map();
    capture_setup(&mut room);
    room.engine.play_game_active = true;
    room.input.player_device_type[0] = PLAYER_DEVICE_JOYSTICK_1;
    room.input.player_device_controls_active[0] = 1;
    room.input.player_device_button[0][..5].copy_from_slice(&[3, 2, 1, 4, 6]);
    room.input.mouse_is_elsewhere = true;
    let number = city(&mut room);
    enter(&mut room, number);
    room.run(45);
    let status = room.open_status(player);
    room.call_as(status.ptr(), "WSTATUS.OPENPANELS", &[status.ptr() as i32, player.ptr() as i32]);
    let guard = sentinel(&room).unwrap();
    let origin = room.place(guard);
    move_here(&mut room, player, [origin[0] + 3., origin[1]]);
    assert!(room.frames_until(100, |room| siege_dialogue(room, player) != NULL).is_some());

    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/siege-native-v6");
    let ui = |room: &mut TestRoom| {
        gl::skip(false);
        room.gl_load_matrix(WINDOW_CAMERA_MATRIX);
        display_zbuffer_off();
        display_texture_on();
        display_blend_trans();
        room.windows_update();
    };
    let press = |room: &mut TestRoom, button: usize| {
        room.input.joystick_button_down[0][button] = true;
        room.input.joystick_button_pressed[0][button] = true;
        ui(room);
        room.input.joystick_button_down[0][button] = false;
        room.input.joystick_button_pressed[0][button] = false;
        for _ in 0..8 {
            ui(room);
        }
    };
    let turn = rotation(&mut room);
    let local = rotate(origin, 0u16.wrapping_sub(turn));
    let cam = [local[0], local[1], -12.];
    let entry_yaw = if local[1] > 0. { 32768 } else { 0 };
    capture_view(&mut room, "cinematic-dialogue-world", "entry", cam, entry_yaw, 7000, 24.);
    ui(&mut room);
    ui(&mut room);
    crate::playtest::drawing::save_picture(dir.join("cinematic-dialogue.bmp").to_str().unwrap()).unwrap();
    let panel = siege_dialogue(&room, player);
    assert_eq!(room.focused_item_for_test(0, panel), Some(10));
    press(&mut room, 1);
    assert_eq!(siege_dialogue(&room, player), NULL);
    assert_eq!(room.map.dwarf_siege.warning(), 0);
    assert!(enemies(&room).is_empty());

    local_move(&mut room, player, [6., 0.]);
    room.run(35);
    move_here(&mut room, player, [origin[0] + 3., origin[1]]);
    assert!(room.frames_until(100, |room| siege_dialogue(room, player) != NULL).is_some());
    ui(&mut room);
    ui(&mut room);
    let panel = siege_dialogue(&room, player);
    press(&mut room, 23);
    assert_eq!(room.focused_item_for_test(0, panel), Some(11));
    press(&mut room, 1);
    assert_eq!(room.map.dwarf_siege.warning(), 1);
    for _ in 0..9 {
        room.run(25);
        if let Some(guard) = sentinel(&room) {
            let p = rotate(room.place(guard), 0u16.wrapping_sub(turn));
            let guard_yaw = if p[0] > 20. { 49152 } else { entry_yaw };
            capture_view(
                &mut room,
                &format!("cinematic-guard-{}", p[0] as i32),
                "walk",
                [p[0], p[1], -12.],
                guard_yaw,
                7000,
                24.,
            );
        }
    }
    assert!(room.frames_until(1200, |room| room.map.dwarf_siege.warning() == 2).is_some());
    local_move(&mut room, player, [6., 0.]);
    for wave in 1..=5 {
        room.mem.set(player.invincible_timer(), 1000);
        if wave == 1 || wave == 2 || wave == 4 {
            assert!(room.frames_until(550, |room| !enemies(room).is_empty()).is_some());
            let first = enemies(&room)[0];
            let p = rotate(room.place(first), 0u16.wrapping_sub(turn));
            let gate_yaw = if p[1] > 0. { 32768 } else { 0 };
            capture_view(
                &mut room,
                &format!("cinematic-wave-{wave}-entry"),
                "portal",
                [p[0], p[1], -12.],
                gate_yaw,
                7500,
                26.,
            );
            room.run(45);
            let p = rotate(room.place(first), 0u16.wrapping_sub(turn));
            let gate_yaw = if p[1] > 0. { 32768 } else { 0 };
            capture_view(
                &mut room,
                &format!("cinematic-wave-{wave}-entry-moving"),
                "portal",
                [p[0], p[1], -12.],
                gate_yaw,
                7500,
                26.,
            );
        }
        wave_ready(&mut room, wave as usize + 2);
        if wave == 5 {
            capture_view(&mut room, "cinematic-victory-00", "shop", [-16.2, 27.8, -11.0], 16384, 6000, 21.);
        }
        clear_wave(&mut room);
        if wave == 5 {
            assert!(room.frames_until(150, |room| room.map.dwarf_siege.stage() == 5).is_some());
        }
        assert_eq!(room.map.dwarf_siege.stage(), wave);
    }
    assert!(room.map.dwarf_siege.victory_clock() >= 0);
    for clock in [2, 4, 6, 8, 10, 14, 20, 30, 40] {
        if room.map.dwarf_siege.victory_clock() < 0 {
            break;
        }
        assert!(room
            .frames_until(150, |room| {
                room.map.dwarf_siege.victory_clock() >= clock || room.map.dwarf_siege.victory_clock() < 0
            })
            .is_some());
        capture_view(
            &mut room,
            &format!("cinematic-victory-{clock:02}"),
            "shop",
            [-16.2, 27.8, -11.0],
            16384,
            6000,
            21.,
        );
        if clock >= 14 {
            capture_view(
                &mut room,
                &format!("cinematic-victory-{clock:02}"),
                "residents",
                [-6., 21., -11.5],
                16384,
                8500,
                34.,
            );
        }
    }
    assert!(room.frames_until(1200, |room| room.map.dwarf_siege.victory_clock() < 0).is_some());
    assert!(residents(&room).iter().all(|&r| room.mem[r.alpha()] == 255));
    assert_eq!(room.call("DWFQUEST.CLOSED", &[]), 0);
    capture_view(&mut room, "cinematic-victory-finished", "shop", [-16.2, 27.8, -11.0], 16384, 6000, 21.);
    capture(&mut room, "cinematic-victory-complete");
}

#[test]
fn siege_guarding_only_is_suppressed_during_reinforcement_march() {
    // A normal Porc outside the siege retains its real shield decision
    // against a distant, facing Wizard.
    let mut normal = TestRoom::new();
    let wizard = normal.spawn_player([0., 20.], WIZARD_CLASS);
    let porc = normal.spawn("CPORC", [0., 0.], TEAM_MONSTER, 128);
    normal.mem.set(wizard.spin(), 49152);
    normal.character_bone_frame_all();
    assert_eq!(normal.call("DWFQUEST.MARCHING", &[porc.ptr() as i32, wizard.ptr() as i32]), 0);

    let (mut room, player) = new_map();
    room.mem[player.class()] = WIZARD_CLASS;
    let city = city(&mut room);
    enter(&mut room, city);
    trigger_sentinel(&mut room, player);
    local_move(&mut room, player, [6., 0.]);
    let controller = room.particles("PDWFSIEG")[0];
    assert_eq!(room.call_as(controller.ptr(), "PDWFSIEG.ATTACKER", &[4, 0]), 1);
    let reinforcement = enemies(&room)[0];
    assert_eq!(room.call("DWFQUEST.MARCHING", &[reinforcement.ptr() as i32, player.ptr() as i32]), 1);
    let ordinary = room.spawn("CPORC", [0., 0.], TEAM_MONSTER, 128);
    local_move(&mut room, ordinary, [6., -24.]);
    local_move(&mut room, player, [9., -7.5]);
    let turn = rotation(&mut room);
    room.mem.set(ordinary.spin(), turn.wrapping_add(16384));
    room.mem.set(player.spin(), turn.wrapping_add(49152));
    room.mem[ordinary.action()] = ACTION_STAND;
    room.mem[ordinary.default_action()] = ACTION_STAND;
    room.mem[player.default_action()] = ACTION_STAND;
    room.character_bone_frame_all();
    assert_eq!(room.call("DWFQUEST.MARCHING", &[ordinary.ptr() as i32, player.ptr() as i32]), 0);
    // Same actual lane and threat direction where reinforcement shield camping
    // was observed: this unmarked ordinary Porc must still choose the guard.
    let mut guarded = false;
    for _ in 0..128 {
        room.think(ordinary);
        if room.mem.get(ordinary.ai_timer()) >= 150 {
            guarded = true;
            break;
        }
    }
    assert!(
        guarded,
        "ordinary Porc still chooses its shield against distant magic users (timer {}, target {})",
        room.mem.get(ordinary.ai_timer()),
        room.mem.get(ordinary.target())
    );
    let [x, y] = room.place(reinforcement);
    move_here(&mut room, player, [x + 3., y]);
    assert_eq!(room.call("DWFQUEST.MARCHING", &[reinforcement.ptr() as i32, player.ptr() as i32]), 0);
    local_move(&mut room, player, [6., 0.]);
    local_move(&mut room, reinforcement, [11., 8.]);
    assert_eq!(room.call("DWFQUEST.MARCHING", &[reinforcement.ptr() as i32, player.ptr() as i32]), 0);
}

#[test]
fn siege_residents_walk_out_of_real_recesses_before_shops_open() {
    let (mut room, player) = new_map();
    let number = city(&mut room);
    enter(&mut room, number);
    trigger_sentinel(&mut room, player);
    local_move(&mut room, player, [6., 0.]);
    for wave in 1..=5 {
        room.mem.set(player.invincible_timer(), 1000);
        wave_ready(&mut room, wave as usize + 2);
        clear_wave(&mut room);
        if wave == 5 {
            assert!(room.frames_until(150, |room| room.map.dwarf_siege.stage() == 5).is_some());
        }
    }
    assert!(room.map.dwarf_siege.victory_clock() >= 0);
    let people = residents(&room);
    assert_eq!(people.len(), 10);
    let turn = rotation(&mut room);
    let mut last: Vec<Option<[f32; 2]>> = vec![None; people.len()];
    let mut traveled = vec![0.; people.len()];
    let mut cheered = vec![false; people.len()];
    let mut seen = vec![false; people.len()];
    for _ in 0..1200 {
        let playing = room.map.dwarf_siege.victory_clock() >= 0;
        if playing {
            assert_eq!(room.call("DWFQUEST.CLOSED", &[]), 1, "shops are still waiting for the presentation");
        }
        for (i, &resident) in people.iter().enumerate() {
            let position = room.place(resident);
            if room.mem[resident.alpha()] == 255 {
                if let Some(previous) = last[i] {
                    let step = (position[0] - previous[0]).hypot(position[1] - previous[1]);
                    assert!(step < 1.5, "resident teleported during its visible exit: {step}");
                    traveled[i] += step;
                } else {
                    let [x, y] = rotate(position, 0u16.wrapping_sub(turn));
                    assert!(
                        ((x + 17.4).abs() < 1.5 || (x - 27.4).abs() < 1.5)
                            && ((y - 27.8).abs() < 2. || (y - 28.95).abs() < 2. || (y + 29.5).abs() < 2.),
                        "resident appeared away from its real doorway {x},{y}"
                    );
                    seen[i] = true;
                }
                last[i] = Some(position);
            }
            if room.mem[resident.ai_state()] == 24 {
                cheered[i] = true;
            }
        }
        if !playing {
            break;
        }
        room.run(1);
    }
    assert_eq!(room.map.dwarf_siege.victory_clock(), -1);
    assert_eq!(room.call("DWFQUEST.CLOSED", &[]), 0);
    assert!(seen.iter().all(|&yes| yes), "every resident emerges");
    assert!(traveled.iter().all(|&distance| distance > 4.), "walking distances {traveled:?}");
    assert!(cheered.iter().all(|&yes| yes), "every resident finishes its celebration {cheered:?}");
    println!("ten resident exits walked {traveled:?} feet");
}

#[test]
#[ignore = "native HUD screenshots of the actual final siege wave"]
fn encounter_native_siege_brute_and_horde_capture() {
    use crate::graphics::camera::Camera;
    let (mut room, player) = new_map();
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/encounter-native");
    std::fs::create_dir_all(&output).unwrap();
    let inputs = output.join("siege-hud-input.txt");
    let frames = output.join("siege-hud-frames.txt");
    std::fs::write(&inputs, "seed 17\n999 end\n").unwrap();
    playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    room.engine.play_game_active = true;
    assert!(room.display_setup((1280, 720), false));
    room.display_load_all_textures();
    playtest::stop_recording_for_benchmark();
    room.display.line_mode = 3;
    room.display.volumetric_shadows_on = true;
    // A checkpoint at the start of the final wave; the five-wave test separately exercises the entire siege.
    for wave in 1..=4 {
        assert!(room.map.dwarf_siege.advance(wave));
    }
    let number = city(&mut room);
    enter(&mut room, number);
    let status = room.file("WSTATUS", SDF_FILE_IS_RUN);
    let width = room.display.virtual_x;
    let ypos = 300.0 - 3.0 * room.script.script_window_scale;
    room.obj_spawn(WINDOW, width * 0.5, ypos, 0.0, status, 65535);
    local_move(&mut room, player, [6.0, 0.0]);
    room.mem.set(player.invincible_timer(), 600);
    wave_ready(&mut room, 7);
    room.run(120);
    let brute = brute_in(&room).unwrap();
    let picture = |room: &mut TestRoom, name: &str, actor: Character| {
        use crate::graphics::gl;
        let [x, y] = room.place(actor);
        let z = room.mem.get(actor.z());
        for _ in 0..2 {
            room.character_bone_frame_all();
            gl::skip(false);
            room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[44, 40, 35]);
            display_zbuffer_write_on();
            room.display_clear_buffers();
            let turn = 10000u16.wrapping_sub(rotation(room));
            room.display_look_from(&Camera {
                turn: [turn, 12500],
                turn_add: [0; 2],
                distance: 30.,
                wanted_distance: 30.,
                target: [x, y, z + 2.],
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
            display_cull_on();
            room.encounter_draw();
            room.windows_update();
        }
        playtest::drawing::save_picture(output.join(name).to_str().unwrap()).unwrap();
    };
    assert!(room.encounter_wave_health().unwrap().remaining > 0);
    picture(&mut room, "siege-horde-wave5.bmp", player);
    for enemy in enemies(&room) {
        if enemy == brute {
            continue;
        }
        room.obj_destroy(enemy.ptr());
    }
    room.mem[brute.hits()] /= 2;
    room.encounter_sync();
    assert_eq!(room.encounter_wave_health().unwrap().remaining, 0);
    assert_eq!(room.encounter_boss_health().len(), 1);
    picture(&mut room, "siege-brute-boss.bmp", brute);
}

#[test]
fn siege_wave_two_all_attackers_reach_courtyard_around_lift_and_tracks() {
    let (mut room, hero) = new_map();
    let number = city(&mut room);
    enter(&mut room, number);
    trigger_sentinel(&mut room, hero);
    local_move(&mut room, hero, [18.,6.]);
    // Native acquisition excludes timers >= 1000. Keep the hero damage-immune
    // but visible to the actual hostile AI and refresh that protection below.
    room.mem.set(hero.invincible_timer(), 600);
    wave_ready(&mut room, 3);
    clear_wave(&mut room);
    assert_eq!(room.map.dwarf_siege.stage(), 1);
    local_move(&mut room, hero, [19.,7.]);
    room.mem.set(hero.invincible_timer(), 600);
    wave_ready(&mut room, 4);
    let attackers = enemies(&room);
    assert_eq!(attackers.len(), 4);
    for &enemy in &attackers {
        // Particle-spawned reinforcements bypass the normal SRF AI wake hook.
        // A zero countdown means AIScript is disabled forever, not scheduled.
        assert!(room.mem.get(enemy.ai_timer()) > 0 || room.mem.get(enemy.rider()) < MAX_CHARACTER,
            "siege attacker {} spawned without active AI", enemy.number());
    }
    let [hx,hy] = room.place(hero);
    let turn = rotation(&mut room);
    let unrotate = |p: [f32; 2]| rotate(p, 0u16.wrapping_sub(turn));
    let mut closest = vec![f32::INFINITY; attackers.len()];
    let mut acquired = vec![false; attackers.len()];
    println!("siege hero {} local {:?} z={} flags={} team={} act={} alpha={} inv={}",
        hero.number(), unrotate([hx,hy]), room.mem.get(hero.z()), room.mem.get(hero.flags()),
        room.mem[hero.team()], room.mem[hero.action()], room.mem[hero.alpha()], room.mem.get(hero.invincible_timer()));
    for block in 0..130 {
        room.mem.set(hero.invincible_timer(), 600);
        room.run(10);
        for (i, &enemy) in attackers.iter().enumerate() {
            assert!(room.is_alive(enemy) && room.mem[enemy.hits()] > 0, "wave attacker disappeared");
            let [x,y] = room.place(enemy);
            closest[i] = closest[i].min((hx-x).hypot(hy-y));
            acquired[i] |= room.mem.get(enemy.target()) == hero.number();
            if block % 10 == 0 || block == 129 {
                println!("siege tick {} actor {} p={:?} goto={:?} z={} target={} state={} ai={} action={}/{}",
                    block*10, enemy.number(), unrotate([x,y]), unrotate(room.mem.get(enemy.goto())),
                    room.mem.get(enemy.z()), room.mem.get(enemy.target()), room.mem[enemy.ai_state()],
                    room.mem.get(enemy.ai_timer()), room.mem[enemy.action()], room.mem[enemy.default_action()]);
            }
        }
        if closest.iter().all(|&d| d < 10.0) && acquired.iter().all(|&a| a) { break; }
    }
    if closest.iter().any(|&d| d >= 10.0) {
        // Ask the actual production route function about the stalled actor
        // and the original player target, without modifying its live goto.
        for &enemy in &attackers {
            let stack = room.mem.enter();
            let to = room.mem.alloca(8);
            let out = room.mem.alloca(8);
            room.mem.set_floats(to, &[hx,hy]);
            room.mem.set_floats(out, &[hx,hy]);
            let data = room.common.roombuffer;
            let result = room.dwarf_siege_findpath(data, enemy.position().ptr(), to, out, enemy);
            let next = room.mem.floats::<2>(out);
            room.mem.leave(stack);
            println!("stalled actor {} native route={result:?} next={:?} pos={:?} target={} hero act={} flags={} hp={} inv={}",
                enemy.number(), unrotate(next), unrotate(room.place(enemy)), room.mem.get(enemy.target()),
                room.mem[hero.action()], room.mem.get(hero.flags()), room.mem[hero.hits()], room.mem.get(hero.invincible_timer()));
        }
    }
    assert!(closest.iter().all(|&d| d < 10.0), "stalled wave two attackers: {closest:?}");
    assert!(acquired.iter().all(|&a| a), "wave two monsters did not actually acquire hero: {acquired:?}");
    assert_eq!(room.map.dwarf_siege.stage(), 1, "pathing did not alter wave completion");
}

/// The central circular prize platform is the actual player position from the
/// manual report. The old off-center [19,7] fixture never traversed its rim.
/// Evaluate both physical approaches and actual hostile movement with the
/// native actor collision, AI, warded player bodies, and reinforcement gates.
#[test]
fn siege_real_grate_walkable_from_both_portals_and_pursued_by_all_party_sizes() {
    for count in [1usize, 2, 4] {
        let (mut room, first) = new_map();
        let mut heroes = vec![first];
        for i in 1..count {
            let hero = room.spawn("CPLAYER", [i as f32 * 2.0, 0.], TEAM_GOOD, 0);
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, hero.number());
            room.input.player_device_type[i] = PLAYER_DEVICE_JOYSTICK_1 + i as u8 - 1;
            heroes.push(hero);
        }
        let number = city(&mut room);
        enter(&mut room, number);
        trigger_sentinel(&mut room, first);
        let turn = rotation(&mut room);
        let center = rotate([-0.421875, 0.56640625], turn);
        let data = room.common.roombuffer;
        let top = room.room_heightmap_height(data, center[0], center[1]);
        assert!((top + 11.27734375).abs() < 0.1, "the actual grate top must remain unchanged");
        // Full-width native passage from each interior gate landing. Include
        // the Wuff, Porc, and a larger attacker footprint, not point rays.
        for side in [-1., 1.] {
            for radius in [2., 2.4, 3.] {
                let start = rotate([6., side * 24.], turn);
                assert!(room.dwarf_siege_clear_route(data, start, center, radius),
                    "native grate approach from gate side {side} blocked for radius {radius}");
            }
        }
        for &hero in &heroes {
            assert!(room.is_alive(hero) && room.mem[hero.hits()] > 0);
            room.mem[hero.hits_max()] = 200;
            room.mem[hero.hits()] = 200;
            room.mem.set(hero.invincible_timer(), 600);
        }
        // Wave 1 attacks from the north, wave 2 from the south. Both must
        // actually acquire players standing on the raised central grate.
        for wave in 1..=2 {
            let places = [[-2., -1.5], [2., 2.], [-2., 2.], [2., -1.5]];
            for (i, &hero) in heroes.iter().enumerate() {
                local_move(&mut room, hero, if count == 1 { [-0.42, 0.57] } else { places[i] });
                room.mem.set(hero.invincible_timer(), 600);
            }
            wave_ready_for_party(&mut room, wave + count + 1, &heroes);
            let attackers = enemies(&room);
            let mut closest = vec![f32::INFINITY; attackers.len()];
            let mut acquired = vec![false; attackers.len()];
            let mut near_grate = vec![f32::INFINITY; attackers.len()];
            let mut highest = vec![f32::NEG_INFINITY; attackers.len()];
            for _ in 0..160 {
                for &hero in &heroes {
                    assert!(room.is_alive(hero) && room.mem[hero.hits()] > 0,
                        "test party member {} was defeated before pursuit", hero.number());
                    room.mem.set(hero.invincible_timer(), 600);
                }
                room.run(8);
                for (i, &enemy) in attackers.iter().enumerate() {
                    assert!(room.is_alive(enemy) && room.mem[enemy.hits()] > 0);
                    let [x,y] = room.place(enemy);
                    near_grate[i] = near_grate[i].min((x-center[0]).hypot(y-center[1]));
                    highest[i] = highest[i].max(room.mem.get(enemy.floor_z()));
                    let target = room.mem.get(enemy.target());
                    for &hero in &heroes {
                        let [hx,hy] = room.place(hero);
                        closest[i] = closest[i].min((hx-x).hypot(hy-y));
                        acquired[i] |= target == hero.number();
                    }
                }
                if closest.iter().all(|&d| d < 8.) && acquired.iter().all(|&a| a)
                    && near_grate.iter().all(|&d| d < 10.) && highest.iter().all(|&z| z > top - 1.0)
                {
                    break;
                }
            }
            println!("grate pursuit party {count} wave {wave}: nearest {closest:?}, center {near_grate:?}, floor {highest:?}, targets acquired {acquired:?}");
            for (i, &enemy) in attackers.iter().enumerate() {
                assert!(closest[i] < 8. && near_grate[i] < 10. && acquired[i] && highest[i] > top - 1.0,
                    "attacker {} stuck before reaching the actual grate, local {:?}, goto {:?}, floor {}",
                    enemy.number(), rotate(room.place(enemy), 0u16.wrapping_sub(turn)),
                    rotate(room.mem.get(enemy.goto()), 0u16.wrapping_sub(turn)), highest[i]);
            }
            assert_eq!(room.map.dwarf_siege.stage(), wave as i32 - 1);
            clear_wave(&mut room);
            assert_eq!(room.map.dwarf_siege.stage(), wave as i32);
        }
    }
}