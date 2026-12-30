// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.
use crate::prelude::*;
use crate::world::map::MAP_ROOM_SRF;
use crate::world::test_room::TestRoom;

#[test]
fn tower_open_shop_facades_preserve_controller_access_for_1_2_4_players() {
    let first_item = [370, 364, 369, 1800];
    for count in [1usize, 2, 4] {
        let mut room = TestRoom::new();
        room.call("MAPGEN.SETUP", &[]);
        let heroes: Vec<_> = (0..count).map(|i| room.spawn_player([i as f32 * 2., 0.], 1)).collect();
        for (i, h) in heroes.iter().enumerate() {
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, h.number());
            room.input.player_device_type[i] = PLAYER_DEVICE_JOYSTICK_1 + i as u8;
        }
        let city = room.file("WIZCITY0", SDF_FILE_IS_SRF);
        assert_ne!(room.file("WVCYSIGN", SDF_FILE_IS_RGB), NULL);
        let number =
            (0..room.map.num_map_room as i32).find(|&n| room.map_get(n, MAP_ROOM_SRF) == Some(city as i32)).unwrap();
        let entry = MAP_ROOM_DATA + number as u32 * 40;
        let from = (0..5).map(|i| room.mem.u16(entry + 14 + i * 2)).find(|&n| n < room.map.num_map_room).unwrap();
        room.call("MAPGEN.SETCURRENTROOM", &[from as i32]);
        room.call("CDOOR.CHANGEROOM", &[number, 1]);
        assert_eq!(room.call("PSHOP.ISTOWERSHOP", &[]), 1);
        let script = room.file("WSTATUS", SDF_FILE_IS_RUN);
        let windows: Vec<_> = (0..count)
            .map(|i| Window::from_ptr(room.obj_spawn(WINDOW, 0., 0., i as f32, script, 65535)).unwrap())
            .collect();
        for (w, h) in windows.iter().zip(&heroes) {
            assert_eq!(room.mem.get(w.binding()), h.number());
        }
        let shops = room.particles("PSHOP");
        assert_eq!(shops.len(), 4);
        let mut points = [[0.; 3]; 4];
        let mut seen = [false; 4];
        for shop in shops {
            let kind = room.mem[shop.misc(7)] as usize;
            let [x, y, z] = [shop.x(), shop.y(), shop.z()].map(|field| room.mem.get(field));
            let floor = room.room_heightmap_height(room.common.roombuffer, x, y);
            assert!((floor - z).abs() < 1.65);
            assert!(!seen[kind]);
            points[kind] = [x, y, floor];
            seen[kind] = true;
        }
        assert_eq!(seen, [true; 4]);
        let far = room.place(heroes[0]);
        let far = [far[0], far[1], room.room_heightmap_height(room.common.roombuffer, far[0], far[1])];
        for shift in 0..4 {
            for (i, h) in heroes.iter().enumerate() {
                room.mem.set_floats(h.ptr(), &points[(shift + i) % 4]);
            }
            room.run(15);
            for (i, (w, h)) in windows.iter().zip(&heroes).enumerate() {
                let expected = first_item[(shift + i) % 4];
                assert_eq!(room.mem.item(w.shop_item(0)), expected);
                // Proximity loads stock, but controller does not open the menu by itself.
                assert_ne!(room.input.player_device_controls_active[i], 0);
                room.input.player_device_inventory_toggle[i] = true;
                room.call_as(w.ptr(), "WSTATUS.USEPANELS", &[w.ptr() as i32, h.ptr() as i32]);
                room.input.player_device_inventory_toggle[i] = false;
                assert_eq!(room.input.player_device_controls_active[i], 0);
                assert_eq!(room.mem.item(w.shop_item(0)), expected);
                room.input.player_device_inventory_toggle[i] = true;
                room.call_as(w.ptr(), "WSTATUS.USEPANELS", &[w.ptr() as i32, h.ptr() as i32]);
                room.input.player_device_inventory_toggle[i] = false;
                assert_ne!(room.input.player_device_controls_active[i], 0);
            }
            for (w, h) in windows.iter().zip(&heroes) {
                room.mem.set_floats(h.ptr(), &far);
                room.call_as(w.ptr(), "WSTATUS.REFRESH", &[]);
            }
            room.run(10);
        }
    }
}
