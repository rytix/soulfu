// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Tests for the redesigned Gnome town.

use super::test_room::TestRoom;
use crate::prelude::*;

#[test]
fn gnome_city_native_shops_residents_and_karts() {
    let mut room = TestRoom::new();
    let player = room.spawn_player([0.0, 0.0], 0);
    let window = room.open_status(player);
    room.call("MAPGEN.SETUP", &[]);
    let city_file = room.file("CAVESTN0", SDF_FILE_IS_SRF);
    let city =
        (0..room.map.num_map_room as i32).find(|n| room.map_get(*n, MAP_ROOM_SRF) == Some(city_file as i32)).unwrap();
    let neighbors = super::forest_tests::neighbors(&room, city);
    assert!(!neighbors.is_empty());
    room.call("MAPGEN.SETCURRENTROOM", &[city]);
    let all = |room: &TestRoom, name: &str| {
        let script = room.file(name, SDF_FILE_IS_RUN);
        (0..MAX_CHARACTER as u32)
            .map(Character::nth)
            .filter(|ch| room.is_alive(*ch) && room.object.main_character_script_start[ch.number() as usize] == script)
            .collect::<Vec<_>>()
    };
    let workers = all(&room, "CGNWORK");
    let armor = all(&room, "CGNARMR");
    let karts = all(&room, "CKART");
    assert_eq!(workers.len(), 11);
    assert_eq!(armor.len(), 1);
    assert_eq!(karts.len(), 4);
    assert_eq!(room.particles("PGNVENT").len(), 11);
    assert_eq!(room.particles("PRACE").len(), 1);
    assert_eq!(room.particles("PSHOP").len(), 4);
    for worker in &workers {
        room.think(*worker);
    }
    let plump = room.file("GNPLUMP", SDF_FILE_IS_RDY);
    let stocky = workers.iter().filter(|ch| room.model_slot_get_ptr(ch.base_model().ptr()) == plump).count();
    assert_eq!(stocky, 2);
    let mut looks = workers.iter().map(|ch| room.mem[ch.equip_colors(0)] & 15).collect::<Vec<_>>();
    looks.sort_unstable();
    looks.dedup();
    assert_eq!(looks.len(), 11);
    let start = workers.iter().map(|ch| room.place(*ch)).collect::<Vec<_>>();
    room.run(120);
    for (worker, place) in workers.iter().zip(&start) {
        assert!(room.is_alive(*worker));
        assert_eq!(room.mem[worker.team()], TEAM_NEUTRAL);
        assert_eq!(room.mem[worker.hits()], 255);
        let [x, y] = room.place(*worker);
        assert!((x - place[0]).hypot(y - place[1]) < 16.0, "worker drifted {place:?} -> {x},{y}");
        let floor = room.room_heightmap_height(room.common.roombuffer, x, y);
        let z = room.mem.get(worker.z());
        let own_floor = room.mem.get(worker.floor_z());
        println!(
            "worker {} look {} start {:?} end {x:.2},{y:.2},{z:.2} raw floor {floor:.2} actor floor {own_floor:.2}",
            room.mem[worker.room_object()],
            room.mem[worker.equip_colors(0)] & 15,
            place
        );
        assert!((z - own_floor).abs() < 1.5, "worker floating/falling versus actual collision floor");
        assert!((own_floor - floor).abs() < 0.5, "worker must not climb on decorative objects");
    }
    // The original four tier stocks, only opened at actual new ground markers.
    let stocks = [
        (4, [34, 35, 124, 131, 46, 47]),
        (5, [60, 10, 48, 192, 200, 216]),
        (6, [68, 88, 108, 72, 92, 112]),
        (7, [242, 243, 238, 244, 246, 249]),
    ];
    for (kind, items) in stocks {
        let marker = room.particles("PSHOP").into_iter().find(|p| room.mem[p.misc(7)] == kind).unwrap();
        let xyz = [room.mem.get(marker.x()), room.mem.get(marker.y()), room.mem.get(marker.z())];
        room.mem.set(player.x(), xyz[0]);
        room.mem.set(player.y(), xyz[1]);
        room.mem.set(player.z(), xyz[2]);
        room.mem.set(window.stat(5), 0);
        let shop_script = room.file("PSHOP", SDF_FILE_IS_RUN);
        room.fast_run_script(shop_script, FAST_FUNCTION_REFRESH, marker.ptr());
        assert_eq!([0, 1, 2, 3, 4, 5].map(|i| room.mem.item(window.shop_item(i))), items);
        let price = room.item.types.get(items[0] as i32).unwrap().price as u16;
        room.mem.set(player.money(), 1000);
        room.mem.set_item(player.item(0), 0);
        room.call_as(window.ptr(), "WSTATUS.ICONSWAP", &[140, 224]);
        assert_eq!(room.mem.item(player.item(0)), items[0]);
        assert_eq!(room.mem.get(player.money()), 1000 - price);
    }
    // All parked karts follow the same starting-grid direction.
    let heading = room.mem.get(karts[0].spin());
    assert!(karts.iter().all(|ch| room.mem.get(ch.spin()) == heading));
    // Actual town-only marker detection does not change existing merchants in caves.
    assert_eq!(room.call("PSHOP.ISDOORSHOP", &[5]), 1);
    room.call("MAPGEN.SETCURRENTROOM", &[neighbors[0]]);
    assert_eq!(room.call("PSHOP.ISDOORSHOP", &[5]), 0);
    println!("native Gnome: 11 distinct neutral residents (two rounded rigs), four shops and purchases, four starting karts, 11 smoke emitters");
}

