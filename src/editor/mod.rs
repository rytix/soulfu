// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The game's development tools: the model, room, text, music and kanji editors.
//!
//! Their windows are scripts (`datadir/WMODELER.SRC`, `WROOMER.SRC` and others), and this is what
//! those use.  The game itself doesn't need any of it to be played.

/// What the scripts of the editors ask for
pub mod commands;
/// Writes files of the archive to the disk
pub mod export;
/// The marks that the editors draw
pub mod markers;
/// The model editor
pub mod model;
/// The room editor
pub mod room;
/// What's selected, and picking it with the mouse
pub mod selection;
/// The text editor
pub mod text;
/// The music tracker and the kanji editor
pub mod tool;
