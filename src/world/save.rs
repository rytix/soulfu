// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Xuln's Saving System: saves and loads the map, the characters and the particles.
//!
//! What was done also goes to "SAVELOG.TXT".

use crate::prelude::*;

/// Writes a line of the log.
macro_rules! note {
    ($game:ident, $log:ident, $($text:tt)*) => {{
        let text = format!($($text)*);
        $game.files.write_str($log, &text);
    }};
}

impl Game {
    /// Opens the file of a save slot.  It's in the home folder, if there's one.
    fn open_save(&mut self, slot: i32, mode: &str) -> u32 {
        self.mem.set_str(FILE, &format!("SAVE{slot}.DAT"));
        let path = match self.get_path_from_home(FILE) {
            NULL => FILE,
            path => path,
        };
        self.fopen(path, mode)
    }

    /// Check if a file corresponding to the specified load slot exists...
    pub fn save_exists(&mut self, slot: i32) -> bool {
        let file = self.open_save(slot, "rb");
        if file == NULL {
            log!("INFO:   Couldn't open SAVE{slot}.DAT");
            return false;
        }
        log!("INFO:   SAVE{slot}.DAT is a valid savefile");
        self.files.close(file);
        true
    }

    /// Saves the map and character data in the specified save slot
    pub fn save_game(&mut self, slot: i32) {
        let file = self.open_save(slot, "wb");
        let log = self.fopen("SAVELOG.TXT", "w");
        if file == NULL {
            log!("ERROR:  Couldn't open SAVE{slot}.DAT");
            self.files.close(log);
            return;
        }
        note!(self, log, "\n\n------------\n***SAVING***\n------------\nSLOT: {slot}\n\n");

        self.save_map(file, log);
        self.save_characters(file, log);
        self.save_particles(file, log);

        // Save Extra Stuff
        self.fwrite(CAMERA_ROTATION_XY, 2, 1, file);
        note!(self, log, "\nCamera Spin: {}\n", self.mem.u16(CAMERA_ROTATION_XY));

        // The End
        self.files.close(file);
        self.files.close(log);
        log!("INFO:   Saving game to Slot {slot}...");
        log!("INFO:   Wrote {} bytes to SAVE{slot}.DAT", self.script.saved_bytes);
    }

    /// Loads the map and character data in the specified save slot
    pub fn load_game(&mut self, slot: i32) {
        let file = self.open_save(slot, "rb");
        let log = self.fopen("SAVELOG.TXT", "w");
        if file == NULL {
            log!("ERROR:  Couldn't open SAVE{slot}.DAT");
            self.files.close(log);
            return;
        }
        note!(self, log, "\n\n------------\n***LOADING***\n------------\nSLOT: {slot}\n\n");

        self.load_map(file, log);
        self.load_characters(file, log);
        self.load_particles(file, log);

        // Load Extra Stuff
        self.fread(CAMERA_ROTATION_XY, 2, 1, file);
        note!(self, log, "   Camera Spin: {}\n", self.mem.u16(CAMERA_ROTATION_XY) as i16);

        // Finish Up
        self.files.close(file);
        self.files.close(log);
        log!("INFO:   Loading game from Slot {slot}");
    }

    /// Saves the name of the file that a slot of a model or an image has, because the file may have
    /// another number when the game is loaded.  The name is also left in `FILE_NAME`.  Without a file the
    /// saved name is empty.
    fn save_file_name(&mut self, slot: Ptr, file: u32) -> Option<i32> {
        let number = match self.model_slot_get_ptr(slot) {
            NULL => 65535,
            data => self.sdf_find_index_by_data(data),
        };
        if number == 65535 {
            for _ in 0..8 {
                self.files.put(0, file);
            }
            return None;
        }
        self.sdf_get_filename(number, FILE_NAME);
        self.fwrite(FILE_NAME, 1, 8, file);
        self.script.saved_bytes += 8;
        Some(number)
    }

    /// Reads the name of a file.  It has up to 8 letters, and the place for it must have 9 bytes.
    fn load_file_name(&mut self, name: Ptr, file: u32) {
        self.clear_name(name);
        self.fread(name, 1, 8, file);
    }

