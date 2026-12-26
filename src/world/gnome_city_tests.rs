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
