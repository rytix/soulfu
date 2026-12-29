// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! A connected desert campaign with two guarded crossroads and optional side trips.

use crate::prelude::*;
use crate::world::forest_map::{best_wall, DoorWall};

const ROOMS: usize = 22;
const STAIRS: usize = 22;
const BOSS_FIRST: usize = 6;
const BOSS_LAST: usize = 13;
const TOWN: usize = 19;
const SHRINE: usize = 20;
const EXIT: usize = 21;
const COMMON: [&str; 17] = [
    "DESERT00", "DESERT01", "DESERT02", "DESERT03", "DESERT04", "DESERT05", "DESERT06", "DESERT07", "DESERT08",
    "DESERT09", "DESERT10", "DESERT11", "DESERT12", "DESERT13", "DESERT14", "DESERT15", "DESERT16",
];

// All rooms have a parent that is added before them. The four leaves are dead ends.
const PARENTS: [usize; ROOMS] = [STAIRS, 0, 1, 2, 1, 4, 3, 6, 7, 8, 9, 8, 11, 10, 13, 0, 3, 7, 10, 4, 14, 14];
const PLACES: [[f32; 2]; ROOMS + 1] = [
    [1., 0.],
    [2., 0.],
    [3., 0.],
    [4., 0.],
    [2., -1.],
    [3., -1.],
    [5., 0.],
    [6., 0.],
    [7., 0.],
    [8., 0.],
    [9., 0.],
    [7., -1.],
    [8., -1.],
    [10., 0.],
    [11., 0.],
    [1., 1.],
    [4., 1.],
    [6., 1.],
    [9., 1.],
    [2., -2.],
    [11., 1.],
    [12., 0.],
    [0., 0.],
];