    fn clear_name(&mut self, name: Ptr) {
        let length = self.mem.strlen(name) as u32;
        self.mem.fill(name, 0, length);
    }

    fn save_map(&mut self, file: u32, log: u32) {
        self.files.put(self.map.num_map_room as u8, file);
        note!(self, log, "Num Map Room: {}\n", self.map.num_map_room);
        self.files.put(self.map.map_current_room as u8, file);
        note!(self, log, "Current Room: {}\n\n", self.map.map_current_room);
        self.script.saved_bytes += 2;

        for i in 0..self.map.num_map_room as u32 {
            note!(self, log, "Saving room {i}:\n");
            let room = MAP_ROOM_DATA + i * 40;
            match self.save_file_name(room, file) {
                Some(number) => {
                    note!(self, log, "   SRF FILE INDEX: {number}\n");
                    note!(self, log, "   SRF FILE NAME: {}\n", self.mem.str(FILE_NAME));
                }
                None => note!(self, log, "   ERROR: Index not found!\n"),
            }
            self.fwrite(room + 4, 1, 36, file);
            note!(self, log, "   Wrote room {i} to file\n\n");
            self.script.saved_bytes += 36;
        }
    }

    fn load_map(&mut self, file: u32, log: u32) {
        self.map.num_map_room = self.files.get(file) as u16;
        note!(self, log, "Num Map Room: {}\n", self.map.num_map_room);
        self.map.map_current_room = self.files.get(file) as u16;
        note!(self, log, "Current Room: {}\n\n", self.map.map_current_room);

        for i in 0..self.map.num_map_room as u32 {
            note!(self, log, "Loading room {i}:\n");
            let room = MAP_ROOM_DATA + i * 40;
            self.load_file_name(FILE_NAME, file);
            if self.mem[FILE_NAME] != 0 {
                self.mem.strcat(FILE_NAME, ".SRF");
                note!(self, log, "   SRF FILE NAME: {}\n", self.mem.str(FILE_NAME));
                let data = match self.sdf_find_index(FILE_NAME) {
                    NULL => NULL,
                    index => self.sdf_index_get_data(index),
                };
                self.model_slot_set_ptr(room, data);
                match self.sdf_find_index_by_data(self.model_slot_get_ptr(room)) {
                    65535 => note!(self, log, "   No index found for the specified filename.\n"),
                    number => note!(self, log, "   SRF FILE INDEX: {number}\n"),
                }
            }
            self.fread(room + 4, 1, 36, file);
        }
    }

    /// Writes in the log which characters the players have.
    fn note_players(&mut self, log: u32) {
        for i in 0..MAX_LOCAL_PLAYER as u32 {
            let character = self.mem.u16(LOCAL_PLAYER_CHARACTER + i * 2);
            note!(self, log, "   Player {} Index: {character:3}\n", i + 1);
        }
        note!(self, log, "\n");
    }

    fn save_characters(&mut self, file: u32, log: u32) {
        note!(self, log, "\nSaving Characters:\n");
        self.fwrite(LOCAL_PLAYER_CHARACTER, 2, MAX_LOCAL_PLAYER as u32, file);
        self.note_players(log);
        for i in 0..MAX_CHARACTER as u32 {
            let script_name = MAIN_CHARACTER_SCRIPT_NAME + i * 8;
            let on = self.object.main_character_on[i as usize];
            let reserve_on = self.object.main_character_reserve_on[i as usize];
            self.fwrite(script_name, 1, 8, file);
            self.files.put(on, file);
            self.files.put(reserve_on, file);
            // The rest of the data is the models, which its script chooses again
            self.fwrite(Character::nth(i).ptr(), 1, 255, file);
            let name = self.mem.str(script_name);
            note!(self, log, "   Character {i:3}, Script Name: {name:>8}, On: {on}, Reserve: {reserve_on}\n");
            self.script.saved_bytes += 265;
        }
    }

