// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Using files that were changed while the game runs, by the editors or by the network.

use crate::prelude::*;
use std::collections::HashMap;

const UPDATE_END: u8 = 1;
const UPDATE_RECOMPILE: u8 = 2;
const UPDATE_SDFSAVE: u8 = 3;
const UPDATE_SDFREORGANIZE: u8 = 4;

impl Game {
    /// Does one of the UPDATE_ things.  Returns false if the scripts were compiled again, because the current
    /// one can't go on then.
    pub fn update_files(&mut self, what: u8) -> bool {
        match what {
            UPDATE_END => {
                if self.datafile.update_performed {
                    self.use_updated_files();
                }
            }
            UPDATE_RECOMPILE => self.recompile_updated_scripts(),
            UPDATE_SDFSAVE => {
                self.sdf_save(SDF_PATH);
            }
            UPDATE_SDFREORGANIZE => self.reorganize_files(),
            _ => {
                // Reload all of the textures...
                self.display_unload_all_textures();
                self.display_load_all_textures();
            }
        }
        what != UPDATE_RECOMPILE
    }

    fn use_updated_files(&mut self) {
        // Unload all of the textures from the graphics card
        self.display_unload_all_textures();

        // Stop playing any sounds
        self.sound_reset_channels();

        // Decompress any changed data files (ogg, jpg, pcx, etc...)  Overwrites old RAW and RGB and EKO files...
        self.sdf_decode(SDF_FLAG_WAS_UPDATED, false);
        self.ddd_magic_update_thing(SDF_FLAG_WAS_UPDATED);
        self.render_crunch_all(SDF_FLAG_WAS_UPDATED);
        if !DEVTOOL {
            self.compiler.compiler_error = false;
        }
        while !self.src_stage_compile(SRC_FUNCTIONIZE, SDF_ALL) {}

        // Twiddle this and that
        self.datafile.update_active = false;
        self.sdf_flag_clear(SDF_FLAG_WAS_UPDATED);
        self.message.sanitize_file = NULL;
        if !DEVTOOL {
            self.message_reset();
        }
        self.message_setup();

        // Update addresses so things don't explode...
        self.damage_setup();
        self.display_kanji_setup();
        self.run_setup_scripts();

        // Reload the new textures
        self.display_load_all_textures();
    }

    fn recompile_updated_scripts(&mut self) {
        // Get script names for each object
        self.obj_recompile_start();

        // Recompile all of the SRC files that've been updated...
        crate::base::logfile::reset_errors();
        self.src_define_setup();
        self.compiler.compiler_error = false;
        self.src_stage_compile(SRC_HEADERIZE, SDF_FLAG_WAS_UPDATED);
        self.src_stage_compile(SRC_COMPILERIZE, SDF_FLAG_WAS_UPDATED);

        // Relink the RUN files...
        while !self.src_stage_compile(SRC_FUNCTIONIZE, SDF_ALL) {}
        self.damage_setup(); // Need to keep track of PNUMBER.RUN...

        // Fill in the object script addresses based on the names...
        self.obj_recompile_end();
        self.run_setup_scripts();
    }

    /// Takes the deleted files out of the index.  Other files get their numbers, and everything that has the
    /// old number of one of them needs the new one: the scripts, the models, the pictures and the rooms.
    fn reorganize_files(&mut self) {
        let moved = self.sdf_reorganize_index();
        if moved.is_empty() {
            return;
        }
        while !self.src_stage_compile(SRC_FUNCTIONIZE, SDF_ALL) {}

        // Slots have the number of the file plus 1, and 0 for none.  The ones that still had a deleted file don't
        // get the one that's in its place now
        let new_slots: HashMap<u32, u32> =
            moved.iter().flat_map(|(old, new)| [(old + 1, new + 1), (new + 1, 0)]).collect();
        let characters = (0..MAX_CHARACTER as u32).flat_map(|i| (0..15).map(move |n| Character::nth(i).model(n).ptr()));
        let windows = (0..MAX_WINDOW).flat_map(|i| (0..15).map(move |n| Window::nth(i).model(n).ptr()));
        // A model and its 4 textures...  The color isn't a file
        let models = characters.chain(windows).flat_map(|model| (0..5).map(move |n| model + n * 4));
        let images = (0..MAX_PARTICLE as u32).map(|i| Particle::nth(i).image().ptr());
        let rooms = (0..self.map.num_map_room as u32).map(|i| MAP_ROOM_DATA + i * 40);
        for slot in models.chain(images).chain(rooms) {
            if let Some(new) = new_slots.get(&self.mem.u32(slot)) {
                self.mem.set_u32(slot, *new);
            }
        }
        for i in 0..MAX_PARTICLE as u32 {
            // Some particles have other things in this one, so it has to be the number of a picture
            let slot = Particle::nth(i).second_image().ptr();
            if let Some(new @ 1..) = new_slots.get(&self.mem.u32(slot)) {
                if self.mem[self.datafile.sdf_index + (new - 1) * 16 + 4] & 15 == SDF_FILE_IS_RGB {
                    self.mem.set_u32(slot, *new);
                }
            }
        }
    }

