// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! A campaign's completed waves of the siege of the dwarven fortress.
//!
//! Only a whole wave is committed. Retreating or losing the party starts the
//! unfinished wave again, without paying the rewards for completed waves twice.

pub const WAVES: u8 = 5;
pub const LIFT_READY: u8 = 84;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DwarfSiege {
    completed: u8,
    lift: u8,
    warning: u8,
}

impl DwarfSiege {
    pub fn stage(&self) -> i32 {
        i32::from(self.completed)
    }

    /// Only the next completed wave is accepted.
    pub fn advance(&mut self, completed: i32) -> bool {
        if self.completed < WAVES && completed == i32::from(self.completed) + 1 {
            self.completed += 1;
            self.warning = 2;
            true
        } else {
            false
        }
    }

    /// The lift only animates in the room where the final wave was won.
    pub fn lift(&self) -> i32 {
        i32::from(self.lift)
    }

    pub fn move_lift(&mut self, tick: i32) -> bool {
        if self.completed != WAVES {
            return false;
        }
        if tick == -1 {
            // A completed city loaded or re-entered has already raised its lift.
            self.lift = LIFT_READY;
            return true;
        }
        if self.lift < LIFT_READY && tick == i32::from(self.lift) + 1 {
            self.lift += 1;
            return true;
        }
        false
    }

    /// The warning and the guard's retreat happen only once per campaign.
    pub fn warning(&self) -> i32 {
        i32::from(self.warning)
    }

    pub fn advance_warning(&mut self, next: i32) -> bool {
        if self.completed == 0 && self.warning < 2 && next == i32::from(self.warning) + 1 {
            self.warning += 1;
            true
        } else {
            false
        }
    }

    // Keep the existing one-byte SIEG payload. Legacy completed waves already
    // imply that the guard is safe; only stage zero needs two new values.
    pub fn saved(&self) -> u8 {
        if self.completed == 0 {
            self.warning << 6
        } else {
            self.completed
        }
    }

    pub fn from_saved(value: u8) -> Self {
        match value {
            1..=WAVES => Self { completed: value, lift: if value == WAVES { LIFT_READY } else { 0 }, warning: 2 },
            64 | 128 => Self { completed: 0, lift: 0, warning: value >> 6 },
            _ => Self::default(),
        }
    }
}

