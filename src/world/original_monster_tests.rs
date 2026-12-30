// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Tests of the redesigned original monsters and their unchanged variants.

use super::test_room::TestRoom;
use crate::prelude::*;

#[test]
fn redesigned_undead_keep_their_animation_and_variant_setup() {
    let mut room = TestRoom::new();
    let zombi = room.spawn("CZOMBI", [0.0, 0.0], TEAM_MONSTER, 0);
    let animation = room.file("ZOMBANIM", SDF_FILE_IS_RDY);
    let cases = [
        (8, "KZZOMBD", Some("KZZOMHD")),
        (0, "KZZOMBD", Some("ZOMBDCAP")),
        (72, "KZZOMBD", Some("KZZOMHD")),
        (64, "KZZOMBD", Some("ZOMBDCAP")),
        (128, "MUMMY", None),
        (192, "MUMMY", None),
    ];
    for (variant, body, head) in cases {
        room.mem[zombi.equip_colors(0)] = variant;
        room.call_for(zombi, "CZOMBI.MODELSETUP", &[]);
        assert_eq!(room.model_slot_get_ptr(zombi.base_model().ptr()), animation);
        assert_eq!(room.model_slot_get_ptr(zombi.model(2).ptr()), room.file(body, SDF_FILE_IS_RDY));
        let textures: &[(u32, u32, &str)] = match variant {
            8 => &[(2, 0, "KZZOMBD"), (6, 0, "KZZOMFC"), (6, 1, "KZZOMPL")],
            72 => &[(2, 0, "KZGHBD"), (6, 0, "KZGHFC"), (6, 1, "KZGHPL")],
            64 => &[(2, 0, "KZGHBD"), (6, 0, "DGREEN"), (6, 1, "PURPLE")],
            _ => &[],
        };
        for &(slot, layer, texture) in textures {
            let texture = room.file(texture, SDF_FILE_IS_RGB);
            assert_ne!(texture, NULL);
            assert_eq!(room.model_slot_texture(zombi.model(slot).ptr(), layer), texture);
        }
        if let Some(head) = head {
            assert_eq!(room.model_slot_get_ptr(zombi.model(6).ptr()), room.file(head, SDF_FILE_IS_RDY));
        }
    }
}

