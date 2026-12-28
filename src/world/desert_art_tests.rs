// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Tests that the visual assets imported for the Desert load in the Rust game.

use super::test_room::TestRoom;
use crate::prelude::*;

const ROOMS: [&str; 22] = [
    "DESERT00", "DESERT01", "DESERT02", "DESERT03", "DESERT04", "DESERT05", "DESERT06", "DESERT07", "DESERT08",
    "DESERT09", "DESERT10", "DESERT11", "DESERT12", "DESERT13", "DESERT14", "DESERT15", "DESERT16", "DESBOSS0",
    "DESBOSS1", "DESEXIT0", "DESSHRN0", "DESTOWN0",
];

#[test]
fn desert15_stairs_leave_clear_landings_and_keep_passage_objects() {
    let mut room = TestRoom::new();
    let srf = room.file("DESERT15", SDF_FILE_IS_SRF);
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    let door = room.file("CDOOR", SDF_FILE_IS_RUN);
    room.obj_setup();
    room.map_enter_room(srf, walls, -1);
    assert!(room.room.desert_passages);
    let doors: Vec<_> = (0..MAX_CHARACTER as u32)
        .map(Character::nth)
        .filter(|ch| room.is_alive(*ch) && room.object.main_character_script_start[ch.number() as usize] == door)
        .collect();
    assert_eq!(doors.len(), 3, "three original transition actors must remain");
    let floor = |x, y| room.room_heightmap_height(room.common.roombuffer, x, y);
    for (x, low, _high, sign) in [(20.0, -26.75, -7.0, 1.0), (16.0, 26.5, 7.8, -1.0)] {
        let downhill = low - sign * 5.0;
        assert!(floor(x, downhill).abs() < 2.0, "clear low landing: {}", floor(x, downhill));
        let mut heights = Vec::new();
        for i in 0..14 {
            let old =
                if sign > 0.0 { -33.0 + 26.0 * (i as f32 + 0.5) / 14.0 } else { 33.0 - 25.2 * (i as f32 + 0.5) / 14.0 };
            let y = if sign > 0.0 && old <= -9.0 {
                -26.75 + (old + 33.0) * 17.75 / 24.0
            } else if sign < 0.0 && old >= 13.0 {
                13.0 + (old - 13.0) * 13.5 / 20.0
            } else {
                old
            };
            let z = floor(x, y);
            heights.push(z);
            assert!((z - (i + 1) as f32).abs() < 1.1, "stair profile x {x}, y {y}, z {z}");
        }
        println!("Stair {x}: 14 native heights {heights:?}, landing at {downhill}: {}", floor(x, downhill));
        assert!(heights.windows(2).all(|h| h[1] >= h[0] - 0.1 && h[1] - h[0] < 1.75));
        assert!(heights[13] > 12.5);
    }
    let other = room.file("ARENA000", SDF_FILE_IS_SRF);
    room.obj_setup();
    room.map_enter_room(other, walls, -1);
    assert!(!room.room.desert_passages, "other rooms keep normal doors");
}

#[test]
fn desert_authored_passages_keep_native_door_actors() {
    let mut room = TestRoom::new();
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    let door = room.file("CDOOR", SDF_FILE_IS_RUN);
    let capacities = [2, 3, 4, 3, 4, 3, 1, 4, 1, 1, 1, 3, 4, 2, 5, 3, 2, 2, 2, 2, 1, 1];
    for (index, name) in ROOMS.into_iter().enumerate() {
        let srf = room.file(name, SDF_FILE_IS_SRF);
        room.obj_setup();
        room.map_enter_room(srf, walls, -1);
        let natural = !name.starts_with("DESBOSS");
        assert_eq!(room.room.desert_passages, natural, "{name}");
        let doors = (0..MAX_CHARACTER as u32)
            .map(Character::nth)
            .filter(|ch| room.is_alive(*ch) && room.object.main_character_script_start[ch.number() as usize] == door)
            .count();
        assert_eq!(doors, capacities[index], "{name}: native gate actors");
        if natural && name != "DESERT15" && name != "DESTOWN0" {
            for texture in [1, 2] {
                let strip = room.room.desert_strips.iter().find(|&&(slot, _)| slot == texture).unwrap().1;
                assert_eq!(room.mem.u16(strip), 0, "{name}: active gate has no generic rectangular trim");
            }
        }
    }
}

