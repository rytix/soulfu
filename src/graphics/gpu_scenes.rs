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
    fn places_around(&self, place: [f32; 2]) -> Vec<[f32; 2]> {
        self.places_around_n(place, ENEMIES)
    }

    fn places_around_n(&self, [x, y]: [f32; 2], count: usize) -> Vec<[f32; 2]> {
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
                if places.len() == count {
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

// Unlike the single-camera campaign timing, this submits all native
// independent player views in one frame and waits for the same GPU once.
// No window, swapchain, readback or presentation time is measured.
#[test]
#[ignore = "measures real independent 1, 2 and 4 player views at 1080p"]
fn times_of_independent_player_views() {
    let home = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/wgpu-split-home")
        .canonicalize()
        .expect("create isolated target/wgpu-split-home first");
    for var in ["HOME", "USERPROFILE"] {
        let actual = PathBuf::from(std::env::var_os(var).expect("set isolated QA home"))
            .canonicalize()
            .unwrap();
        assert_eq!(actual, home, "refuse non-isolated QA home");
    }
    let profile = std::env::var_os("SOULFU_BENCH_PROFILE").is_some();
    let reuse = profile && std::env::var_os("SOULFU_BENCH_REUSE_COLOR").is_some();
    let pose = std::env::var_os("SOULFU_SPLIT_POSE_CACHE").as_deref() != Some(std::ffi::OsStr::new("0"));
    let folder = match (profile, reuse, pose) {
        (true, true, true) => "gpu-split-profile-pose-on-reuse",
        (true, true, false) => "gpu-split-profile-pose-off-reuse",
        (true, false, true) => "gpu-split-profile-pose-on-fresh",
        (true, false, false) => "gpu-split-profile-pose-off-fresh",
        _ => "gpu-split-views",
    };
    // Keep explicit A/B outputs separate from existing published baselines.
    let folder=match std::env::var_os("SOULFU_BULK_NATIVE_PRIMITIVES").as_deref() {
        Some(value) if value==std::ffi::OsStr::new("1")=>format!("{folder}-bulk-on"),
        Some(value) if value==std::ffi::OsStr::new("0")=>format!("{folder}-bulk-off"),
        _=>folder.to_owned(),
    };
    let mut scene = Scene::new(&folder, 0);
    let target = reuse.then(|| scene.card.profile_color_target((WIDTH, HEIGHT)));
    let mut profile_table = String::from(
        "room,players,frame,sim_ms,view_cpu_ms,submit_cpu_ms,wait_ms,total_ms,commands,paints,corners,steps,resident_forest,resident_commands,resident_vertices,pose_cache_hits,pose_cache_calculated,pose_cache_bypassed,pose_cache_peak_bytes\n",
    );
    if profile {
        let adapter = scene.card.profile_adapter();
        let report = format!(
            "name={}\nbackend={:?}\ndevice_type={:?}\ndebug_assertions_enabled={}\nreused_color_target={}\nsplit_pose_requested={pose}\n",
            adapter.name,
            adapter.backend,
            adapter.device_type,
            cfg!(debug_assertions),
            reuse
        );
        println!("{report}");
        std::fs::write(scene.folder.join("adapter.txt"), report).unwrap();
    }
    let player_filter = std::env::var("SOULFU_BENCH_PLAYERS").unwrap_or_default();
    let mut table = String::from(
        "room,players,additional_enemies,average_fps,median_ms,p95_ms,max_ms,frames_le_16_67ms,total_frames\n",
    );
    for name in ["CELLR003", "JUNGLE09", "MINESTN0", "WIZRUN00"] {
        let only = std::env::var("SOULFU_BENCH_ONLY").unwrap_or_default();
        if !only.is_empty() && !only.split(',').any(|start| name.starts_with(start)) {
            continue;
        }
        let number = scene.number(name);
        let from = scene.neighbors(number)[0];
        for players in [1usize, 2, 4] {
            if !player_filter.is_empty()
                && !player_filter.split(',').any(|part| part.parse::<usize>().ok() == Some(players))
            {
                continue;
            }
            // Fresh population for each case; the world advances once,
            // irrespective of how many parts the renderer draws.
            scene.room.obj_setup();
            scene.room.input.player_device_type.fill(0);
            for p in 0..MAX_LOCAL_PLAYER {
                scene.room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, MAX_CHARACTER);
            }
            scene.player = scene.room.spawn_player([0.0, 0.0], 0);
            scene.enter(number, from);
            let (place, _) = scene.open_place();
            let positions = scene.places_around_n(place, ENEMIES + 3);
            assert!(positions.len() >= 3, "{name} lacks walkable local party locations");
            scene.stand(place);
            let mut heroes = vec![scene.player];
            for p in 1..players {
                let point = positions[p - 1];
                scene.room.object.global_spawn_class = [0, 2, 5, 7][p];
                let ch = scene.room.spawn("CPLAYER", point, TEAM_GOOD, 0);
                let z = scene.height(point);
                scene.room.mem.set(ch.z(), z);
                scene.room.mem.set(ch.floor_z(), z);
                scene.room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, ch.number());
                scene.room.input.player_device_type[p] = PLAYER_DEVICE_KEYBOARD + p as u8;
                heroes.push(ch);
            }
            // Reserve three party positions in every case so the same
            // additional enemy placements are used even in solo mode.
            // Maps retain their own native creatures, art and effects.
            let mut enemies = positions[3..].to_vec();
            let occupied = scene.room.object.main_character_on.iter().filter(|on| **on != 0).count();
            enemies.truncate(MAX_CHARACTER as usize - occupied);
            scene.spawn_enemies(&enemies);
            scene.room.engine.play_game_active = true;
            scene.room.split.is_wanted = true;
            scene.room.split_update();
            assert_eq!(scene.room.split_players().len(), players);
            assert_eq!(scene.room.split.is_on(), players > 1);
            let mut times = Vec::new();
            for frame in 0..48u16 {
                let start = Instant::now();
                scene.room.run(1);
                let after_sim = profile.then(Instant::now);
                let turn = frame.wrapping_mul(2730).wrapping_add(30000);
                if players == 1 {
                    let [x, y] = scene.room.place(heroes[0]);
                    let z = scene.room.mem.get(heroes[0].z());
                    scene.look_at([x, y, z], [turn, 8000], 35.0);
                } else {
                    gl::skip(false);
                    scene.room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[44, 65, 34]);
                    display_zbuffer_write_on();
                    scene.room.display_clear_buffers();
                    for (p, &hero) in heroes.iter().enumerate() {
                        let [x, y] = scene.room.place(hero);
                        let z = scene.room.mem.get(hero.z());
                        scene.room.change_camera(Some(p), |camera| {
                            camera.target = [x, y, z + 2.0];
                            camera.turn = [turn.wrapping_add((p as u16).wrapping_mul(16384)), 8000];
                            camera.distance = 35.0;
                            camera.wanted_distance = 35.0;
                        });
                    }
                    scene.room.draw_views();
                }
                let after_view = profile.then(Instant::now);
                gl::frame(|frame| {
                    if let Some((texture, view)) = &target {
                        scene.card.profile_draw_reused(frame, texture, view);
                    } else {
                        let _ = scene.card.draw_unseen(frame);
                    }
                })
                .unwrap();
                let after_submit = profile.then(Instant::now);
                scene.card.wait();
                let end = Instant::now();
                if frame >= 8 {
                    let total = end.duration_since(start).as_secs_f64() * 1000.0;
                    times.push(total);
                    if profile {
                        let milliseconds = |a: Instant, b: Instant| b.duration_since(a).as_secs_f64() * 1000.0;
                        let sim = after_sim.unwrap();
                        let view = after_view.unwrap();
                        let submit = after_submit.unwrap();
                        let stats = gl::frame(|frame| scene.card.profile_counts(frame)).unwrap();
                        let resident = scene.room.uses_resident_forest();
                        let poses = if players > 1 { scene.room.render.split_pose.last_stats() } else { Default::default() };
                        // Counts and formatting happen outside the measured frame.
                        writeln!(
                            profile_table,
                            "{name},{players},{frame},{:.4},{:.4},{:.4},{:.4},{total:.4},{},{},{},{},{resident},{},{},{},{},{},{}",
                            milliseconds(start, sim),
                            milliseconds(sim, view),
                            milliseconds(view, submit),
                            milliseconds(submit, end),
                            stats.commands,
                            stats.paints,
                            stats.corners,
                            stats.steps,
                            stats.resident_commands,
                            stats.resident_vertices,
                            poses.hits,
                            poses.calculated,
                            poses.bypassed,
                            poses.peak_bytes
                        )
                        .unwrap();
                    }
                }
            }
            assert_eq!(times.len(), 40);
            let sum: f64 = times.iter().sum();
            times.sort_by(f64::total_cmp);
            let fps = 1000.0 * times.len() as f64 / sum;
            let median = times[times.len() / 2];
            let p95 = times[(times.len() * 95).div_ceil(100) - 1];
            let max = times[times.len() - 1];
            let timely = times.iter().filter(|&&time| time <= 1000.0 / 60.0).count();
            let line = format!(
                "{name},{players},{},{fps:.3},{median:.3},{p95:.3},{max:.3},{timely},{}",
                enemies.len(),
                times.len()
            );
            println!("{line}");
            writeln!(table, "{line}").unwrap();
            let picture = scene.picture();
            scene.save(&format!("{name}-{players}p"), &picture);
        }
    }
    std::fs::write(scene.folder.join("split-times.csv"), table).unwrap();
    if profile {
        std::fs::write(scene.folder.join("profile-frames.csv"), profile_table).unwrap();
    }
}

