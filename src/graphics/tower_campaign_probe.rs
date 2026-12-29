// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Explicit hardware-only QA of all authored campaign room templates.

use super::GpuWorker;

const CAMPAIGN_FILES: [&str; 12] = [
    "WIZAPP0", "WIZTWN0", "WIZSCR00", "WIZLAB00", "WIZRUN00", "WIZBOSS0", "WIZCITY0", "WIZARC00", "WIZAVY00",
    "WIZREL00", "WIZAST00", "WIZBOSS1",
];

#[test]
#[ignore = "explicit hardware-only complete campaign probe"]
fn native_wizard_tower_campaign_performance() {
    use crate::graphics::{camera::Camera, gl};
    use crate::prelude::*;
    use crate::world::test_room::TestRoom;
    use std::{path::Path, time::Instant};

    use std::io::Write;
    let home = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target/tower-campaign-performance-home")
        .canonicalize()
        .expect("create QA home first");
    for var in ["HOME", "USERPROFILE"] {
        let actual = std::path::PathBuf::from(std::env::var_os(var).expect("set QA home")).canonicalize().unwrap();
        assert_eq!(actual, home, "refuse non-isolated home");
    }
    let mut room = TestRoom::new();
    assert_eq!(CAMPAIGN_FILES.len(), 12);
    let output = Path::new("target/tower-campaign-performance");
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
    room.input.player_device_type.fill(PLAYER_DEVICE_KEYBOARD);
    room.call("MAPGEN.SETUP", &[]);
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    let qa_distance = std::env::var("TOWER_QA_DISTANCE").ok().and_then(|s| s.parse::<f32>().ok()).unwrap_or(35.0);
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
        let heroes: Vec<_> = (0..4).map(|i| room.spawn_player([i as f32 * 2., 0.], 1)).collect();
        for (i, hero) in heroes.iter().enumerate() {
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, hero.number());
            room.input.player_device_type[i] = PLAYER_DEVICE_KEYBOARD;
            room.mem[hero.hits_max()] = 200;
            room.mem[hero.hits()] = 200;
        }
        let player = heroes[0];
        let srf = room.file(name, SDF_FILE_IS_SRF);
        let city = (0..room.map.num_map_room as i32).find(|n| room.map_get(*n, MAP_ROOM_SRF) == Some(srf as i32));
        let campaign = if let Some(city) = city {
            let map = MAP_ROOM_DATA + city as u32 * 40;
            let from = (0..5)
                .map(|i| room.mem.u16(map + 14 + i * 2) as i32)
                .find(|n| *n < room.map.num_map_room as i32)
                .expect("room must have a neighbor");
            // The benchmark samples each room independently; only a prior boss is unlocked to enter the next room.
            if room.map_get(from, MAP_ROOM_FLAGS).is_some_and(|f| f as u8 & MAP_ROOM_FLAG_BOSS != 0) {
                room.mem[MAP_ROOM_DATA + from as u32 * 40 + 32] |= 1;
            }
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
        let special = ["WIZAPP0", "WIZCITY0", "WIZBOSS0", "WIZBOSS1"].contains(&name);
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
            if special || std::env::var_os("TOWER_NATIVE_ONLY").is_some() { 0 } else { positions.len().min(capacity) };
        if !special {
            for (i, [sx, sy]) in positions.into_iter().take(extra).enumerate() {
                let script = ["CWTFOLIO", "CWTINK", "CWTNOVIC", "CWTPLATE", "CWTSTRIX", "CWTLECT", "CWTLUMEN"][i % 7];
                let foe = room.spawn(script, [sx, sy], TEAM_MONSTER, 0);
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
                if std::env::var_os("TOWER_CAPTURE").is_some()
                    && (frame == 16 || std::env::var_os("TOWER_MULTI_CAPTURE").is_some() && [8, 32].contains(&frame))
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
        let load = "campaign-4p";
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
