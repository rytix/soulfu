// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The files the game is made of: the archive that has them all, and what turns them into something
//! that the engine can use.

/// Builds the archive from the loose files
pub mod archive;
/// The archive, datafile.sdf
pub mod datafile;
/// Models
pub mod ddd;
/// JPEG pictures and Ogg Vorbis sounds
pub mod decode;
pub mod language;
/// PCX pictures
pub mod pcx;
/// Uses the files that were changed while the game runs
pub mod update;
