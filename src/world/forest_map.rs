// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The map of the Forest, between the Sewers and the Caves.
//!
//! Other levels add one room after the other at random places.  The Forest is planned as a whole, because
//! its paths have to split and meet again, and nobody should get around its two bosses:
//!
//! ```text
//!                   CITY                            SHORT_1 -- SHORT_2
//!                     |                              /              \
//!         LOWER_1 -- LOWER_2                        /                \
//!          /             \                         /                  \
//! ENTRY - FORK - UPPER - MEETING - BOSS - PATH - FORK_2 - LONG_1 - LONG_2 - MEETING_2 - LAST_BOSS - SHRINE - EXIT
//! ```

use crate::prelude::*;

const ENTRY: usize = 0;
const FORK: usize = 1;
const UPPER: usize = 2;
const MEETING: usize = 3;
const LOWER_1: usize = 4;
const LOWER_2: usize = 5;
const CITY: usize = 6;
const BOSS: usize = 7;
const PATH: usize = 8;
const FORK_2: usize = 9;
const LONG_1: usize = 10;
const LONG_2: usize = 11;
const MEETING_2: usize = 12;
const SHORT_1: usize = 13;
const SHORT_2: usize = 14;
const LAST_BOSS: usize = 15;
const SHRINE: usize = 16;
const EXIT: usize = 17;
/// How many rooms there are.  The two others are the stairs of the Sewers, and the first room of the Caves.
const ROOMS: usize = 18;
const STAIRS: usize = 18;
const CAVES: usize = 19;

/// Which rooms are next to each other, in the order in which they're connected.  A room is added to the map
/// with the first way that leads to it.
const WAYS: [[usize; 2]; 21] = [
    [STAIRS, ENTRY],
    [ENTRY, FORK],
    [FORK, UPPER],
    [UPPER, MEETING],
    [FORK, LOWER_1],
    [LOWER_1, LOWER_2],
    [LOWER_2, MEETING],
    [LOWER_2, CITY],
    [MEETING, BOSS],
    [BOSS, PATH],
    [PATH, FORK_2],
    [FORK_2, LONG_1],
    [LONG_1, LONG_2],
    [LONG_2, MEETING_2],
    [FORK_2, SHORT_1],
    [SHORT_1, SHORT_2],
    [SHORT_2, MEETING_2],
    [MEETING_2, LAST_BOSS],
    [LAST_BOSS, SHRINE],
    [SHRINE, EXIT],
    [EXIT, CAVES],
];

/// One of them is added if there's space for it.
const SHORTCUTS: [[usize; 2]; 2] = [[LONG_1, SHORT_1], [LONG_2, SHORT_2]];

/// Where a room is, counted in steps from the stairs, or from the first boss for those after it.  First how
/// far along the way, then how far to the side of the other path, then how much it's moved by the tilt.
const PLACES: [[f32; 3]; 20] = [
    [1.0, 0.0, 0.0],
    [2.0, 0.0, 0.0],
    [3.0, 0.0, 1.0],
    [4.0, 0.0, 0.0],
    [2.55, 0.95, 0.0],
    [3.45, 0.95, 0.0],
    [3.45, 1.95, 0.0],
    [5.0, 0.0, 0.0],
    [1.0, 0.0, 0.0],
    [2.0, 0.0, 0.0],
    [3.0, 0.0, 1.0],
    [4.0, 0.0, -1.0],
    [5.0, 0.0, 0.0],
    [2.8, -1.0, 0.0],
    [4.2, -1.0, 0.0],
    [6.0, 0.0, 0.0],
    [7.0, 0.0, 1.0],
    [8.0, 0.0, 2.0],
    [0.0, 0.0, 0.0],
    [9.0, 0.0, 3.0],
];

/// The files without a job of their own.
const JUNGLE: [&str; 13] = [
    "JUNGLE00", "JUNGLE01", "JUNGLE02", "JUNGLE03", "JUNGLE04", "JUNGLE05", "JUNGLE06", "JUNGLE07", "JUNGLE08",
    "JUNGLE09", "JUNGLE10", "JUNGLE11", "JUNGLE12",
];
/// These have three gates.
const FORKS: [u8; 4] = [0, 4, 7, 11];
/// These only have two gates, and are too narrow for the second part.
const NARROW: [u8; 2] = [2, 6];
/// These have a Core Golem.  Each path of the second part gets one.
const GOLEMS: [u8; 3] = [1, 3, 10];
const OTHERS: [u8; 4] = [5, 8, 9, 12];

