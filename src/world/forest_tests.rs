// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Tests of the Forest with its scripts, in a complete map.

use super::test_room::TestRoom;
use crate::prelude::*;

const AREA_FOREST: i32 = 11;

pub(super) fn neighbors(room: &TestRoom, number: i32) -> Vec<i32> {
    let data = MAP_ROOM_DATA + number as u32 * 40;
    let next = (0..5).map(|door| room.mem.u16(data + 14 + door * 2) as i32);
    next.filter(|other| *other < room.map.num_map_room as i32).collect()
}

fn nearest_door(room: &TestRoom, [x, y]: [f32; 2]) -> Character {
    let script = room.file("CDOOR", SDF_FILE_IS_RUN);
    let all = (0..MAX_CHARACTER as u32).map(Character::nth);
    let doors =
        all.filter(|ch| room.is_alive(*ch) && room.object.main_character_script_start[ch.number() as usize] == script);
    let distance = |ch: &Character| (room.place(*ch)[X] - x).hypot(room.place(*ch)[Y] - y);
    doors.min_by(|a, b| distance(a).total_cmp(&distance(b))).unwrap()
}

/// A new map, with a player.
pub(super) fn new_map() -> (TestRoom, Character) {
    let mut room = TestRoom::new();
    room.call("MAPGEN.SETUP", &[]);
    let player = room.spawn_player([0.0, 0.0], 0);
    (room, player)
}

pub(super) fn forest_rooms(room: &mut TestRoom) -> Vec<i32> {
    let all = 0..room.map.num_map_room as i32;
    all.filter(|number| room.map_get(*number, MAP_ROOM_AREA) == Some(AREA_FOREST)).collect()
}

/// So that nobody attacks the player.
fn remove_monsters(room: &mut TestRoom) {
    for ch in (0..MAX_CHARACTER as u32).map(Character::nth) {
        if room.is_alive(ch) && room.mem[ch.team()] == TEAM_MONSTER {
            room.object.main_character_on[ch.number() as usize] = 0;
        }
    }
}

/// Comes from each room into the ones next to it, and walks back through the same gate.
#[test]
fn every_gate_can_be_used() {
    let (mut room, player) = new_map();
    // The gates behind the bosses open after their defeat
    room.map.forest_quest.set_stage(3, 2);
    room.map.forest_quest.set_stage(4, 2);
    let rooms = forest_rooms(&mut room);
    assert_eq!(rooms.len(), 18);
    for number in rooms {
        for from in neighbors(&room, number) {
            let gate = format!("from room {from} to {number}");
            room.call("MAPGEN.SETCURRENTROOM", &[from]);
            room.call("CDOOR.CHANGEROOM", &[number, 0]);
            remove_monsters(&mut room);
            let start = room.place(player);
            let floor = |room: &TestRoom, [x, y]: [f32; 2]| room.room_heightmap_height(room.common.roombuffer, x, y);
            assert!((room.mem.get(player.z()) - floor(&room, start)).abs() < 1.0, "{gate}: not on the ground");
            // Doors ignore them for a second, and nothing pushes them back
            room.run(70);
            let [x, y] = room.place(player);
            assert!((x - start[X]).hypot(y - start[Y]) < 1.0, "{gate}: doesn't stay there");
            assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(number), "{gate}");

            // Out again, like a player who aims at the gate
            let gate_at = nearest_door(&room, [x, y]);
            let spin = room.mem.get(player.spin());
            room.mem.set(player.spin(), spin.wrapping_add(32768));
            for _ in 0..200 {
                let [x, y] = room.place(player);
                let out = [-room.mem.get(gate_at.front_x()), -room.mem.get(gate_at.front_y())];
                let behind = [0, 1].map(|axis| room.place(gate_at)[axis] + out[axis] * 8.0);
                let way = [behind[X] - x, behind[Y] - y];
                room.point(way.map(|i| i / way[X].hypot(way[Y])));
                room.play(1);
                if room.map_get(0, MAP_ROOM_CURRENT) != Some(number) {
                    break;
                }
            }
            room.point([0.0; 2]);
            assert_eq!(
                room.map_get(0, MAP_ROOM_CURRENT),
                Some(from),
                "{gate}: no way back, at {:?}",
                room.place(player)
            );
        }
    }
}

