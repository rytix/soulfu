// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Draws real rooms with the graphics card, to look at the pictures and to measure the time.  All of
//! these take long, so they only run when somebody asks for them, for example with
//! `cargo test --release gpu_scenes -- --ignored --nocapture --test-threads=1`.
//! No window is opened, and nothing is saved in the player's folder.  The pictures go in `target`.

use crate::graphics::{camera::Camera, gl, gpu::Gpu};
use crate::playtest::{self, drawing};
use crate::prelude::*;
use crate::world::test_room::TestRoom;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Instant;

const WIDTH: usize = 1920;
const HEIGHT: usize = 1080;
const ENEMIES: usize = 12;
const TOWNS: [&str; 4] = ["TOWN000", "CAVESTN0", "MINESTN0", "ELFTWN0"];
/// The rooms of the Desert, and some others
const ROOMS: [&str; 24] = [
    "JUNGLE09", "CELLR003", "DESERT00", "DESERT01", "DESERT02", "DESERT03", "DESERT04", "DESERT05", "DESERT06",
    "DESERT07", "DESERT08", "DESERT09", "DESERT10", "DESERT11", "DESERT12", "DESERT13", "DESERT14", "DESERT15",
    "DESERT16", "DESTOWN0", "DESBOSS0", "DESBOSS1", "DESSHRN0", "DESEXIT0",
];

/// A whole world with one player, and a card that draws it.
struct Scene {
    room: TestRoom,
    player: Character,
    card: Gpu,
    folder: PathBuf,
}

impl Scene {
    fn new(folder: &str, class: u8) -> Scene {
        let folder = PathBuf::from("target").join(folder);
        std::fs::create_dir_all(&folder).unwrap();
        let mut room = TestRoom::new();
        // This is only for opening the display without a window
        let [inputs, frames] = ["inputs.txt", "frames.txt"].map(|name| folder.join(name));
        std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
        playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
        assert!(playtest::active(), "a window would open");
        assert!(room.display_setup((WIDTH as u16, HEIGHT as u16), false));
        room.display_load_all_textures();
        for i in 0..32 {
            let [wave, shimmer] = ["MPWAWA", "MPSHIM"].map(|name| room.file(&format!("{name}{i:02}"), SDF_FILE_IS_RGB));
            room.water.texture_water[i] = room.mem.u32(wave + 2);
            room.water.texture_shimmer[i] = room.mem.u32(shimmer + 2);
        }
        playtest::stop_recording_for_benchmark();
        room.platform.set_test_gpu_renderer(true);
        room.display.line_mode = 3;
        room.display.volumetric_shadows_on = true;
        room.call("MAPGEN.SETUP", &[]);
        let player = room.spawn_player([0.0, 0.0], class);
        Scene { room, player, card: Gpu::without_window().unwrap(), folder }
    }

    /// The number of a room on the map.
    fn number(&mut self, name: &str) -> i32 {
        let srf = self.room.file(name, SDF_FILE_IS_SRF) as i32;
        let mut numbers = 0..self.room.map.num_map_room as i32;
        numbers.find(|number| self.room.map_get(*number, MAP_ROOM_SRF) == Some(srf)).expect("it isn't on the map")
    }

    /// The rooms on the other side of the doors.
    fn neighbors(&self, number: i32) -> Vec<i32> {
        let doors = MAP_ROOM_DATA + number as u32 * 40 + 14;
        let neighbors = (0..5).map(|door| self.room.mem.u16(doors + door * 2) as i32);
        neighbors.filter(|neighbor| *neighbor < self.room.map.num_map_room as i32).collect()
    }

    /// Walks into a room through a door.
    fn enter(&mut self, number: i32, from: i32) {
        self.room.call("MAPGEN.SETCURRENTROOM", &[from]);
        self.room.call("CDOOR.CHANGEROOM", &[number, 0]);
        assert_eq!(self.room.map_get(0, MAP_ROOM_CURRENT), Some(number));
    }

