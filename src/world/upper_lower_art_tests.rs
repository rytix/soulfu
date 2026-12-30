// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Native material and door contract for the Upper and Lower Dungeon art.
use super::test_room::TestRoom;
use crate::prelude::*;
use crate::world::room_build::RoomPlan;

const UPPER: [&str; 24] = [
    "UPPER000", "UPPER001", "UPPER002", "UPPER003", "UPPER004", "UPPER005", "UPPER006", "UPPER007",
    "UPPER008", "UPPER009", "UPPER010", "UPPER011", "UPPER012", "UPPER013", "UPPER014", "UPPER015",
    "UPPER016", "UPPER017", "UPPER018", "UPPERBS0", "UPPERBS1", "UPPERBS2", "UPPERST0", "UPPERVR0",
];
const LOWER: [&str; 19] = [
    "LOWER000", "LOWER001", "LOWER002", "LOWER003", "LOWER004", "LOWER005", "LOWER006", "LOWER007",
    "LOWER008", "LOWER009", "LOWER010", "LOWER011", "LOWER012", "LOWER013", "LOWER014", "LOWERBS0",
    "LOWERBS1", "LOWERST0", "LOWERVR0",
];
const MATERIALS: [&str; 11] = [
    "MPUQCIM", "MPUQFRI", "MPUQMUR", "MPUQPIS", "=MPUQFOL", "MPLQCIM", "MPLQFRI", "MPLQMUR",
    "MPLQPIS", "=MPLQFOL", "MPQSELO",
];

fn doors(r: &TestRoom) -> Vec<Character> {
    let script = r.file("CDOOR", SDF_FILE_IS_RUN);
    (0..MAX_CHARACTER as u32)
        .map(Character::nth)
        .filter(|&ch| r.is_alive(ch) && r.object.main_character_script_start[ch.number() as usize] == script)
        .collect()
}

// Activate even layouts not selected in any particular procedural campaign seed.
// Only the map metadata is synthetic; the SRF, decoding, wall builder and actor
// scripts are the real engine, without editing room geometry or door collision.
fn authored_room(r: &mut TestRoom, name: &str, area: u8, group: u16) {
    r.obj_setup();
    r.map_clear();
    let srf = r.file(name, SDF_FILE_IS_SRF);
    let walls = r.file("WALLSET0", SDF_FILE_IS_DDD);
    assert!(r.map_add_room(srf, 0., 0., 0, 5, 0, 4, 0, 0, area, u16::MAX, 0));
    r.map.map_current_room = 0;
    r.room_uncompress(RoomPlan {
        srf_file: srf, wall_file: walls, rotation: 0, door_walls: NULL,
        defeated_objects: NULL, seed: 5, object_group: group,
    });
    r.call("MAPGEN.TEXTURESET", &[srf as i32, 0, 0]);
    assert_eq!(r.map_get(0, MAP_ROOM_SRF), Some(srf as i32));
    assert_eq!(r.call("MAPGEN.GETCURRENTAREA", &[]), area as i32);
}

fn check_binding(r: &TestRoom, d: Character, upper: bool, subtype: u8) {
    let base = d.base_model().ptr();
    let model = match (upper, subtype) {
        (true, 0) => "KQUARCH", (true, 1) => "KQUWOOD", (true, 2) => "KQUGRAT",
        (false, 0) => "KQLARCH", (false, 1) => "KQLWOOD", (false, 2) => "KQLGRAT",
        _ => panic!("unexpected door subtype {subtype}"),
    };
    let stone = if upper { "MPUQFRI" } else { "MPLQFRI" };
    let wood = if upper { "=MPUQFOL" } else { "=MPLQFOL" };
    assert_eq!(r.model_slot_get_ptr(base), r.file(model, SDF_FILE_IS_RDY));
    assert_eq!(r.model_slot_texture(base, 0), r.file(stone, SDF_FILE_IS_RGB));
    match subtype {
        1 => for slot in [1, 2, 3] { assert_eq!(r.model_slot_texture(base, slot), r.file(wood, SDF_FILE_IS_RGB)); },
        2 => for slot in [1, 2] { assert_eq!(r.model_slot_texture(base, slot), r.file(stone, SDF_FILE_IS_RGB)); },
        _ => {},
    }
    assert_eq!(r.mem.get(d.box_size()), 7.0, "native gate collision radius");
    assert_eq!(r.mem[d.height()], 12, "native gate collision height");
    assert_ne!(r.mem[d.more_flags()] & MORE_FLAG_DOOR, 0);
}

