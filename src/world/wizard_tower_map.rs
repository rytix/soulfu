// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! The Wizard Tower is one mandatory ascending chain. Exact authored lower/upper
//! wall IDs keep every entrance facing the right landing and boss reward exits.
use crate::prelude::*;
use crate::world::forest_map::best_wall;

pub(crate) const AREA_WIZARD_TOWER: u8 = 13;
const AREA_ABYSS_1: u8 = 7;
const TOWER: [(&str, u8, u8); 13] = [
    ("WIZAPP0", 2, 11),
    ("WIZTWN0", 2, 47),
    ("WIZSCR00", 2, 35),
    ("WIZLAB00", 35, 2),
    ("WIZRUN00", 41, 2),
    ("WIZBOSS0", 4, 15),
    ("WIZCITY0", 2, 18),
    ("WIZARC00", 2, 36),
    ("WIZAVY00", 33, 2),
    ("WIZREL00", 2, 34),
    ("WIZAST00", 41, 2),
    ("WIZBOSS1", 4, 15),
    ("ABYSSST0", 13, 2),
];
const ROTATIONS: [f32; 5] = [0., 0.24, -0.24, 0.48, -0.48];
const DIRECTIONS: [f32; 7] = [0., 0.22, -0.22, 0.44, -0.44, 0.60, -0.60];
const DISTANCES: [f32; 4] = [260., 320., 400., 480.];

struct TowerSearch {
    first: u16,
    from: u16,
    tries: usize,
}
impl Game {
    /// The Tower has short authored gate aprons, unlike the legacy hallways.
    pub(crate) fn wizard_tower_current(&self) -> bool {
        self.map.map_current_room < self.map.num_map_room
            && self.mem[MAP_ROOM_DATA + self.map.map_current_room as u32 * 40 + 31] == AREA_WIZARD_TOWER
    }

    /// Add all twelve Tower rooms and the original Abyss stair atomically.
    /// A failed plan never leaves partial rooms or extra links behind.
    pub fn wizard_tower_add(&mut self, from: u16) -> bool {
        let first = self.map.num_map_room;
        if from >= first || first as usize + TOWER.len() > MAX_MAP_ROOM as usize {
            return false;
        }
        let mut search = TowerSearch { first, from, tries: 4000 };
        let ok = self.wizard_tower_place(from, 0, &mut search);
        if !ok {
            while self.map.num_map_room > first {
                self.map_remove_room();
            }
        }
        ok
    }

