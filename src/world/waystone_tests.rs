// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

use super::test_room::TestRoom;
use crate::prelude::*;

const ALTARS: [&str; 5] = ["TOWNVR0", "CAVESVR0", "UPPERVR0", "LOWERVR0", "MINESVR0"];

fn number(room: &mut TestRoom, name: &str) -> i32 {
    let ptr = room.file(name, SDF_FILE_IS_SRF) as i32;
    (0..room.map.num_map_room as i32)
        .find(|&n| room.map_get(n, MAP_ROOM_SRF) == Some(ptr)).unwrap()
}

fn actor(room: &mut TestRoom) -> Character {
    // Exercise the authored native particle's Refresh rather than artificial spawn.
    let markers = room.particles("PVIRTUE");
    assert_eq!(markers.len(), 1);
    let current=i32::from(room.map.map_current_room);
    let expected=[
        room.map_get(current,MAP_ROOM_WAYSTONE_X).unwrap() as f32*0.001,
        room.map_get(current,MAP_ROOM_WAYSTONE_Y).unwrap() as f32*0.001,
    ];
    for (axis,feet) in expected.into_iter().enumerate() {
        room.call("WAYSTONE.CENTERWORLD",&[current,axis as i32]);
        assert!((room.script.return_float-feet).abs()<0.002,
            "script CenterWorld must return feet, not native milifeet: expected {feet}, got {}",room.script.return_float);
    }
    room.call_as(markers[0].ptr(), "PVIRTUE.REFRESH", &[]);
    let ptr = room.call("WAYSTONE.FINDACTOR", &[]) as u32;
    let marker = Character::from_ptr(ptr).expect("native waystone carrier");
    assert!(room.is_alive(marker));
    let actual=room.place(marker);
    assert!((actual[0]-expected[0]).hypot(actual[1]-expected[1])<0.005,
        "carrier must spawn on the verified native landing center, expected {expected:?}, found {actual:?}");
    assert_eq!(room.mem[marker.team()], TEAM_NEUTRAL);
    let script = room.file("CWAYSTN", SDF_FILE_IS_RUN);
    assert_eq!((0..MAX_CHARACTER as u32).map(Character::nth).filter(|&c|
        room.is_alive(c) && room.object.main_character_script_start[c.number() as usize] == script
    ).count(), 1, "one native carrier per room");
    marker
}

fn put(room: &mut TestRoom, ch: Character, [x,y]: [f32;2]) {
    let z = room.room_heightmap_height(room.common.roombuffer,x,y);
    assert!((-14.0..16.0).contains(&z), "invalid walkable height {z} at {x},{y}");
    room.mem.set_floats(ch.ptr(), &[x,y,z,x,y]);
    room.mem.set(ch.floor_z(),z);
    room.mem.set_floats(ch.velocity_x().ptr(), &[0.0;3]);
    room.mem[ch.action()] = ACTION_STAND;
    room.mem.set(ch.damage_timer(),0);
}

fn visit_fixture(room: &mut TestRoom, destination: i32) -> (Character, Character) {
    room.obj_setup();
    for slot in 0..4 {
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER+slot*2,65535);
        room.input.player_device_type[slot as usize] = 0;
    }
    room.call("MAPGEN.SETCURRENTROOM", &[destination]);
    assert_eq!(room.map_get(destination,MAP_ROOM_WAYSTONE_OK),Some(1),
        "loaded native shrine {destination} has no verified landing center");
    let turn=room.map_get(destination,MAP_ROOM_WAYSTONE_TURN).unwrap();
    assert!((0..4).contains(&turn));
    let center=[room.map_get(destination,MAP_ROOM_WAYSTONE_X).unwrap(),room.map_get(destination,MAP_ROOM_WAYSTONE_Y).unwrap()];
    println!("native shrine {destination} center {center:?} orientation {turn}");
    let marker = actor(room);
    let p = room.place(marker);
    let hero = room.spawn_player(p,0);
    put(room,hero,p);
    (hero,marker)
}

fn window(room: &mut TestRoom) -> u32 {
    let script = room.file("WWAYSTN", SDF_FILE_IS_RUN);
    room.find_window(script,65535)
}

