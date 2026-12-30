// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Consolidated native archive and approved Abyss gate checks.
use super::test_room::TestRoom;
use crate::prelude::*;
use crate::world::room_build::RoomPlan;

const ROOMS: [&str; 16] = [
    "ABYSS000", "ABYSS001", "ABYSS002", "ABYSS003", "ABYSS004", "ABYSS005", "ABYSS006", "ABYSS007", "ABYSS008",
    "ABYSS009", "ABYSS010", "ABYSS011", "ABYSS012", "ABYSS013", "ABYSS014", "BOSS000",
];

fn setup_seed(room: &mut TestRoom, seed: u32) {
    room.engine.main_video_frame = seed;
    assert!(room.random_setup(5));
    room.call("MAPGEN.SETUP", &[]);
}

fn find_room(room: &mut TestRoom, name: &str) -> Option<u16> {
    let file = room.file(name, SDF_FILE_IS_SRF);
    (0..room.map.num_map_room).find(|&n| room.map_get(n as i32, MAP_ROOM_SRF) == Some(file as i32))
}

fn gates(room: &TestRoom) -> Vec<Character> {
    let script = room.file("CDOOR", SDF_FILE_IS_RUN);
    (0..MAX_CHARACTER as u32)
        .map(Character::nth)
        .filter(|&ch| room.is_alive(ch) && room.object.main_character_script_start[ch.number() as usize] == script)
        .collect()
}

fn check_bindings(room: &TestRoom, name: &str) -> usize {
    let list = gates(room);
    for ch in &list {
        let subtype = room.mem[ch.equip_colors(0)] >> 6;
        assert!([1, 2].contains(&subtype), "{name}: subtype {subtype}");
        let base = ch.base_model().ptr();
        let (model, face) = if subtype == 1 { ("ABYOGWD", "=MPDWRD") } else { ("ABYOGSH", "=MPDGRD") };
        assert_eq!(room.model_slot_get_ptr(base), room.file(model, SDF_FILE_IS_RDY), "{name}: {model}");
        assert_eq!(room.model_slot_texture(base, 0), room.file("MPDARC", SDF_FILE_IS_RGB));
        for slot in [1, 2] {
            assert_eq!(room.model_slot_texture(base, slot), room.file(face, SDF_FILE_IS_RGB));
        }
        if subtype == 1 {
            assert_eq!(room.model_slot_texture(base, 3), room.file("=MPDLCK", SDF_FILE_IS_RGB));
        }
    }
    list.len()
}

#[test]
fn consolidated_native_archive_has_one_alias_per_compressed_record() {
    let mut room = TestRoom::new();
    let mut packed = 0;
    let mut compressed = 0;
    let mut decoded = 0;
    let mut keys = std::collections::BTreeSet::new();
    let stack = room.mem.enter();
    let filename = room.mem.alloca(9);
    for i in 0..room.datafile.sdf_num_files {
        let ty = room.sdf_get_filename(i, filename);
        let name = room.mem.str(filename).to_string();
        assert!(keys.insert((name.clone(), ty)), "duplicate native name/type {name} {ty}");
        assert_ne!(room.sdf_get_file_data(i), NULL);
        let alias = match ty {
            SDF_FILE_IS_JPG | SDF_FILE_IS_PCX => Some(SDF_FILE_IS_RGB),
            SDF_FILE_IS_OGG => Some(SDF_FILE_IS_RAW),
            SDF_FILE_IS_DDD => Some(SDF_FILE_IS_RDY),
            _ => None,
        };
        if [SDF_FILE_IS_RGB, SDF_FILE_IS_RAW, SDF_FILE_IS_RDY].contains(&ty) {
            decoded += 1;
        } else {
            packed += 1;
        }
        if let Some(ty) = alias {
            compressed += 1;
            assert_ne!(room.sdf_find_filetype(name.as_str(), ty), NULL, "missing alias {name}");
        }
    }
    room.mem.leave(stack);
    assert_eq!(compressed, decoded);
    assert_eq!(packed + decoded, room.datafile.sdf_num_files);
    assert!(room.datafile.sdf_extra_files >= 1, "configuration replacement slot");
    assert!(room.datafile.sdf_num_files + room.datafile.sdf_extra_files <= SDF_MAX_FILES);
    println!(
        "native archive packed={packed}, decoded={decoded}, total={}, reserve={}",
        room.datafile.sdf_num_files, room.datafile.sdf_extra_files
    );
}