    /// Find and run LANGUAGE.Setup() and ITEMREG.Setup()...
    fn run_setup_scripts(&mut self) {
        for name in ["LANGUAGE", "ITEMREG"] {
            let index = self.sdf_find_filetype(name, SDF_FILE_IS_RUN);
            if index != NULL {
                let script = self.sdf_index_get_data(index);
                self.run_script_function(script, FAST_FUNCTION_SETUP, self.common.mainbuffer);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An archive with a picture in each letter, and a deleted file in each space.
    fn game_with(files: &str) -> Box<Game> {
        let mut game = Box::<Game>::default();
        game.sdf_create(0);
        for name in files.bytes() {
            let index = game.sdf_get_new_index();
            let data = game.mem.malloc(16);
            game.mem[data] = name;
            game.sdf_index_set_data(index, data);
            game.mem.slice_mut(index + 4, 12).fill(0);
            game.mem[index + 8] = name;
            if name != b' ' {
                game.mem[index + 4] = SDF_FILE_IS_RGB;
            }
        }
        game
    }

    /// The files that are left, in their order.
    fn files(game: &Game) -> String {
        let numbers = 0..game.datafile.sdf_num_files;
        numbers.map(|i| game.mem[game.sdf_get_file_data(i)] as char).collect()
    }

    #[test]
    fn no_file_is_lost_when_reorganizing() {
        for (before, after) in [
            ("ABC", "ABC"),
            ("A CDE", "AECD"),
            (" B  EFG", "GBFE"),
            ("AB  ", "AB"),
            ("  C ", "C"),
            ("   ", ""),
            ("", ""),
        ] {
            let mut game = game_with(before);
            let free = game.datafile.sdf_extra_files;
            game.reorganize_files();
            assert_eq!(files(&game), after, "from {before:?}");
            assert_eq!(game.datafile.sdf_extra_files - free, (before.len() - after.len()) as i32);
            for name in after.chars() {
                let index = game.sdf_find_filetype(name.to_string().as_str(), SDF_FILE_IS_RGB);
                assert_eq!(game.mem[game.sdf_index_get_data(index)] as char, name);
            }
        }
    }

    #[test]
    fn what_had_a_file_still_has_it() {
        let mut game = game_with(" B  EFG");
        game.map.num_map_room = 1;
        let part = Particle::nth(4000);
        let slots = [
            Character::nth(127).model(14).ptr() + 16,
            Window::nth(3).model(0).ptr(),
            part.image().ptr(),
            part.second_image().ptr(),
            MAP_ROOM_DATA,
        ];
        let data = [1, 4, 5, 6, 6].map(|number| game.sdf_get_file_data(number));
        for (slot, data) in slots.into_iter().zip(data) {
            game.model_slot_set_ptr(slot, data);
        }
        // This one still has the number of a deleted file, where another one goes
        let deleted = Character::nth(0).model(0).ptr();
        game.mem.set_u32(deleted, 1);
        game.reorganize_files();
        assert_eq!(slots.map(|slot| game.model_slot_get_ptr(slot)), data);
        assert_eq!(game.model_slot_get_ptr(deleted), NULL);
        assert_eq!(game.model_slot_get_ptr(Window::nth(3).model(1).ptr()), NULL);
    }
}
