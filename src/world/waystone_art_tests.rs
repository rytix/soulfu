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
/// The actual native text returned by WWAYSTN and WAYART must fit the
/// authored list column in every wide/narrow viewport. Preserve the map,
/// destination IDs, and all hit rectangles without a layout rewrite.
#[test]
fn portuguese_waystone_caption_width_is_bounded_by_the_native_column() {
    let mut room=TestRoom::new();
    room.engine.language_file[6]=room.file("PTBR",SDF_FILE_IS_LAN);
    room.set_language(6);
    let mut labels=Vec::new();
    for kind in 0..3 {
        let p=room.call("WWAYSTN.CAPTIONLABEL",&[kind]) as Ptr;
        assert!(p!=NULL && !room.mem.cstr(p).is_empty());
        labels.push(p);
    }
    assert_eq!(room.mem.cstr(labels[0]),b"Viajar com o grupo?");
    assert_eq!(room.mem.cstr(labels[1]),b"Altares despertos");
    for kind in 1..=5 {
        let p=room.call("WAYART.SHORTLABEL",&[kind]) as Ptr;
        labels.push(p);
    }
    let mut needed_shrink=false;
    for ratio in [4./3.,16./9.,21./9.,4./6.,8./9.,21./18.] {
        room.call_with_floats("WAYART.BOXVALUE",&[7],&[ratio]);
        let listw=room.script.return_float;
        for &p in &labels {
            room.call_with_floats("WWAYSTN.CAPTIONSIZE",&[p as i32],&[listw]);
            let size=room.script.return_float;
            assert!(size>0.0 && size<=1.0);
            needed_shrink|=size<0.999;
            room.call_with_floats("WARC.BOOKMEASURE",&[p as i32],&[size]);
            assert!(room.script.return_float <= listw-0.45+0.02,
                "localized label must fit actual column at {ratio}");
        }
    }
    // At least one originally long label really uses the width guard.
    assert!(needed_shrink);
}

/// Actual encoded PT-BR glyphs, not a Rust-only string-length calculation.
/// All other original special/icon bytes still require the legacy renderer.
#[test]
fn portuguese_menu_buttons_accept_exact_accent_glyphs_without_accepting_icons() {
    let mut room=TestRoom::new();
    room.engine.language_file[6]=room.file("PTBR",SDF_FILE_IS_LAN);
    let stack=room.mem.enter();
    let text=room.mem.alloca(8);
    for glyph in (131u8..=142).chain([224,225,226,227,231,233,234,237,243,244,245,250,252]) {
        room.mem.slice_mut(text,3).copy_from_slice(&[b'A',glyph,0]);
        room.set_language(6);
        assert_eq!(room.call("GENERIC.KUR1PLAINTEXT",&[text as i32]),1,"PT glyph {glyph}");
        room.call_with_floats("WARC.BOOKMEASURE",&[text as i32],&[1.22]);
        assert!(room.script.return_float.is_finite() && room.script.return_float>0.);
        room.set_language(0);
        assert_eq!(room.call("GENERIC.KUR1PLAINTEXT",&[text as i32]),0,"legacy glyph {glyph}");
    }
    room.set_language(6);
    for glyph in [7,8,31,127,128,130,143,200,216,255] {
        room.mem.slice_mut(text,3).copy_from_slice(&[b'A',glyph,0]);
        assert_eq!(room.call("GENERIC.KUR1PLAINTEXT",&[text as i32]),0,"icon/control {glyph}");
    }
    room.mem.slice_mut(text,3).copy_from_slice(b"OK\0");
    assert_eq!(room.call("GENERIC.KUR1PLAINTEXT",&[text as i32]),1);
    room.mem.leave(stack);
}
