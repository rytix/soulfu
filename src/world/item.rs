// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

use crate::base::field::Field;
use crate::prelude::*;
use crate::script::interpreter::MODEL_LEFT_FILE;
use crate::script::system::*;
use crate::world::item_slot::is_item_slot;
use crate::world::item_types::ItemTypes;

#[cfg(test)]
thread_local! {
    static INVALID_ITEM_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn take_invalid_item_reads() -> usize {
    INVALID_ITEM_READS.with(|count| count.replace(0))
}
#[derive(Default)]
pub struct ItemState {
    pub types: ItemTypes,
    /// For scripted ModelAssign() call to weapons...
    pub weapon_setup_grip: u16,
    pub global_item_index: u16,
    pub global_item_bone_name: u8,
    pub weapon_refresh_xyz: [f32; 3],
    /// What the last GetName() told about the damage: its type, and how low and high it and the wounds can be
    pub damage: [i32; 5],
}

/// For items that don't do any damage.
const NO_DAMAGE: [i32; 5] = [255, 0, 0, 0, 0];
/// Comes after the numbers of the damage.
const ITEM_INFO_USABLE: i32 = 5;
/// `FAST_FUNCTION_DIRECTUSAGE` of the scripts, which only they run.
const DIRECT_USAGE: u32 = 22;

impl Game {
    /// This function calls the GetName() script for a given item type...
    /// Should fill in NAME_STRING for later use...  Returns TRUE if it worked...
    pub fn item_get_type_name(&mut self, item_type: u16) -> bool {
        self.mem[NAME_STRING] = 0;
        self.item.damage = NO_DAMAGE;
        let script = self.item.types.script(item_type);
        if script != NULL {
            let backup_address = self.script.current_object_data;
            let backup_item = self.script.current_object_item;
            self.fast_run_script(script, FAST_FUNCTION_GETNAME, self.script.current_object_data);
            self.script.current_object_data = backup_address;
            self.script.current_object_item = backup_item;
            if self.mem[NAME_STRING] != 0 {
                return true;
            }
        }
        false
    }

    /// This function finds a random xyz position along one of the bones of a character's weapon.
    /// Fills in global weapon_refresh_xyz for return value.  Used to find where a weapon's
    /// refresh (enchantment) particles should be spawn'd...  Returns TRUE if it work'd...
    pub fn item_find_random_xyz(&mut self, mut character_index: u16, mut character_bone_name: u8) -> bool {
        // Find the RDY files for the character and the item...
        if character_bone_name != LEFT_BONE && character_bone_name != RIGHT_BONE {
            // Only work for left and right weapons...
            return false;
        }
        character_index &= MAX_CHARACTER - 1;
        let ch = Character::nth(character_index as u32);
        let mut character_rdy_file = self.model_slot_get_ptr(ch.base_model().ptr());
        let mut item_rdy_file: Ptr;
        if character_bone_name == LEFT_BONE {
            item_rdy_file = self.model_slot_get_ptr(ch.left_model().ptr());
        } else {
            item_rdy_file = self.model_slot_get_ptr(ch.right_model().ptr());
        }
        if item_rdy_file == NULL || character_rdy_file == NULL {
            return false;
        }
        let character_rdy_start = character_rdy_file;
        let item_rdy_start = item_rdy_file;

        // Read the character's RDY file, find data positions for base model 0...
        character_rdy_file += 6;
        character_rdy_file += 256;
        character_rdy_file += MAX_DDD_SHADOW_TEXTURE;
        let mut base_model_data = self.rdy_read_ptr(character_rdy_file, character_rdy_start);
        let mut bone_data = self.rdy_read_ptr(character_rdy_file + 16, character_rdy_start);
        let mut num_bone = self.mem.u16(base_model_data + 6);

        // Find the bone numbers for the character's named bones...  Left, Right, Left2, Right2...
        character_bone_name &= 7;
        self.character.temp_character_bone_number[character_bone_name as usize] = 255;
        for i in 0..num_bone {
            self.character.temp_character_bone_number[(self.mem[bone_data + i as u32 * 9] & 7) as usize] = i as u8;
        }
        let mut joint: [u16; 2] = [0; 2];
        let mut joint_xyz: [Ptr; 2] = [NULL; 2];

        // Did we find a bone number?
        if self.character.temp_character_bone_number[character_bone_name as usize] != 255 {
            // Yes, we did, so character seems to have this bone alright...
            // Generate the matrix for the weapon bone...
            self.script_matrix_good_bone(
                self.character.temp_character_bone_number[character_bone_name as usize],
                self.character.temp_character_bone_frame[character_index as usize],
                ch,
            );

            // Generate joint positions for the item...  Assume frame 1...
            self.render_generate_model_world_data(item_rdy_file, 1, SCRIPT_MATRIX, self.common.fourthbuffer); // Generate new bone frame in fourthbuffer

            // Read the item's RDY file, find number of bones & joints for base model 0...
            // !!!BAD!!!
            // !!!BAD!!! Assume that # of bones and joints will be same for all base models of weapon...
            // !!!BAD!!!
            item_rdy_file += 6;
            item_rdy_file += 256;
            item_rdy_file += MAX_DDD_SHADOW_TEXTURE;
            base_model_data = self.rdy_read_ptr(item_rdy_file, item_rdy_start);
            bone_data = self.rdy_read_ptr(item_rdy_file + 16, item_rdy_start);
            num_bone = self.mem.u16(base_model_data + 6);
            if num_bone > 0 {
                let joint_data = self.common.fourthbuffer + 24 * num_bone as u32;
                let mut i = self.random_number() as u16;
                i %= num_bone;
                bone_data = bone_data + i as u32 * 9 + 1;
                joint[0] = self.mem.u16(bone_data);
                joint[1] = self.mem.u16(bone_data + 2);
                joint_xyz[0] = joint_data + joint[0] as u32 * 12;
                joint_xyz[1] = joint_data + joint[1] as u32 * 12;

                i = self.random_number() as u16;
                let percent = i as f32 * ONE_OVER_256;
                let inverse = 1.0 - percent;
                self.item.weapon_refresh_xyz[X] =
                    self.mem.f32(joint_xyz[0]) * percent + self.mem.f32(joint_xyz[1]) * inverse;
                self.item.weapon_refresh_xyz[Y] =
                    self.mem.f32(joint_xyz[0] + 4) * percent + self.mem.f32(joint_xyz[1] + 4) * inverse;
                self.item.weapon_refresh_xyz[Z] =
                    self.mem.f32(joint_xyz[0] + 8) * percent + self.mem.f32(joint_xyz[1] + 8) * inverse;
                return true;
            }
        }
        false
    }
}

// ---- what the scripts ask for

impl Game {
    /// What an item script tells about its damage, while it's asked for the name.
    pub fn item_info_set(&mut self, what: i32, value: i32) {
        match usize::try_from(what).ok().and_then(|what| self.item.damage.get_mut(what)) {
            Some(place) => *place = value,
            None => log!("ERROR:  Items don't have an information number {what}"),
        }
    }

    /// The damage of the item that was asked for its name, or whether some item can be used in the inventory.
    pub fn item_info_get(&self, what: i32, item_type: i32) -> i32 {
        if what == ITEM_INFO_USABLE {
            let script = self.item.types.script(item_type as u16);
            return (script != NULL && self.sdf_read_unsigned_short(script + DIRECT_USAGE) != 0) as i32;
        }
        usize::try_from(what).ok().and_then(|what| self.item.damage.get(what)).copied().unwrap_or(0)
    }

    /// Registers something about an item type.
    pub fn item_registry_set(&mut self, kind: i32, item_type: i32, value: i32) {
        let Some(item) = self.item.types.get_mut(item_type) else {
            log!("ERROR:  There can't be an item number {item_type}");
            return;
        };
        match kind {
            SYS_ITEMREGISTRYSCRIPT => item.script = value as u32,
            SYS_ITEMREGISTRYICON => item.icon = value as u32,
            SYS_ITEMREGISTRYOVERLAY => item.overlay = value as u32,
            SYS_ITEMREGISTRYPRICE => item.price = value as i16,
            SYS_ITEMREGISTRYFLAGS => item.flags = value as u16,
            SYS_ITEMREGISTRYSTR => item.strength = value as u8,
            SYS_ITEMREGISTRYDEX => item.dexterity = value as u8,
            SYS_ITEMREGISTRYINT => item.intelligence = value as u8,
            SYS_ITEMREGISTRYMANA => item.mana = value as u8,
            SYS_ITEMREGISTRYAMMO => item.ammo = value as u8,
            _ => {}
        }
    }

    /// Returns something about an item type.  Everything is 0 if there can't be one with that number.
    pub fn item_registry_get(&self, kind: i32, item_type: i32) -> i32 {
        let Some(item) = self.item.types.get(item_type) else { return 0 };
        match kind {
            SYS_ITEMREGISTRYSCRIPT => item.script as i32,
            SYS_ITEMREGISTRYICON => item.icon as i32,
            SYS_ITEMREGISTRYOVERLAY => item.overlay as i32,
            SYS_ITEMREGISTRYPRICE => item.price as i32,
            SYS_ITEMREGISTRYFLAGS => item.flags as i32,
            SYS_ITEMREGISTRYSTR => item.strength as i32,
            SYS_ITEMREGISTRYDEX => item.dexterity as i32,
            SYS_ITEMREGISTRYINT => item.intelligence as i32,
            SYS_ITEMREGISTRYMANA => item.mana as i32,
            SYS_ITEMREGISTRYAMMO => item.ammo as i32,
            _ => 1,
        }
    }

    /// Makes some new item types behave like old ones, see [`ItemTypes::join_family`].
    pub fn item_join_family(&mut self, first: i32, count: i32, family: i32) {
        if !self.item.types.join_family(first, count, family) {
            log!("ERROR:  Items {first} to {} can't be like item {family}", first.saturating_add(count) - 1);
        }
    }

    /// Chooses the item that the current script is for...  Used to figure out if weapons & armor are
    /// enchanted variants of main type...
    pub fn set_item_index(&mut self, item_type: i32) {
        self.item.global_item_index = self.item.types.check(item_type).unwrap_or_else(|| {
            log!("ERROR:  There's no item number {item_type}");
            0
        });
    }

    /// The number of the item at some address.
    pub fn item_at(&self, slot: Ptr) -> u16 {
        if !is_item_slot(slot) {
            #[cfg(test)]
            INVALID_ITEM_READS.with(|count| count.set(count.get() + 1));
            log!("ERROR:  A script looked for an item where there can't be one");
        }
        self.mem.item(Field::new(slot))
    }

    /// Puts an item at some address.  If there's no such item, it says so in the log, leaves there what
    /// was there before, and returns false.
    pub fn put_item(&mut self, slot: Ptr, item_type: i32) -> bool {
        if !is_item_slot(slot) {
            log!("ERROR:  A script put item {item_type} where there can't be one");
            return false;
        }
        let Some(item_type) = self.item.types.check(item_type) else {
            log!("ERROR:  A script gave somebody item {item_type}, and there's no such item");
            return false;
        };
        self.mem.set_item(Field::new(slot), item_type);
        true
    }

    /// The item in the metal box of the room, 0 for a random one.
    pub fn room_box_item(&self) -> i32 {
        let item_type = self.room.room_metal_box_item as i32;
        self.item.types.check(item_type).map_or_else(
            || {
                log!("ERROR:  The metal box of this room has item {item_type}, and there's no such item");
                0
            },
            i32::from,
        )
    }

    /// Runs a function of an item type, for whoever is running the current script.
    pub fn item_run_function(&mut self, item_type: u16, function: u32) {
        let script = self.item.types.script(item_type);
        if script != NULL {
            self.item.global_item_index = item_type;
            self.run_script_function(script, function, self.script.current_object_data);
        }
    }

    /// The item type of the weapon that the current character has in `weapon_setup_grip`.
    pub fn weapon_in_grip(&self) -> u16 {
        let grip = ((self.item.weapon_setup_grip as i32 - MODEL_LEFT_FILE) / 24) as u32 & 3;
        self.mem.item(self.current_object().weapon(grip))
    }

    /// Calls the ModelSetup callback for the weapon in the grip...
    pub fn weapon_model_setup(&mut self) {
        let weapon = self.weapon_in_grip();
        let grip = self.item.weapon_setup_grip;
        self.item.global_item_index = weapon;

        // Clear out the current ModelAssign() thing...
        self.mem.set_u32(self.script.current_object_data + self.item.weapon_setup_grip as u32, 0);
        self.item_run_function(weapon, FAST_FUNCTION_MODELSETUP);
        self.equipment_visuals_after_setup(weapon, grip);
    }

    /// Finds a random XYZ location at which to spawn an enchantment effect particle.  Should only be
    /// called during a weapon item's Refresh() function...
    pub fn weapon_find_refresh_xyz(&mut self) {
        self.item.weapon_refresh_xyz = [0.0, 0.0, -500.0];
        if let Some(ch) = self.current_character() {
            self.item_find_random_xyz(ch.number(), self.item.global_item_bone_name);
        }
    }

    /// Alters the color of the current character's weapon slot, so that it goes from one color to the
    /// other and back in some clock ticks.  With 0 ticks it's just the first color.  Should only be
    /// called during a weapon item's Refresh() function...
    pub fn weapon_flash(&mut self, first_color: i32, second_color: i32, ticks: i32) {
        let bone = self.item.global_item_bone_name;
        if bone != LEFT_BONE && bone != RIGHT_BONE {
            return;
        }
        let mut color = first_color;
        if ticks > 0 {
            let angle = ((self.engine.main_game_frame % ticks as u32) << 12) / ticks as u32;
            let first = (self.common.sine_table[(angle & 4095) as usize] + 1.0) * 0.5; // from 0.0 to 1.0...
            let second = 1.0 - first;
            color = 0;
            for shift in [0, 8, 16] {
                let first_part = ((first_color >> shift & 255) as f32 * first) as i32 as u8 as i32;
                let second_part = ((second_color >> shift & 255) as f32 * second) as i32 as u8 as i32;
                color |= (first_part + second_part) << shift;
            }
        }
        // The color of the left or right model...
        let model = self.current_object().model(10 + bone as u32).ptr();
        self.mem.set_i32(model + 20, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_can_move_items_with_big_numbers() {
        let mut game = Box::<Game>::default();
        let (first, second) = (Character::nth(1).ptr() as i32, Character::nth(2).ptr() as i32);
        game.item_registry_set(SYS_ITEMREGISTRYSCRIPT, 1000, 5);
        assert!(game.system_set(SYS_ITEMSLOT, first, 224, 1000));
        let item = game.system_get(SYS_ITEMSLOT, first, 224);
        assert!(game.system_set(SYS_ITEMSLOT, second, 248, item));
        assert_eq!(game.mem.item(Character::nth(2).leg_armor()), 1000);
    }

    #[test]
    fn items_that_dont_exist_change_nothing() {
        let mut game = Box::<Game>::default();
        let ch = Character::nth(1);
        assert!(game.system_set(SYS_ITEMSLOT, ch.ptr() as i32, 224, 7));
        assert!(!game.system_set(SYS_ITEMSLOT, ch.ptr() as i32, 224, 1000));
        assert_eq!(game.mem.item(ch.item(0)), 7);
        // These are the colors of the character
        assert!(!game.system_set(SYS_ITEMSLOT, ch.ptr() as i32, 240, 7));
        assert_eq!(game.mem[ch.ptr() + 240], 0);
        // They used to be items 0 and 1
        game.item_registry_set(SYS_ITEMREGISTRYPRICE, 4097, 50);
        assert_eq!([1, 4097, -1].map(|item| game.item_registry_get(SYS_ITEMREGISTRYPRICE, item)), [0; 3]);
        game.room.room_metal_box_item = 1000;
        assert_eq!(game.room_box_item(), 0);
    }
}