/// Approach each actual non-city Forest graph opening from both lateral lanes,
/// not by steering back to its center. This exercises heightmap + trigger +
/// CDOOR script + destination, rather than just checking the artwork.
#[test]
fn forest_live_apertures_pass_both_lateral_lanes() {
    let (mut room,player)=new_map();
    room.map.forest_quest.set_stage(3,2);
    room.map.forest_quest.set_stage(4,2);
    let rooms=forest_rooms(&mut room);
    let city=room.file("ELFTWN0",SDF_FILE_IS_SRF);
    for number in rooms {
        if room.map_get(number,MAP_ROOM_SRF)==Some(city as i32){continue;}
        for from in neighbors(&room,number) {
            for sign in [-1.0f32,1.0] {
                room.call("MAPGEN.SETCURRENTROOM",&[from]);
                room.call("CDOOR.CHANGEROOM",&[number,0]);
                remove_monsters(&mut room);
                room.run(70);
                assert_eq!(room.map_get(0,MAP_ROOM_CURRENT),Some(number));
                let gate=nearest_door(&room,room.place(player));
                let [gx,gy]=room.place(gate);
                let front=[room.mem.get(gate.front_x()),room.mem.get(gate.front_y())];
                let side=[-front[Y],front[X]];
                let offset=sign*(5.25-room.mem.get(player.box_size())).clamp(2.5,4.1);
                let start=[gx+front[X]*5.0+side[X]*offset,gy+front[Y]*5.0+side[Y]*offset];
                let z=room.room_heightmap_height(room.common.roombuffer,start[X],start[Y]);
                assert!((z-room.mem.get(gate.z())).abs()<3.0,"{number}->{from}: side approach floor {z}");
                room.mem.set_floats(player.ptr(),&[start[X],start[Y],z,start[X],start[Y]]);
                room.mem.set(player.floor_z(),z);
                room.mem.set_floats(player.velocity_x().ptr(),&[0.;3]);
                let spin=room.mem.get(gate.spin()).wrapping_add(32768);
                room.mem.set(player.spin(),spin);
                // Keep exact movement criteria; only collect enough native
                // evidence to distinguish a wall/prop push from steering.
                let mut trace=Vec::new();
                let radius=room.mem.get(player.box_size());
                let srf_ptr=room.map_get(number,MAP_ROOM_SRF).unwrap() as Ptr;
                let srf_number=room.forest_room_number(srf_ptr);
                let describe=|room:&TestRoom| {
                    let mut samples=String::new();
                    use std::fmt::Write;
                    let _=writeln!(&mut samples,"room={number} srf-number={:?} gate={:?} front={front:?} radius={radius} start={start:?}",srf_number,[gx,gy]);
                    for depth in [5.0f32,4.0,3.0,2.0,1.0,0.0,-1.0,-2.0] {
                        let heights=[-radius, -0.5,0.0,0.5,radius].map(|s|{
                            let p=[gx+front[X]*depth+side[X]*(offset+s),gy+front[Y]*depth+side[Y]*(offset+s)];
                            room.room_heightmap_height(room.common.roombuffer,p[X],p[Y])
                        });
                        let _=writeln!(&mut samples,"depth {depth}: [inner-to-outer] {heights:?}");
                    }
                    for ch in (0..MAX_CHARACTER as u32).map(Character::nth) {
                        if !room.is_alive(ch)||ch==player||ch==gate{continue;}
                        let p=room.place(ch);
                        if (p[X]-gx).hypot(p[Y]-gy)<12.0 {
                            let _=writeln!(&mut samples,"near entity {} p={p:?} radius={} team={} flags={:#x} more={:#x} script={:#x}",ch.number(),room.mem.get(ch.box_size()),room.mem[ch.team()],room.mem.get(ch.flags()),room.mem[ch.more_flags()],room.object.main_character_script_start[ch.number() as usize]);
                        }
                    }
                    samples
                };
                for frame in 0..200 {
                    room.point([-front[X],-front[Y]]);
                    room.play(1);
                    if room.map_get(0,MAP_ROOM_CURRENT)!=Some(number){break;}
                    let [x,y]=room.place(player);
                    let lateral=(x-gx)*side[X]+(y-gy)*side[Y];
                    let depth=(x-gx)*front[X]+(y-gy)*front[Y];
                    trace.push(format!("frame={frame} lateral={lateral:.3} depth={depth:.3} xyz={:?} vel={:?} floor={:.3} goto={:?} front={:?} gate-action={} gate-z={:.3}",room.mem.get(player.position()),room.mem.get(player.velocity()),room.mem.get(player.floor_z()),[room.mem.get(player.goto_x()),room.mem.get(player.goto_y())],[room.mem.get(player.front_x()),room.mem.get(player.front_y())],room.mem[gate.default_action()],room.mem.get(gate.z())));
                    assert!((lateral-offset).abs()<1.5,"{number}->{from}: left the lateral lane, lateral={lateral}, wanted={offset}\n{}\n{}",describe(&room),trace.join("\n"));
                }
                if room.map_get(0,MAP_ROOM_CURRENT)!=Some(from){
                    panic!("{number}->{from}: failed passage\n{}\n{}",describe(&room),trace.join("\n"));
                }
                room.point([0.;2]);
                assert_eq!(room.map_get(0,MAP_ROOM_CURRENT),Some(from),
                    "{number}->{from}: black aperture side {offset} stuck at {:?}",room.place(player));
            }
        }
    }
}

