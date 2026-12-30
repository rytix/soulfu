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

/// The native archive must use one material and one UV index at every
/// shared authored sand corner, including previously baked cap UVs.
#[test]
fn desert_continuous_sand_has_no_material_or_uv_seams() {
    use std::collections::BTreeMap;
    let mut room = TestRoom::new();
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    let mut checked = 0;
    for name in ROOMS {
        if name.starts_with("DESBOSS") || matches!(name, "DESERT15" | "DESTOWN0") {
            continue;
        }
        let srf = room.file(name, SDF_FILE_IS_SRF);
        let vertices = srf + room.sdf_read_unsigned_int(srf + SRF_VERTEX_OFFSET) + 2;
        let uvs = srf + room.sdf_read_unsigned_int(srf + SRF_TEX_VERTEX_OFFSET) + 2;
        let textures = srf + room.sdf_read_unsigned_int(srf + SRF_TEXTURE_OFFSET);
        let mut source = srf + room.sdf_read_unsigned_int(srf + SRF_TRIANGLE_OFFSET);
        let mut sand_slots = Vec::new();
        let mut corners = BTreeMap::new();
        for slot in 0..32u32 {
            let count = room.sdf_read_unsigned_short(source) as u32;
            source += 2;
            let material = room.mem.slice(textures + 32 + 8 * slot, 8);
            if count != 0 && [4, 7, 8].contains(&slot)
                && (material == b"MPZDUNE\0" || material == b"MPZGRIT\0")
            {
                assert_eq!(material, b"MPZDUNE\0", "{name} slot {slot}");
                assert_eq!(room.mem[textures + slot], 5, "{name} sand keeps floor flags");
                sand_slots.push(slot);
                for corner in 0..count * 3 {
                    let at = source + 4 * corner;
                    let v = room.sdf_read_unsigned_short(at) as u32;
                    let uv = room.sdf_read_unsigned_short(at + 2);
                    let xy = [0, 2].map(|j| room.sdf_read_unsigned_short(vertices + 6 * v + j) as i16);
                    let actual =
                        [0, 2].map(|j| room.sdf_read_unsigned_short(uvs + 4 * uv as u32 + j) as i16);
                    let expected = xy.map(|v| (v as f32 / 12.0 + 0.5).floor() as i16);
                    assert_eq!(actual, expected, "{name} world-projected sand UV");
                    if let Some(previous) = corners.insert(xy, uv) {
                        assert_eq!(uv, previous, "{name} identical sand UV/light index");
                    }
                }
            }
            source += count * 12;
        }
        assert!(sand_slots.contains(&7) && sand_slots.contains(&8), "{name} original sand slots");
        assert!(corners.len() > 100, "{name} actual authored terrain");
        room.obj_setup();
        room.map_enter_room(srf, walls, -1);
        let live_textures =
            room.common.roombuffer + room.mem.u32(room.common.roombuffer + SRF_TEXTURE_OFFSET);
        for slot in sand_slots {
            assert_eq!(room.mem[live_textures + 8 * slot + 4], 5, "{name} decoded floor flags");
        }
        checked += 1;
    }
    assert_eq!(checked, 18);
}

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

