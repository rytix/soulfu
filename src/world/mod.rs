// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What's in the dungeon, and its rules.

/// Characters: bumping into each other, bones, drawing and the players' buttons
pub mod character;
/// What happens to each character in a frame: animation, moving, water and timers
pub mod character_update;
/// Attacks
pub mod damage;
/// Enchantments, and picking their targets
pub mod enchant;
/// Experience points and levels
pub mod experience;
/// Items
pub mod item;
/// Which rooms there are, and how they're connected
pub mod map;
/// Creates and removes characters, particles and windows
pub mod object;
/// Particles: moving, hitting and drawing
pub mod particle;
/// What characters, particles and windows are made of
pub mod records;
/// Rooms: building one from its file, finding the way through it and drawing
pub mod room;
/// Saved games
pub mod save;
/// Finding somebody to attack, and aiming
pub mod targeting;