fn awaken(room: &mut TestRoom, hero: Character) -> u32 {
    room.call_for(hero,"IPRAY.EFFECT",&[hero.ptr() as i32]);
    let current = i32::from(room.map.map_current_room);
    assert_eq!(room.map_get(current,MAP_ROOM_WAYSTONE),Some(1));
    let win = window(room);
    assert_ne!(win,NULL);
    win
}

fn confirm(room: &mut TestRoom, win: u32, kind: i32, actor: Character) {
    let from = room.map.map_current_room;
    assert_eq!(room.call_as(win,"WWAYSTN.SELECT",&[win as i32,kind]),1);
    assert_eq!(room.map.map_current_room,from,"selection must not warp");
    assert_eq!(room.call_as(win,"WWAYSTN.CHOOSE",&[win as i32,1]),1);
    assert_eq!(room.map.map_current_room,from,"confirmation must queue");
    let dest=room.call("WAYSTONE.DESTINATION",&[kind]);
    assert!(dest>=0);
    assert_eq!(room.call("WAYSTONE.CANTRAVEL",&[actor.ptr() as i32,dest]),1,
        "live native confirmation must permit the exact destination");
    // POOF_SELF terminates the native script with return_int=0 even when
    // ChangeRoom succeeded. The real evidence is destination and carrier.
    assert_eq!(room.call_for(actor,"CWAYSTN.REFRESH",&[]),0);
    assert_eq!(room.map.map_current_room,dest as u16,"confirmed route did not arrive");
    assert!(!room.is_alive(actor),"departed carrier was not removed");
    // A stale window cannot act in a new room.
    if window(room) != NULL {
        room.call_as(win,"WWAYSTN.REFRESH",&[]);
    }
}

