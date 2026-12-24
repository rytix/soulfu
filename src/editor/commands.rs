// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What the scripts of the editors ask for with `SystemSet()` and `SystemGet()`.
//!
//! The ones that the game uses too are in the interpreter, which sends here what it doesn't know.

use crate::prelude::*;
use crate::script::interpreter::*;

impl Game {
    /// `SystemSet()` for what only the editors use.
    pub fn editor_set(&mut self, kind: i32, number: i32, sub_number: i32, value: i32) {
        match kind {
            SYS_MODELVIEW..=SYS_MODELAUTOSHADOW
            | SYS_MODELAUTOVERTEX
            | SYS_GNOMIFYVECTOR
            | SYS_GNOMIFYJOINT
            | SYS_JOINTFROMVERTEX
            | SYS_BILLBOARDACTIVE
            | SYS_MODELCHECKHACK => self.model_editor_set(kind, number, sub_number, value),

            SYS_ROOMPLOPATSTRING..=SYS_ROOMCOPYPASTE => self.room_editor_set(kind, number, sub_number, value),

            SYS_KANJICOPY if DEVTOOL => self.tool.kanji_copy_from = number as u16,
            SYS_KANJIPASTE if DEVTOOL => self.kanji_paste(number),
            SYS_KANJIDELETE if DEVTOOL => self.kanji_delete(number),
            _ => {}
        }
    }

    /// `SystemGet()` for what only the editors use.
    pub fn editor_get(&mut self, kind: i32, number: i32, sub_number: i32) -> i32 {
        match kind {
            SYS_MODELVIEW..=SYS_MODELAUTOSHADOW => self.model_editor_get(kind, number, sub_number),
            SYS_ROOMPLOPATSTRING..=SYS_ROOMCOPYPASTE => self.room_editor_get(kind, number, sub_number),
            SYS_NUMKANJI => self.kanji_count(),
            SYS_NUMKANJITRIANGLE => self.kanji_triangle_count(number),
            _ => 1,
        }
    }
}
