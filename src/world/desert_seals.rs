// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The boss room reward flags entitle the party to exactly one physical seal each.
//! Neither inventory ownership nor an additional save chunk is authoritative.

use crate::prelude::*;
use crate::world::map::MAP_ROOM_FLAG_DESERT_REWARD;

pub const MIRAGE_SEAL: u16 = 376;
pub const SUN_SEAL: u16 = 377;
const SEALS: [(u16, &str); 2] = [(MIRAGE_SEAL, "DESBOSS0"), (SUN_SEAL, "DESBOSS1")];

impl Game {
    fn seal_room(&self, name: &str) -> Option<u32> {
        let index = self.sdf_find_filetype(name, SDF_FILE_IS_SRF);
        if index == NULL {
            return None;
        }
        let ptr = self.sdf_index_get_data(index);
        (0..self.map.num_map_room as u32)
            .map(|r| MAP_ROOM_DATA + r * 40)
            .find(|&data| self.model_slot_get_ptr(data) == ptr)
    }

    fn seal_earned(&self, name: &str) -> bool {
        !self.desert_oasis_restored()
            && self.seal_room(name).is_some_and(|data| self.mem[data + 13] & MAP_ROOM_FLAG_DESERT_REWARD != 0)
    }

    fn seal_party(&self) -> Vec<Character> {
        let mut players = Vec::with_capacity(MAX_LOCAL_PLAYER as usize);
        for p in 0..MAX_LOCAL_PLAYER as u32 {
            let n = self.mem.u16(LOCAL_PLAYER_CHARACTER + p * 2);
            if n >= MAX_CHARACTER || self.object.main_character_on[n as usize] == 0 {
                continue;
            }
            let ch = Character::nth(n as u32);
            if self.mem[ch.hits()] != 0 && !players.contains(&ch) {
                players.push(ch);
            }
        }
        players
    }

    /// Counts distinct earned physical seals in active living party backpacks.
    pub fn desert_seals_held(&self) -> u8 {
        let players = self.seal_party();
        SEALS
            .iter()
            .filter(|&&(id, name)| {
                self.seal_earned(name) && players.iter().any(|&ch| (0..16).any(|s| self.mem.item(ch.item(s)) == id))
            })
            .count() as u8
    }

    /// Preserve the first eligible owner. Remove duplicates, stale or illicit copies,
    /// including dormant partners. If no slot is free, entitlement stays pending in
    /// the boss flag and can be claimed later, even after save/reload.
    pub fn desert_claim_seals(&mut self) -> u8 {
        let players = self.seal_party();
        for (id, name) in SEALS {
            let earned = self.seal_earned(name);
            let keeper = if earned {
                players.iter().find_map(|&ch| (0..16).find(|&s| self.mem.item(ch.item(s)) == id).map(|s| (ch, s)))
            } else {
                None
            };
            for n in 0..MAX_CHARACTER as u32 {
                let ch = Character::nth(n);
                for s in 0..16 {
                    if self.mem.item(ch.item(s)) == id && keeper != Some((ch, s)) {
                        self.mem.set_item(ch.item(s), 0);
                    }
                }
                // Quest objects can never be equipped. Sanitize stale malformed saves.
                for s in 0..4 {
                    if self.mem.item(ch.weapon(s)) == id {
                        self.mem.set_item(ch.weapon(s), 0);
                    }
                }
            }
            if earned && keeper.is_none() {
                if let Some(slot) =
                    players.iter().find_map(|&ch| (0..16).map(|s| ch.item(s)).find(|&s| self.mem.item(s) == 0))
                {
                    self.mem.set_item(slot, id);
                }
            }
        }
        self.desert_seals_held()
    }

