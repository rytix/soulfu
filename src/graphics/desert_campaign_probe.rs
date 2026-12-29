// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Explicit hardware-only QA of all authored campaign room templates.

use super::GpuWorker;

const CAMPAIGN_FILES: [&str; 22] = [
    "DESERT00", "DESERT01", "DESERT02", "DESERT03", "DESERT04", "DESERT05", "DESERT06", "DESERT07", "DESERT08",
    "DESERT09", "DESERT10", "DESERT11", "DESERT12", "DESERT13", "DESERT14", "DESERT15", "DESERT16", "DESTOWN0",
    "DESBOSS0", "DESBOSS1", "DESSHRN0", "DESEXIT0",
];

#[test]
#[ignore = "explicit hardware-only complete campaign probe"]
fn native_desert_campaign_performance() {
    use crate::graphics::{camera::Camera, gl};
    use crate::prelude::*;
    use crate::world::test_room::TestRoom;
    use std::{path::Path, time::Instant};

    use std::io::Write;
    let home = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/campaign-performance-home")
        .canonicalize()
        .expect("create QA home first");
    for var in ["HOME", "USERPROFILE"] {
        let actual = std::path::PathBuf::from(std::env::var_os(var).expect("set QA home")).canonicalize().unwrap();
        assert_eq!(actual, home, "refuse non-isolated home");
    }
    let mut room = TestRoom::new();
    let output = Path::new("target/campaign-performance");
    std::fs::create_dir_all(output).unwrap();
    let inputs = output.join("inputs.txt");
    let frames = output.join("frames.txt");
    std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
    crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    assert!(crate::playtest::active(), "GPU scene probe must run with debug assertions and headless playtest");
    const WIDTH: usize = 1920;
    const HEIGHT: usize = 1080;
    assert!(room.display_setup((WIDTH as u16, HEIGHT as u16), false));
    room.display_load_all_textures();
    for index in 0..32 {
        let wave = room.file(&format!("MPWAWA{index:02}"), SDF_FILE_IS_RGB);
        let shimmer = room.file(&format!("MPSHIM{index:02}"), SDF_FILE_IS_RGB);
        room.water.texture_water[index] = room.mem.u32(wave + 2);
        room.water.texture_shimmer[index] = room.mem.u32(shimmer + 2);
    }
    crate::playtest::stop_recording_for_benchmark();
    assert_eq!(gl::size(), (WIDTH, HEIGHT));
    use nadir_core::{IRect, IVec2, UVec2};
    use nadir_gfx::{BlendMode, Device, PipelineDesc, Sampler, ShaderSource, TextureDesc, TextureFormat, Topology};
    let mut worker = GpuWorker::new().unwrap();
    let mut device = Device::new_headless().unwrap();
    let size = UVec2::new(WIDTH as u32, HEIGHT as u32);
    let picture = device
        .create_texture(&TextureDesc { label: "GPU worker picture", size, format: TextureFormat::Rgba8Srgb }, None)
        .unwrap();
    let output_target = device.create_render_target(size, TextureFormat::Rgba8Srgb).unwrap();
    let pipeline=device.create_pipeline(&PipelineDesc{label:"Show GPU worker frame",shader:ShaderSource{glsl_vs:"#version 330 core\nout vec2 uv;void main(){vec2 corner=vec2(gl_VertexID==1?2.0:0.0,gl_VertexID==2?2.0:0.0);uv=vec2(corner.x,1.0-corner.y);gl_Position=vec4(corner*2.0-1.0,0,1);}",glsl_fs:"#version 330 core\nuniform sampler2D image;in vec2 uv;out vec4 color;void main(){color=vec4(texture(image,uv).rgb,1);}",msl:""},vertex_layouts:&[],uniform_blocks:&[],textures:&["image"],blend:BlendMode::Opaque,topology:Topology::Triangles,target_format:TextureFormat::Rgba8Srgb}).unwrap();
    room.display.line_mode = 3;
    room.display.volumetric_shadows_on = true;
    room.call("MAPGEN.SETUP", &[]);
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    let qa_distance = std::env::var("FOREST_QA_DISTANCE").ok().and_then(|s| s.parse::<f32>().ok()).unwrap_or(35.0);
    let only = std::env::var("SOULFU_BENCH_ONLY").unwrap_or_default();
    let keys = only.split(',').filter(|s| !s.is_empty()).collect::<Vec<_>>();
    let mut csv =
        std::fs::File::create(output.join(if keys.is_empty() { "campaign.csv" } else { "campaign-subset.csv" }))
            .unwrap();
    writeln!(csv, "room,load,scenario,extra_enemies,native_enemies,median_ms,p95_ms,slowest_ms,avg_fps,median_fps,frames,over_16_67ms").unwrap();
    for name in CAMPAIGN_FILES {
        if !keys.is_empty() && !keys.iter().any(|key| name.starts_with(*key)) {
            continue;
        }
        if room.sdf_find_filetype(name, SDF_FILE_IS_SRF) == NULL {
            writeln!(csv, "{name},unavailable,,,,,,,,").unwrap();
            continue;
        }
        room.obj_setup();
        let player = room.spawn_player([0., 0.], 0);
        let srf = room.file(name, SDF_FILE_IS_SRF);
        let city = (0..room.map.num_map_room as i32).find(|n| room.map_get(*n, MAP_ROOM_SRF) == Some(srf as i32));
        let campaign = if let Some(city) = city {
            let map = MAP_ROOM_DATA + city as u32 * 40;
            let from = (0..5)
                .map(|i| room.mem.u16(map + 14 + i * 2) as i32)
                .find(|n| *n < room.map.num_map_room as i32)
                .expect("room must have a neighbor");
            room.call("MAPGEN.SETCURRENTROOM", &[from]);
            room.call("CDOOR.CHANGEROOM", &[city, 0]);
            assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(city));
            true
        } else {
            room.map_enter_room(srf, walls, -1);
            room.map.map_current_room = 0;
            room.call("MAPGEN.TEXTURESET", &[srf as i32, 0, 0]);
            false
        };
        let special = ["BOSS", "BS0", "BS1", "BS2", "BOS", "VR0", "SHRN", "EXIT", "ST0", "JUNGCAV0"]
            .iter()
            .any(|s| name.contains(*s));
        let scenario = if special && campaign {
            "native-special"
        } else if special {
            "direct-special-unverified"
        } else {
            "combat-load"
        };
        // Choose a genuine native waypoint with enough connected, walkable surroundings.
        // This avoids measuring from an entrance marker outside the heightmap.
        let room_ptr = room.common.roombuffer;
        let waypoint_ptr = room_ptr + room.mem.u32(room_ptr + SRF_WAYPOINT_OFFSET);
        let count = room.mem[waypoint_ptr] as u32;
        let mut centers = (0..count)
            .map(|i| {
                let at = waypoint_ptr + 2 + i * 8;
                [room.mem.f32(at), room.mem.f32(at + 4)]
            })
            .collect::<Vec<_>>();
        // Some early towns have no waypoints. Sample floor candidates as a fallback.
        if campaign {
            centers.push(room.place(player));
        }
        centers.extend((-24..=24).flat_map(|i| (-24..=24).map(move |j| [i as f32 * 4.0, j as f32 * 4.0])));
        println!("{name}: {count} native waypoints");
        centers.sort_by(|a, b| a[0].hypot(a[1]).total_cmp(&b[0].hypot(b[1])));
        let mut selected: Option<([f32; 3], Vec<[f32; 2]>)> = None;
        for [x, y] in centers {
            let z = room.room_heightmap_height(room_ptr, x, y);
            if z.abs() >= 79.9 {
                continue;
            }
            let mut positions: Vec<[f32; 2]> = Vec::new();
            for radius in [3.5f32, 6.0, 9.0, 13.0, 17.0, 21.0, 25.0, 30.0] {
                for direction in 0..24 {
                    let angle = direction as f32 * std::f32::consts::TAU / 24.0;
                    let [sx, sy] = [x + radius * angle.cos(), y + radius * angle.sin()];
                    let mut previous = z;
                    let walkable = (1..=16).all(|step| {
                        let t = step as f32 / 16.0;
                        let floor = room.room_heightmap_height(room_ptr, x + (sx - x) * t, y + (sy - y) * t);
                        let okay = floor.abs() < 79.9 && (floor - previous).abs() < 1.75;
                        previous = floor;
                        okay
                    });
                    if walkable && positions.iter().all(|[px, py]| (sx - px).hypot(sy - py) > 2.0) {
                        positions.push([sx, sy]);
                    }
                    if positions.len() == 12 {
                        break;
                    }
                }
                if positions.len() == 12 {
                    break;
                }
            }
            let full = positions.len() == 12;
            if selected.as_ref().is_none_or(|(_, best)| positions.len() > best.len()) {
                selected = Some(([x, y, z], positions));
            }
            if full {
                break;
            }
        }
        let ([x, y, z], positions) =
            selected.unwrap_or_else(|| panic!("{name} lacks sufficiently open native waypoint"));
        println!("{name} combat court at {x:.2}, {y:.2}, {z:.2}: {} walkable enemy positions", positions.len());
        room.mem.set_floats(player.ptr(), &[x, y, z]);
        room.mem.set(player.floor_z(), z);
        room.run(2);
        let residents = room.object.main_character_on.iter().filter(|&&state| state != 0).count();
        let capacity = (MAX_CHARACTER as usize).saturating_sub(residents);
        let native_enemies = (0..MAX_CHARACTER as u32)
            .map(Character::nth)
            .filter(|&ch| room.is_alive(ch) && room.mem[ch.team()] == TEAM_MONSTER)
            .count();
        let extra =
            if special || std::env::var_os("DESERT_NATIVE_ONLY").is_some() { 0 } else { positions.len().min(capacity) };
        if !special {
            for (i, [sx, sy]) in positions.into_iter().take(extra).enumerate() {
                let foe = room.spawn(if i % 3 == 0 { "CWUFF" } else { "CPORC" }, [sx, sy], TEAM_MONSTER, 0);
                let floor = room.room_heightmap_height(room.common.roombuffer, sx, sy);
                room.mem.set(foe.z(), floor);
                room.mem.set(foe.floor_z(), floor);
            }
            room.run(12);
        }
        room.character_bone_frame_all();
        if worker.pending() {
            let _ = worker.receive().unwrap();
        }
        let mut elapsed = 0.0f64;
        let mut presented = 0usize;
        let mut durations = Vec::with_capacity(40);
        let mut stages = [[0.0f64; 5]; 40];
        let mut capture = Vec::new();
        for frame in 0..48u16 {
            gl::skip(false);
            let started = Instant::now();
            room.run(1);
            let simulated = Instant::now();
            room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[44, 65, 34]);
            display_zbuffer_write_on();
            room.display_clear_buffers();
            room.display_look_from(&Camera {
                turn: [frame.wrapping_mul(2730).wrapping_add(30000), 8000],
                turn_add: [0; 2],
                distance: qa_distance,
                wanted_distance: qa_distance,
                target: [x, y, z + 2.0],
            });
            display_texture_off();
            display_blend_off();
            display_shade_off();
            display_zbuffer_on();
            display_cull_on();
            room.draw_world();
            let drawn = Instant::now();
            let previous = worker.pending().then(|| worker.receive().unwrap());
            let received = Instant::now();
            worker.submit(gl::gpu_frame().unwrap()).unwrap();
            let submitted = Instant::now();
            if let Some(image) = previous {
                assert_eq!(image.size, (WIDTH, HEIGHT));
                device
                    .update_texture(
                        picture,
                        IRect::from_min_size(IVec2::new(0, 0), IVec2::new(WIDTH as i32, HEIGHT as i32)),
                        &image.pixels,
                    )
                    .unwrap();
                device.begin_offscreen_frame().unwrap();
                {
                    let mut pass = device.begin_pass(output_target.into(), None).unwrap();
                    pass.set_pipeline(pipeline).unwrap();
                    pass.set_texture(0, picture, Sampler::NearestClamp).unwrap();
                    pass.draw(0..3, 0..1).unwrap();
                }
                device.end_offscreen_frame().unwrap();
                if std::env::var_os("FOREST_CAPTURE").is_some()
                    && (frame == 16 || std::env::var_os("FOREST_MULTI_CAPTURE").is_some() && [8, 32].contains(&frame))
                {
                    capture.push((frame, image.pixels));
                }
                if frame >= 8 {
                    let seconds = started.elapsed().as_secs_f64();
                    elapsed += seconds;
                    durations.push(seconds * 1000.0);
                    stages[presented] = [
                        simulated.duration_since(started),
                        drawn.duration_since(simulated),
                        received.duration_since(drawn),
                        submitted.duration_since(received),
                        submitted.elapsed(),
                    ]
                    .map(|d| d.as_secs_f64() * 1000.0);
                    presented += 1;
                }
            }
        }
        for (angle, pixels) in capture {
            let filename = if angle == 16 { format!("{name}.rgba") } else { format!("{name}-angle{angle}.rgba") };
            std::fs::write(output.join(filename), pixels).unwrap();
        }
        let sync = Instant::now();
        let last = worker.receive().unwrap();
        let presented_pixels = device.read_pixels(output_target).unwrap();
        assert_eq!(presented_pixels.len(), last.pixels.len());
        elapsed += sync.elapsed().as_secs_f64();
        let fps = presented as f64 / elapsed;
        let stages_avg: [f64; 5] =
            std::array::from_fn(|i| stages[..presented].iter().map(|s| s[i]).sum::<f64>() / presented as f64);
        println!("STAGES {name} sim/draw/wait/submit/present: {stages_avg:.2?}");
        durations.sort_by(f64::total_cmp);
        let n = durations.len();
        assert!(n > 0);
        let median = (durations[(n - 1) / 2] + durations[n / 2]) * 0.5;
        let p95 = durations[(n * 95).div_ceil(100) - 1];
        let slow = durations[n - 1];
        assert!(campaign, "{name} is not in the native campaign");
        let over_budget = durations.iter().filter(|&&ms| ms > 1000.0 / 60.0).count();
        let load = "campaign";
        println!(
            "{name} {load} {scenario} extra={extra}: median {median:.2} ms, p95 {p95:.2} ms, slowest {slow:.2} ms, avg {fps:.2} FPS"
        );
        writeln!(
            csv,
            "{name},{load},{scenario},{extra},{native_enemies},{median:.3},{p95:.3},{slow:.3},{fps:.3},{:.3},{presented},{over_budget}",
            1000.0 / median
        )
        .unwrap();
        csv.flush().unwrap();
    }
}

