// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

use super::test_room::TestRoom;
use crate::prelude::*;

fn room_number(room: &mut TestRoom, name: &str) -> i32 {
    let srf=room.file(name,SDF_FILE_IS_SRF) as i32;
    (0..i32::from(room.map.num_map_room))
        .find(|&n|room.map_get(n,MAP_ROOM_SRF)==Some(srf)).unwrap()
}

#[test]
fn kat_waystone_native_atlases_bind_exact_real_altar_and_never_quest_shrines() {
    let mut room=TestRoom::new();
    room.call("MAPGEN.SETUP",&[]);
    let stone=room.file("=KWSTONE",SDF_FILE_IS_RGB);
    let rune=room.file("=KWPOINT",SDF_FILE_IS_RGB);
    let light=room.file("LITEKWRN",SDF_FILE_IS_RGB);
    for name in ["KWWORLD0","KWWORLD1","KWWORLD2","KWWORLD3"] {
        assert_ne!(room.file(name,SDF_FILE_IS_RGB),NULL);
    }
    let castle=room_number(&mut room,"TOWNVR0");
    room.obj_setup();
    room.call("MAPGEN.SETCURRENTROOM",&[castle]);
    let marker=room.particles("PVIRTUE")[0];
    room.call_as(marker.ptr(),"PVIRTUE.REFRESH",&[]);
    assert_eq!(room.model_slot_get_ptr(marker.image().ptr()),stone);
    assert_eq!(room.mem[marker.misc(5)],240);
    let uv=room.waystone_particle_uv(marker,stone).unwrap();
    assert_eq!(uv[0],4.5/512.0);
    assert_eq!(uv[2],251.5/512.0);
    for _ in 0..4 { room.call_as(marker.ptr(),"PVIRTUE.REFRESH",&[]); }
    assert_eq!(room.particles("PWSTNFX").len(),2,"persistent effects do not duplicate");
    let actor=Character::from_ptr(room.call("WAYSTONE.FINDACTOR",&[]) as u32).unwrap();
    let p=room.place(actor);
    let hero=room.spawn_player(p,0);
    let z=room.room_heightmap_height(room.common.roombuffer,p[0],p[1]);
    room.mem.set(hero.z(),z);
    room.mem.set(hero.floor_z(),z);
    room.mem[hero.action()]=ACTION_STAND;
    room.call_for(hero,"IPRAY.EFFECT",&[hero.ptr() as i32]);
    assert_eq!(room.map_get(castle,MAP_ROOM_WAYSTONE),Some(1));
    room.call_as(marker.ptr(),"PVIRTUE.REFRESH",&[]);
    assert_eq!(room.mem[marker.misc(5)],241);
    assert_eq!(room.waystone_particle_uv(marker,stone).unwrap()[0],260.5/512.0);
    for fx in room.particles("PWSTNFX") {
        let role=room.mem[fx.misc(7)];
        if role==1 {
            room.call_as(fx.ptr(),"PWSTNFX.REFRESH",&[]);
            assert_eq!(room.model_slot_get_ptr(fx.image().ptr()),rune);
            assert_eq!(room.waystone_particle_uv(fx,rune).unwrap()[1],388.5/512.0);
        } else {
            for frame in [0,10,110] {
                room.engine.main_game_frame=frame;
                room.call_as(fx.ptr(),"PWSTNFX.REFRESH",&[]);
                assert_eq!(room.model_slot_get_ptr(fx.image().ptr()),light);
                let uv=room.waystone_particle_uv(fx,light).unwrap();
                let index=frame/10;
                assert_eq!(uv[0],(4.5+(index%4) as f32*128.0)/512.0);
                assert_eq!(uv[1],(4.5+(index/4) as f32*128.0)/512.0);
            }
        }
    }
    for name in ["JUNGSHRN","DESSHRN0"] {
        let number=room_number(&mut room,name);
        room.obj_setup();
        room.call("MAPGEN.SETCURRENTROOM",&[number]);
        assert_eq!(room.call("WAYSTONE.KIND",&[number]),0);
        for marker in room.particles("PVIRTUE") {
            room.call_as(marker.ptr(),"PVIRTUE.REFRESH",&[]);
            assert_ne!(room.model_slot_get_ptr(marker.image().ptr()),stone);
            assert!(room.waystone_particle_uv(marker,stone).is_none());
        }
        assert!(room.particles("PWSTNFX").is_empty());
    }
}

#[test]
fn kat_waystone_native_layout_protects_map_and_button_boundaries_in_shared_and_split() {
    let mut room=TestRoom::new();
    for ratio in [4.0/3.0,16.0/9.0,21.0/9.0,4.0/6.0,8.0/9.0,21.0/18.0] {
        let mut fields=[0.0;8];
        for (i,field) in fields.iter_mut().enumerate() {
            room.call_with_floats("WAYART.BOXVALUE",&[i as i32],&[ratio]);
            *field=room.script.return_float;
        }
        let [pw,ph,mx,my,mw,lx,ly,lw]=fields;
        let mh=mw*2.0/3.0;
        assert!(mx>=0.0 && my>=0.0 && mx+mw<pw && my+mh<ph);
        assert!(lx>=0.0 && lx+lw<=pw && ly>=1.0 && ly+13.5<=ph);
        if ratio<1.198 {
            assert!(my+mh<ly,"narrow viewport places menu below complete map");
        } else {
            assert!(mx+mw<lx,"wide viewport separates map and native input");
        }
        assert!(lw>=12.0);
    }
}