/// Native geometry contract: only the four rock components around the real
/// cave exit are narrowed, and the same assembled vertices drive drawing
/// and the heightmap. An unconnected exit retains its original solid art.
#[test]
fn forest_cave_exit_jambs_clear_the_entire_black_aperture() {
    let mut room=TestRoom::new();
    let srf=room.file("JUNGCAV0",SDF_FILE_IS_SRF);
    // Native room assembly parses WALLSET0.DDD, never the rendered RDY model.
    let walls=room.file("WALLSET0",SDF_FILE_IS_DDD);
    room.map_clear();
    assert!(room.map_add_room(srf,0.0,0.0,0,0,0,3,MAP_ROOM_FLAG_OUTSIDE,0,11,65535,0));
    room.mem.fill(MAP_ROOM_DATA+24,255,5);
    room.map_enter_room(srf,walls,0);
    let vertex=|room:&TestRoom,id:u32| {
        let buf=room.common.roombuffer;
        room.mem.floats::<3>(buf+room.mem.u32(buf+SRF_VERTEX_OFFSET)+2+id*26)
    };
    let original:Vec<_>=(0..18662).map(|i|vertex(&room,i)).collect();
    room.mem[MAP_ROOM_DATA+24]=31;
    room.map_enter_room(srf,walls,0);
    for i in 0..18662u32 {
        let before=original[i as usize];
        let after=vertex(&room,i);
        if matches!(i,13099..=13142|13157..=13200) {
            assert!((after[X].abs())>=6.15-0.002,"jamb vertex {i}: {:?}",after);
            assert_eq!(after[Y],before[Y],"jamb depth");
            assert_eq!(after[Z],before[Z],"jamb height");
            assert!(after[X].abs()+0.002>=before[X].abs());
        } else {
            assert_eq!(after,before,"unrelated cave vertex {i}");
        }
    }
    assert!((vertex(&room,13168)[X]+6.15).abs()<0.002);
    assert!((vertex(&room,13101)[X]-6.15).abs()<0.002);
    for lateral in [-4.95f32,-4.1,0.0,4.1,4.95] {
        for depth in [5.0f32,4.0,3.0,2.0,1.0,0.0] {
            let h=room.room_heightmap_height(room.common.roombuffer,lateral,31.9-depth);
            assert!((h-0.2).abs()<0.5,"cave passage {lateral} depth {depth} blocked by {h}");
        }
    }
}

fn base_model(room: &TestRoom, ch: Character) -> Ptr {
    room.model_slot_get_ptr(ch.base_model().ptr())
}

pub(super) fn damage(room: &mut TestRoom, target: Character) {
    room.damage_character(target.number(), 0, 32000, 0, TEAM_GOOD);
}

