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
use crate::world::dwarf_siege::DwarfSiege;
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
const SIEGE_TAG: &[u8; 4] = b"SIEG";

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
        if self.network_guest_readonly(){return;}
        let file = self.open_save(slot, "wb");
        let log = self.fopen("SAVELOG.TXT", "w");
        if file == NULL {
            log!("ERROR:  Couldn't open SAVE{slot}.DAT");
            self.files.close(log);
            return;
        }
        note!(self, log, "\n\n------------\n***SAVING***\n------------\nSLOT: {slot}\n\n");

        self.save_campaign_data(file, log);

        // The End
        self.files.close(file);
        self.files.close(log);
        log!("INFO:   Saving game to Slot {slot}...");
        log!("INFO:   Wrote {} bytes to SAVE{slot}.DAT", self.script.saved_bytes);
    }

    /// Save only the original campaign during practice.
    pub(crate) fn save_campaign_data(&mut self, file: u32, log: u32) {
        let mut checkpoint = self.arena_training.take_checkpoint();
        if let Some(checkpoint) = checkpoint.as_mut() {
            checkpoint.swap(self);
        }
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
        if self.arcane.0.iter().any(|j| j.encode() != [0; 26]) {
            let extended = self.arcane.0.iter().any(|j| j.legacy_encode().is_none());
            let tag = if extended { b"ARC2" } else { b"ARC1" };
            for &byte in tag {
                self.files.put(byte, file);
            }
            for journal in self.arcane.0 {
                if extended {
                    for byte in journal.encode() {
                        self.files.put(byte, file);
                    }
                } else if let Some(bytes) = journal.legacy_encode() {
                    for byte in bytes {
                        self.files.put(byte, file);
                    }
                }
            }
            self.script.saved_bytes += 4 + (if extended { 26 } else { 18 }) * MAX_CHARACTER as i32;
        }

        SIEGE_TAG.iter().chain(&[self.map.dwarf_siege.saved()]).for_each(|byte| self.files.put(*byte, file));
        self.script.saved_bytes += 5;
        if let Some(checkpoint) = checkpoint.as_mut() {
            checkpoint.swap(self);
        }
        self.arena_training.replace_checkpoint(checkpoint);
    }

    /// Loads the map and character data in the specified save slot
    pub fn load_game(&mut self, slot: i32) {
        if self.network_guest_readonly(){return;}
        let file = self.open_save(slot, "rb");
        let log = self.fopen("SAVELOG.TXT", "w");
        if file == NULL {
            log!("ERROR:  Couldn't open SAVE{slot}.DAT");
            self.files.close(log);
            return;
        }
        note!(self, log, "\n\n------------\n***LOADING***\n------------\nSLOT: {slot}\n\n");

        self.load_campaign_data(file, log);

        // Finish Up
        self.files.close(file);
        self.files.close(log);
        log!("INFO:   Loading game from Slot {slot}");
    }

    pub(crate) fn load_campaign_data(&mut self, file: u32, log: u32) {
        self.arena_training = Default::default();
        self.mystic.forget_all();
        self.hubbin.forget_all();
        // The characters choose their models as soon as they're loaded, and that depends on their items
        // and on the quest
        if !self.load_item_high_bytes(file) {
            log!("INFO:   Save is from before there were more than 256 items");
        }
        self.load_quest(file);
        let (ammo, journals) = self.load_extensions(file);
        self.load_map(file, log);
        self.load_characters(file, log, !ammo, !journals);
        for player in 0..MAX_LOCAL_PLAYER as usize {
            let number = self.mem.u16(LOCAL_PLAYER_CHARACTER + player as u32 * 2);
            if number < MAX_CHARACTER && self.mem[Character::nth(number as u32).class()] == 5 {
                self.wheel_close(player);
            }
        }
        self.desert_claim_seals();
        self.load_particles(file, log);

        // Load Extra Stuff
        self.fread(CAMERA_ROTATION_XY, 2, 1, file);
        note!(self, log, "   Camera Spin: {}\n", self.mem.u16(CAMERA_ROTATION_XY) as i16);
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

    /// Known extensions are optional and ordered independently. Stop at unknown, duplicate
    /// or incomplete records instead of searching arbitrary bytes for a marker.
    fn load_extensions(&mut self, file: u32) -> (bool, bool) {
        let rooms = self.files.get(file).max(0);
        let at = rooms * SAVED_ROOM
            + SAVED_REST
            + SAVED_HIGH_BYTES
            + QUEST_TAG.len() as i32
            + ForestQuest::SAVED_BYTES as i32;
        self.files.seek(file, at, SEEK_SET);
        self.arcane = Default::default();
        self.map.dwarf_siege = DwarfSiege::default();
        let (mut ammo, mut journals, mut siege) = (false, false, false);
        for _ in 0..3 {
            let tag = std::array::from_fn::<_, 4, _>(|_| self.files.get(file));
            if tag == AMMO_TAG.map(i32::from) && !ammo {
                ammo = true;
            } else if tag == SIEGE_TAG.map(i32::from) && !siege {
                let value = self.files.get(file);
                if value < 0 {
                    break;
                }
                self.map.dwarf_siege = DwarfSiege::from_saved(value as u8);
                siege = true;
            } else if (tag == b"ARC1".map(i32::from) || tag == b"ARC2".map(i32::from)) && !journals {
                let extended = tag == b"ARC2".map(i32::from);
                let size = if extended { 26 } else { 18 };
                let mut decoded = crate::world::arcane::Library::default();
                let mut complete = true;
                for j in &mut decoded.0 {
                    let mut bytes = [0u8; 26];
                    for byte in &mut bytes[..size] {
                        let n = self.files.get(file);
                        if n < 0 {
                            complete = false;
                            break;
                        }
                        *byte = n as u8;
                    }
                    if !complete {
                        break;
                    }
                    *j = if extended {
                        crate::world::arcane::Journal::decode(bytes)
                    } else {
                        crate::world::arcane::Journal::decode_legacy(bytes[..18].try_into().unwrap())
                    };
                }
                if !complete {
                    break;
                }
                self.arcane = decoded;
                journals = true;
            } else {
                break;
            }
        }
        self.files.seek(file, 0, SEEK_SET);
        (ammo, journals)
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

    #[test]
    fn archive_file_at_high_index_keeps_the_same_eight_byte_save_name() {
        let path = std::env::temp_dir().join(format!("soulfu-sdf-save-name-{}.dat", std::process::id()));
        let mut game = Box::<Game>::default();
        assert!(game.sdf_create((SDF_MAX_FILES - 1) as u32));
        assert!(game.sdf_allocate());
        game.mem.fill(game.datafile.sdf_index, 0, (SDF_MAX_FILES * 16) as u32);
        let stack = game.mem.enter();
        let name = game.mem.alloca(9);
        game.mem.set_str(name, "HIMAPEND");
        assert!(game.sdf_add_decoded(name, SDF_FILE_IS_SRF, &[1, 2, 3]));
        let index = game.sdf_find_filetype("HIMAPEND", SDF_FILE_IS_SRF);
        assert_eq!(game.sdf_index_to_num(index), SDF_MAX_FILES - 1);
        let data = game.sdf_index_get_data(index);
        let slot = game.mem.alloca(4);
        game.model_slot_set_ptr(slot, data);
        let file = game.fopen(path.to_str().unwrap(), "wb");
        assert_ne!(file, NULL);
        assert_eq!(game.save_file_name(slot, file), Some(SDF_MAX_FILES - 1));
        game.files.close(file);
        assert_eq!(std::fs::read(&path).unwrap(), b"HIMAPEND");
        let file = game.fopen(path.to_str().unwrap(), "rb");
        game.load_file_name(name, file);
        game.files.close(file);
        assert_eq!(game.sdf_find_filetype(name, SDF_FILE_IS_SRF), index);
        assert_eq!(game.model_slot_get_ptr(slot), data);
        game.mem.leave(stack);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn desert_extensions_accept_arc1_arc2_ammo_and_siege_in_all_known_orders() {
        let path = std::env::temp_dir().join(format!("soulfu-stage2-ext-{}.dat", std::process::id()));
        let mut old = old_file(3);
        old.extend(HIGH_BYTES_TAG);
        old.resize(old.len() + MAX_CHARACTER as usize * HIGH_BYTES as usize, 0);
        old.extend(QUEST_TAG);
        old.extend([0; ForestQuest::SAVED_BYTES]);
        let mut journal = [0u8; 18];
        journal[0] = 3;
        journal[4] = 3;
        journal[8] = 1;
        journal[13] = 2;
        let expected = crate::world::arcane::Journal::decode_legacy(journal).encode();
        let mut extended = [0u8; 26];
        extended[..4].copy_from_slice(&journal[..4]);
        extended[8..12].copy_from_slice(&journal[4..8]);
        extended[16..25].copy_from_slice(&journal[8..17]);
        extended[4] = 1; // page 33 (Sunseal), above the old u32 mask
        extended[12] = 1;
        extended[24] = 33;
        let regional = crate::world::arcane::Journal::decode(extended).encode();
        let mut game = Box::<Game>::default();
        for count in [1usize, 2, 4] {
            for state in [0u8, 1, 5, 64, 128] {
                for version in [b"ARC1", b"ARC2"] {
                    for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
                        let mut bytes = old.clone();
                        for kind in order {
                            match kind {
                                0 => bytes.extend(AMMO_TAG),
                                1 => {
                                    bytes.extend(version);
                                    for i in 0..MAX_CHARACTER as usize {
                                        if version == b"ARC1" {
                                            bytes.extend(if i < count { journal } else { [0; 18] });
                                        } else {
                                            bytes.extend(if i < count { extended } else { [0; 26] });
                                        }
                                    }
                                }
                                _ => {
                                    bytes.extend(SIEGE_TAG);
                                    bytes.push(state);
                                }
                            }
                        }
                        std::fs::write(&path, bytes).unwrap();
                        for _ in 0..2 {
                            let file = game.fopen(path.to_str().unwrap(), "rb");
                            assert_eq!(game.load_extensions(file), (true, true));
                            assert_eq!(game.files.tell(file), 0);
                            game.files.close(file);
                            assert_eq!(game.map.dwarf_siege, DwarfSiege::from_saved(state));
                            for (i, actual) in game.arcane.0.iter().enumerate() {
                                let journal = if version == b"ARC2" { regional } else { expected };
                                assert_eq!(actual.encode(), if i < count { journal } else { [0; 26] });
                            }
                        }
                    }
                }
            }
        }
        for (suffix, flags, warning) in [
            (b"".as_slice(), (false, false), 0),
            (b"AMMOAMMOSIEG\x80".as_slice(), (true, false), 0),
            (b"AMMOARC2\0\0SIEG\x80".as_slice(), (true, false), 0),
            (b"SIEG\x80UNKNOWNAMMO".as_slice(), (false, false), 2),
            (b"AMMOSIEG".as_slice(), (true, false), 0),
        ] {
            let mut bytes = old.clone();
            bytes.extend(suffix);
            std::fs::write(&path, bytes).unwrap();
            let file = game.fopen(path.to_str().unwrap(), "rb");
            assert_eq!(game.load_extensions(file), flags);
            game.files.close(file);
            assert_eq!(game.map.dwarf_siege.warning(), warning);
            assert_eq!(game.arcane.0[0].encode(), [0; 26]);
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn mixed_party_campaign_save_and_repeated_load_preserve_ammo_journals_and_siege() {
        use crate::world::{ammo::item_for, test_room::TestRoom};
        let path = std::env::temp_dir().join(format!("soulfu-stage2-party-{}.dat", std::process::id()));
        for count in [1u32, 2, 4] {
            for first in [1u8, 3] {
                let mut room = TestRoom::new();
                room.call("MAPGEN.SETUP", &[]);
                let mut heroes = Vec::new();
                for p in 0..count {
                    let class = if p % 2 == 0 { first } else { 4 - first };
                    heroes.push((room.spawn_player([p as f32 * 5.0, 0.0], class), class));
                }
                for (p, &(ch, _)) in heroes.iter().enumerate() {
                    room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, ch.number());
                    room.input.player_device_type[p] = PLAYER_DEVICE_JOYSTICK_1 + p as u8;
                    room.input.player_device_controls_active[p] = 1;
                }
                let mut expected = Vec::new();
                for &(ch, class) in &heroes {
                    if class == 3 {
                        for i in 0..16 {
                            room.mem.set_item(ch.item(i), 0);
                        }
                        room.mem.set_item(ch.item(3), item_for(44));
                        room.mem.set_item(ch.item(11), item_for(9));
                        room.mem[ch.shots(1)] = 3;
                    } else {
                        room.equip(ch, 0, 369);
                        room.equip(ch, 1, 364);
                        room.arcane_set(ch.number() as i32, 0, 375);
                        assert!(room.arcane_set(ch.number() as i32, 2, 357));
                        assert!(room.arcane_set(ch.number() as i32, 18, 357));
                    }
                    expected.push(room.arcane.0[ch.number() as usize].encode());
                }
                assert!(room.map.dwarf_siege.advance_warning(1));
                let file = room.fopen(path.to_str().unwrap(), "wb");
                assert_ne!(file, 0);
                room.save_campaign_data(file, 0);
                room.files.close(file);
                for _ in 0..2 {
                    room.arcane = Default::default();
                    room.map.dwarf_siege = Default::default();
                    let file = room.fopen(path.to_str().unwrap(), "rb");
                    room.load_campaign_data(file, 0);
                    room.files.close(file);
                    assert_eq!(room.map.dwarf_siege.warning(), 1);
                    for (p, &(ch, class)) in heroes.iter().enumerate() {
                        assert_eq!(room.mem.u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2), ch.number());
                        assert_eq!(room.arcane.0[ch.number() as usize].encode(), expected[p]);
                        if class == 3 {
                            assert_eq!(room.mem.item(ch.item(3)), item_for(44));
                            assert_eq!(room.mem.item(ch.item(11)), item_for(9));
                            assert_eq!(room.ammo_get(ch.ptr() as i32, 0), 53);
                            assert_eq!(room.mem[ch.shots(1)], 3);
                        } else {
                            assert_eq!(room.mem.item(ch.weapon(0)), 369);
                            assert_eq!(room.mem.item(ch.weapon(1)), 364);
                        }
                    }
                }
            }
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn native_loader_restores_exact_later_town_positions_party_and_quest() {
        use crate::script::system::{SYS_CAMERARESET,SYS_LOAD,SYS_STARTGAME,SYS_MESSAGERESET};
        use crate::world::test_room::TestRoom;
        use std::path::PathBuf;

        // Never look at or write a real user's SAVE1..SAVE12. The established
        // QA runner supplies this process-isolated home, just like scenario_tests.
        let qa = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/qa-home").canonicalize().expect("isolated QA home required for native SYS_LOAD");
        for var in ["HOME","USERPROFILE"] {
            assert_eq!(PathBuf::from(std::env::var_os(var).expect("isolated QA profile")).canonicalize().unwrap(),qa,"refuse native save/load outside isolated QA profile");
        }
        let dir = qa.join(".soulfu");
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(dir.canonicalize().unwrap().parent(),Some(qa.as_path()),"refuse redirected .soulfu folder");
        struct ScratchSave(PathBuf);
        impl Drop for ScratchSave {
            fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); }
        }

        // Exact absolute position and floor, plus independent actor identity,
        // inventory, actual equip slots, XP, gold, health/mana and ownership.
        let snapshot = |room: &TestRoom,ch: Character| {
            ([ch.x(),ch.y(),ch.z(),ch.floor_z()].map(|f|room.mem.get(f).to_bits()),
             room.mem.get(ch.spin()), [room.mem.item(ch.weapon(0)),room.mem.item(ch.weapon(1))],
             [room.mem.item(ch.item(0)),room.mem.item(ch.item(5))], room.mem.get(ch.money()),
             room.mem.get(ch.experience()), [room.mem[ch.hits()],room.mem[ch.hits_max()],room.mem[ch.mana()],room.mem[ch.mana_max()]],
             room.mem.get(ch.owner()),room.mem[ch.team()])
        };
        for count in [1usize,2,4] {
            let mut room = TestRoom::new();
            room.call("MAPGEN.SETUP",&[]);
            room.call("MAPGEN.SETCURRENTROOM",&[0]);
            let city_file=room.file("WIZCITY0",SDF_FILE_IS_SRF) as i32;
            let town=(1..room.map.num_map_room as i32).find(|&n|room.map_get(n,MAP_ROOM_SRF)==Some(city_file)).expect("actual later Wizard Tower town");
            room.call("MAPGEN.SETCURRENTROOM",&[town]);
            assert_eq!(room.call("MAPGEN.GETCURRENTROOM",&[]),town);
            assert_eq!(room.call("WPAUSE.CANSAVE",&[]),MAP_ROOM_FLAG_TOWN as i32);
            let regions=room.map.num_map_room;
            // Native shop markers span three actual walkable elevations (-8,0,+8).
            // Select interior flat nearby points; no reliance on room rotation.
            let mut shops=room.particles("PSHOP");
            shops.sort_by_key(|p|room.mem[p.misc(7)]);
            assert_eq!(shops.len(),4);
            let markers:Vec<[f32;3]>=shops.iter().map(|p|[p.x(),p.y(),p.z()].map(|f|room.mem.get(f))).collect();
            let mut spots:Vec<[f32;3]>=Vec::new();
            let mut safe_spot=|room:&TestRoom,marker:[f32;3]| {
                let [mx,my,mz]=marker;
                let distance=mx.hypot(my);
                assert!(distance>1.0);
                let [ix,iy]=[-mx/distance,-my/distance];
                for inward in [3.0f32,4.0,2.0,5.0,6.0,0.0] {
                    for across in [0.0f32,3.6,-3.6,5.0,-5.0,1.8,-1.8] {
                        let x=mx+ix*inward-iy*across;
                        let y=my+iy*inward+ix*across;
                        let z=room.room_heightmap_height(room.common.roombuffer,x,y);
                        if (z-mz).abs()>1.5 || spots.iter().any(|s|(s[0]-x).hypot(s[1]-y)<3.0) { continue; }
                        let flat=[[-0.8,0.0],[0.8,0.0],[0.0,-0.8],[0.0,0.8]].iter().all(|d|
                            (room.room_heightmap_height(room.common.roombuffer,x+d[0],y+d[1])-z).abs()<0.45);
                        if flat { let p=[x,y,z]; spots.push(p); return p; }
                    }
                }
                panic!("no native flat safe saving position near actual shop marker {marker:?}");
            };
            let points:Vec<_>=markers.iter().take(count).map(|&p|safe_spot(&room,p)).collect();
            let pet_point=safe_spot(&room,markers[0]);
            assert!(points[0][2].abs()>1.0,"test includes a genuine nonzero floor elevation");
            if count>1 { assert!((points[0][2]-points[1][2]).abs()>2.0,"independent floors"); }
            let place=|room:&mut TestRoom,ch:Character,[x,y,z]:[f32;3]| {
                room.mem.set_floats(ch.ptr(),&[x,y,z,x,y]);
                room.mem.set(ch.floor_z(),z);
                room.mem.set(ch.velocity(),[0.0;3]);
                room.mem[ch.action()]=ACTION_STAND;
                room.mem[ch.default_action()]=ACTION_STAND;
            };
            let mut heroes=Vec::new();
            room.input.player_device_type=[PLAYER_DEVICE_NONE;4];
            for slot in 0..4 { room.mem.set_u16(LOCAL_PLAYER_CHARACTER+slot*2,65535); }
            for (i,&p) in points.iter().enumerate() {
                room.object.global_spawn_class=1; // actual native Wizard equipment
                let hero=room.spawn("CPLAYER",[p[0],p[1]],TEAM_GOOD,0);
                room.mem.set_u16(LOCAL_PLAYER_CHARACTER+i as u32*2,hero.number());
                room.input.player_device_type[i]=PLAYER_DEVICE_JOYSTICK_1+i as u8;
                room.object.main_character_reserve_on[hero.number() as usize]=1;
                room.equip(hero,0,369);
                room.equip(hero,1,364);
                room.mem.set_item(hero.item(0),375);
                room.mem.set_item(hero.item(5),152);
                room.mem.set(hero.money(),120+31*i as u16);
                room.mem.set(hero.experience(),100+79*i as u16);
                room.mem[hero.hits_max()]=60;
                room.mem[hero.hits()]=31+i as u8;
                room.mem[hero.mana_max()]=48;
                room.mem[hero.mana()]=20+i as u8;
                room.mem.set(hero.spin(),1234+i as u16*6000);
                place(&mut room,hero,p);
                heroes.push(hero);
            }
            let pet=room.spawn("CRAT",[pet_point[0],pet_point[1]],TEAM_GOOD,0);
            room.mem[pet.team()]=TEAM_GOOD;
            room.mem.set(pet.owner(),heroes[0].number());
            room.mem.set(pet.spin(),47000);
            place(&mut room,pet,pet_point);
            let actors:Vec<_>=heroes.iter().copied().chain(std::iter::once(pet)).collect();
            let expected:Vec<_>=actors.iter().map(|&ch|snapshot(&room,ch)).collect();
            for (part,stage) in [3,3,3,2,2].into_iter().enumerate() { room.map.forest_quest.set_stage(part as i32,stage); assert_eq!(room.map.forest_quest.stage(part as i32),stage); }
            let quest=room.map.forest_quest;
            let siege=DwarfSiege::from_saved(5);
            room.map.dwarf_siege=siege;
            let flags=[room.map_get(0,MAP_ROOM_FLAGS),room.map_get(town,MAP_ROOM_FLAGS)];
            assert_eq!(room.map_get(0,MAP_ROOM_LAST_TOWN),Some(town));
            let slot=-(std::process::id() as i32*10+count as i32);
            let path=crate::home_path(&format!("SAVE{slot}.DAT")).expect("safe QA save path");
            assert_eq!(path.parent().unwrap().canonicalize().unwrap(),dir.canonicalize().unwrap());
            // Fail closed if the unique slot somehow exists; never overwrite it.
            std::fs::OpenOptions::new().write(true).create_new(true).open(&path).unwrap();
            let file_guard=ScratchSave(path);
            let f=room.fopen(file_guard.0.to_str().unwrap(),"wb");
            assert_ne!(f,NULL);
            room.save_campaign_data(f,0);
            room.files.close(f);
            assert_eq!(room.system_get(SYS_LOAD,slot,0),1);

            // Discard every live actor and move the running world to the opening
            // town so a false success from still-live objects is impossible.
            room.obj_setup();
            room.map.forest_quest=ForestQuest::default();
            room.map.dwarf_siege=DwarfSiege::default();
            room.call("MAPGEN.SETCURRENTROOM",&[0]);
            assert_eq!(room.map.map_current_room,0);
            // Actual WLOADER sequence: preview SYS_LOAD, read the saved room,
            // initialize that SRF, then load characters/particles a second time.
            room.system_set(SYS_LOAD,slot,0,0);
            let saved=room.call("MAPGEN.GETCURRENTROOM",&[]);
            assert_eq!(saved,town,"preview reads later town instead of opening map");
            for (i,&ch) in actors.iter().enumerate() {
                assert_eq!(snapshot(&room,ch),expected[i],"preview actor {i}, {count} local players");
            }
            room.system_set(SYS_CAMERARESET,0,0,0);
            room.system_set(SYS_STARTGAME,0,0,0);
            room.system_set(SYS_MESSAGERESET,0,0,0);
            room.call("MAPGEN.SETCURRENTROOM",&[saved]);
            room.system_set(SYS_LOAD,slot,0,0);
            room.call("DWFQUEST.ENSURE",&[]);
            room.call("CELLBOSS.ENSURE",&[]);
            room.call("GURBOSS.ENSURE",&[]);
            assert_eq!(room.map.map_current_room,town as u16);
            assert_eq!(room.map.num_map_room,regions);
            assert_eq!(room.map_get(town,MAP_ROOM_SRF),Some(city_file));
            assert_eq!(room.map_get(0,MAP_ROOM_LAST_TOWN),Some(town));
            assert_eq!([room.map_get(0,MAP_ROOM_FLAGS),room.map_get(town,MAP_ROOM_FLAGS)],flags);
            assert_eq!(room.map.forest_quest,quest);
            assert_eq!(room.map.dwarf_siege,siege);
            assert_eq!(room.call("WPAUSE.CANSAVE",&[]),MAP_ROOM_FLAG_TOWN as i32);
            for (i,&ch) in actors.iter().enumerate() {
                assert!(room.is_alive(ch),"saved actor {i} restored");
                assert_eq!(snapshot(&room,ch),expected[i],"exact final actor {i}, {count} local players");
                let [x,y,z]=[ch.x(),ch.y(),ch.z()].map(|f|room.mem.get(f));
                assert_eq!(room.room_heightmap_height(room.common.roombuffer,x,y).to_bits(),z.to_bits(),"actual loaded town floor at saved XYZ");
            }
            for (i,&ch) in heroes.iter().enumerate() { assert_eq!(room.mem.u16(LOCAL_PLAYER_CHARACTER+i as u32*2),ch.number()); }
            assert_eq!(room.mem.get(pet.owner()),heroes[0].number());
            drop(file_guard);
        }
    }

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