/// Load the actual generated Oasis in the dry or restored quest state. The
/// camera test never replaces or deletes geometry and uses active local actors.
fn oasis_camera_room(
    room: &mut crate::world::test_room::TestRoom,
    count: usize,
    wet: bool,
) -> (Vec<crate::prelude::Character>, u16) {
    use crate::prelude::*;
    room.obj_setup();
    room.call("MAPGEN.SETUP", &[]);
    let oasis = room.file("DESTOWN0", SDF_FILE_IS_SRF);
    let shrine = room.file("DESSHRN0", SDF_FILE_IS_SRF);
    let number =
        (0..room.map.num_map_room as i32).find(|&n| room.map_get(n, MAP_ROOM_SRF) == Some(oasis as i32)).unwrap();
    let shrine =
        (0..room.map.num_map_room as i32).find(|&n| room.map_get(n, MAP_ROOM_SRF) == Some(shrine as i32)).unwrap();
    if wet {
        room.mem[MAP_ROOM_DATA + shrine as u32 * 40 + 13] |= MAP_ROOM_FLAG_DESERT_REWARD;
    }
    let data = MAP_ROOM_DATA + number as u32 * 40;
    let from =
        (0..5).map(|i| room.mem.u16(data + 14 + i * 2) as i32).find(|&n| n < room.map.num_map_room as i32).unwrap();
    let mut heroes = vec![];
    room.input.player_device_type.fill(0);
    for i in 0..count {
        let ch = if i == 0 {
            room.spawn_player([0., 0.], 0)
        } else {
            room.spawn("CPLAYER", [i as f32 * 2., 0.], TEAM_GOOD, 0)
        };
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, ch.number());
        room.input.player_device_type[i] = PLAYER_DEVICE_KEYBOARD;
        room.mem[ch.hits_max()] = 200;
        room.mem[ch.hits()] = 200;
        heroes.push(ch);
    }
    room.call("MAPGEN.SETCURRENTROOM", &[from]);
    room.call("CDOOR.CHANGEROOM", &[number, 0]);
    assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(number));
    assert_eq!(room.room.room_water_type, if wet { WATER_TYPE_WATER } else { WATER_TYPE_SAND + 1 });
    assert!(room.room.wizard_camera.is_some(), "exact Oasis gets the existing visibility cache");
    room.engine.play_game_active = true;
    (heroes, room.mem.u16(data + 8))
}

