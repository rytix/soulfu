// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The language that most of the game is written in (`datadir/*.SRC`).

/// Turns the source of a script into instructions
pub mod compiler;
/// The instructions, and how they're called in the source
pub mod instructions;
/// Runs the instructions
pub mod interpreter;
/// What the scripts do with texts
pub mod strings;
/// What the scripts ask for with `SystemSet()` and `SystemGet()`
pub mod system;
/// The variables of the scripts, and the properties of the objects
pub mod variables;