/// A small fixture with two rooms isolates natural-gate traversal.
/// Use actual map connection and door collision, never a click or teleporter.
#[test]
fn desert_connected_gate_walks_back_and_unused_gate_is_solid() {
    let mut room = TestRoom::new();
    let first = room.file("DESERT00", SDF_FILE_IS_SRF);
    let second = room.file("DESERT16", SDF_FILE_IS_SRF);
    room.map_clear();
    assert!(room.map_add_room(first, 0.0, 0.0, 0, 1, 0, 0, 0, 0, 0, u16::MAX, 0));
    assert!(room.map_add_room(second, 0.0, -130.0, 32768, 1, 0, 0, 0, 0, 0, 0, 0));
    assert_eq!(room.map_get(0, MAP_ROOM_NEXT_ROOM), Some(1));
    let player = room.spawn_player([0.0, 0.0], 0);
    room.call("MAPGEN.SETCURRENTROOM", &[0]);
    room.map_open_door(0);
    room.call("CDOOR.CHANGEROOM", &[1, 0]);
    assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(1));
    assert!(room.room.desert_passages);
    let start = room.place(player);
    let floor = room.room_heightmap_height(room.common.roombuffer, start[X], start[Y]);
    assert!((room.mem.get(player.z()) - floor).abs() < 1.0);
    let script = room.file("CDOOR", SDF_FILE_IS_RUN);
    let doors: Vec<_> = (0..MAX_CHARACTER as u32)
        .map(Character::nth)
        .filter(|ch| room.is_alive(*ch) && room.object.main_character_script_start[ch.number() as usize] == script)
        .collect();
    assert_eq!(doors.len(), 1, "unused gate has no transition actor");

    let v = second + room.sdf_read_unsigned_int(second + SRF_VERTEX_OFFSET);
    let first_gate_vertex = room.sdf_read_unsigned_short(v) - 96;
    let mut strip = room.room.desert_strips.iter().find(|&&(texture, _)| texture == 20).unwrap().1;
    let num_strip = room.mem.u16(strip);
    strip += 2;
    let mut black_faces = 0;
    for _ in 0..num_strip {
        let num_vertex = room.mem.u16(strip) as u32;
        strip += 2;
        let vertices: Vec<_> = (0..num_vertex).map(|i| room.mem.u16(strip + 4 * i)).collect();
        black_faces += vertices
            .windows(3)
            .filter(|t| t.iter().all(|&v| v >= first_gate_vertex) && t[0] != t[1] && t[1] != t[2] && t[0] != t[2])
            .count();
        strip += 4 * num_vertex;
    }
    assert_eq!(black_faces, 7, "only the connected gate shows its black opening");
    let mut strip = room.room.desert_strips.iter().find(|&&(texture, _)| texture == 18).unwrap().1;
    let count = room.mem.u16(strip);
    strip += 2;
    let mut joined = 0;
    let mut groups = std::collections::BTreeSet::new();
    for _ in 0..count {
        let n = room.mem.u16(strip) as u32;
        strip += 2;
        let vertices: Vec<_> = (0..n).map(|i| room.mem.u16(strip + 4 * i)).collect();
        for t in vertices.windows(3) {
            if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] && t.iter().any(|&v| v >= first_gate_vertex) {
                joined += 1;
                groups.extend(t.iter().filter(|&&v| v >= first_gate_vertex).map(|&v| (v - first_gate_vertex) / 48));
            }
        }
        strip += 4 * n;
    }
    assert_eq!(joined, 16, "only the connected gate has both sides of all eight joining faces");
    assert_eq!(groups.len(), 1, "no joining face from unused gate");
    let solid_faces: u32 = [1, 2]
        .into_iter()
        .map(|texture| {
            let mut strip = room.room.desert_strips.iter().find(|&&(slot, _)| slot == texture).unwrap().1;
            let count = room.mem.u16(strip);
            strip += 2;
            let mut faces = 0;
            for _ in 0..count {
                let n = room.mem.u16(strip) as u32;
                strip += 2;
                let verts: Vec<_> = (0..n).map(|i| room.mem.u16(strip + i * 4)).collect();
                faces += verts.windows(3).filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]).count() as u32;
                strip += 4 * n;
            }
            faces
        })
        .sum();
    assert_eq!(solid_faces, 8, "only native unused gate's solid backing remains");

    let gate = doors[0];
    for ch in (0..MAX_CHARACTER as u32).map(Character::nth) {
        if room.is_alive(ch) && room.mem[ch.team()] == TEAM_MONSTER {
            room.obj_destroy(ch.ptr());
        }
    }
    room.run(70);
    let spin = room.mem.get(player.spin());
    room.mem.set(player.spin(), spin.wrapping_add(32768));
    for _ in 0..200 {
        let [x, y] = room.place(player);
        let out = [-room.mem.get(gate.front_x()), -room.mem.get(gate.front_y())];
        let behind = [0, 1].map(|axis| room.place(gate)[axis] + out[axis] * 8.0);
        let way = [behind[X] - x, behind[Y] - y];
        room.point(way.map(|i| i / way[X].hypot(way[Y])));
        room.play(1);
        if room.map_get(0, MAP_ROOM_CURRENT) != Some(1) {
            break;
        }
    }
    room.point([0.0; 2]);
    assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(0), "walk back without clicking");
}

