// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.
//! Permanent Wizard knowledge. Bindings point to pages, never to sellable items.
use crate::base::mem::Mem;
use crate::prelude::*;

const GESTURE_TICKS: u32 = 15;
pub(crate) const STAFF_GESTURE_TICKS: u32 = 30;

#[derive(Clone, Copy, Debug, PartialEq)]
struct GearGesture {
    item: u16,
    started: u32,
    long: bool,
    mage_mode: bool,
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Journal {
    seen: u64,
    learned: u64,
    slots: [u8; 9],
    bonus: u8,
    pub shield: u16,
    credit: u8,
    mage_mode: bool,
    gestures: [Option<GearGesture>; 4],
    swallow_release: [bool; 4],
    wheel_owner: Option<u8>,
    wheel_assigned: bool,
    room_seen: Option<u16>,
    pub(crate) targeting: super::arcane_target::Targeting,
    discovered: u64,
    available: u64,
    last_book: u8,
    notified: bool,
    // Transient hostile field control: never part of ARC1/ARC2 saves.
    field_control_end: u32,
    field_control_kind: u8,
}

pub fn page(item: u16) -> Option<u8> {
    match item {
        232..=235 | 237..=255 => Some((item - 232) as u8),
        370..=375 => Some((item - 346) as u8),
        355..=357 => Some((item - 325) as u8),
        _ => None,
    }
}
fn item(p: u8) -> u16 {
    match p {
        0..=3 | 5..=23 => 232 + p as u16,
        24..=29 => 346 + p as u16,
        30..=32 => 325 + p as u16,
        _ => 0,
    }
}
const PAGE_COUNT: u8 = 33;
const PAGE_MASK: u64 = ((1u64 << PAGE_COUNT) - 1) & !(1u64<<4); // Disenchant stays reserved for Mystic; do not renumber saves.
fn required_book(p: u8) -> u8 {
    if p >= 30 {
        4
    } else {
        p / 6 + 1
    }
}
fn available_pages(book: u8) -> u64 {
    (0..PAGE_COUNT).filter(|&p| p!=4 && required_book(p) <= book).fold(0, |mask, p| mask | (1u64 << p))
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
        if p >= PAGE_COUNT || p==4 || self.seen & (1 << p) == 0 {
            0
        } else if self.learned & (1 << p) != 0 {
            3
        } else if book >= required_book(p) {
            2
        } else {
            1
        }
    }
    fn write(&mut self, op: i32, p: u8, book: u8) -> bool {
        if p >= PAGE_COUNT || p==4 {
            return false;
        }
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
    pub fn encode(self) -> [u8; 26] {
        let mut out = [0; 26];
        out[..8].copy_from_slice(&self.seen.to_le_bytes());
        out[8..16].copy_from_slice(&self.learned.to_le_bytes());
        out[16..25].copy_from_slice(&self.slots);
        out[25] = self.bonus;
        out
    }
    pub fn legacy_encode(self) -> Option<[u8; 18]> {
        if self.seen >> 30 != 0 {
            return None;
        }
        let mut out = [0; 18];
        out[..4].copy_from_slice(&(self.seen as u32).to_le_bytes());
        out[4..8].copy_from_slice(&(self.learned as u32).to_le_bytes());
        out[8..17].copy_from_slice(&self.slots);
        out[17] = self.bonus;
        Some(out)
    }
    pub fn decode_legacy(bytes: [u8; 18]) -> Self {
        let mut extended = [0; 26];
        extended[..4].copy_from_slice(&bytes[..4]);
        extended[8..12].copy_from_slice(&bytes[4..8]);
        extended[16..25].copy_from_slice(&bytes[8..17]);
        extended[25] = bytes[17];
        // Old saves had 30 valid pages. Ignore unused/corrupt high bits.
        extended[3] &= 0x3f;
        Self::decode(extended)
    }
    pub fn decode(bytes: [u8; 26]) -> Self {
        let mut j = Self { seen: u64::from_le_bytes(bytes[..8].try_into().unwrap()) & PAGE_MASK, ..Self::default() };
        j.learned = u64::from_le_bytes(bytes[8..16].try_into().unwrap()) & j.seen;
        for (i, &n) in bytes[16..25].iter().enumerate() {
            if (1..=PAGE_COUNT).contains(&n) && j.status(n - 1, 0) == 3 {
                j.slots[i] = n;
            }
        }
        j.bonus = bytes[25];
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
    /// Clears only temporary input state; knowledge, journal bindings and physical equipment remain.
    fn arcane_cancel_mode(&mut self, player: usize, ch: Character) {
        let n = ch.number() as i32;
        let j = &mut self.arcane.0[n as usize];
        j.mage_mode = false;
        j.gestures = [None; 4];
        j.wheel_owner = None;
        j.wheel_assigned = false;
        if self.wheel_get(n, 0) == 5 {
            self.wheel_close(player);
        }
        self.aim_close(player);
        self.arcane_target_cancel(ch);
    }

    /// Focus loss isn't a release of the staff/book gesture. Keep the selected
    /// mage mode and learned spells, but don't cast the interrupted gesture.
    pub(crate) fn arcane_cancel_mouse_gesture(&mut self, ch: Character) {
        if self.mem[ch.class()] != 1 {
            return;
        }
        let j = &mut self.arcane.0[ch.number() as usize];
        j.gestures = [None; 4];
        j.swallow_release = [false; 4];
        j.wheel_owner = None;
        j.wheel_assigned = false;
        self.arcane_target_cancel(ch);
    }

    /// Physical book and staff buttons are remapped by the ordinary equipment controls.
    /// The press is handled in CPLAYER; this tick decides when the held gesture becomes long.
    pub fn arcane_controls(&mut self, player: usize, ch: Character) {
        if self.mem[ch.class()] != 1 {
            return;
        }
        let n = ch.number() as i32;
        let room = self.map.map_current_room;
        let equipped = [0, 1, 2, 3].map(|i| self.mem.item(ch.weapon(i)));
        let both = equipped.iter().any(|&id| tier(id, 360) != 0) && equipped.iter().any(|&id| tier(id, 365) != 0);
        let changed_room = self.arcane.0[n as usize].room_seen.replace(room).is_some_and(|prior| prior != room);
        let allowed = (self.remote_actor_valid(player)||(self.input.player_device_controls_active[player] != 0&&self.input.input_active == 0))
            && !self.menu.is_busy(player)
            // A host text field cannot suppress the remote wizard.
            && self.mem[ch.hits()] != 0
            && self.mem.get(ch.mount()) >= MAX_CHARACTER
            && self.mem.get(ch.petrify_timer()) == 0;
        if changed_room || !allowed || (self.arcane.0[n as usize].mage_mode && !both) {
            self.arcane_cancel_mode(player, ch);
            return;
        }
        let frame = self.engine.main_game_frame;
        for i in 0..4 {
            let Some(mut gesture) = self.arcane.0[n as usize].gestures[i] else { continue };
            if gesture.item != equipped[i] {
                self.arcane.0[n as usize].gestures[i] = None;
                if self.arcane.0[n as usize].wheel_owner == Some(i as u8) {
                    self.arcane.0[n as usize].wheel_owner = None;
                    self.wheel_close(player);
                }
                continue;
            }
            let book = tier(gesture.item, 365) != 0;
            let threshold = if book { GESTURE_TICKS } else { STAFF_GESTURE_TICKS };
            if !gesture.long && frame.wrapping_sub(gesture.started) >= threshold {
                // Record the held gesture before changing mode. A later release only consumes it.
                gesture.long = true;
                self.arcane.0[n as usize].gestures[i] = Some(gesture);
                if book {
                    if self.wheel_get(n, 0) == 0 {
                        self.aim_close(player);
                        self.arcane_target_cancel(ch);
                        self.arcane.0[n as usize].wheel_owner = Some(i as u8);
                        self.arcane.0[n as usize].wheel_assigned = false;
                        self.wheel_set(n, 0, 5);
                    }
                } else if both && self.wheel_get(n, 0) == 0 {
                    self.arcane.0[n as usize].mage_mode = !self.arcane.0[n as usize].mage_mode;
                    self.aim_close(player);
                    self.arcane_target_cancel(ch);
                }
            }
        }
    }

    /// Pressing a destination while the book wheel is held only changes its journal binding.
    pub fn arcane_bind(&mut self, player: usize, ch: Character) {
        let n = ch.number() as i32;
        if self.mem[ch.class()] != 1 || self.wheel_get(n, 0) != 5 {
            return;
        }
        let picked = self.wheel_get(n, 1);
        for (i, pressed) in std::mem::take(&mut self.input.player_device_button_pressed[player]).into_iter().enumerate()
        {
            if pressed && picked > 0 && self.arcane.0[n as usize].wheel_owner != Some(i as u8) {
                let id = self.arcane_get(n, 9 + picked);
                if id != 0 && self.arcane_set(n, 15 + i as i32, id) {
                    self.arcane.0[n as usize].wheel_assigned = true;
                    self.arcane.0[n as usize].notified = true;
                }
            }
        }
    }

    /// Invokes the registered native action exactly once, with the same grip as a normal equipped item.
    fn arcane_item_event(&mut self, ch: Character, button: usize, id: u16, release: bool) {
        if id == 0 {
            return;
        }
        use crate::script::interpreter::MODEL_LEFT_FILE;
        let event = self.mem[ch.event()];
        let grip = self.item.weapon_setup_grip;
        let object = self.script.current_object_data;
        self.mem[ch.event()] = button as u8 | if release { 8 } else { 0 };
        self.item.weapon_setup_grip = MODEL_LEFT_FILE as u16 + 24 * button as u16;
        self.script.current_object_data = ch.ptr();
        self.item_run_function(id, if release { FAST_FUNCTION_UNPRESSED } else { FAST_FUNCTION_EVENT });
        self.script.current_object_data = object;
        self.item.weapon_setup_grip = grip;
        self.mem[ch.event()] = event;
    }

    /// Central dispatch for the Wizard's ordinary four action slots. Targeted spells are adapted
    /// separately; this is the single click entry point for both the book and mage mode.
    fn arcane_spell_click(&mut self, ch: Character, button: usize) {
        let spell = self.arcane_get(ch.number() as i32, 15 + button as i32) as u16;
        if !self.arcane_target_click(ch, button as u8, spell) {
            self.arcane_item_event(ch, button, spell, false);
        }
    }

    pub fn arcane_action_input(&mut self, ch: Character, event: u8) -> bool {
        if self.mem[ch.class()] != 1 {
            return false;
        }
        let n = ch.number() as i32;
        let button = (event & 3) as usize;
        let item = self.mem.item(ch.weapon(button as u32));
        let gear = tier(item, 360) != 0 || tier(item, 365) != 0;
        let release = event & 8 != 0;
        let frame = self.engine.main_game_frame;
        if !release {
            if gear {
                let j = &mut self.arcane.0[n as usize];
                j.gestures[button] = Some(GearGesture { item, started: frame, long: false, mage_mode: j.mage_mode });
                j.swallow_release[button] = true;
                return true;
            }
            if self.arcane.0[n as usize].mage_mode {
                self.arcane.0[n as usize].swallow_release[button] = true;
                self.arcane_spell_click(ch, button);
                return true;
            }
            if self.arcane_target_active(ch) {
                self.arcane_target_click(ch, button as u8, 0);
                self.arcane.0[n as usize].swallow_release[button] = true;
                return true;
            }
            self.arcane.0[n as usize].swallow_release[button] = false;
            return false;
        }
        let swallowed = std::mem::take(&mut self.arcane.0[n as usize].swallow_release[button]);
        let Some(gesture) = self.arcane.0[n as usize].gestures[button].take() else {
            return swallowed;
        };
        if gesture.item != item {
            return true;
        }
        let book = tier(item, 365) != 0;
        let threshold = if book { GESTURE_TICKS } else { STAFF_GESTURE_TICKS };
        let long = gesture.long || frame.wrapping_sub(gesture.started) >= threshold;
        if book {
            if long {
                if self.arcane.0[n as usize].wheel_owner == Some(button as u8) {
                    let pick = self.wheel_get(n, 1);
                    if pick > 0 && !self.arcane.0[n as usize].wheel_assigned {
                        let id = self.arcane_get(n, 9 + pick);
                        if id != 0 && self.arcane_set(n, 15 + button as i32, id) {
                            self.arcane.0[n as usize].notified = true;
                        }
                    }
                    self.arcane.0[n as usize].wheel_owner = None;
                    self.arcane.0[n as usize].wheel_assigned = false;
                    if let Some(player) = self.character_player(n) {
                        self.wheel_close(player);
                    }
                }
            } else {
                self.arcane_spell_click(ch, button);
            }
        } else if long {
            // Staff mode already changed at the threshold, never on the release.
        } else if gesture.mage_mode {
            self.arcane_spell_click(ch, button);
        } else {
            if !self.arcane_target_click(ch, button as u8, 0) {
                self.arcane_item_event(ch, button, item, false);
            }
        }
        true
    }
    pub fn arcane_tick(&mut self, ch: Character) {
        if self.mem[ch.class()] != 1 || self.character_family(ch.number()) != b"CPLAYER\0" {
            return;
        }
        self.arcane_target_validate(ch);
        if self.mem[ch.hits()] == 0 {
            if let Some(player) = self.character_player(ch.number() as i32) {
                self.arcane_cancel_mode(player, ch);
            }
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
            let before = available_pages(j.last_book);
            let after = available_pages(book);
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
            5 => j.mage_mode as i32,
            23 => self.arcane_target_confirming(ch) as i32,
            24 => j.wheel_owner.map_or(0, |button| button as i32 + 1),
            6 if j.discovered != 0 => j.discovered.trailing_zeros() as i32 + 1,
            7 if j.available != 0 => j.available.trailing_zeros() as i32 + 1,
            8 => j.notified as i32,
            9 => j.bonus as i32,
            10..=18 => item(j.slots[(op - 10) as usize].wrapping_sub(1)) as i32,
            100..=132 => j.status((op - 100) as u8, book),
            _ => 0,
        }
    }
    fn arcane_field_eligible(&self,ch:Character)->bool {
        let name=self.mem.slice(MAIN_CHARACTER_SCRIPT_NAME+u32::from(ch.number())*8,8);
        let boss=matches!(name,b"CKRATK\0\0"|b"CKGRAVE\0"|b"CGURMFR\0"|b"CGURMHD\0"
            |b"CSOVJAG\0"|b"CJROOTBS"|b"CDWEAVE\0"|b"CDTOMB\0\0"|b"CDWBRUTE"
            |b"CWTSENT\0"|b"CWTMAGUS"|b"CWTECHO\0"|b"CHOLLOW\0"|b"CDRAGON\0");
        !boss && self.object.main_character_on[ch.number() as usize]!=0
            && self.mem[ch.team()]==TEAM_MONSTER
            && self.mem[ch.hits()]>0 && self.mem[ch.hits_max()]<255
            && self.mem[ch.script_flags()]&(2|4)==0 // native knockout/petrify protection
            && self.mem.get(ch.owner())>=MAX_CHARACTER
    }

    // Apply after scripted Refresh/Walk have set the actual movement velocity.
    // Only ordinary pursuit is affected, not strike frames, jumps, HP or AI.
    pub(super) fn arcane_field_movement(&mut self,ch:Character) {
        if !self.arcane_field_eligible(ch) || self.mem[ch.action()]!=ACTION_WALK {return;}
        let j=self.arcane.0[ch.number() as usize];
        if self.engine.main_game_frame>=j.field_control_end {return;}
        let scale=if j.field_control_kind==3 {0.35} else {0.55};
        for f in [ch.velocity_x(),ch.velocity_y()] {
            self.mem.set(f,self.mem.get(f)*scale);
        }
    }
    pub fn arcane_set(&mut self, n: i32, op: i32, value: i32) -> bool {
        if !(0..MAX_CHARACTER as i32).contains(&n) {
            return false;
        }
        let ch = Character::nth(n as u32);
        if op == 26 {
            // Called by PFSTORM only after a real native character impact and
            // its own DEFLECT check. Reject arbitrary/non-impact invocations.
            return self.allow_firestorm_boss_impact(ch, value);
        }
        if op == 25 {
            // PARC's native field has already checked range, height and clear
            // route. Recheck eligibility here, independently of Wizard class.
            if !self.arcane_field_eligible(ch) || !matches!(value,1|3) {return false;}
            let now=self.engine.main_game_frame;
            let j=&mut self.arcane.0[n as usize];
            // Singularity is the stronger short pull/slow, not a permanent
            // stun or damage multiplier. Overlapping fields never stack.
            if j.field_control_end<=now || value as u8>=j.field_control_kind {
                j.field_control_kind=value as u8;
                j.field_control_end=now.saturating_add(if value==3 {7} else {12});
            }
            return true;
        }
        if self.mem[ch.class()] != 1 {
            return false;
        }
        let book = tier(self.mem.item(ch.weapon(0)), 365);
        let j = &mut self.arcane.0[n as usize];
        match op {
            3 => *j = Journal::default(),
            4 => j.shield = 900,
            5 => j.mage_mode = false,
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
            if p==4 {assert!(!j.write(2,p,0));assert_eq!(item(p),0);continue;}
            assert_eq!(page(item(p)), Some(p));
            assert!(j.write(0, p, 0));
            assert!(!j.write(0, p, 5));
            assert!(!j.write(1, p, p / 6));
            assert!(!j.write(10, p, 5));
            assert!(j.write(1, p, p / 6 + 1));
            assert_eq!(j.status(p, 0), 3);
        }
        for i in 0..9 {
            assert_eq!(j.write(10 + i, i as u8, 0),i!=4)
        }
        assert_eq!(Journal::decode(j.encode()), j);
        assert!(j.write(15, 29, 0));
        assert_eq!(j.slots, [1, 2, 3, 4, 0, 30, 7, 8, 9]);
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
        assert_eq!(r.mem[h.mana()], 10, "tap resolves only on release");
        r.release(h, 0);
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
        r.arcane.0[n as usize].mage_mode = true;
        // Astral Judgment is checked by the native targeted callbacks.
        for (i, cost) in [8, 7, 5, 5, 5].into_iter().enumerate() {
            let id = 370 + i as i32;
            // Native Tier V registry and actual casting must agree after the mana rebalance.
            assert_eq!(r.call("IARC.COST", &[id]), cost as i32);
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
    fn grimoire_window_hides_undiscovered_pages_and_accepts_controller() {
        use crate::graphics::camera::Camera;
        use crate::ui::focus::Action;
        let mut room = TestRoom::new();
        let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("book-ui-native");
        std::fs::create_dir_all(&output).unwrap();
        let inputs = output.join("inputs.txt");
        let frames = output.join("frames.txt");
        std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
        crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
        room.engine.play_game_active = true;
        assert!(room.display_setup((1280, 800), false));
        room.display_load_all_textures();
        crate::playtest::stop_recording_for_benchmark();
        let h = room.spawn_player([0., 0.], 1);
        let n = h.number() as i32;
        room.mem.set_str(h.name().ptr(), "Aster");
        room.input.player_device_type[0] = PLAYER_DEVICE_JOYSTICK_1;
        room.input.player_device_button[0][..5].copy_from_slice(&[3, 2, 1, 4, 6]);
        let status = room.open_status(h);
        room.call_as(status.ptr(), "WSTATUS.OPENPANELS", &[status.ptr() as i32, h.ptr() as i32]);
        assert_eq!(room.call_as(status.ptr(), "IGRIM.OPEN", &[h.ptr() as i32]), 1);
        let script = room.file("WARC", SDF_FILE_IS_RUN);
        let panel = Window::from_ptr(room.find_window(script, n)).expect("grimoire exists");
        assert_eq!(room.arcane_get(n, 124), 0, "tier V page is unknown");
        let cam =
            Camera { turn: [8000, 3900], turn_add: [0; 2], distance: 14., wanted_distance: 16., target: [0., 0., 3.] };
        let picture = |room: &mut TestRoom, filename: &str| {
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
            crate::playtest::drawing::save_picture(output.join(filename).to_str().unwrap()).unwrap();
        };
        picture(&mut room, "01-starting-page.bmp");
        room.windows_update();
        room.windows_update();
        // A physical controller moves focus from Tier I to Tier II and confirms the tab.
        room.input.joystick_button_down[0][23] = true;
        room.input.joystick_button_pressed[0][23] = true;
        room.windows_update();
        room.input.joystick_button_down[0][23] = false;
        room.input.joystick_button_pressed[0][23] = false;
        room.windows_update();
        room.input.joystick_button_down[0][1] = true;
        room.input.joystick_button_pressed[0][1] = true;
        room.windows_update();
        room.input.joystick_button_down[0][1] = false;
        room.input.joystick_button_pressed[0][1] = false;
        room.windows_update();
        assert_eq!(room.mem[panel.ptr() + 15], 1, "physical D-pad and A activate Tier II");
        // Stable IDs are assigned to all five tabs; the native menu registers them for this player.
        assert!(room.action_at_widget_for_test(0, panel.ptr(), 14, Action::Confirm));
        room.fast_run_script(script, FAST_FUNCTION_REFRESH, panel.ptr());
        assert_eq!(room.mem[panel.ptr() + 15], 4);
        assert_eq!(room.arcane_get(n, 124), 0);
        picture(&mut room, "02-undiscovered-tier-V.bmp");
        // Unknown rows have no selectable widget, but the same source row becomes accessible on discovery.
        assert!(!room.action_at_widget_for_test(0, panel.ptr(), 20, Action::Confirm));
        assert!(room.arcane_set(n, 0, 370));
        assert_eq!(room.arcane_get(n, 124), 1);
        picture(&mut room, "03-sealed-page.bmp");
        assert!(room.action_at_widget_for_test(0, panel.ptr(), 20, Action::Confirm));
        room.fast_run_script(script, FAST_FUNCTION_REFRESH, panel.ptr());
        room.equip(h, 0, 369);
        picture(&mut room, "04-ready-to-learn.bmp");
        assert!(room.action_at_widget_for_test(0, panel.ptr(), 40, Action::Confirm));
        room.fast_run_script(script, FAST_FUNCTION_REFRESH, panel.ptr());
        assert_eq!(room.arcane_get(n, 124), 3);
        picture(&mut room, "05-learned-page.bmp");
        let choose = |room: &mut TestRoom, row: u16, target: u16| {
            assert!(room.action_at_widget_for_test(0, panel.ptr(), row, Action::Confirm));
            room.fast_run_script(script, FAST_FUNCTION_REFRESH, panel.ptr());
            room.end_window_view();
            room.windows_update();
            assert_eq!(room.focused_item_for_test(0, panel.ptr()), Some(60));
            assert!(room.action_at_widget_for_test(0, panel.ptr(), target, Action::Confirm));
            room.fast_run_script(script, FAST_FUNCTION_REFRESH, panel.ptr());
            room.end_window_view();
            assert_eq!(room.focused_item_for_test(0, panel.ptr()), Some(row));
            assert_eq!(room.mem[panel.ptr() + 19], 0);
            room.windows_update();
        };
        choose(&mut room, 20, 50);
        assert_eq!(room.arcane_get(n, 10), 370);
        // All four cross buttons are native focusable targets during an explicit choice.
        for slot in 0..4u16 {
            choose(&mut room, 20, 60 + slot);
            assert_eq!(room.arcane_get(n, 15 + slot as i32), 370);
        }
        picture(&mut room, "06-cross-four-bindings.bmp");
        // Regional pages are a second Tier IV spread: never reveal undiscovered names/icons.
        assert!(room.action_at_widget_for_test(0, panel.ptr(), 15, Action::Confirm));
        room.fast_run_script(script, FAST_FUNCTION_REFRESH, panel.ptr());
        assert_eq!(room.mem[panel.ptr() + 15], 5);
        assert_eq!(room.arcane_get(n, 132), 0);
        picture(&mut room, "07-unknown-regional-tier-IV.bmp");
        assert!(!room.action_at_widget_for_test(0, panel.ptr(), 22, Action::Confirm));
        assert!(room.arcane_set(n, 0, 357));
        room.equip(h, 0, 367);
        picture(&mut room, "08-tier-III-book-sealed-region.bmp");
        assert!(room.action_at_widget_for_test(0, panel.ptr(), 22, Action::Confirm));
        room.fast_run_script(script, FAST_FUNCTION_REFRESH, panel.ptr());
        assert_eq!(room.arcane_get(n, 132), 1);
        room.equip(h, 0, 368);
        picture(&mut room, "09-tier-IV-book-ready-region.bmp");
        assert!(room.action_at_widget_for_test(0, panel.ptr(), 40, Action::Confirm));
        room.fast_run_script(script, FAST_FUNCTION_REFRESH, panel.ptr());
        assert_eq!(room.arcane_get(n, 132), 3);
        picture(&mut room, "10-learned-regional-Sunseal.bmp");
        choose(&mut room, 22, 63);
        assert_eq!(room.arcane_get(n, 18), 357);
        assert_eq!(room.arcane_get(n, 130), 0);
        assert_eq!(room.arcane_get(n, 131), 0);
        assert!(room.action_at_widget_for_test(0, panel.ptr(), 80, Action::Back));
        room.fast_run_script(script, FAST_FUNCTION_REFRESH, panel.ptr());
        assert_eq!(room.find_window(script, n), NULL);
    }
    #[test]
    #[ignore = "native controller and offscreen book navigation"]
    fn book_navigation_physical_dpad_and_stick_one_two_four() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("book-navigation-r6");
        std::fs::create_dir_all(&dir).unwrap();
        for count in [1usize, 2, 4] {
            let mut room = TestRoom::new();
            let mut heroes = Vec::new();
            for p in 0..count {
                heroes.push(room.spawn_player([p as f32 * 6.0, 0.], 1));
            }
            for p in count..4 {
                room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, 65535);
            }
            for (p, &h) in heroes.iter().enumerate() {
                room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, h.number());
                room.input.player_device_type[p] = PLAYER_DEVICE_JOYSTICK_1 + p as u8;
                room.input.player_device_controls_active[p] = 1;
                room.input.player_device_button[p][..5]
                    .copy_from_slice(&[[3, 2, 1, 4, 6], [2, 4, 3, 1, 6], [1, 3, 4, 2, 6], [7, 8, 9, 10, 6]][p]);
                room.mem[h.intelligence()] = 50;
                room.mem[h.mana_max()] = 50;
                room.mem[h.mana()] = 50;
                room.equip(h, 0, 369);
                assert!(room.arcane_set(h.number() as i32, 2, 232));
                assert!(room.arcane_set(h.number() as i32, 2, 237));
                assert!(room.arcane_set(h.number() as i32, 2, 370));
                assert!(room.arcane_set(h.number() as i32, 2, 355));
                assert!(room.arcane_set(h.number() as i32, 2, 357));
            }
            let inputs = dir.join(format!("input-{count}.txt"));
            let frames = dir.join(format!("frames-{count}.txt"));
            std::fs::write(&inputs, "seed 21\n999 end\n").unwrap();
            crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
            room.engine.play_game_active = true;
            assert!(room.display_setup((1280, 720), false));
            room.display_load_all_textures();
            crate::playtest::stop_recording_for_benchmark();
            room.split.is_wanted = true;
            room.split_update();
            room.input.mouse_is_elsewhere = true;
            // Open the real inventory and use the existing book entry through the item script.
            let status_script = room.file("WSTATUS", SDF_FILE_IS_RUN);
            let book_script = room.file("WARC", SDF_FILE_IS_RUN);
            let mut panels = Vec::new();
            for (p, &h) in heroes.iter().enumerate() {
                let status = room.obj_spawn(WINDOW, 0., 0., p as f32, status_script, 65535);
                room.call_as(status, "WSTATUS.OPENPANELS", &[status as i32, h.ptr() as i32]);
                assert_eq!(room.call_as(status, "IGRIM.OPEN", &[h.ptr() as i32]), 1);
                panels.push(Window::from_ptr(room.find_window(book_script, h.number() as i32)).unwrap());
            }
            let draw = |room: &mut TestRoom| {
                gl::skip(false);
                room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[40, 40, 40]);
                room.display_clear_buffers();
                room.gl_load_matrix(WINDOW_CAMERA_MATRIX);
                display_zbuffer_off();
                display_texture_on();
                display_blend_trans();
                display_cull_on();
                room.windows_update();
            };
            draw(&mut room);
            draw(&mut room);
            let move_pad = |room: &mut TestRoom, p: usize, direction: usize, analog: bool| {
                if analog {
                    let [x, y] = [[0., -1.], [0., 1.], [-1., 0.], [1., 0.]][direction];
                    room.input.joystick_position_xy[p][..2].copy_from_slice(&[x, y]);
                } else {
                    room.input.joystick_button_down[p][20 + direction] = true;
                    room.input.joystick_button_pressed[p][20 + direction] = true;
                }
                draw(room);
                room.input.joystick_position_xy[p][..2].fill(0.);
                room.input.joystick_button_down[p].fill(false);
                room.input.joystick_button_pressed[p].fill(false);
                draw(room);
            };
            let confirm = |room: &mut TestRoom, p: usize, button: usize| {
                room.input.joystick_button_down[p][button] = true;
                room.input.joystick_button_pressed[p][button] = true;
                draw(room);
                room.input.joystick_button_down[p][button] = false;
                room.input.joystick_button_pressed[p][button] = false;
                draw(room);
            };
            for (p, &panel) in panels.iter().enumerate() {
                let ptr = panel.ptr();
                let n = heroes[p].number() as i32;
                assert_eq!(room.focused_item_for_test(p, ptr), Some(10));
                move_pad(&mut room, p, 1, false);
                let row = room.focused_item_for_test(p, ptr).unwrap();
                assert_eq!(row, 20);
                assert_eq!(room.mem[ptr + 17], 0, "highlight selects the matching detail");
                for slot in 0..4 {
                    assert!(room.arcane_set(n, 15 + slot, 237));
                }
                // Selecting a spell does not mutate a shortcut until a destination is confirmed.
                for slot in 0..4usize {
                    confirm(&mut room, p, 1);
                    assert_eq!(room.focused_item_for_test(p, ptr), Some(60));
                    assert_eq!(room.mem[ptr + 19], 1);
                    assert_eq!(room.arcane_get(n, 15 + slot as i32), 237);
                    if p < 3 && slot != 0 {
                        let key = room.input.player_device_button[p][slot];
                        let direction = match key {
                            1 => 1,
                            2 => 3,
                            3 => 2,
                            4 => 0,
                            _ => unreachable!(),
                        };
                        move_pad(&mut room, p, direction, slot % 2 == 0);
                    }
                    if p == 3 {
                        // Non-face-button mappings keep the original two by two arrangement.
                        if slot >= 2 {
                            move_pad(&mut room, p, 1, true);
                        }
                        if slot % 2 != 0 {
                            move_pad(&mut room, p, 3, false);
                        }
                    }
                    assert_eq!(room.focused_item_for_test(p, ptr), Some(60 + slot as u16));
                    confirm(&mut room, p, 1);
                    assert_eq!(room.arcane_get(n, 15 + slot as i32), 232);
                    assert_eq!(room.focused_item_for_test(p, ptr), Some(row));
                    assert_eq!(room.mem[ptr + 19], 0);
                }
                // Back cancels a destination choice rather than closing the book.
                confirm(&mut room, p, 1);
                confirm(&mut room, p, 2);
                assert_eq!(room.focused_item_for_test(p, ptr), Some(row));
                assert_eq!(room.mem[ptr + 19], 0);
                for slot in 0..4 {
                    assert_eq!(room.arcane_get(n, 15 + slot), 232);
                }
                // Up from the pad still reaches the five favorites using the existing keys.
                confirm(&mut room, p, 1);
                for _ in 0..2 {
                    if room.focused_item_for_test(p, ptr).is_some_and(|item| (60..64).contains(&item)) {
                        move_pad(&mut room, p, 0, false);
                    }
                }
                assert_eq!(room.focused_item_for_test(p, ptr), Some(53));
                let mut favorite_ids = std::collections::BTreeSet::new();
                for _ in 0..5 {
                    favorite_ids.insert(room.focused_item_for_test(p, ptr).unwrap());
                    move_pad(&mut room, p, 3, false);
                }
                assert_eq!(favorite_ids, (50..55).collect());
                confirm(&mut room, p, 1);
                assert_eq!(room.arcane_get(n, 13), 232);
                assert_eq!(room.focused_item_for_test(p, ptr), Some(row));

                move_pad(&mut room, p, 2, false);
                assert_eq!(room.focused_item_for_test(p, ptr), Some(10));
                for tier in 11..=15 {
                    move_pad(&mut room, p, 3, true);
                    assert_eq!(room.focused_item_for_test(p, ptr), Some(tier));
                    if tier < 14 {
                        move_pad(&mut room, p, 1, false);
                        assert_eq!(room.focused_item_for_test(p, ptr), Some(tier), "empty tier keeps its own tab");
                    }
                }
                // The last spread has three rows. Highlight skips its unknown middle page.
                move_pad(&mut room, p, 1, false);
                assert_eq!(room.focused_item_for_test(p, ptr), Some(20));
                move_pad(&mut room, p, 1, true);
                assert_eq!(room.focused_item_for_test(p, ptr), Some(22));
                assert_eq!((room.mem[ptr + 15], room.mem[ptr + 17]), (5, 2));
                assert_eq!(room.arcane_get(n, 132), 3);
            }
            draw(&mut room);
            crate::playtest::drawing::save_picture(dir.join(format!("left-{count}.bmp")).to_str().unwrap()).unwrap();
            for (p, panel) in panels.iter().enumerate() {
                confirm(&mut room, p, 1);
                assert_eq!(room.focused_item_for_test(p, panel.ptr()), Some(60));
                assert_eq!(room.mem[panel.ptr() + 19], 33);
            }
            draw(&mut room);
            crate::playtest::drawing::save_picture(dir.join(format!("right-{count}.bmp")).to_str().unwrap()).unwrap();
            for (p, hero) in heroes.iter().enumerate() {
                confirm(&mut room, p, 2);
                assert_eq!(room.focused_item_for_test(p, panels[p].ptr()), Some(22));
                assert_eq!(room.mem[panels[p].ptr() + 19], 0);
                confirm(&mut room, p, 2);
                assert_eq!(room.find_window(book_script, hero.number() as i32), NULL);
            }
        }
    }