// Test-only route planning around sub-foot native heightmap raster holes.
// It does not move the actor, modify SRFs, change collision or skip an edge.
fn annex_floor_detour(room: &TestRoom, player: Character, origin: [f32; 2], goal: [f32; 2]) -> Option<Vec<[f32; 2]>> {
    use std::collections::{HashMap, VecDeque};
    let start = room.place(player);
    let point = |p: (i32, i32)| [start[0] + p.0 as f32 * 0.5, start[1] + p.1 as f32 * 0.5];
    let floor = |p: [f32; 2]| room.room_heightmap_height(room.common.roombuffer, p[0], p[1]);
    let delta = [goal[0] - origin[0], goal[1] - origin[1]];
    let len2 = delta[0].powi(2) + delta[1].powi(2);
    let radius = room.mem.get(player.box_size()).min(1.0).max(0.4);
    let legal = |p: [f32; 2]| {
        let fraction = (((p[0] - origin[0]) * delta[0] + (p[1] - origin[1]) * delta[1]) / len2.max(0.01)).clamp(0., 1.);
        if (p[0] - origin[0] - fraction * delta[0]).hypot(p[1] - origin[1] - fraction * delta[1]) > 4.0 {
            return false;
        }
        let z = floor(p);
        z.abs() < 79.9
            && [[radius, 0.], [-radius, 0.], [0., radius], [0., -radius]]
                .iter()
                .all(|d| (floor([p[0] + d[0], p[1] + d[1]]) - z).abs() <= 1.75)
    };
    let mut queue = VecDeque::from([(0, 0)]);
    let mut prev = HashMap::from([((0, 0), (0, 0))]);
    while let Some(current) = queue.pop_front() {
        let p = point(current);
        if (p[0] - goal[0]).hypot(p[1] - goal[1]) < 1.0 {
            let mut route = vec![p];
            let mut node = current;
            while node != (0, 0) {
                node = prev[&node];
                if node != (0, 0) {
                    route.push(point(node));
                }
            }
            route.reverse();
            return Some(route);
        }
        for (dx, dy) in [(0, 1), (0, -1), (1, 0), (-1, 0), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let next = (current.0 + dx, current.1 + dy);
            let q = point(next);
            if prev.contains_key(&next) || !legal(q) || (floor(q) - floor(p)).abs() > 1.75 {
                continue;
            }
            prev.insert(next, current);
            queue.push_back(next);
        }
    }
    None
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
            // The start is a fixture placement, not a traversal. Reset all
            // native position/goal/floor/velocity fields consistently; the
            // actual route still must be walked by local-player controls.
            room.mem.set_floats(player.ptr(), &[a[0], a[1], z, a[0], a[1]]);
            room.mem.set(player.floor_z(), z);
            room.mem.set_floats(player.velocity_x().ptr(), &[0.; 3]);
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
                if !done {
                    let blocked = room.place(player);
                    println!(
                        "{name} edge {i}/{j}: direct walk blocked at {blocked:?}, floor {}",
                        room.mem.get(player.floor_z())
                    );
                    for dy in -4..=4 {
                        let row: Vec<_> = (-4..=4)
                            .map(|dx| {
                                room.room_heightmap_height(
                                    room.common.roombuffer,
                                    blocked[0] + dx as f32 * 0.5,
                                    blocked[1] + dy as f32 * 0.5,
                                )
                            })
                            .collect();
                        println!("  nearby height y={dy}: {row:?}");
                    }
                    for c in (0..MAX_CHARACTER as u32).map(Character::nth).filter(|&c| c != player && room.is_alive(c))
                    {
                        let p = room.place(c);
                        if (p[0] - blocked[0]).hypot(p[1] - blocked[1]) < 6.0 {
                            println!(
                                "  nearby actor {:?} pos {p:?} box {} flags {}",
                                room.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + c.number() as u32 * 8, 8),
                                room.mem.get(c.box_size()),
                                room.mem.get(c.flags())
                            );
                        }
                    }
                    // Adjacent legal terrain is allowed, but every original edge
                    // stays within a four-foot corridor and must be walked.
                    let from = if target == a { way[j as usize] } else { a };
                    if let Some(route) = annex_floor_detour(&room, player, from, target) {
                        println!("  local floor detour: {route:?}");
                        for point in route {
                            for _ in 0..30 {
                                let [x, y] = room.place(player);
                                let delta = [point[0] - x, point[1] - y];
                                let len = delta[0].hypot(delta[1]);
                                if len < 0.4 {
                                    break;
                                }
                                room.point(delta.map(|v| v / len));
                                room.play(1);
                                assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(number));
                            }
                        }
                        let p = room.place(player);
                        done = (p[0] - target[0]).hypot(p[1] - target[1]) < 1.6;
                        room.point([0.; 2]);
                    }
                }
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

