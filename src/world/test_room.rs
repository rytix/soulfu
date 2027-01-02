// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! A room where tests can put characters, with the real scripts of `datadir` and without a window.

use super::character::{BUTTON_PRESS_AND_HOLD, BUTTON_UNPRESS};
use crate::prelude::*;
use crate::script::compiler::function_place;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The archive with everything that's in `datadir` now.  All tests use the same one.
pub(crate) fn archive() -> &'static str {
    static ARCHIVE: OnceLock<PathBuf> = OnceLock::new();
    let archive = ARCHIVE.get_or_init(|| {
        let project = Path::new(env!("CARGO_MANIFEST_DIR"));
        let folder = project.join("target");
        std::fs::create_dir_all(&folder).unwrap();
        // Different test processes may run at the same time, even with the same features.
        // Keep one archive per process so another process cannot truncate it while a room loads.
        // The OnceLock keeps it available after individual TestRooms are dropped.
        let variant = if DEVTOOL { "test_room_devtool" } else { "test_room" };
        let archive = folder.join(format!("{variant}-{}.sdf", std::process::id()));
        let mut game = Box::<Game>::default();
        game.build_archive(&project.join("datadir"), &project.join("language"), archive.to_str().unwrap()).unwrap();
        archive
    });
    archive.to_str().unwrap()
}

/// An arena with a flat floor of 60 feet to each side, and nobody in it.  Fields of the characters are read
/// and written with `room.mem`.
pub struct TestRoom(Box<Game>);

impl Deref for TestRoom {
    type Target = Game;
    fn deref(&self) -> &Game {
        &self.0
    }
}

impl DerefMut for TestRoom {
    fn deref_mut(&mut self) -> &mut Game {
        &mut self.0
    }
}

impl TestRoom {
    pub fn new() -> Self {
        let mut game = Box::<Game>::default();
        game.get_mainbuffer();
        // Nobody edits anything here, and the extra room of each model would need more than a gigabyte
        game.datafile.sdf_dev_size = [0; 16];
        assert!(game.sdf_load(archive()));
        game.sine_table_setup();
        assert!(game.random_setup(5) && game.load_definitions());
        game.sdf_decode(SDF_ALL, false);
        let english = game.sdf_find_filetype("ENGLISH", SDF_FILE_IS_LAN);
        game.engine.language_file[0] = game.sdf_index_get_data(english);
        game.set_language(0);
        game.ddd_magic_update_thing(SDF_ALL);
        game.render_crunch_all(SDF_ALL);
        game.link_scripts();
        game.damage_setup();
        game.character_action_setup();
        game.obj_setup();
        let mut room = TestRoom(game);
        let items = room.file("ITEMREG", SDF_FILE_IS_RUN);
        room.fast_run_script(items, FAST_FUNCTION_SETUP, NULL);
        let [arena, walls] = [room.file("ARENA000", SDF_FILE_IS_SRF), room.file("WALLSET0", SDF_FILE_IS_DDD)];
        room.map_enter_room(arena, walls, -1);
        room.obj_setup();
        room
    }

    pub fn file(&self, name: &str, kind: u8) -> Ptr {
        let index = self.sdf_find_filetype(name, kind);
        assert_ne!(index, NULL, "{name} isn't in the archive");
        self.sdf_index_get_data(index)
    }

    /// Calls a function of a script, such as `WHISCORE.ADDCHARACTER`, for nobody.
    pub fn call(&mut self, function: &str, arguments: &[i32]) -> i32 {
        self.call_as(NULL, function, arguments)
    }

    pub fn call_for(&mut self, ch: Character, function: &str, arguments: &[i32]) -> i32 {
        self.call_as(ch.ptr(), function, arguments)
    }

    /// Calls a script for a character using the interpreter's separate
    /// integer and floating argument stacks; do not pass float bit patterns
    /// through call_for's integer slice.
    pub fn call_for_with_floats(&mut self, ch: Character, function: &str, integers: &[i32], floats: &[f32]) -> i32 {
        self.call_as_with_floats(ch.ptr(), function, integers, floats)
    }
    /// Calls it for any object, such as a window.
    pub fn call_as(&mut self, object: Ptr, function: &str, arguments: &[i32]) -> i32 {
        self.call_as_with_floats(object, function, arguments, &[])
    }

    /// Scripts have separate integer and float argument stacks.
    pub fn call_with_floats(&mut self, function: &str, integers: &[i32], floats: &[f32]) -> i32 {
        self.call_as_with_floats(NULL, function, integers, floats)
    }