    #[test]
    #[ignore = "native grimoire selection visual and physical controller"]
    fn book_armed_selection_visual_one_two_four() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("book-armed-r62");
        std::fs::create_dir_all(&dir).unwrap();
        for count in [1usize, 2, 4] {
            let mut room = TestRoom::new();
            let heroes: Vec<_> = (0..count).map(|p| room.spawn_player([p as f32 * 6., 0.], 1)).collect();
            for p in count..4 {
                room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, 65535);
            }
            for (p, &h) in heroes.iter().enumerate() {
                let n = h.number() as i32;
                room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, h.number());
                room.input.player_device_type[p] = PLAYER_DEVICE_JOYSTICK_1 + p as u8;
                room.input.player_device_controls_active[p] = 1;
                room.input.player_device_button[p][..5]
                    .copy_from_slice(&[[3, 2, 1, 4, 6], [2, 4, 3, 1, 6], [1, 3, 4, 2, 6], [7, 8, 9, 10, 6]][p]);
                room.mem[h.intelligence()] = 50;
                room.mem[h.mana_max()] = 50;
                room.mem[h.mana()] = 50;
                assert!(room.arcane_set(n, 2, 232));
                assert!(room.arcane_set(n, 2, 237));
                room.equip(h, 0, 369);
                assert!(room.arcane_set(n, 2, 355));
                assert!(room.arcane_set(n, 2, 357));
                assert!(room.arcane_set(n, 14, 237));
                assert!(room.arcane_set(n, 15, 237));
            }
            let inputs = dir.join(format!("input-{count}.txt"));
            let frames = dir.join(format!("frames-{count}.txt"));
            std::fs::write(&inputs, "seed 21\n999 end\n").unwrap();
            crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
            room.engine.play_game_active = true;
            assert!(room.display_setup((1280, 720), false));
            room.display_load_all_textures();
            crate::playtest::stop_recording_for_benchmark();
            room.split.is_wanted = true;
            room.split_update();
            room.input.mouse_is_elsewhere = true;
            let status_script = room.file("WSTATUS", SDF_FILE_IS_RUN);
            let book_script = room.file("WARC", SDF_FILE_IS_RUN);
            let mut panels = Vec::new();
            for (p, &h) in heroes.iter().enumerate() {
                let status = room.obj_spawn(WINDOW, 0., 0., p as f32, status_script, 65535);
                room.call_as(status, "WSTATUS.OPENPANELS", &[status as i32, h.ptr() as i32]);
                assert_eq!(room.call_as(status, "IGRIM.OPEN", &[h.ptr() as i32]), 1);
                panels.push(Window::from_ptr(room.find_window(book_script, h.number() as i32)).unwrap());
            }
            let draw = |room: &mut TestRoom| {
                gl::skip(false);
                room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[40, 40, 40]);
                room.display_clear_buffers();
                room.gl_load_matrix(WINDOW_CAMERA_MATRIX);
                display_zbuffer_off();
                display_texture_on();
                display_blend_trans();
                display_cull_on();
                room.windows_update();
            };
            let picture = |room: &mut TestRoom, suffix: &str| {
                draw(room);
                crate::playtest::drawing::save_picture(dir.join(format!("{count}-{suffix}.bmp")).to_str().unwrap())
                    .unwrap();
            };
            let press = |room: &mut TestRoom, p: usize, button: usize| {
                room.input.joystick_button_down[p][button] = true;
                room.input.joystick_button_pressed[p][button] = true;
                draw(room);
                room.input.joystick_button_down[p][button] = false;
                room.input.joystick_button_pressed[p][button] = false;
                draw(room);
            };
            draw(&mut room);
            draw(&mut room);
            for (p, panel) in panels.iter().enumerate() {
                press(&mut room, p, 21);
                assert_eq!(room.focused_item_for_test(p, panel.ptr()), Some(20));
                assert_eq!(room.mem[panel.ptr() + 19], 0, "focus alone doesn't arm a spell");
                assert_eq!(room.mem[panel.ptr() + 17], 0);
            }
            picture(&mut room, "focus-only");
            for (p, panel) in panels.iter().enumerate() {
                press(&mut room, p, 1);
                assert_eq!(room.mem[panel.ptr() + 19], 1, "confirm visually arms the learned page");
                assert_eq!(room.focused_item_for_test(p, panel.ptr()), Some(60));
                assert_eq!(room.arcane_get(heroes[p].number() as i32, 14), 237);
                assert_eq!(room.arcane_get(heroes[p].number() as i32, 15), 237);
            }
            picture(&mut room, "armed");
            for (p, panel) in panels.iter().enumerate() {
                press(&mut room, p, 1);
                assert_eq!(room.arcane_get(heroes[p].number() as i32, 15), 232);
                assert_eq!(room.mem[panel.ptr() + 19], 0);
                assert_eq!(room.focused_item_for_test(p, panel.ptr()), Some(20));
                press(&mut room, p, 1);
                press(&mut room, p, 2);
                assert_eq!(room.arcane_get(heroes[p].number() as i32, 15), 232);
                assert_eq!(room.focused_item_for_test(p, panel.ptr()), Some(20));
            }
            picture(&mut room, "assigned");
            for (p, panel) in panels.iter().enumerate() {
                press(&mut room, p, 21);
                assert!(room.focused_item_for_test(p, panel.ptr()).is_some_and(|id| (21..=25).contains(&id)));
                assert_eq!(room.mem[panel.ptr() + 19], 0, "highlight is not a pending choice");
                assert_eq!(room.mem[panel.ptr() + 17] as u16 + 20, room.focused_item_for_test(p, panel.ptr()).unwrap());
            }
            picture(&mut room, "changed");
            for (p, panel) in panels.iter().enumerate() {
                let ptr = panel.ptr();
                press(&mut room, p, 22);
                assert_eq!(room.focused_item_for_test(p, ptr), Some(10));
                for tab in 11..=15 {
                    press(&mut room, p, 23);
                    assert_eq!(room.focused_item_for_test(p, ptr), Some(tab));
                }
                press(&mut room, p, 21);
                assert_eq!(room.focused_item_for_test(p, ptr), Some(20));
                press(&mut room, p, 21);
                assert_eq!(room.focused_item_for_test(p, ptr), Some(22));
                assert_eq!(room.mem[ptr + 17], 2);
                assert_eq!(room.mem[ptr + 19], 0);
                press(&mut room, p, 1);
                assert_eq!(room.focused_item_for_test(p, ptr), Some(60));
                assert_eq!(room.mem[ptr + 19], 33);
            }
            picture(&mut room, "regional-sunseal-armed");
            // Inspect the existing translated regional page under the same real local view.
            // No test-only title or substituted spell data; the archive supplies its actual language.
            if count == 1 || count == 4 {
                for language in ["GERMAN", "FRENCH", "POLISH", "SPANISH"] {
                    room.engine.language_file[1] = room.file(language, SDF_FILE_IS_LAN);
                    room.set_language(1);
                    picture(&mut room, &format!("regional-{language}"));
                    assert_eq!(room.mem[panels[0].ptr() + 19], 33);
                    assert_eq!(room.focused_item_for_test(0, panels[0].ptr()), Some(60));
                }
                room.set_language(0);
            }

            for (p, hero) in heroes.iter().enumerate() {
                press(&mut room, p, 2);
                assert_eq!(room.focused_item_for_test(p, panels[p].ptr()), Some(22));
                press(&mut room, p, 2);
                assert_eq!(room.find_window(book_script, hero.number() as i32), NULL);
            }
        }
    }

    #[test]
    #[ignore = "native mouse and keyboard grimoire review without visible window"]
    fn book_hover_click_and_keyboard_confirm_cancel() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/book-mouse-keyboard");
        std::fs::create_dir_all(&dir).unwrap();
        let inputs = dir.join("input.txt");
        let frames = dir.join("frames.txt");
        std::fs::write(&inputs, "seed 21\n999 end\n").unwrap();
        crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
        let mut room = TestRoom::new();
        room.engine.play_game_active = true;
        assert!(room.display_setup((1280, 720), false));
        room.display_load_all_textures();
        crate::playtest::stop_recording_for_benchmark();
        let hero = room.spawn_player([0., 0.], 1);
        let n = hero.number() as i32;
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER, hero.number());
        for p in 1..4 {
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p * 2, 65535);
        }
        room.input.player_device_type[0] = PLAYER_DEVICE_KEYBOARD;
        room.input.player_device_controls_active[0] = 1;
        room.equip(hero, 0, 369);
        assert!(room.arcane_set(n, 2, 232));
        assert!(room.arcane_set(n, 2, 237));
        for slot in 15..19 {
            assert!(room.arcane_set(n, slot, 232));
        }
        let status = room.open_status(hero);
        room.call_as(status.ptr(), "WSTATUS.OPENPANELS", &[status.ptr() as i32, hero.ptr() as i32]);
        assert_eq!(room.call_as(status.ptr(), "IGRIM.OPEN", &[hero.ptr() as i32]), 1);
        let script = room.file("WARC", SDF_FILE_IS_RUN);
        let panel = Window::from_ptr(room.find_window(script, n)).unwrap();
        let draw = |room: &mut TestRoom| {
            gl::skip(false);
            room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[40, 40, 40]);
            room.display_clear_buffers();
            room.gl_load_matrix(WINDOW_CAMERA_MATRIX);
            display_zbuffer_off();
            display_texture_on();
            display_blend_trans();
            display_cull_on();
            room.windows_update();
        };
        draw(&mut room);
        draw(&mut room);
        // The responsive book can choose a different scale than the global menu.
        // Move the real mouse to the current native registered rectangle, then
        // verify the engine's hover ID before doing the physical click.
        let pointer = |room: &mut TestRoom, item: u16| {
            let [left, top, right, bottom] =
                room.widget_area_for_test(0, panel.ptr(), item).expect("actual native book hitbox");
            room.input.mouse_is_elsewhere = false;
            room.input.mouse_x = (left + right) * 0.5;
            room.input.mouse_y = (top + bottom) * 0.5;
            draw(room);
            room.input_update();
            draw(room);
            room.input_update();
            assert_eq!(room.input.mouse_last_object, panel.ptr());
            assert_eq!(room.input.mouse_last_item, item);
        };
        let click = |room: &mut TestRoom| {
            room.input.mouse_pressed[0] = true;
            room.input.mouse_down[0] = 1;
            draw(room);
            room.input_update();
            room.input.mouse_down[0] = 0;
            draw(room);
            room.input_update();
        };
        pointer(&mut room, 25);
        assert_eq!(room.input.mouse_last_object, panel.ptr());
        assert_eq!(room.input.mouse_last_item, 25);
        assert_eq!(room.mem[panel.ptr() + 17], 5, "hover shows the last learned row");
        assert_eq!(room.mem[panel.ptr() + 19], 0);
        crate::playtest::drawing::save_picture(dir.join("hover.bmp").to_str().unwrap()).unwrap();
        click(&mut room);
        assert_eq!(room.focused_item_for_test(0, panel.ptr()), Some(60));
        assert_eq!(room.mem[panel.ptr() + 19], 6);
        assert_eq!(room.arcane_get(n, 15), 232);
        pointer(&mut room, 80);
        click(&mut room);
        assert_eq!(room.mem[panel.ptr() + 19], 0);
        assert_eq!(room.focused_item_for_test(0, panel.ptr()), Some(25));
        for slot in 15..19 {
            assert_eq!(room.arcane_get(n, slot), 232);
        }
        room.input.mouse_is_elsewhere = true;
        let key = |room: &mut TestRoom, code: usize| {
            room.input.key_down[code] = true;
            room.input.key_pressed[code] = true;
            draw(room);
            room.input.key_down[code] = false;
            room.input.key_pressed[code] = false;
            draw(room);
        };
        key(&mut room, SCANCODE_RETURN);
        if room.mem[panel.ptr() + 19] == 0 {
            // The first key after mouse motion wakes the native keyboard focus.
            key(&mut room, SCANCODE_RETURN);
        }
        assert_eq!(room.focused_item_for_test(0, panel.ptr()), Some(60));
        key(&mut room, SCANCODE_RIGHT);
        key(&mut room, SCANCODE_DOWN);
        assert_eq!(room.focused_item_for_test(0, panel.ptr()), Some(63));
        key(&mut room, SCANCODE_RETURN);
        assert_eq!(room.arcane_get(n, 18), 237);
        assert_eq!(room.focused_item_for_test(0, panel.ptr()), Some(25));
        assert_eq!(room.mem[panel.ptr() + 19], 0);
        key(&mut room, SCANCODE_RETURN);
        key(&mut room, SCANCODE_ESCAPE);
        assert_eq!(room.focused_item_for_test(0, panel.ptr()), Some(25));
        assert_eq!(room.arcane_get(n, 15), 232);
        assert_eq!(room.arcane_get(n, 18), 237);
        assert_eq!(room.mem[panel.ptr() + 19], 0);
        crate::playtest::drawing::save_picture(dir.join("cancelled.bmp").to_str().unwrap()).unwrap();
    }

    #[test]
    fn new_wizards_only_start_with_three_distinct_tier_one_pages() {
        let mut room = TestRoom::new();
        let mut min = u8::MAX;
        let mut max = 0;
        for count in [1usize, 2, 4] {
            for p in 0..count {
                let h = room.spawn_player([p as f32 * 4., 0.], 1);
                let n = h.number() as i32;
                room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, h.number());
                let int = room.mem[h.intelligence()];
                min = min.min(int);
                max = max.max(int);
                assert!((15..=19).contains(&int));
                assert_eq!(room.arcane_get(n, 3), 3);
                let known: Vec<u16> =
                    (0..33).filter(|i| room.arcane_get(n, 100 + i) == 3).map(|i| item(i as u8)).collect();
                assert_eq!(known.len(), 3);
                assert!(known.iter().all(|&id| (232..=237).contains(&id)&&id!=236));assert!(!room.arcane_set(n,2,236));
                assert!(known.iter().any(|&id| id == 232 || id == 233));
                assert!(known.iter().any(|&id| (234..=237).contains(&id)));
                for i in 0..3 {
                    assert!((232..=237).contains(&room.arcane_get(n, 10 + i)));
                    assert!((232..=237).contains(&room.arcane_get(n, 15 + i)));
                }
            }
        }
        // Exercise the original random stat range with more new character spawns.
        for _ in 0..30 {
            let h = room.spawn_player([0., 0.], 1);
            let int = room.mem[h.intelligence()];
            min = min.min(int);
            max = max.max(int);
            assert_eq!(room.arcane_get(h.number() as i32, 3), 3);assert_eq!(room.arcane_get(h.number() as i32,104),0);
            for i in 6..33 {
                assert_eq!(room.arcane_get(h.number() as i32, 100 + i), 0);
            }
        }
        assert_eq!((min, max), (15, 19));
        let h = room.spawn_player([0., 0.], 1);
        let mut spell_rewards = 0;
        for _ in 0..256 {
            let reward = room.call_for(h, "RANDOM.TREASURE", &[1]);
            if (232..=255).contains(&reward) {
                assert!((232..=237).contains(&reward), "tier one chest cannot award a higher tier spell");
                spell_rewards += 1;
            }
            assert!((232..=237).contains(&room.call_for(h, "RANDOM.SPELLORB", &[1])));
        }
        assert!(spell_rewards > 0);
    }
    #[test]
    #[ignore = "native grimoire viewport capture, no visible window"]
    fn grimoire_r3_split_capture() {
        use crate::ui::focus::Action;
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("book-r3-split");
        std::fs::create_dir_all(&dir).unwrap();
        for count in [1usize, 2, 4] {
            let mut room = TestRoom::new();
            let mut heroes = Vec::new();
            for p in 0..count {
                heroes.push(room.spawn_player([p as f32 * 6.0, 0.], 1));
            }
            for (p, &h) in heroes.iter().enumerate() {
                room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, h.number());
                room.input.player_device_type[p] = PLAYER_DEVICE_JOYSTICK_1 + p as u8;
                room.input.player_device_controls_active[p] = 1;
                room.input.player_device_button[p][..5].copy_from_slice(&[3, 2, 1, 4, 6]);
                room.mem[h.intelligence()] = 50;
                room.mem[h.mana_max()] = 50;
                room.mem[h.mana()] = 50;
                room.equip(h, 0, 369);
                room.arcane_set(h.number() as i32, 2, 370);
            }
            let inputs = dir.join(format!("input-{count}.txt"));
            let frames = dir.join(format!("frames-{count}.txt"));
            std::fs::write(&inputs, "seed 17\n999 end\n").unwrap();
            crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
            room.engine.play_game_active = true;
            assert!(room.display_setup((1920, 1080), false));
            room.display_load_all_textures();
            crate::playtest::stop_recording_for_benchmark();
            room.split.is_wanted = true;
            room.split_update();
            assert_eq!(room.split.is_on(), count > 1);
            room.input.mouse_is_elsewhere = true;
            room.menu = Default::default();
            let script = room.file("WARC", SDF_FILE_IS_RUN);
            let mut panels = Vec::new();
            for (p, &h) in heroes.iter().enumerate() {
                let panel = Window::from_ptr(room.obj_spawn(WINDOW, 0., 0., p as f32, script, 65535)).unwrap();
                room.mem.set(panel.binding(), h.number());
                panels.push(panel);
            }
            let draw = |room: &mut TestRoom| {
                gl::skip(false);
                room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[40, 40, 40]);
                room.display_clear_buffers();
                room.gl_load_matrix(WINDOW_CAMERA_MATRIX);
                display_zbuffer_off();
                display_texture_on();
                display_blend_trans();
                display_cull_on();
                room.windows_update();
            };
            draw(&mut room);
            draw(&mut room);
            for (p, &panel) in panels.iter().enumerate() {
                assert!(room.action_at_widget_for_test(p, panel.ptr(), 14, Action::Confirm));
                room.fast_run_script(script, FAST_FUNCTION_REFRESH, panel.ptr());
                room.end_window_view();
            }
            draw(&mut room);
            for (p, &panel) in panels.iter().enumerate() {
                assert!(room.action_at_widget_for_test(p, panel.ptr(), 20, Action::Confirm));
                room.fast_run_script(script, FAST_FUNCTION_REFRESH, panel.ptr());
                room.end_window_view();
            }
            draw(&mut room);
            crate::playtest::drawing::save_picture(dir.join(format!("book-{count}.bmp")).to_str().unwrap()).unwrap();
            for (p, &panel) in panels.iter().enumerate() {
                assert!(room.action_at_widget_for_test(p, panel.ptr(), 60, Action::Confirm));
                room.fast_run_script(script, FAST_FUNCTION_REFRESH, panel.ptr());
                room.end_window_view();
                assert_eq!(room.arcane_get(heroes[p].number() as i32, 15), 370);
            }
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
                room.release(h, 1);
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
        room.arcane.0[n as usize].mage_mode = true;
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
            if super::super::arcane_target::targeted_spell(id as u16) {
                room.run(1);
                room.press(h, button as u8);
                room.release(h, button as u8);
            }
            room.run(90);
            assert_eq!(room.arcane_get(n, 100 + index as i32), 3);
        }
    }
    #[test]
    fn physical_staff_and_book_tap_hold_keep_the_other_actions() {
        let mut room = TestRoom::new();
        let h = room.spawn_player([0., 0.], 1);
        let n = h.number() as i32;
        room.input.player_device_type[0] = PLAYER_DEVICE_JOYSTICK_1;
        room.input.player_device_controls_active[0] = 1;
        room.input.player_device_button[0][..4].copy_from_slice(&[3, 2, 1, 4]);
        room.mem[h.intelligence()] = 60;
        room.mem[h.mana_max()] = 50;
        room.mem[h.mana()] = 50;
        let physical = [0, 1, 2, 3].map(|i| room.mem.item(h.weapon(i)));
        assert_eq!(physical[0], 365);
        assert_eq!(physical[1], 360);
        assert!(room.arcane_set(n, 2, 232));
        for i in 15..18 {
            assert!(room.arcane_set(n, i, 232));
        }
        // The mapped X book button launches only on release and costs exactly once.
        room.input.joystick_button_pressed[0][3] = true;
        room.input.joystick_button_down[0][3] = true;
        room.input_update();
        room.play(1);
        assert_eq!(room.mem[h.mana()], 50);
        room.input.joystick_button_pressed[0][3] = false;
        room.input.joystick_button_down[0][3] = false;
        room.input.joystick_button_unpressed[0][3] = true;
        room.input_update();
        room.play(1);
        assert_eq!(room.mem[h.mana()], 49);
        room.input.joystick_button_unpressed[0][3] = false;
        room.run(90);
        room.mem[h.action()] = ACTION_STAND;
        room.press(h, 1);
        assert_eq!(room.mem[h.action()], ACTION_STAND);
        room.release(h, 1);
        assert_eq!(room.mem[h.action()], 49);
        assert_eq!(room.mem[h.mana()], 49);
        room.run(90);
        room.mem[h.action()] = ACTION_STAND;
        room.press(h, 1);
        room.engine.main_game_frame += STAFF_GESTURE_TICKS - 1;
        room.arcane_controls(0, h);
        assert_eq!(room.arcane_get(n, 5), 0);
        room.engine.main_game_frame += 1;
        room.arcane_controls(0, h);
        assert_eq!(room.arcane_get(n, 5), 1);
        room.engine.main_game_frame += STAFF_GESTURE_TICKS;
        room.arcane_controls(0, h);
        assert_eq!(room.arcane_get(n, 5), 1);
        room.release(h, 1);
        assert_eq!(room.arcane_get(n, 5), 1);
        assert_eq!(room.mem[h.mana()], 49);
        room.mem[h.action()] = ACTION_STAND;
        room.press(h, 2);
        room.release(h, 2);
        assert_eq!(room.mem[h.mana()], 48);
        room.run(90);
        room.mem[h.action()] = ACTION_STAND;
        room.press(h, 1);
        room.engine.main_game_frame += STAFF_GESTURE_TICKS;
        room.arcane_controls(0, h);
        room.release(h, 1);
        assert_eq!(room.arcane_get(n, 5), 0);
        assert_eq!(room.mem[h.mana()], 48);
        room.mem[h.action()] = ACTION_STAND;
        room.press(h, 2); // ordinary Jump again, not the mage spell
        assert_eq!(room.mem[h.mana()], 48);
        assert_eq!([0, 1, 2, 3].map(|i| room.mem.item(h.weapon(i))), physical);
    }
    #[test]
    fn staff_hold_toggles_at_half_second_for_one_two_four() {
        for count in [1usize, 2, 4] {
            let mut room = TestRoom::new();
            let mut chars = Vec::new();
            for player in 0..count {
                let x = (player as f32 - (count - 1) as f32 / 2.) * 20.;
                chars.push(room.spawn_player([x, -8.], 1));
            }
            for (p, &h) in chars.iter().enumerate() {
                room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, h.number());
                room.input.player_device_type[p] = PLAYER_DEVICE_JOYSTICK_1 + p as u8;
                room.input.player_device_controls_active[p] = 1;
                room.input.player_device_button[p][..5].copy_from_slice(&[3, 2, 1, 4, 6]);
                room.mem[h.intelligence()] = 50;
                room.mem[h.mana_max()] = 50;
                room.mem[h.mana()] = 50;
            }
            let gear: Vec<_> = chars.iter().map(|h| [0, 1, 2, 3].map(|i| room.mem.item(h.weapon(i)))).collect();
            let frames = |room: &mut TestRoom, count| {
                for _ in 0..count {
                    room.character_local_player_control();
                    room.run(1);
                }
            };
            for mode in [1, 0] {
                for buttons in room.input.player_device_button_pressed.iter_mut().take(count) {
                    buttons[1] = true;
                }
                frames(&mut room, STAFF_GESTURE_TICKS);
                for &h in &chars {
                    assert_eq!(room.arcane_get(h.number() as i32, 5), 1 - mode, "not before 0.5s");
                }
                frames(&mut room, 1);
                for &h in &chars {
                    assert_eq!(room.arcane_get(h.number() as i32, 5), mode, "toggle while still held");
                }
                frames(&mut room, 45);
                for &h in &chars {
                    assert_eq!(room.arcane_get(h.number() as i32, 5), mode, "hold cannot toggle again");
                }
                for buttons in room.input.player_device_button_unpressed.iter_mut().take(count) {
                    buttons[1] = true;
                }
                frames(&mut room, 1);
                for (i, &h) in chars.iter().enumerate() {
                    assert_eq!(room.arcane_get(h.number() as i32, 5), mode);
                    assert_eq!(room.mem[h.action()], ACTION_STAND);
                    assert_eq!(room.mem[h.mana()], 50, "release cannot cast");
                    assert_eq!([0, 1, 2, 3].map(|n| room.mem.item(h.weapon(n))), gear[i]);
                }
            }
        }
    }
    #[test]
    fn book_wheel_assigns_four_spells_without_cast_and_isolates_players() {
        for count in [1u32, 2, 4] {
            let mut room = TestRoom::new();
            let mut heroes = Vec::new();
            for p in 0..count {
                heroes.push(room.spawn_player([p as f32 * 6., 0.], 1));
            }
            for (p, h) in heroes.iter().enumerate() {
                room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, h.number());
                room.input.player_device_type[p] = PLAYER_DEVICE_JOYSTICK_1 + p as u8;
                room.input.player_device_controls_active[p] = 1;
            }
            for (p, h) in heroes.iter().enumerate() {
                let n = h.number() as i32;
                let mana = room.mem[h.mana()];
                let physical = [0, 1, 2, 3].map(|i| room.mem.item(h.weapon(i)));
                for i in 0..4 {
                    assert!(room.arcane_set(n, 2, 232 + i));
                    assert!(room.arcane_set(n, 10 + i, 232 + i));
                }
                room.press(*h, 0);
                room.engine.main_game_frame += GESTURE_TICKS;
                room.arcane_controls(p, *h);
                assert_eq!(room.wheel_get(n, 0), 5);
                assert_eq!(room.arcane_get(n, 24), 1);
                for i in 1..4usize {
                    room.wheel_set(n, 1, i as i32 + 1);
                    room.input.player_device_button_pressed[p][i] = true;
                    room.arcane_bind(p, *h);
                    assert_eq!(room.arcane_get(n, 15 + i as i32), 232 + i as i32);
                }
                room.wheel_set(n, 1, 4);
                let old_book = room.arcane_get(n, 15);
                room.release(*h, 0);
                assert_eq!(room.arcane_get(n, 15), old_book);
                assert_eq!(room.wheel_get(n, 0), 0);
                room.press(*h, 0);
                room.engine.main_game_frame += GESTURE_TICKS;
                room.arcane_controls(p, *h);
                room.wheel_set(n, 1, 1);
                room.release(*h, 0);
                assert_eq!(room.arcane_get(n, 15), 232);
                room.press(*h, 0);
                room.engine.main_game_frame += GESTURE_TICKS;
                room.arcane_controls(p, *h);
                room.wheel_set(n, 1, 0);
                room.release(*h, 0);
                assert_eq!(room.arcane_get(n, 15), 232);
                assert_eq!(room.mem[h.mana()], mana);
                assert_eq!([0, 1, 2, 3].map(|i| room.mem.item(h.weapon(i))), physical);
            }
        }
    }
    #[test]
    fn book_targeted_page_needs_two_distinct_taps() {
        let mut room = TestRoom::new();
        let h = room.spawn_player([0., -8.], 1);
        let n = h.number() as i32;
        room.input.player_device_controls_active[0] = 1;
        room.mem[h.intelligence()] = 50;
        room.mem[h.mana_max()] = 50;
        room.mem[h.mana()] = 50;
        room.display.map_side_xy = [1., 0.];
        assert!(room.arcane_set(n, 2, 240));
        assert!(room.arcane_set(n, 15, 240));
        let frames = |room: &mut TestRoom, count| {
            for _ in 0..count {
                room.character_local_player_control();
                room.run(1);
            }
        };
        room.input.player_device_button_pressed[0][0] = true;
        frames(&mut room, 1);
        assert!(!room.arcane_target_active(h));
        room.input.player_device_button_unpressed[0][0] = true;
        frames(&mut room, 1);
        assert!(room.arcane_target_active(h));
        assert_eq!(room.mem[h.mana()], 50);
        let start = room.place(h);
        room.input.player_device_xy[0] = [0., 1.];
        frames(&mut room, 7);
        assert_eq!(room.place(h), start);
        room.input.player_device_xy[0] = [0., 0.];
        room.input.player_device_button_pressed[0][0] = true;
        frames(&mut room, 1);
        assert!(room.arcane_target_active(h));
        room.input.player_device_button_unpressed[0][0] = true;
        frames(&mut room, 1);
        assert!(!room.arcane_target_active(h));
        assert_eq!(room.mem[h.mana()], 49);
        assert_ne!(room.place(h), start);
        room.input.player_device_button_unpressed[0][0] = true;
        frames(&mut room, 1);
        assert_eq!(room.mem[h.mana()], 49);
    }

    #[test]
    fn book_wheel_uses_both_stick_and_dpad_and_center_cancels() {
        let mut room = TestRoom::new();
        let h = room.spawn_player([0., 0.], 1);
        let n = h.number() as i32;
        room.input.player_device_type[0] = PLAYER_DEVICE_JOYSTICK_1;
        room.input.player_device_controls_active[0] = 1;
        let assigned = room.arcane_get(n, 15);
        room.press(h, 0);
        room.engine.main_game_frame += GESTURE_TICKS;
        room.arcane_controls(0, h);
        assert_eq!(room.wheel_get(n, 0), 5);
        room.input.player_device_xy[0] = [0., -1.];
        assert!(room.wheel_update(0, h));
        assert_eq!(room.wheel_get(n, 1), 1);
        room.input.player_device_xy[0] = [0., 0.];
        room.input.joystick_button_down[0][23] = true;
        assert!(room.wheel_update(0, h));
        assert_eq!(room.wheel_get(n, 1), 2);
        room.input.joystick_button_down[0][23] = false;
        room.input.joystick_button_down[0][21] = true;
        assert!(room.wheel_update(0, h));
        assert_eq!(room.wheel_get(n, 1), 0);
        room.release(h, 0);
        assert_eq!(room.wheel_get(n, 0), 0);
        assert_eq!(room.arcane_get(n, 15), assigned);
    }

    #[test]
    #[ignore = "native offscreen inspection of the final HUD and book wheel"]
    fn wizard_final_modes_native_capture() {
        use crate::graphics::camera::Camera;
        let mut room = TestRoom::new();
        let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("wizard-final-native");
        std::fs::create_dir_all(&output).unwrap();
        let inputs = output.join("inputs.txt");
        let frames = output.join("frames.txt");
        std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
        crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
        room.engine.play_game_active = true;
        assert!(room.display_setup((1440, 900), false));
        room.display_load_all_textures();
        crate::playtest::stop_recording_for_benchmark();
        let h = room.spawn_player([0., 0.], 1);
        let n = h.number() as i32;
        room.mem.set_str(h.name().ptr(), "Aster");
        room.input.player_device_type[0] = PLAYER_DEVICE_JOYSTICK_1;
        room.input.player_device_controls_active[0] = 1;
        room.input.player_device_button[0][..5].copy_from_slice(&[3, 2, 1, 4, 6]);
        room.mem[h.intelligence()] = 50;
        room.mem[h.mana_max()] = 50;
        room.mem[h.mana()] = 50;
        let script = room.file("WSTATUS", SDF_FILE_IS_RUN);
        let width = room.system_get(crate::script::system::SYS_SCREENPARAMS, 0, 2) as f32;
        let status = room.obj_spawn(WINDOW, width * 0.5, 0., 0., script, 65535);
        room.run(10);
        let cam =
            Camera { turn: [8000, 3900], turn_add: [0; 2], distance: 14., wanted_distance: 16., target: [0., 0., 3.] };
        let picture = |room: &mut TestRoom, filename: &str| {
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
            crate::playtest::drawing::save_picture(output.join(filename).to_str().unwrap()).unwrap();
        };
        picture(&mut room, "01-normal-mode.bmp");
        room.press(h, 0);
        room.engine.main_game_frame += GESTURE_TICKS;
        room.arcane_controls(0, h);
        room.wheel_set(n, 1, 2);
        picture(&mut room, "02-book-wheel.bmp");
        room.release(h, 0);
        room.press(h, 1);
        room.engine.main_game_frame += STAFF_GESTURE_TICKS;
        room.arcane_controls(0, h);
        room.release(h, 1);
        assert_eq!(room.arcane_get(n, 5), 1);
        picture(&mut room, "03-mage-mode.bmp");
        room.call_as(status, "WSTATUS.OPENPANELS", &[status as i32, h.ptr() as i32]);
        room.arcane_controls(0, h);
        assert_eq!(room.arcane_get(n, 5), 0);
        picture(&mut room, "04-inventory.bmp");
        assert_eq!(room.call_as(status, "IGRIM.OPEN", &[h.ptr() as i32]), 1);
        picture(&mut room, "05-book.bmp");
    }
    #[test]
    #[ignore = "visual inspection, offscreen display"]
    fn mage_hud_cross_clean_normal_native_capture() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("mage-hud-cross");
        std::fs::create_dir_all(&dir).unwrap();
        for (count, split) in [(1usize, false), (2, false), (2, true), (4, false), (4, true)] {
            let mut room = TestRoom::new();
            let mut heroes = Vec::new();
            for p in 0..count {
                heroes.push(room.spawn_player([p as f32 * 10.0, 0.], 1));
            }
            for p in count..4 {
                room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, 65535);
            }
            for (p, &h) in heroes.iter().enumerate() {
                room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, h.number());
                room.mem.set_str(h.name().ptr(), &format!("Mage {}", p + 1));
                room.input.player_device_type[p] = PLAYER_DEVICE_JOYSTICK_1 + p as u8;
                room.input.player_device_controls_active[p] = 1;
                let keys = [[3, 2, 1, 4, 6], [2, 4, 3, 1, 6], [1, 3, 4, 2, 6], [7, 8, 9, 10, 6]][p];
                room.input.player_device_button[p][..5].copy_from_slice(&keys);
                room.mem[h.intelligence()] = 50;
                room.mem[h.mana_max()] = 50;
                room.mem[h.mana()] = 50;
                room.arcane_set(h.number() as i32, 2, 370);
                if p % 2 == 0 {
                    for k in 0..(1 + p) {
                        let pet = room.spawn("CSQUIRE", [p as f32 * 10.0, 5.0 + k as f32], TEAM_GOOD, 0);
                        room.mem.set(pet.owner(), h.number());
                        room.mem.set_str(pet.name().ptr(), &format!("Squire {}", k + 1));
                    }
                }
            }
            let inputs = dir.join(format!("input-{count}-{split}.txt"));
            let frames = dir.join(format!("frames-{count}-{split}.txt"));
            std::fs::write(&inputs, "seed 17\n999 end\n").unwrap();
            crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
            room.engine.play_game_active = true;
            assert!(room.display_setup((1280, 720), false));
            room.display_load_all_textures();
            crate::playtest::stop_recording_for_benchmark();
            room.split.is_wanted = split;
            room.split_update();
            assert_eq!(room.split.is_on(), split);
            room.input.mouse_is_elsewhere = true;
            let script = room.file("WSTATUS", SDF_FILE_IS_RUN);
            let width = room.system_get(crate::script::system::SYS_SCREENPARAMS, 0, 2) as f32;
            for p in 0..count {
                room.obj_spawn(WINDOW, width * (p as f32 + 0.5) / count as f32, 0., p as f32, script, 65535);
            }
            let draw = |room: &mut TestRoom, suffix: &str| {
                gl::skip(false);
                room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[40, 40, 40]);
                room.display_clear_buffers();
                room.gl_load_matrix(WINDOW_CAMERA_MATRIX);
                display_zbuffer_off();
                display_texture_on();
                display_blend_trans();
                display_cull_on();
                room.windows_update();
                crate::playtest::drawing::save_picture(
                    dir.join(format!("{count}-{split}-{suffix}.bmp")).to_str().unwrap(),
                )
                .unwrap();
            };
            room.run(10);
            draw(&mut room, "normal");
            for p in count..4 {
                room.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, 65535);
            }
            for (p, &h) in heroes.iter().enumerate() {
                room.press(h, 1);
                room.engine.main_game_frame += STAFF_GESTURE_TICKS;
                room.arcane_controls(p, h);
                assert_eq!(room.arcane_get(h.number() as i32, 5), 1);
                room.release(h, 1);
            }
            draw(&mut room, "mode");
        }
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
            room.release(h, 1);
            let attack = (room.mem[h.action()], room.mem.get(h.reload_right_timer()));
            assert_ne!(attack.0, ACTION_STAND);
            assert_eq!(attack, *first.get_or_insert(attack));
            room.run(90);
        }
    }
}

