// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Xuln's Saving System: saves and loads the map, the characters and the particles.
//!
//! What was done also goes to "SAVELOG.TXT".
//!
//! Items had numbers of one byte in the first games that were saved.  The other bytes are at the end of
//! the file, so older games can still be loaded: they just end before that.  The quest of the Forest comes
//! after them, for the same reason.

use crate::prelude::*;
use crate::world::forest_quest::ForestQuest;

/// What's before the high bytes of the item numbers.
const HIGH_BYTES_TAG: &[u8; 4] = b"ITEM";
/// How many of them each character has.  The others are only for windows.
const HIGH_BYTES: u32 = 25;
const SAVED_HIGH_BYTES: i32 = HIGH_BYTES_TAG.len() as i32 + MAX_CHARACTER as i32 * HIGH_BYTES as i32;

/// What's before the quest of the Forest.
const QUEST_TAG: &[u8; 4] = b"WOOD";
/// Marker for saves that already use shared ammunition.
const AMMO_TAG: &[u8; 4] = b"AMMO";

// How many bytes are before that: for each room, and for everything else.  The characters and particles
// also have the names of their scripts and images, and whether they're there.
const SAVED_ROOM: i32 = 8 + 36;
const SAVED_CHARACTER: i32 = 8 + 2 + 255;
const SAVED_PARTICLE: i32 = 8 + 1 + PARTICLE_SIZE + 2 * 8;
const SAVED_REST: i32 =
    2 + 2 * MAX_LOCAL_PLAYER + MAX_CHARACTER as i32 * SAVED_CHARACTER + MAX_PARTICLE as i32 * SAVED_PARTICLE + 2;