#[test]
fn upper_lower_43_native_maps_materials_and_door_dispatch() {
    let mut r = TestRoom::new();
    for material in MATERIALS {
        assert_ne!(r.file(material, SDF_FILE_IS_RGB), NULL);
    }
    for (names, area) in [(&UPPER[..], 4u8), (&LOWER[..], 5u8)] {
        for &name in names {
            let srf = r.file(name, SDF_FILE_IS_SRF);
            let object_groups = srf + r.sdf_read_unsigned_int(srf + SRF_OBJECT_GROUP_OFFSET);
            let groups = r.sdf_read_unsigned_short(object_groups).max(1);
            let tex = srf + r.sdf_read_unsigned_int(srf + SRF_TEXTURE_OFFSET) + 32;
            let mut custom = 0;
            for slot in 0..32 {
                let bytes = r.mem.slice(tex + slot * 8, 8);
                let name = std::str::from_utf8(bytes).unwrap().trim_end_matches('\0').to_ascii_uppercase();
                if MATERIALS.contains(&name.as_str()) {
                    assert_ne!(r.file(&name, SDF_FILE_IS_RGB), NULL);
                    custom += 1;
                }
            }
            assert!(custom > 0, "{name}: authored custom materials");
            for group in 0..groups {
                authored_room(&mut r, name, area, group);
                let list = doors(&r);
                for d in list.iter().copied() {
                    let subtype = r.mem[d.equip_colors(0)] >> 6;
                    check_binding(&r, d, area == 4, subtype);
                }
                // Exercise all three dispatch branches in this exact map even
                // if the authored object group uses only one kind of doorway.
                for subtype in 0..3u8 {
                    let d = r.spawn("CDOOR", [0., 0.], TEAM_NEUTRAL, subtype << 6 | 15);
                    check_binding(&r, d, area == 4, subtype);
                    let collision = (r.mem.get(d.flags()), r.mem.get(d.box_size()), r.mem[d.height()],
                        r.mem[d.action()], r.mem[d.default_action()]);
                    r.call_for(d, "CDOOR.DUNGEONPILOTDOORART", &[d.ptr() as i32, subtype as i32, 0]);
                    assert_eq!(collision, (r.mem.get(d.flags()), r.mem.get(d.box_size()), r.mem[d.height()],
                        r.mem[d.action()], r.mem[d.default_action()]), "{name}: art must not modify collision or door action");
                    let old_model = r.model_slot_get_ptr(d.base_model().ptr());
                    let old_tex = r.model_slot_texture(d.base_model().ptr(), 0);
                    assert_eq!(r.call_for(d, "CDOOR.DUNGEONPILOTDOORART", &[d.ptr() as i32, 3, 0]), 0);
                    assert_eq!(r.model_slot_get_ptr(d.base_model().ptr()), old_model);
                    assert_eq!(r.model_slot_texture(d.base_model().ptr(), 0), old_tex);
                    r.obj_destroy(d.ptr());
                }
                println!("{name} group {group}: {custom} texture slots, {} authored gates", list.len());
            }
        }
    }
}