/// The only wall of the city where people arrive, at the bridge.
const CITY_WALL: u8 = 13;
/// The number for no wall in a room of the map.
const NO_WALL: u8 = 255;

/// How often a random plan is tried.
const RANDOM_TRIES: usize = 20;
/// Then the way goes in all of these directions from each door of the stairs, until something fits.
const SAFE_TURNS: [f32; 5] = [-20.0, -10.0, 0.0, 10.0, 20.0];
const SAFE_TRIES: usize = 4;

// ---- random numbers

/// Its own random numbers, so that a plan that doesn't fit has no effect on the rest of the map.
struct Dice(u32);

impl Dice {
    fn new(seed: u32) -> Dice {
        // Zero would stay zero
        Dice(if seed == 0 { 0x9E3779B9 } else { seed })
    }

    fn roll(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// From 0 to one less than the number.
    fn below(&mut self, number: usize) -> usize {
        self.roll() as usize % number
    }

    /// Either 1.0 or -1.0.
    fn sign(&mut self) -> f32 {
        if self.below(2) == 0 {
            -1.0
        } else {
            1.0
        }
    }

    fn shuffled<const N: usize>(&mut self, mut list: [u8; N]) -> [u8; N] {
        for i in (1..N).rev() {
            list.swap(i, self.below(i + 1));
        }
        list
    }
}

// ---- walls

/// A wall of a room where a door can be, seen from above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct DoorWall {
    pub(super) number: u8,
    /// Where it leads to, with a length of 1.0, before the room is turned
    pub(super) way: [f32; 2],
}

/// Gives the angle of a room in radians.
fn radians(rotation: u16) -> f32 {
    rotation as f32 * (2.0 * PI / 65536.0)
}

/// Finds the wall that leads there best, like `room_find_best_wall()`.
pub(super) fn best_wall(walls: &[DoorWall], rotation: u16, way: [f32; 2], used: &[u8]) -> Option<u8> {
    let (sine, cosine) = radians(rotation).sin_cos();
    let mut best = None;
    let mut best_dot = 0.707;
    for wall in walls.iter().filter(|wall| !used.contains(&wall.number)) {
        let [x, y] = wall.way;
        let dot = (cosine * x - sine * y) * way[X] + (sine * x + cosine * y) * way[Y];
        if dot > best_dot {
            (best, best_dot) = (Some(wall.number), dot);
        }
    }
    best
}

// ---- the plan

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PlannedRoom {
    file: &'static str,
    place: [f32; 2],
    rotation: u16,
}

struct Plan {
    rooms: [PlannedRoom; ROOMS],
    stairs: [f32; 2],
    caves: [f32; 2],
}

/// How the paths are laid out.
struct Layout {
    /// The direction of the way, in radians
    axis: f32,
    /// How much it turns at the first boss
    bend: f32,
    /// Feet from one room to the next
    step: f32,
    /// Which side the city is on, 1.0 or -1.0
    side: f32,
    tilt: f32,
}

impl Layout {
    fn random(axis: f32, dice: &mut Dice) -> Layout {
        Layout {
            axis,
            step: (180 + dice.below(51)) as f32,
            side: dice.sign(),
            bend: dice.sign() * ((30 + dice.below(31)) as f32).to_radians(),
            tilt: (dice.below(25) as f32 - 12.0) * 0.01,
        }
    }

    /// With more space between the rooms.
    fn safe(axis: f32, dice: &mut Dice) -> Layout {
        let (side, bend) = (dice.sign(), dice.sign() * 35.0_f32.to_radians());
        Layout { axis, step: 240.0, side, bend, tilt: 0.0 }
    }

    /// Where something is that's so many steps away from there.
    fn place(&self, from: [f32; 2], axis: f32, [along, aside, tilts]: [f32; 3]) -> [f32; 2] {
        let (sine, cosine) = axis.sin_cos();
        let aside = aside * self.side + tilts * self.tilt;
        on_map([
            from[X] + self.step * (along * cosine - aside * sine),
            from[Y] + self.step * (along * sine + aside * cosine),
        ])
    }
}