fn oasis_camera_focus(
    room: &mut crate::world::test_room::TestRoom,
    heroes: &[crate::prelude::Character],
    rotation: u16,
    local: [f32; 2],
) -> Vec<[f32; 3]> {
    let transform = crate::world::room::RoomPlace::new([0.; 3], rotation);
    let mut focus = vec![];
    for (i, hero) in heroes.iter().copied().enumerate() {
        let [x, y] = transform.apply_flat([local[0] + i as f32 * 1.3, local[1]]);
        let z = room.room_heightmap_height(room.common.roombuffer, x, y);
        assert!(z.abs() < 30., "legal native dry/restored floor at {local:?}: {z}");
        room.mem.set_floats(hero.ptr(), &[x, y, z]);
        room.mem.set(hero.floor_z(), z);
        room.mem.set(hero.velocity_x(), 0.);
        room.mem.set(hero.velocity_y(), 0.);
        room.mem.set(hero.velocity_z(), 0.);
        room.mem[hero.hits()] = 200;
        focus.extend([[x, y, z + 3.2], [x, y, z + 1.2]]);
    }
    room.character_bone_frame_all();
    focus
}

#[test]
fn oasis_camera_actual_shared_split_dry_and_restored_1_2_4() {
    use crate::{graphics::camera::Camera, prelude::*, world::test_room::TestRoom};
    for count in [1, 2, 4] {
        for wet in [false, true] {
            let mut room = TestRoom::new();
            let (heroes, rotation) = oasis_camera_room(&mut room, count, wet);
            let (mut tested, mut blocked, mut improved, mut unchanged, mut worsened) = (0, 0, 0, 0, 0);
            for local in
                [[-19., 35.], [19., 35.], [-12., 25.], [12., 25.], [0., 52.], [-12.7, 37.5], [11.8, 38.9], [0., 21.8]]
            {
                let focus = oasis_camera_focus(&mut room, &heroes, rotation, local);
                for view in 0..=count {
                    room.split.shown = if view == count { None } else { Some(view) };
                    let f = if view == count { focus.as_slice() } else { &focus[2 * view..2 * view + 2] };
                    let target = std::array::from_fn(|i| f.iter().map(|p| p[i]).sum::<f32>() / f.len() as f32);
                    for yaw in (0..=57344u16).step_by(8192) {
                        for (pitch, distance) in [(4500, 35.), (8000, 46.)] {
                            let camera = Camera {
                                turn: [yaw.wrapping_sub(rotation), pitch],
                                turn_add: [0; 2],
                                distance,
                                wanted_distance: distance,
                                target,
                            };
                            let desired = camera.place();
                            let mut cache = room.room.wizard_camera.take().unwrap();
                            cache.test_reset_history();
                            room.set_shared_camera(&camera);
                            let baseline = room.mem.floats::<3>(CAMERA_XYZ);
                            assert_eq!(baseline, desired);
                            room.room.wizard_camera = Some(cache);
                            let cache = room.room.wizard_camera.as_ref().unwrap();
                            let before = f.iter().filter(|&&p| cache.test_visible(p, baseline)).count();
                            let target_before = cache.test_visible(target, baseline);
                            room.set_shared_camera(&camera);
                            let got = room.mem.floats::<3>(CAMERA_XYZ);
                            assert!(got.iter().all(|v| v.is_finite()));
                            assert_eq!(room.mem.u16(CAMERA_ROTATION_XY), camera.turn[0]);
                            assert_eq!(room.mem.u16(CAMERA_ROTATION_XY + 2), camera.turn[1]);
                            assert_eq!(room.display.camera_distance, distance);
                            assert_eq!(room.display.camera_to_distance, distance);
                            let cache = room.room.wizard_camera.as_ref().unwrap();
                            let after = f.iter().filter(|&&p| cache.test_visible(p, got)).count();
                            let target_after = cache.test_visible(target, got);
                            tested += 1;
                            if before == f.len() && target_before {
                                unchanged += 1;
                                assert_eq!(got, desired, "clear requested camera stays exact");
                            } else {
                                blocked += 1;
                                improved += usize::from(after > before || (!target_before && target_after));
                                worsened += usize::from(after < before);
                            }
                        }
                    }
                }
            }
            println!("Oasis wet={wet}, {count} locals; {tested} native shared/split poses, {blocked} obstructed, {improved} improved, {unchanged} clear unchanged, {worsened} worse");
            assert!(blocked > 0 && improved > 0);
            assert_eq!(worsened, 0);
        }
    }
}