// Every authored triangle must survive room uncompression with the same winding
// and position-to-UV correspondence. This catches stretched texture faces from
// malformed strips, including coplanar portal bevels and camera-facing foliage.
#[test]
#[ignore = "explicit all-room exact corner audit"]
fn desert_native_strips_preserve_authored_corners() {
    type Face = [(u16, u16); 3];
    fn key(corners: Face) -> Face {
        (0..3).map(|start| std::array::from_fn(|i| corners[(start + i) % 3])).min().unwrap()
    }
    use std::collections::BTreeMap;
    let mut room = TestRoom::new();
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    let mut missing_total = 0;
    for name in ROOMS {
        let srf = room.file(name, SDF_FILE_IS_SRF);
        let num_vertex = room.sdf_read_unsigned_short(srf + room.sdf_read_unsigned_int(srf + SRF_VERTEX_OFFSET));
        let mut source = srf + room.sdf_read_unsigned_int(srf + SRF_TRIANGLE_OFFSET);
        let mut expected: BTreeMap<(u8, Face), usize> = BTreeMap::new();
        for texture in 0..32u8 {
            let count = room.sdf_read_unsigned_short(source) as u32;
            source += 2;
            for _ in 0..count {
                let face = key(std::array::from_fn(|i| {
                    let p = source + i as u32 * 4;
                    (room.sdf_read_unsigned_short(p), room.sdf_read_unsigned_short(p + 2))
                }));
                *expected.entry((texture, face)).or_default() += 1;
                source += 12;
            }
        }
        room.obj_setup();
        room.map_enter_room(srf, walls, -1);
        let mut read = room.common.roombuffer + room.mem.u32(room.common.roombuffer + SRF_TRIANGLE_OFFSET);
        let mut actual: BTreeMap<(u8, Face), usize> = BTreeMap::new();
        for texture in 0..32u8 {
            let strips = room.mem.u16(read) as u32;
            read += 2;
            for _ in 0..strips {
                let count = room.mem.u16(read) as u32;
                read += 2;
                for i in 2..count {
                    let face = key([i - 2 + i % 2, i - 1 - i % 2, i].map(|j| {
                        let p = read + j * 4;
                        (room.mem.u16(p), room.mem.u16(p + 2))
                    }));
                    if face.iter().all(|(vertex, _)| *vertex < num_vertex) {
                        *actual.entry((texture, face)).or_default() += 1;
                    }
                }
                read += 4 * count;
            }
        }
        let missing: usize =
            expected.iter().map(|(face, &count)| count.saturating_sub(*actual.get(face).unwrap_or(&0))).sum();
        println!("{name}: {missing} missing authored faces of {}", expected.values().sum::<usize>());
        for (face, count) in expected.iter().filter(|(face, count)| **count > *actual.get(face).unwrap_or(&0)).take(4) {
            println!("  missing {face:?} count {count}");
        }
        missing_total += missing;
    }
    assert_eq!(missing_total, 0, "authored triangle strips must preserve geometry, winding and UV pairing");
}