#[test]
fn gnome_city_native_entry_and_return() {
    let (mut room, player) = super::forest_tests::new_map();
    let city_file = room.file("CAVESTN0", SDF_FILE_IS_SRF);
    let city =
        (0..room.map.num_map_room as i32).find(|n| room.map_get(*n, MAP_ROOM_SRF) == Some(city_file as i32)).unwrap();
    for from in super::forest_tests::neighbors(&room, city) {
        room.call("MAPGEN.SETCURRENTROOM", &[from]);
        room.call("CDOOR.CHANGEROOM", &[city, 0]);
        let [x, y] = room.place(player);
        let floor = room.room_heightmap_height(room.common.roombuffer, x, y);
        assert!((room.mem.get(player.z()) - floor).abs() < 1.0, "gate start not grounded");
        room.run(70);
        let gate_script = room.file("CDOOR", SDF_FILE_IS_RUN);
        let gate = (0..MAX_CHARACTER as u32)
            .map(Character::nth)
            .filter(|ch| {
                room.is_alive(*ch) && room.object.main_character_script_start[ch.number() as usize] == gate_script
            })
            .min_by(|a, b| {
                let dist = |ch: Character| {
                    let [xx, yy] = room.place(ch);
                    (xx - x).hypot(yy - y)
                };
                dist(*a).total_cmp(&dist(*b))
            })
            .unwrap();
        let spin = room.mem.get(player.spin()).wrapping_add(32768);
        room.mem.set(player.spin(), spin);
        for _ in 0..200 {
            let [xx, yy] = room.place(player);
            let [gx, gy] = room.place(gate);
            let dx = gx - room.mem.get(gate.front_x()) * 8.0 - xx;
            let dy = gy - room.mem.get(gate.front_y()) * 8.0 - yy;
            room.point([dx / dx.hypot(dy), dy / dx.hypot(dy)]);
            room.play(1);
            if room.map_get(0, MAP_ROOM_CURRENT) != Some(city) {
                break;
            }
        }
        room.point([0., 0.]);
        assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(from), "cannot return through Gnome city gate");
    }
}

