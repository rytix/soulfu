// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.
//! Permanent Wizard knowledge. Bindings point to pages, never to sellable items.
use crate::base::mem::Mem;
use crate::prelude::*;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Journal {
    seen: u32,
    learned: u32,
    slots: [u8; 9],
    bonus: u8,
    pub shield: u16,
    credit: u8,
    melee: bool,
    discovered: u32,
    available: u32,
    last_book: u8,
    notified: bool,
}

pub fn page(item: u16) -> Option<u8> {
    match item {
        232..=255 => Some((item - 232) as u8),
        370..=375 => Some((item - 346) as u8),
        _ => None,
    }
}
fn item(p: u8) -> u16 {
    match p {
        0..=23 => 232 + p as u16,
        24..=29 => 346 + p as u16,
        _ => 0,
    }
}
fn tier(id: u16, first: u16) -> u8 {
    if (first..first + 5).contains(&id) {
        (id - first + 1) as u8
    } else {
        0
    }
}
impl Journal {
    /// An orb owned before the journal was introduced was already usable.
    /// Keep the original action and never displace unrelated equipment.
    pub fn migrate(&mut self, mem: &mut Mem, ch: Character) {
        let mut favorite = 0;
        for (i, slot) in (0..4).map(|i| ch.weapon(i)).chain((0..16).map(|i| ch.item(i))).enumerate() {
            let Some(p) = page(mem.item(slot)) else { continue };
            if self.status(p, 0) == 0 {
                self.write(2, p, 0);
                if favorite < 5 {
                    self.slots[favorite] = p + 1;
                    favorite += 1;
                }
            } else if i >= 4 {
                continue;
            }
            if i < 4 {
                self.slots[5 + i] = p + 1;
            }
            mem.set_item(slot, 0);
        }
        if mem.item(ch.weapon(0)) == 0 {
            mem.set_item(ch.weapon(0), 365);
        } else if let Some(slot) = (0..16).map(|i| ch.item(i)).find(|&slot| mem.item(slot) == 0) {
            mem.set_item(slot, 365);
        }
    }