// Counts populated character model slots, not a guess from nominal enemy
// spawns. Some bound models may be invisible or used only as skeletons;
// the submission counters below describe actual rendering.
fn density_population(room: &TestRoom) -> [usize; 5] {
    let mut counts = [0; 5];
    for i in 0..MAX_CHARACTER as u32 {
        if room.object.main_character_on[i as usize] == 0 {
            continue;
        }
        let ch = Character::nth(i);
        let hostile = room.mem[ch.team()] == TEAM_MONSTER;
        counts[0] += usize::from(hostile);
        counts[1] += usize::from(!hostile);
        if room.mem[ch.alpha()] == 0 {
            continue;
        }
        counts[2] += 1;
        let models = (0..15).filter(|&slot| room.model_slot_get_ptr(ch.model(slot).ptr()) != NULL).count();
        counts[3] += models;
        if hostile {
            counts[4] += models;
        }
    }
    counts
}

fn density_remove_native_hostiles(room: &mut TestRoom) {
    for i in 0..MAX_CHARACTER as u32 {
        let ch = Character::nth(i);
        if room.object.main_character_on[i as usize] != 0 && room.mem[ch.team()] == TEAM_MONSTER {
            room.obj_destroy(ch.ptr());
        }
    }
    assert_eq!(density_population(room)[0], 0, "zero means no hostile actors, including hidden ones");
}

fn density_model(name: &str, index: usize) -> (&'static str, u8) {
    // Four repetitions of three normal creatures. This uses actual current
    // Kenzorn art for the regions, rather than repeating one cheap actor.
    let variants = match name {
        "CELLR003" => [("CRAT", 64), ("CRAT", 128), ("CWUFF", 0)],
        "JUNGLE09" => [("CJPFROG", 0), ("CJPTATU", 0), ("CJPMONK", 0)],
        "WIZRUN00" => [("CWTNOVIC", 0), ("CWTPLATE", 0), ("CWTLECT", 0)],
        _ => [("CPORC", 0), ("CPORC", 64), ("CWUFF", 0)],
    };
    variants[index % variants.len()]
}