    /// Only at the actual shrine. The script also checks proximity to its altar.
    /// Set completion and consume both in one operation; no second claim can occur.
    pub fn desert_consume_seals(&mut self) -> bool {
        let Some(shrine) = self.seal_room("DESSHRN0") else { return false };
        if shrine != MAP_ROOM_DATA + self.map.map_current_room as u32 * 40
            || self.desert_oasis_restored()
            || self.desert_seals_held() != 2
        {
            return false;
        }
        self.mem[shrine + 13] |= MAP_ROOM_FLAG_DESERT_REWARD;
        self.desert_claim_seals();
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::system::SYS_ITEMREGISTRYPRICE;
    use crate::world::test_room::TestRoom;

    fn party(room: &mut TestRoom, count: usize) -> Vec<Character> {
        room.call("MAPGEN.SETUP", &[]);
        let players: Vec<_> = (0..count).map(|p| room.spawn_player([p as f32 * 3., 0.], p as u8)).collect();
        for p in 0..4 {
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, players.get(p).map_or(65535, |ch| ch.number()));
        }
        for &ch in &players {
            for i in 0..16 {
                room.mem.set_item(ch.item(i), 0);
            }
        }
        players
    }

    fn mark(room: &mut TestRoom, name: &str) {
        let addr = room.seal_room(name).unwrap();
        room.mem[addr + 13] |= MAP_ROOM_FLAG_DESERT_REWARD;
    }

    fn count(room: &TestRoom, id: u16) -> usize {
        (0..MAX_CHARACTER as u32)
            .map(Character::nth)
            .map(|ch| (0..16).filter(|&s| room.mem.item(ch.item(s)) == id).count())
            .sum()
    }

    #[test]
    fn physical_seals_pending_unique_and_consumed_once_for_one_two_four() {
        for n in [1, 2, 4] {
            let mut room = TestRoom::new();
            let players = party(&mut room, n);
            for &ch in &players {
                for i in 0..16 {
                    room.mem.set_item(ch.item(i), 34);
                }
            }
            mark(&mut room, "DESBOSS0");
            mark(&mut room, "DESBOSS1");
            assert_eq!(room.call("DQUEST.EARNED", &[]), 2);
            assert_eq!(room.call("DQUEST.CLAIM", &[]), 0);
            assert!(!room.desert_consume_seals());
            assert_eq!(count(&room, MIRAGE_SEAL), 0);
            room.mem.set_item(players[0].item(0), 0);
            assert_eq!(room.call("DQUEST.CLAIM", &[]), 1);
            assert_eq!(room.mem.item(players[0].item(0)), MIRAGE_SEAL);
            let last = players[n - 1];
            room.mem.set_item(last.item(1), 0);
            assert_eq!(room.call("DQUEST.CLAIM", &[]), 2);
            assert_eq!(room.mem.item(last.item(1)), SUN_SEAL);
            for _ in 0..4 {
                assert_eq!(room.desert_claim_seals(), 2);
            }
            assert_eq!(count(&room, MIRAGE_SEAL), 1);
            assert_eq!(count(&room, SUN_SEAL), 1);
            assert!(!room.desert_consume_seals(), "cannot redeem away from shrine");
            // Recover the only earned copy if its owner dies or leaves the party.
            room.mem[players[0].hits()] = 0;
            if n > 1 {
                room.mem.set_item(last.item(3), 0);
                assert_eq!(room.desert_claim_seals(), 2);
                assert_eq!(room.mem.item(last.item(3)), MIRAGE_SEAL);
                room.mem.set_u16(LOCAL_PLAYER_CHARACTER, 65535);
            } else {
                assert_eq!(room.desert_claim_seals(), 0);
                room.mem[players[0].hits()] = 20;
                assert_eq!(room.desert_claim_seals(), 2);
            }
            // An injected duplicate cannot create a second entitlement.
            room.mem.set_item(last.item(9), MIRAGE_SEAL);
            assert_eq!(room.desert_claim_seals(), 2);
            assert_eq!(count(&room, MIRAGE_SEAL), 1);
            let shrine = room.seal_room("DESSHRN0").unwrap();
            room.map.map_current_room = ((shrine - MAP_ROOM_DATA) / 40) as u16;
            assert!(room.desert_consume_seals());
            assert!(room.desert_oasis_restored());
            assert_eq!(room.desert_claim_seals(), 0);
            assert_eq!(count(&room, MIRAGE_SEAL), 0);
            assert_eq!(count(&room, SUN_SEAL), 0);
            assert!(!room.desert_consume_seals());
        }
    }