// The Tower generation exposed this previously untested map rotation, even
// though the authored Desert08 SRF is byte-identical to the published master.
#[test]
fn desert08_annex_edge_six_to_seven_at_reported_rotation() {
    let mut room = TestRoom::new();
    let file = room.file("DESERT08", SDF_FILE_IS_SRF);
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    for rotation in [0u16, (-9447i16) as u16, 16384, 32768, 49152] {
        room.map_clear();
        room.obj_setup();
        assert!(room.map_add_room(file, 0., 0., rotation, 5, 0, 4, MAP_ROOM_FLAG_OUTSIDE, 0, 12, u16::MAX, 0));
        room.map.map_current_room = 0;
        room.map_enter_room(file, walls, 0);
        room.obj_setup();
        let angle = rotation as f32 * std::f32::consts::TAU / 65536.;
        let (sin, cos) = angle.sin_cos();
        let transform = |[x, y]: [f32; 2]| [x * cos - y * sin, x * sin + y * cos];
        let a = transform([6.0, -12.0]);
        let b = transform([16.0, -16.0]);
        let floor = room.room_heightmap_height(room.common.roombuffer, a[0], a[1]);
        let player = room.spawn_player(a, 0);
        room.mem.set_floats(player.ptr(), &[a[0], a[1], floor]);
        for target in [b, a] {
            let mut reached = false;
            for _ in 0..600 {
                let [x, y] = room.place(player);
                let delta = [target[0] - x, target[1] - y];
                let len = delta[0].hypot(delta[1]);
                if len < 1.6 {
                    reached = true;
                    break;
                }
                room.point(delta.map(|p| p / len));
                room.play(1);
            }
            if !reached {
                let [x, y] = room.place(player);
                println!("rotation {rotation}: stuck {x},{y}, z {}, floor {}, velocity {:?}, action {}, default {}, flags {}, hits {}, frozen {}", room.mem.get(player.z()), room.mem.get(player.floor_z()), [player.velocity_x(), player.velocity_y(), player.velocity_z()].map(|f| room.mem.get(f)), room.mem[player.action()], room.mem[player.default_action()], room.mem.get(player.flags()), room.mem[player.hits()], room.mem.get(player.petrify_timer()));
                for sy in -4..=4 {
                    let row = (-4..=4)
                        .map(|sx| {
                            room.room_heightmap_height(room.common.roombuffer, x + sx as f32 * 0.5, y + sy as f32 * 0.5)
                        })
                        .collect::<Vec<_>>();
                    println!("  floor +y {}: {row:?}", sy as f32 * 0.5);
                }
            }
            room.point([0., 0.]);
            assert!(reached, "DESERT08 rotation {rotation}: {:?} Ã¢â€ â€™ {target:?}", room.place(player));
        }
    }
}

/// Probe actual nearby-route residual terrain seams in both directions. This
/// diagnostic does not alter native collision or claim that an unsafe route is fixed.
#[test]
#[ignore = "explicit residual terrain seam traversal audit"]
fn desert_residual_seams_near_routes_native_walk() {
    let mut room = TestRoom::new();
    room.call("MAPGEN.SETUP", &[]);
    let player = room.spawn_player([0., 0.], 0);
    let samples = [
        ("DESERT01", [-18.172, -15.451], [0.994, 0.111]),
        ("DESERT01", [-18.482, -12.660], [0.994, 0.112]),
        ("DESERT02", [-32.473, 18.844], [-0.129, -0.992]),
        ("DESERT02", [-33.459, 18.973], [-0.130, -0.992]),
        ("DESERT06", [4.777, 22.684], [0.038, -0.999]),
        ("DESERT06", [-4.209, 22.338], [0.038, -0.999]),
        ("DESERT06", [1.781, 22.568], [0.038, -0.999]),
        ("DESERT14", [22.5, 38.875], [0.6, -0.8]),
        ("DESERT14", [15.285, -42.5], [-0.982, 0.187]),
        ("DESERT14", [-16.125, 37.393], [-0.095, -0.995]),
        ("DESERT14", [54.715, -9.660], [-0.886, -0.464]),
        ("DESERT14", [-39.568, 20.381], [0.647, 0.762]),
        ("DESERT14", [-38.756, 19.693], [0.647, 0.762]),
        ("DESERT14", [-38.227, 19.244], [0.647, 0.762]),
    ];
    let (mut passed, mut failed, mut invalid) = (0, 0, 0);
    for (name, mid, normal) in samples {
        let file = room.file(name, SDF_FILE_IS_SRF);
        let number =
            (0..room.map.num_map_room as i32).find(|&n| room.map_get(n, MAP_ROOM_SRF) == Some(file as i32)).unwrap();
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
        let place = crate::world::room::RoomPlace::new([0.; 3], room.mem.u16(data + 8));
        let start = place.apply_flat([mid[0] - normal[0] * 1.5, mid[1] - normal[1] * 1.5]);
        let finish = place.apply_flat([mid[0] + normal[0] * 1.5, mid[1] + normal[1] * 1.5]);
        for (a, b) in [(start, finish), (finish, start)] {
            let z = room.room_heightmap_height(room.common.roombuffer, a[0], a[1]);
            let zb = room.room_heightmap_height(room.common.roombuffer, b[0], b[1]);
            if z.abs() > 30. || zb.abs() > 30. {
                invalid += 1;
                println!("{name} {mid:?}: outside legal heightmap {z}->{zb}");
                continue;
            }
            room.mem[player.hits()] = 200;
            room.mem[player.hits_max()] = 200;
            room.mem.set_floats(player.ptr(), &[a[0], a[1], z]);
            room.mem.set(player.floor_z(), z);
            room.mem.set(player.velocity_x(), 0.);
            room.mem.set(player.velocity_y(), 0.);
            room.mem.set(player.velocity_z(), 0.);
            let mut reached = false;
            for _ in 0..180 {
                let p = room.place(player);
                let d = [b[0] - p[0], b[1] - p[1]];
                let len = d[0].hypot(d[1]);
                if len < 0.65 {
                    reached = true;
                    break;
                }
                room.point(d.map(|x| x / len));
                room.play(1);
            }
            room.point([0., 0.]);
            if reached {
                passed += 1
            } else {
                failed += 1
            }
            println!("{name} {mid:?}: {z:.3}->{zb:.3}, reached={reached}, end={:?}, target={b:?}", room.place(player));
        }
    }
    println!("Residual seam audit: {passed} directions walkable, {failed} blocked, {invalid} outside safe heightmap");
    assert!(passed > 0);
}

