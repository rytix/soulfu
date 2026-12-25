// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Where characters, windows and particles keep the numbers of their items.
//!
//! Those were single bytes, so there couldn't be more than 256 items.  That byte is still where it
//! was, because the scripts and the saved games know its place, and now it's the low one.  The high
//! one is in a part of the same record that nothing else uses.  Whatever copies a record takes both.

use crate::base::field::Field;
use crate::base::mem::Mem;
use crate::prelude::*;

/// What the record has at the place of an item.  It isn't a `u8`, so that nobody reads only one half
/// by mistake: use [`Mem::item`] and [`Mem::set_item`].
pub type ItemSlot = [u8; 1];

/// The high bytes of characters and windows start here...
const HIGH_BYTES: u32 = 616;
/// ...in the same order as the low ones: from the first item to the leg armor...
const CARRIED: std::ops::RangeInclusive<u32> = 224..=248;
/// ...which has two bytes with colors in it...
const COLORS: std::ops::RangeInclusive<u32> = 240..=241;
/// ...then those that a shop has, which are in the window.
const IN_SHOP: std::ops::Range<u32> = 140..146;
/// Particles have only one item, in one of these two places.  Its high byte is always here.
const IN_PARTICLE: std::ops::RangeInclusive<u32> = 74..=75;
const PARTICLE_HIGH_BYTE: u32 = 85;

/// Where the high byte of the item at this address is.  There's none if no item can be there.
fn high_byte(low: Ptr) -> Option<Ptr> {
    let find = |start: Ptr, size: i32, count: u32| {
        let (offset, size) = (low.checked_sub(start)?, size as u32);
        (offset < size * count).then_some((low - offset % size, offset % size))
    };
    if let Some((record, at)) = find(MAIN_PARTICLE_DATA, PARTICLE_SIZE, MAX_PARTICLE as u32) {
        return IN_PARTICLE.contains(&at).then_some(record + PARTICLE_HIGH_BYTE);
    }
    let window = find(MAIN_WINDOW_DATA, WINDOW_SIZE, MAX_WINDOW);
    let (record, at) = window.or_else(|| find(MAIN_CHARACTER_DATA, CHARACTER_SIZE, MAX_CHARACTER as u32))?;
    let number = if CARRIED.contains(&at) && !COLORS.contains(&at) {
        at - CARRIED.start()
    } else if window.is_some() && IN_SHOP.contains(&at) {
        CARRIED.end() + 1 - CARRIED.start() + at - IN_SHOP.start
    } else {
        return None;
    };
    Some(record + HIGH_BYTES + number)
}

/// Whether an item can be at this address.
pub fn is_item_slot(at: Ptr) -> bool {
    high_byte(at).is_some()
}

impl Mem {
    /// The number of the item in a slot, 0 for none.
    pub fn item(&self, slot: Field<ItemSlot>) -> u16 {
        high_byte(slot.ptr()).map_or(0, |high| u16::from_le_bytes([self[slot.ptr()], self[high]]))
    }

    pub fn set_item(&mut self, slot: Field<ItemSlot>, item_type: u16) {
        if let Some(high) = high_byte(slot.ptr()) {
            [self[slot.ptr()], self[high]] = item_type.to_le_bytes();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All of the places where characters, windows and particles have items.
    fn all_slots(number: u32) -> Vec<Field<ItemSlot>> {
        let (ch, win) = (Character::nth(number), Window::nth(number));
        let mut slots: Vec<_> = (0..16).map(|i| ch.item(i)).collect();
        slots.extend((0..4).flat_map(|i| [ch.weapon(i), win.weapon(i)]));
        slots.extend([ch.helmet(), ch.body_armor(), ch.leg_armor(), win.helmet(), win.body_armor(), win.leg_armor()]);
        slots.extend((0..6).map(|i| win.shop_item(i)));
        slots.push(Particle::nth(number * 2).item());
        slots.push(Particle::nth(number * 2 + 1).spell());
        slots
    }

    #[test]
    fn slots_dont_share_any_byte() {
        let mut mem = Mem::default();
        let slots: Vec<_> = (3..5).flat_map(all_slots).collect();
        for (i, slot) in slots.iter().enumerate() {
            mem.set_item(*slot, 0x0f00 - i as u16 * 37);
        }
        for (i, slot) in slots.iter().enumerate() {
            assert_eq!(mem.item(*slot), 0x0f00 - i as u16 * 37, "slot {i}");
        }
    }

    #[test]
    fn small_numbers_are_where_they_always_were() {
        let mut mem = Mem::default();
        let ch = Character::nth(9);
        mem.set_item(ch.weapon(1), 200);
        assert_eq!(mem[ch.ptr() + 243], 200);
        mem.set_item(ch.weapon(1), 300);
        mem.set_item(ch.weapon(1), 0);
        let data = mem.slice(ch.ptr(), CHARACTER_SIZE as u32);
        assert!(data.iter().all(|byte| *byte == 0), "nothing is left of the other item");
    }

    #[test]
    fn other_places_have_no_items() {
        let ch = Character::nth(0).ptr();
        for at in [ch + 31, ch + 144, ch + 223, ch + 240, ch + 241, ch + 249, ch + 616, NULL, STATICS_END] {
            assert!(!is_item_slot(at), "{at}");
        }
        assert!(!is_item_slot(Particle::nth(0).ptr() + 224));
        assert!(!is_item_slot(Window::nth(0).ptr() + 146));
        let mut mem = Mem::default();
        mem.set_item(Field::new(ch + 240), 300);
        assert_eq!((mem[ch + 240], mem.item(Field::new(ch + 240))), (0, 0));
    }
}