#[cfg(test)]
mod regional_page_tests {
    use super::*;
    #[test]
    fn regional_pages_are_tier_four_and_legacy_roundtrip_remains_valid() {
        let mut j = Journal::default();
        for p in 0..PAGE_COUNT {
            if p==4 {assert!(!j.write(2,p,0));continue;}
            assert_eq!(page(item(p)), Some(p));
            assert!(j.write(0, p, 0));
            assert!(!j.write(1, p, required_book(p) - 1));
            assert!(j.write(1, p, required_book(p)));
        }
        assert_eq!(j.seen.count_ones(), 32);
        assert_eq!(required_book(30), 4);
        assert_eq!(required_book(31), 4);
        assert_eq!(required_book(32), 4);
        assert!(j.write(10, 32, 0));
        assert!(j.write(18, 30, 0));
        assert_eq!(j.slots[0], 33);
        assert_eq!(j.slots[8], 31);
        assert!(j.legacy_encode().is_none());
        let restored = Journal::decode(j.encode());
        assert_eq!(restored.learned, j.learned);
        assert_eq!(restored.slots, j.slots);
        let mut original = Journal::default();
        original.write(2, 29, 0);
        original.write(15, 29, 0);
        let legacy = original.legacy_encode().unwrap();
        let converted = Journal::decode_legacy(legacy);
        assert_eq!(converted.learned, original.learned);
        assert_eq!(converted.slots, original.slots);
        assert_eq!(converted.status(30, 4), 0);
        assert_eq!(available_pages(3).count_ones(), 17);
        assert_eq!(available_pages(4).count_ones(), 26);
        assert_eq!(available_pages(5).count_ones(), 32);
    }