    #[test]
    fn inventory_actions_and_direct_swaps_cannot_sell_discard_equip_or_give() {
        let mut room = TestRoom::new();
        let players = party(&mut room, 2);
        let [a, b] = [players[0], players[1]];
        mark(&mut room, "DESBOSS0");
        assert_eq!(room.desert_claim_seals(), 1);
        let script = room.file("WSTATUS", SDF_FILE_IS_RUN);
        let w = Window::from_ptr(room.obj_spawn(WINDOW, 0., 0., 0., script, 65535)).unwrap();
        let other = Window::from_ptr(room.obj_spawn(WINDOW, 0., 0., 1., script, 65535)).unwrap();
        assert_eq!(room.mem.get(w.binding()), a.number());
        assert_eq!(room.mem.get(other.binding()), b.number());
        room.call_as(w.ptr(), "WSTATUS.OPENPANELS", &[w.ptr() as i32, a.ptr() as i32]);
        room.call_as(other.ptr(), "WSTATUS.OPENPANELS", &[other.ptr() as i32, b.ptr() as i32]);
        room.mem.set(a.money(), 1000);
        assert_eq!(room.call_as(w.ptr(), "WBAG.PICK", &[224]), 1);
        for action in [0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11] {
            assert_eq!(room.call_as(w.ptr(), "WBAG.ISALLOWED", &[a.ptr() as i32, action]), 0);
            assert_eq!(room.call_as(w.ptr(), "WBAG.DO", &[a.ptr() as i32, action]), 0);
        }
        assert_eq!(room.call_as(w.ptr(), "WBAG.GIVETO", &[a.ptr() as i32, b.ptr() as i32]), 0);
        for dest in [140, 242, 243, 244, 245, 246, 247, 248, 254, 255] {
            assert_eq!(room.call_as(w.ptr(), "WSTATUS.ICONSWAP", &[224, dest]), 0);
            assert_eq!(room.mem.item(a.item(0)), MIRAGE_SEAL);
        }
        room.mem.set(other.stat(11), a.number());
        assert_eq!(room.call_as(other.ptr(), "WSTATUS.ICONSWAP", &[224, 224]), 0);
        assert_eq!(room.mem.item(b.item(0)), 0);
        assert_eq!(room.mem.get(a.money()), 1000);
        assert_ne!(room.call_as(w.ptr(), "WSTATUS.ICONSWAP", &[224, 225]), 0);
        assert_eq!(room.mem.item(a.item(1)), MIRAGE_SEAL);
        assert_eq!(room.mem.item(a.item(0)), 0);
        assert_eq!(room.item_registry_get(SYS_ITEMREGISTRYPRICE, MIRAGE_SEAL as i32), -1);
    }