#[test]
fn upper_lower_dispatch_excludes_other_regions_and_wrong_area() {
    let mut r = TestRoom::new();
    for (name, area) in [("ARENA000", 0), ("JUNGBOS1", 11), ("DESBOSS0", 12), ("WIZBOSS1", 13),
        ("MINESTN0", 6), ("ABYSS003", 7), ("UPPER000", 5), ("LOWER000", 4), ("ARENA000", 4)] {
        authored_room(&mut r, name, area, 0);
        for subtype in 0..3u8 {
            let d = r.spawn("CDOOR", [0., 0.], TEAM_NEUTRAL, subtype << 6 | 15);
            let old_model = r.model_slot_get_ptr(d.base_model().ptr());
            let old_tex = r.model_slot_texture(d.base_model().ptr(), 0);
            r.call_for(d, "CDOOR.DUNGEONPILOTDOORART", &[d.ptr() as i32, subtype as i32, 0]);
            assert_eq!(r.model_slot_get_ptr(d.base_model().ptr()), old_model, "{name}");
            assert_eq!(r.model_slot_texture(d.base_model().ptr(), 0), old_tex, "{name}");
            r.obj_destroy(d.ptr());
        }
    }
}

#[test]
fn upper_lower_actual_campaign_arrivals_and_native_walk_back() {
    let mut r = TestRoom::new();
    r.engine.main_video_frame = 0;
    assert!(r.random_setup(5));
    r.call("MAPGEN.SETUP", &[]);
    let candidates: Vec<_> = (0..r.map.num_map_room)
        .filter(|&n| matches!(r.map_get(n as i32, MAP_ROOM_AREA), Some(4 | 5)))
        .collect();
    assert!(!candidates.is_empty());
    let mut walks = [0; 2];
    for area in [4, 5] {
        for &number in &candidates {
            if r.map_get(number as i32, MAP_ROOM_AREA) != Some(area) { continue; }
            let data = MAP_ROOM_DATA + number as u32 * 40;
            if r.mem[data + 13] & MAP_ROOM_FLAG_BOSS != 0 { continue; }
            let neighbors: Vec<_> = (0..5).map(|i| r.mem.u16(data + 14 + i * 2)).collect();
            let from = neighbors.into_iter()
                .find(|&n| n < number && r.map_get(n as i32, MAP_ROOM_AREA) == Some(area));
            let Some(from) = from else { continue };
            r.obj_setup();
            let h = r.spawn_player([0., 0.], 0);
            r.call("MAPGEN.SETCURRENTROOM", &[from as i32]);
            r.call("CDOOR.CHANGEROOM", &[number as i32, 0]);
            assert_eq!(r.map_get(0, MAP_ROOM_CURRENT), Some(number as i32));
            let [x, y] = r.place(h);
            let floor = r.room_heightmap_height(r.common.roombuffer, x, y);
            assert!((r.mem.get(h.z()) - floor).abs() < 1.5);
            let gate = doors(&r).into_iter().find(|&d| {
                let door = r.mem[d.equip_colors(0)] & 15;
                door < 5 && r.mem.u16(data + 14 + u32::from(door) * 2) == from
                    && r.mem[d.equip_colors(0)] >> 6 <= 1
            });
            let Some(gate) = gate else { continue };
            let subtype = r.mem[gate.equip_colors(0)] >> 6;
            check_binding(&r, gate, area == 4, subtype);
            r.mem[h.keys()] = 99;
            r.mem[h.level()] = 50;
            for ch in (0..MAX_CHARACTER as u32).map(Character::nth) {
                if r.is_alive(ch) && r.mem[ch.team()] == TEAM_MONSTER { r.obj_destroy(ch.ptr()); }
            }
            r.run(70);
            for _ in 0..200 {
                let [x,y] = r.place(h);
                let [gx,gy] = r.place(gate);
                let way = [gx - r.mem.get(gate.front_x()) * 8. - x,
                           gy - r.mem.get(gate.front_y()) * 8. - y];
                let length = way[0].hypot(way[1]).max(0.01);
                r.point(way.map(|v| v / length));
                r.play(1);
                if r.map_get(0, MAP_ROOM_CURRENT) != Some(number as i32) { break; }
            }
            r.point([0.; 2]);
            assert_eq!(r.map_get(0, MAP_ROOM_CURRENT), Some(from as i32), "native walk via real arch/wood gate, area {area}");
            walks[(area - 4) as usize] += 1;
            break;
        }
    }
    assert_eq!(walks, [1, 1], "one genuinely walked transition per region");
}