struct Dice(u32);
impl Dice {
    fn roll(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    fn shuffle<T>(&mut self, list: &mut [T]) {
        for i in (1..list.len()).rev() {
            list.swap(i, self.roll() as usize % (i + 1));
        }
    }
}

#[derive(Clone, Copy)]
struct PlannedRoom {
    file: &'static str,
    rotation: u16,
}

struct Topology {
    parents: [usize; ROOMS],
    places: [[f32; 2]; ROOMS + 1],
    links: Vec<[usize; 2]>,
}

impl Topology {
    fn new(extra: bool) -> Self {
        let mut parents = PARENTS;
        let mut places = PLACES;
        let mut chords = vec![[5, 2], [12, 9], [0, 4]];
        if extra {
            // An extra circuit within the first stretch needs a second opening
            // on the lower detour. Move its nearby dead end to the crossroads.
            parents[16] = 2;
            places[16] = [3., 1.];
            chords.push([1, 5]);
        }
        let links = parents.into_iter().enumerate().map(|(to, from)| [from, to]).chain(chords).collect();
        Self { parents, places, links }
    }
}
fn turns(walls: &[DoorWall], ways: &[[f32; 2]], entrance: Option<u8>, start: u16) -> Option<u16> {
    (0..128).map(|i: u16| start.wrapping_add(i * 512)).find(|rotation| {
        let mut used = vec![];
        for (i, way) in ways.iter().enumerate() {
            let Some(wall) = best_wall(walls, *rotation, *way, &used) else { return false };
            if i == 0 && entrance.is_some_and(|required| wall != required) {
                return false;
            }
            used.push(wall);
        }
        true
    })
}

// Try the most constrained rooms first, without letting a flexible room use the only
// suitable file for another. Every map file is used exactly once.
fn assign(
    room: usize,
    options: &[Vec<PlannedRoom>],
    result: &mut [Option<PlannedRoom>; ROOMS],
    visited: &mut [bool; ROOMS],
) -> bool {
    if visited[room] {
        return false;
    }
    visited[room] = true;
    for candidate in &options[room] {
        let owner = result.iter().position(|other| other.is_some_and(|other| other.file == candidate.file));
        // Move the room that already has this file to another suitable file.
        // This is a bounded bipartite matching, not a factorial search.
        if owner.is_none_or(|other| assign(other, options, result, visited)) {
            result[room] = Some(*candidate);
            return true;
        }
    }
    false
}
fn planned(
    positions: &[[f32; 2]; ROOMS + 1],
    links: &[[usize; 2]],
    walls: &impl Fn(&str) -> Vec<DoorWall>,
    dice: &mut Dice,
) -> Option<[PlannedRoom; ROOMS]> {
    let options: Vec<Vec<_>> = (0..ROOMS)
        .map(|room| {
            let fixed = match room {
                BOSS_FIRST => Some("DESBOSS0"),
                BOSS_LAST => Some("DESBOSS1"),
                TOWN => Some("DESTOWN0"),
                SHRINE => Some("DESSHRN0"),
                EXIT => Some("DESEXIT0"),
                _ => None,
            };
            let directions: Vec<_> = links
                .iter()
                .filter_map(|&[a, b]| {
                    let other = if a == room {
                        b
                    } else if b == room {
                        a
                    } else {
                        return None;
                    };
                    let [x, y] = [positions[other][0] - positions[room][0], positions[other][1] - positions[room][1]];
                    let length = x.hypot(y);
                    Some([x / length, y / length])
                })
                .collect();
            let gate = match room {
                BOSS_FIRST | BOSS_LAST | EXIT => Some(2),
                _ => None,
            };
            let names = fixed.map_or_else(|| COMMON.to_vec(), |name| vec![name]);
            let mut fits = names
                .into_iter()
                .filter_map(|file| {
                    let doors = walls(file);
                    if directions.len() > doors.len() || (fixed.is_none() && directions.len() == 1 && doors.len() != 1)
                    {
                        return None;
                    }
                    turns(&doors, &directions, gate, dice.roll() as u16).map(|rotation| PlannedRoom { file, rotation })
                })
                .collect::<Vec<_>>();
            dice.shuffle(&mut fits);
            fits
        })
        .collect();
    let mut order: Vec<_> = (0..ROOMS).collect();
    order.sort_by_key(|&room| options[room].len());
    let mut result = [None; ROOMS];
    order
        .into_iter()
        .all(|room| assign(room, &options, &mut result, &mut [false; ROOMS]))
        .then(|| result.map(|room| room.unwrap()))
}

impl Game {
    /// Adds a complete Desert beyond the caves' stairs. Failed plans leave nothing behind.
    pub fn desert_add(&mut self, stairs: u16) -> bool {
        let first = self.map.num_map_room;
        if stairs >= first || first as usize + ROOMS > MAX_MAP_ROOM as usize {
            return false;
        }
        let mut dice = Dice((0..4).fold(0, |seed, _| seed << 8 | self.random_number() as u32).max(1));
        let mut doors = self.forest_open_doors(stairs);
        dice.shuffle(&mut doors);
        let data = MAP_ROOM_DATA + stairs as u32 * 40;
        let origin = [4, 6].map(|i| (self.mem.u16(data + i) as f32 - 32768.) * 10.);
        for axis in doors {
            for attempt in 0..16 {
                let mirror = if attempt & 1 == 0 { 1. } else { -1. };
                let angle = axis + ((attempt / 2) as f32 - 3.5) * 0.04;
                let (sin, cos) = angle.sin_cos();
                let step = 240. + (dice.roll() % 3) as f32 * 20.;
                let topology = Topology::new(attempt % 4 < 2 && dice.roll() % 2 == 0);
                let positions = topology.places.map(|[x, y]| {
                    [
                        ((origin[0] + step * (x * cos - y * mirror * sin)) / 10.).round() * 10.,
                        ((origin[1] + step * (x * sin + y * mirror * cos)) / 10.).round() * 10.,
                    ]
                });
                let links = &topology.links;
                let walls = |name: &str| {
                    let index = self.sdf_find_filetype(name, SDF_FILE_IS_SRF);
                    if index == NULL {
                        return vec![];
                    }
                    self.forest_door_walls(self.sdf_index_get_data(index))
                };
                let Some(plan) = planned(&positions, links, &walls, &mut dice) else { continue };
                let number = |room: usize| if room == STAIRS { stairs } else { first + room as u16 };
                let mut ok = true;
                for (room, item) in plan.iter().enumerate() {
                    let srf = self.sdf_index_get_data(self.sdf_find_filetype(item.file, SDF_FILE_IS_SRF));
                    let flags = match room {
                        BOSS_FIRST | BOSS_LAST => MAP_ROOM_FLAG_BOSS,
                        TOWN => MAP_ROOM_FLAG_TOWN,
                        SHRINE => MAP_ROOM_FLAG_VIRTUE,
                        EXIT => MAP_ROOM_FLAG_DUAL_LEVEL,
                        _ => 0,
                    };
                    let difficulty = if room == TOWN {
                        0
                    } else {
                        self.map.map_add_difficulty.saturating_add(1 + (dice.roll() % 50) as u8)
                    };
                    let [x, y] = positions[room];
                    if !self.map_add_room(
                        srf,
                        x,
                        y,
                        item.rotation,
                        dice.roll() as u8,
                        0,
                        self.map.map_add_level,
                        self.map.map_add_flags | flags | MAP_ROOM_FLAG_OUTSIDE,
                        difficulty,
                        self.map.map_add_area,
                        number(topology.parents[room]),
                        0,
                    ) {
                        ok = false;
                        break;
                    }
                }
                if ok {
                    ok = links.iter().skip(ROOMS).all(|&[a, b]| self.map_connect_rooms(number(a), number(b)));
                }
                if ok && !self.forest_ways_are_blocked(stairs) {
                    // The gates that face the treasure and boss are never used on arrival.
                    if [BOSS_FIRST, BOSS_LAST, EXIT]
                        .into_iter()
                        .all(|room| self.mem[MAP_ROOM_DATA + number(room) as u32 * 40 + 24] == 2)
                    {
                        return true;
                    }
                }
                while self.map.num_map_room > first {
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

    fn neighbors(game: &TestRoom, room: u16) -> Vec<u16> {
        let data = MAP_ROOM_DATA + room as u32 * 40;
        (0..5).map(|i| game.mem.u16(data + 14 + i * 2)).filter(|&i| i < game.map.num_map_room).collect()
    }

    fn reachable(game: &TestRoom, entry: u16, skip: Option<u16>) -> Vec<u16> {
        let mut found = vec![];
        let mut todo = vec![entry];
        while let Some(next) = todo.pop() {
            if found.contains(&next) || skip == Some(next) {
                continue;
            }
            found.push(next);
            todo.extend(neighbors(game, next));
        }
        found
    }

    #[test]
    fn desert_full_campaign_keeps_both_bosses_between_areas() {
        let mut game = TestRoom::new();
        game.call("MAPGEN.SETUP", &[]);
        let desert: Vec<_> =
            (0..game.map.num_map_room).filter(|&room| game.map_get(room as i32, MAP_ROOM_AREA) == Some(12)).collect();
        assert_eq!(desert.len(), ROOMS);
        let first = desert[0];
        let entry = neighbors(&game, first).into_iter().find(|room| *room < first).unwrap();
        let exit = first + EXIT as u16;
        let next = neighbors(&game, exit).into_iter().find(|&room| room > exit).unwrap();
        let boss1 = first + BOSS_FIRST as u16;
        let boss2 = first + BOSS_LAST as u16;
        let town = first + TOWN as u16;
        let shrine = first + SHRINE as u16;
        let names: std::collections::BTreeSet<_> =
            desert.iter().map(|&n| game.model_slot_get_ptr(MAP_ROOM_DATA + n as u32 * 40)).collect();
        assert_eq!(names.len(), ROOMS);
        assert_eq!(neighbors(&game, town).len(), 1);
        assert_eq!(neighbors(&game, shrine).len(), 1);
        for n in first + 15..=first + 18 {
            assert_eq!(neighbors(&game, n).len(), 1);
        }
        let before = reachable(&game, entry, Some(boss1));
        assert!(before.contains(&town));
        assert!(!before.contains(&boss2));
        assert!(!before.contains(&next));
        let before = reachable(&game, entry, Some(boss2));
        assert!(before.contains(&boss1));
        assert!(!before.contains(&shrine));
        assert!(!before.contains(&next));
        let reached = reachable(&game, entry, None);
        assert!(desert.iter().all(|room| reached.contains(room)));
        let links = desert
            .iter()
            .map(|&room| neighbors(&game, room).into_iter().filter(|n| desert.contains(n)).count())
            .sum::<usize>()
            / 2;
        assert!((24..=25).contains(&links), "{} internal links", links);
        println!(
            "{} native desert rooms, {} circuits, entry {}, exit {}, continuation {}",
            desert.len(),
            links + 1 - ROOMS,
            entry,
            exit,
            next
        );
        for room in desert {
            let data = MAP_ROOM_DATA + room as u32 * 40;
            let name = game.mem.slice(game.model_slot_get_ptr(data), 32);
            println!(
                "room {} name {:?} map {} {} neighbors {:?}",
                room,
                String::from_utf8_lossy(name),
                (game.mem.u16(data + 4) as i32 - 32768) * 10,
                (game.mem.u16(data + 6) as i32 - 32768) * 10,
                neighbors(&game, room)
            );
        }
    }
    #[test]
    fn desert_oasis_shops_offer_exclusive_stock_at_the_real_doors() {
        let mut room = TestRoom::new();
        room.call("MAPGEN.SETUP", &[]);
        let player = room.spawn_player([0., 0.], 0);
        let window = room.open_status(player);
        let city = room.file("DESTOWN0", SDF_FILE_IS_SRF);
        let number =
            (0..room.map.num_map_room).find(|&n| room.map_get(n as i32, MAP_ROOM_SRF) == Some(city as i32)).unwrap();
        let from = neighbors(&room, number)[0];
        room.call("MAPGEN.SETCURRENTROOM", &[from as i32]);
        room.call("CDOOR.CHANGEROOM", &[number as i32, 1]);
        let spawn_floor = room.room_heightmap_height(room.common.roombuffer, 0., 0.);
        assert_eq!(room.place(player), [0., 0.]);
        assert!((room.mem.get(player.z()) - spawn_floor).abs() < 1.);
        assert_eq!(room.call("PSHOP.ISDESERTSHOP", &[]), 1);
        let shops = room.particles("PSHOP");
        assert_eq!(shops.len(), 4);
        let mut kinds = std::collections::BTreeSet::new();
        for shop in shops {
            let kind = room.mem[shop.misc(7)];
            kinds.insert(kind);
            assert_eq!(room.call("PSHOP.ISDOORSHOP", &[kind as i32]), 1);
            let [x, y, z] = [shop.x(), shop.y(), shop.z()].map(|field| room.mem.get(field));
            let floor = room.room_heightmap_height(room.common.roombuffer, x, y);
            assert!((floor - z).abs() < 1.65, "shop {kind} not on the ground, floor {floor}, trigger {z}");
            room.mem.set_floats(player.ptr(), &[x, y, floor]);
            room.run(15);
            let items = (0..6).map(|i| room.mem.item(window.shop_item(i))).collect::<Vec<_>>();
            match kind {
                1 => {
                    assert_eq!(items, [1680, 1688, 1696, 1704, 1720, 1736]);
                    assert_eq!(room.call("PSHOP.DESERTWEAPONSHELF", &[window.ptr() as i32]), 1);
                    let second: Vec<_> = (0..6).map(|i| room.mem.item(window.shop_item(i))).collect();
                    assert_eq!(second, [1712, 1728, 1696, 1704, 1720, 1736]);
                    assert_eq!(room.call("PSHOP.DESERTWEAPONSHELF", &[window.ptr() as i32]), 1);
                    let restored: Vec<_> = (0..6).map(|i| room.mem.item(window.shop_item(i))).collect();
                    assert_eq!(restored, items);
                }
                2 => assert_eq!(&items[..3], &[1664, 1668, 1672]),
                3 => assert_eq!(&items[..3], &[355, 356, 357]),
                0 => assert!(items.iter().any(|&item| item != 0)),
                _ => panic!("Unexpected shop {kind}"),
            }
            println!("Oasis shop {kind}: {items:?}, player at {:?} z={}", room.place(player), room.mem.get(player.z()));
            room.mem.set_floats(player.ptr(), &[0., 0., spawn_floor]);
            room.call_as(window.ptr(), "WSTATUS.REFRESH", &[]);
            room.run(10);
        }
        assert_eq!(kinds, [0, 1, 2, 3].into_iter().collect());
    }
    #[test]
    fn desert_oasis_wizard_regional_knowledge_and_tier_iv_shelf() {
        let mut room = TestRoom::new();
        room.call("MAPGEN.SETUP", &[]);
        let player = room.spawn_player([0., 0.], 1);
        let n = player.number() as i32;
        let window = room.open_status(player);
        let city = room.file("DESTOWN0", SDF_FILE_IS_SRF);
        let number =
            (0..room.map.num_map_room).find(|&n| room.map_get(n as i32, MAP_ROOM_SRF) == Some(city as i32)).unwrap();
        let from = neighbors(&room, number)[0];
        room.call("MAPGEN.SETCURRENTROOM", &[from as i32]);
        room.call("CDOOR.CHANGEROOM", &[number as i32, 1]);
        assert_eq!(room.call("PSHOP.ARCANETIER", &[3, 12]), 4);
        let shop = room.particles("PSHOP").into_iter().find(|s| room.mem[s.misc(7)] == 3).unwrap();
        let [x, y] = [shop.x(), shop.y()].map(|f| room.mem.get(f));
        let z = room.room_heightmap_height(room.common.roombuffer, x, y);
        room.mem.set_floats(player.ptr(), &[x, y, z]);
        room.run(15);
        assert_eq!([0, 1, 2].map(|i| room.mem.item(window.shop_item(i))), [355, 356, 357]);
        assert_eq!(room.call_as(window.ptr(), "PSHOP.SHELF", &[window.ptr() as i32, 4]), 1);
        assert_eq!(
            (0..6).map(|i| room.mem.item(window.shop_item(i))).collect::<Vec<_>>(),
            [363, 368, 355, 356, 357, 0]
        );
        room.mem.set(player.money(), 1000);
        for i in 0..16 {
            room.mem.set_item(player.item(i), 360);
        }
        assert_ne!(room.call_as(window.ptr(), "WSTATUS.ICONSWAP", &[144, 224]), 0);
        assert_eq!(room.arcane_get(n, 132), 1);
        assert_eq!(room.mem.get(player.money()), 750);
        for i in 0..16 {
            assert_eq!(room.mem.item(player.item(i)), 360);
        }
        assert!(!room.arcane_set(n, 1, 357));
        room.equip(player, 0, 368);
        assert_eq!(room.arcane_get(n, 132), 2);
        assert!(room.arcane_set(n, 1, 357));
        assert!(room.arcane_set(n, 18, 357));
        assert_eq!(room.arcane_get(n, 18), 357);
        assert_eq!(room.call_as(window.ptr(), "PSHOP.SHELF", &[window.ptr() as i32, 4]), 1);
        assert_eq!([0, 1, 2].map(|i| room.mem.item(window.shop_item(i))), [355, 356, 357]);
    }
    #[test]
    fn desert_boss_rewards_unlock_only_after_real_death() {
        let mut room = TestRoom::new();
        room.call("MAPGEN.SETUP", &[]);
        let player = room.spawn_player([0., 0.], 0);
        let first = (0..room.map.num_map_room).find(|&r| room.map_get(r as i32, MAP_ROOM_AREA) == Some(12)).unwrap();
        let gate_script = room.file("CDOOR", SDF_FILE_IS_RUN);
        let chest_script = room.file("CDSCHEST", SDF_FILE_IS_RUN);
        for (offset, name) in [(BOSS_FIRST, "CDWEAVE"), (BOSS_LAST, "CDTOMB")] {
            let number = first + offset as u16;
            let links = neighbors(&room, number);
            let from = *links.iter().find(|&&n| n < number).unwrap();
            let after = *links.iter().find(|&&n| n > number).unwrap();
            room.call("MAPGEN.SETCURRENTROOM", &[from as i32]);
            room.call("CDOOR.CHANGEROOM", &[number as i32, 0]);
            let boss_script = room.file(name, SDF_FILE_IS_RUN);
            let actor = |room: &TestRoom, script| {
                (0..MAX_CHARACTER as u32)
                    .map(Character::nth)
                    .find(|&ch| {
                        room.is_alive(ch) && room.object.main_character_script_start[ch.number() as usize] == script
                    })
                    .unwrap()
            };
            let boss = actor(&room, boss_script);
            let chest = actor(&room, chest_script);
            let forward = (0..MAX_CHARACTER as u32)
                .map(Character::nth)
                .find(|&ch| {
                    room.is_alive(ch)
                        && room.object.main_character_script_start[ch.number() as usize] == gate_script
                        && room.mem[ch.equip_colors(0)] & 15 == 1
                })
                .unwrap();
            room.run(10);
            assert_eq!(room.call("CDSCHEST.REWARDREADY", &[]), 0, "{name}");
            assert_ne!(room.mem[forward.default_action()], ACTION_KNOCK_OUT);
            assert_eq!(room.call("CDOOR.UNLOCKEFFECT", &[forward.ptr() as i32, player.ptr() as i32, 0]), 0);
            assert_eq!(room.call("CCHEST.UNLOCKEFFECT", &[chest.ptr() as i32, player.ptr() as i32, 0]), 0);
            for _ in 0..6 {
                if room.mem[boss.hits()] == 0 {
                    break;
                }
                room.damage_character(boss.number(), 0, 32000, 0, TEAM_GOOD);
                room.run(12);
            }
            room.run(70);
            assert_eq!(room.call("CDSCHEST.REWARDREADY", &[]), 1, "{name} death didn't unlock reward");
            assert_eq!(room.mem[forward.default_action()], ACTION_KNOCK_OUT);
            room.call("CDOOR.CHANGEROOM", &[after as i32, 0]);
            room.call("CDOOR.CHANGEROOM", &[number as i32, 0]);
            assert_eq!(room.call("CDSCHEST.REWARDREADY", &[]), 1, "{name} reward not persistent");
            assert!(
                !(0..MAX_CHARACTER as u32).map(Character::nth).any(|ch| room.is_alive(ch)
                    && room.mem[ch.hits()] > 0
                    && room.object.main_character_script_start[ch.number() as usize] == boss_script),
                "{name} respawned"
            );
        }
    }
    // Native exterior wall polygons are stored in local SRF coordinates.
    fn inside_room(game: &TestRoom, number: u16, point: [f32; 2]) -> bool {
        let data = MAP_ROOM_DATA + number as u32 * 40;
        let srf = game.model_slot_get_ptr(data);
        let v = srf + game.sdf_read_unsigned_int(srf + SRF_VERTEX_OFFSET) + 2;
        let w = srf + game.sdf_read_unsigned_int(srf + SRF_EXTERIOR_WALL_OFFSET);
        let n = game.sdf_read_unsigned_short(w) as u32;
        let angle = game.mem.u16(data + 8) as f32 * std::f32::consts::TAU / 65536.;
        let (s, c) = angle.sin_cos();
        let local = [point[0] * c + point[1] * s, point[1] * c - point[0] * s];
        let get = |i| {
            let id = game.sdf_read_unsigned_short(w + 2 + 3 * i) as u32;
            game.srf_xy(v + 6 * id)
        };
        let mut inside = false;
        for i in 0..n {
            let a = get(i);
            let b = get((i + n - 1) % n);
            if (a[1] > local[1]) != (b[1] > local[1])
                && local[0] < (b[0] - a[0]) * (local[1] - a[1]) / (b[1] - a[1]) + a[0]
            {
                inside = !inside;
            }
        }
        inside
    }

    // Exercise every connected portal just as a player walks through: the arrival
    // is on its true heightmap, and the motion back uses the ordinary door actor.
    #[test]
    fn desert_campaign_gates_can_be_walked_both_ways() {
        let mut room = TestRoom::new();
        room.call("MAPGEN.SETUP", &[]);
        let player = room.spawn_player([0., 0.], 0);
        let companion = room.spawn("CPLAYER", [1., 0.], TEAM_GOOD, 0);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2, companion.number());
        room.input.player_device_type[1] = PLAYER_DEVICE_JOYSTICK_1;
        // Route fixture isolates collision/navigation, not cumulative trap damage.
        // Both local actors must remain genuine living participants for all 50 transitions.
        for hero in [player, companion] {
            room.mem[hero.hits_max()] = 255;
            room.mem[hero.hits()] = 255;
        }
        let desert: Vec<_> =
            (0..room.map.num_map_room).filter(|&r| room.map_get(r as i32, MAP_ROOM_AREA) == Some(12)).collect();
        assert_eq!(desert.len(), ROOMS);
        for boss in [BOSS_FIRST, BOSS_LAST, SHRINE] {
            let data = MAP_ROOM_DATA + (desert[0] as u32 + boss as u32) * 40;
            room.mem[data + 13] |= MAP_ROOM_FLAG_DESERT_REWARD;
        }
        let script = room.file("CDOOR", SDF_FILE_IS_RUN);
        let mut ways = 0;
        for number in desert {
            for from in neighbors(&room, number) {
                for (slot, hero) in [player, companion].into_iter().enumerate() {
                    assert_eq!(room.mem.u16(LOCAL_PLAYER_CHARACTER + slot as u32 * 2), hero.number());
                    assert!(room.is_alive(hero) && room.mem[hero.hits()] > 0);
                    room.mem.set(hero.invincible_timer(), 600);
                }
                room.call("MAPGEN.SETCURRENTROOM", &[from as i32]);
                room.call("CDOOR.CHANGEROOM", &[number as i32, 0]);
                for ch in (0..MAX_CHARACTER as u32).map(Character::nth) {
                    if room.is_alive(ch) && room.mem[ch.team()] == TEAM_MONSTER {
                        room.obj_destroy(ch.ptr());
                    }
                }
                let actual_free = (0..MAX_CHARACTER as usize)
                    .filter(|&i| room.object.main_character_on[i] == 0 && room.object.main_character_reserve_on[i] == 0)
                    .count();
                assert_eq!(
                    room.object.main_unused_character_count as usize, actual_free,
                    "character slot accounting after removing test monsters"
                );
                let start = room.place(player);
                let cp = room.place(companion);
                println!(
                    "  companion arrival {cp:?}, hp {}, z {}, floor {}, action {}, binding {}",
                    room.mem[companion.hits()],
                    room.mem.get(companion.z()),
                    room.mem.get(companion.floor_z()),
                    room.mem[companion.action()],
                    room.mem.u16(LOCAL_PLAYER_CHARACTER + 2)
                );
                assert!(room.is_alive(companion) && room.mem[companion.hits()] > 0, "partner must arrive alive");
                assert!(
                    (start[0] - cp[0]).hypot(start[1] - cp[1]) < 5.,
                    "both local players enter through the same portal"
                );
                assert_eq!(room.mem.u16(LOCAL_PLAYER_CHARACTER + 2), companion.number());
                assert!(inside_room(&room, number, start), "{from}->{number}: outside {start:?}");
                assert!(inside_room(&room, number, room.place(companion)), "co-op outside");
                let floor = room.room_heightmap_height(room.common.roombuffer, start[0], start[1]);
                assert!(
                    (room.mem.get(player.z()) - floor).abs() < 1.0,
                    "{from}->{number}: arrival {:?} z={} floor={floor}",
                    start,
                    room.mem.get(player.z())
                );
                let file = room.map_get(number as i32, MAP_ROOM_SRF).unwrap() as u32;
                let room_name = room.mem.str(file).to_owned();
                let door_count = |room: &TestRoom| {
                    (0..MAX_CHARACTER as u32)
                        .map(Character::nth)
                        .filter(|ch| {
                            room.is_alive(*ch)
                                && room.object.main_character_script_start[ch.number() as usize] == script
                        })
                        .count()
                };
                let before = door_count(&room);
                println!("route {from}->{number} {room_name:?}, start={start:?}, gate actors before: {before}");
                assert!(before > 0, "{from}->{number} {room_name:?}: no door immediately after entry");
                room.mem[player.hits()] = room.mem[player.hits_max()];
                // Find the actual return gate, not merely the closest visible actor.
                let gate = (0..MAX_CHARACTER as u32)
                    .map(Character::nth)
                    .find(|&ch| {
                        if !room.is_alive(ch) || room.object.main_character_script_start[ch.number() as usize] != script
                        {
                            return false;
                        }
                        let slot = room.mem[ch.equip_colors(0)] & 15;
                        slot < 5 && room.mem.u16(MAP_ROOM_DATA + number as u32 * 40 + 14 + u32::from(slot) * 2) == from
                    })
                    .expect("native gate for the recorded source room");
                let into = [room.mem.get(gate.front_x()), room.mem.get(gate.front_y())];
                let side = [-into[1], into[0]];
                // On arrival both local characters initially overlap. Move the
                // partner out of the return path with actual controls, during
                // the normal grace, rather than testing a collision with him.
                let goals = [
                    (5.5, 3.2),
                    (5.5, -3.2),
                    (7.5, 2.5),
                    (7.5, -2.5),
                    (9.0, 4.0),
                    (9.0, -4.0),
                    (3.5, 3.5),
                    (3.5, -3.5),
                ]
                .map(|(forward, lateral)| {
                    [start[0] + into[0] * forward + side[0] * lateral, start[1] + into[1] * forward + side[1] * lateral]
                });
                room.input.player_device_controls_active[1] = 1;
                room.point([0.; 2]);
                let mut aside = false;
                for target in goals {
                    let [cx, cy] = room.place(companion);
                    if !inside_room(&room, number, target)
                        || !(0..=12).all(|i| {
                            let t = i as f32 / 12.;
                            let p = [cx + (target[0] - cx) * t, cy + (target[1] - cy) * t];
                            room.room_heightmap_height(room.common.roombuffer, p[0], p[1]).abs() < 79.9
                        })
                    {
                        continue;
                    }
                    for _ in 0..120 {
                        let [x, y] = room.place(companion);
                        let diff = [target[0] - x, target[1] - y];
                        let distance = diff[0].hypot(diff[1]);
                        if distance < 0.8 {
                            break;
                        }
                        room.input.player_device_xy[1] = diff.map(|d| d / distance);
                        room.play(1);
                        assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(number as i32));
                    }
                    room.input.player_device_xy[1] = [0.; 2];
                    let [cx, cy] = room.place(companion);
                    if (cx - target[0]).hypot(cy - target[1]) < 1.6 {
                        aside = true;
                        println!("  partner walked to {cx},{cy}");
                        break;
                    }
                    println!("  partner candidate {target:?} blocked at [{cx},{cy}]");
                }
                assert!(aside, "{from}->{number}: partner could not walk aside from the gate on any legal candidate");
                room.run(70);
                let after = door_count(&room);
                assert_eq!(before, after, "{from}->{number} {room_name:?}: gate actors disappeared in 70 frames");
                assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(number as i32));
                assert!(room.is_alive(gate));
                let original = room.place(player);
                for _ in 0..70 {
                    room.point(into);
                    room.play(1);
                    let [x, y] = room.place(player);
                    if (x - original[0]) * into[0] + (y - original[1]) * into[1] > 3.5 {
                        break;
                    }
                }
                room.point([0., 0.]);
                assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(number as i32));
                let [x, y] = room.place(player);
                assert!(
                    (x - original[0]) * into[0] + (y - original[1]) * into[1] > 3.0,
                    "{from}->{number}: blocked walking inside from {original:?} to {:?}",
                    [x, y]
                );
                assert!(inside_room(&room, number, [x, y]));
                let spin = room.mem.get(player.spin());
                room.mem.set(player.spin(), spin.wrapping_add(32768));
                for _ in 0..200 {
                    let [x, y] = room.place(player);
                    let out = [-room.mem.get(gate.front_x()), -room.mem.get(gate.front_y())];
                    let behind = [0, 1].map(|axis| room.place(gate)[axis] + out[axis] * 8.);
                    let way = [behind[0] - x, behind[1] - y];
                    let length = way[0].hypot(way[1]).max(0.001);
                    room.point(way.map(|i| i / length));
                    room.play(1);
                    if room.map_get(0, MAP_ROOM_CURRENT) != Some(number as i32) {
                        break;
                    }
                }
                room.point([0., 0.]);
                assert_eq!(
                    room.map_get(0, MAP_ROOM_CURRENT),
                    Some(from as i32),
                    "{from}->{number}: no return walking at {:?}",
                    room.place(player)
                );
                // Both local players made the native portal transition together.
                for hero in [player, companion] {
                    assert!(room.is_alive(hero) && room.mem[hero.hits()] > 0);
                    let [x, y] = room.place(hero);
                    let floor = room.room_heightmap_height(room.common.roombuffer, x, y);
                    assert!(
                        floor.abs() < 79.9 && (room.mem.get(hero.z()) - floor).abs() < 1.0,
                        "{from}->{number}: partner/player returned off the native floor"
                    );
                }
                ways += 1;
            }
        }
        println!("Validated {ways} natural portal traversals with native room entry and walk-back");
    }