#[test]
fn its_containers_look_different_until_they_are_gone() {
    let mut room = TestRoom::new();
    let looks = [
        ("CELBARR", "ELBARREL", "ELBARBK"),
        ("CELURN", "ELURN", "ELURNBK"),
        ("CELCRATE", "ELCRATE", "ELCRATBK"),
        ("CELCLAY", "ELCLAY", "ELCLAYBK"),
        ("CELCHEST", "ELCHBASE", "ELCHSTBK"),
    ];
    for (script, whole, broken) in looks {
        // Without a trap
        let ch = room.spawn(script, [0.0, 0.0], TEAM_NEUTRAL, 64);
        assert_eq!(base_model(&room, ch), room.file(whole, SDF_FILE_IS_RDY), "{script}");
        room.run(30);
        damage(&mut room, ch);
        assert_eq!(base_model(&room, ch), room.file(broken, SDF_FILE_IS_RDY), "{script}");
        room.run(400);
        assert!(!room.is_alive(ch), "{script} fades away");
    }
}

#[test]
fn its_city_has_shops_at_the_doors() {
    let (mut room, player) = new_map();
    let window = room.open_status(player);
    room.call("MAPGEN.SETUP", &[]);
    let rooms = forest_rooms(&mut room);
    let city = rooms.into_iter().find(|number| {
        let srf = room.map_get(*number, MAP_ROOM_SRF).unwrap() as Ptr;
        room.forest_room_number(srf) == Some(0)
    });
    let city = city.unwrap();
    room.call("MAPGEN.SETCURRENTROOM", &[neighbors(&room, city)[0]]);

    // Players come back to life in the middle of it
    room.call("CDOOR.CHANGEROOM", &[city, 1]);
    let floor = room.room_heightmap_height(room.common.roombuffer, 0.0, 0.0);
    assert_eq!(room.place(player), [0.0; 2]);
    assert!((room.mem.get(player.z()) - floor).abs() < 0.1);

    let shops = room.particles("PSHOP");
    assert_eq!(shops.len(), 4);
    room.run(10);
    let first_item = |room: &TestRoom| room.mem.item(window.shop_item(0));
    assert_eq!(first_item(&room), 0, "nobody is at a door");
    let mut goods = vec![];
    for shop in shops {
        let [x, y, z] = [shop.x(), shop.y(), shop.z()].map(|place| room.mem.get(place));
        room.mem.set_floats(player.ptr(), &[x + 1.0, y, z]);
        room.run(10);
        assert_eq!(room.mem.get(player.z()).max(z + 1.65), z + 1.65, "not on a roof");
        let kind = room.mem[shop.misc(7)];
        let items = (0..6).map(|i| room.mem.item(window.shop_item(i))).collect::<Vec<_>>();
        match kind {
            0 => assert_eq!(items, [34, 35, 36, 37, 124, 10]),
            1 => {
                assert_eq!(items, [1560, 1588, 1584, 1592, 1548, 10]);
                assert_eq!(room.call("PSHOP.FORESTWEAPONSHELF", &[window.ptr() as i32]), 1);
                assert_eq!((0..6).map(|i| room.mem.item(window.shop_item(i))).collect::<Vec<_>>(), [1552, 1568, 1576, 0, 0, 0]);
                assert_eq!(room.call("PSHOP.FORESTWEAPONSHELF", &[window.ptr() as i32]), 1);
                assert_eq!((0..6).map(|i| room.mem.item(window.shop_item(i))).collect::<Vec<_>>(), items);
            }
            2 => {
                use crate::script::system::{SYS_ITEMREGISTRYPRICE,SYS_ITEMREGISTRYSTR};
                assert_eq!(items, [1536, 1540, 1544, 68, 88, 108]);
                // Native real door, six occupied shop slots, original registry.
                // Forest pieces cost 150; preceding Castle chain set costs 100.
                for (i,item) in items.iter().copied().enumerate() {
                    assert_eq!(room.item_registry_get(SYS_ITEMREGISTRYPRICE,item as i32),if i<3 {150} else {100});
                    assert_eq!(room.item_registry_get(SYS_ITEMREGISTRYSTR,item as i32),15);
                }
            },
            3 => {
                assert_eq!(items, [232, 233, 235, 352, 353, 354]);
                let previous_class = room.mem[player.class()];
                for class in [1, 2, 5, 8] {
                    room.mem[player.class()] = class;
                    for item in [352, 353, 354] {
                        assert_eq!(room.call_for(player, "CLASSES.CANCARRY", &[player.ptr() as i32, item]), 0);
                        assert_eq!(room.call_for(player, "CLASSES.CANUSE", &[player.ptr() as i32, item]), 0);
                        assert_eq!(room.call_for(player, "ARCANE.ISPAGE", &[player.ptr() as i32, item]), 0);
                    }
                    room.mem.set(window.stat(5), 0);
                    room.call_as(window.ptr(), "PSHOP.SETUPSHOPINVENTORY", &[window.ptr() as i32, 3]);
                    assert_eq!((0..6).map(|i| room.mem.item(window.shop_item(i))).collect::<Vec<_>>(), [232, 236, 237, 239, 233, 235]);
                }
                room.mem[player.class()] = previous_class;
                room.mem.set(window.stat(5), 0);
                room.call_as(window.ptr(), "PSHOP.SETUPSHOPINVENTORY", &[window.ptr() as i32, 3]);
            },
            _ => panic!("Unexpected Forest shop {kind}"),
        }
        goods.push(first_item(&room));
        // The window closes the shop when they leave
        room.mem.set_floats(player.ptr(), &[0.0, 0.0, floor]);
        room.call_as(window.ptr(), "WSTATUS.REFRESH", &[]);
        room.run(10);
    }
    goods.sort();
    goods.dedup();
    assert_eq!(goods.len(), 4, "{goods:?}");
}