    fn height(&self, [x, y]: [f32; 2]) -> f32 {
        self.room.room_heightmap_height(self.room.common.roombuffer, x, y)
    }

    fn stand(&mut self, [x, y]: [f32; 2]) -> [f32; 3] {
        let z = self.height([x, y]);
        self.room.mem.set_floats(self.player.ptr(), &[x, y, z]);
        self.room.mem.set(self.player.floor_z(), z);
        [x, y, z]
    }

    /// Finds the place with the most room for enemies around it, near the middle.
    fn open_place(&self) -> ([f32; 2], Vec<[f32; 2]>) {
        let room = self.room.common.roombuffer;
        let waypoints = room + self.room.mem.u32(room + SRF_WAYPOINT_OFFSET);
        let waypoint = |i: u32| [0, 4].map(|part| self.room.mem.f32(waypoints + 2 + i * 8 + part));
        let mut places: Vec<_> = (0..self.room.mem[waypoints] as u32).map(waypoint).collect();
        places.push(self.room.place(self.player));
        // Some rooms have no waypoints
        places.extend((-24..=24).flat_map(|x| (-24..=24).map(move |y| [x as f32 * 4.0, y as f32 * 4.0])));
        places.sort_by(|a, b| a[X].hypot(a[Y]).total_cmp(&b[X].hypot(b[Y])));
        let mut best = ([0.0; 2], vec![]);
        for place in places.into_iter().filter(|place| self.height(*place).abs() < 79.9) {
            let around = self.places_around(place);
            if around.len() > best.1.len() {
                best = (place, around);
            }
            if best.1.len() == ENEMIES {
                break;
            }
        }
        best
    }

    /// Places that somebody can walk to, with some space between them.
    fn places_around(&self, [x, y]: [f32; 2]) -> Vec<[f32; 2]> {
        let mut places: Vec<[f32; 2]> = vec![];
        for radius in [3.5f32, 6.0, 9.0, 13.0, 17.0, 21.0, 25.0, 30.0] {
            for direction in 0..24 {
                let (sin, cos) = (direction as f32 * std::f32::consts::TAU / 24.0).sin_cos();
                let mut floor = self.height([x, y]);
                let can_walk = (1..=16).all(|step| {
                    let distance = radius * step as f32 / 16.0;
                    let before = std::mem::replace(&mut floor, self.height([x + distance * cos, y + distance * sin]));
                    floor.abs() < 79.9 && (floor - before).abs() < 1.75
                });
                let place = [x + radius * cos, y + radius * sin];
                let is_far = |other: &[f32; 2]| (place[X] - other[X]).hypot(place[Y] - other[Y]) > 2.0;
                if can_walk && places.iter().all(is_far) {
                    places.push(place);
                }
                if places.len() == ENEMIES {
                    return places;
                }
            }
        }
        places
    }

    fn spawn_enemies(&mut self, places: &[[f32; 2]]) {
        for (i, place) in places.iter().enumerate() {
            let enemy = self.room.spawn(if i % 3 == 0 { "CWUFF" } else { "CPORC" }, *place, TEAM_MONSTER, 0);
            let floor = self.height(*place);
            self.room.mem.set(enemy.z(), floor);
            self.room.mem.set(enemy.floor_z(), floor);
        }
        self.room.run(12);
    }

