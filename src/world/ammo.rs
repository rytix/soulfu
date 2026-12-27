// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Shared ammunition for the Gonne and Sniper. Quantities are item types, so old saves and the
//! inventory's existing high bytes, icons and transactions keep working without a new save layout.
use crate::base::field::Field;
use crate::base::mem::Mem;
use crate::prelude::*;
use crate::world::item_slot::ItemSlot;

const GNOME: u8 = 3;
const LIMIT: u16 = 50;
const OLD_FIRST: u16 = 20;
const OLD_LAST: u16 = 29;
const LARGE_FIRST: u16 = 312;
const LARGE_LAST: u16 = 351;

pub fn quantity(item: u16) -> u16 {
    match item {
        OLD_FIRST..=OLD_LAST => OLD_LAST + 1 - item,
        LARGE_FIRST..=LARGE_LAST => LARGE_FIRST + LIMIT - item,
        _ => 0,
    }
}

pub fn item_for(amount: u16) -> u16 {
    match amount {
        1..=10 => OLD_LAST + 1 - amount,
        11..=LIMIT => LARGE_FIRST + LIMIT - amount,
        _ => 0,
    }
}

fn carried(ch: Character, size: u32) -> impl Iterator<Item = Field<ItemSlot>> {
    (0..size).map(move |slot| ch.item(slot))
}

fn usable(ch: Character, size: u32) -> impl Iterator<Item = Field<ItemSlot>> {
    carried(ch, size).chain((0..4).map(move |slot| ch.weapon(slot)))
}

// The old Sniper counter is only a migration reserve. If there was no room in the old backpack,
// the remaining rounds can still be used and will be packed when room becomes available.
fn reserve(mem: &Mem, ch: Character, size: u32) -> u16 {
    if size == 16 && mem[ch.class()] == GNOME {
        mem[ch.shots(0)] as u16
    } else {
        0
    }
}

fn count(mem: &Mem, ch: Character, size: u32) -> u16 {
    reserve(mem, ch, size) + usable(ch, 16).map(|slot| quantity(mem.item(slot))).sum::<u16>()
}

fn capacity(mem: &Mem, ch: Character, size: u32) -> u16 {
    carried(ch, size)
        .map(|slot| {
            let item = mem.item(slot);
            let qty = quantity(item);
            if item == 0 || qty > 0 {
                LIMIT - qty
            } else {
                0
            }
        })
        .sum()
}

// The caller can only transfer the entire stack, or none of it. A rejected drop remains on the floor.
fn add(mem: &mut Mem, ch: Character, size: u32, amount: u16) -> bool {
    if amount == 0 || amount > capacity(mem, ch, size) {
        return false;
    }
    let mut left = amount;
    for empty in [false, true] {
        for slot in carried(ch, size) {
            let item = mem.item(slot);
            let qty = quantity(item);
            if (empty && item == 0) || (!empty && qty > 0 && qty < LIMIT) {
                let moved = left.min(LIMIT - qty);
                mem.set_item(slot, item_for(qty + moved));
                left -= moved;
                if left == 0 {
                    return true;
                }
            }
        }
    }
    unreachable!("capacity was checked before adding ammunition");
}

/// Consolidates old boxes in their existing slots and packs old Sniper rounds when possible.
/// Unrelated items and equipped items stay where they are.
pub fn migrate(mem: &mut Mem, ch: Character) {
    for first in 0..16 {
        let mut qty = quantity(mem.item(ch.item(first)));
        if qty == 0 || qty >= LIMIT {
            continue;
        }
        for next in first + 1..16 {
            let slot = ch.item(next);
            let old = quantity(mem.item(slot));
            let moved = old.min(LIMIT - qty);
            if moved > 0 {
                mem.set_item(slot, item_for(old - moved));
                qty += moved;
                mem.set_item(ch.item(first), item_for(qty));
                if qty == LIMIT {
                    break;
                }
            }
        }
    }
    pack_reserve(mem, ch, 16);
}

fn pack_reserve(mem: &mut Mem, ch: Character, size: u32) {
    let legacy = reserve(mem, ch, size);
    let moved = legacy.min(capacity(mem, ch, size));
    if moved > 0 && add(mem, ch, size, moved) {
        mem[ch.shots(0)] = (legacy - moved) as u8;
    }
}

fn take(mem: &mut Mem, ch: Character, size: u32) -> bool {
    let legacy = reserve(mem, ch, size);
    if legacy > 0 {
        mem[ch.shots(0)] = (legacy - 1) as u8;
        return true;
    }
    for slot in usable(ch, 16) {
        let qty = quantity(mem.item(slot));
        if qty > 0 {
            mem.set_item(slot, item_for(qty - 1));
            return true;
        }
    }
    false
}

// ---- what the scripts ask for