/// Benchmark all four cities at the same renderer resolution, camera, and
/// real campaign entry. This is uncapped render throughput, not simulation FPS.
#[test]
#[ignore = "explicit local city renderer benchmark"]
fn city_renderer_benchmark_all_four() {
    use crate::graphics::{camera::Camera, gl};
    use std::{path::Path, time::Instant};
    let mut room = TestRoom::new();
    let battle = std::env::var_os("CITY_BATTLE_BENCH").is_some();
    let (width, height): (u16, u16) = std::env::var("CITY_TEST_RESOLUTION")
        .ok()
        .and_then(|size| {
            let (width, height) = size.split_once('x')?;
            Some((width.parse().ok()?, height.parse().ok()?))
        })
        .unwrap_or((1920, 1080));
    assert!((640..=3840).contains(&width) && (360..=2160).contains(&height));
    let name = if battle { "city-battle-benchmark" } else { "city-native-benchmark" };
    let folder = if (width, height) == (1920, 1080) {
        format!("target/{name}")
    } else {
        format!("target/{name}-{width}x{height}")
    };
    let output = Path::new(&folder);
    std::fs::create_dir_all(output).unwrap();
    let inputs = output.join("inputs.txt");
    let frames = output.join("frames.txt");
    std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
    crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    assert!(crate::playtest::active());
    assert!(room.display_setup((width, height), false));
    room.display_load_all_textures();
    for index in 0..32 {
        let wave = room.file(&format!("MPWAWA{index:02}"), SDF_FILE_IS_RGB);
        let shimmer = room.file(&format!("MPSHIM{index:02}"), SDF_FILE_IS_RGB);
        room.water.texture_water[index] = room.mem.u32(wave + 2);
        room.water.texture_shimmer[index] = room.mem.u32(shimmer + 2);
    }
    crate::playtest::stop_recording_for_benchmark();
    room.display.line_mode = 3;
    room.display.volumetric_shadows_on = true;
    room.call("MAPGEN.SETUP", &[]);
    let player = room.spawn_player([0.0, 0.0], 0);
    let mut csv = String::from("room,median_ms,slowest_ms,render_fps,simulation_ms,submit_ms,raster_ms\n");
    for name in ["TOWN000", "CAVESTN0", "MINESTN0", "ELFTWN0"] {
        let srf = room.file(name, SDF_FILE_IS_SRF);
        let city = (0..room.map.num_map_room as i32)
            .find(|number| room.map_get(*number, MAP_ROOM_SRF) == Some(srf as i32))
            .unwrap_or_else(|| panic!("{name} absent in seed 5"));
        let from = neighbors(&room, city)[0];
        room.call("MAPGEN.SETCURRENTROOM", &[from]);
        room.call("CDOOR.CHANGEROOM", &[city, 0]);
        assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(city));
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
        centers.extend((-10..=10).flat_map(|i| (-10..=10).map(move |j| [i as f32 * 4.0, j as f32 * 4.0])));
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
        if battle {
            assert!(!positions.is_empty(), "{name} has no valid combat spawn");
            if std::env::var_os("CITY_REQUIRE_12_MONSTERS").is_some() {
                assert_eq!(positions.len(), 12);
            }
            for (i, [sx, sy]) in positions.into_iter().enumerate() {
                let foe = room.spawn(if i % 3 == 0 { "CWUFF" } else { "CPORC" }, [sx, sy], TEAM_MONSTER, 0);
                let floor = room.room_heightmap_height(room.common.roombuffer, sx, sy);
                room.mem.set(foe.z(), floor);
                room.mem.set(foe.floor_z(), floor);
            }
            room.run(12);
        }
        room.character_bone_frame_all();
        let mut times = Vec::new();
        let mut sim_times = Vec::new();
        let mut submit_times = Vec::new();
        let mut raster_times = Vec::new();
        let (samples, warmup) = if battle { (48u16, 8u16) } else { (24u16, 4u16) };
        for i in 0..samples {
            gl::skip(false);
            let started = Instant::now();
            if battle {
                room.run(1);
            }
            let updated = Instant::now();
            room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[44, 65, 34]);
            display_zbuffer_write_on();
            room.display_clear_buffers();
            let camera = Camera {
                turn: [i.wrapping_mul(2730).wrapping_add(30000), 8000],
                turn_add: [0; 2],
                distance: 35.0,
                wanted_distance: 35.0,
                target: [x, y, z + 2.0],
            };
            room.display_look_from(&camera);
            display_texture_off();
            display_blend_off();
            display_shade_off();
            display_zbuffer_on();
            display_cull_on();
            room.draw_world();
            let submitted = Instant::now();
            gl::show::<()>(|_, _| Ok(())).unwrap();
            if i >= warmup {
                let finish = Instant::now();
                times.push(finish.duration_since(started).as_secs_f64() * 1000.0);
                sim_times.push(updated.duration_since(started).as_secs_f64() * 1000.0);
                submit_times.push(submitted.duration_since(updated).as_secs_f64() * 1000.0);
                raster_times.push(finish.duration_since(submitted).as_secs_f64() * 1000.0);
            }
        }
        times.sort_by(f64::total_cmp);
        let middle = times.len() / 2;
        let median = (times[middle - 1] + times[middle]) * 0.5;
        let slow = *times.last().unwrap();
        let phase_median = |samples: &mut Vec<f64>| {
            samples.sort_by(f64::total_cmp);
            let i = samples.len() / 2;
            (samples[i - 1] + samples[i]) * 0.5
        };
        let sim = phase_median(&mut sim_times);
        let submit = phase_median(&mut submit_times);
        let raster = phase_median(&mut raster_times);
        println!("  simulation {sim:.2}ms; submit {submit:.2}ms; raster {raster:.2}ms");
        println!("{name}, {median:.2}ms, {slow:.2}ms, {:.1} render FPS", 1000.0 / median);
        csv.push_str(&format!(
            "{name},{median:.3},{slow:.3},{:.2},{sim:.3},{submit:.3},{raster:.3}\n",
            1000.0 / median
        ));
        crate::playtest::drawing::save_picture(output.join(format!("{name}.bmp")).to_str().unwrap()).unwrap();
    }
    std::fs::write(output.join("all-four.csv"), csv).unwrap();
}