    #[test]
    #[ignore = "isolated QA home only"]
    fn legacy_virtual_flags_and_physical_seals_survive_save_load() {
        let home = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/qa-home").canonicalize().unwrap();
        for key in ["HOME", "USERPROFILE"] {
            assert_eq!(std::path::PathBuf::from(std::env::var_os(key).unwrap()).canonicalize().unwrap(), home);
        }
        let mut room = TestRoom::new();
        let players = party(&mut room, 2);
        let hero = players[0];
        mark(&mut room, "DESBOSS0");
        mark(&mut room, "DESBOSS1");
        // Actual legacy virtual state: flags present, no physical quest entries yet.
        room.save_game(941);
        room.load_game(941);
        assert_eq!(room.desert_seals_held(), 2);
        assert_eq!(count(&room, MIRAGE_SEAL), 1);
        assert_eq!(count(&room, SUN_SEAL), 1);
        room.save_game(942);
        for _ in 0..3 {
            room.mem.set_item(hero.item(0), 0);
            room.map_clear();
            room.load_game(942);
            assert_eq!(room.desert_seals_held(), 2);
            assert_eq!(count(&room, MIRAGE_SEAL), 1);
            assert_eq!(count(&room, SUN_SEAL), 1);
            room.save_game(942);
        }
        let shrine = room.seal_room("DESSHRN0").unwrap();
        room.map.map_current_room = ((shrine - MAP_ROOM_DATA) / 40) as u16;
        assert!(room.desert_consume_seals());
        room.save_game(943);
        room.map_clear();
        room.load_game(943);
        assert!(room.desert_oasis_restored());
        assert_eq!(room.desert_claim_seals(), 0);
        assert_eq!(count(&room, MIRAGE_SEAL), 0);
        assert_eq!(count(&room, SUN_SEAL), 0);
    }
    #[test]
    #[ignore = "native inventory and shrine visual evidence"]
    fn seal_inventory_and_altar_native_capture() {
        use crate::graphics::{camera::Camera, gl};
        let mut room = TestRoom::new();
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/seal-native");
        std::fs::create_dir_all(&out).unwrap();
        let inputs = out.join("inputs.txt");
        let frames = out.join("frames.txt");
        std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
        crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
        room.engine.play_game_active = true;
        assert!(room.display_setup((1440, 900), false));
        room.display_load_all_textures();
        crate::playtest::stop_recording_for_benchmark();
        let hero = party(&mut room, 1)[0];
        room.mem.set_str(hero.name().ptr(), "Seal bearer");
        mark(&mut room, "DESBOSS0");
        mark(&mut room, "DESBOSS1");
        assert_eq!(room.desert_claim_seals(), 2);
        let shrine = room.seal_room("DESSHRN0").unwrap();
        let number = ((shrine - MAP_ROOM_DATA) / 40) as i32;
        let from = (0..5)
            .map(|i| room.mem.u16(shrine + 14 + i * 2) as i32)
            .find(|&n| n < room.map.num_map_room as i32)
            .unwrap();
        room.call("MAPGEN.SETCURRENTROOM", &[from]);
        room.call("CDOOR.CHANGEROOM", &[number, 0]);
        room.character_bone_frame_all();
        let altar_script = room.file("CDQALTAR", SDF_FILE_IS_RUN);
        let altar = (0..MAX_CHARACTER as u32)
            .map(Character::nth)
            .find(|&ch| {
                room.is_alive(ch) && room.object.main_character_script_start[ch.number() as usize] == altar_script
            })
            .unwrap();
        let place = [altar.x(), altar.y(), altar.z()].map(|f| room.mem.get(f));
        room.mem.set_floats(hero.ptr(), &[place[0] - 6., place[1], place[2]]);
        room.character_bone_frame_all();
        let status_script = room.file("WSTATUS", SDF_FILE_IS_RUN);
        let status = room.obj_spawn(WINDOW, 0., 0., 0., status_script, 65535);
        room.input.player_device_type[0] = PLAYER_DEVICE_JOYSTICK_1;
        room.input.player_device_button[0][..4].copy_from_slice(&[3, 2, 1, 4]);
        room.input.mouse_is_elsewhere = true;
        room.menu = Default::default();
        room.call_as(status, "WSTATUS.OPENPANELS", &[status as i32, hero.ptr() as i32]);
        let w = Window::from_ptr(status).unwrap();
        room.mem.set(w.x(), 100.);
        room.mem.set(w.y(), 20.);
        room.call_as(status, "WBAG.PICK", &[224]);
        let cam = Camera {
            turn: [24576u16.wrapping_sub(room.mem.u16(shrine + 8)), 10000],
            turn_add: [0; 2],
            distance: 44.,
            wanted_distance: 44.,
            target: [place[0], place[1], place[2] + 2.],
        };
        let picture = |room: &mut TestRoom, name: &str| {
            gl::skip(false);
            room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[85, 69, 48]);
            display_zbuffer_write_on();
            room.display_clear_buffers();
            room.display_look_from(&cam);
            display_texture_off();
            display_blend_off();
            display_shade_off();
            display_zbuffer_on();
            display_cull_on();
            room.draw_world();
            room.gl_load_matrix(WINDOW_CAMERA_MATRIX);
            display_zbuffer_off();
            display_texture_on();
            display_blend_trans();
            display_cull_on();
            room.windows_update();
            crate::playtest::drawing::save_picture(out.join(name).to_str().unwrap()).unwrap();
        };
        picture(&mut room, "01-mirage-quest-item.bmp");
        room.call_as(status, "WBAG.PICK", &[225]);
        picture(&mut room, "02-sun-quest-item.bmp");
        room.call_as(status, "WSTATUS.CLOSEPANELS", &[status as i32]);
        room.mem.set_floats(hero.ptr(), &place);
        assert_eq!(room.call_as(altar.ptr(), "DQUEST.COMPLETE", &[]), 1);
        assert_eq!(room.desert_seals_held(), 0);
        assert!(room.desert_oasis_restored());
        picture(&mut room, "03-altar-seals-consumed.bmp");
    }
}
