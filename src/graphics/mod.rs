// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Drawing.

/// A camera that follows somebody
pub mod camera;
mod cursor_ray;
mod character_appearance_data;
mod character_palette;
/// Cuts off what can't be seen, for drawing in memory
pub mod clip;
/// The screen: drawing settings, fading and the camera
pub mod display;
/// The functions of OpenGL that the original game used
pub mod gl;
/// Draws with the graphics card
pub mod gpu;
#[cfg(test)]
mod gpu_scenes;
/// Draws in memory
pub mod raster;
/// Models, and their simple shadows
pub mod render;
/// The sky
pub mod skybox;
/// A part of the screen for each player
pub mod split;
mod split_pose_cache;
/// Loads the pictures of the datafile as textures
pub mod texture;
/// Volumetric shadows
pub mod volume;
/// Water
pub mod water;