/// The map only knows places in steps of 10 feet.
fn on_map(place: [f32; 2]) -> [f32; 2] {
    place.map(|i| ((i * 0.1 + 32768.0) as i32 as u16 as f32 - 32768.0) * 10.0)
}

/// Chooses which file is used for which room.  Every file is there once.
fn choose_files(dice: &mut Dice) -> [&'static str; ROOMS] {
    let mut files = [""; ROOMS];
    files[CITY] = "ELFTWN0";
    files[BOSS] = "JUNGBOS0";
    files[LAST_BOSS] = "JUNGBOS1";
    files[SHRINE] = "JUNGSHRN";
    files[EXIT] = "JUNGCAV0";

    let [a, b, c, left] = dice.shuffled(FORKS);
    let single = dice.shuffled([NARROW[0], NARROW[1], left]);
    for (room, file) in [FORK, MEETING, LOWER_2, ENTRY, UPPER, LOWER_1].into_iter().zip([a, b, c].iter().chain(&single))
    {
        files[room] = JUNGLE[*file as usize];
    }

    let [long, short, left] = dice.shuffled(GOLEMS);
    files[[LONG_1, LONG_2][dice.below(2)]] = JUNGLE[long as usize];
    files[[SHORT_1, SHORT_2][dice.below(2)]] = JUNGLE[short as usize];
    let [a, b, c, d] = OTHERS;
    let mut others = dice.shuffled([a, b, c, d, left]).into_iter();
    for file in files.iter_mut().filter(|file| file.is_empty()) {
        *file = JUNGLE[others.next().expect("more rooms than files") as usize];
    }
    files
}

impl Plan {
    /// Gives nothing if one of the rooms can't have its doors where the others are.
    fn new(stairs: [f32; 2], layout: &Layout, dice: &mut Dice, walls: &impl Fn(&str) -> Vec<DoorWall>) -> Option<Plan> {
        let boss = layout.place(stairs, layout.axis, PLACES[BOSS]);
        let place = |room: usize| match room {
            ..=BOSS | STAIRS => layout.place(stairs, layout.axis, PLACES[room]),
            _ => layout.place(boss, layout.axis + layout.bend, PLACES[room]),
        };
        let files = choose_files(dice);
        let rooms = std::array::from_fn(|i| PlannedRoom { file: files[i], place: place(i), rotation: 0 });
        let mut plan = Plan { rooms, stairs, caves: place(CAVES) };
        for room in 0..ROOMS {
            let ways = plan.ways_from(room);
            let only = (room == CITY).then_some(CITY_WALL);
            plan.rooms[room].rotation = turn_to(&walls(files[room]), &ways, only, dice.roll() as u16)?;
        }
        Some(plan)
    }

    fn place(&self, room: usize) -> [f32; 2] {
        match room {
            STAIRS => self.stairs,
            CAVES => self.caves,
            _ => self.rooms[room].place,
        }
    }

    /// The directions from a room to those next to it, in the order in which they'll be connected.
    fn ways_from(&self, room: usize) -> Vec<[f32; 2]> {
        let others = WAYS.iter().filter_map(|way| match *way {
            [from, to] if from == room => Some(to),
            [from, to] if to == room => Some(from),
            _ => None,
        });
        let [x, y] = self.place(room);
        others
            .map(|other| {
                let way = [self.place(other)[X] - x, self.place(other)[Y] - y];
                way.map(|i| i / (way[X].hypot(way[Y]) + 0.0001))
            })
            .collect()
    }
}

/// Turns a room until it has a door for each of the ways.
fn turn_to(walls: &[DoorWall], ways: &[[f32; 2]], only: Option<u8>, start: u16) -> Option<u16> {
    let fits = |rotation: &u16| {
        let mut used = vec![];
        ways.iter().all(|way| {
            let wall = best_wall(walls, *rotation, *way, &used);
            used.extend(wall);
            wall.is_some() && (only.is_none() || wall == only)
        })
    };
    (0..128).map(|i: u16| start.wrapping_add(i * 512)).find(fits)
}

// ---- on the map