impl crate::game::Game {
    /// The Hall has a shallow decorative entrance under a roof. The heightmap
    /// contains only its roof, not the walkable recess below. Only the retreating
    /// sentinel may use this actual doorway; it is not a passage for adventurers.
    pub fn dwarf_sentinel_hall_floor(&mut self, ch: crate::prelude::Character, x: f32, y: f32) -> Option<f32> {
        use crate::prelude::*;
        if self.map.dwarf_siege.warning() != 1
            || self.mem[ch.ai_state()] < 4
            || self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME + ch.number() as u32 * 8, 8) != b"CDWSENT\0"
        {
            return None;
        }
        let current = self.map_get(0, MAP_ROOM_CURRENT)?;
        let rotation = self.map_get(current, MAP_ROOM_ROTATION)? as u16;
        let angle = rotation as f32 * std::f32::consts::TAU / 65536.0;
        let (s, c) = angle.sin_cos();
        let local_x = x * c + y * s;
        let local_y = -x * s + y * c;
        if (33.0..=35.8).contains(&local_x) && local_y.abs() < 2.0 {
            Some(-14.27)
        } else {
            None
        }
    }

    /// A save made in the former town has the original CCHEST actors, but the
    /// new room mesh is already loaded. Upgrade only its unopened rewards and
    /// supply any absent lift parts. Existing player records are left alone.
    pub fn repair_dwarf_siege_loaded(&mut self) -> bool {
        use crate::prelude::*;
        let Some(current) = self.map_get(0, MAP_ROOM_CURRENT) else { return false };
        let city = self.sdf_find_filetype("MINESTN0", SDF_FILE_IS_SRF);
        if city == NULL || self.map_get(current, MAP_ROOM_SRF) != Some(self.sdf_index_get_data(city) as i32) {
            return false;
        }
        let chest_index = self.sdf_find_filetype("CDWCHST", SDF_FILE_IS_RUN);
        let lift_index = self.sdf_find_filetype("CDWLIFT", SDF_FILE_IS_RUN);
        if chest_index == NULL || lift_index == NULL {
            return false;
        }
        let chest_script = self.sdf_index_get_data(chest_index);
        let lift_script = self.sdf_index_get_data(lift_index);
        let old_object = self.script.current_object_data;
        let old_item = self.script.current_object_item;
        let old_team = self.object.global_spawn_team;
        let old_subtype = self.object.global_spawn_subtype;
        let mut parts = [false; 3];
        for i in 0..MAX_CHARACTER as u32 {
            if self.object.main_character_on[i as usize] == 0 {
                continue;
            }
            let ch = Character::nth(i);
            let script_name = MAIN_CHARACTER_SCRIPT_NAME + i * 8;
            let name = self.mem.slice(script_name, 8);
            if name == b"CDWLIFT\0" {
                let part = (self.mem[ch.equip_colors(0)] >> 6) as usize;
                if part < 3 {
                    parts[part] = true;
                }
            } else if name == b"CCHEST\0\0" && self.mem[ch.equip_colors(0)] >> 6 == 3 && self.mem[ch.hits()] > 0 {
                let color = self.mem[ch.equip_colors(0)];
                let object = self.mem[ch.room_object()];
                self.object.main_character_script_start[i as usize] = chest_script;
                self.mem.slice_mut(script_name, 8).copy_from_slice(b"CDWCHST\0");
                self.fast_run_script(chest_script, FAST_FUNCTION_SPAWN, ch.ptr());
                self.mem[ch.equip_colors(0)] = color;
                self.mem[ch.room_object()] = object;
            }
        }
        let rotation = self.map_get(current, MAP_ROOM_ROTATION).unwrap_or_default() as u16;
        let angle = rotation as f32 * std::f32::consts::TAU / 65536.0;
        let (s, c) = angle.sin_cos();
        let x = -0.421875 * c - 0.56640625 * s;
        let y = -0.421875 * s + 0.56640625 * c;
        let z = self.room_heightmap_height(self.common.roombuffer, x, y);
        for (part, exists) in parts.into_iter().enumerate() {
            if exists {
                continue;
            }
            self.object.global_spawn_team = TEAM_NEUTRAL;
            self.object.global_spawn_subtype = (part as u8) << 6;
            let child = self.obj_spawn(CHARACTER, x, y, z, lift_script, MAX_CHARACTER);
            if let Some(ch) = Character::from_ptr(child) {
                self.mem.set(ch.spin(), rotation.wrapping_add(16384));
            }
        }
        self.object.global_spawn_team = old_team;
        self.object.global_spawn_subtype = old_subtype;
        self.script.current_object_data = old_object;
        self.script.current_object_item = old_item;
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warning_is_monotonic_and_uses_the_existing_save_byte() {
        let mut s = DwarfSiege::default();
        assert!(!s.advance_warning(2));
        assert!(s.advance_warning(1));
        assert_eq!(s.saved(), 64);
        assert!(!s.advance_warning(1));
        assert_eq!(DwarfSiege::from_saved(64), s);
        assert!(s.advance_warning(2));
        assert_eq!(s.saved(), 128);
        assert!(!s.advance_warning(2));
        assert_eq!(DwarfSiege::from_saved(128), s);
        assert!(s.advance(1));
        assert_eq!(s.saved(), 1);
        assert_eq!(DwarfSiege::from_saved(1).warning(), 2);
        assert_eq!(DwarfSiege::from_saved(255), DwarfSiege::default());
    }

    #[test]
    fn waves_cannot_be_skipped_repeated_or_reversed() {
        let mut siege = DwarfSiege::default();
        assert!(!siege.advance(2));
        for wave in 1..=i32::from(WAVES) {
            assert!(siege.advance(wave));
            assert!(!siege.advance(wave));
            assert!(!siege.advance(wave - 1));
            assert_eq!(siege.stage(), wave);
            assert_eq!(DwarfSiege::from_saved(siege.saved()).stage(), siege.stage());
        }
        assert!(!siege.advance(6));
        assert_eq!(siege.lift(), 0);
        assert!(!siege.move_lift(2));
        for tick in 1..=i32::from(LIFT_READY) {
            assert!(siege.move_lift(tick));
        }
        assert!(!siege.move_lift(85));
        assert_eq!(DwarfSiege::from_saved(siege.saved()).lift(), i32::from(LIFT_READY));
        assert_eq!(DwarfSiege::from_saved(255), DwarfSiege::default());
    }
}