#[test]
#[ignore = "explicit offscreen CPU capture; run identically against preimage and candidate"]
fn upper_lower_native_comparison_capture() {
    use crate::graphics::{camera::Camera, gl};
    assert!(cfg!(debug_assertions), "debug only; never open a game window");
    let output = std::path::Path::new("target/upper-lower-native-capture-oriented");
    std::fs::create_dir_all(output).unwrap();
    let input = output.join("inputs.txt");
    std::fs::write(&input, "seed 5\n999 end\n").unwrap();
    crate::playtest::start(input.to_str().unwrap(), output.join("frames.txt").to_str().unwrap()).unwrap();
    let mut r = TestRoom::new();
    assert!(r.display_setup((960, 600), false));
    r.display_load_all_textures();
    r.display.line_mode = 3;
    r.display.volumetric_shadows_on = false;
    for (name, area) in [("UPPER001",4),("UPPER018",4),("UPPERBS0",4),("UPPERST0",4),
        ("LOWER001",5),("LOWER005",5),("LOWERBS1",5),("LOWERST0",5)] {
        authored_room(&mut r, name, area, 0);
        let srf = r.file(name, SDF_FILE_IS_SRF);
        let source = srf + r.sdf_read_unsigned_int(srf + SRF_TEXTURE_OFFSET) + 32;
        let runtime = r.common.roombuffer + r.mem.u32(r.common.roombuffer + SRF_TEXTURE_OFFSET);
        for slot in 0..32u32 {
            let text = std::str::from_utf8(r.mem.slice(source + slot * 8, 8)).unwrap()
                .trim_end_matches('\0').to_ascii_uppercase();
            if MATERIALS.contains(&text.as_str()) {
                let id = r.mem.u32(r.file(&text, SDF_FILE_IS_RGB) + 2);
                assert_ne!(id, 0, "{name}: decoded material image {text}");
                assert_eq!(r.mem.u32(runtime + slot * 8), id, "{name}: bound runtime material {text}");
            }
        }
        // room_spawn_all sets spin after object creation; the first native
        // gameplay update computes side/front from that spin. Drawing before
        // this tick falsely rotates each gate to the default spawn matrix.
        r.run(1);
        r.character_bone_frame_all();
        for (v, yaw) in [0u16, 24576].into_iter().enumerate() {
            gl::skip(false);
            r.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[60, 57, 65]);
            display_zbuffer_write_on();
            r.display_clear_buffers();
            r.display_look_from(&Camera { turn: [yaw, 12500], turn_add: [0;2],
                distance: 105., wanted_distance: 105., target: [0.,0.,3.] });
            display_texture_off(); display_blend_off(); display_shade_off();
            display_zbuffer_on(); display_cull_on();
            r.draw_world();
            gl::show::<()>(|_, _| Ok(())).unwrap();
            crate::playtest::drawing::save_picture(output.join(format!("{name}-{v}.bmp")).to_str().unwrap()).unwrap();
            gl::skip(true);
        }
    }
}

#[derive(Clone, Copy)]
struct ExpectedGate {
    wall: u16,
    subtype: u8,
    position: [f32; 2],
    inward: [f32; 2],
    tangent: [f32; 2],
}