#[test]
fn bestiary_pilot_only_selects_subtype_two_and_keeps_friendly_eyes() {
    let mut r = TestRoom::new();
    for (script, old, new, old_parts, new_parts, eye) in [
        ("CLIZZER", "LIZZANIM", "KBNGRIG", Some(("NAGABODY", "NAGAHEAD")), Some(("KBNGB", "KBNGH")), "=KBNGAZE"),
        ("CTRANCH", "TRANCH", "KBWID", None, None, "=KBWGAZE"),
        ("CWRAITHE", "WRAITHE", "KBWRA", None, None, "=KBRGAZE"),
    ] {
        for variant in 0..4u8 {
            r.obj_setup();
            let ch = r.spawn(script, [0.,0.], TEAM_MONSTER, variant << 6);
            let base = ch.base_model().ptr();
            let effective = r.mem[ch.equip_colors(0)] >> 6;
            assert_eq!(effective, variant);
            // The later approved Cellar R3 package redesigns only subtype zero of
            // Tranch and Ghost; the Upper/Lower pilot remains exactly subtype two.
            let expected = match (script,variant) {
                ("CTRANCH",0)=>"K3TRAN",
                ("CWRAITHE",0)=>"K3GHST",
                (_,2)=>new,
                _=>old,
            };
            assert_eq!(r.model_slot_get_ptr(base), r.file(expected, SDF_FILE_IS_RDY),"{script} variant {variant}: expected {expected}");
            if variant==0 {
                let textures=match script {
                    "CTRANCH"=>Some(["K3TRAN","K3TRANB","K3TRAND","K3TRANE"]),
                    "CWRAITHE"=>Some(["K3GHST","K3GHSTB","K3GHSTD","K3GHSTE"]),
                    _=>None,
                };
                if let Some(textures)=textures {
                    for (layer,name) in textures.into_iter().enumerate() {
                        assert_eq!(r.model_slot_texture(base,layer as u32),r.file(name,SDF_FILE_IS_RGB));
                    }
                }
            }
            let mechanics = (r.mem.get(ch.box_size()), r.mem[ch.height()], r.mem[ch.hits_max()], r.mem[ch.dexterity()],
                r.mem[ch.strength()], r.mem.get(ch.experience_given()), r.mem.get(ch.flags()), r.mem[ch.script_flags()]);
            if variant == 2 {
                let eye_slot = if let Some((body, head)) = new_parts {
                    assert_eq!(r.model_slot_get_ptr(ch.model(2).ptr()), r.file(body, SDF_FILE_IS_RDY));
                    assert_eq!(r.model_slot_get_ptr(ch.model(6).ptr()), r.file(head, SDF_FILE_IS_RDY));
                    assert_eq!(r.model_slot_texture(ch.model(2).ptr(), 0), r.file("KBNSKIN", SDF_FILE_IS_RGB));
                    assert_eq!(r.model_slot_texture(ch.model(6).ptr(), 0), r.file("KBNFACE", SDF_FILE_IS_RGB));
                    ch.model(6).ptr()
                } else { base };
                if let Some((body, head)) = old_parts {
                    assert_ne!(r.model_slot_get_ptr(ch.model(2).ptr()), r.file(body, SDF_FILE_IS_RDY));
                    assert_ne!(r.model_slot_get_ptr(ch.model(6).ptr()), r.file(head, SDF_FILE_IS_RDY));
                }
                assert_eq!(r.model_slot_texture(eye_slot, 3), r.file(eye, SDF_FILE_IS_RGB));
                for team in [TEAM_GOOD, TEAM_NEUTRAL, TEAM_MONSTER] {
                    r.mem[ch.team()] = team;
                    r.call_for(ch, &format!("{script}.MODELSETUP"), &[]);
                    let expected = if team == TEAM_MONSTER || script == "CWRAITHE" { eye } else { "=EYE0" };
                    assert_eq!(r.model_slot_texture(eye_slot, 3), r.file(expected, SDF_FILE_IS_RGB));
                }
            }
            assert_eq!(mechanics, (r.mem.get(ch.box_size()), r.mem[ch.height()], r.mem[ch.hits_max()],
                r.mem[ch.dexterity()], r.mem[ch.strength()], r.mem.get(ch.experience_given()),
                r.mem.get(ch.flags()), r.mem[ch.script_flags()]));
        }
    }
}

#[test]
fn bestiary_pilot_native_frame_headers_and_named_bones_match_originals() {
    let r = TestRoom::new();
    for (old, new, count) in [("LIZZANIM","KBNGRIG",193u16), ("TRANCH","KBWID",99), ("WRAITHE","KBWRA",308)] {
        let a = r.file(old, SDF_FILE_IS_RDY);
        let b = r.file(new, SDF_FILE_IS_RDY);
        assert_eq!(r.mem.u16(a+4), count);
        assert_eq!(r.mem.u16(b+4), count);
        for frame in 0..count {
            let orig = r.rdy_frame(a, frame, 0);
            let pilot = r.rdy_frame(b, frame, 0);
            assert_eq!((orig.num_bone, orig.num_joint), (pilot.num_bone,pilot.num_joint));
            assert_eq!(r.mem.slice(orig.frame_data,11), r.mem.slice(pilot.frame_data,11), "{new} frame {frame}");
            for bone in 0..u32::from(orig.num_bone) {
                let at = orig.bone_data+9*bone;
                let other = pilot.bone_data+9*bone;
                assert_eq!(r.mem.slice(at,9), r.mem.slice(other,9));
                if r.mem[at] & 7 != 0 {
                    assert_eq!(r.mem.slice(orig.frame_data+11+24*bone,24),
                        r.mem.slice(pilot.frame_data+11+24*bone,24));
                    for joint in [r.mem.u16(at+1),r.mem.u16(at+3)] {
                        let offset = 11+24*u32::from(orig.num_bone)+12*u32::from(joint);
                        assert_eq!(r.mem.slice(orig.frame_data+offset,12),r.mem.slice(pilot.frame_data+offset,12));
                    }
                }
            }
        }
    }
}
