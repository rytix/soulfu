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
            8 => &[(2, 4, "KZZOMBD"), (6, 4, "KZZOMFC"), (6, 8, "KZZOMPL")],
            72 => &[(2, 4, "KZGHBD"), (6, 4, "KZGHFC"), (6, 8, "KZGHPL")],
            64 => &[(2, 4, "KZGHBD"), (6, 4, "DGREEN"), (6, 8, "PURPLE")],
            _ => &[],
        };
        for &(slot, offset, texture) in textures {
            let texture = room.file(texture, SDF_FILE_IS_RGB);
            assert_ne!(texture, NULL);
            assert_eq!(room.model_slot_get_ptr(zombi.model(slot).ptr() + offset), texture);
        }
        if let Some(head) = head {
            assert_eq!(room.model_slot_get_ptr(zombi.model(6).ptr()), room.file(head, SDF_FILE_IS_RDY));
        }
    }
}