#[test]
#[ignore = "explicit native headless Oasis camera comparison"]
fn oasis_camera_native_before_after_capture() {
    use crate::{
        graphics::{camera::Camera, gl},
        prelude::*,
        world::test_room::TestRoom,
    };
    use std::path::{Path, PathBuf};
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let home = root.join("target/oasis-camera-home").canonicalize().unwrap();
    for key in ["HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA"] {
        assert_eq!(PathBuf::from(std::env::var_os(key).unwrap()).canonicalize().unwrap(), home);
    }
    let out = root.join("target/oasis-camera-comparison");
    std::fs::create_dir_all(&out).unwrap();
    let inputs = out.join("inputs.txt");
    let frames = out.join("frames.txt");
    std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
    crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    let mut room = TestRoom::new();
    assert!(crate::playtest::active());
    const W: usize = 1280;
    const H: usize = 720;
    assert!(room.display_setup((W as u16, H as u16), false));
    room.display_load_all_textures();
    for i in 0..32 {
        let wave = room.file(&format!("MPWAWA{i:02}"), SDF_FILE_IS_RGB);
        let shimmer = room.file(&format!("MPSHIM{i:02}"), SDF_FILE_IS_RGB);
        room.water.texture_water[i] = room.mem.u32(wave + 2);
        room.water.texture_shimmer[i] = room.mem.u32(shimmer + 2);
    }
    crate::playtest::stop_recording_for_benchmark();
    let mut worker = GpuWorker::new().unwrap();
    room.display.line_mode = 3;
    room.display.volumetric_shadows_on = true;
    let draw = |room: &mut TestRoom, worker: &mut GpuWorker, camera: &Camera, name: &str| {
        gl::skip(false);
        room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[44, 65, 34]);
        display_zbuffer_write_on();
        room.display_clear_buffers();
        room.display_look_from(camera);
        display_texture_off();
        display_blend_off();
        display_shade_off();
        display_zbuffer_on();
        display_cull_on();
        room.draw_world();
        worker.submit(gl::gpu_frame().unwrap()).unwrap();
        let image = worker.receive().unwrap();
        assert_eq!(image.size, (W, H));
        super::save_bmp(&out.join(format!("{name}.bmp")), W, H, &image.pixels).unwrap();
    };
    for count in [1, 2, 4] {
        let (heroes, rotation) = oasis_camera_room(&mut room, count, false);
        for shared in [true, false] {
            if count == 1 && !shared {
                continue;
            }
            let mut best: Option<(usize, Camera, [f32; 2], usize, usize)> = None;
            for local in
                [[-19., 35.], [19., 35.], [-12., 25.], [12., 25.], [0., 52.], [-12.7, 37.5], [11.8, 38.9], [0., 21.8]]
            {
                let focus = oasis_camera_focus(&mut room, &heroes, rotation, local);
                room.split.shown = if shared { None } else { Some(0) };
                let f = if shared { focus.as_slice() } else { &focus[..2] };
                let target = std::array::from_fn(|i| f.iter().map(|p| p[i]).sum::<f32>() / f.len() as f32);
                for yaw in (0..=57344u16).step_by(8192) {
                    let camera = Camera {
                        turn: [yaw.wrapping_sub(rotation), 4500],
                        turn_add: [0; 2],
                        distance: 35.,
                        wanted_distance: 35.,
                        target,
                    };
                    let c = room.room.wizard_camera.as_ref().unwrap();
                    let before = f.iter().filter(|&&p| c.test_visible(p, camera.place())).count();
                    room.set_shared_camera(&camera);
                    let got = room.mem.floats::<3>(CAMERA_XYZ);
                    let c = room.room.wizard_camera.as_ref().unwrap();
                    let after = f.iter().filter(|&&p| c.test_visible(p, got)).count();
                    let improvement = after.saturating_sub(before);
                    if improvement > 0 && best.as_ref().is_none_or(|x| improvement > x.0) {
                        best = Some((improvement, camera, local, before, after));
                    }
                }
            }
            let (_, camera, local, before, after) =
                best.expect("actual camera must improve at least one native dry Oasis view");
            let _ = oasis_camera_focus(&mut room, &heroes, rotation, local);
            room.split.shown = if shared { None } else { Some(0) };
            let tag = format!("{count}-{}", if shared { "shared" } else { "split" });
            let mut cache = room.room.wizard_camera.take().unwrap();
            cache.test_reset_history();
            draw(&mut room, &mut worker, &camera, &format!("{tag}-before"));
            room.room.wizard_camera = Some(cache);
            draw(&mut room, &mut worker, &camera, &format!("{tag}-after"));
            println!("{tag}: same requested yaw/pitch/distance, visible focus points {before}->{after}, at {local:?}");
        }
    }
}
