// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The computer that the game runs on.

/// Game controllers
mod gamepad;
/// The keyboard, mouse and gamepads, and who plays with which
pub mod input;
/// Numbers of the keys
pub mod scancode;
/// The window, the keyboard and the mouse
mod window;
/// Everything that needs the operating system
mod windows;

pub use gamepad::*;
pub use windows::*;