#[test]
fn consolidated_abyss_authored_d44_bindings_and_actual_arrivals() {
    let mut room = TestRoom::new();
    setup_seed(&mut room, 0);
    let mut first_group = 0;
    for name in ROOMS {
        room.obj_setup();
        if find_room(&mut room, name).is_none() {
            for seed in 0..=32 {
                setup_seed(&mut room, seed);
                if find_room(&mut room, name).is_some() {
                    break;
                }
            }
        }
        let number = find_room(&mut room, name).unwrap();
        let srf = room.file(name, SDF_FILE_IS_SRF);
        let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
        let groups = if ["ABYSS000", "ABYSS013", "BOSS000"].contains(&name) { 1 } else { 2 };
        for group in 0..groups {
            room.obj_setup();
            room.map.map_current_room = number;
            room.room_uncompress(RoomPlan {
                srf_file: srf,
                wall_file: walls,
                rotation: 0,
                door_walls: NULL,
                defeated_objects: NULL,
                seed: 5,
                object_group: group,
            });
            room.call("MAPGEN.TEXTURESET", &[srf as i32, 0, 0]);
            let count = check_bindings(&room, name);
            if group == 0 {
                first_group += count;
            }
            println!("authored {name} group {group}: {count} D44 bindings");
        }
    }
    assert_eq!(first_group, 43);
    for count in [1, 2, 4] {
        room.obj_setup();
        room.input.player_device_type.fill(0);
        setup_seed(&mut room, 0);
        let mut heroes = vec![];
        for i in 0..count {
            let ch = if i == 0 {
                room.spawn_player([0., 0.], 0)
            } else {
                room.spawn("CPLAYER", [i as f32 * 1.5, 0.], TEAM_GOOD, 0)
            };
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, ch.number());
            room.input.player_device_type[i] = PLAYER_DEVICE_KEYBOARD;
            room.mem[ch.hits_max()] = 255;
            room.mem[ch.hits()] = 255;
            heroes.push(ch);
        }
        for name in ["ABYSS003", "ABYSS011"] {
            let number = find_room(&mut room, name).unwrap();
            let data = MAP_ROOM_DATA + number as u32 * 40;
            let neighbors: Vec<_> =
                (0..5).map(|i| room.mem.u16(data + 14 + 2 * i)).filter(|&n| n < room.map.num_map_room).collect();
            assert!(!neighbors.is_empty());
            for from in neighbors {
                for &h in &heroes {
                    room.mem[h.hits()] = 255;
                    room.mem.set(h.invincible_timer(), 600);
                }
                room.call("MAPGEN.SETCURRENTROOM", &[from as i32]);
                room.call("CDOOR.CHANGEROOM", &[number as i32, 0]);
                assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(number as i32));
                for (i, &h) in heroes.iter().enumerate() {
                    assert_eq!(room.mem.u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2), h.number());
                    let [x, y] = room.place(h);
                    let floor = room.room_heightmap_height(room.common.roombuffer, x, y);
                    let z = room.mem.get(h.z());
                    assert!((z - floor).abs() < 1.5 && floor.abs() < 30., "{name} player {i} arrival");
                }
                assert!(check_bindings(&room, name) > 0);
                println!("actual CDOOR arrival {name}: {from}->{number}, {count} players");
            }
        }
    }
}

