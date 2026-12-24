// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The computer that the game runs on.  Only `windows.rs` talks to the operating system.

/// The keyboard, mouse and gamepads, and who plays with which
pub mod input;
/// Numbers of the keys
pub mod scancode;
/// Mixes the sounds and plays the music
pub mod sound;
mod windows;

pub use windows::*;