#[test]
fn desert04_stair_walk_reaches_connected_upper_road() {
    let mut room = TestRoom::new();
    let srf = room.file("DESERT04", SDF_FILE_IS_SRF);
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    let door = room.file("CDOOR", SDF_FILE_IS_RUN);
    room.obj_setup();
    room.map_enter_room(srf, walls, -1);
    assert_eq!(
        (0..MAX_CHARACTER as u32)
            .map(Character::nth)
            .filter(|&ch| room.is_alive(ch) && room.object.main_character_script_start[ch.number() as usize] == door)
            .count(),
        4
    );
    let floor = |x, y| room.room_heightmap_height(room.common.roombuffer, x, y);
    let heights: Vec<_> = (0..5).map(|i| floor(-6.0, -7.0 + 2.125 * (i as f32 + 0.5))).collect();
    println!("DESERT04 stair heights {heights:?}, landing {}, road {}", floor(-6.0, 5.0), floor(-6.0, 12.0));
    for (i, z) in heights.iter().enumerate() {
        assert!((z - (i + 1) as f32).abs() < 0.6, "step {i}: {z}");
    }
    assert!((floor(-6.0, 5.0) - 5.0).abs() < 0.2);
    assert!((floor(-6.0, 12.0) - 5.0).abs() < 0.4);
    for ch in (0..MAX_CHARACTER as u32).map(Character::nth) {
        if room.is_alive(ch) && room.mem[ch.team()] == TEAM_MONSTER {
            room.obj_destroy(ch.ptr());
        }
    }
    let player = room.spawn_player([-6.0, -10.0], 0);
    room.point([0.0, 1.0]);
    let mut max_z = 0.0f32;
    let mut trace = Vec::new();
    for i in 0..480 {
        room.play(1);
        let [x, y] = room.place(player);
        let z = room.mem.get(player.z());
        max_z = max_z.max(z);
        if i % 40 == 0 {
            trace.push((x, y, z));
        }
        if y > 12.0 {
            break;
        }
    }
    room.point([0.0; 2]);
    println!("DESERT04 ascent: trace {trace:?}, final {:?}, peak {max_z}", room.place(player));
    assert!(room.place(player)[1] > 12.0 && max_z > 4.75, "walk must reach upper road");
}