    /// Asks for everything that can be seen, like the main loop does.
    fn look_at(&mut self, [x, y, z]: [f32; 3], turn: [u16; 2], distance: f32) {
        gl::skip(false);
        self.room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[44, 65, 34]);
        display_zbuffer_write_on();
        self.room.display_clear_buffers();
        let target = [x, y, z + 2.0];
        let camera = Camera { turn, turn_add: [0; 2], distance, wanted_distance: distance, target };
        self.room.display_look_from(&camera);
        display_texture_off();
        display_blend_off();
        display_shade_off();
        display_zbuffer_on();
        display_cull_on();
        self.room.draw_world();
    }

    fn picture(&mut self) -> Vec<u32> {
        gl::frame(|frame| self.card.picture(frame)).unwrap()
    }

    fn save(&self, name: &str, picture: &[u32]) {
        drawing::write_bmp(self.folder.join(format!("{name}.bmp")).to_str().unwrap(), WIDTH, picture).unwrap();
    }

    /// Plays some frames while the camera turns.  Gives the milliseconds of each one: how long the
    /// processor needs until the card can start, and how long both of them need together.
    fn measure(&mut self, place: [f32; 3], frames: u16) -> Vec<[f64; 2]> {
        self.room.character_bone_frame_all();
        let mut times = vec![];
        for frame in 0..frames {
            let start = Instant::now();
            self.room.run(1);
            self.look_at(place, [frame.wrapping_mul(2730).wrapping_add(30000), 8000], 35.0);
            gl::frame(|frame| self.card.draw_unseen(frame));
            let sent = start.elapsed();
            self.card.wait();
            times.push([sent, start.elapsed()].map(|time| time.as_secs_f64() * 1000.0));
        }
        // The first ones send the textures
        times.split_off(8)
    }
}

/// What was drawn in memory for the same frame.
fn picture_in_memory() -> Vec<u32> {
    let mut picture = vec![];
    gl::show::<()>(|_, colors| {
        picture.extend_from_slice(colors);
        Ok(())
    })
    .unwrap();
    picture
}

/// Gives the middle one, and one that only 5% are slower than.
fn summary<const N: usize>(times: &[[f64; N]], which: usize) -> [f64; 2] {
    let mut times: Vec<_> = times.iter().map(|time| time[which]).collect();
    times.sort_by(f64::total_cmp);
    [times[times.len() / 2], times[times.len() * 95 / 100]]
}

#[test]
#[ignore = "compares and measures the towns"]
fn towns_look_the_same_as_in_memory() {
    let mut scene = Scene::new("gpu-towns", 0);
    for name in TOWNS {
        let number = scene.number(name);
        let from = scene.neighbors(number)[0];
        scene.enter(number, from);
        let (place, enemies) = scene.open_place();
        assert_eq!(enemies.len(), ENEMIES, "{name} is too narrow");
        let place = scene.stand(place);
        scene.room.run(2);
        scene.spawn_enemies(&enemies);
        let times = scene.measure(place, 48);
        let [processor, both] = [0, 1].map(|which| summary(&times, which));
        println!("{name}: processor {processor:.2?} ms, with the card {both:.2?} ms (middle, 95%)");

        scene.look_at(place, [30000, 8000], 35.0);
        let (card, memory) = (scene.picture(), picture_in_memory());
        scene.save(&format!("{name}-card"), &card);
        scene.save(&format!("{name}-memory"), &memory);
        let [average, percent] = drawing::difference(&card, &memory);
        println!("{name}: off by {average:.3} of 255, {percent:.2}% of the pixels by a lot");
        assert!(average < 1.0 && percent < 1.0, "{name} looks different");
    }
}

#[test]
#[ignore = "saves pictures of the castle's gates"]
fn castle_gates_from_all_sides() {
    let mut scene = Scene::new("gpu-gates", 2);
    let castle = scene.number("TOWN000");
    let neighbors = scene.neighbors(castle);
    assert_eq!(neighbors.len(), 2);
    for from in neighbors {
        scene.enter(castle, from);
        scene.room.run(75);
        let [x, y] = scene.room.place(scene.player);
        let place = [x, y, scene.room.mem.get(scene.player.z())];
        for i in 0..8u16 {
            let distance = [18.0, 25.0, 35.0, 60.0][i as usize % 4];
            scene.look_at(place, [i * 8 * 4051 % 65535, [6000, 8000, 11000, 2000][i as usize / 2]], distance);
            let picture = scene.picture();
            scene.save(&format!("{from}-{i}"), &picture);
        }
    }
}