#[test]
fn native_waystones_discover_confirm_travel_both_ways_with_party_and_save() {
    let mut room = TestRoom::new();
    room.call("MAPGEN.SETUP",&[]);
    let castle = number(&mut room,ALTARS[0]);
    let caves = number(&mut room,ALTARS[1]);
    let upper = number(&mut room,ALTARS[2]);
    let forest = number(&mut room,"JUNGSHRN");
    let desert = number(&mut room,"DESSHRN0");
    for target in [castle,caves,upper,forest,desert] {
        assert_eq!(room.map_get(target,MAP_ROOM_WAYSTONE),Some(0));
    }
    let (hero,marker) = visit_fixture(&mut room,castle);
    assert_eq!(room.map_get(castle,MAP_ROOM_WAYSTONE),Some(0),"visit alone is not discovery");
    let win = awaken(&mut room,hero);
    assert_eq!(room.call("WAYSTONE.DESTINATION",&[2]),-1);
    assert_eq!(room.call_as(win,"WWAYSTN.SELECT",&[win as i32,2]),0,"unawakened destination denied");
    assert_eq!(room.call("WAYSTONE.KIND",&[forest]),0);
    assert_eq!(room.call("WAYSTONE.KIND",&[desert]),0);
    assert_eq!(room.call_as(win,"WWAYSTN.CHOOSE",&[win as i32,0]),0);
    assert_eq!(room.map.map_current_room,castle as u16);
    assert_eq!(room.mem[marker.ai_state()],0);

    // Reach the second altar via ordinary exploration (test fixture enters the
    // genuine map record); actual fast travel in both directions is below.
    let (hero,marker) = visit_fixture(&mut room,caves);
    let [x,y] = room.place(marker);
    let second = room.spawn("CPLAYER",[x+2.0,y],TEAM_GOOD,0);
    room.input.player_device_type[1] = PLAYER_DEVICE_JOYSTICK_1;
    room.mem.set_u16(LOCAL_PLAYER_CHARACTER+2,second.number());
    put(&mut room,second,[x+2.0,y]);
    // Explicitly owned living helper, not a room resident.
    let pet = room.spawn("CRAT",[x+2.0,y+1.5],TEAM_GOOD,0);
    room.mem[pet.team()] = TEAM_GOOD;
    room.mem.set(pet.owner(),second.number());
    put(&mut room,pet,[x+2.0,y+1.5]);
    room.mem.set(hero.money(),123);
    room.mem[hero.keys()] = 2;
    let xp = room.mem.get(hero.experience());
    let hp = room.mem[hero.hits()];
    let win = awaken(&mut room,hero);
    assert_eq!(room.call("WAYSTONE.DESTINATION",&[1]),castle);
    // A confirmed travel is denied if a living teammate moves away.
    assert_eq!(room.call_as(win,"WWAYSTN.SELECT",&[win as i32,1]),1);
    put(&mut room,second,[0.0,0.0]);
    assert_eq!(room.call_as(win,"WWAYSTN.CHOOSE",&[win as i32,1]),0);
    assert_eq!(room.map.map_current_room,caves as u16);
    put(&mut room,second,[x+2.0,y]);
    let win = awaken(&mut room,hero);
    // No surviving confirmation window means no pending travel may replay,
    // including after an intervening save/load.
    assert_eq!(room.call_as(win,"WWAYSTN.SELECT",&[win as i32,1]),1);
    assert_eq!(room.call_as(win,"WWAYSTN.CHOOSE",&[win as i32,1]),1);
    assert_eq!(room.call_as(win,"WWAYSTN.CHOOSE",&[win as i32,0]),0);
    assert_eq!(room.call_for(marker,"CWAYSTN.REFRESH",&[]),0);
    assert_eq!(room.map.map_current_room,caves as u16);
    let win = awaken(&mut room,hero);
    confirm(&mut room,win,1,marker);
    assert_eq!(room.map.map_current_room,castle as u16);
    for ch in [hero,second,pet] {
        assert!(room.is_alive(ch),"party/owned companion lost");
        let p = room.place(ch);
        let floor=room.room_heightmap_height(room.common.roombuffer,p[0],p[1]);
        assert!((-14.0..16.0).contains(&floor));
        assert!((room.mem.get(ch.z())-floor).abs()<0.1);
    }
    assert_eq!(room.mem.get(pet.owner()),second.number());
    assert_eq!(room.mem.get(hero.money()),123);
    assert_eq!(room.mem[hero.keys()],2);
    assert_eq!(room.mem.get(hero.experience()),xp,"no exploration XP for revisits");
    assert_eq!(room.mem[hero.hits()],hp,"no extra healing");
    let marker = actor(&mut room);
    let win = awaken(&mut room,hero);
    confirm(&mut room,win,2,marker);
    assert_eq!(room.map.map_current_room,caves as u16);
    assert!(room.is_alive(pet));
    assert_eq!(room.mem.get(pet.owner()),second.number());

    let at=MAP_ROOM_DATA+caves as u32*40+29;
    let before=room.mem[at];
    room.map_open_door(0);
    assert_eq!(room.mem[at]&0x80,before&0x80);
    let door_mask=room.mem[at]&0x1f;
    let path=std::env::temp_dir().join(format!("soulfu-waystone-{}.dat",std::process::id()));
    let file=room.fopen(path.to_str().unwrap(),"wb");
    assert_ne!(file,NULL);
    room.save_campaign_data(file,0);
    room.files.close(file);
    room.mem[at]=0;
    let file=room.fopen(path.to_str().unwrap(),"rb");
    room.load_campaign_data(file,0);
    room.files.close(file);
    std::fs::remove_file(path).unwrap();
    assert_eq!(room.map_get(caves,MAP_ROOM_WAYSTONE),Some(1));
    assert_eq!(room.map_get(castle,MAP_ROOM_WAYSTONE),Some(1));
    assert_eq!(room.map_get(upper,MAP_ROOM_WAYSTONE),Some(0));
    assert_eq!(room.mem[at]&0x1f,door_mask,"door bits survive round trip");
}