/// Rooms of the map, in the game's memory
const SIZE_OF_ROOM: u32 = 40;
const ROOM_FLAGS: usize = 13;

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
        self.save_item_high_bytes(file);
        self.save_quest(file);
        AMMO_TAG.iter().for_each(|byte| self.files.put(*byte, file));
        self.script.saved_bytes += AMMO_TAG.len() as i32;
        if self.arcane.0.iter().any(|j| j.encode() != [0; 18]) {
            for byte in *b"ARC1" {
                self.files.put(byte, file);
            }
            for journal in self.arcane.0 {
                for byte in journal.encode() {
                    self.files.put(byte, file);
                }
            }
            self.script.saved_bytes += 4 + 18 * MAX_CHARACTER as i32;
        }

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

        // The characters choose their models as soon as they're loaded, and that depends on their items
        // and on the quest
        if !self.load_item_high_bytes(file) {
            log!("INFO:   SAVE{slot}.DAT is from before there were more than 256 items");
        }
        self.load_quest(file);
        let (ammo, journals) = self.load_extensions(file);
        self.load_map(file, log);
        self.load_characters(file, log, !ammo, !journals);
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
        remember_visits(self.mem.slice_mut(MAP_ROOM_DATA, self.map.num_map_room as u32 * SIZE_OF_ROOM));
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

    fn load_characters(&mut self, file: u32, log: u32, old_ammo: bool, old_orbs: bool) {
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
            if old_orbs
                && (on != 0 || reserve_on != 0)
                && self.mem.str(script_name) == "CPLAYER"
                && self.mem[ch.class()] == 1
            {
                self.arcane.0[i as usize].migrate(&mut self.mem, ch);
            }
            // Old saves stored separate Sniper shots and ten-round boxes. Consolidate them only for players.
            if old_ammo
                && (on != 0 || reserve_on != 0)
                && self.mem.str(script_name) == "CPLAYER"
                && self.mem[ch.class()] == 3
            {
                crate::world::ammo::migrate(&mut self.mem, ch);
            }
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

    fn save_item_high_bytes(&mut self, file: u32) {
        HIGH_BYTES_TAG.iter().for_each(|letter| self.files.put(*letter, file));
        for i in 0..MAX_CHARACTER as u32 {
            self.fwrite(Character::nth(i).item_high_bytes().ptr(), 1, HIGH_BYTES, file);
        }
        self.script.saved_bytes += SAVED_HIGH_BYTES;
    }

    /// Reads them before the rest of the file, and goes back to its start.  Returns false if the file
    /// doesn't have them.  Then all of the numbers are small.
    fn load_item_high_bytes(&mut self, file: u32) -> bool {
        let rooms = self.files.get(file).max(0);
        self.files.seek(file, rooms * SAVED_ROOM + SAVED_REST, SEEK_SET);
        let has_them = HIGH_BYTES_TAG.iter().all(|letter| self.files.get(file) == *letter as i32);
        for i in 0..MAX_CHARACTER as u32 {
            let bytes = Character::nth(i).item_high_bytes().ptr();
            self.mem.fill(bytes, 0, 32);
            if has_them {
                self.fread(bytes, 1, HIGH_BYTES, file);
            }
        }
        self.files.seek(file, 0, SEEK_SET);
        has_them
    }

    fn save_quest(&mut self, file: u32) {
        let bytes = self.map.forest_quest.saved();
        QUEST_TAG.iter().chain(&bytes).for_each(|byte| self.files.put(*byte, file));
        self.script.saved_bytes += (QUEST_TAG.len() + bytes.len()) as i32;
    }

    /// Reads it before the rest of the file, and goes back to its start.  Older games haven't started it.
    fn load_quest(&mut self, file: u32) {
        let rooms = self.files.get(file).max(0);
        self.files.seek(file, rooms * SAVED_ROOM + SAVED_REST + SAVED_HIGH_BYTES, SEEK_SET);
        let has_it = QUEST_TAG.iter().all(|letter| self.files.get(file) == *letter as i32);
        self.map.forest_quest = match has_it {
            true => ForestQuest::from_saved(std::array::from_fn(|_| self.files.get(file).max(0) as u8)),
            false => ForestQuest::default(),
        };
        self.files.seek(file, 0, SEEK_SET);
    }

    fn load_extensions(&mut self, file: u32) -> (bool, bool) {
        let rooms = self.files.get(file).max(0);
        let at = rooms * SAVED_ROOM
            + SAVED_REST
            + SAVED_HIGH_BYTES
            + QUEST_TAG.len() as i32
            + ForestQuest::SAVED_BYTES as i32;
        self.files.seek(file, at, SEEK_SET);
        let found = AMMO_TAG.iter().all(|letter| self.files.get(file) == *letter as i32);
        self.arcane = Default::default();
        let journals = found && b"ARC1".iter().all(|b| self.files.get(file) == *b as i32);
        if journals {
            for j in &mut self.arcane.0 {
                let mut bytes = [0; 18];
                for b in &mut bytes {
                    let n = self.files.get(file);
                    if n < 0 {
                        self.files.seek(file, 0, SEEK_SET);
                        self.arcane = Default::default();
                        return (found, false);
                    }
                    *b = n as u8;
                }
                *j = crate::world::arcane::Journal::decode(bytes);
            }
        }
        self.files.seek(file, 0, SEEK_SET);
        (found, journals)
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

/// Games from version 1.0 don't know which rooms the players have been to.  Then all rooms on the map count as
/// visited, so that nobody gets a reward for going back to them.
fn remember_visits(rooms: &mut [u8]) {
    let flags = |room: &[u8]| room[ROOM_FLAGS];
    let rooms = rooms.as_chunks_mut::<{ SIZE_OF_ROOM as usize }>().0;
    // Every game starts in the first room
    if rooms.first().is_none_or(|first| flags(first) & MAP_ROOM_FLAG_VISITED != 0) {
        return;
    }
    for room in rooms.iter_mut().filter(|room| flags(*room) & MAP_ROOM_FLAG_FOUND != 0) {
        room[ROOM_FLAGS] |= MAP_ROOM_FLAG_VISITED;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base::field::Field;
    use crate::world::item_slot::ItemSlot;

    /// A saved game without its last part, but with this many rooms.
    fn old_file(rooms: u8) -> Vec<u8> {
        let mut bytes = vec![7; (rooms as i32 * SAVED_ROOM + SAVED_REST) as usize];
        bytes[0] = rooms;
        bytes
    }

    /// Has the items that were in the game before, and then loads what it can from this file.
    fn load(name: &str, bytes: &[u8], items: &[(Field<ItemSlot>, u16)]) -> (Box<Game>, bool) {
        let path = std::env::temp_dir().join(format!("soulfu_{}_{name}", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        let mut game = Box::<Game>::default();
        items.iter().for_each(|(slot, item)| game.mem.set_item(*slot, *item));
        let file = game.fopen(path.to_str().unwrap(), "rb");
        let has_them = game.load_item_high_bytes(file);
        assert_eq!(game.files.tell(file), 0, "the rest is read from the start");
        game.files.close(file);
        std::fs::remove_file(path).unwrap();
        (game, has_them)
    }

    #[test]
    fn big_item_numbers_are_loaded() {
        let mut bytes = old_file(142);
        assert_eq!(bytes.len(), 503028, "the size of a real one");
        bytes.extend(HIGH_BYTES_TAG);
        for number in 0..MAX_CHARACTER {
            bytes.extend([number as u8 & 15; HIGH_BYTES as usize]);
        }
        let last = Character::nth(MAX_CHARACTER as u32 - 1);
        let items = [(Character::nth(3).item(0), 200), (last.weapon(1), 0x0105), (last.leg_armor(), 4)];
        let (game, has_them) = load("new", &bytes, &items);
        assert!(has_them);
        let loaded = items.map(|(slot, _)| game.mem.item(slot));
        assert_eq!(loaded, [0x0300 | 200, 0x0f05, 0x0f04]);
    }

    #[test]
    fn the_quest_of_the_forest_is_loaded() {
        let path = std::env::temp_dir().join(format!("soulfu_{}_quest", std::process::id()));
        let mut old = old_file(3);
        old.extend(HIGH_BYTES_TAG);
        old.resize(old.len() + MAX_CHARACTER as usize * HIGH_BYTES as usize, 0);
        let mut game = Box::<Game>::default();
        game.map.forest_quest.set_stage(1, 2);
        let name = path.to_str().unwrap();

        let file = game.fopen(name, "wb");
        old.iter().for_each(|byte| game.files.put(*byte, file));
        game.save_quest(file);
        game.files.close(file);
        let quest = game.map.forest_quest;
        for (bytes, expected) in [(None, quest), (Some(&old), ForestQuest::default())] {
            if let Some(bytes) = bytes {
                std::fs::write(&path, bytes).unwrap();
            }
            game.map.forest_quest.set_stage(3, 1);
            let file = game.fopen(name, "rb");
            game.load_quest(file);
            assert_eq!(game.files.tell(file), 0, "the rest is read from the start");
            game.files.close(file);
            assert_eq!(game.map.forest_quest, expected);
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn old_games_have_visited_all_of_their_map() {
        const FOUND: u8 = MAP_ROOM_FLAG_FOUND | MAP_ROOM_FLAG_OUTSIDE;
        const BOTH: u8 = FOUND | MAP_ROOM_FLAG_VISITED;
        let loaded = |flags: [u8; 3]| {
            let mut rooms = [0; 3 * SIZE_OF_ROOM as usize];
            flags.iter().enumerate().for_each(|(i, flags)| rooms[i * SIZE_OF_ROOM as usize + ROOM_FLAGS] = *flags);
            remember_visits(&mut rooms);
            [0, 1, 2].map(|i| rooms[i * SIZE_OF_ROOM as usize + ROOM_FLAGS])
        };
        assert_eq!(loaded([FOUND, FOUND, MAP_ROOM_FLAG_BOSS]), [BOTH, BOTH, MAP_ROOM_FLAG_BOSS]);
        assert_eq!(loaded([BOTH, FOUND, BOTH]), [BOTH, FOUND, BOTH], "the second one is from a map");
        remember_visits(&mut []);
    }

    #[test]
    fn old_games_have_small_item_numbers() {
        // It's left from the game that was being played
        let carried = Character::nth(5).weapon(1);
        for (name, bytes) in [("old", old_file(9)), ("cut", old_file(9)[..1000].to_vec()), ("empty", vec![])] {
            let (game, has_them) = load(name, &bytes, &[(carried, 300)]);
            assert!(!has_them, "{name}");
            assert_eq!(game.mem.item(carried), 300 & 255, "{name}");
        }
    }
}