#[test]
fn oasis_camera_cuts_intervening_walls_without_changing_orbit_or_collision() {
    use crate::graphics::camera::Camera;
    use crate::world::wizard_visibility::triangle_key;
    let mut room = TestRoom::new();
    let oasis = room.file("DESTOWN0", SDF_FILE_IS_SRF);
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    room.obj_setup();
    room.map_enter_room(oasis, walls, -1);
    assert!(room.room.wizard_camera.as_ref().unwrap().uses_cutaway());
    assert_eq!(room.room.wizard_camera.as_ref().unwrap().test_linked_component_sizes(),
        [vec![2; 67], vec![79]].concat());
    let player = room.spawn_player([16., -17.], 0);
    room.engine.play_game_active = true;

    // DSINK includes the exterior south gate, which is part of the linked
    // arch. Every individual shop's black backing must remain protected.
    let mut protected = std::collections::HashSet::new();
    let mut p = room.room.desert_strips.iter().find(|&&(i, _)| i == 25).unwrap().1;
    let count = room.mem.u16(p);
    p += 2;
    for _ in 0..count {
        let n = u32::from(room.mem.u16(p));
        p += 2;
        for i in 2..n {
            let ids = [i - 2, i - 1, i].map(|corner| room.mem.u16(p + 4 * corner));
            if !ids.iter().all(|id| (9507..=9579).contains(id)) {
                protected.insert(triangle_key(ids));
            }
        }
        p += 4 * n;
    }
    assert!(!protected.is_empty());

    // Native exterior wall lies at y=-21 and x approx +/- 58.
    // Sample near four sides at shallow and normal orbit heights.
    let probes = [([16., -17.], 32768u16), ([-16., -17.], 32768),
                  ([51., 36.], 16384), ([-52., 32.], 49152), ([0., 82.], 0)];
    let floor_before = probes.map(|(xy, _)| room.room_heightmap_height(room.common.roombuffer, xy[0], xy[1]));
    let mut hidden_views = 0;
    for ((xy, yaw), floor) in probes.into_iter().zip(floor_before) {
        room.mem.set_floats(player.ptr(), &[xy[0], xy[1], floor]);
        for pitch in [0, 1200, 6500, 10000] {
            let view = Camera {
                turn: [yaw, pitch],
                turn_add: [0; 2],
                distance: 45.,
                wanted_distance: 45.,
                target: [xy[0], xy[1], floor + 1.2],
            };
            room.set_shared_camera(&view);
            assert_eq!(room.mem.floats::<3>(CAMERA_XYZ), view.place(), "requested orbit must remain exact");
            let cut = room.room.wizard_camera.as_ref().unwrap().hidden();
            assert!(cut.is_disjoint(&protected), "black shop/door material cannot disappear");
            hidden_views += usize::from(!cut.is_empty());
            let cache = room.room.wizard_camera.as_mut().unwrap();
            assert_eq!(cache.resolve_cutaway(view.place(), &[]), view.place());
            assert!(cache.hidden().is_empty(), "the next independent view owns a fresh mask");
        }
    }
    assert!(hidden_views > 0, "native perimeter must produce obstructed camera rays");
    assert_eq!(probes.map(|(xy, _)| room.room_heightmap_height(room.common.roombuffer, xy[0], xy[1])), floor_before);
    room.obj_setup();
    let other = room.file("DESERT00", SDF_FILE_IS_SRF);
    room.map_enter_room(other, walls, -1);
    assert!(room.room.wizard_camera.as_ref().unwrap().uses_cutaway());
}