/// The town of the gnomes has a separate step for the depth, only when it's drawn in memory.
#[test]
#[ignore = "compares two ways to draw a town"]
fn the_gnomes_dont_need_a_separate_depth() {
    let mut scene = Scene::new("gpu-gnomes", 0);
    let town = scene.number("CAVESTN0");
    let from = scene.neighbors(town)[0];
    scene.enter(town, from);
    scene.stand([0.0, 0.0]);
    scene.room.run(15);
    let shop = scene.room.particles("PSHOP")[0];
    let shop = [scene.room.mem.get(shop.x()), scene.room.mem.get(shop.y())];
    for (name, [x, y]) in [("middle", [0.0, 0.0]), ("shop", shop)] {
        let place = [x, y, scene.height([x, y])];
        for direction in 0..4 {
            let mut draw = |with_card| {
                scene.room.platform.set_test_gpu_renderer(with_card);
                scene.look_at(place, [direction * 16384, 8000], 35.0);
                let commands = gl::frame(|frame| frame.len()).unwrap();
                (commands, scene.picture(), picture_in_memory())
            };
            // The first one lets everything that depends on the last frame settle down
            draw(false);
            let (separate, together) = (draw(false), draw(true));
            assert!(separate.0 > together.0, "{name} {direction}: there's no separate depth");
            assert!(separate.1 == together.1, "{name} {direction}: the card draws something else");
            assert!(separate.2 == together.2, "{name} {direction}: the memory has something else");
        }
    }
}

#[test]
#[ignore = "measures many rooms"]
fn times_of_rooms() {
    let mut scene = Scene::new("gpu-rooms", 0);
    let mut table = String::from("room,enemies,processor_ms,processor_95_ms,both_ms,both_95_ms\n");
    // SOULFU_BENCH_ONLY=DESERT03,DESBOSS only plays these
    let only = std::env::var("SOULFU_BENCH_ONLY").unwrap_or_default();
    let is_wanted = |name: &&str| only.is_empty() || only.split(',').any(|start| name.starts_with(start));
    for name in ROOMS.into_iter().filter(is_wanted) {
        scene.room.obj_setup();
        scene.player = scene.room.spawn_player([0.0, 0.0], 0);
        let number = scene.number(name);
        let from = scene.neighbors(number)[0];
        scene.enter(number, from);
        let (place, mut enemies) = scene.open_place();
        let place = scene.stand(place);
        scene.room.run(2);
        // Special rooms have their own enemies
        if ["BOSS", "SHRN", "EXIT"].iter().any(|special| name.contains(special)) {
            enemies.clear();
        }
        let characters = scene.room.object.main_character_on.iter().filter(|on| **on != 0).count();
        enemies.truncate(MAX_CHARACTER as usize - characters);
        scene.spawn_enemies(&enemies);
        let times = scene.measure(place, 48);
        let [[processor, slow], [both, both_slow]] = [0, 1].map(|which| summary(&times, which));
        let line = format!("{name},{},{processor:.3},{slow:.3},{both:.3},{both_slow:.3}", enemies.len());
        println!("{line}");
        writeln!(table, "{line}").unwrap();
        let picture = scene.picture();
        scene.save(name, &picture);
    }
    std::fs::write(scene.folder.join("times.csv"), table).unwrap();
}

#[test]
#[ignore = "measures split screens"]
fn times_of_split_screens() {
    let mut scene = Scene::new("gpu-split", 0);
    scene.room.engine.play_game_active = true;
    scene.room.split.is_wanted = true;
    for name in ["CELLR003", "TOWN000", "JUNGLE09", "DESERT14"] {
        for enemies in [0, 10] {
            scene.start(name, enemies);
            for players in [1, 2, 4] {
                let [processor, both, logic] = scene.measure_split(players);
                println!("{name}, {enemies} enemies, {players} views: processor {processor:.2} ms, with the card {both:.2} ms, and {logic:.2} ms for the game itself");
                if enemies == 0 {
                    continue;
                }
                scene.room.display.volumetric_shadows_on = false;
                let flat = scene.measure_split(players)[1];
                scene.room.display.volumetric_shadows_on = true;
                scene.room.display.line_mode = 0;
                let no_lines = scene.measure_split(players)[1];
                scene.room.display.line_mode = 3;
                println!("      flat shadows {flat:.2} ms, no lines {no_lines:.2} ms");
            }
        }
    }
}

