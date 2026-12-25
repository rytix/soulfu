// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Tests that the visual assets imported for the Desert load in the Rust game.

use super::test_room::TestRoom;
use crate::prelude::*;

const ROOMS: [&str; 22] = [
    "DESERT00", "DESERT01", "DESERT02", "DESERT03", "DESERT04", "DESERT05", "DESERT06", "DESERT07", "DESERT08",
    "DESERT09", "DESERT10", "DESERT11", "DESERT12", "DESERT13", "DESERT14", "DESERT15", "DESERT16", "DESBOSS0",
    "DESBOSS1", "DESEXIT0", "DESSHRN0", "DESTOWN0",
];

const CREATURES: [&str; 10] =
    ["DSCORP", "DSCARAB", "DNAJA", "DFENNEC", "DVULTUR", "DANTLION", "DMUMMY", "DSPIRIT", "DWEAVER", "DTOMB"];

#[test]
fn desert_art_decodes_and_rooms_build() {
    let mut room = TestRoom::new();
    for name in CREATURES {
        let model = room.file(name, SDF_FILE_IS_RDY);
        assert!(room.mem.u16(model + 4) > 1, "{name}: missing animation");
    }
    for index in 0..14 {
        room.file(&format!("=DV{index:02}"), SDF_FILE_IS_RGB);
    }
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    for name in ROOMS {
        let srf = room.file(name, SDF_FILE_IS_SRF);
        room.obj_setup();
        room.map_enter_room(srf, walls, -1);
        let floor = room.room_heightmap_height(room.common.roombuffer, 0.0, 0.0);
        assert!(floor.is_finite(), "{name}: heightmap did not build");
    }
}