    fn status(&self, p: u8, book: u8) -> i32 {
        if self.seen & (1 << p) == 0 {
            0
        } else if self.learned & (1 << p) != 0 {
            3
        } else if book > p / 6 {
            2
        } else {
            1
        }
    }
    fn write(&mut self, op: i32, p: u8, book: u8) -> bool {
        let state = self.status(p, book);
        match op {
            0 if state == 0 => {
                self.seen |= 1 << p;
                self.discovered |= 1 << p;
            }
            1 if state == 2 => {
                self.learned |= 1 << p;
                self.discovered &= !(1 << p);
                self.available &= !(1 << p);
            }
            2 => {
                self.seen |= 1 << p;
                self.learned |= 1 << p;
            }
            10..=18 if state == 3 => self.slots[(op - 10) as usize] = p + 1,
            _ => return false,
        }
        true
    }
    fn resize(&mut self, max: u8, staff: u8) -> u8 {
        let base = max.saturating_sub(self.bonus);
        self.bonus = ((base as u16 * staff.saturating_sub(1) as u16 + 5) / 10).min(255 - base as u16) as u8;
        base + self.bonus
    }
    pub fn encode(self) -> [u8; 18] {
        let mut out = [0; 18];
        out[..4].copy_from_slice(&self.seen.to_le_bytes());
        out[4..8].copy_from_slice(&self.learned.to_le_bytes());
        out[8..17].copy_from_slice(&self.slots);
        out[17] = self.bonus;
        out
    }
    pub fn decode(bytes: [u8; 18]) -> Self {
        let mut j = Self { seen: u32::from_le_bytes(bytes[..4].try_into().unwrap()) & 0x3fff_ffff, ..Self::default() };
        j.learned = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) & j.seen;
        for (i, &n) in bytes[8..17].iter().enumerate() {
            if (1..=30).contains(&n) && j.status(n - 1, 0) == 3 {
                j.slots[i] = n
            }
        }
        j.bonus = bytes[17];
        j
    }
}
pub struct Library(pub [Journal; MAX_CHARACTER as usize]);
impl Default for Library {
    fn default() -> Self {
        Self([Journal::default(); MAX_CHARACTER as usize])
    }
}
impl Game {
    pub fn arcane_controls(&mut self, player: usize, ch: Character) {
        let n = ch.number() as i32;
        if self.mem[ch.class()] != 1 || self.arcane_get(n, 2) == 0 || self.input.input_active != 0 {
            return;
        }
        let device = self.input.player_device_type[player];
        let (wheel, attack) = if device == PLAYER_DEVICE_KEYBOARD {
            use crate::platform::scancode::{SCANCODE_E, SCANCODE_Q};
            (self.input.key_down[SCANCODE_Q], self.input.key_pressed[SCANCODE_E])
        } else if device >= PLAYER_DEVICE_JOYSTICK_1 {
            let pad = (device - PLAYER_DEVICE_JOYSTICK_1) as usize;
            (self.input.joystick_button_down[pad][9], self.input.joystick_button_pressed[pad][10])
        } else {
            return;
        };
        if wheel && self.wheel_get(n, 0) == 0 {
            self.wheel_set(n, 0, 5);
        }
        if !wheel && self.wheel_get(n, 0) == 5 {
            self.wheel_close(player);
        }
        if attack && !wheel && self.arcane_get(n, 1) > 0 {
            self.arcane.0[n as usize].melee = true;
            self.input.player_device_button_pressed[player][1] = true;
        }
    }
    pub fn arcane_bind(&mut self, player: usize, ch: Character) {
        let n = ch.number() as i32;
        if self.mem[ch.class()] != 1 || self.wheel_get(n, 0) != 5 {
            return;
        }
        let picked = self.wheel_get(n, 1);
        for (i, pressed) in std::mem::take(&mut self.input.player_device_button_pressed[player]).into_iter().enumerate()
        {
            if pressed && picked > 0 {
                let id = self.arcane_get(n, 9 + picked);
                if self.arcane_set(n, 15 + i as i32, id) {
                    self.arcane.0[n as usize].notified = true;
                }
            }
        }
    }
    pub fn arcane_tick(&mut self, ch: Character) {
        if self.mem[ch.class()] != 1 || self.character_family(ch.number()) != b"CPLAYER\0" {
            return;
        }
        let staff = tier(self.mem.item(ch.weapon(1)), 360);
        let j = &mut self.arcane.0[ch.number() as usize];
        let max = j.resize(self.mem[ch.mana_max()], staff);
        self.mem[ch.mana_max()] = max;
        if staff > 0 || j.seen != 0 {
            self.mem[ch.mana()] = self.mem[ch.mana()].min(max.saturating_sub(self.mem[ch.mana_tapped()]));
        }
        j.shield = if self.mem[ch.mana()] == 0 { 0 } else { j.shield.saturating_sub(1) };

        let book = tier(self.mem.item(ch.weapon(0)), 365);
        if book > j.last_book {
            let before = (1u32 << (6 * j.last_book)) - 1;
            let after = (1u32 << (6 * book)) - 1;
            j.available |= j.seen & !j.learned & !j.discovered & (after ^ before);
        }
        j.last_book = book;
        for i in 0..16 {
            let slot = ch.item(i);
            if let Some(p) = page(self.mem.item(slot)) {
                if j.write(0, p, 0) {
                    self.mem.set_item(slot, 0)
                }
            }
        }
    }
    pub fn arcane_get(&self, n: i32, op: i32) -> i32 {
        if !(0..MAX_CHARACTER as i32).contains(&n) {
            return 0;
        }
        let ch = Character::nth(n as u32);
        if self.mem[ch.class()] != 1 {
            return 0;
        }
        let j = self.arcane.0[n as usize];
        let book = tier(self.mem.item(ch.weapon(0)), 365);
        match op {
            0 => book as i32,
            1 => tier(self.mem.item(ch.weapon(1)), 360) as i32,
            2 => j.seen.count_ones() as i32,
            3 => j.learned.count_ones() as i32,
            4 => j.shield as i32,
            5 => j.melee as i32,
            6 if j.discovered != 0 => j.discovered.trailing_zeros() as i32 + 1,
            7 if j.available != 0 => j.available.trailing_zeros() as i32 + 1,
            8 => j.notified as i32,
            9 => j.bonus as i32,
            10..=18 => item(j.slots[(op - 10) as usize].wrapping_sub(1)) as i32,
            100..=129 => j.status((op - 100) as u8, book),
            _ => 0,
        }
    }
    pub fn arcane_set(&mut self, n: i32, op: i32, value: i32) -> bool {
        if !(0..MAX_CHARACTER as i32).contains(&n) {
            return false;
        }
        let ch = Character::nth(n as u32);
        if self.mem[ch.class()] != 1 {
            return false;
        }
        let book = tier(self.mem.item(ch.weapon(0)), 365);
        let j = &mut self.arcane.0[n as usize];
        match op {
            3 => *j = Journal::default(),
            4 => j.shield = 900,
            5 => j.melee = false,
            8 => j.discovered &= j.discovered.wrapping_sub(1),
            9 => j.available &= j.available.wrapping_sub(1),
            22 => j.notified = false,
            6 => {
                let staff = tier(self.mem.item(ch.weapon(1)), 360);
                let saving = u16::from(staff.saturating_sub(2)) * 5 * value.clamp(0, 255) as u16 + j.credit as u16;
                j.credit = (saving % 100) as u8;
                self.mem[ch.mana()] = self.mem[ch.mana()]
                    .saturating_add((saving / 100) as u8)
                    .min(self.mem[ch.mana_max()].saturating_sub(self.mem[ch.mana_tapped()]));
            }
            7 if (15..=18).contains(&value) => j.slots[value as usize - 10] = 0,
            _ => return u16::try_from(value).ok().and_then(page).is_some_and(|p| j.write(op, p, book)),
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sealed_pages_duplicates_and_shortcuts() {
        let mut j = Journal::default();
        for p in 0..30 {
            assert_eq!(page(item(p)), Some(p));
            assert!(j.write(0, p, 0));
            assert!(!j.write(0, p, 5));
            assert!(!j.write(1, p, p / 6));
            assert!(!j.write(10, p, 5));
            assert!(j.write(1, p, p / 6 + 1));
            assert_eq!(j.status(p, 0), 3);
        }
        for i in 0..9 {
            assert!(j.write(10 + i, i as u8, 0))
        }
        assert_eq!(Journal::decode(j.encode()), j);
        assert!(j.write(15, 29, 0));
        assert_eq!(j.slots, [1, 2, 3, 4, 5, 30, 7, 8, 9]);
    }
    #[test]
    fn swapping_never_stacks() {
        let mut j = Journal::default();
        let mut m = 50;
        for _ in 0..10 {
            for t in 1..=5 {
                m = j.resize(m, t);
                assert_eq!(m, 45 + 5 * t)
            }
        }
        assert_eq!(j.resize(m, 0), 50);
    }

    use crate::world::test_room::TestRoom;
    #[test]
    fn wizard_loadout_and_catalog() {
        let mut r = TestRoom::new();
        let h = r.spawn_player([0., 0.], 1);
        let n = h.number() as i32;
        assert_eq!(r.mem.item(h.weapon(0)), 365);
        assert_eq!(r.mem.item(h.weapon(1)), 360);
        assert_eq!(r.arcane_get(n, 3), 3);
        assert!(matches!(r.arcane_get(n, 15), 232 | 233));
        r.mem[h.intelligence()] = 60;
        r.mem[h.mana()] = 10;
        r.mem[h.mana_max()] = 10;
        r.press(h, 0);
        assert_eq!(r.mem[h.mana()], 9);
        r.mem.set_item(h.item(0), 370);
        r.arcane_tick(h);
        assert_eq!(r.mem.item(h.item(0)), 0);
        assert_eq!(r.arcane_get(n, 124), 1);
        r.mem.set_item(h.item(0), 370);
        r.arcane_tick(h);
        assert_eq!(r.mem.item(h.item(0)), 370);
        for i in 0..5 {
            r.equip(h, 1, 360 + i);
            r.equip(h, 0, 365 + i);
            r.arcane_tick(h);
            assert_eq!(r.mem[h.mana_max()], 10 + i as u8);
            assert_eq!(r.mem[h.mana()], 9);
        }
        assert!(r.arcane_set(n, 1, 370));
        r.equip(h, 0, 365);
        assert_eq!(r.arcane_get(n, 124), 3);
    }
    #[test]
    fn wizard_casts_tier_five() {
        let mut r = TestRoom::new();
        let h = r.spawn_player([0., 0.], 1);
        let n = h.number() as i32;
        r.equip(h, 0, 369);
        r.mem[h.intelligence()] = 55;
        r.mem[h.mana_max()] = 100;
        for (i, cost) in [10, 9, 8, 8, 5, 12].into_iter().enumerate() {
            let id = 370 + i as i32;
            if id == 372 {
                let foe = r.spawn("CSQUIRE", [10., 0.], TEAM_MONSTER, 0);
                r.mem[foe.hits()] = 9;
            }
            for op in [0, 1, 17] {
                assert!(r.arcane_set(n, op, id));
            }
            r.mem[h.action()] = ACTION_STAND;
            r.mem[h.mana()] = 100;
            r.press(h, 2);
            assert_eq!(r.mem[h.mana()], 100 - cost, "{id}");
            r.release(h, 2);
            r.run(90);
        }
    }
    #[test]
    #[ignore = "visual inspection, offscreen display"]
    fn wizard_native_capture() {
        use crate::graphics::camera::Camera;
        let mut room = TestRoom::new();
        let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("wizard-native");
        std::fs::create_dir_all(&output).unwrap();
        let inputs = output.join("inputs.txt");
        let frames = output.join("frames.txt");
        std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
        crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
        room.engine.play_game_active = true;
        assert!(room.display_setup((1440, 900), false));
        room.display_load_all_textures();
        crate::playtest::stop_recording_for_benchmark();
        room.display.line_mode = 3;
        room.display.volumetric_shadows_on = false;
        let h = room.spawn_player([0., 0.], 1);
        let n = h.number() as i32;
        room.mem.set_str(h.name().ptr(), "Aster");
        room.input.player_device_button[0][..4].copy_from_slice(&[13, 14, 24, 12]);
        room.mem[h.intelligence()] = 60;
        room.mem[h.mana_max()] = 80;
        room.mem[h.mana()] = 80;
        let script = room.file("WSTATUS", SDF_FILE_IS_RUN);
        let width = room.system_get(crate::script::system::SYS_SCREENPARAMS, 0, 2) as f32;
        let status = room.obj_spawn(WINDOW, width * 0.5, 0., 0., script, 65535);
        room.split_update();
        for i in 0..30 {
            room.arcane_set(n, 2, item(i) as i32);
        }
        for i in 0..9 {
            room.arcane_set(n, 10 + i, 370 + i % 5);
        }
        let mut book = NULL;
        for k in (0..5).chain(14..16).chain(5..14) {
            if k == 0 {
                room.run(50);
            }
            if k < 5 {
                room.equip(h, 1, 360 + k);
                room.equip(h, 0, 365 + k);
            }
            if k == 5 {
                room.release(h, 1);
                room.run(50);
                room.arcane_set(n, 16, 371);
                room.wheel_set(n, 0, 5);
                room.wheel_set(n, 1, 2);
            }
            if k == 6 {
                room.wheel_close(0);
                let file = room.file("WARC", SDF_FILE_IS_RUN);
                assert_ne!(room.call_as(status, "WBAG.QUICK", &[242, 1]), 0);
                book = room.find_window(file, n);
                let w = Window::from_ptr(book).expect("quick use opens the equipped grimoire");
                room.mem.set(w.stat(1), 4 << 8);
            }
            if k == 7 {
                room.obj_destroy(book);
                let w = Window::from_ptr(status).unwrap();
                room.mem.set(w.stat(20), 1);
                room.call_as(status, "PSHOP.SETUPSHOPINVENTORY", &[status as i32, 3]);
                room.call_as(status, "PSHOP.SHELF", &[status as i32, 1]);
            }
            if k == 8 {
                let w = Window::from_ptr(status).unwrap();
                room.mem.set(w.stat(5), 0);
                room.mem.set(w.stat(1), 0);
            }
            if k == 14 {
                room.arcane_set(n, 7, 16);
                room.mem[h.action()] = ACTION_STAND;
                room.press(h, 1);
            }
            if k == 15 {
                room.run(12);
            }
            if (8..14).contains(&k) {
                room.arcane_set(n, 17, 370 + k as i32 - 8);
                room.mem[h.action()] = ACTION_STAND;
                if k == 10 {
                    room.spawn("CSQUIRE", [6., 0.], TEAM_MONSTER, 0);
                }
                room.press(h, 2);
                room.release(h, 2);
            }
            room.run(match k {
                10 => 1,
                12 => 30,
                13 => 16,
                _ => 5,
            });
            room.character_bone_frame_all();
            let cam = Camera {
                turn: [8000, 3900],
                turn_add: [0; 2],
                distance: if (8..14).contains(&k) { 30. } else { 14. },
                wanted_distance: 16.,
                target: [0., 0., 3.],
            };
            gl::skip(false);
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
            crate::playtest::drawing::save_picture(output.join(format!("wizard-{k:02}.bmp")).to_str().unwrap())
                .unwrap();
            if (8..14).contains(&k) {
                room.run(370);
            }
        }
    }

    #[test]
    fn shops_follow_the_campaign() {
        let mut room = TestRoom::new();
        let h = room.spawn_player([0., 0.], 1);
        let file = room.file("WSTATUS", SDF_FILE_IS_RUN);
        let ptr = room.obj_spawn(WINDOW, 0., 0., 0., file, 65535);
        let w = Window::from_ptr(ptr).unwrap();
        room.mem.set(w.binding(), h.number());
        for (kind, region, tier) in [(3, 0, 1), (3, 11, 2), (7, 3, 3), (8, 6, 4), (9, 6, 5)] {
            assert_eq!(room.call("PSHOP.ARCANETIER", &[kind, region]), tier);
            room.call_as(ptr, "PSHOP.SHELF", &[ptr as i32, tier]);
            assert_eq!(room.mem.item(w.shop_item(0)) as i32, 359 + tier);
            assert_eq!(room.mem.item(w.shop_item(1)) as i32, 364 + tier);
            room.call_as(ptr, "PSHOP.SHELF", &[ptr as i32, tier]);
            for i in 0..6 {
                assert_eq!(room.mem.item(w.shop_item(i)) as i32, item(((tier - 1) * 6 + i as i32) as u8) as i32);
            }
        }
        assert_eq!(room.call("PSHOP.ARCANETIER", &[9, 0]), 0);
    }
    #[test]
    fn legacy_orbs_retain_their_buttons_and_duplicates() {
        let mut room = TestRoom::new();
        let h = room.spawn_player([0., 0.], 1);
        room.mem.set_item(h.weapon(0), 232);
        room.mem.set_item(h.weapon(1), 33);
        room.mem.set_item(h.item(0), 255);
        room.mem.set_item(h.item(1), 255);
        let mut j = Journal::default();
        j.migrate(&mut room.mem, h);
        assert_eq!(j.status(23, 1), 3);
        assert_eq!(j.slots[5], 1);
        assert_eq!(room.mem.item(h.weapon(0)), 365);
        assert_eq!(room.mem.item(h.weapon(1)), 33);
        assert_eq!(room.mem.item(h.item(0)), 0);
        assert_eq!(room.mem.item(h.item(1)), 255);
    }
    #[test]
    fn a_purchase_never_trades_away_a_full_bag_for_a_sealed_page() {
        let mut room = TestRoom::new();
        let h = room.spawn_player([0., 0.], 1);
        let w = room.open_status(h);
        for i in 0..16 {
            room.mem.set_item(h.item(i), 360);
        }
        room.mem.set_item(w.shop_item(0), 375);
        room.mem.set(h.money(), 849);
        assert_eq!(room.call_as(w.ptr(), "WSTATUS.ICONSWAP", &[140, 224]), 0);
        assert_eq!(room.arcane_get(h.number() as i32, 129), 0);
        room.mem.set(h.money(), 1000);
        assert_ne!(room.call_as(w.ptr(), "WSTATUS.ICONSWAP", &[140, 224]), 0);
        assert_eq!(room.mem.get(h.money()), 150);
        assert_eq!(room.arcane_get(h.number() as i32, 129), 1);
        for i in 0..16 {
            assert_eq!(room.mem.item(h.item(i)), 360);
        }
    }
    #[test]
    fn each_shop_sells_and_buys_back_both_pieces_at_the_registered_price() {
        let mut room = TestRoom::new();
        let h = room.spawn_player([0., 0.], 1);
        let w = room.open_status(h);
        for (i, price) in [60, 150, 350, 650, 900].into_iter().enumerate() {
            room.call_as(w.ptr(), "PSHOP.SHELF", &[w.ptr() as i32, 1 + i as i32]);
            for slot in 0..2 {
                room.mem.set_item(h.item(0), 0);
                room.mem.set(h.money(), 1000);
                room.call_as(w.ptr(), "WSTATUS.ICONSWAP", &[140 + slot, 224]);
                assert_eq!(room.mem.item(h.item(0)), 360 + i as u16 + slot as u16 * 5);
                assert_eq!(room.mem.get(h.money()), 1000 - price);
                room.call_as(w.ptr(), "WSTATUS.ICONSWAP", &[224, 140]);
                assert_eq!(room.mem.item(h.item(0)), 0);
                assert_eq!(room.mem.get(h.money()), 1000 - price / 2);
            }
        }
    }
    #[test]
    fn original_pages_point_to_their_own_scripts_even_with_the_first_book() {
        let mut room = TestRoom::new();
        let h = room.spawn_player([0., 0.], 1);
        let n = h.number() as i32;
        for (index, cost) in
            [1, 1, 4, 1, 0, 1, 1, 1, 1, 4, 2, 1, 2, 2, 6, 2, 6, 4, 3, 6, 6, 6, 6, 6].into_iter().enumerate()
        {
            let id = 232 + index as i32;
            assert_eq!(room.call("ARCANE.COST", &[id]), cost, "{id}");
            assert_ne!(room.call("ARCANE.ICON", &[id]), 0, "{id}");
            assert!(room.arcane_set(n, 2, id));
            let button = (index % 4) as i32;
            assert!(room.arcane_set(n, 15 + button, id));
            assert_eq!(room.arcane_get(n, 15 + button), id);
            room.mem[h.intelligence()] = 50;
            room.mem[h.mana_max()] = 50;
            room.mem[h.mana()] = 50;
            room.mem[h.action()] = ACTION_STAND;
            room.press(h, button as u8);
            room.release(h, button as u8);
            room.run(90);
            assert_eq!(room.arcane_get(n, 100 + index as i32), 3);
        }
    }
    #[test]
    fn gamepad_wheel_only_reassigns_the_pressed_button() {
        let mut room = TestRoom::new();
        let h = room.spawn_player([0., 0.], 1);
        let n = h.number() as i32;
        room.input.player_device_type[0] = PLAYER_DEVICE_JOYSTICK_1;
        room.input.joystick_button_down[0][9] = true;
        room.arcane_controls(0, h);
        assert_eq!(room.wheel_get(n, 0), 5);
        room.wheel_set(n, 1, 2);
        room.input.player_device_button_pressed[0][3] = true;
        room.arcane_bind(0, h);
        room.input.joystick_button_down[0][9] = false;
        room.arcane_controls(0, h);
        assert_eq!(room.wheel_get(n, 0), 0);
        assert_eq!(room.arcane_get(n, 18), room.arcane_get(n, 11));
        assert_eq!(room.arcane_get(n, 15), room.arcane_get(n, 10));
        assert_eq!(room.arcane_get(n, 16), 0);
        assert_eq!(room.arcane_get(n, 17), 0);
        room.input.joystick_button_pressed[0][10] = true;
        room.arcane_controls(0, h);
        assert_eq!(room.arcane_get(n, 5), 1);
    }
    #[test]
    fn wheel_binds_all_four_actions_without_spending_mana() {
        let mut room = TestRoom::new();
        let h = room.spawn_player([0., 0.], 1);
        let n = h.number() as i32;
        let mana = room.mem[h.mana()];
        room.input.key_down[crate::platform::scancode::SCANCODE_Q] = true;
        room.play(1);
        assert_eq!(room.wheel_get(n, 0), 5);
        room.wheel_set(n, 1, 2);
        for i in 0..4 {
            room.push(i);
            room.play(1);
            room.let_go(i);
            room.play(1);
        }
        room.input.key_down[crate::platform::scancode::SCANCODE_Q] = false;
        room.play(1);
        for op in 15..19 {
            assert_eq!(room.arcane_get(n, op), room.arcane_get(n, 11));
        }
        assert_eq!(room.mem[h.mana()], mana);
        assert_eq!(room.wheel_get(n, 0), 0);
    }
    #[test]
    #[ignore = "requires an isolated QA home"]
    fn wizard_save_roundtrip() {
        let qa = std::env::var_os("HOME").unwrap();
        assert!(std::path::Path::new(&qa).ends_with("target/qa-home"));
        assert_eq!(Some(qa), std::env::var_os("USERPROFILE"));
        let mut room = TestRoom::new();
        let h = room.spawn_player([0., 0.], 1);
        let n = h.number() as i32;
        room.equip(h, 1, 364);
        room.arcane_set(n, 0, 375);
        room.arcane_tick(h);
        let before = room.arcane.0[n as usize].encode();
        room.save_game(908);
        room.arcane_set(n, 3, 0);
        room.load_game(908);
        assert_eq!(before, room.arcane.0[n as usize].encode());
    }

    #[test]
    fn shield_and_staff_only_reward_real_hostiles() {
        let mut room = TestRoom::new();
        let h = room.spawn_player([0., 0.], 1);
        let n = h.number() as i32;
        room.equip(h, 1, 364);
        room.mem[h.mana_max()] = 50;
        room.mem[h.mana()] = 20;
        room.mem[h.hits_max()] = 40;
        room.mem[h.hits()] = 40;
        room.arcane_tick(h);
        room.arcane_set(n, 4, 0);
        room.arcane_set(n, 4, 0);
        let enemy = room.spawn("CSQUIRE", [9., 0.], TEAM_MONSTER, 0);
        room.damage_character_by(enemy.number() as i32, n, 6 << 8);
        assert_eq!(room.mem[h.hits()], 37);
        assert_eq!(room.mem[h.mana()], 17);
        for (object, owner, expected) in [(255, 65535, 17), (1, h.number(), 17), (2, 65535, 19)] {
            let foe = room.spawn("CSQUIRE", [9., 2.], TEAM_MONSTER, 0);
            room.mem[foe.room_object()] = object;
            room.mem.set(foe.owner(), owner);
            room.mem[foe.hits()] = 1;
            room.damage_character_by(n, foe.number() as i32, 100 << 8);
            assert_eq!(room.mem[h.mana()], expected);
        }
    }
    #[test]
    fn each_staff_uses_the_same_attack() {
        let mut room = TestRoom::new();
        let h = room.spawn_player([0., 0.], 1);
        let mut first = None;
        for staff in 360..365 {
            room.equip(h, 1, staff);
            room.mem[h.action()] = ACTION_STAND;
            room.mem.set(h.reload_right_timer(), 0);
            room.press(h, 1);
            let attack = (room.mem[h.action()], room.mem.get(h.reload_right_timer()));
            assert_ne!(attack.0, ACTION_STAND);
            assert_eq!(attack, *first.get_or_insert(attack));
            room.release(h, 1);
            room.run(90);
        }
    }
}
