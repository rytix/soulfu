// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What's in the dungeon, and its rules.

pub mod aggro;
pub mod ammo;
pub mod arcane;
pub mod arcane_target;
#[cfg(test)]
mod arcane_target_cases;
/// Render-only grimoire carried at the hip, lifted while casting.
pub mod grimoire_pose;

#[cfg(test)]
mod arena_gate_tests;
#[cfg(test)]
mod arena_tests;
pub mod arena_training;
/// What the rites of Priests do for a while
pub mod blessing;
/// The body of the Giant Centipede
pub mod centipede;
/// Characters: bumping into each other, bones, drawing and the players' buttons
pub mod character;
/// What happens to each character in a frame: animation, moving, water and timers
pub mod character_update;
#[cfg(test)]
mod class_tests;
#[cfg(test)]
mod creature_tests;
/// Attacks
pub mod damage;
#[cfg(test)]
mod desert_art_tests;
#[cfg(test)]
mod desert_gameplay_tests;
pub mod desert_map;
pub mod desert_seals;
#[cfg(test)]
mod desert_spell_boss_repair_tests;
mod druid_transition;
pub mod dwarf_siege;
mod fortress_visibility;
#[cfg(test)]
mod dwarf_siege_tests;
/// Enchantments, and picking their targets
pub mod enchant;
/// Experience points and levels
pub mod experience;
#[cfg(test)]
mod forest_creature_tests;
/// What looks different in the Forest
pub mod forest_look;
/// The map of the Forest
pub mod forest_map;
pub mod forest_quest;
mod gurmmeroff;
mod hollow_king;
#[cfg(test)]
mod forest_quest_tests;
#[cfg(test)]
mod forest_tests;
/// Items
pub mod item;
mod equipment_visuals;
/// Where characters, windows and particles keep the numbers of their items
pub mod item_slot;
/// What the game knows about each type of item
pub mod item_types;
/// Pulls coins and other things to a player
pub mod magnet;
/// Which rooms there are, and how they're connected
pub mod map;
/// The small map that is always there while playing
pub mod minimap;
pub mod mystic;
pub mod hubbin;
#[cfg(test)]
mod mystic_tests;
/// Creates and removes characters, particles and windows
pub mod object;
#[cfg(test)]
mod original_monster_tests;
/// Particles: moving, hitting and drawing
pub mod particle;
#[cfg(test)]
mod progress_tests;
/// What characters, particles and windows are made of
pub mod records;
/// Rooms: what's in them, finding the way through them and drawing
pub mod room;
/// Builds a room from its file, with its walls, light and heightmap
pub mod room_build;
/// The color of the light in a room
pub mod room_light;
/// Saved games
pub mod save;
#[cfg(test)]
mod scenario_tests;
/// Characters that behave like others
pub mod script_family;
/// Doors and trees that are between the camera and the players
pub mod see_through;
/// Druids turn into animals
pub mod shape;
/// Elves tame animals
pub mod tame;
pub mod npc_speech;
/// Finding somebody to attack, and aiming
pub mod targeting;
#[cfg(test)]
pub mod test_room;
/// Weapons that fly, and look like what they are
pub mod thrown;
#[cfg(test)]
mod tower_mobs_tests;
#[cfg(test)]
mod weapon_tests;
#[cfg(test)]
mod workshop_tests;

#[cfg(test)]
mod castle_port_tests;
#[cfg(test)]
mod dwarf_city_tests;
#[cfg(test)]
mod gnome_city_tests;

#[cfg(test)]
mod staff_motion_tests;

#[cfg(test)]
mod staff_cast_motion_tests;

#[cfg(test)]
mod tower_boss_tests;

/// The mandatory Wizard Tower ascent.
pub mod wizard_tower_map;
pub(crate) mod wizard_visibility;

#[cfg(test)]
mod tower_city_shop_door_tests;

#[cfg(test)]
mod startup_tests;

#[cfg(test)]
mod consolidated_native_tests;

#[cfg(test)]
mod wuff_native_tests;

#[cfg(test)]
mod avatar_r1_tests;

#[cfg(test)]
mod upper_lower_art_tests;
#[cfg(test)]
mod waystone_tests;
#[cfg(test)]
mod waystone_art_tests;

#[cfg(test)]
mod combat_balance_probe;

#[cfg(test)]
mod devourer_native_tests;

#[cfg(test)]
mod devour_ai_tests;