#[test]
fn residents_choose_varied_routes_without_leaving_their_districts() {
    let mut room = TestRoom::new();
    room.spawn_player([0.0, 0.0], 0);
    room.call("MAPGEN.SETUP", &[]);
    let file = room.file("CAVESTN0", SDF_FILE_IS_SRF);
    let city = (0..room.map.num_map_room as i32).find(|n| room.map_get(*n, MAP_ROOM_SRF) == Some(file as i32)).unwrap();
    room.call("MAPGEN.SETCURRENTROOM", &[city]);
    let script = room.file("CGNWORK", SDF_FILE_IS_RUN);
    let workers = (0..MAX_CHARACTER as u32)
        .map(Character::nth)
        .filter(|ch| room.is_alive(*ch) && room.object.main_character_script_start[ch.number() as usize] == script)
        .collect::<Vec<_>>();
    assert_eq!(workers.len(), 11);
    let starts = workers.iter().map(|ch| room.place(*ch)).collect::<Vec<_>>();
    let mut visits = vec![std::collections::HashSet::new(); workers.len()];
    let mut max_dist = vec![0.0_f32; workers.len()];
    let mut destinations = vec![std::collections::HashSet::new(); workers.len()];
    let mut bad_floor = vec![0; workers.len()];
    for _ in 0..180 {
        room.run(20);
        for (i, worker) in workers.iter().enumerate() {
            let [x, y] = room.place(*worker);
            let distance = (x - starts[i][0]).hypot(y - starts[i][1]);
            max_dist[i] = max_dist[i].max(distance);
            visits[i].insert(((x / 2.0).floor() as i32, (y / 2.0).floor() as i32));
            let [dx, dy] = room.steps(*worker);
            if dx.hypot(dy) > 1.5 {
                destinations[i].insert((((x + dx) / 2.0).floor() as i32, ((y + dy) / 2.0).floor() as i32));
            }
            let z = room.mem.get(worker.z());
            let floor = room.room_heightmap_height(room.common.roombuffer, x, y);
            if (z - floor).abs() > 0.75 {
                bad_floor[i] += 1;
            }
            assert!(z >= room.room.room_water_level, "resident walked into the river");
            assert!(room.is_alive(*worker));
            assert_eq!(room.mem[worker.team()], TEAM_NEUTRAL);
        }
    }
    for (i, worker) in workers.iter().enumerate() {
        println!(
            "resident {} at {:?}: {} distinct destinations, {} visited cells, {:.2}ft maximum displacement, {} floor samples",
            room.mem[worker.room_object()],
            starts[i], destinations[i].len(), visits[i].len(), max_dist[i], bad_floor[i]
        );
    }
    for i in 0..workers.len() {
        assert!(
            destinations[i].len() >= 3,
            "resident {} still follows a fixed route",
            room.mem[workers[i].room_object()]
        );
        assert!(visits[i].len() >= 4, "resident did not walk enough");
        assert!(max_dist[i] < 16.0, "resident left its district");
        assert_eq!(bad_floor[i], 0, "resident climbed onto decoration or fell");
    }
}

