// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What the model editor (`datadir/WMODELER.SRC`) does to a model.

/// What the script asks for
pub mod commands;
/// What's drawn over the model, and what the mouse does there
pub mod draw;
/// Animation frames, with the base models and shadows that they use
pub mod frames;
/// Vertices, triangles and how the texture lies on them
pub mod mesh;
/// Bones and joints
pub mod skeleton;
