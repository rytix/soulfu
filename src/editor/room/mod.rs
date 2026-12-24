// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What the room editor (`datadir/WROOMER.SRC`) does to a room.

/// What the script asks for
pub mod commands;
/// What's drawn of the room, and what the mouse does there
pub mod draw;
/// Vertices, triangles and their textures
pub mod mesh;
/// Exterior walls, the minimap, waypoints, bridges and objects
pub mod plan;
/// Makes stairs, fences, ledges and the like
pub mod plopper;