#[test]
fn authored_desert_arch_and_oasis_wall_components_cut_all_layers_per_view() {
    use crate::world::wizard_visibility::triangle_key;
    let mut room = TestRoom::new();
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    for (name, first, end, expected, focus, outside) in [
        ("DESERT00", 1654u16, 1701u16, 63, [0., -44., 2.], [0., -60., 5.]),
        ("DESTOWN0", 9507u16, 9579u16, 79, [0., -12., 2.], [0., -35., 5.]),
    ] {
        let file = room.file(name, SDF_FILE_IS_SRF);
        room.obj_setup();
        room.map_enter_room(file, walls, -1);
        let mut keys = std::collections::HashSet::new();
        let mut protected = std::collections::HashSet::new();
        for &(slot, mut p) in &room.room.desert_strips {
            let count = room.mem.u16(p);
            p += 2;
            for _ in 0..count {
                let n = u32::from(room.mem.u16(p));
                p += 2;
                for i in 2..n {
                    let ids = [i - 2, i - 1, i].map(|corner| room.mem.u16(p + 4 * corner));
                    let in_gate = ids.iter().filter(|id| (first..=end).contains(*id)).count();
                    if (name == "DESERT00" && (matches!(slot, 20 | 21 | 24 | 27) && in_gate == 3
                        || slot == 18 && in_gate > 0 && ids.iter().all(|id| *id < first || *id <= end)))
                        || (name == "DESTOWN0" && matches!(slot, 14 | 15 | 25 | 26 | 28 | 29) && in_gate == 3)
                    {
                        keys.insert(triangle_key(ids));
                    } else if slot == 25 {
                        protected.insert(triangle_key(ids));
                    }
                }
                p += 4 * n;
            }
        }
        assert_eq!(keys.len(), expected, "{name}: authored gate layers");
        let floor = room.room_heightmap_height(room.common.roombuffer, focus[0], focus[1]);
        let cache = room.room.wizard_camera.as_mut().unwrap();
        assert_eq!(cache.resolve_cutaway(outside, &[focus]), outside);
        assert!(keys.is_subset(cache.hidden()), "{name}: every part of intervening arch");
        assert!(protected.is_disjoint(cache.hidden()), "{name}: other shop backings");
        let clear = [focus[0], focus[1] + 2., focus[2] + 1.];
        assert_eq!(cache.resolve_cutaway(clear, &[focus]), clear);
        assert!(keys.is_disjoint(cache.hidden()), "{name}: next camera sees the gate");
        assert_eq!(room.room_heightmap_height(room.common.roombuffer, focus[0], focus[1]), floor);
    }
}

