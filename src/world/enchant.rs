// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Enchantments, and picking their targets.

use crate::prelude::*;

impl Game {
    /// Little function wrapper for doing an enchantment...  Assumes that all of the global
    /// enchant_cursor values are set properly...
    pub fn call_enchantment_function(&mut self) {
        if self.script.enchant_cursor_character < MAX_CHARACTER
            && self.script.enchant_cursor_target < MAX_CHARACTER
            && self.object.main_character_on[self.script.enchant_cursor_character as usize] != 0
            && self.object.main_character_on[self.script.enchant_cursor_target as usize] != 0
        {
            self.item.global_item_index = self.script.enchant_cursor_itemindex;
            let backup_object_data = self.script.current_object_data;
            let backup_object_item = self.script.current_object_item;
            self.fast_run_script(
                self.item.types.script(self.script.enchant_cursor_itemindex),
                FAST_FUNCTION_ENCHANTUSAGE,
                Character::nth(self.script.enchant_cursor_character as u32).ptr(),
            );
            self.script.current_object_data = backup_object_data;
            self.script.current_object_item = backup_object_item;
        }
    }

    /// This function is called by an enchantment item script to setup the mouse cursor for picking the
    /// enchantment's target...  If the caster is an AI, then the character's self.target is used as the
    /// target for the spell and it is cast right away...  The target and its item are usually 0 and 0,
    /// but if they are set, the spell is cast right away (used that way in WSTATUS.SRC)...
    pub fn enchant_start(&mut self, caster: Ptr, target: i32, target_item: i32) {
        if caster == NULL {
            // Somebody changed their mind
            self.script.enchant_cursor_active = false;
            return;
        }
        if target != 0 || target_item != 0 {
            // WSTATUS style call to select an inventory item...
            if self.script.enchant_cursor_active {
                self.script.enchant_cursor_target = target as u16;
                self.script.enchant_cursor_target_item = target_item as u8;
                self.call_enchantment_function();
                if self.script.return_int != 0 {
                    // Revert to normal cursor if EnchantUsage() returns TRUE
                    self.script.enchant_cursor_active = false;
                }
                self.input.mouse_pressed[BUTTON0] = false;
            }
        } else if let Some(character) = self.enchant_local_caster(caster) {
            // The given pointer is a reference to a local player's character data...
            if self.script.enchant_cursor_active
                && self.script.enchant_cursor_character == character
                && self.script.enchant_cursor_itemindex == self.item.global_item_index
            {
                // Enchant mode was active and same player tried to do it again...  That means they changed
                // their mind and don't really want an enchantment after all...
                self.script.enchant_cursor_active = false;
            } else {
                // Remember who's calling for the enchantment...
                self.script.enchant_cursor_active = true;
                self.script.enchant_cursor_character = character;
                self.script.enchant_cursor_itemindex = self.item.global_item_index;
            }
        } else if let Some(ch) = Character::from_ptr(caster) {
            // The given pointer is a reference to a non-player-character's data...
            // Use the AI's self.target as the target and use right away...
            let cursor_character = self.script.enchant_cursor_character;
            let cursor_itemindex = self.script.enchant_cursor_itemindex;
            self.script.enchant_cursor_character = ch.number();
            self.script.enchant_cursor_itemindex = self.item.global_item_index;
            self.script.enchant_cursor_target = self.mem.get(ch.target());
            self.script.enchant_cursor_target_item = 0;
            self.call_enchantment_function();
            self.script.enchant_cursor_itemindex = cursor_itemindex;
            self.script.enchant_cursor_character = cursor_character;
        }
    }

    /// The number of the character that casts an enchantment, if it's of a player here or of a helper.
    fn enchant_local_caster(&self, caster: Ptr) -> Option<u16> {
        for i in 0..MAX_LOCAL_PLAYER as u32 {
            let number = self.mem.u16(LOCAL_PLAYER_CHARACTER + i * 2);
            if self.input.player_device_type[i as usize] == 0 || number >= MAX_CHARACTER {
                continue;
            }
            let player = Character::nth(number as u32);
            if player.ptr() == caster {
                if self.mem.get(player.ai_timer()) == 0 {
                    return Some(number);
                }
            } else if self.mem.get(Object::at(caster).owner()) == number {
                // Check for local helper...
                let helper = Character::at(caster).number();
                return (helper < MAX_CHARACTER).then_some(helper);
            }
        }
        None
    }
}