    #[test]
    fn desert_last_drop_requires_two_seals_and_restores_oasis_for_the_whole_party() {
        let mut room = TestRoom::new();
        room.call("MAPGEN.SETUP", &[]);
        let first = (0..room.map.num_map_room).find(|&r| room.map_get(r as i32, MAP_ROOM_AREA) == Some(12)).unwrap();
        let oasis = first + TOWN as u16;
        let shrine = first + SHRINE as u16;
        let exit = first + EXIT as u16;
        let upper =
            *neighbors(&room, exit).iter().find(|&&r| room.map_get(r as i32, MAP_ROOM_AREA) == Some(4)).unwrap();
        let player = room.spawn_player([0., 0.], 0);
        let companion = room.spawn("CPLAYER", [1., 0.], TEAM_GOOD, 0);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2, companion.number());
        room.input.player_device_type[1] = PLAYER_DEVICE_JOYSTICK_1;
        room.mem[companion.hits_max()] = 255;
        room.mem[companion.hits()] = 255;
        room.mem[player.hits_max()] = 255;
        room.mem[player.hits()] = 255;
        let actor = |room: &TestRoom, script| {
            (0..MAX_CHARACTER as u32)
                .map(Character::nth)
                .find(|&ch| {
                    room.is_alive(ch) && room.object.main_character_script_start[ch.number() as usize] == script
                })
                .unwrap()
        };
        let enter = |room: &mut TestRoom, dest: u16| {
            let from = *neighbors(room, dest).iter().find(|&&r| r < dest).unwrap();
            room.call("MAPGEN.SETCURRENTROOM", &[from as i32]);
            room.call("CDOOR.CHANGEROOM", &[dest as i32, 0]);
            assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(dest as i32));
        };
        enter(&mut room, oasis);
        assert!(room.room.room_water_type > WATER_TYPE_SAND);
        assert_eq!(room.call("DQUEST.SEALS", &[]), 0);
        let guard_script = room.file("CDQGUARD", SDF_FILE_IS_RUN);
        let guard = actor(&room, guard_script);
        assert_eq!(room.call_as(guard.ptr(), "CDQGUARD.SETUP", &[]), 1);
        enter(&mut room, exit);
        let door_script = room.file("CDOOR", SDF_FILE_IS_RUN);
        let gate = (0..MAX_CHARACTER as u32)
            .map(Character::nth)
            .find(|&ch| {
                room.is_alive(ch)
                    && room.object.main_character_script_start[ch.number() as usize] == door_script
                    && room
                        .mem
                        .u16(MAP_ROOM_DATA + exit as u32 * 40 + 14 + 2 * (room.mem[ch.equip_colors(0)] & 15) as u32)
                        == upper
            })
            .unwrap();
        assert_eq!(room.call("DQUEST.EXITBLOCKED", &[exit as i32, upper as i32]), 1);
        assert_ne!(room.mem[gate.default_action()], ACTION_KNOCK_OUT);
        assert_eq!(room.call("CDOOR.UNLOCKEFFECT", &[gate.ptr() as i32, player.ptr() as i32, 0]), 0);
        room.call("CDOOR.CHANGEROOM", &[upper as i32, 0]);
        assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(exit as i32));
        let altar_script = room.file("CDQALTAR", SDF_FILE_IS_RUN);
        enter(&mut room, shrine);
        let altar = actor(&room, altar_script);
        let place = [altar.x(), altar.y(), altar.z()].map(|f| room.mem.get(f));
        room.mem.set_floats(player.ptr(), &place);
        assert_eq!(room.call_as(altar.ptr(), "DQUEST.COMPLETE", &[]), 0);
        for (n, name, count) in [(BOSS_FIRST, "CDWEAVE", 1), (BOSS_LAST, "CDTOMB", 2)] {
            enter(&mut room, first + n as u16);
            let script = room.file(name, SDF_FILE_IS_RUN);
            let boss = actor(&room, script);
            for _ in 0..6 {
                if room.mem[boss.hits()] == 0 {
                    break;
                }
                room.damage_character(boss.number(), 0, 32000, 0, TEAM_GOOD);
                room.run(12);
            }
            room.run(70);
            assert_eq!(room.call("DQUEST.SEALS", &[]), count);
            enter(&mut room, shrine);
            let altar = actor(&room, altar_script);
            let place = [altar.x(), altar.y(), altar.z()].map(|f| room.mem.get(f));
            room.mem.set_floats(companion.ptr(), &place);
            room.mem.set_floats(player.ptr(), &[place[0] - 10., place[1], place[2]]);
            let keys = room.mem[player.keys()];
            println!(
                "Seals after boss {count}: {}, restored {}, companion local {}, active {}, hits {}, altar at {place:?}, companion {:?}",
                room.call("DQUEST.SEALS", &[]),
                room.call("DQUEST.RESTORED", &[]),
                room.mem.u16(LOCAL_PLAYER_CHARACTER + 2),
                room.is_alive(companion),
                room.mem[companion.hits()],
                room.place(companion)
            );
            assert_eq!(room.mem.u16(LOCAL_PLAYER_CHARACTER + 2), companion.number());
            assert!(room.is_alive(companion));
            assert_eq!(room.call_as(altar.ptr(), "DQUEST.COMPLETE", &[]), i32::from(count == 2));
            assert_eq!(room.mem[player.keys()], keys);
            assert_eq!(room.call("DQUEST.RESTORED", &[]), i32::from(count == 2));
        }
        assert_eq!(room.call("DQUEST.SEALS", &[]), 0);
        assert!(room.desert_oasis_restored());
        room.save_game(317);
        room.map_clear();
        room.load_game(317);
        assert!(room.desert_oasis_restored());
        assert_eq!(room.call("DQUEST.SEALS", &[]), 0);
        enter(&mut room, oasis);
        assert_eq!(room.room.room_water_type, WATER_TYPE_WATER);
        enter(&mut room, exit);
        assert_eq!(room.call("DQUEST.EXITBLOCKED", &[exit as i32, upper as i32]), 0);
        room.call("CDOOR.CHANGEROOM", &[upper as i32, 0]);
        assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(upper as i32));
    }

    #[test]
    fn desert_fits_behind_the_caves() {
        let mut game = TestRoom::new();
        let stairs = game.file("CAVESST0", SDF_FILE_IS_SRF);
        let mut circuits = std::collections::BTreeSet::new();
        for seed in 0..24 {
            game.map_clear();
            game.random_setup(seed * 77 + 1);
            assert!(game.map_add_room(
                stairs,
                0.,
                0.,
                (seed as u16).wrapping_mul(5000),
                0,
                0,
                4,
                MAP_ROOM_FLAG_DUAL_LEVEL,
                0,
                3,
                65535,
                0
            ));
            (game.map.map_add_level, game.map.map_add_area, game.map.map_add_difficulty) = (5, 12, 42);
            assert!(game.desert_add(0), "seed {seed}");
            assert_eq!(game.map.num_map_room, 23);
            let all = reachable(&game, 0, None);
            assert_eq!(all.len(), 23, "seed {seed}");
            let links = (1..23)
                .map(|room| neighbors(&game, room).into_iter().filter(|&other| other > 0).count())
                .sum::<usize>()
                / 2;
            assert!((24..=25).contains(&links), "seed {seed}");
            circuits.insert(links + 1 - ROOMS);
        }
        assert_eq!(circuits, [3, 4].into_iter().collect());
    }

    #[test]
    fn test_game_desert_selects_caves_entry_and_minimap_only_compacts_centers() {
        for count in [1usize, 2, 4] {
            let mut room = TestRoom::new();
            room.input.player_device_type = std::array::from_fn(|i| if i < count { i as u8 + 1 } else { 0 });
            room.call("MAPGEN.SETUP", &[]);
            let entry =
                (0..room.map.num_map_room).find(|&r| room.map_get(r as i32, MAP_ROOM_AREA) == Some(12)).unwrap();
            let previous = neighbors(&room, entry).into_iter().find(|&r| r < entry).unwrap();
            assert_eq!(room.map_get(previous as i32, MAP_ROOM_AREA), Some(3));
            assert_eq!(room.call("WTEST.PICKROOM", &[16]), entry as i32);
            assert_eq!(room.call("WTEST.NEIGHBOROF", &[entry as i32]), previous as i32);
            assert!(neighbors(&room, entry).len() >= 2);
            room.map.map_current_room = entry;
            let next = neighbors(&room, entry).into_iter().find(|&r| r > entry).unwrap();
            let center = room.automap_room_center(entry, false);
            let expanded = room.automap_room_center(next, false);
            let compact = room.automap_room_center(next, true);
            assert_eq!(room.automap_room_center(entry, true), center);
            for i in 0..2 {
                assert!((compact[i] - center[i] - (expanded[i] - center[i]) * 0.75).abs() < 0.01);
            }
            room.map.map_current_room = previous;
            assert_eq!(room.automap_room_center(entry, true), center);
        }
    }

    #[test]
    fn desert_faith_altar_can_be_reached_on_foot_from_real_campaign_gate() {
        let mut room = TestRoom::new();
        room.call("MAPGEN.SETUP", &[]);
        let file = room.file("DESSHRN0", SDF_FILE_IS_SRF);
        let shrine = (0..room.map.num_map_room as i32)
            .find(|&n| room.map_get(n, MAP_ROOM_SRF) == Some(file as i32))
            .unwrap() as u16;
        let from = neighbors(&room, shrine)[0];
        let player = room.spawn_player([0., 0.], 0);
        room.call("MAPGEN.SETCURRENTROOM", &[from as i32]);
        room.call("CDOOR.CHANGEROOM", &[shrine as i32, 0]);
        assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(shrine as i32));
        let altar_script = room.file("CDQALTAR", SDF_FILE_IS_RUN);
        let altar = (0..MAX_CHARACTER as u32)
            .map(Character::nth)
            .find(|&ch| {
                room.is_alive(ch) && room.object.main_character_script_start[ch.number() as usize] == altar_script
            })
            .unwrap();
        let goal = crate::world::room::RoomPlace::new([0.; 3], room.mem.u16(MAP_ROOM_DATA + shrine as u32 * 40 + 8))
            .apply_flat([-0.5, 12.5]);
        let start = room.place(player);
        let mut reached = false;
        for _ in 0..800 {
            let pos = room.place(player);
            let delta = [goal[0] - pos[0], goal[1] - pos[1]];
            let len = delta[0].hypot(delta[1]);
            if len < 1.25 {
                reached = true;
                break;
            }
            room.point(delta.map(|v| v / len));
            room.play(1);
        }
        room.point([0., 0.]);
        let end = room.place(player);
        let altar_pos = room.place(altar);
        println!("Faith approach {start:?} → {end:?}, prayer at {altar_pos:?}");
        assert!(reached, "physical altar approach must remain walkable");
        assert!((end[0] - altar_pos[0]).hypot(end[1] - altar_pos[1]) < 4.65);
        assert_eq!(room.call_as(altar.ptr(), "DQUEST.COMPLETE", &[]), 0, "no seals, no premature quest completion");
        assert_eq!(room.call("DQUEST.RESTORED", &[]), 0);
    }
}