/// The bridge's stone lintel must not become an eight-foot invisible step.
/// Check all the way from the city side, not only the spawn beside the gate.
#[test]
fn city_gate_is_walkable_from_the_bridge() {
    let mut room = TestRoom::new();
    let srf = room.file("ELFTWN0", SDF_FILE_IS_SRF);
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    room.map_enter_room(srf, walls, -1);
    for y in -51..=-36 {
        let height = room.room_heightmap_height(room.common.roombuffer, -6.0, y as f32);
        assert!(height > -0.5 && height < 1.0, "bridge approach at y={y}: floor {height}");
    }
}

/// The real authored bridge decks (not decorative DDD bridges) must connect
/// their two banks in both directions, including the usable lateral lanes.
#[test]
fn forest_authored_bridges_connect_both_banks() {
    let mut room = TestRoom::new();
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    // Exact source MPFWOOD bridge deck widths, rather than an invented lane boundary.
    for (name, left, right, center, half_width) in [
        ("JUNGLE02", -14.0f32, 14.0f32, 0.0f32, 4.30078125f32),
        ("JUNGLE04", -13.0, 13.0, 0.0, 4.3984375),
        ("JUNGLE05", -10.0, 9.5, 0.0, 3.69921875),
        ("JUNGLE11", -13.0, 13.0, -8.0, 4.19921875),
        ("JUNGLE11", 3.0, 22.0, 14.0, 4.1015625),
    ] {
        let srf = room.file(name, SDF_FILE_IS_SRF);
        for offset in [-1.5f32, 0.0, 1.5] {
            for direction in [-1.0f32, 1.0] {
                room.obj_setup();
                room.map_enter_room(srf, walls, -1);
                room.obj_setup();
                let y = center + offset;
                let start = if direction > 0.0 { left - 2.0 } else { right + 2.0 };
                let end = if direction > 0.0 { right + 2.0 } else { left - 2.0 };
                let height = |r: &TestRoom, x: f32| r.room_heightmap_height(r.common.roombuffer, x, y);
                let native_profile: Vec<_> = (0..=40).map(|i| {
                    let x = start + (end - start) * i as f32 / 40.0;
                    height(&room, x)
                }).collect();
                println!("{name} y={y} direction={direction}: native floor {native_profile:?}");
                let z = height(&room, start);
                assert!(z.abs() < 10.0 && z > room.room.room_water_level, "{name}: unsafe bridge bank {z}");
                let player = room.spawn_player([start, y], 0);
                room.mem.set_floats(player.ptr(), &[start, y, z, start, y]);
                room.mem.set(player.floor_z(), z);
                room.mem.set_floats(player.velocity_x().ptr(), &[0.; 3]);
                let mut trace = Vec::new();
                let mut deck_samples=0;
                let radius=room.mem.get(player.box_size());
                for frame in 0..480 {
                    // Keep aiming toward the selected lateral lane, as an actual player would.
                    let lateral=(y-room.place(player)[Y]).clamp(-0.65,0.65);
                    room.point([direction,lateral]);
                    room.play(1);
                    let [x, actual_y] = room.place(player);
                    if frame % 30 == 0 { trace.push((frame, x, actual_y, room.mem.get(player.z()))); }
                    let floor=room.room_heightmap_height(room.common.roombuffer,x,actual_y);
                    assert!(floor>room.room.room_water_level,"{name} y={y}: unsupported terrain at {x},{actual_y}, floor={floor}; {trace:?}");
                    // On the banks x may be beyond the deck: initial turning can shift
                    // laterally there without leaving the bridge itself. Only evaluate
                    // the actual deck span; the native hull must retain physical support.
                    if x>=left && x<=right {
                        deck_samples+=1;
                        assert!((actual_y-center).abs()<half_width,"{name} y={y}: center left authored deck at {x},{actual_y}, radius={radius}, half-width={half_width}; {trace:?}");
                        assert!((room.mem.get(player.z())-floor).abs()<1.25,"{name}: unsupported player on bridge at {x},{actual_y}; {trace:?}");
                    }
                    assert!(room.mem.get(player.z())>room.room.room_water_level,"{name} y={y}: fell during crossing at {x},{actual_y}; {trace:?}");
                    assert!(room.is_alive(player), "{name} y={y}: player lost at {x},{actual_y}");
                    if (x - end) * direction >= -0.2 { break; }
                }
                room.point([0.0; 2]);
                let [x, actual_y] = room.place(player);
                assert!((x-end)*direction >= -0.2, "{name} y={y} dir={direction}: bridge blocked at {x},{actual_y}; {trace:?}");
                assert!(deck_samples>0,"{name}: never traversed authored bridge");
                assert!(room.room_heightmap_height(room.common.roombuffer,x,actual_y)>room.room.room_water_level,"{name}: unsafe destination bank; {trace:?}");
                assert!(room.mem.get(player.z()) > room.room.room_water_level, "{name}: fell into river; {trace:?}");
            }
        }
    }
}