#[test]
fn native_waystone_landing_positions_are_safe_for_four_local_heroes_and_helpers() {
    let mut room = TestRoom::new();
    room.call("MAPGEN.SETUP",&[]);
    for name in ALTARS {
        let n=number(&mut room,name);
        let (hero,marker)=visit_fixture(&mut room,n);
        let p=room.place(marker);
        let mut heroes=vec![hero];
        for slot in 1..4 {
            let h=room.spawn("CPLAYER",p,TEAM_GOOD,0);
            room.input.player_device_type[slot]=PLAYER_DEVICE_JOYSTICK_1+slot as u8;
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER+slot as u32*2,h.number());
            heroes.push(h);
        }
        let mut anchor_positions:Vec<[f32;2]>=Vec::new();
        for h in heroes {
            let helper=room.spawn("CRAT",p,TEAM_GOOD,0);
            room.mem[helper.team()]=TEAM_GOOD;
            room.mem.set(helper.owner(),h.number());
            for ch in [h,helper] {
                room.call("WAYSTONE.ANCHOR",&[n,i32::from(ch.number()),0]);
                let x=room.script.return_float;
                room.call("WAYSTONE.ANCHOR",&[n,i32::from(ch.number()),1]);
                let y=room.script.return_float;
                for [ox,oy] in anchor_positions.iter().copied() {
                    assert!((x-ox).hypot(y-oy)>1.8,
                        "{name} distinct party anchors collapsed: {x},{y} and {ox},{oy}");
                }
                anchor_positions.push([x,y]);
                let z=room.room_heightmap_height(room.common.roombuffer,x,y);
                assert!((-14.0..16.0).contains(&z),"{name} unsafe anchor {x},{y},{z}");
                for [dx,dy] in [[-0.8,0.0],[0.8,0.0],[0.0,-0.8],[0.0,0.8]] {
                    let surrounding=room.room_heightmap_height(room.common.roombuffer,x+dx,y+dy);
                    assert!((surrounding-z).abs()<1.6,"{name} abrupt edge at {x},{y},{z}");
                }
                if name=="UPPERVR0" {
                    for trap in room.particles("PTRAP") {
                        let tx=room.mem.get(trap.x());
                        let ty=room.mem.get(trap.y());
                        assert!((tx-x).hypot(ty-y)>10.0,"{name} arrival triggers native trap");
                    }
                }
            }
        }
    }
}

#[test]
fn waystone_upper_cannot_awaken_during_native_portal_trap_or_living_porc_wave() {
    let mut room=TestRoom::new();
    room.call("MAPGEN.SETUP",&[]);
    let upper=number(&mut room,ALTARS[2]);
    let (hero,marker)=visit_fixture(&mut room,upper);
    // Native trap setup reserves actual map actors, not artificial enemy mocks.
    let trap=room.particles("PTRAP").into_iter().find(|p|room.mem[p.misc(7)]==7).unwrap();
    room.call_as(trap.ptr(),"PTRAP.REFRESH",&[]);
    assert_eq!(room.object.main_character_reserve_on.iter().filter(|&&v|v==255).count(),6);
    assert_eq!(room.call("WAYSTONE.PARTYREADY",&[hero.ptr() as i32,marker.ptr() as i32]),0);
    room.call_for(hero,"IPRAY.EFFECT",&[hero.ptr() as i32]);
    assert_eq!(room.map_get(upper,MAP_ROOM_WAYSTONE),Some(0));
    let target=[room.mem.get(trap.x()),room.mem.get(trap.y())];
    put(&mut room,hero,target);
    // Each native refresh releases one actual reserved actor; the seventh
    // retires the spawn trap. Then return to the altar while Porcs live.
    for _ in 0..7 { room.call_as(trap.ptr(),"PTRAP.REFRESH",&[]); }
    let script=room.file("CPORC",SDF_FILE_IS_RUN);
    let porcs:Vec<_>=(0..MAX_CHARACTER as u32).map(Character::nth).filter(|&c|
        room.is_alive(c)&&room.object.main_character_script_start[c.number() as usize]==script
    ).collect();
    assert_eq!(porcs.len(),6);
    let p=room.place(marker);
    put(&mut room,hero,p);
    assert_eq!(room.call("WAYSTONE.PARTYREADY",&[hero.ptr() as i32,marker.ptr() as i32]),0);
    assert_eq!(room.map_get(upper,MAP_ROOM_WAYSTONE),Some(0));
    room.mem[hero.hits_max()]=200;
    room.mem[hero.hits()]=200;
    for enemy in porcs { super::forest_tests::damage(&mut room,enemy); }
    // The defeated native room objects must actually be removed by the death
    // pipeline. This deliberately does not forge defeated bits.
    for _ in 0..12 {
        if room.call("WAYSTONE.UPPERCLEARED",&[upper])==1 { break; }
        room.run(60);
    }
    let p=room.place(marker);
    put(&mut room,hero,p);
    assert_eq!(room.call("WAYSTONE.UPPERCLEARED",&[upper]),1);
    assert_eq!(room.call("WAYSTONE.PARTYREADY",&[hero.ptr() as i32,marker.ptr() as i32]),1);
    awaken(&mut room,hero);
}