#[test]
fn oasis_planar_boundary_only_inward_faces_draw_and_cut_per_view() {
    use crate::graphics::camera::Camera;
    use crate::world::wizard_visibility::triangle_key;
    use crate::world::room::ROOM_HEIGHTMAP_SIZE;
    use std::collections::HashSet;
    let mut room=TestRoom::new();
    let file=room.file("DESTOWN0",SDF_FILE_IS_SRF);
    let walls=room.file("WALLSET0",SDF_FILE_IS_DDD);
    room.map_enter_room(file,walls,-1);
    let bytes=room.sdf_file(room.sdf_find_filetype("DESTOWN0",SDF_FILE_IS_SRF));
    let u16_at=|i:usize|u16::from_be_bytes(bytes[i..i+2].try_into().unwrap());
    let u32_at=|i:usize|u32::from_be_bytes(bytes[i..i+4].try_into().unwrap()) as usize;
    let texture=u32_at(56);
    assert_eq!(bytes[texture+5],ROOM_TEXTURE_FLAG_NODRAW|ROOM_TEXTURE_FLAG_NOLINE|ROOM_TEXTURE_FLAG_NOHEIGHT|ROOM_TEXTURE_FLAG_NOSHADOW);
    assert_eq!(bytes[texture+21],ROOM_TEXTURE_FLAG_NOLINE|ROOM_TEXTURE_FLAG_NOHEIGHT|ROOM_TEXTURE_FLAG_NOSHADOW);
    let mut sides=vec![];
    let mut caps=vec![];
    let mut protected=HashSet::new();
    let mut allowed=HashSet::new();
    let mut read=u32_at(48);
    for slot in 0..32 {
        let n=usize::from(u16_at(read));read+=2;
        for _ in 0..n {
            let tri=[0,4,8].map(|offset|u16_at(read+offset));read+=12;
            let perimeter=tri.iter().all(|id|(9303..=9506).contains(id));
            if slot==21 {assert!(perimeter);sides.push(tri);}
            else if slot==5 {assert!(perimeter);caps.push(tri);}
            else {
                assert!(!perimeter,"no thick visible boundary cap/back");
                if matches!(slot,14|15|25|26|28|29) && tri.iter().all(|id|(9507..=9579).contains(id)) {
                    allowed.insert(triangle_key(tri));
                } else {protected.insert(triangle_key(tri));}
            }
        }
    }
    assert_eq!(read,u32_at(52));
    assert_eq!((sides.len(),caps.len(),allowed.len()),(134,134,79));
    // Confirm every native side is single-facing inward using the retained
    // geometry of the former cap, not an assumed room center/normal.
    let point=|id:u16|[0,1,2].map(|axis|u16_at(u32_at(40)+2+usize::from(id)*6+axis*2) as i16 as f32/256.0);
    let mut probes=vec![];
    for (side,cap) in sides.chunks_exact(2).zip(caps.chunks_exact(2)) {
        let side_ids:HashSet<_>=side.iter().flatten().copied().collect();
        let cap_ids:HashSet<_>=cap.iter().flatten().copied().collect();
        let outer:Vec<_>=cap_ids.intersection(&side_ids).copied().collect();
        let inner:Vec<_>=cap_ids.difference(&side_ids).copied().collect();
        assert_eq!((side_ids.len(),cap_ids.len(),outer.len(),inner.len()),(4,4,2,2));
        let a=point(side[0][0]);let b=point(side[0][1]);let c=point(side[0][2]);
        let ab:[f32;3]=std::array::from_fn(|i|b[i]-a[i]);
        let ac:[f32;3]=std::array::from_fn(|i|c[i]-a[i]);
        let n=[ab[1]*ac[2]-ab[2]*ac[1],ab[2]*ac[0]-ab[0]*ac[2],ab[0]*ac[1]-ab[1]*ac[0]];
        assert!(n[2].abs()<0.01,"inward wall must be vertical");
        let sum=|ids:&[u16],axis:usize|ids.iter().map(|&id|point(id)[axis]).sum::<f32>();
        assert!(n[0]*(sum(&inner,0)-sum(&outer,0))+n[1]*(sum(&inner,1)-sum(&outer,1))>0.0);
        let length=n[0].hypot(n[1]);
        let center:[f32;3]=std::array::from_fn(|i|(a[i]+b[i]+c[i])/3.0);
        let at=|distance:f32|[center[0]+distance*n[0]/length,center[1]+distance*n[1]/length,center[2]];
        let keys=[triangle_key(side[0]),triangle_key(side[1])];
        allowed.extend(keys);
        probes.push((keys,at(-12.0),at(3.0),at(5.0)));
    }
    assert_eq!(allowed.len(),213);
    assert!(allowed.is_disjoint(&protected));
    let buffer=room.common.roombuffer;
    let heightmap=|r:&TestRoom|{
        let ptr=buffer+r.mem.u32(buffer+SRF_HEIGHTMAP_OFFSET);
        r.mem.slice(ptr,(ROOM_HEIGHTMAP_SIZE*ROOM_HEIGHTMAP_SIZE*2) as u32).to_vec()
    };
    let physical=heightmap(&room);
    for (keys,outside,inside,clear) in probes {
        let cache=room.room.wizard_camera.as_mut().unwrap();
        assert_eq!(cache.resolve_cutaway(outside,&[inside]),outside);
        assert!(keys.iter().all(|k|cache.hidden().contains(k)),"entire foreground plane disappears");
        assert!(cache.hidden().is_subset(&allowed),"only real perimeter or gate may cut away");
        assert_eq!(cache.resolve_cutaway(clear,&[inside]),clear);
        assert!(keys.iter().all(|k|!cache.hidden().contains(k)),"interior-facing plane remains visible");
    }
    // Both new material flags retain NOHEIGHT. Restore the former
    // visible/no-shadow flags in this disposable fixture and compare
    // every native collision-heightmap cell, not a handful of samples.
    room.mem[file+texture as u32+5]=ROOM_TEXTURE_FLAG_NOHEIGHT;
    room.mem[file+texture as u32+21]=ROOM_TEXTURE_FLAG_NOHEIGHT;
    room.map_enter_room(file,walls,-1);
    assert_eq!(heightmap(&room),physical);
    room.mem[file+texture as u32+5]=43;
    room.mem[file+texture as u32+21]=35;
    room.map_enter_room(file,walls,-1);
    assert_eq!(heightmap(&room),physical);
    room.obj_setup();
    room.engine.play_game_active=true;
    let positions=[[16.,-17.],[51.,36.],[-52.,32.],[0.,82.]];
    let mut heroes=vec![];
    for (i,xy) in positions.into_iter().enumerate() {
        let hero=room.spawn_player(xy,0);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER+i as u32*2,hero.number());
        let floor=room.room_heightmap_height(buffer,xy[0],xy[1]);
        room.mem.set(hero.z(),floor);room.mem.set(hero.floor_z(),floor);
        heroes.push((hero,xy,floor));
    }
    // spawn_player writes slot zero every time; restore the four actual
    // local assignments after all native actors have been created.
    for (i,&(hero,_,_)) in heroes.iter().enumerate() {
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER+i as u32*2,hero.number());
    }
    // Exercise actual set_shared_camera dispatch independently with 1, 2,
    // and 4 viewports across every compass octant and two pitch elevations.
    for count in [1usize,2,4] {
        for i in 0..4 {room.input.player_device_type[i]=if i<count {PLAYER_DEVICE_KEYBOARD+i as u8}else{0};}
        let mut observed=0;
        for (i,&(_,xy,floor)) in heroes.iter().enumerate().take(count) {
            room.split.shown=if count==1{None}else{Some(i)};
            for yaw in (0..=57344u16).step_by(8192) {
                for pitch in [1200,6500] {
                    let view=Camera{turn:[yaw,pitch],turn_add:[0;2],distance:45.,wanted_distance:45.,target:[xy[0],xy[1],floor+1.2]};
                    room.set_shared_camera(&view);
                    assert_eq!(room.mem.floats::<3>(CAMERA_XYZ),view.place());
                    let cache=room.room.wizard_camera.as_ref().unwrap();
                    assert!(cache.hidden().is_subset(&allowed));
                    observed+=usize::from(!cache.hidden().is_empty());
                    for side in sides.chunks_exact(2) {
                        assert_eq!(cache.hidden().contains(&triangle_key(side[0])),cache.hidden().contains(&triangle_key(side[1])));
                    }
                }
            }
        }
        assert!(observed>0,"actual {count}-view foreground planes must be cut away");
    }
    assert_eq!(heightmap(&room),physical);
}