    #[test]
    fn regional_learn_cast_and_slots_survive_multiplayer_remaps() {
        use crate::world::test_room::TestRoom;
        for count in [1usize, 2, 4] {
            let mut room = TestRoom::new();
            let heroes: Vec<_> = (0..count).map(|i| room.spawn_player([i as f32 * 20., 0.], 1)).collect();
            for (i, &h) in heroes.iter().enumerate() {
                room.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, h.number());
                room.input.player_device_type[i] = PLAYER_DEVICE_JOYSTICK_1 + i as u8;
                room.input.player_device_controls_active[i] = 1;
                room.input.player_device_button[i][..5].copy_from_slice(&[3, 2, 1, 4, 6]);
                room.mem[h.intelligence()] = 50;
                room.mem[h.mana_max()] = 50;
                room.mem[h.mana()] = 50;
                let n = h.number() as i32;
                let id = 355 + i as i32 % 3;
                // New item is collected as knowledge, not occupying inventory.
                room.mem.set_item(h.item(4), id as u16);
                room.arcane_tick(h);
                assert_eq!(room.mem.item(h.item(4)), 0);
                assert_eq!(room.arcane_get(n, 130 + id - 355), 1);
                assert!(!room.arcane_set(n, 1, id));
                room.equip(h, 0, 368);
                room.equip(h, 1, 363);
                assert_eq!(room.arcane_get(n, 130 + id - 355), 2);
                assert!(room.arcane_set(n, 1, id));
                assert!(room.arcane_set(n, 18, id));
                assert_eq!(room.arcane_get(n, 18), id);
                room.arcane.0[h.number() as usize].mage_mode = true;
                assert_eq!(room.mem.item(h.weapon(0)), 368);
                assert_eq!(room.mem.item(h.weapon(1)), 363);
                room.arcane_action_input(h, 3);
                let cost = if id == 357 { 3 } else { 2 };
                assert_eq!(room.mem[h.mana()], 50 - cost);
                room.arcane_action_input(h, 3 | 8);
                assert_eq!(room.mem[h.mana()], 50 - cost);
                assert!(!room.arcane_target_active(h));
                assert_eq!(room.mem.item(h.weapon(0)), 368);
                assert_eq!(room.mem.item(h.weapon(1)), 363);
            }
        }
    }

    #[test]
    #[ignore = "requires isolated QA home and synthetic save fixtures"]
    fn legacy_arc1_arc2_coop_ammo_and_desert_state_survive_repeated_loads() {
        use crate::world::map::MAP_ROOM_FLAG_DESERT_REWARD;
        use crate::world::test_room::TestRoom;
        let qa = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/qa-home").canonicalize().unwrap();
        for key in ["HOME", "USERPROFILE"] {
            assert_eq!(std::path::PathBuf::from(std::env::var_os(key).unwrap()).canonicalize().unwrap(), qa);
        }
        let mut room = TestRoom::new();
        room.call("MAPGEN.SETUP", &[]);
        let wizard = room.spawn_player([0., 0.], 1);
        let gnome = room.spawn_player([2., 0.], 3);
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER, wizard.number());
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2, gnome.number());
        room.input.player_device_type[1] = PLAYER_DEVICE_JOYSTICK_1;
        let n = wizard.number() as i32;
        let gn = gnome.ptr() as i32;
        // Synthesize a legacy physical-orb and old separate sniper/ammo-box save.
        room.arcane = Default::default();
        for ch in [wizard, gnome] {
            for i in 0..4 {
                room.mem.set_item(ch.weapon(i), 0);
            }
            for i in 0..16 {
                room.mem.set_item(ch.item(i), 0);
            }
        }
        room.mem.set_item(wizard.weapon(0), 232);
        room.mem.set_item(wizard.item(0), 237);
        room.mem.set_item(gnome.item(0), crate::world::ammo::item_for(10));
        room.mem.set_item(gnome.item(1), crate::world::ammo::item_for(7));
        room.mem[gnome.shots(0)] = 17;
        assert_eq!(room.ammo_get(gn, 0), 34);
        let path = |slot| qa.join(".soulfu").join(format!("SAVE{slot}.DAT"));
        room.save_game(923);
        let mut legacy = std::fs::read(path(923)).unwrap();
        assert!(legacy.ends_with(b"AMMOSIEG\0"));
        legacy.truncate(legacy.len() - 9);
        std::fs::write(path(923), legacy).unwrap();
        room.load_game(923);
        assert_eq!(room.arcane_get(n, 100), 3);
        assert_eq!(room.arcane_get(n, 105), 3);
        assert_eq!(room.arcane_get(n, 15), 232);
        assert_eq!(room.arcane_get(n, 10), 232);
        assert_eq!(room.arcane_get(n, 11), 237);
        assert_eq!(room.ammo_get(gn, 0), 34);
        assert_eq!(room.mem[gnome.shots(0)], 0);
        assert!(!room.desert_oasis_restored());
        assert!(room.arcane_set(n, 2, 375));
        assert!(room.arcane_set(n, 18, 375));
        assert!(room.arcane_set(n, 14, 375));
        let arc1 = room.arcane.0[n as usize].encode();
        room.save_game(924);
        let raw1 = std::fs::read(path(924)).unwrap();
        let tail1 = raw1.len() - 5 - 4 - MAX_CHARACTER as usize * 18;
        assert_eq!(&raw1[tail1 - 4..tail1 + 4], b"AMMOARC1");
        for _ in 0..3 {
            room.arcane = Default::default();
            room.mem.set_item(gnome.item(0), 0);
            room.map_clear();
            room.load_game(924);
            assert_eq!(room.arcane.0[n as usize].encode(), arc1);
            assert_eq!(room.ammo_get(gn, 0), 34);
            assert_eq!(room.mem[gnome.shots(0)], 0);
            assert!(!room.desert_oasis_restored());
            room.save_game(924);
        }
        // Regional journal uses ARC2, and shrine restoration lives in map flags, not extension order.
        assert!(room.arcane_set(n, 2, 357));
        assert!(room.arcane_set(n, 15, 357));
        assert!(room.arcane_set(n, 10, 357));
        let arc2 = room.arcane.0[n as usize].encode();
        let shrine = room.file("DESSHRN0", SDF_FILE_IS_SRF);
        let r =
            (0..room.map.num_map_room as i32).find(|&r| room.map_get(r, MAP_ROOM_SRF) == Some(shrine as i32)).unwrap();
        room.mem[MAP_ROOM_DATA + r as u32 * 40 + 13] |= MAP_ROOM_FLAG_DESERT_REWARD;
        assert!(room.desert_oasis_restored());
        assert!(room.ammo_set(gn, 0, 9));
        room.save_game(925);
        let raw2 = std::fs::read(path(925)).unwrap();
        let tail2 = raw2.len() - 5 - 4 - MAX_CHARACTER as usize * 26;
        assert_eq!(&raw2[tail2 - 4..tail2 + 4], b"AMMOARC2");
        for _ in 0..3 {
            room.arcane = Default::default();
            room.mem.set_item(gnome.item(0), 0);
            room.map_clear();
            room.load_game(925);
            assert_eq!(room.arcane.0[n as usize].encode(), arc2);
            assert_eq!(room.arcane_get(n, 132), 3);
            assert_eq!(room.arcane_get(n, 15), 357);
            assert_eq!(room.arcane_get(n, 18), 375);
            assert_eq!(room.ammo_get(gn, 0), 43);
            assert_eq!(room.mem[gnome.shots(0)], 0);
            assert!(room.desert_oasis_restored());
            room.save_game(925);
        }
        // SIEG follows ARC2 in canonical writing, and is preserved by the ordered-tag reader.
        let mut future = raw2;
        let siege = future.len() - 5;
        future[siege + 4] = 1;
        std::fs::write(path(926), future).unwrap();
        room.arcane = Default::default();
        room.map_clear();
        room.load_game(926);
        assert_eq!(room.arcane.0[n as usize].encode(), arc2);
        assert_eq!(room.ammo_get(gn, 0), 43);
        assert!(room.desert_oasis_restored());
        assert_eq!(room.map.dwarf_siege.stage(), 1);
    }

    #[test]
    #[ignore = "requires isolated QA home"]
    fn actual_arc1_and_arc2_save_files_migrate_without_losing_actions() {
        use crate::world::test_room::TestRoom;
        let qa = std::env::var_os("HOME").unwrap();
        assert!(std::path::Path::new(&qa).ends_with("target/qa-home"));
        assert_eq!(Some(qa.clone()), std::env::var_os("USERPROFILE"));
        let mut room = TestRoom::new();
        let h = room.spawn_player([0., 0.], 1);
        let n = h.number() as i32;
        room.arcane_set(n, 2, 375);
        room.arcane_set(n, 18, 375);
        let old = room.arcane.0[n as usize].encode();
        room.save_game(921);
        room.arcane_set(n, 3, 0);
        room.load_game(921);
        assert_eq!(old, room.arcane.0[n as usize].encode());
        assert_eq!(room.arcane_get(n, 132), 0);
        room.arcane_set(n, 2, 357);
        room.arcane_set(n, 15, 357);
        let current = room.arcane.0[n as usize].encode();
        room.save_game(922);
        room.arcane_set(n, 3, 0);
        room.load_game(922);
        assert_eq!(current, room.arcane.0[n as usize].encode());
        assert_eq!(room.arcane_get(n, 132), 3);
        assert_eq!(room.arcane_get(n, 15), 357);
        assert_eq!(room.arcane_get(n, 18), 375);
    }
}

#[cfg(test)]
#[path = "tower_tests.rs"]
mod tower_tests;

#[cfg(test)]
#[test]
fn arcane_field_eligibility_uses_actor_role_not_arbitrary_hp_threshold() {
    use crate::world::test_room::TestRoom;
    let mut r=TestRoom::new();
    let squire=r.spawn("CSQUIRE",[0.,0.],TEAM_MONSTER,0);
    r.mem[squire.hits_max()]=100;
    r.mem[squire.hits()]=100;
    assert!(r.arcane_field_eligible(squire),"ordinary squire retains pull susceptibility at 100 HP");
    let boss=r.spawn("CSOVJAG",[10.,0.],TEAM_MONSTER,0);
    r.mem[boss.hits_max()]=52;
    r.mem[boss.hits()]=52;
    r.mem[boss.script_flags()]=0; // exact boss identity remains a second safeguard
    assert!(!r.arcane_field_eligible(boss));
    r.mem[squire.script_flags()]=2;
    assert!(!r.arcane_field_eligible(squire),"native explicit knockout immunity remains respected");
}
