// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What the game knows about each type of item.  `datadir/ITEMREG.SRC` fills it.

use crate::prelude::*;

/// Item types go from 0, which is no item, to 4095.  `ITEM_LAST` in `DEFINE.TXT` has to be the last one.
pub const MAX_ITEM_TYPE: usize = 4096;
/// The scripts know the ones before this by their numbers, such as "from 136 to 231 it's a weapon".
const FIRST_NEW_TYPE: u16 = 256;

#[derive(Clone, Default)]
pub struct ItemType {
    /// The script file (.RUN), NULL if there's no such item
    pub script: Ptr,
    /// The image files (.RGB)
    pub icon: Ptr,
    pub overlay: Ptr,
    /// What it costs in a shop
    pub price: i16,
    pub flags: u16,
    /// What a character needs to use it
    pub strength: u8,
    pub dexterity: u8,
    pub intelligence: u8,
    pub mana: u8,
    /// The number displayed over top the item's icon
    pub ammo: u8,
    /// Only for new types: the old one that it behaves like, or 0.  See [`ItemTypes::family`].
    family: u16,
}

pub struct ItemTypes {
    types: Vec<ItemType>,
}

impl Default for ItemTypes {
    fn default() -> Self {
        Self { types: vec![ItemType::default(); MAX_ITEM_TYPE] }
    }
}

impl ItemTypes {
    /// Forgets everything about all of them.
    pub fn clear(&mut self) {
        self.types.fill(ItemType::default());
    }

    pub fn get(&self, item_type: i32) -> Option<&ItemType> {
        self.types.get(usize::try_from(item_type).ok()?)
    }

    pub fn get_mut(&mut self, item_type: i32) -> Option<&mut ItemType> {
        self.types.get_mut(usize::try_from(item_type).ok()?)
    }

    /// The script of an item type, or NULL.
    pub fn script(&self, item_type: u16) -> Ptr {
        self.get(item_type as i32).map_or(NULL, |item| item.script)
    }

    /// The number of an item type that somebody can have.  New ones need a script, so that a wrong number
    /// doesn't make an item that isn't there.
    pub fn check(&self, item_type: i32) -> Option<u16> {
        let is_known = item_type < FIRST_NEW_TYPE as i32 || self.get(item_type)?.script != NULL;
        self.get(item_type).filter(|_| is_known).map(|_| item_type as u16)
    }

    /// The old item type that this one behaves like, for the scripts that compare the numbers.  Old ones
    /// are like themselves.  0 if it isn't like any of them.
    pub fn family(&self, item_type: i32) -> u16 {
        match self.get(item_type) {
            Some(_) if item_type < FIRST_NEW_TYPE as i32 => item_type as u16,
            Some(item) => item.family,
            None => 0,
        }
    }

    /// Makes some new types, one after another, behave like the old ones that start with `family`.
    /// Returns false if that isn't possible.
    pub fn join_family(&mut self, first: i32, count: i32, family: i32) -> bool {
        let new_types = FIRST_NEW_TYPE as i32..MAX_ITEM_TYPE as i32;
        let is_possible = (1..=8).contains(&count)
            && new_types.contains(&first)
            && new_types.contains(&(first + count - 1))
            && (1..=FIRST_NEW_TYPE as i32 - count).contains(&family)
            // The variants have to be at the same places
            && (first ^ family) & variant_bits(family) == 0;
        if is_possible {
            for i in 0..count {
                self.types[(first + i) as usize].family = (family + i) as u16;
            }
        }
        is_possible
    }

    /// The same weapon or armor in another variant, such as made of fire, or 0 for the plain one.  If
    /// there isn't one, it stays what it is.
    pub fn variant(&self, item_type: i32, variant: i32) -> u16 {
        if self.get(item_type).is_none() {
            return 0;
        }
        let family = self.family(item_type) as i32;
        let bits = variant_bits(family);
        if bits == 0 || !(0..=bits).contains(&variant) {
            return item_type as u16;
        }
        let wanted = item_type & !bits | variant;
        let exists = item_type < FIRST_NEW_TYPE as i32
            || self.check(wanted).is_some() && self.family(wanted) as i32 == family & !bits | variant;
        (if exists { wanted } else { item_type }) as u16
    }
}

/// Which bits of the number of an old item type tell its variant.
fn variant_bits(family: i32) -> i32 {
    match family {
        136..=231 => 7, // Weapons
        48..=123 => 3,  // Shields, bows and armor
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHIELD: i32 = 48;
    const SWORD: i32 = 160;

    fn with_scripts(numbers: impl IntoIterator<Item = i32>) -> ItemTypes {
        let mut types = ItemTypes::default();
        for number in numbers {
            types.get_mut(number).unwrap().script = 1000;
        }
        types
    }

    #[test]
    fn scripts_know_the_last_item() {
        let defines = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/datadir/DEFINE.TXT")).unwrap();
        let text = String::from_utf8_lossy(&defines);
        let line = text.lines().find(|line| line.starts_with("#define ITEM_LAST ")).unwrap();
        assert_eq!(line.split_whitespace().nth(2).unwrap().parse(), Ok(MAX_ITEM_TYPE - 1));
    }

    #[test]
    fn only_items_that_exist_are_accepted() {
        let types = with_scripts([257, 4095]);
        for number in [0, 1, 255, 257, 4095] {
            assert_eq!(types.check(number), Some(number as u16));
        }
        // They used to become items 0, 1 and 255
        for number in [256, 258, 511, 4096, 65536, 65793, -1, i32::MIN, i32::MAX] {
            assert_eq!(types.check(number), None, "{number}");
        }
        assert_eq!((types.script(4095), types.script(4096), types.script(65535)), (1000, NULL, NULL));
    }

    #[test]
    fn families_are_for_new_items() {
        let mut types = with_scripts(264..272);
        assert!((0..256).all(|number| types.family(number) == number as u16));
        assert_eq!(types.family(264), 0);
        assert!(types.join_family(264, 8, SWORD));
        assert_eq!((types.family(264), types.family(271), types.family(272)), (160, 167, 0));
        for (first, count, family) in [
            (255, 1, 1),
            (264, 0, 1),
            (264, 9, 1),
            (4095, 2, 1),
            (4096, 1, 1),
            (300, 1, 0),
            (300, 1, 256),
            (265, 1, SWORD),
        ] {
            assert!(!types.join_family(first, count, family), "{first} {count} {family}");
        }
        types.clear();
        assert_eq!((types.family(264), types.script(264)), (0, NULL));
    }

    #[test]
    fn old_variants_are_what_the_scripts_did() {
        let types = ItemTypes::default();
        for number in 0..256 {
            let bits = if (136..232).contains(&number) { 7 } else { 3 * (48..124).contains(&number) as i32 };
            for variant in 0..=bits {
                assert_eq!(types.variant(number, variant) as i32, (number & !bits) | variant);
            }
            assert_eq!(types.variant(number, 8) as i32, number);
        }
    }

    #[test]
    fn new_items_only_become_what_exists() {
        let mut types = with_scripts([264, 266, 300, 512, 513]);
        assert!(types.join_family(264, 8, SWORD));
        assert!(types.join_family(512, 1, SHIELD));
        assert_eq!((types.variant(264, 2), types.variant(266, 0)), (266, 264));
        assert_eq!(types.variant(264, 3), 264, "it has no script");
        assert_eq!(types.variant(512, 1), 512, "513 is something else");
        assert_eq!(types.variant(300, 1), 300, "it has no family");
        assert_eq!(types.variant(4096, 0), 0);
    }
}