impl Game {
    fn ammo_character(&self, address: i32) -> Option<(Character, u32)> {
        let at = u32::try_from(address).ok()?;
        let offset = at.checked_sub(MAIN_CHARACTER_DATA)?;
        let size = CHARACTER_SIZE as u32;
        if offset % size != 0 || offset / size >= MAX_CHARACTER as u32 {
            return None;
        }
        let ch = Character::nth(offset / size);
        let slots = if self.is_local_player(ch.number() as i32) { 16 } else { 6 };
        Some((ch, slots))
    }

    pub fn ammo_get(&self, address: i32, operation: i32) -> i32 {
        if operation == 3 {
            return u16::try_from(address).map_or(0, |item| quantity(item) as i32);
        }
        if operation == 4 {
            return u16::try_from(address).map_or(0, |qty| item_for(qty) as i32);
        }
        let Some((ch, size)) = self.ammo_character(address) else {
            return 0;
        };
        match operation {
            0 => count(&self.mem, ch, size) as i32,
            1 => {
                if self.mem[ch.class()] == GNOME {
                    capacity(&self.mem, ch, size) as i32
                } else {
                    0
                }
            }
            2 => {
                let legacy = reserve(&self.mem, ch, size);
                if legacy > 0 {
                    return legacy as i32;
                }
                usable(ch, 16).map(|slot| quantity(self.mem.item(slot))).find(|qty| *qty > 0).unwrap_or(0) as i32
            }
            _ => 0,
        }
    }

    pub fn ammo_set(&mut self, address: i32, operation: i32, value: i32) -> bool {
        let Some((ch, size)) = self.ammo_character(address) else {
            return false;
        };
        // Apprentices can still fire a Gonne they already carry, but cannot receive new stacks.
        if self.mem[ch.class()] != GNOME && !(operation == 1 && self.character_family(ch.number()) == b"CSQUIRE\0") {
            return false;
        }
        match operation {
            0 => {
                let Ok(amount) = u16::try_from(value) else {
                    return false;
                };
                // Don't consume the incoming stack if it cannot all fit.
                if !add(&mut self.mem, ch, size, amount) {
                    return false;
                }
                pack_reserve(&mut self.mem, ch, size);
                true
            }
            1 => take(&mut self.mem, ch, size),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_quantities_have_unique_compatible_item_ids() {
        for qty in 1..=LIMIT {
            assert_eq!(quantity(item_for(qty)), qty);
        }
        assert_eq!(item_for(10), OLD_FIRST);
        assert_eq!(item_for(1), OLD_LAST);
        assert_eq!(item_for(50), LARGE_FIRST);
        assert_eq!(item_for(51), 0);
        assert_eq!(quantity(LARGE_LAST + 1), 0);
    }

    #[test]
    fn adding_fills_existing_stack_and_never_loses_overflow() {
        let mut mem = Mem::default();
        let ch = Character::nth(2);
        mem.set_item(ch.item(3), item_for(49));
        assert!(add(&mut mem, ch, 16, 10));
        assert_eq!(mem.item(ch.item(3)), item_for(50));
        assert_eq!(mem.item(ch.item(0)), item_for(9));
        assert_eq!(count(&mem, ch, 16), 59);
        for i in 0..16 {
            if i != 0 && i != 3 {
                mem.set_item(ch.item(i), 7);
            }
        }
        assert!(!add(&mut mem, ch, 16, 42));
        assert_eq!(count(&mem, ch, 16), 59);
        assert!(add(&mut mem, ch, 16, 41));
        assert_eq!(count(&mem, ch, 16), 100);
        assert!(!add(&mut mem, ch, 16, 1));
        assert!(take(&mut mem, ch, 16));
        assert_eq!(count(&mem, ch, 16), 99);
    }

    #[test]
    fn old_cartridges_and_boxes_migrate_without_losing_items() {
        let mut mem = Mem::default();
        let ch = Character::nth(4);
        mem[ch.class()] = GNOME;
        mem[ch.shots(0)] = 12;
        for i in [2, 3, 4] {
            mem.set_item(ch.item(i), item_for(10));
        }
        mem.set_item(ch.item(1), 7);
        migrate(&mut mem, ch);
        assert_eq!(mem.item(ch.item(2)), item_for(42));
        assert_eq!(mem.item(ch.item(1)), 7);
        assert_eq!(mem[ch.shots(0)], 0);
        assert_eq!(count(&mem, ch, 16), 42);
        for i in 0..16 {
            mem.set_item(ch.item(i), 7);
        }
        mem[ch.shots(0)] = 12;
        migrate(&mut mem, ch);
        assert_eq!(count(&mem, ch, 16), 12);
        assert!(take(&mut mem, ch, 16));
        assert_eq!(count(&mem, ch, 16), 11);
        mem.set_item(ch.item(8), 0);
        assert!(add(&mut mem, ch, 16, 10));
        pack_reserve(&mut mem, ch, 16);
        assert_eq!(mem.item(ch.item(8)), item_for(21));
        assert_eq!(mem[ch.shots(0)], 0);
    }
}
