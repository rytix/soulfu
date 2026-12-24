// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The whole state of the game.

use crate::base::layout::{init_statics, RUN_STRING, STATICS_END};
use crate::base::mem::{Mem, Ptr};
use crate::platform::Platform;
use crate::prelude::*;
use std::sync::OnceLock;
use std::time::Instant;

#[derive(Default)]
pub struct Game {
    pub character: crate::world::character::CharacterState,
    pub common: crate::base::common::CommonState,
    pub compiler: crate::script::compiler::CompilerState,
    pub damage: crate::world::damage::DamageState,
    pub datafile: crate::assets::datafile::DatafileState,
    pub ddd: crate::assets::ddd::DddState,
    pub display: crate::graphics::display::DisplayState,
    pub engine: crate::engine::EngineState,
    pub experience: crate::world::experience::ExperienceState,
    pub input: crate::platform::input::InputState,
    pub item: crate::world::item::ItemState,
    pub map: crate::world::map::MapState,
    pub message: crate::ui::message::MessageState,
    pub network: crate::network::NetworkState,
    pub object: crate::world::object::ObjectState,
    pub random: crate::base::random::RandomState,
    pub render: crate::graphics::render::RenderState,
    pub room: crate::world::room::RoomState,
    pub script: crate::script::interpreter::ScriptState,
    pub sound: crate::platform::sound::SoundState,
    pub tool: crate::editor::tool::ToolState,
    pub water: crate::graphics::water::WaterState,
    pub skybox: crate::graphics::skybox::SkyboxState,
    pub files: Files,
    pub platform: Platform,
    /// State of the C library style random number generator.
    pub rand_state: u32,
    pub mem: Mem,
}

impl Default for Mem {
    /// The game's memory, with all global arrays in place.
    fn default() -> Self {
        let mut mem = Mem::new(STATICS_END);
        init_statics(&mut mem);
        mem
    }
}

/// Milliseconds since the game started.
pub fn ticks() -> u32 {
    if playtest::active() {
        return playtest::ticks();
    }
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u32
}

// Math on 32 bit floats goes through 64 bit functions, like it did in C.

pub fn sin(x: f32) -> f32 {
    (x as f64).sin() as f32
}

pub fn cos(x: f32) -> f32 {
    (x as f64).cos() as f32
}

pub fn sqrt(x: f32) -> f32 {
    (x as f64).sqrt() as f32
}

pub fn atan(x: f32) -> f32 {
    (x as f64).atan() as f32
}

pub fn atan2(y: f32, x: f32) -> f32 {
    (y as f64).atan2(x as f64) as f32
}

/// Address of a character's data.
pub fn character_ptr(i: u32) -> Ptr {
    MAIN_CHARACTER_DATA + i * CHARACTER_SIZE as u32
}

/// Address of a particle's data.
pub fn particle_ptr(i: u32) -> Ptr {
    MAIN_PARTICLE_DATA + i * PARTICLE_SIZE as u32
}

/// Address of a window's data.
pub fn window_ptr(i: u32) -> Ptr {
    MAIN_WINDOW_DATA + i * WINDOW_SIZE as u32
}

/// Address of one of the strings that scripts can use.
pub fn run_string(i: u32) -> Ptr {
    RUN_STRING + i * MAX_STRING_SIZE as u32
}

/// The string that GetName() and random names end up in.
pub const NAME_STRING: Ptr = RUN_STRING + (MAX_STRING as u32 - 2) * MAX_STRING_SIZE as u32;
/// The string that's shown at the bottom of the screen in developer builds.
pub const DEBUG_STRING: Ptr = RUN_STRING + (MAX_STRING as u32 - 1) * MAX_STRING_SIZE as u32;