/// Fixed native room, decorations, allies, poses and camera path. The only
/// population change is removing a subset of the same twelve hostile actors.
/// This is a rendering diagnostic, not a live-AI or gameplay benchmark.
/// Each frame still generates the real bone frames once, then uses the
/// original draw_world/draw_views and one synchronized GPU submission.
#[test]
#[ignore = "compares exact native scene enemy densities at 1080p"]
fn times_of_controlled_hostile_density() {
    let home = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/wgpu-split-home")
        .canonicalize()
        .expect("create isolated target/wgpu-split-home first");
    for var in ["HOME", "USERPROFILE"] {
        let actual = PathBuf::from(std::env::var_os(var).expect("set isolated QA home"))
            .canonicalize()
            .unwrap();
        assert_eq!(actual, home, "refuse non-isolated QA home");
    }
    let reuse = std::env::var_os("SOULFU_BENCH_REUSE_COLOR").is_some();
    let pose = std::env::var_os("SOULFU_SPLIT_POSE_CACHE").as_deref() != Some(std::ffi::OsStr::new("0"));
    let folder = match (reuse, pose) {
        (true, true) => "gpu-density-pose-on-reuse",
        (true, false) => "gpu-density-pose-off-reuse",
        (false, true) => "gpu-density-pose-on-fresh",
        (false, false) => "gpu-density-pose-off-fresh",
    };
    let mut scene = Scene::new(folder, 0);
    let target = reuse.then(|| scene.card.profile_color_target((WIDTH, HEIGHT)));
    let adapter = scene.card.profile_adapter();
    let info = format!(
        "name={}\nbackend={:?}\ndevice_type={:?}\ndebug_assertions_enabled={}\nreused_color_target={}\nsplit_pose_requested={pose}\nsimulation=frozen_native_pose_prep_only\n",
        adapter.name, adapter.backend, adapter.device_type, cfg!(debug_assertions), reuse
    );
    println!("{info}");
    std::fs::write(scene.folder.join("adapter.txt"), info).unwrap();
    let mut table = String::from(
        "room,players,hostiles,nonhostile_actors,visible_actors,visible_bound_model_slots,hostile_bound_model_slots,avg_fps,median_ms,p95_ms,median_pose_prep_ms,median_view_ms,median_submit_ms,median_wait_ms,median_commands,median_corners,median_steps,median_pose_hits,median_pose_calculated,median_pose_bypassed,median_pose_peak_bytes,frames_le_16_67ms,total_frames\n",
    );
    let mut frame_table = String::from(
        "room,players,hostiles,frame,pose_prep_ms,view_cpu_ms,submit_cpu_ms,wait_ms,total_ms,commands,paints,corners,steps,resident_forest,resident_commands,resident_vertices,pose_cache_hits,pose_cache_calculated,pose_cache_bypassed,pose_cache_peak_bytes\n",
    );
    let only = std::env::var("SOULFU_BENCH_ONLY").unwrap_or_default();
    let player_filter = std::env::var("SOULFU_BENCH_PLAYERS").unwrap_or_default();
    for name in ["CELLR003", "JUNGLE09", "MINESTN0", "WIZRUN00"] {
        if !only.is_empty() && !only.split(',').any(|start| name.starts_with(start)) {
            continue;
        }
        let number = scene.number(name);
        let from = scene.neighbors(number)[0];
        for players in [1usize, 2, 4] {
            if !player_filter.is_empty()
                && !player_filter.split(',').any(|part| part.parse::<usize>().ok() == Some(players))
            {
                continue;
            }
            scene.room.obj_setup();
            scene.room.input.player_device_type.fill(0);
            for p in 0..MAX_LOCAL_PLAYER {
                scene.room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, MAX_CHARACTER);
            }
            scene.player = scene.room.spawn_player([0.0, 0.0], 0);
            scene.enter(number, from);
            density_remove_native_hostiles(&mut scene.room);
            let (place, _) = scene.open_place();
            let positions = scene.places_around_n(place, ENEMIES + 3);
            assert_eq!(positions.len(), ENEMIES + 3, "{name} needs the same twelve hostile locations");
            let mut fixed_targets = vec![scene.stand(place)];
            for p in 1..players {
                let point = positions[p - 1];
                scene.room.object.global_spawn_class = [0, 2, 5, 7][p];
                let ch = scene.room.spawn("CPLAYER", point, TEAM_GOOD, 0);
                let z = scene.height(point);
                scene.room.mem.set(ch.z(), z);
                scene.room.mem.set(ch.floor_z(), z);
                scene.room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, ch.number());
                scene.room.input.player_device_type[p] = PLAYER_DEVICE_KEYBOARD + p as u8;
                fixed_targets.push([point[X], point[Y], z]);
            }
            let before = density_population(&scene.room);
            assert_eq!(before[0], 0);
            let mut controlled = Vec::new();
            for (i, &point) in positions[3..].iter().enumerate() {
                let (script, subtype) = density_model(name, i);
                let enemy = scene.room.spawn(script, point, TEAM_MONSTER, subtype);
                let z = scene.height(point);
                scene.room.mem.set(enemy.z(), z);
                scene.room.mem.set(enemy.floor_z(), z);
                controlled.push(enemy);
            }
            assert_eq!(density_population(&scene.room)[0], 12, "no hidden/uncontrolled enemy additions");
            scene.room.engine.play_game_active = true;
            scene.room.split.is_wanted = true;
            scene.room.split_update();
            assert_eq!(scene.room.split_players().len(), players);
            assert_eq!(scene.room.split.is_on(), players > 1);
            // Descending nested subsets: no reload, RNG, re-entry or different
            // allied population between densities. Keep identical camera path.
            for hostiles in [12usize, 8, 4, 0] {
                while controlled.len() > hostiles {
                    scene.room.obj_destroy(controlled.pop().unwrap().ptr());
                }
                let [actual, nonhostile, visible, all_models, enemy_models] = density_population(&scene.room);
                assert_eq!(actual, hostiles, "controlled hostile roster");
                assert_eq!(nonhostile, before[1], "decorative/allied actor population unchanged");
                assert_eq!(all_models - enemy_models, before[3], "nonhostile visible model bindings unchanged");
                let mut times = Vec::<[f64; 5]>::new();
                let mut counts = Vec::<[usize; 7]>::new();
                for frame in 0..48u16 {
                    let start = Instant::now();
                    scene.room.character_bone_frame_all();
                    let after_prep = Instant::now();
                    let turn = frame.wrapping_mul(2730).wrapping_add(30000);
                    if players == 1 {
                        scene.look_at(fixed_targets[0], [turn, 8000], 35.0);
                    } else {
                        gl::skip(false);
                        scene.room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[44, 65, 34]);
                        display_zbuffer_write_on();
                        scene.room.display_clear_buffers();
                        for (p, &[x, y, z]) in fixed_targets.iter().enumerate() {
                            scene.room.change_camera(Some(p), |camera| {
                                camera.target = [x, y, z + 2.0];
                                camera.turn = [turn.wrapping_add((p as u16).wrapping_mul(16384)), 8000];
                                camera.distance = 35.0;
                                camera.wanted_distance = 35.0;
                            });
                        }
                        scene.room.draw_views();
                    }
                    let after_view = Instant::now();
                    gl::frame(|frame| {
                        if let Some((texture, view)) = &target {
                            scene.card.profile_draw_reused(frame, texture, view);
                        } else {
                            let _ = scene.card.draw_unseen(frame);
                        }
                    })
                    .unwrap();
                    let after_submit = Instant::now();
                    scene.card.wait();
                    let end = Instant::now();
                    if frame >= 8 {
                        let milliseconds = |a: Instant, b: Instant| b.duration_since(a).as_secs_f64() * 1000.0;
                        let sample = [
                            milliseconds(start, after_prep),
                            milliseconds(after_prep, after_view),
                            milliseconds(after_view, after_submit),
                            milliseconds(after_submit, end),
                            milliseconds(start, end),
                        ];
                        let [prep, view, submit, wait, total] = sample;
                        times.push(sample);
                        let stats = gl::frame(|frame| scene.card.profile_counts(frame)).unwrap();
                        let poses = if players > 1 { scene.room.render.split_pose.last_stats() } else { Default::default() };
                        counts.push([stats.commands, stats.corners, stats.steps, poses.hits, poses.calculated, poses.bypassed, poses.peak_bytes]);
                        let resident = scene.room.uses_resident_forest();
                        writeln!(
                            frame_table,
                            "{name},{players},{hostiles},{frame},{prep:.4},{view:.4},{submit:.4},{wait:.4},{total:.4},{},{},{},{},{resident},{},{},{},{},{},{}",
                            stats.commands, stats.paints, stats.corners, stats.steps,
                            stats.resident_commands, stats.resident_vertices,
                            poses.hits, poses.calculated, poses.bypassed, poses.peak_bytes
                        )
                        .unwrap();
                    }
                }
                assert_eq!(times.len(), 40);
                assert_eq!(density_population(&scene.room)[0], hostiles, "no roster changes while drawing");
                let phase = |index: usize| {
                    let mut values: Vec<_> = times.iter().map(|sample| sample[index]).collect();
                    values.sort_by(f64::total_cmp);
                    values[values.len() / 2]
                };
                let count_median = |index: usize| {
                    let mut values: Vec<_> = counts.iter().map(|sample| sample[index]).collect();
                    values.sort_unstable();
                    values[values.len() / 2]
                };
                let mut totals: Vec<_> = times.iter().map(|sample| sample[4]).collect();
                let fps = 1000.0 * totals.len() as f64 / totals.iter().sum::<f64>();
                totals.sort_by(f64::total_cmp);
                let p95 = totals[(totals.len() * 95).div_ceil(100) - 1];
                let timely = totals.iter().filter(|&&time| time <= 1000.0 / 60.0).count();
                let line = format!(
                    "{name},{players},{hostiles},{nonhostile},{visible},{all_models},{enemy_models},{fps:.3},{:.3},{p95:.3},{:.3},{:.3},{:.3},{:.3},{},{},{},{},{},{},{},{timely},{}",
                    phase(4), phase(0), phase(1), phase(2), phase(3), count_median(0), count_median(1),
                    count_median(2), count_median(3), count_median(4), count_median(5), count_median(6), totals.len()
                );
                println!("{line}");
                writeln!(table, "{line}").unwrap();
                let picture = scene.picture();
                scene.save(&format!("{name}-{players}p-{hostiles}hostiles"), &picture);
            }
        }
    }
    std::fs::write(scene.folder.join("density-times.csv"), table).unwrap();
    std::fs::write(scene.folder.join("density-frames.csv"), frame_table).unwrap();
}