// These are the five approved ground sprites. The original heart must remain
// available for PDROP's pet-conversion effect; only PHEART uses GHEART.
#[test]
fn approved_ground_pickups_native_bindings_and_exact_collection() {
    let mut room = TestRoom::new();
    room.set_water(WATER_TYPE_WATER, -50.0);
    for name in ["=COIN0", "=COIN1", "=COIN2", "=KEY0", "=GHEART"] {
        let rgb = room.file(name, SDF_FILE_IS_RGB);
        assert_eq!([room.sdf_read_unsigned_short(rgb+6),room.sdf_read_unsigned_short(rgb+8)],[64,64],"{name} native RGB size");
        assert_eq!(room.mem.slice(rgb+10, 3), &[255,0,255],"{name} native first-texel key");
    }
    let shared_heart = room.file("=HEART", SDF_FILE_IS_RGB);
    assert_eq!([room.sdf_read_unsigned_short(shared_heart+6),room.sdf_read_unsigned_short(shared_heart+8)],[32,32],"keep the original shared pet-effect heart");
    let hero = room.spawn_player([0.0,-20.0],0);
    room.mem.set(hero.money(),500);
    room.mem[hero.keys()] = 3;
    room.mem[hero.hits_max()] = 100;
    room.mem[hero.hits()] = 100;
    let z = room.room_heightmap_height(room.common.roombuffer,0.0,0.0);
    room.call_with_floats("PCOIN.EFFECT",&[111],&[0.0,0.0,z]);
    room.call_with_floats("PKEY.EFFECT",&[1],&[8.0,0.0,z]);
    room.call_with_floats("PHEART.EFFECT",&[0],&[-8.0,0.0,z+2.0,0.0,0.0,0.0]);

    let coins = room.particles("PCOIN");
    assert_eq!(coins.len(),3,"native denominations are distinct particles");
    for (amount,name,size) in [(1u8,"=COIN0",0.75),(10u8,"=COIN1",1.00),(100u8,"=COIN2",1.25)] {
        let p=*coins.iter().find(|p| room.mem[p.number_shown()]==amount).expect("native denomination exists");
        assert_eq!(room.model_slot_get_ptr(p.image().ptr()),room.file(name,SDF_FILE_IS_RGB));
        assert_eq!([room.mem.get(p.width()),room.mem.get(p.length())],[size,size]);
        assert!((room.mem.get(p.collision_size())-0.05).abs()<0.0001);
        assert_eq!(room.mem.get(p.flags()),PART_GRAVITY_ON|PART_SPIN_ON|PART_WALL_COLLISION_ON);
    }
    let keys=room.particles("PKEY");
    let hearts=room.particles("PHEART");
    assert_eq!(keys.len(),1);
    assert_eq!(hearts.len(),1);
    let key=keys[0];
    let heart=hearts[0];
    for (p,name,collision) in [(key,"=KEY0",0.80),(heart,"=GHEART",0.50)] {
        assert_eq!(room.model_slot_get_ptr(p.image().ptr()),room.file(name,SDF_FILE_IS_RGB));
        assert_eq!([room.mem.get(p.width()),room.mem.get(p.length())],[1.0,1.0]);
        assert!((room.mem.get(p.collision_size())-collision).abs()<0.0001);
    }
    // Let native bounce/fall/refresh settle every pickup, without touching timers.
    for _ in 0..600 {
        room.play(1);
        if coins.iter().all(|p| room.mem.get(p.flags())&PART_CHAR_COLLISION_ON!=0)
            && room.mem.get(key.flags())&PART_CHAR_COLLISION_ON!=0
            && room.mem[heart.alpha()]==253 {break;}
    }
    assert_eq!(room.particles("PCOIN").len(),3);
    assert_eq!(room.particles("PKEY").len(),1);
    assert_eq!(room.particles("PHEART").len(),1);
    for p in coins.iter().chain([&key,&heart]) {
        assert_ne!(room.mem.get(p.flags())&PART_CHAR_COLLISION_ON,0);
        assert!(room.mem.get(p.refresh_timer())>0,"native expiration timer remains active after landing");
    }
    let move_to = |room:&mut TestRoom,p:Particle| {
        let x=room.mem.get(p.x());
        let y=room.mem.get(p.y());
        let floor=room.room_heightmap_height(room.common.roombuffer,x,y);
        room.mem.set_floats(hero.ptr(),&[x,y,floor,x,y]);
        room.mem.set(hero.floor_z(),floor);
        room.mem.set(hero.velocity(),[0.0;3]);
        room.mem.set(hero.ai_timer(),0);
        room.mem.set(hero.invincible_timer(),0);
    };

    // Full wallets/health do not consume the native particles.
    room.mem.set(hero.money(),1000);
    move_to(&mut room,coins[0]);
    room.play(12);
    assert_eq!(room.particles("PCOIN").len(),3);
    assert_eq!(room.mem.get(hero.money()),1000);
    room.mem.set(hero.money(),500);
    for _ in 0..3 {
        let Some(p)=room.particles("PCOIN").first().copied() else {break};
        move_to(&mut room,p);
        room.play(12);
    }
    assert!(room.particles("PCOIN").is_empty());
    assert_eq!(room.mem.get(hero.money()),611,"1+10+100 gold credited once through real collisions");

    move_to(&mut room,key);
    room.play(12);
    assert!(room.particles("PKEY").is_empty());
    assert_eq!(room.mem[hero.keys()],4,"the native key increases the counter by exactly one");

    move_to(&mut room,heart);
    room.play(12);
    assert_eq!(room.particles("PHEART").len(),1,"full-health hero does not consume the heart");
    room.mem[hero.hits()]=99;
    room.mem[hero.hits_tapped()]=0;
    move_to(&mut room,heart);
    room.play(12);
    assert!(room.particles("PHEART").is_empty());
    assert_eq!(room.mem[hero.hits()],100,"native heart restores exactly one hit");
    room.play(12);
    assert_eq!((room.mem.get(hero.money()),room.mem[hero.keys()],room.mem[hero.hits()]),(611,4,100),"no repeat pickups");
}