#[test]
#[ignore = "native visual comparison in the complete campaign"]
fn desert_campaign_native_overviews() {
    use crate::graphics::{camera::Camera, gl};
    use std::path::Path;
    let mut room = TestRoom::new();
    let output = Path::new("target/desert-campaign-overviews");
    std::fs::create_dir_all(output).unwrap();
    let inputs = output.join("inputs.txt");
    let frames = output.join("frames.txt");
    std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
    crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    assert!(crate::playtest::active());
    assert!(room.display_setup((1440, 900), false));
    room.display_load_all_textures();
    for index in 0..32 {
        let wave = room.file(&format!("MPWAWA{index:02}"), SDF_FILE_IS_RGB);
        let shimmer = room.file(&format!("MPSHIM{index:02}"), SDF_FILE_IS_RGB);
        room.water.texture_water[index] = room.mem.u32(wave + 2);
        room.water.texture_shimmer[index] = room.mem.u32(shimmer + 2);
    }
    room.call("MAPGEN.SETUP", &[]);
    room.display.line_mode = 3;
    room.display.volumetric_shadows_on = true;
    for (name, distance, local_y) in [
        ("DESERT00", 88., 0.),
        ("DESERT04", 94., 0.),
        ("DESERT15", 110., 0.),
        ("DESTOWN0", 136., 28.),
        ("DESBOSS0", 125., 0.),
        ("DESBOSS1", 140., 0.),
        ("DESSHRN0", 62., 3.),
        ("DESEXIT0", 88., 0.),
    ] {
        room.obj_setup();
        let player = room.spawn_player([0., 0.], 0);
        let srf = room.file(name, SDF_FILE_IS_SRF);
        let number =
            (0..room.map.num_map_room as i32).find(|&n| room.map_get(n, MAP_ROOM_SRF) == Some(srf as i32)).unwrap();
        let data = MAP_ROOM_DATA + number as u32 * 40;
        let from =
            (0..5).map(|i| room.mem.u16(data + 14 + i * 2) as i32).find(|&n| n < room.map.num_map_room as i32).unwrap();
        let rotation = room.mem.u16(data + 8);
        room.call("MAPGEN.SETCURRENTROOM", &[from]);
        room.call("CDOOR.CHANGEROOM", &[number, 0]);
        room.run(2);
        assert!(room.is_alive(player));
        room.character_bone_frame_all();
        let angle = rotation as f32 * std::f32::consts::TAU / 65536.;
        let [x, y] = [local_y * angle.sin(), local_y * angle.cos()];
        for (index, turn) in [24576u16, 16000].into_iter().enumerate() {
            gl::skip(false);
            room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[85, 69, 48]);
            display_zbuffer_write_on();
            room.display_clear_buffers();
            room.display_look_from(&Camera {
                turn: [turn.wrapping_sub(rotation), 14000],
                turn_add: [0; 2],
                distance,
                wanted_distance: distance,
                target: [x, y, 4.],
            });
            display_texture_off();
            display_blend_off();
            display_shade_off();
            display_zbuffer_on();
            display_cull_on();
            room.draw_world();
            crate::playtest::drawing::save_picture(output.join(format!("{name}-{index}.bmp")).to_str().unwrap())
                .unwrap();
        }
        println!("{name}: native campaign room {number}, player arrival {:?}, camera overview", room.place(player));
    }
}