#[test]
fn jungle02_live_bridge_trees_keep_floor_and_centipede_route() {
    use crate::world::room::RoomPlace;
    let (mut room,player)=new_map();
    let srf=room.file("JUNGLE02",SDF_FILE_IS_SRF) as i32;
    let number=forest_rooms(&mut room).into_iter().find(|&n|room.map_get(n,MAP_ROOM_SRF)==Some(srf)).expect("JUNGLE02 in actual graph");
    let from=neighbors(&room,number)[0];
    room.call("MAPGEN.SETCURRENTROOM",&[from]);
    room.call("CDOOR.CHANGEROOM",&[number,0]);
    remove_monsters(&mut room);
    assert_eq!(room.map_get(0,MAP_ROOM_CURRENT),Some(number));
    let rotation=room.map_get(number,MAP_ROOM_ROTATION).unwrap() as u16;
    let transform=RoomPlace::new([0.;3],rotation);
    let inverse=RoomPlace::new([0.;3],rotation.wrapping_neg());
    let point=|x,y|transform.turn([x,y]);
    let floor=|r:&TestRoom,x,y| {let p=point(x,y);r.room_heightmap_height(r.common.roombuffer,p[0],p[1])};
    assert_eq!(room.room.room_water_type,WATER_TYPE_WATER);
    assert!((room.room.room_water_level+1.37255).abs()<0.02);
    for [x,y] in [[-14.,-8.],[-11.,6.],[-13.,3.],[-13.,-3.]] {
        let z=floor(&room,x,y);
        assert!((-2.0..3.0).contains(&z),"real underside of former high canopy {x},{y}: {z}");
    }
    let old=point(-12.269531,-7.765625);
    let new=point(-20.,-13.);
    let pillars:Vec<_>=room.room.forest.as_ref().unwrap().pillars().collect();
    assert!(pillars.iter().any(|(p,r)|(p[0]-new[0]).hypot(p[1]-new[1])<0.02 && *r>2.5));
    assert!(!pillars.iter().any(|(p,_)|(p[0]-old[0]).hypot(p[1]-old[1])<0.1));
    let put=|r:&mut TestRoom,ch:Character,x,y| {
        let p=point(x,y);let z=floor(r,x,y);
        r.mem.set_floats(ch.ptr(),&[p[0],p[1],z,p[0],p[1]]);
        r.mem.set(ch.floor_z(),z);
        r.mem.set(ch.velocity(),[0.;3]);
    };
    for side in [-1.0f32,1.0] {
        for lane in [-2.5f32,0.,2.5] {
            let start=-18.*side;let destination=18.*side;
            put(&mut room,player,start,lane);
            for _ in 0..420 {
                let pos=inverse.turn(room.place(player));
                if (pos[0]-destination)*side>=-0.5 {break;}
                room.point(transform.turn([side,(lane-pos[1]).clamp(-0.65,0.65)]));
                room.play(1);
                assert!(room.mem.get(player.z())>room.room.room_water_level,"bridge fell at {pos:?}");
            }
            room.point([0.;2]);
            let pos=inverse.turn(room.place(player));
            assert!((pos[0]-destination)*side>=-0.5,"real bridge lane {lane} dir {side} blocked at {pos:?}");
        }
        // Actual monster type and west-bank source marker. Let its real
        // CFOREST AI acquire the local hero and navigate the entire bridge.
        put(&mut room,player,20.*side,0.);
        let start=if side>0. {[-18.75,-6.25]}else{[18.,0.]};
        let foe=room.spawn("CJPCENT",point(start[0],start[1]),TEAM_MONSTER,0);
        put(&mut room,foe,start[0],start[1]);
        let mut passed=false;
        let mut acquired=false;
        let mut trace=Vec::new();
        for tick in 0..480 {
            room.run(1);
            let pos=inverse.turn(room.place(foe));
            acquired|=room.mem.get(foe.target())==player.number();
            if tick%30==0 {trace.push((tick,pos,room.mem.get(foe.z()),room.mem.get(foe.target()),inverse.turn(room.mem.get(foe.goto()))));}
            assert!(room.is_alive(foe),"real centipede fell {trace:?}");
            assert!(room.mem.get(foe.z())>room.room.room_water_level,"centipede voluntarily entered river {trace:?}");
            if tick>90 {assert!(acquired,"opposite-bank threat never acquired {trace:?}");}
            if pos[0]*side>14.0 {passed=true;break;}
        }
        assert!(passed,"centipede cannot navigate through both bridge banks dir {side}: {trace:?}");
        room.object.main_character_on[foe.number() as usize]=0;
    }
}
