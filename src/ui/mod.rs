// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What's drawn over the world: windows, text and messages.

/// Pointing at a place in the room
pub mod aim;
/// The picture behind the menus
pub mod backdrop;
#[cfg(test)]
mod bag_tests;
/// Shared special-encounter health display
pub mod encounter;
/// Going from button to button without a mouse
pub mod focus;
/// The buttons that do something now
pub mod hints;
/// Writing without a keyboard
pub mod letters;
/// Keyboards and gamepads in menus
pub mod menu;
/// Messages for the players, without the bad words
pub mod message;
/// How the pages of a book turn
pub mod page;
#[cfg(test)]
mod score_tests;
mod startup_art;
mod theme;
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