#[test]
#[ignore = "native before and after map authoring captures"]
fn desert_native_region_comparison() {
    use crate::graphics::{camera::Camera, gl};
    use std::path::Path;
    let mut room = TestRoom::new();
    let folder = std::env::var("DESERT_CAPTURE").unwrap_or_else(|_| "target/region-capture".to_owned());
    let output = Path::new(&folder);
    std::fs::create_dir_all(output).unwrap();
    let inputs = output.join("inputs.txt");
    let frames = output.join("frames.txt");
    std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
    crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    assert!(room.display_setup((1440, 900), false));
    room.display_load_all_textures();
    for index in 0..32 {
        let wave = room.file(&format!("MPWAWA{index:02}"), SDF_FILE_IS_RGB);
        let shimmer = room.file(&format!("MPSHIM{index:02}"), SDF_FILE_IS_RGB);
        room.water.texture_water[index] = room.mem.u32(wave + 2);
        room.water.texture_shimmer[index] = room.mem.u32(shimmer + 2);
    }
    room.call("MAPGEN.SETUP", &[]);
    room.display.line_mode = 3;
    room.display.volumetric_shadows_on = true;
    let find = |room: &mut TestRoom, name: &str| {
        (0..room.map.num_map_room as i32)
            .find(|&n| {
                room.map_get(n, MAP_ROOM_SRF)
                    == Some(room.sdf_index_get_data(room.sdf_find_filetype(name, SDF_FILE_IS_SRF)) as i32)
            })
            .unwrap()
    };
    let shrine = find(&mut room, "DESSHRN0");
    for (name, wet) in [
        ("DESERT06", false),
        ("DESERT16", false),
        ("DESERT01", false),
        ("DESERT04", false),
        ("DESSHRN0", false),
        ("DESTOWN0", false),
        ("DESTOWN0", true),
    ] {
        room.obj_setup();
        let player = room.spawn_player([0., 0.], 0);
        let number = find(&mut room, name);
        let srf_for_view = room.file(name, SDF_FILE_IS_SRF);
        if wet {
            room.mem[MAP_ROOM_DATA + shrine as u32 * 40 + 13] |= MAP_ROOM_FLAG_DESERT_REWARD;
        }
        let data = MAP_ROOM_DATA + number as u32 * 40;
        let from =
            (0..5).map(|i| room.mem.u16(data + 14 + i * 2) as i32).find(|&n| n < room.map.num_map_room as i32).unwrap();
        let turn = room.mem.u16(data + 8);
        room.call("MAPGEN.SETCURRENTROOM", &[from]);
        room.call("CDOOR.CHANGEROOM", &[number, 0]);
        room.run(3);
        room.character_bone_frame_all();
        let angle = turn as f32 * std::f32::consts::TAU / 65536.;
        let (sin, cos) = angle.sin_cos();
        let transform = |[x, y]: [f32; 2]| [x * cos - y * sin, x * sin + y * cos];
        let [x, y] = if name == "DESTOWN0" { transform([0., 36.]) } else { [0., 0.] };
        let start = room.place(player);
        let z = room.mem.get(player.z());
        let spin = room.mem.get(player.spin());
        let mut views = vec![(0u16, 14000, 130., [x, y, 3.]), (24576u16, 12000, 130., [x, y, 3.])];
        if name == "DESERT04" || name == "DESSHRN0" {
            views.extend([
                (spin.wrapping_add(turn), 7000, 33., [start[0], start[1], z + 2.]),
                (spin.wrapping_add(turn).wrapping_add(32768), 7000, 33., [start[0], start[1], z + 2.]),
            ]);
        }
        if ["DESERT06", "DESERT16", "DESERT01"].contains(&name) {
            let way = srf_for_view + room.sdf_read_unsigned_int(srf_for_view + SRF_WAYPOINT_OFFSET);
            let count = room.mem[way] as u32;
            let local = room.srf_xy(way + 2 + (count - 1) * 4);
            let [ax, ay] = transform(local);
            let floor = room.room_heightmap_height(room.common.roombuffer, ax, ay);
            room.mem.set_floats(player.ptr(), &[ax, ay, floor]);
            room.character_bone_frame_all();
            views.push((24576, 5800, 40., [ax, ay, floor + 3.]));
        }
        if name == "DESTOWN0" {
            views = vec![(24000, 10000, 54., [x, y, 0.]), (41000, 11000, 54., [x, y, 0.])];
        }
        for (i, (yaw, pitch, dist, target)) in views.into_iter().enumerate() {
            gl::skip(false);
            room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[85, 69, 48]);
            display_zbuffer_write_on();
            room.display_clear_buffers();
            room.display_look_from(&Camera {
                turn: [yaw.wrapping_sub(turn), pitch],
                turn_add: [0; 2],
                distance: dist,
                wanted_distance: dist,
                target,
            });
            display_texture_off();
            display_blend_off();
            display_shade_off();
            display_zbuffer_on();
            display_cull_on();
            room.draw_world();
            crate::playtest::drawing::save_picture(output.join(format!("{name}-{wet}-{i}.bmp")).to_str().unwrap())
                .unwrap();
        }
        println!("{name} wet={wet} start={start:?}, z={z}, water={}", room.room.room_water_type);
    }
}
#[test]
fn desert_expanded_annexes_are_walkable() {
    let mut room = TestRoom::new();
    room.call("MAPGEN.SETUP", &[]);
    let player = room.spawn_player([0., 0.], 0);
    for (name, original) in [
        ("DESERT06", 5u32),
        ("DESERT16", 5),
        ("DESERT01", 10),
        ("DESERT00", 8),
        ("DESERT02", 13),
        ("DESERT03", 12),
        ("DESERT05", 11),
        ("DESERT08", 6),
        ("DESERT09", 5),
        ("DESERT10", 4),
        ("DESERT11", 12),
        ("DESERT13", 8),
        ("DESERT14", 16),
    ] {
        let srf = room.file(name, SDF_FILE_IS_SRF);
        let number =
            (0..room.map.num_map_room as i32).find(|&n| room.map_get(n, MAP_ROOM_SRF) == Some(srf as i32)).unwrap();
        let data = MAP_ROOM_DATA + number as u32 * 40;
        let from =
            (0..5).map(|i| room.mem.u16(data + 14 + i * 2) as i32).find(|&n| n < room.map.num_map_room as i32).unwrap();
        room.call("MAPGEN.SETCURRENTROOM", &[from]);
        room.call("CDOOR.CHANGEROOM", &[number, 0]);
        for ch in (0..MAX_CHARACTER as u32).map(Character::nth) {
            if room.is_alive(ch) && room.mem[ch.team()] == TEAM_MONSTER {
                room.obj_destroy(ch.ptr());
            }
        }
        let o = srf + room.sdf_read_unsigned_int(srf + SRF_WAYPOINT_OFFSET);
        let n = room.mem[o] as u32;
        assert!(n > original);
        let angle = room.mem.u16(data + 8) as f32 * std::f32::consts::TAU / 65536.;
        let (sin, cos) = angle.sin_cos();
        let way: Vec<_> = (0..n)
            .map(|i| {
                let [x, y] = room.srf_xy(o + 2 + 4 * i);
                [x * cos - y * sin, x * sin + y * cos]
            })
            .collect();
        let line_offset = o + 2 + 4 * n + n * n;
        let count = room.sdf_read_unsigned_short(line_offset) as u32;
        let edges: Vec<_> = (0..count)
            .map(|i| [room.mem[line_offset + 2 + 2 * i] as u32, room.mem[line_offset + 3 + 2 * i] as u32])
            .collect();
        assert!((0..n * n).all(|i| (room.mem[o + 2 + 4 * n + i] as u32) < n), "{name}: disconnected routing matrix");
        for i in original..n {
            assert!(edges.iter().any(|edge| edge.contains(&i)), "{name}: unlinked new waypoint {i}");
        }
        for [i, j] in edges.into_iter().filter(|e| e[0] >= original || e[1] >= original) {
            let a = way[i as usize];
            let z = room.room_heightmap_height(room.common.roombuffer, a[0], a[1]);
            room.mem.set_floats(player.ptr(), &[a[0], a[1], z]);
            room.mem.set(player.velocity_x(), 0.);
            room.mem.set(player.velocity_y(), 0.);
            room.mem[player.hits()] = room.mem[player.hits_max()];
            for target in [way[j as usize], a] {
                let mut done = false;
                for _ in 0..600 {
                    let [x, y] = room.place(player);
                    let diff = [target[0] - x, target[1] - y];
                    let l = diff[0].hypot(diff[1]);
                    if l < 1.6 {
                        done = true;
                        break;
                    }
                    room.point(diff.map(|p| p / l));
                    room.play(1);
                }
                room.point([0., 0.]);
                assert!(done, "{name} waypoint {i}: unable to walk from {:?} to {target:?}", room.place(player));
                assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(number));
            }
            println!("{name}: annex waypoint edge {i}/{j} connected on foot");
        }
    }
}