    fn load_characters(&mut self, file: u32, log: u32) {
        note!(self, log, "\nLoading Characters:\n");
        self.fread(LOCAL_PLAYER_CHARACTER, 2, MAX_LOCAL_PLAYER as u32, file);
        self.note_players(log);
        for i in 0..MAX_CHARACTER as u32 {
            let ch = Character::nth(i);
            let script_name = MAIN_CHARACTER_SCRIPT_NAME + i * 8;
            self.fread(script_name, 1, 8, file);
            let on = self.files.get(file) as u8;
            let reserve_on = self.files.get(file) as u8;
            self.object.main_character_on[i as usize] = on;
            self.object.main_character_reserve_on[i as usize] = reserve_on;
            self.fread(ch.ptr(), 1, 255, file);
            let name = self.mem.str(script_name);
            note!(self, log, "   Character {i}, Script Name: {name}, On: {on}, Reserve: {reserve_on}\n");

            // Find the script start file pointer
            let index = self.sdf_find_filetype(script_name, SDF_FILE_IS_RUN);
            if index != NULL {
                let script = self.sdf_index_get_data(index);
                self.object.main_character_script_start[i as usize] = script;

                // Clear out model assigns, and setup the model again
                self.mem.fill(ch.model(0).ptr(), 0, 15 * 24);
                self.script.looking_for_fast_function = true;
                self.run_script_function(script, FAST_FUNCTION_MODELSETUP, ch.ptr());
            }
        }
    }

    /// Writes in the log what a particle is.
    fn note_particle(&mut self, log: u32, number: u32, first_image: Ptr, second_image: Ptr) {
        let name = self.mem.str(MAIN_PARTICLE_SCRIPT_NAME + number * 8);
        let on = self.object.main_particle_on[number as usize];
        let (first, second) = (self.mem.str(first_image), self.mem.str(second_image));
        note!(self, log, "   Particle {number:4}, Script Name: {name:>8}, On: {on}, ");
        note!(self, log, "Image1: {first:>8}, Image2: {second:>8}\n");
    }

    fn save_particles(&mut self, file: u32, log: u32) {
        note!(self, log, "\nSaving Particles:\n");
        for i in 0..MAX_PARTICLE as u32 {
            let part = Particle::nth(i);
            let script_name = MAIN_PARTICLE_SCRIPT_NAME + i * 8;
            let script = self.object.main_particle_script_start[i as usize];
            if script != NULL {
                self.obj_get_script_name(script, script_name);
            }
            self.fwrite(script_name, 1, 8, file);
            self.files.put(self.object.main_particle_on[i as usize], file);
            self.fwrite(part.ptr(), 1, PARTICLE_SIZE as u32, file);

            // Convert file pointers to filenames
            for (image, name) in [(part.image().ptr(), FILE_NAME2), (part.second_image().ptr(), FILE_NAME)] {
                if self.save_file_name(image, file).is_none() {
                    self.clear_name(FILE_NAME);
                }
                if name != FILE_NAME {
                    self.mem.strcpy(name, FILE_NAME);
                }
            }
            self.note_particle(log, i, FILE_NAME2, FILE_NAME);
            self.script.saved_bytes += PARTICLE_SIZE + 9;
        }
    }

    fn load_particles(&mut self, file: u32, log: u32) {
        note!(self, log, "\nLoading Particles:\n");
        for i in 0..MAX_PARTICLE as u32 {
            let part = Particle::nth(i);
            let script_name = MAIN_PARTICLE_SCRIPT_NAME + i * 8;
            self.fread(script_name, 1, 8, file);
            self.object.main_particle_on[i as usize] = self.files.get(file) as u8;
            self.fread(part.ptr(), 1, PARTICLE_SIZE as u32, file);

            for (image, name) in [(part.image().ptr(), FILE_NAME), (part.second_image().ptr(), FILE_NAME2)] {
                self.load_file_name(name, file);
                if self.mem[name] != 0 {
                    let index = self.sdf_find_filetype(name, SDF_FILE_IS_RGB);
                    if index != NULL {
                        self.model_slot_set_ptr(image, self.sdf_index_get_data(index));
                    }
                }
            }
            self.note_particle(log, i, FILE_NAME, FILE_NAME2);

            // Find the script start file pointer
            let index = self.sdf_find_filetype(script_name, SDF_FILE_IS_RUN);
            if index != NULL {
                self.object.main_particle_script_start[i as usize] = self.sdf_index_get_data(index);
            }
        }
    }
}