    fn call_as_with_floats(&mut self, object: Ptr, function: &str, arguments: &[i32], floats: &[f32]) -> i32 {
        let (script, name) = function.split_once('.').unwrap();
        let place = function_place(&**self, script.as_bytes(), name.as_bytes()).unwrap();
        self.script.current_object_data = object;
        let run = self.file(script, SDF_FILE_IS_RUN);
        let stack = self.mem.enter();
        let list = self.mem.alloca(arguments.len() as u32 * 4 + 4);
        for (i, argument) in arguments.iter().enumerate() {
            self.mem.set_i32(list + i as u32 * 4, *argument);
        }
        let float_list = self.mem.alloca(floats.len() as u32 * 4 + 4);
        self.mem.set_floats(float_list, floats);
        self.run_script(run + place as u32, run, arguments.len() as u8, list, floats.len() as u8, float_list);
        self.mem.leave(stack);
        self.script.return_int
    }

    // ---- the room

    /// Changes the height of the floor where it's asked for.
    pub fn set_floor(&mut self, height: f32, is_there: impl Fn(f32, f32) -> bool) {
        let room = self.common.roombuffer;
        let heights = room + self.mem.u32(room + SRF_HEIGHTMAP_OFFSET);
        let place = |i: i32| (i - ROOM_HEIGHTMAP_SIZE / 2) as f32 / ROOM_HEIGHTMAP_PRECISION;
        for row in 0..ROOM_HEIGHTMAP_SIZE {
            for column in 0..ROOM_HEIGHTMAP_SIZE {
                if is_there(place(column), place(row)) {
                    let at = heights + (row * ROOM_HEIGHTMAP_SIZE + column) as u32 * 2;
                    self.mem.set_i16(at, (height / ROOM_HEIGHTMAP_SCALE) as i16);
                }
            }
        }
    }

    pub fn set_water(&mut self, kind: u8, level: f32) {
        self.room.room_water_type = kind;
        self.room.room_water_level = level;
    }

    /// Puts waypoints in the room, without a way from one to another.
    pub fn set_islands(&mut self, places: &[[f32; 2]]) {
        let count = places.len() as u32;
        let list = self.mem.malloc(2 + count * 8 + count * count);
        self.mem[list] = count as u8;
        for (i, place) in places.iter().enumerate() {
            self.mem.set_floats(list + 2 + i as u32 * 8, place);
            for to in 0..count {
                // It's the same waypoint when there's no way
                self.mem[list + 2 + count * 8 + i as u32 * count + to] = i as u8;
            }
        }
        let room = self.common.roombuffer;
        self.mem.set_u32(room + SRF_WAYPOINT_OFFSET, list.wrapping_sub(room));
    }

    // ---- the characters

    /// Spawns a character that looks to the north (y).
    pub fn spawn(&mut self, script: &str, [x, y]: [f32; 2], team: u8, subtype: u8) -> Character {
        let script = self.file(script, SDF_FILE_IS_RUN);
        self.object.global_spawn_team = team;
        self.object.global_spawn_subtype = subtype;
        let ch = Character::from_ptr(self.obj_spawn(CHARACTER, x, y, 0.0, script, MAX_CHARACTER)).unwrap();
        self.mem.set(ch.spin(), 16384);
        self.character_bone_frame_all();
        assert!(self.mem.get(ch.front_y()) > 0.9, "{}", self.mem.get(ch.front_y()));
        let flags = self.mem.get(ch.flags());
        self.mem.set(ch.flags(), flags | CHAR_ON_GROUND);
        ch
    }

    /// A character that is played.
    pub fn spawn_player(&mut self, place: [f32; 2], class: u8) -> Character {
        self.object.global_spawn_class = class;
        let ch = self.spawn("CPLAYER", place, TEAM_GOOD, 0);
        self.mem.set_u16(LOCAL_PLAYER_CHARACTER, ch.number());
        self.input.player_device_type[0] = PLAYER_DEVICE_KEYBOARD;
        ch
    }

    pub fn is_alive(&self, ch: Character) -> bool {
        self.object.main_character_on[ch.number() as usize] != 0
    }

    pub fn place(&self, ch: Character) -> [f32; 2] {
        [self.mem.get(ch.x()), self.mem.get(ch.y())]
    }

    /// Where it wants to go, from where it is.
    pub fn steps(&self, ch: Character) -> [f32; 2] {
        let [x, y] = self.place(ch);
        [self.mem.get(ch.goto_x()) - x, self.mem.get(ch.goto_y()) - y]
    }

    pub fn run_function(&mut self, ch: Character, function: u32) {
        let script = self.object.main_character_script_start[ch.number() as usize];
        self.fast_run_script(script, function, ch.ptr());
    }