// A visible-only edit may remove decorative rails, never any source
// collision face, room objects, passage, route, minimap or track data.
#[test]
fn gnome_city_cleanup_keeps_native_collision_and_continuous_roof_uvs() {
    let data=include_bytes!("../../datadir/CAVESTN0.SRF");
    let u16_at=|i:usize|usize::from(u16::from_be_bytes([data[i],data[i+1]]));
    let u32_at=|i:usize|u32::from_be_bytes(data[i..i+4].try_into().unwrap()) as usize;
    let fnv=|bytes:&[u8]|bytes.iter().fold(0xcbf29ce484222325u64,|h,&v|(h^u64::from(v)).wrapping_mul(0x100000001b3));
    let vertices=u32_at(40);
    let texcoords=u32_at(44);
    let triangles=u32_at(48);
    let walls=u32_at(52);
    let materials=u32_at(56);
    assert_eq!(u16_at(vertices),28480);
    assert_eq!(u16_at(texcoords),9771);
    assert_eq!(fnv(&data[vertices..texcoords]),0x12d4bed26a15727f);
    assert_eq!(fnv(&data[walls..]),0x91b1382628e64bef);
    let mut read=triangles;
    let mut collision=Vec::new();
    let mut count=0;
    let mut roof=std::collections::BTreeMap::new();
    let curved=[(5685,5914),(14245,14474),(18089,18318)];
    let seams=[(149,160,[4694,4695]),(161,232,[4700,4701]),
        (629,640,[13025,13026]),(929,940,[16954,16955]),
        (941,1784,[16960,16961]),(1025,1036,[17591,17592])];
    let mut wall_uv=std::collections::BTreeMap::new();
    let rails=[(7954,7961),(7978,7985),(8414,8421),(8438,8445),
        (12089,12096),(12113,12120),(12289,12296),(12313,12320)];
    for slot in 0..32 {
        let n=u16_at(read);
        read+=2;
        count+=n;
        let flags=data[materials+slot];
        for face in 0..n {
            let xyz=[u16_at(read),u16_at(read+4),u16_at(read+8)];
            let uv=[u16_at(read+2),u16_at(read+6),u16_at(read+10)];
            assert!(xyz.iter().all(|&i|i<28480 && !(12537..=12971).contains(&i)));
            assert!(xyz.iter().all(|&i|!rails.iter().any(|&(lo,hi)|(lo..=hi).contains(&i))));
            assert!(uv.iter().all(|&i|i<9771));
            if flags&2==0 {
                collision.extend([slot as u8,flags]);
                for i in xyz { collision.extend((i as u16).to_be_bytes()); }
            }
            if slot==8 && seams.iter().any(|&(a,b,_)|face==a || face==b) {
                for (j,id) in xyz.into_iter().enumerate() {
                    let i=texcoords+2+uv[j]*4;
                    wall_uv.insert((face,id),[u16_at(i),u16_at(i+2)]);
                }
            }
            if slot==13 {
                for (id,i) in xyz.into_iter().enumerate() {
                    if curved.iter().any(|&(lo,hi)|(lo..=hi).contains(&i)) {
                        if let Some(old)=roof.insert(i,uv[id]) {
                            assert_eq!(old,uv[id],"one continuous coordinate per curved-roof vertex");
                        }
                    }
                }
            }
            read+=12;
        }
    }
    assert_eq!(read,walls);
    assert_eq!(count,26259);
    assert_eq!(collision.len(),9879*8);
    assert_eq!(fnv(&collision),0x38c9a02bc9ede4a8);
    assert_eq!(roof.len(),66);
    // On each of the six previously discontinuous coplanar edges, both
    // ends now agree modulo a complete texture repeat; no outline or
    // topology changes hide the structural wall silhouette.
    for (a,b,ids) in seams {
        for id in ids {
            let u=wall_uv[&(a,id)];
            let v=wall_uv[&(b,id)];
            assert!(u[0].abs_diff(v[0])%256==0 && u[1].abs_diff(v[1])%256==0,"facade UV seam {a}/{b}/{id}");
        }
    }

    // Load the real packed city and check native floor at the former door
    // rails. The art removal must not create gaps, obstacles or fake floor.
    let mut room=TestRoom::new();
    room.spawn_player([0.0,0.0],0);
    room.call("MAPGEN.SETUP",&[]);
    let file=room.file("CAVESTN0",SDF_FILE_IS_SRF);
    let city=(0..room.map.num_map_room as i32).find(|n|room.map_get(*n,MAP_ROOM_SRF)==Some(file as i32)).unwrap();
    room.call("MAPGEN.SETCURRENTROOM",&[city]);
    let rot=room.mem.u16(MAP_ROOM_DATA+city as u32*40+8);
    let a=f32::from(rot)*std::f32::consts::TAU/65536.0;
    let (sin,cos)=a.sin_cos();
    for [x,y] in [[-7.7,5.5],[-12.0,4.0],[-17.9,1.9],[-22.2,0.3],
        [-16.9,-14.4],[-12.6,-12.8],[-6.8,-10.7],[-2.4,-9.2]] {
        let z=room.room_heightmap_height(room.common.roombuffer,x*cos-y*sin,x*sin+y*cos);
        assert!((2.5..3.3).contains(&z),"solid native threshold floor {x},{y}: {z}");
    }
}