#[test]
#[ignore = "compares split screens"]
fn split_screens_look_the_same_as_in_memory() {
    let mut scene = Scene::new("gpu-split", 0);
    scene.room.engine.play_game_active = true;
    scene.room.split.is_wanted = true;
    for name in ["CELLR003", "JUNGLE09", "DESERT14"] {
        scene.start(name, 10);
        scene.room.character_bone_frame_all();
        for players in [2, 4] {
            scene.split(players);
            scene.look_from_all_sides(6000);
            let (card, memory) = (scene.picture(), picture_in_memory());
            scene.save(&format!("{name}-{players}-card"), &card);
            scene.save(&format!("{name}-{players}-memory"), &memory);
            let [average, percent] = drawing::difference(&card, &memory);
            println!("{name}, {players} views: off by {average:.3} of 255, {percent:.2}% of the pixels by a lot");
            assert!(average < 1.0 && percent < 1.0, "{name} looks different");
        }
    }
}

impl Scene {
    fn start(&mut self, name: &str, enemies: usize) {
        self.room.obj_setup();
        self.player = self.room.spawn_player([0.0, 0.0], 0);
        let number = self.number(name);
        let from = self.neighbors(number)[0];
        self.enter(number, from);
        let (place, mut places) = self.open_place();
        self.stand(place);
        self.room.run(2);
        places.truncate(enemies);
        self.spawn_enemies(&places);
    }

    /// Gives each player a part of the screen.
    fn split(&mut self, players: usize) {
        for player in 0..4 {
            let is_there = player < players;
            let ch = if is_there { self.player.number() } else { u16::MAX };
            self.room.mem.set_u16(LOCAL_PLAYER_CHARACTER + player as u32 * 2, ch);
            self.room.input.player_device_type[player] =
                if is_there { PLAYER_DEVICE_KEYBOARD + player as u8 } else { 0 };
        }
        (self.room.display.screen_x, self.room.display.screen_y) = (WIDTH as i32, HEIGHT as i32);
        self.room.split_update();
        assert_eq!(self.room.split.is_on(), players > 1);
    }

    /// Everybody looks at the first player, but not from the same side.
    fn look_from_all_sides(&mut self, turn: u16) {
        let [x, y] = self.room.place(self.player);
        let z = self.room.mem.get(self.player.z());
        if !self.room.split.is_on() {
            return self.look_at([x, y, z], [turn, 8000], 35.0);
        }
        for (i, camera) in self.room.split.cameras().enumerate() {
            let (turn, target) = ([turn.wrapping_add(i as u16 * 16384), 8000], [x, y, z + 2.0]);
            *camera = Camera { turn, turn_add: [0; 2], distance: 35.0, wanted_distance: 35.0, target };
        }
        gl::skip(false);
        display_zbuffer_write_on();
        self.room.display_clear_buffers();
        self.room.draw_views();
    }

    /// Gives the milliseconds until the card can start with a frame, until it has drawn it, and those of
    /// everything else in the game.
    fn measure_split(&mut self, players: usize) -> [f64; 3] {
        self.split(players);
        let mut times = vec![];
        for frame in 0..40u16 {
            let start = Instant::now();
            self.room.run(1);
            self.room.character_bone_frame_all();
            let logic = start.elapsed();
            let start = Instant::now();
            self.look_from_all_sides(frame.wrapping_mul(1638));
            gl::frame(|frame| self.card.draw_unseen(frame));
            let sent = start.elapsed();
            self.card.wait();
            times.push([sent, start.elapsed(), logic].map(|time| time.as_secs_f64() * 1000.0));
        }
        // The first ones send the textures
        let times = times.split_off(8);
        [0, 1, 2].map(|which| summary(&times, which)[0])
    }
}