impl Game {
    /// The walls of a compressed room where a door can be.
    pub(super) fn forest_door_walls(&self, srf: Ptr) -> Vec<DoorWall> {
        let vertices = srf + self.sdf_read_unsigned_int(srf + SRF_VERTEX_OFFSET) + 2;
        let walls = srf + self.sdf_read_unsigned_int(srf + SRF_EXTERIOR_WALL_OFFSET);
        let count = self.sdf_read_unsigned_short(walls) as u32;
        let corner = |wall: u32| {
            let vertex = self.sdf_read_unsigned_short(walls + 2 + wall * 3) as u32;
            self.srf_xy(vertices + vertex * 6)
        };
        let door_wall = |wall: u32| {
            let ([x1, y1], [x2, y2]) = (corner((wall + count - 1) % count), corner(wall));
            let length = (x2 - x1).hypot(y2 - y1) + 0.000001;
            DoorWall { number: wall as u8, way: [(y2 - y1) / length, (x1 - x2) / length] }
        };
        let is_door = |wall: &u32| self.mem[walls + 4 + wall * 3] & 15 >= ROOM_WALL_FLAG_LOW_DOOR;
        (0..count.min(NO_WALL as u32)).filter(is_door).map(door_wall).collect()
    }

    /// The directions in which the doors of a room on the map lead, that aren't used yet.
    pub(super) fn forest_open_doors(&self, room: u16) -> Vec<f32> {
        let data = MAP_ROOM_DATA + room as u32 * 40;
        let turn = radians(self.mem.u16(data + 8));
        let used = self.mem.slice(data + 24, 5);
        let mut walls = self.forest_door_walls(self.model_slot_get_ptr(data));
        walls.retain(|wall| !used.contains(&wall.number));
        walls.iter().map(|wall| wall.way[Y].atan2(wall.way[X]) + turn).collect()
    }

    /// Adds the rooms to the map as they're planned.  Some of them may be there even if it fails.
    fn forest_build(&mut self, plan: &Plan, stairs: u16, dice: &mut Dice) -> bool {
        let first = self.map.num_map_room;
        let number = |room: usize| if room == STAIRS { stairs } else { first + room as u16 };
        for [from, to] in WAYS.into_iter().filter(|[_, to]| *to != CAVES) {
            let is_new = number(to) == self.map.num_map_room;
            let fits = match is_new {
                true => self.forest_add_room(&plan.rooms[to], to, number(from), dice),
                false => self.map_connect_rooms(number(from), number(to)),
            };
            if !fits {
                return false;
            }
        }
        if self.mem[MAP_ROOM_DATA + number(CITY) as u32 * 40 + 24] != CITY_WALL {
            return false;
        }
        let shortcut = dice.below(2);
        for i in [shortcut, 1 - shortcut] {
            let [a, b] = SHORTCUTS[i].map(number);
            if self.map_connect_rooms(a, b) {
                break;
            }
        }
        // Rooms that came later can be in the way too
        !self.forest_ways_are_blocked(stairs)
    }

    fn forest_add_room(&mut self, room: &PlannedRoom, number: usize, from: u16, dice: &mut Dice) -> bool {
        let index = self.sdf_find_filetype(room.file, SDF_FILE_IS_SRF);
        let srf = self.sdf_index_get_data(index);
        let flags = match number {
            CITY => MAP_ROOM_FLAG_TOWN,
            BOSS | LAST_BOSS => MAP_ROOM_FLAG_BOSS,
            SHRINE => MAP_ROOM_FLAG_VIRTUE,
            EXIT => MAP_ROOM_FLAG_DUAL_LEVEL,
            _ => 0,
        };
        let flags = flags | self.map.map_add_flags | MAP_ROOM_FLAG_OUTSIDE;
        let difficulty = match number {
            CITY => 0,
            _ => self.map.map_add_difficulty.saturating_add(1 + dice.below(50) as u8),
        };
        let (level, area) = (self.map.map_add_level, self.map.map_add_area);
        let [x, y] = room.place;
        self.map_add_room(srf, x, y, room.rotation, dice.roll() as u8, 0, level, flags, difficulty, area, from, 0)
    }

