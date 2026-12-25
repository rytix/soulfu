// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What's drawn over the world: windows, text and messages.

/// Pointing at a place in the room
pub mod aim;
/// Messages for the players, without the bad words
pub mod message;
/// How the pages of a book turn
pub mod page;
#[cfg(test)]
mod score_tests;
/// Letters, kanji and lines of text
pub mod text;
/// Wheels, to pick one of many things
pub mod wheel;
/// The pieces that windows are made of
pub mod widgets;
/// What the scripts put in their windows
pub mod window;
/// Models and rooms in windows
pub mod window3d;