    fn wizard_tower_place(&mut self, parent: u16, index: usize, search: &mut TowerSearch) -> bool {
        if index == TOWER.len() {
            return !self.forest_ways_are_blocked(search.from);
        }
        if search.tries == 0 {
            return false;
        }
        let (name, incoming, outgoing) = TOWER[index];
        let file = self.sdf_find_filetype(name, SDF_FILE_IS_SRF);
        if file == NULL {
            return false;
        }
        let srf = self.sdf_index_get_data(file);
        let doors = self.forest_door_walls(srf);
        let Some(entrance) = doors.iter().find(|d| d.number == incoming) else { return false };
        let angle_in = entrance.way[1].atan2(entrance.way[0]);
        let p = MAP_ROOM_DATA + parent as u32 * 40;
        let origin = [4, 6].map(|i| (self.mem.u16(p + i) as f32 - 32768.) * 10.);
        let available = self.forest_open_doors(parent);
        if available.is_empty() {
            return false;
        }
        // Most radial rooms have entrances and exits on the same side. Plan
        // both gate directions together so successive U-turns spread outwards
        // instead of looping around the same small patch of the automap.
        let initial = MAP_ROOM_DATA + search.from as u32 * 40;
        let center = [4, 6].map(|i| (self.mem.u16(initial + i) as f32 - 32768.) * 10.);
        let radial = (origin[1] - center[1]).atan2(origin[0] - center[0]);
        let departure = doors.iter().find(|d| d.number == outgoing);
        let mut options = vec![];
        for axis in available {
            let outward = if index == 0 { axis } else { radial };
            for offset in DIRECTIONS {
                let angle = axis + offset;
                let (sin, cos) = angle.sin_cos();
                for tilt in ROTATIONS {
                    let turn = angle + PI - angle_in + tilt;
                    let rotation = (turn * (65536. / (2. * PI))).round() as i32 as u16;
                    if best_wall(&doors, rotation, [-cos, -sin], &[]) != Some(incoming) {
                        continue;
                    }
                    let next = departure.map_or(angle, |d| d.way[1].atan2(d.way[0]) + turn);
                    let score = (angle - outward).cos() + 1.4 * (next - outward).cos();
                    options.push((score, rotation, sin, cos));
                }
            }
        }
        options.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, rotation, sin, cos) in options {
            for distance in DISTANCES {
                if search.tries == 0 {
                    return false;
                }
                search.tries -= 1;
                let xy = [
                    ((origin[0] + cos * distance) / 10.).round() * 10.,
                    ((origin[1] + sin * distance) / 10.).round() * 10.,
                ];
                // Avoid an excessively long return corridor or wrapping
                // coordinates. Native overlap checks remain authoritative.
                if xy.iter().any(|v| v.abs() > 30000.) {
                    continue;
                }
                let flags = match index {
                    0 => MAP_ROOM_FLAG_OUTSIDE,
                    5 | 11 => MAP_ROOM_FLAG_BOSS,
                    6 => MAP_ROOM_FLAG_TOWN,
                    12 => MAP_ROOM_FLAG_DUAL_LEVEL,
                    _ => 0,
                };
                let area = if index == 12 { AREA_ABYSS_1 } else { AREA_WIZARD_TOWER };
                let seed = self.random_number();
                let difficulty = if index == 0 || index == 6 {
                    0
                } else {
                    self.map.map_add_difficulty.saturating_add(1 + self.random_number() % 50)
                };
                let room = search.first + index as u16;
                if self.map_add_room(
                    srf,
                    xy[0],
                    xy[1],
                    rotation,
                    seed,
                    0,
                    self.map.map_add_level,
                    self.map.map_add_flags | flags,
                    difficulty,
                    area,
                    parent,
                    0,
                ) {
                    let incoming_ok = self.mem[MAP_ROOM_DATA + room as u32 * 40 + 24] == incoming;
                    let outgoing_ok = index == 0
                        || (0..5).any(|i| {
                            self.mem.u16(p + 14 + i * 2) == room && self.mem[p + 24 + i] == TOWER[index - 1].2
                        });
                    if incoming_ok
                        && outgoing_ok
                        && !self.forest_ways_are_blocked(search.from)
                        && self.wizard_tower_place(room, index + 1, search)
                    {
                        return true;
                    }
                    self.map_remove_room();
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::test_room::TestRoom;

    fn links(r: &TestRoom, room: u16) -> Vec<(u16, u8)> {
        let p = MAP_ROOM_DATA + room as u32 * 40;
        (0..5)
            .filter_map(|i| {
                let next = r.mem.u16(p + 14 + i * 2);
                (next < r.map.num_map_room).then(|| (next, r.mem[p + 24 + i]))
            })
            .collect()
    }

    fn check_chain(r: &mut TestRoom, first: u16, previous: u16) {
        for (index, (name, lower, upper)) in TOWER.into_iter().enumerate() {
            let room = first + index as u16;
            assert_eq!(r.map_get(room as i32, MAP_ROOM_SRF), Some(r.file(name, SDF_FILE_IS_SRF) as i32));
            let prev = if index == 0 { previous } else { room - 1 };
            let neighbors = links(r, room);
            assert!(neighbors.contains(&(prev, lower)), "{name} wrong arrival wall {neighbors:?}");
            if index + 1 < TOWER.len() {
                assert_eq!(neighbors.len(), 2);
                assert!(neighbors.contains(&(room + 1, upper)), "{name} wrong exit wall {neighbors:?}");
            }
            if index < 12 {
                assert_eq!(r.map_get(room as i32, MAP_ROOM_AREA), Some(AREA_WIZARD_TOWER as i32));
            }
        }
    }

    #[test]
    fn wizard_tower_24_seed_chain() {
        let mut r = TestRoom::new();
        for seed in 0..24 {
            r.map_clear();
            r.random_setup(seed * 77 + 1);
            let mine = r.file("MINESTN0", SDF_FILE_IS_SRF);
            assert!(r.map_add_room(
                mine,
                0.,
                0.,
                (seed as u16).wrapping_mul(5000),
                1,
                0,
                7,
                MAP_ROOM_FLAG_TOWN,
                0,
                6,
                u16::MAX,
                0
            ));
            r.map.map_add_level = 8;
            r.map.map_add_area = AREA_WIZARD_TOWER;
            let started = std::time::Instant::now();
            assert!(r.wizard_tower_add(0), "seed {seed}");
            assert_eq!(r.map.num_map_room, 14);
            check_chain(&mut r, 1, 0);
            println!("seed {seed}: all 13 exact links PASS in {:?}", started.elapsed());
        }
    }

    #[test]
    fn wizard_tower_full_native_campaign_order() {
        let mut r = TestRoom::new();
        r.call("MAPGEN.SETUP", &[]);
        let first = (0..r.map.num_map_room)
            .find(|&room| r.map_get(room as i32, MAP_ROOM_AREA) == Some(AREA_WIZARD_TOWER as i32))
            .unwrap();
        let mine = links(&r, first).into_iter().find(|(n, _)| *n < first).unwrap().0;
        assert_eq!(r.map_get(mine as i32, MAP_ROOM_SRF), Some(r.file("MINESTN0", SDF_FILE_IS_SRF) as i32));
        check_chain(&mut r, first, mine);
        assert_eq!(
            (0..r.map.num_map_room)
                .filter(|&n| r.map_get(n as i32, MAP_ROOM_AREA) == Some(AREA_WIZARD_TOWER as i32))
                .count(),
            12
        );
        assert_eq!((0..r.map.num_map_room).filter(|&n| r.map_get(n as i32, MAP_ROOM_AREA) == Some(12)).count(), 22);
    }

    fn actors(r: &TestRoom, name: &str) -> Vec<Character> {
        let script = r.file(name, SDF_FILE_IS_RUN);
        (0..MAX_CHARACTER as u32)
            .map(Character::nth)
            .filter(|ch| r.is_alive(*ch) && r.object.main_character_script_start[ch.number() as usize] == script)
            .collect()
    }
    fn party(r: &mut TestRoom, count: usize) -> Vec<Character> {
        let h: Vec<_> = (0..count).map(|i| r.spawn_player([i as f32 * 2., 0.], 1)).collect();
        for (i, ch) in h.iter().enumerate() {
            r.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, ch.number());
            r.input.player_device_type[i] = PLAYER_DEVICE_KEYBOARD;
            r.mem[ch.hits_max()] = 200;
            r.mem[ch.hits()] = 200;
        }
        h
    }
    fn entry(r: &mut TestRoom, from: u16, to: u16) {
        r.call("MAPGEN.SETCURRENTROOM", &[from as i32]);
        r.call("CDOOR.CHANGEROOM", &[to as i32, 0]);
        assert_eq!(r.map.map_current_room, to);
    }
    fn gate(r: &TestRoom, room: u16, next: u16) -> Character {
        let data = MAP_ROOM_DATA + room as u32 * 40;
        let slot = (0..5).find(|i| r.mem.u16(data + 14 + i * 2) == next).unwrap() as u8;
        *actors(r, "CDOOR").iter().find(|c| r.mem[c.equip_colors(0)] & 15 == slot).unwrap()
    }
    #[test]
    fn wizard_tower_campaign_all_actual_arrivals_and_gates() {
        for count in [1, 2, 4] {
            let mut r = TestRoom::new();
            r.call("MAPGEN.SETUP", &[]);
            let first = (0..r.map.num_map_room)
                .find(|&n| r.map_get(n as i32, MAP_ROOM_AREA) == Some(AREA_WIZARD_TOWER as i32))
                .unwrap();
            for i in [5, 11] {
                r.mem[MAP_ROOM_DATA + (first as u32 + i) * 40 + 32] |= 1;
            }
            let heroes = party(&mut r, count);
            for number in first..first + 12 {
                for (from, _) in links(&r, number) {
                    // A direct jump to the source is only a fixture setup. Do
                    // not carry NPC room-object IDs from a different room into
                    // a boss's live defeat check (object 0 belongs to that boss).
                    if r.map.map_current_room != from {
                        let stale: Vec<_> = (0..MAX_CHARACTER as u32)
                            .map(Character::nth)
                            .filter(|ch| r.is_alive(*ch) && r.mem[ch.team()] != TEAM_GOOD)
                            .collect();
                        for ch in stale {
                            r.obj_destroy(ch.ptr());
                        }
                    }
                    entry(&mut r, from, number);
                    r.run(2);
                    // Combat is tested separately; clear actual spawned enemies
                    // only in this navigation fixture so no combat hides walls.
                    let mons: Vec<_> = (0..MAX_CHARACTER as u32)
                        .map(Character::nth)
                        .filter(|c| r.is_alive(*c) && r.mem[c.team()] == TEAM_MONSTER)
                        .collect();
                    for ch in mons {
                        r.obj_destroy(ch.ptr());
                    }
                    assert_eq!(actors(&r, "CDOOR").len(), 2);
                    let door = gate(&r, number, from);
                    let [gx, gy] = r.place(door);
                    let into = [r.mem.get(door.front_x()), r.mem.get(door.front_y())];
                    let side = [-into[1], into[0]];
                    let start = r.place(heroes[0]);
                    println!("{from}->{number} count={count}, gate={gx:.2},{gy:.2}, z={:.2}, facing={into:?}, start={start:?}, action={}, default={}, subtype={}",r.mem.get(door.z()),r.mem[door.action()],r.mem[door.default_action()],r.mem[door.equip_colors(0)]>>6);
                    assert!(
                        (start[0] - gx) * into[0] + (start[1] - gy) * into[1] > 2.5,
                        "{from}->{number} spawned outside: {start:?}"
                    );
                    let targets: Vec<_> = heroes
                        .iter()
                        .enumerate()
                        .map(|(i, _)| {
                            let lateral = (i as f32 - (heroes.len() - 1) as f32 * 0.5) * 3.2;
                            [start[0] + into[0] * 5.5 + side[0] * lateral, start[1] + into[1] * 5.5 + side[1] * lateral]
                        })
                        .collect();
                    for (i, h) in heroes.iter().enumerate() {
                        assert!(r.is_alive(*h));
                        let [x, y] = r.place(*h);
                        let z = r.room_heightmap_height(r.common.roombuffer, x, y);
                        assert!(
                            (r.mem.get(h.z()) - z).abs() < 1.0 && z.abs() < 79.9,
                            "{from}->{number}: bad arrival {x},{y}, floor {z}"
                        );
                        r.input.player_device_controls_active[i] = 1;
                    }
                    for _ in 0..250 {
                        let mut done = true;
                        for (i, h) in heroes.iter().enumerate() {
                            let [x, y] = r.place(*h);
                            let d = [targets[i][0] - x, targets[i][1] - y];
                            let dist = d[0].hypot(d[1]);
                            r.input.player_device_xy[i] = if dist > 0.8 {
                                done = false;
                                d.map(|v| v / dist)
                            } else {
                                [0.; 2]
                            };
                        }
                        if done {
                            break;
                        }
                        r.play(1);
                    }
                    for (i, h) in heroes.iter().enumerate() {
                        let [x, y] = r.place(*h);
                        assert!(
                            (x - targets[i][0]).hypot(y - targets[i][1]) < 2.0,
                            "{from}->{number}: player {i} blocked at {x},{y}, {:?}",
                            targets[i]
                        );
                        r.input.player_device_xy[i] = [0.; 2];
                    }
                    // CDOOR gives arriving players a 60-frame no-collision grace period.
                    // Let it expire naturally, as a player delaying or exploring inside would.
                    r.play(61);
                    assert!(heroes
                        .iter()
                        .all(|h| r.mem.get(h.no_collision_timer()) == 0 && r.mem[h.collision_delay()] == 0));
                    // Turn and use the actual CDOOR collision/event, not a
                    // direct transition callback, to return to the source.
                    let hero = heroes[0];
                    let spin = r.mem.get(door.spin()).wrapping_add(32768);
                    r.mem.set(hero.spin(), spin);
                    r.character_bone_frame_all();
                    let target = [gx - into[0] * 6., gy - into[1] * 6.];
                    for _ in 0..800 {
                        if r.map.map_current_room != number {
                            break;
                        }
                        let [x, y] = r.place(hero);
                        let d = [target[0] - x, target[1] - y];
                        let dist = d[0].hypot(d[1]);
                        if dist < 0.2 {
                            break;
                        }
                        r.point(d.map(|v| v / dist));
                        r.play(1);
                    }
                    r.point([0.; 2]);
                    if r.map.map_current_room != from {
                        println!(
                            "blocked: hero={:?}, z={}, front={:?}, target={target:?}, gate default={}",
                            r.place(hero),
                            r.mem.get(hero.z()),
                            [r.mem.get(hero.front_x()), r.mem.get(hero.front_y())],
                            r.mem[door.default_action()]
                        );
                    }
                    assert_eq!(r.map.map_current_room, from, "physical return {number}->{from}");
                    println!("{from}<->{number}: {count} actual arrivals and gate PASS");
                }
            }
        }
    }

    #[test]
    fn wizard_tower_campaign_real_boss_chests_and_gate() {
        for count in [1, 2, 4] {
            let mut r = TestRoom::new();
            r.call("MAPGEN.SETUP", &[]);
            let first = (0..r.map.num_map_room)
                .find(|&n| r.map_get(n as i32, MAP_ROOM_AREA) == Some(AREA_WIZARD_TOWER as i32))
                .unwrap();
            let heroes = party(&mut r, count);
            for (offset, script, chest_count, entry_time, fall) in
                [(5, "CWTSENT", 3, 108, 116), (11, "CWTMAGUS", 4, 100, 120)]
            {
                let number = first + offset;
                entry(&mut r, number - 1, number);
                let boss = actors(&r, script);
                assert_eq!(boss.len(), 1);
                let boss = boss[0];
                assert_eq!(r.mem[boss.room_object()], 0);
                let forward = gate(&r, number, number + 1);
                let chest = actors(&r, "CCHEST");
                assert_eq!(chest.len(), chest_count);
                assert_eq!(r.call("WTBOSS.ISGUARDED", &[number as i32]), 1);
                assert_ne!(r.mem[forward.default_action()], ACTION_KNOCK_OUT);
                assert_eq!(r.call_for(forward, "CDOOR.CHANGEROOM", &[(number + 1) as i32, 0]), 0);
                for c in &chest {
                    assert_eq!(r.call_for(*c, "CCHEST.UNLOCKEFFECT", &[c.ptr() as i32, heroes[0].ptr() as i32, 0]), 0);
                }
                r.run(entry_time + 8);
                for _ in 0..250 {
                    r.mem.set(boss.invincible_timer(), 0);
                    if r.mem[boss.hits()] == 0 {
                        break;
                    }
                    r.damage_character(boss.number(), 0, 32000, 0, TEAM_GOOD);
                }
                assert_eq!(r.mem[boss.hits()], 0);
                r.run(fall + 70);
                assert_eq!(r.call("WTBOSS.ISGUARDED", &[number as i32]), 0);
                assert_eq!(r.mem[forward.default_action()], ACTION_KNOCK_OUT);
                for c in chest {
                    r.mem.set(heroes[0].ai_timer(), 0);
                    assert_eq!(r.call_for(c, "CCHEST.UNLOCKEFFECT", &[c.ptr() as i32, heroes[0].ptr() as i32, 0]), 1);
                }
                r.map_record_objects();
                entry(&mut r, number, number + 1);
                entry(&mut r, number + 1, number);
                assert!(actors(&r, script).is_empty());
                assert!(actors(&r, "CCHEST").is_empty());
                assert_eq!(r.call("WTBOSS.ISGUARDED", &[number as i32]), 0);
                println!("{script} actual campaign, {count} players, chest & gate persistence PASS");
            }
        }
    }

    #[test]
    fn tower_visual_repairs_native_cache_and_portal_1_2_4() {
        for count in [1, 2, 4] {
            let mut r = TestRoom::new();
            r.call("MAPGEN.SETUP", &[]);
            let first = (0..r.map.num_map_room)
                .find(|&n| r.map_get(n as i32, MAP_ROOM_AREA) == Some(AREA_WIZARD_TOWER as i32))
                .unwrap();
            for i in [5, 11] {
                r.mem[MAP_ROOM_DATA + (first as u32 + i) * 40 + 32] |= 1;
            }
            let heroes = party(&mut r, count);
            let mut blocked = 0;
            let mut improved = 0;
            let mut stable_cutaways = 0;
            for number in first..first + 12 {
                let from = links(&r, number).into_iter().map(|(n, _)| n).find(|&n| n < number).unwrap();
                let stale: Vec<_> = (0..MAX_CHARACTER as u32)
                    .map(Character::nth)
                    .filter(|ch| r.is_alive(*ch) && r.mem[ch.team()] != TEAM_GOOD)
                    .collect();
                for ch in stale {
                    r.obj_destroy(ch.ptr());
                }
                entry(&mut r, from, number);
                r.run(2);
                assert_eq!(actors(&r, "CDOOR").len(), 2);
                assert_eq!(r.room.wizard_approach_portals, number == first);
                assert_eq!(r.room.wizard_abyss_portal, number == first + 11);
                let mut shared = vec![];
                for hero in &heroes {
                    let [x, y] = r.place(*hero);
                    let z = r.mem.get(hero.z());
                    shared.extend([[x, y, z + 1.2], [x, y, z + 3.2]]);
                }
                // Probe the four native orbit quadrants at the actual party's arrival, including
                // split targets. No geometry mutation, synthetic room, or fake actor data.
                let cache = r.room.wizard_camera.as_mut().expect("native Tower BVH");
                let (mut room_blocked, mut room_revealed) = (0, 0);
                for (p, focus) in shared.chunks(2).enumerate() {
                    let target = focus[1];
                    for d in [[0., 25., 16.], [25., 0., 16.], [0., -25., 16.], [-25., 0., 16.]] {
                        let desired = std::array::from_fn(|i| target[i] + d[i]);
                        cache.clear_cutaway();
                        let before = cache.test_visible(target, desired);
                        let got = cache.resolve(target, desired, focus, p);
                        assert!(got.iter().all(|v| v.is_finite()));
                        if !before {
                            blocked += 1;
                            improved += usize::from(cache.test_visible(target, got));
                        }
                        let fixed = cache.resolve_cutaway(desired, focus);
                        assert_eq!(fixed, desired, "exact requested orbit, no height or zoom correction");
                        stable_cutaways += usize::from(!before && cache.test_visible(target, fixed));
                        room_blocked += usize::from(!before);
                        room_revealed += usize::from(!before && cache.test_visible(target, fixed));
                    }
                }
                if [first, first + 5, first + 11].contains(&number) && room_blocked > 0 {
                    assert!(room_revealed * 2 >= room_blocked,
                        "approach/boss arena still occluded: {number} {room_revealed}/{room_blocked}");
                }
                let target = shared[1];
                let desired = [target[0], target[1] + 25., target[2] + 16.];
                cache.clear_cutaway();
                let point = cache.resolve(target, desired, &shared, 4);
                assert!(point.iter().all(|v| v.is_finite()));
                assert_eq!(cache.resolve_cutaway(desired, &shared), desired);
                if number == first + 11 {
                    // All 32 numbered frames are archived; the material and door stay independent.
                    for frame in 0..32 {
                        assert_ne!(r.file(&format!("WTAP{frame:03}"), SDF_FILE_IS_RGB), NULL);
                    }
                    let exit = gate(&r, number, first + 12);
                    assert_eq!(r.mem[exit.default_action()], ACTION_KNOCK_OUT);
                    assert_eq!(r.mem.get(exit.frame()), 28);
                }
            }
            println!("{count} players: {blocked} obstructed native arrival rays; {improved} corrected");
            assert!(blocked > 0 && improved * 2 >= blocked, "insufficient native visibility improvement");
            assert!(stable_cutaways > 0, "native Tower arrival wall panels must be cut without moving the camera");
            // Real campaign transition exits the scope; it never changes the original Abyss.
            entry(&mut r, first + 11, first + 12);
            assert!(!r.room.wizard_approach_portals && !r.room.wizard_abyss_portal);
            assert!(r.room.wizard_camera.is_none());
        }
    }

    #[test]
    #[ignore = "Isolated deterministic native before/after Wizard Tower visual capture"]
    fn tower_visual_repairs_native_capture() {
        use crate::graphics::{camera::Camera, gl};
        use crate::world::room::RoomPlace;
        let tag = std::env::var("TOWER_VISUAL_TAG").unwrap_or_else(|_| "candidate".into());
        let baseline = tag == "baseline";
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/tower-visual-repair").join(&tag);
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
        r.display.line_mode = 3;
        r.display.volumetric_shadows_on = false;
        r.call("MAPGEN.SETUP", &[]);
        let first = (0..r.map.num_map_room)
            .find(|&n| r.map_get(n as i32, MAP_ROOM_AREA) == Some(AREA_WIZARD_TOWER as i32))
            .unwrap();
        for i in [5, 11] {
            r.mem[MAP_ROOM_DATA + (first as u32 + i) * 40 + 32] |= 1;
        }
        let hero = party(&mut r, 1)[0];
        let save = |r: &mut TestRoom, name: &str, camera: Camera| {
            r.character_bone_frame_all();
            gl::skip(false);
            display_zbuffer_write_on();
            r.display_clear_buffers();
            r.display_look_from(&camera);
            display_texture_off();
            display_blend_off();
            display_shade_off();
            display_zbuffer_on();
            display_cull_on();
            r.draw_world();
            gl::show::<()>(|_, _| Ok(())).unwrap();
            crate::playtest::drawing::save_picture(out.join(format!("{name}.bmp")).to_str().unwrap()).unwrap();
            gl::skip(true);
        };
        for index in [0u16, 1, 6, 11] {
            let n = first + index;
            let from = links(&r, n).into_iter().map(|(n, _)| n).find(|&a| a < n).unwrap();
            let stale: Vec<_> = (0..MAX_CHARACTER as u32)
                .map(Character::nth)
                .filter(|ch| r.is_alive(*ch) && r.mem[ch.team()] != TEAM_GOOD)
                .collect();
            for ch in stale {
                r.obj_destroy(ch.ptr());
            }
            entry(&mut r, from, n);
            r.run(2);
            if baseline {
                // State-only baseline override: old archive's art, native door meshes and camera.
                r.room.wizard_approach_portals = false;
                r.room.wizard_abyss_portal = false;
            }
            let rotation = r.map_get(n as i32, MAP_ROOM_ROTATION).unwrap() as u16;
            let transform = RoomPlace::new([0.; 3], rotation);
            let poses: Vec<(&str, [f32; 3], u16, u16, f32)> = match index {
                0 => vec![
                    ("approach-tower", [0., 15., 7.5], 32768, 1800, 28.),
                    ("approach-mine", [0., -65., 5.], 0, 1300, 24.),
                    ("approach-wide", [0., 13., 17.], 32768, 5600, 73.),
                ],
                1 => vec![("tower-stair", [3., 13., 7.], 15000, 5600, 37.)],
                6 => vec![
                    ("shop-magic", [37., -39., -1.], 49152, 2100, 24.),
                    ("shop-weapons", [39., -5., 7.], 49152, 2100, 24.),
                    ("shop-books", [-26., 37., 15.], 16384, 2100, 25.),
                    ("shop-armor", [-37., -39., -1.], 16384, 2100, 24.),
                    ("city-glass-overview", [0., 8., 9.], 32768, 6100, 68.),
                ],
                _ => vec![
                    ("abyss-portal", [0., 45., 6.5], 32768, 1200, 25.),
                    ("abyss-portal-wide", [0., 43., 8.], 32768, 3300, 32.),
                    ("glass-left", [-8.9, 44., 10.], 32768, 900, 18.),
                ],
            };
            let mut saved_cache = r.room.wizard_camera.take();
            for (name, target, yaw, pitch, dist) in poses {
                let target = transform.apply(target);
                let camera = Camera {
                    turn: [yaw.wrapping_sub(rotation), pitch],
                    turn_add: [0; 2],
                    distance: dist,
                    wanted_distance: dist,
                    target,
                };
                save(&mut r, name, camera);
                if index == 11 && name == "abyss-portal" && !baseline {
                    for i in 0..16 {
                        r.engine.main_game_frame = i * 6;
                        save(&mut r, &format!("portal-motion-{i:02}"), camera);
                    }
                }
                if index == 1 && !baseline {
                    // Same desired orbit, same room, same real actor, baseline/corrected camera.
                    let [x, y] = r.place(hero);
                    let z = r.mem.get(hero.z());
                    let focus_camera = Camera {
                        target: [x, y, z + 3.],
                        turn: [yaw.wrapping_sub(rotation), 5600],
                        turn_add: [0; 2],
                        distance: 38.,
                        wanted_distance: 38.,
                    };
                    save(&mut r, "camera-off", focus_camera);
                    r.room.wizard_camera = saved_cache.take();
                    save(&mut r, "camera-on", focus_camera);
                    saved_cache = r.room.wizard_camera.take();
                }
            }
            r.room.wizard_camera = saved_cache;
        }
    }
}