    /// TRUE if a way between the rooms from this one on goes through some other room.
    pub(super) fn forest_ways_are_blocked(&mut self, first: u16) -> bool {
        let next = |game: &Game, room: u16, door: u32| {
            let data = MAP_ROOM_DATA + room as u32 * 40;
            (game.mem.u16(data + 14 + door * 2), game.mem[data + 24 + door])
        };
        for room in first..self.map.num_map_room {
            for door in 0..5 {
                let (other, wall) = next(self, room, door);
                if other <= room || other >= self.map.num_map_room {
                    continue;
                }
                let back = (0..5).map(|door| next(self, other, door)).find(|(to, _)| *to == room);
                if back.is_none_or(|(_, other_wall)| self.map_doors_overlap(room, wall, other, other_wall)) {
                    return true;
                }
            }
        }
        false
    }

    /// Adds the Forest behind a room.  Level, area, flags and difficulty are the ones that
    /// [`MAP_ROOM_ADD`] would use.  Nothing changes if there's no space for it.
    pub fn forest_add(&mut self, stairs: u16) -> bool {
        let first = self.map.num_map_room;
        if stairs >= first || first as usize + ROOMS > MAX_MAP_ROOM as usize {
            return false;
        }
        let seed = (0..4).fold(0, |seed, _| seed << 8 | self.random_number() as u32);
        let doors = self.forest_open_doors(stairs);
        if doors.is_empty() {
            return false;
        }
        let mut dice = Dice::new(seed);
        for _ in 0..RANDOM_TRIES {
            let axis = doors[dice.below(doors.len())] + (dice.below(49) as f32 - 24.0).to_radians();
            let layout = Layout::random(axis, &mut dice);
            if self.forest_try(stairs, &layout, &mut dice) {
                return true;
            }
        }
        for door in doors {
            for turn in SAFE_TURNS {
                for _ in 0..SAFE_TRIES {
                    let layout = Layout::safe(door + turn.to_radians(), &mut dice);
                    if self.forest_try(stairs, &layout, &mut dice) {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn forest_try(&mut self, stairs: u16, layout: &Layout, dice: &mut Dice) -> bool {
        let first = self.map.num_map_room;
        let data = MAP_ROOM_DATA + stairs as u32 * 40;
        let place = [4, 6].map(|i| (self.mem.u16(data + i) as f32 - 32768.0) * 10.0);
        let walls = |name: &str| {
            let index = self.sdf_find_filetype(name, SDF_FILE_IS_SRF);
            if index == NULL {
                log!("ERROR:  There's no {name}.SRF for the Forest");
                return vec![];
            }
            self.forest_door_walls(self.sdf_index_get_data(index))
        };
        let Some(plan) = Plan::new(place, layout, dice, &walls) else { return false };
        if self.forest_build(&plan, stairs, dice) {
            return true;
        }
        while self.map.num_map_room > first {
            self.map_remove_room();
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::test_room::TestRoom;

    /// Rooms that can be reached from the stairs, without going through some of them.
    fn reachable(ways: &[[usize; 2]], without: &[usize]) -> Vec<usize> {
        let mut found = vec![STAIRS];
        let mut i = 0;
        while i < found.len() {
            for [a, b] in ways {
                for [from, to] in [[*a, *b], [*b, *a]] {
                    if from == found[i] && !found.contains(&to) && !without.contains(&to) {
                        found.push(to);
                    }
                }
            }
            i += 1;
        }
        found
    }

    fn all_ways() -> Vec<[usize; 2]> {
        WAYS.into_iter().chain(SHORTCUTS).collect()
    }

    #[test]
    fn nobody_gets_around_the_bosses() {
        let ways = all_ways();
        assert_eq!(reachable(&ways, &[]).len(), ROOMS + 2);
        let before_the_first = reachable(&ways, &[BOSS]);
        assert!([PATH, LAST_BOSS, EXIT, CAVES].iter().all(|room| !before_the_first.contains(room)));
        assert!(before_the_first.contains(&CITY));
        let before_the_last = reachable(&ways, &[LAST_BOSS]);
        assert!([SHRINE, EXIT, CAVES].iter().all(|room| !before_the_last.contains(room)));
        assert!(before_the_last.contains(&MEETING_2));
    }

    #[test]
    fn there_are_two_paths_in_each_part() {
        for room in [UPPER, LOWER_1, LOWER_2] {
            assert!(reachable(&WAYS, &[room]).contains(&BOSS), "{room}");
        }
        for room in [LONG_1, LONG_2, SHORT_1, SHORT_2] {
            assert!(reachable(&WAYS, &[room]).contains(&LAST_BOSS), "{room}");
        }
        // The city is on the way to nowhere
        assert_eq!(reachable(&all_ways(), &[CITY]).len(), ROOMS + 1);
    }

    #[test]
    fn every_file_is_used_once() {
        for seed in 1..200 {
            let mut files = choose_files(&mut Dice::new(seed)).to_vec();
            for paths in [[LONG_1, LONG_2], [SHORT_1, SHORT_2]] {
                let golems = paths.iter().filter(|room| GOLEMS.map(|i| JUNGLE[i as usize]).contains(&files[**room]));
                assert!(golems.count() > 0, "seed {seed}");
            }
            files.sort_unstable();
            files.dedup();
            assert_eq!(files.len(), ROOMS);
        }
    }

    #[test]
    fn rooms_turn_until_their_doors_fit() {
        let walls = [(1, [1.0, 0.0]), (2, [0.0, 1.0])].map(|(number, way)| DoorWall { number, way });
        let ways = [[0.0, 1.0], [-1.0, 0.0]];
        let rotation = turn_to(&walls, &ways, None, 0).unwrap();
        assert_eq!(best_wall(&walls, rotation, ways[0], &[]), Some(1));
        assert_eq!(best_wall(&walls, rotation, ways[1], &[1]), Some(2));
        // There's no third door, and no other wall for the first one
        assert_eq!(turn_to(&walls, &[[0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]], None, 0), None);
        assert_eq!(turn_to(&walls, &ways, Some(2), 0), None);
    }

    /// Which rooms are next to a room of the map.
    fn next_to(room: &TestRoom, number: u16) -> Vec<u16> {
        let data = MAP_ROOM_DATA + number as u32 * 40;
        (0..5).map(|i| room.mem.u16(data + 14 + i * 2)).filter(|other| *other != 65535).collect()
    }

    #[test]
    fn it_fits_behind_the_sewers() {
        let mut room = TestRoom::new();
        let srf = room.file("SEWERST0", SDF_FILE_IS_SRF);
        for seed in 0..60 {
            room.random_setup(seed * 77 + 1);
            room.map_clear();
            let turn = seed as u16 * 5000;
            assert!(room.map_add_room(srf, 0.0, 0.0, turn, 0, 0, 2, MAP_ROOM_FLAG_DUAL_LEVEL, 0, 2, 65535, 0));
            (room.map.map_add_level, room.map.map_add_area, room.map.map_add_difficulty) = (3, 11, 42);
            assert!(room.forest_add(0), "seed {seed}");
            assert_eq!(room.map.num_map_room as usize, ROOMS + 1);

            // The stairs are room 0 here
            let number = |room: usize| if room == STAIRS { 0 } else { room as u16 + 1 };
            for [from, to] in WAYS.into_iter().filter(|[_, to]| *to != CAVES) {
                assert!(next_to(&room, number(from)).contains(&number(to)), "seed {seed}: {from} to {to}");
            }
            assert_eq!(next_to(&room, number(CITY)), [number(LOWER_2)]);
            assert_eq!(
                room.mem[MAP_ROOM_DATA + number(BOSS) as u32 * 40 + 13],
                MAP_ROOM_FLAG_BOSS | MAP_ROOM_FLAG_OUTSIDE
            );
        }
    }

    #[test]
    fn nothing_is_left_when_there_is_no_space() {
        let mut room = TestRoom::new();
        let [stairs, wall] = ["SEWERST0", "JUNGBOS0"].map(|name| room.file(name, SDF_FILE_IS_SRF));
        room.map_clear();
        assert!(room.map_add_room(stairs, 0.0, 0.0, 0, 0, 0, 2, MAP_ROOM_FLAG_DUAL_LEVEL, 0, 2, 65535, 0));
        // All around the stairs
        for i in 0..90 {
            let (y, x) = (i as f32 * 0.35).sin_cos();
            let distance = 180.0 + (i / 18) as f32 * 30.0;
            room.map_add_room(wall, x * distance, y * distance, 0, 0, 0, 3, 0, 0, 11, 65535, 0);
        }
        let before = room.map.num_map_room;
        room.map.map_add_level = 3;
        assert!(before > 4 && !room.forest_add(0));
        assert_eq!(room.map.num_map_room, before);
        assert_eq!(next_to(&room, 0), []);
    }
}