#[test]
#[ignore = "measures split screens"]
fn times_of_split_screens() {
    let home = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/wgpu-split-home")
        .canonicalize()
        .expect("create isolated target/wgpu-split-home first");
    for var in ["HOME", "USERPROFILE"] {
        let actual = PathBuf::from(std::env::var_os(var).expect("set isolated QA home"))
            .canonicalize().unwrap();
        assert_eq!(actual, home, "refuse non-isolated QA home");
    }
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
    let home = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/wgpu-split-home")
        .canonicalize()
        .expect("create isolated target/wgpu-split-home first");
    for var in ["HOME", "USERPROFILE"] {
        let actual = PathBuf::from(std::env::var_os(var).expect("set isolated QA home"))
            .canonicalize().unwrap();
        assert_eq!(actual, home, "refuse non-isolated QA home");
    }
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

/// Compare the native water pass to the same frame with only its two
/// surface layers suppressed. This catches absent river water separately
/// from all opaque bridge, bank, lighting, and decoration artwork.
#[test]
#[ignore = "requires a graphics card and measures visible water in both rasterizers"]
fn forest_bridge_water_visible_in_native_software_and_gpu() {
    let mut scene = Scene::new("gpu-forest-bridge-water", 0);
    let walls = scene.room.file("WALLSET0", SDF_FILE_IS_DDD);
    for (name, x, y) in [
        ("JUNGLE02", 0.0f32, 0.0f32),
        ("JUNGLE04", 0.0, 0.0),
        ("JUNGLE05", 0.0, 0.0),
        ("JUNGLE11", 0.0, -8.0),
        ("JUNGLE11", 12.0, 14.0),
    ] {
        let srf = scene.room.file(name, SDF_FILE_IS_SRF);
        scene.room.obj_setup();
        scene.room.map_enter_room(srf, walls, -1);
        scene.room.obj_setup();
        scene.player = scene.room.spawn_player([x, y], 0);
        scene.stand([x, y]);
        assert_eq!(scene.room.room.room_water_type, WATER_TYPE_WATER, "{name}: native water type");
        assert!((scene.room.room.room_water_level + 1.37255).abs() < 0.02, "{name}: native water plane");
        scene.room.run(2);
        for turn in [0u16, 32768] {
            let mut draw = |hide: bool| {
                scene.room.input.key_down[SCANCODE_F5] = hide;
                scene.room.input.key_down[SCANCODE_F6] = hide;
                scene.look_at([x, y, 0.0], [turn, 10000], 45.0);
                (scene.picture(), picture_in_memory())
            };
            let _ = draw(false);
            let wet = draw(false);
            let dry = draw(true);
            let changed = |a: &[u32], b: &[u32]| a.iter().zip(b).filter(|(a,b)| a!=b).count();
            let gpu = changed(&wet.0, &dry.0);
            let cpu = changed(&wet.1, &dry.1);
            println!("{name} center {x},{y} turn {turn}: water-visible pixels GPU={gpu}, CPU={cpu}");
            scene.save(&format!("{name}-{y}-{turn}-wet-gpu"), &wet.0);
            scene.save(&format!("{name}-{y}-{turn}-dry-gpu"), &dry.0);
            scene.save(&format!("{name}-{y}-{turn}-wet-cpu"), &wet.1);
            scene.save(&format!("{name}-{y}-{turn}-dry-cpu"), &dry.1);
            assert!(gpu > 1000 && cpu > 1000, "{name}: missing visible native water GPU={gpu}, CPU={cpu}");
            scene.room.input.key_down[SCANCODE_F5] = false;
            scene.room.input.key_down[SCANCODE_F6] = false;
        }
    }
}

/// Localizes detached black silhouettes and mismatched dark bands to
/// geometry, the room-outline pass or the stencil-shadow pass. Draw the
/// exact same native room and camera in each mode, in both rasterizers.
#[test]
#[ignore = "native GPU visual diagnostics for fortress wall, outline and shadow passes"]
fn fortress_cutaway_gpu_geometry_outline_shadow_parity() {
    let mut scene=Scene::new("gpu-fortress-cutaway-artifacts",0);
    scene.room.engine.play_game_active=true;
    let srf=scene.room.file("MINESTN0",SDF_FILE_IS_SRF);
    let walls=scene.room.file("WALLSET0",SDF_FILE_IS_DDD);
    scene.room.obj_setup();
    scene.room.map_enter_room(srf,walls,-1);
    scene.room.obj_setup();
    scene.player=scene.room.spawn_player([6.0,-28.0],0);
    let mut cutaways=0;
    for (index,(point,turn)) in [
        ([6.0,-28.0],[0u16,4500u16]),
        ([6.0,-28.0],[32768,4500]),
        ([-22.0,-20.0],[16384,4500]),
        ([28.0,23.0],[49152,4500]),
        ([6.0,28.0],[32768,8000]),
    ].into_iter().enumerate() {
        let pos=scene.stand(point);
        scene.room.run(2);
        for (mode,lines,shadows) in [("full",3,true),("no-line",0,true),("no-volume",3,false),("plain",0,false)] {
            scene.room.display.line_mode=lines;
            scene.room.display.volumetric_shadows_on=shadows;
            scene.look_at(pos,turn,35.0);
            cutaways+=usize::from(!scene.room.room.wizard_camera.as_ref().unwrap().hidden().is_empty());
            let card=scene.picture();
            let memory=picture_in_memory();
            scene.save(&format!("{index}-{mode}-gpu"),&card);
            scene.save(&format!("{index}-{mode}-cpu"),&memory);
            let [average,percent]=drawing::difference(&card,&memory);
            println!("fortress view={index} pass={mode} avg={average:.3}, pixels={percent:.2}%");
            assert!(average<1.0&&percent<1.0,"fortress view {index} pass {mode}: GPU differs from software");
        }
    }
    assert!(cutaways>0,"camera shots must actually exercise native cutaway");
}

/// Compare the exact recorded corners (positions, UVs, RGBA, view IDs),
/// actual primitive order/count, GPU pixels and software-reference pixels.
/// Separate real local heroes and cameras exercise 1/2/4 independently.
#[test]
#[ignore = "native GPU A/B parity for bulk character primitives"]
fn bulk_native_primitives_exact_geometry_and_pixels() {
    use crate::graphics::raster::{Command,Kind};
    let home=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/wgpu-split-home").canonicalize().expect("isolated QA home");
    for var in ["HOME","USERPROFILE"] {
        assert_eq!(PathBuf::from(std::env::var_os(var).expect("isolated QA home")).canonicalize().unwrap(),home);
    }
    let mut scene=Scene::new("gpu-native-bulk-parity",0);
    for name in ["CELLR003","WIZRUN00"] {
        let number=scene.number(name);
        let from=scene.neighbors(number)[0];
        for players in [1usize,2,4] {
            scene.room.obj_setup();
            scene.room.input.player_device_type.fill(0);
            for p in 0..MAX_LOCAL_PLAYER {
                scene.room.mem.set_u16(LOCAL_PLAYER_CHARACTER+p as u32*2,MAX_CHARACTER);
            }
            scene.player=scene.room.spawn_player([0.0,0.0],0);
            scene.enter(number,from);
            let (place,_)=scene.open_place();
            let spots=scene.places_around_n(place,ENEMIES+3);
            assert!(spots.len()>=9,"{name} lacks native parity sample positions");
            scene.stand(place);
            let mut heroes=vec![scene.player];
            for p in 1..players {
                scene.room.object.global_spawn_class=[0,2,5,7][p];
                let ch=scene.room.spawn("CPLAYER",spots[p-1],TEAM_GOOD,0);
                let z=scene.height(spots[p-1]);
                scene.room.mem.set(ch.z(),z);
                scene.room.mem.set(ch.floor_z(),z);
                scene.room.mem.set_u16(LOCAL_PLAYER_CHARACTER+p as u32*2,ch.number());
                scene.room.input.player_device_type[p]=PLAYER_DEVICE_KEYBOARD+p as u8;
                heroes.push(ch);
            }
            // A native hostile Wraithe exercises alpha/eye layers; a flying
            // Bat exercises moving/camera-dependent corners. Preserve real
            // map populations and give the other sample actors normal AI.
            scene.spawn_enemies(&spots[3..7]);
            for (script,subtype,spot) in [("CWRAITHE",128,spots[7]),("CBAT",0,spots[8])] {
                let ch=scene.room.spawn(script,spot,TEAM_MONSTER,subtype);
                let z=scene.height(spot);
                scene.room.mem.set(ch.z(),z);
                scene.room.mem.set(ch.floor_z(),z);
            }
            scene.room.engine.play_game_active=true;
            scene.room.split.is_wanted=true;
            scene.room.split_update();
            assert_eq!(scene.room.split_players().len(),players);
            assert_eq!(scene.room.split.is_on(),players>1);
            scene.room.display.line_mode=3;
            scene.room.display.volumetric_shadows_on=true;
            for tick in [3u16,10] {
                scene.room.run(7);
                scene.room.character_bone_frame_all();
                let mut draw=|bulk:bool| {
                    scene.room.render.bulk_native_primitives=bulk;
                    scene.room.render.bulk_primitive_calls=0;
                    let turn=30000u16.wrapping_add(tick*1300);
                    if players==1 {
                        let [x,y]=scene.room.place(heroes[0]);
                        let z=scene.room.mem.get(heroes[0].z());
                        scene.look_at([x,y,z],[turn,8000],35.0);
                    } else {
                        gl::skip(false);
                        scene.room.mem.slice_mut(COLOR_TEMP,3).copy_from_slice(&[44,65,34]);
                        display_zbuffer_write_on();
                        scene.room.display_clear_buffers();
                        for (p,&hero) in heroes.iter().enumerate() {
                            let [x,y]=scene.room.place(hero);
                            let z=scene.room.mem.get(hero.z());
                            scene.room.change_camera(Some(p),|camera| {
                                camera.target=[x,y,z+2.0];
                                camera.turn=[turn.wrapping_add(p as u16*16384),8000];
                                camera.distance=35.0;
                                camera.wanted_distance=35.0;
                            });
                        }
                        scene.room.draw_views();
                    }
                    let calls=scene.room.render.bulk_primitive_calls;
                    let geometry=gl::frame(|frame| {
                        let order:Vec<_>=frame.commands.iter().map(|command|match command {
                            Command::Clear{..}=>(0,0,0,0,0,0),
                            Command::SummarizeDepth=>(1,0,0,0,0,0),
                            Command::Shape{paint,view,kind,points}=>{
                                let k=match kind {Kind::Lines=>0,Kind::Triangles{visible:None}=>1,
                                    Kind::Triangles{visible:Some(false)}=>2,Kind::Triangles{visible:Some(true)}=>3};
                                (2,*paint,*view,k,points.start,points.end)
                            },
                            Command::ResidentMesh{paint,vertices,..}=>(3,*paint,0,0,0,vertices.len() as u32),
                            Command::Triangle{paint,..}=>(4,*paint,0,0,0,0),
                            Command::Line{paint,..}=>(5,*paint,0,0,0,0),
                        }).collect();
                        (frame.points.to_vec(),frame.views.to_vec(),order,frame.paints.len())
                    }).unwrap();
                    (geometry,scene.picture(),picture_in_memory(),calls)
                };
                let _=draw(false);
                let old=draw(false);
                let new=draw(true);
                assert_eq!(old.3,0);
                assert!(new.3>0,"{name} {players} {tick}: bulk path did not execute");
                assert!(old.0==new.0,"{name} {players} {tick}: native ordered geometry changed");
                assert!(old.1==new.1,"{name} {players} {tick}: GPU pixel changed");
                assert!(old.2==new.2,"{name} {players} {tick}: reference raster pixel changed");
                println!("{name} {players} {tick}: exact geometry and both pixel buffers, bulk primitives={}",new.3);
            }
        }
    }
}


/// Use the real graph and portal transition so MAPGEN/CDOOR bind actual
/// room materials, not the untextured direct map_enter_room(-1) fixture.
#[test]
#[ignore = "real textured JUNGLE02 rendering across camera directions"]
fn jungle02_live_textured_bridge_water_both_renderers() {
    use crate::world::room::RoomPlace;
    let mut scene=Scene::new("gpu-jungle02-live-water",0);
    scene.room.engine.play_game_active=true;
    let number=scene.number("JUNGLE02");
    let from=scene.neighbors(number)[0];
    scene.enter(number,from);
    let rotation=scene.room.map_get(number,MAP_ROOM_ROTATION).unwrap() as u16;
    let transform=RoomPlace::new([0.;3],rotation);
    let base=scene.room.common.roombuffer;
    let textures=base+scene.room.mem.u32(base+SRF_TEXTURE_OFFSET);
    for (slot,name) in [(7u32,"MPFGRAS"),(8,"MPFPATH"),(10,"MPFWOOD")] {
        let image=scene.room.file(name,SDF_FILE_IS_RGB);
        let texture=scene.room.mem.u32(image+2);
        assert_ne!(texture,0,"real {name} texture loaded");
        assert_eq!(scene.room.mem.u32(textures+slot*8),texture,"real graph material {name} on slot{slot}");
    }
    assert_eq!(scene.room.room.room_water_type,WATER_TYPE_WATER);
    assert!((scene.room.room.room_water_level+1.37255).abs()<0.02);
    for i in 0..32 {
        let image=scene.room.file(&format!("MPWAWA{i:02}"),SDF_FILE_IS_RGB);
        assert_ne!(scene.room.mem.u32(image+2),0);
        assert_eq!(scene.room.water.texture_water[i],scene.room.mem.u32(image+2));
    }
    // Same local player view from both bridge entrances and a side view,
    // shallow gameplay pitch as well as a higher reference camera.
    for (side,x,yaw) in [(0,-4.,16384u16),(1,4.,49152),(2,0.,0),(3,0.,32768)] {
        let p=transform.turn([x,0.]);
        let at=scene.stand(p);
        scene.room.character_bone_frame_all();
        for pitch in [5000u16,10000] {
            let mut draw=|hide:bool| {
                scene.room.input.key_down[SCANCODE_F5]=hide;
                scene.room.input.key_down[SCANCODE_F6]=hide;
                scene.look_at(at,[rotation.wrapping_add(yaw),pitch],45.0);
                (scene.picture(),picture_in_memory())
            };
            let _=draw(false);
            let wet=draw(false);
            let dry=draw(true);
            scene.room.input.key_down[SCANCODE_F5]=false;
            scene.room.input.key_down[SCANCODE_F6]=false;
            let colored=|pixels:&[u32]| pixels.iter().enumerate().filter(|(index,c)| {
                let x=index%WIDTH;let y=index/WIDTH;
                let [r,g,b,_]=c.to_le_bytes();
                (WIDTH/4..WIDTH*3/4).contains(&x) && (HEIGHT/4..HEIGHT*3/4).contains(&y)
                    && r>g.saturating_add(12) && g>b.saturating_add(7)
            }).count();
            let water=|a:&[u32],b:&[u32]| a.iter().zip(b).filter(|(a,b)| {
                let a=a.to_le_bytes();let b=b.to_le_bytes();
                (0..3).any(|i|a[i].abs_diff(b[i])>=10)
            }).count();
            let colors=(colored(&wet.0),colored(&wet.1));
            let pixels=(water(&wet.0,&dry.0),water(&wet.1,&dry.1));
            println!("JUNGLE02 real rotation {rotation}, side {side}, pitch {pitch}: textured brown pixels {colors:?}, water change {pixels:?}");
            scene.save(&format!("{side}-{pitch}-wet-gpu"),&wet.0);
            scene.save(&format!("{side}-{pitch}-dry-gpu"),&dry.0);
            scene.save(&format!("{side}-{pitch}-wet-cpu"),&wet.1);
            scene.save(&format!("{side}-{pitch}-dry-cpu"),&dry.1);
            assert!(colors.0>1000&&colors.1>1000,"white or untextured native deck/path {colors:?}");
            assert!(pixels.0>1000&&pixels.1>1000,"missing actual water at side {side}/pitch {pitch}: {pixels:?}");
        }
    }
}


/// Software-only counterpart of the textured live bridge diagnostic. No Gpu
/// instance, graphics window or platform GPU surface is created. Run isolated
/// from other rendering tests because the software display state is global.
#[test]
#[ignore = "software-only live JUNGLE02 render diagnostic; run in isolation"]
fn jungle02_live_textured_bridge_water_software_only() {
    use crate::world::room::RoomPlace;
    const W:usize=1280;
    const H:usize=720;
    let output=PathBuf::from("target/gpu-jungle02-live-water-software");
    std::fs::create_dir_all(&output).unwrap();
    let inputs=output.join("inputs.txt");let frames=output.join("frames.txt");
    std::fs::write(&inputs,"seed 5\n999 end\n").unwrap();
    let mut room=TestRoom::new();
    playtest::start(inputs.to_str().unwrap(),frames.to_str().unwrap()).unwrap();
    assert!(playtest::active(),"software setup must not open a window");
    room.platform.set_test_gpu_renderer(false);
    assert!(room.display_setup((W as u16,H as u16),false));
    room.display_load_all_textures();
    playtest::stop_recording_for_benchmark();
    assert!(!room.platform.uses_gpu_renderer());
    room.engine.play_game_active=true;
    room.display.line_mode=3;
    room.display.volumetric_shadows_on=true;
    // Native MAPGEN sets all water textures; deliberately do not patch the
    // texture handles from the fixture. A missing live binding must fail.
    room.call("MAPGEN.SETUP",&[]);
    let player=room.spawn_player([0.,0.],0);
    let srf=room.file("JUNGLE02",SDF_FILE_IS_SRF) as i32;
    let number=(0..room.map.num_map_room as i32).find(|&n|room.map_get(n,MAP_ROOM_SRF)==Some(srf)).expect("actual forest map");
    let from=(0..5).map(|d|room.mem.u16(MAP_ROOM_DATA+number as u32*40+14+d*2) as i32)
        .find(|&n|n<room.map.num_map_room as i32).expect("native neighbor");
    room.call("MAPGEN.SETCURRENTROOM",&[from]);
    room.call("CDOOR.CHANGEROOM",&[number,0]);
    assert_eq!(room.map_get(0,MAP_ROOM_CURRENT),Some(number));
    let rotation=room.map_get(number,MAP_ROOM_ROTATION).unwrap() as u16;
    let transform=RoomPlace::new([0.;3],rotation);
    let base=room.common.roombuffer;
    let textures=base+room.mem.u32(base+SRF_TEXTURE_OFFSET);
    for (slot,name) in [(7u32,"MPFGRAS"),(8,"MPFPATH"),(10,"MPFWOOD")] {
        let image=room.file(name,SDF_FILE_IS_RGB);
        let texture=room.mem.u32(image+2);
        assert_ne!(texture,0,"live material image {name}");
        assert_eq!(room.mem.u32(textures+slot*8),texture,"actual room material {name}");
    }
    assert_eq!(room.room.room_water_type,WATER_TYPE_WATER);
    assert!((room.room.room_water_level+1.37255).abs()<0.02);
    for index in 0..32 {
        let image=room.file(&format!("MPWAWA{index:02}"),SDF_FILE_IS_RGB);
        let handle=room.mem.u32(image+2);
        assert_ne!(handle,0,"loaded wave frame {index}");
        assert_eq!(room.water.texture_water[index],handle,"native MAPGEN wave frame {index}");
    }
    for (side,x,yaw) in [(0,-4.,16384u16),(1,4.,49152),(2,0.,0),(3,0.,32768)] {
        let [x,y]=transform.turn([x,0.]);
        let z=room.room_heightmap_height(base,x,y);
        room.mem.set_floats(player.ptr(),&[x,y,z,x,y]);
        room.mem.set(player.floor_z(),z);
        room.mem.set(player.velocity(),[0.;3]);
        room.character_bone_frame_all();
        for pitch in [5000u16,10000] {
            let mut draw=|hide:bool| {
                room.input.key_down[SCANCODE_F5]=hide;
                room.input.key_down[SCANCODE_F6]=hide;
                gl::skip(false);
                room.mem.slice_mut(COLOR_TEMP,3).copy_from_slice(&[44,65,34]);
                display_zbuffer_write_on();
                room.display_clear_buffers();
                let camera=Camera {turn:[rotation.wrapping_add(yaw),pitch],turn_add:[0;2],distance:45.,wanted_distance:45.,target:[x,y,z+2.]};
                room.display_look_from(&camera);
                display_texture_off();display_blend_off();display_shade_off();display_zbuffer_on();display_cull_on();
                room.draw_world();
                picture_in_memory()
            };
            let wet=draw(false);let dry=draw(true);
            room.input.key_down[SCANCODE_F5]=false;
            room.input.key_down[SCANCODE_F6]=false;
            assert_eq!(wet.len(),W*H);assert_eq!(dry.len(),W*H);
            let colored=wet.iter().enumerate().filter(|(i,c)| {
                let x=i%W;let y=i/W;let [r,g,b,_]=c.to_le_bytes();
                (W/4..W*3/4).contains(&x)&&(H/4..H*3/4).contains(&y)
                    &&r>g.saturating_add(12)&&g>b.saturating_add(7)
            }).count();
            let changed=wet.iter().zip(&dry).filter(|(a,b)|{
                let a=a.to_le_bytes();let b=b.to_le_bytes();(0..3).any(|i|a[i].abs_diff(b[i])>=10)
            }).count();
            println!("software live JUNGLE02 rotation {rotation}, side {side}, pitch {pitch}, brown textured pixels {colored}, water delta {changed}");
            for (kind,picture) in [("wet",&wet),("dry",&dry)] {
                drawing::write_bmp(output.join(format!("{side}-{pitch}-{kind}-cpu.bmp")).to_str().unwrap(),W,picture).unwrap();
            }
            assert!(colored>500,"untextured bridge or path: {colored}");
            assert!(changed>500,"actual software water invisible at side {side}/pitch {pitch}: {changed}");
        }
    }
}

#[test]
#[ignore = "user requested a native illustrated companion catalogue; isolated headless QA only"]
fn elf_companion_native_portraits() {
    let folder = PathBuf::from("target/elf-companion-native-portraits-v3");
    std::fs::create_dir_all(&folder).unwrap();
    let mut room = TestRoom::new();
    room.engine.play_game_active = true;
    let inputs = folder.join("inputs.txt");
    let frames = folder.join("frames.txt");
    std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
    playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    assert!(playtest::active());
    assert!(room.display_setup((960, 720), false));
    assert!(!room.platform.uses_gpu_renderer());
    room.display_load_all_textures();
    playtest::stop_recording_for_benchmark();
    room.display.line_mode = 3;
    room.display.volumetric_shadows_on = false;
    let entries = [
        ("CRAT", 0u8, "Great Rat", 1u8),
        ("CRAT", 64u8, "Lab Rat", 1u8),
        ("CRAT", 128u8, "Plague Rat", 5u8),
        ("CRAT", 192u8, "Snow King Rat", 5u8),
        ("CTRANCH", 0u8, "Tranch", 5u8),
        ("CTRANCH", 64u8, "Blue Recluse", 5u8),
        ("CTRANCH", 128u8, "Blood Widow", 8u8),
        ("CWUFF", 0u8, "Wuff", 1u8),
        ("CWUFF", 64u8, "Dire Wuff", 5u8),
        ("CWUFF", 128u8, "Winter Wuff", 8u8),
        ("CWUFF", 192u8, "Hot Dog", 8u8),
        ("CSNAKE", 0u8, "Emerald Snake", 1u8),
        ("CSNAKE", 64u8, "Dust Rattler", 5u8),
        ("CSNAKE", 128u8, "Twister", 8u8),
        ("CSNAKE", 192u8, "Spit Viper", 8u8),
        ("CBAT", 0u8, "Giant Bat", 1u8),
        ("CBAT", 64u8, "Cave Bat", 5u8),
        ("CBAT", 128u8, "Dungeon Bat", 8u8),
        ("CBAT", 192u8, "Vampire Bat", 8u8),
        ("CGRUBBUG", 0u8, "Grub Bug", 1u8),
        ("CGRUBBUG", 64u8, "Puddle Bug", 5u8),
        ("CGRUBBUG", 128u8, "Crimson Bug", 8u8),
        ("CGRUBBUG", 192u8, "Dusk Bug", 8u8),
        ("CKITTEN", 0u8, "Kitten", 1u8),
        ("CKITTEN", 128u8, "Puppy", 8u8),
        ("CGRUBMUM", 0u8, "Grub Mum", 5u8),
        ("CGRUBMUM", 64u8, "Puddle Mum", 5u8),
        ("CGRUBMUM", 128u8, "Crimson Mum", 8u8),
        ("CGRUBMUM", 192u8, "Dusk Mum", 8u8),
        ("CROACHIE", 0u8, "Roachie", 5u8),
        ("CROACHIE", 64u8, "Slippergoo", 5u8),
        ("CROACHIE", 128u8, "Snatcher", 8u8),
        ("CROACHIE", 192u8, "Grippler", 8u8),
        ("CWHELP", 0u8, "Red Dragon Whelp", 8u8),
        ("CWHELP", 64u8, "Green Dragon Whelp", 8u8),
        ("CWHELP", 112u8, "Blue Dragon Whelp", 8u8),
        ("CWHELP", 160u8, "Black Dragon Whelp", 8u8),
        ("CWHELP", 208u8, "White Dragon Whelp", 8u8),
        ("CWTSTRIX", 0u8, "Astral Owl", 8u8),
        ("CDSMOB", 0u8, "Scorpion", 5u8),
        ("CDSMOB", 32u8, "Scarab", 5u8),
        ("CDSMOB", 64u8, "Cobra", 5u8),
        ("CDSMOB", 96u8, "Fennec", 5u8),
        ("CDSMOB", 128u8, "Vulture", 5u8),
        ("CDSMOB", 160u8, "Antlion", 5u8),
    ];
    let mut manifest = String::from("file\tname\tscript\tsubtype\tlevel\tdex\tcan_tame\tmountable\n");
    for (n, (script, subtype, name, tier)) in entries.into_iter().enumerate() {
        room.obj_setup();
        let elf = room.spawn_player([0., -5.], 4);
        room.mem[elf.level()] = tier;
        room.mem[elf.dexterity()] = if tier == 8 {35} else if tier == 5 {20} else {13};
        let animal = room.spawn(script, [0., 0.], TEAM_MONSTER, subtype);
        room.mem.set(animal.ai_timer(), 0);
        // Select the model's actual initial action frame, not the raw frame
        // zero used before native character initialization has completed.
        let model = room.model_slot_get_ptr(animal.base_model().ptr());
        let action = room.mem[animal.action()];
        let first = room.mem.u16(model + 6 + u32::from(action) * 2);
        if first != 65535 { room.mem.set(animal.frame(), first); }
        // These are the exposed, low-altitude states used by the native
        // desert eligibility regression, not changes to the game scripts.
        if script == "CDSMOB" && subtype == 128 {
            room.mem.set(animal.z(), 0.);
            room.mem.set(animal.floor_z(), 0.);
            room.mem.set(animal.flags(), CHAR_GRAVITY_ON | CHAR_FINISH_ACTION);
            room.mem[animal.ai_state()] = 1;
            room.mem.set(animal.reload_right_timer(), 120);
        }
        if script == "CDSMOB" && subtype == 160 {
            room.mem[animal.alpha()] = 255;
            room.mem.set(animal.flags(), CHAR_GRAVITY_ON | CHAR_FINISH_ACTION);
            room.mem[animal.ai_state()] = 1;
        }
        if script == "CROACHIE" {
            room.mem.set(animal.z(), 2.);
            room.mem.set(animal.floor_z(), 0.);
            room.mem.set(animal.hover_z(), 2.);
            room.mem[animal.alpha()] = 255;
        }
        room.run(30);
        let tameable = room.can_tame(elf.number() as i32, animal.number() as i32);
        let mountable = room.mem.get(animal.flags()) & CHAR_CAN_BE_MOUNTED != 0;
        let dex = room.mem[elf.dexterity()];
        room.mem.set(elf.x(), 50.);
        room.mem.set(elf.goto_x(), 50.);
        room.character_bone_frame_all();
        let height = f32::from(room.mem[animal.height()]);
        let radius = room.mem.get(animal.box_size());
        let distance = (height * 1.8 + radius * 2.1).max(8.);
        let [x,y,z] = room.mem.get(animal.position()); println!("pose {name}: frame {}, action {}, height {}, z {}", room.mem.get(animal.frame()), room.mem[animal.action()], height, z);
        gl::skip(false);
        room.mem.slice_mut(COLOR_TEMP,3).copy_from_slice(&[40,48,54]);
        display_zbuffer_write_on();
        room.display_clear_buffers();
        let camera = Camera { turn:[8500,4000],turn_add:[0;2],distance,wanted_distance:distance,target:[x,y,z+height*0.48] };
        room.display_look_from(&camera);
        display_texture_off();display_blend_off();display_shade_off();display_zbuffer_on();display_cull_on();
        room.draw_world();
        let file = format!("{:02}.bmp",n+1);
        let picture = picture_in_memory();
        drawing::write_bmp(folder.join(&file).to_str().unwrap(),960,&picture).unwrap();
        // Great Rat needs additional native angles and a moving pose for review.
        if n == 0 {
            for (extra, yaw) in [0u16, 6500, 16384, 32768].into_iter().enumerate() {
                room.mem.set(animal.goto(), [0., 10.]);
                room.run(6);
                let [ax,ay,az] = room.mem.get(animal.position());
                gl::skip(false);
                room.display_clear_buffers();
                room.display_look_from(&Camera {turn:[yaw,4000],turn_add:[0;2],distance:11.,wanted_distance:11.,target:[ax,ay,az+height*0.6]});
                display_texture_off();display_blend_off();display_shade_off();display_zbuffer_on();display_cull_on();
                room.draw_world();
                let extra_pic = picture_in_memory();
                drawing::write_bmp(folder.join(format!("great-rat-extra-{extra}.bmp")).to_str().unwrap(),960,&extra_pic).unwrap();
            }
        }
        println!("{file} {name}: allowed={tameable}; mount={mountable}; model {script}/{subtype}");
        writeln!(&mut manifest, "{file}\t{name}\t{script}\t{subtype}\t{tier}\t{dex}\t{tameable}\t{mountable}").unwrap();
        std::fs::write(folder.join("manifest.tsv"), &manifest).unwrap();
        gl::skip(true);
    }
}