// Independent SRF wall geometry, without reading the actor's spin or using
// the placement helper being tested. Matches the authored potential gates.
fn expected_gates(r: &TestRoom, name: &str) -> Vec<ExpectedGate> {
    let srf = r.file(name, SDF_FILE_IS_SRF);
    let v = srf + r.sdf_read_unsigned_int(srf + SRF_VERTEX_OFFSET);
    let w = srf + r.sdf_read_unsigned_int(srf + SRF_EXTERIOR_WALL_OFFSET);
    let nw = r.sdf_read_unsigned_short(w);
    let end = |i: u16| r.sdf_read_unsigned_short(w+2+u32::from(i)*3);
    let xy = |i: u16| {
        let p = v+2+u32::from(i)*6;
        [r.sdf_read_unsigned_short(p) as i16 as f32 / 256.,
         r.sdf_read_unsigned_short(p+2) as i16 as f32 / 256.]
    };
    let mut result = vec![];
    for i in 0..nw {
        let flag = r.mem[w+4+u32::from(i)*3] & 15;
        if flag < 3 { continue; }
        let a = xy(end(if i == 0 { nw-1 } else { i-1 }));
        let b = xy(end(i));
        let diff = [b[0]-a[0], b[1]-a[1]];
        let length = diff[0].hypot(diff[1]);
        assert!(length > 0.);
        let tangent = diff.map(|q| q/length);
        let inward = [-tangent[1], tangent[0]];
        let position = std::array::from_fn(|j| (a[j]+b[j])*0.5 - 0.9*inward[j]);
        result.push(ExpectedGate { wall:i, subtype:match flag {3=>1,4=>2,_=>0}, position,inward,tangent });
    }
    result
}

fn checked_orientations(r: &TestRoom, name: &str, expected: &[ExpectedGate]) -> Vec<(ExpectedGate,Character)> {
    let list = doors(r);
    assert_eq!(list.len(), expected.len(), "{name}: all authored wall gates");
    let mut used = vec![];
    let mut result = vec![];
    for &e in expected {
        let d = *list.iter().find(|&&d| {
            let [x,y] = r.place(d);
            (x-e.position[0]).hypot(y-e.position[1]) < 0.15
        }).unwrap_or_else(|| panic!("{name} wall {}: no actor at native midpoint {:?}", e.wall,e.position));
        assert!(!used.contains(&d), "{name}: unique actor for wall {}",e.wall);
        used.push(d);
        let front = r.mem.get(d.front());
        let side = r.mem.get(d.side());
        let inward_dot = front[0]*e.inward[0] + front[1]*e.inward[1];
        let tangent_dot = side[0]*e.tangent[0] + side[1]*e.tangent[1];
        let cross = front[0]*e.tangent[0]+front[1]*e.tangent[1];
        assert!(inward_dot > 0.999 && tangent_dot > 0.999 && cross.abs() < 0.01,
            "{name} wall {} wrongly oriented spin {} front {:?} side {:?}; expected {:?}/{:?}",
            e.wall, r.mem.get(d.spin()), front, side, e.inward,e.tangent);
        assert_eq!(r.mem[d.equip_colors(0)] >> 6,e.subtype,"{name} wall {} native subtype",e.wall);
        result.push((e,d));
    }
    result
}

#[test]
fn upper_lower_all_131_potential_door_orientations_after_native_tick() {
    let mut r = TestRoom::new();
    let mut counts = [0usize;2];
    let mut unready = 0;
    for (names, area) in [(&UPPER[..],4u8),(&LOWER[..],5u8)] {
        for &name in names {
            authored_room(&mut r,name,area,0);
            let expected = expected_gates(&r,name);
            // Count but do not require the initial spawn-matrix discrepancy;
            // a future engine fix could initialize those matrices earlier.
            for d in doors(&r) {
                let p = r.place(d);
                let e = expected.iter().find(|e| (p[0]-e.position[0]).hypot(p[1]-e.position[1])<0.15).unwrap();
                let front = r.mem.get(d.front());
                if front[0]*e.inward[0]+front[1]*e.inward[1] < 0.999 { unready+=1; }
            }
            r.run(1);
            let gates = checked_orientations(&r,name,&expected);
            counts[(area-4) as usize]+=gates.len();
            for (e,d) in gates {
                let front = r.mem.get(d.front());
                println!("{name},wall={},subtype={},spin={},front={:.4}/{:.4},expected={:.4}/{:.4}",
                    e.wall,e.subtype,r.mem.get(d.spin()),front[0],front[1],e.inward[0],e.inward[1]);
            }
        }
    }
    assert_eq!(counts,[78,53]);
    println!("43 maps, {} potential gates, {unready} default spawn directions before update; corrected after native tick",counts.iter().sum::<usize>());
}