#[test]
fn desert_oasis_all_three_ghats_work_dry_and_restored() {
    let mut room = TestRoom::new();
    room.call("MAPGEN.SETUP", &[]);
    let player = room.spawn_player([0., 0.], 0);
    let oasis_file = room.file("DESTOWN0", SDF_FILE_IS_SRF);
    let shrine_file = room.file("DESSHRN0", SDF_FILE_IS_SRF);
    let oasis =
        (0..room.map.num_map_room as i32).find(|&n| room.map_get(n, MAP_ROOM_SRF) == Some(oasis_file as i32)).unwrap();
    let shrine =
        (0..room.map.num_map_room as i32).find(|&n| room.map_get(n, MAP_ROOM_SRF) == Some(shrine_file as i32)).unwrap();
    let data = MAP_ROOM_DATA + oasis as u32 * 40;
    let from =
        (0..5).map(|i| room.mem.u16(data + 14 + i * 2) as i32).find(|&n| n < room.map.num_map_room as i32).unwrap();
    let angle = room.mem.u16(data + 8) as f32 * std::f32::consts::TAU / 65536.;
    let (sin, cos) = angle.sin_cos();
    let transform = |[x, y]: [f32; 2]| [x * cos - y * sin, x * sin + y * cos];
    for wet in [false, true] {
        if wet {
            room.mem[MAP_ROOM_DATA + shrine as u32 * 40 + 13] |= MAP_ROOM_FLAG_DESERT_REWARD;
        }
        room.call("MAPGEN.SETCURRENTROOM", &[from]);
        room.call("CDOOR.CHANGEROOM", &[oasis, 0]);
        assert_eq!(room.room.room_water_type, if wet { WATER_TYPE_WATER } else { WATER_TYPE_SAND + 1 });
        room.mem[player.hits_max()] = 255;
        room.mem[player.hits()] = 255;
        for (name, center, inward) in [
            ("east", [11.8301, 38.916], [-0.93991, -0.34142]),
            ("west", [-12.7383, 37.5508], [0.98058, -0.196116]),
            ("south", [0., 21.777344], [0.131885, 0.991265]),
        ] {
            let pos = |dist: f32| transform([center[0] + inward[0] * dist, center[1] + inward[1] * dist]);
            let heights: Vec<_> = (0..6)
                .map(|i| {
                    let [x, y] = pos((i as f32 + 0.5) * 1.2);
                    room.room_heightmap_height(room.common.roombuffer, x, y)
                })
                .collect();
            println!("{name} wet={wet}, tread heights={heights:?}");
            assert!(heights.windows(2).all(|w| w[1] <= w[0] + 0.15 && w[0] - w[1] < 0.8), "{name} profile");
            assert!(heights[0] - heights[5] > 1.7);
            let a = pos(-0.8);
            let b = pos(7.9);
            let floor = room.room_heightmap_height(room.common.roombuffer, a[0], a[1]);
            room.mem.set_floats(player.ptr(), &[a[0], a[1], floor]);
            room.mem.set(player.velocity_x(), 0.);
            room.mem.set(player.velocity_y(), 0.);
            for target in [b, a] {
                let mut reached = false;
                for _ in 0..300 {
                    let [x, y] = room.place(player);
                    let delta = [target[0] - x, target[1] - y];
                    let len = delta[0].hypot(delta[1]);
                    if len < 1.25 {
                        reached = true;
                        break;
                    }
                    room.point(delta.map(|p| p / len));
                    room.play(1);
                }
                room.point([0., 0.]);
                assert!(reached, "{name} wet={wet}, unable to walk to {target:?} at {:?}", room.place(player));
            }
        }
    }
}