    /// Runs its AI once.
    pub fn think(&mut self, ch: Character) {
        self.run_function(ch, FAST_FUNCTION_AISCRIPT);
    }

    pub fn tell(&mut self, ch: Character, event: u8) {
        self.mem[ch.event()] = event;
        self.run_function(ch, FAST_FUNCTION_EVENT);
    }

    /// Tells it that somebody is in its way.
    pub fn bump(&mut self, ch: Character, other: Character) {
        self.render.global_bump_char = other.number();
        self.tell(ch, EVENT_HIT_CHARACTER);
    }

    pub fn press(&mut self, ch: Character, button: u8) {
        self.mem[ch.event()] = button;
        self.run_function(ch, FAST_FUNCTION_BUTTONEVENT);
    }

    pub fn release(&mut self, ch: Character, button: u8) {
        self.press(ch, button | 8);
    }

    /// Presses a button for `run`, until it's let go.
    pub fn hold_button(&mut self, ch: Character, button: u8) {
        self.character_button_function(ch.number(), BUTTON_PRESS_AND_HOLD, button, 0);
    }

    pub fn let_go_of(&mut self, ch: Character, button: u8) {
        self.character_button_function(ch.number(), BUTTON_UNPRESS, button, 0);
    }

    /// Puts something in the left (0) or right (1) hand.
    pub fn equip(&mut self, ch: Character, hand: u8, item: u16) {
        self.mem.set_item(ch.weapon(hand as u32), item);
        self.run_function(ch, FAST_FUNCTION_MODELSETUP);
    }

    pub fn particles(&self, script: &str) -> Vec<Particle> {
        let file = self.file(script, SDF_FILE_IS_RUN);
        let is_it = |i: &u16| {
            self.object.main_particle_on[*i as usize] != 0
                && self.object.main_particle_script_start[*i as usize] == file
        };
        (0..MAX_PARTICLE).filter(is_it).map(|i| Particle::nth(i as u32)).collect()
    }

    /// The buttons that it pressed, for the next frame.
    pub fn pressed(&self, ch: Character) -> Vec<u8> {
        (0..4).filter(|button| self.mem[ch.button_flags()] & (1 << button) != 0).collect()
    }

    pub fn mount(&mut self, rider: Character, mount: Character) {
        self.mem.set(rider.mount(), mount.number());
        self.mem.set(mount.rider(), rider.number());
        self.tell(mount, EVENT_MOUNTED);
        self.tell(rider, EVENT_MOUNTED);
    }

    pub fn dismount_from(&mut self, mount: Character) {
        self.script.current_object_data = mount.ptr();
        self.dismount();
    }

    // ---- the player

    /// The local player starts to press a button.
    pub fn push(&mut self, button: u8) {
        self.input.player_device_button_pressed[0][button as usize] = true;
    }

    pub fn let_go(&mut self, button: u8) {
        self.input.player_device_button_unpressed[0][button as usize] = true;
    }

    pub fn point(&mut self, direction: [f32; 2]) {
        self.input.player_device_xy[0] = direction;
    }

    // ---- time

    /// Like `run`, but the local player plays too.
    pub fn play(&mut self, frames: u32) {
        self.input.player_device_controls_active[0] = 1;
        self.display.map_side_xy = [1.0, 0.0];
        for _ in 0..frames {
            self.character_local_player_control();
            self.run(1);
        }
    }

    /// Lets the game go on, like the main loop does.
    pub fn run(&mut self, frames: u32) {
        for _ in 0..frames {
            self.character_update_all();
            self.character_collide_all();
            self.particle_update_all();
            self.character_bone_frame_all();
            self.character_refresh_items_all();
            self.arena_training_update();
            self.engine.main_game_frame += 1;
        }
    }
}

#[test]
fn test_archive_is_process_local_and_reused_after_a_room_is_dropped() {
    let path = archive();
    let variant = if DEVTOOL { "test_room_devtool" } else { "test_room" };
    assert!(Path::new(path).ends_with(format!("{variant}-{}.sdf", std::process::id())));
    let first = TestRoom::new();
    assert_ne!(first.file("CPLAYER", SDF_FILE_IS_RUN), NULL);
    drop(first);
    assert_eq!(archive(), path);
    assert!(Path::new(path).is_file());
    let second = TestRoom::new();
    assert_ne!(second.file("CPLAYER", SDF_FILE_IS_RUN), NULL);
    drop(second);
    assert_eq!(archive(), path);
    println!("PID {}: {}", std::process::id(), path);
}