#[test]
#[ignore = "explicit 131 native doors x two angles; debug CPU, no benchmark"]
fn upper_lower_all_door_closeup_capture() {
    use crate::graphics::{camera::Camera,gl};
    assert!(cfg!(debug_assertions), "debug only; no visible game window");
    let output = std::path::Path::new("target/upper-lower-door-audit");
    std::fs::create_dir_all(output).unwrap();
    let input = output.join("inputs.txt");
    std::fs::write(&input,"seed 5
999999 end
").unwrap();
    crate::playtest::start(input.to_str().unwrap(),output.join("frames.txt").to_str().unwrap()).unwrap();
    let mut r = TestRoom::new();
    assert!(r.display_setup((640,420),false));
    r.display_load_all_textures();
    for i in 0..32 {
        let wave = r.file(&format!("MPWAWA{i:02}"),SDF_FILE_IS_RGB);
        let shimmer = r.file(&format!("MPSHIM{i:02}"),SDF_FILE_IS_RGB);
        r.water.texture_water[i]=r.mem.u32(wave+2);
        r.water.texture_shimmer[i]=r.mem.u32(shimmer+2);
    }
    r.display.line_mode=3;
    r.display.volumetric_shadows_on=false;
    let mut rows=String::from("map,wall,subtype,spin,front_x,front_y,wall_x,wall_y,angle,file
");
    for (names,area) in [(&UPPER[..],4u8),(&LOWER[..],5u8)] {
        for &name in names {
            authored_room(&mut r,name,area,0);
            r.run(1);
            let expected=expected_gates(&r,name);
            let list=checked_orientations(&r,name,&expected);
            r.character_bone_frame_all();
            for (e,d) in list {
                let p=r.place(d); let z=r.mem.get(d.z()); let spin=r.mem.get(d.spin());
                let front=r.mem.get(d.front());
                // Camera.place uses [sin(yaw),cos(yaw)]; identical front and
                // 45-degree inward-oblique views to the approved Abyss D44.
                let normal=16384u16.wrapping_sub(spin);
                for (angle,yaw) in [("front",normal),("oblique",normal.wrapping_add(8192))] {
                    let stem=format!("{name}-wall{:02}-type{}-{angle}.bmp",e.wall,e.subtype);
                    gl::skip(false);
                    r.mem.slice_mut(COLOR_TEMP,3).copy_from_slice(&[60,57,65]);
                    display_zbuffer_write_on();r.display_clear_buffers();
                    r.display_look_from(&Camera{turn:[yaw,4300],turn_add:[0;2],distance:27.,wanted_distance:27.,target:[p[0],p[1],z+7.]});
                    display_texture_off();display_blend_off();display_shade_off();display_zbuffer_on();display_cull_on();
                    r.draw_world();
                    gl::show::<()>(|_,_|Ok(())).unwrap();
                    crate::playtest::drawing::save_picture(output.join(&stem).to_str().unwrap()).unwrap();
                    gl::skip(true);
                    rows.push_str(&format!("{name},{},{},{spin},{},{},{},{},{angle},{stem}
",
                        e.wall,e.subtype,front[0],front[1],e.inward[0],e.inward[1]));
                }
            }
        }
    }
    assert_eq!(rows.lines().count(),263);
    std::fs::write(output.join("door-orientation.csv"),rows).unwrap();
}
