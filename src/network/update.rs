// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What a computer tells the others about one of its characters.

use super::packet::{PacketReader, PacketWriter};

const SIZE: usize = 11;
const EQUIPMENT_SIZE: usize = 8;

/// In the byte of the action
const HAS_EQUIPMENT: u8 = 128;
/// In the byte of the team
const IS_POISONED: u8 = 32;
const IS_PETRIFIED: u8 = 16;
const IS_FAINT: u8 = 8;
const DEFLECTS: u8 = 4;
const HAS_HASTE: u8 = 2;
const HAS_OTHER_ENCHANTMENT: u8 = 1;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CharacterUpdate {
    /// Its number in the computer that it comes from
    pub number: u8,
    /// Number of its script in NETLIST.DAT
    pub script: u8,
    /// 4 for each foot, from 0 to 1023.  The middle of the room is at 512.
    pub x: u16,
    pub y: u16,
    /// How high it is above the floor, 1 for 2 feet, from 0 to 15
    pub z: u8,
    /// Which way it looks
    pub facing: u8,
    pub action: u8,
    /// From 0 to 3
    pub team: u8,
    pub is_poisoned: bool,
    pub is_petrified: bool,
    /// It can hardly be seen
    pub is_faint: bool,
    pub deflects: bool,
    pub has_haste: bool,
    pub has_other_enchantment: bool,
    pub left_weapon: u8,
    pub right_weapon: u8,
    pub colors: u8,
    /// Only for those that need it, like the players, and for riders
    pub equipment: Option<Equipment>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Equipment {
    pub colors: u8,
    pub specials: [u8; 2],
    pub helmet: u8,
    pub body_armor: u8,
    pub leg_armor: u8,
    pub class: u8,
    /// Number of the character that it rides on, in the computer that it comes from
    pub mount: Option<u8>,
}

impl CharacterUpdate {
    pub fn write(&self, packet: &mut PacketWriter) {
        packet.add(self.number);
        packet.add(self.script);
        packet.add(((self.x >> 8) as u8 & 3) << 6 | ((self.y >> 8) as u8 & 3) << 4 | self.z & 15);
        packet.add(self.x as u8);
        packet.add(self.y as u8);
        packet.add(self.facing);
        packet.add(self.action | if self.equipment.is_some() { HAS_EQUIPMENT } else { 0 });
        let flags = [
            (self.is_poisoned, IS_POISONED),
            (self.is_petrified, IS_PETRIFIED),
            (self.is_faint, IS_FAINT),
            (self.deflects, DEFLECTS),
            (self.has_haste, HAS_HASTE),
            (self.has_other_enchantment, HAS_OTHER_ENCHANTMENT),
        ];
        packet.add(flags.into_iter().filter(|(is_on, _)| *is_on).fold(self.team << 6, |byte, (_, flag)| byte | flag));
        packet.add(self.left_weapon);
        packet.add(self.right_weapon);
        packet.add(self.colors);
        if let Some(equipment) = &self.equipment {
            packet.add(equipment.colors);
            equipment.specials.into_iter().for_each(|special| packet.add(special));
            packet.add(equipment.helmet);
            packet.add(equipment.body_armor);
            packet.add(equipment.leg_armor);
            packet.add(equipment.class);
            // Nobody rides on itself, so that's the way to tell that there's no mount
            packet.add(equipment.mount.unwrap_or(self.number));
        }
    }

    /// Returns None if the packet ends before.
    pub fn read(packet: &mut PacketReader) -> Option<Self> {
        if packet.left() < SIZE {
            return None;
        }
        let (number, script, high) = (packet.read(), packet.read(), packet.read());
        let x = (high as u16 >> 6) << 8 | packet.read() as u16;
        let y = (high as u16 >> 4 & 3) << 8 | packet.read() as u16;
        let (facing, action, team) = (packet.read(), packet.read(), packet.read());
        let mut update = CharacterUpdate {
            number,
            script,
            x,
            y,
            z: high & 15,
            facing,
            action: action & !HAS_EQUIPMENT,
            team: team >> 6,
            is_poisoned: team & IS_POISONED != 0,
            is_petrified: team & IS_PETRIFIED != 0,
            is_faint: team & IS_FAINT != 0,
            deflects: team & DEFLECTS != 0,
            has_haste: team & HAS_HASTE != 0,
            has_other_enchantment: team & HAS_OTHER_ENCHANTMENT != 0,
            left_weapon: packet.read(),
            right_weapon: packet.read(),
            colors: packet.read(),
            equipment: None,
        };
        if action & HAS_EQUIPMENT != 0 && packet.left() >= EQUIPMENT_SIZE {
            update.equipment = Some(Equipment {
                colors: packet.read(),
                specials: [packet.read(), packet.read()],
                helmet: packet.read(),
                body_armor: packet.read(),
                leg_armor: packet.read(),
                class: packet.read(),
                mount: Some(packet.read()).filter(|mount| *mount != number),
            });
        }
        Some(update)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::packet::ROOM_UPDATE;

    fn player() -> CharacterUpdate {
        CharacterUpdate {
            number: 5,
            script: 34,
            x: 1023,
            y: 258,
            z: 9,
            facing: 200,
            action: 47,
            team: 3,
            is_petrified: true,
            has_haste: true,
            left_weapon: 11,
            right_weapon: 12,
            colors: 13,
            equipment: Some(Equipment {
                colors: 14,
                specials: [15, 16],
                helmet: 17,
                body_armor: 18,
                leg_armor: 19,
                class: 20,
                mount: Some(6),
            }),
            ..Default::default()
        }
    }

    /// Without the table the data can be read.
    fn written(updates: &[CharacterUpdate]) -> Vec<u8> {
        let mut packet = PacketWriter::new(ROOM_UPDATE);
        updates.iter().for_each(|update| update.write(&mut packet));
        packet.finish(0, &[])
    }

    fn read(bytes: &[u8]) -> Vec<CharacterUpdate> {
        let mut packet = PacketReader::new(bytes, &[]).unwrap();
        std::iter::from_fn(|| CharacterUpdate::read(&mut packet)).collect()
    }

    #[test]
    fn characters_take_11_or_19_bytes() {
        let bytes = written(&[player()]);
        let expected = [5, 34, 3 << 6 | 1 << 4 | 9, 255, 2, 200, 128 | 47, 3 << 6 | 16 | 2, 11, 12, 13];
        assert_eq!(bytes[3..14], expected);
        assert_eq!(bytes[14..], [14, 15, 16, 17, 18, 19, 20, 6]);

        let barrel = CharacterUpdate { equipment: None, ..player() };
        assert_eq!(written(&[barrel]).len(), 3 + 11);
    }

    #[test]
    fn what_is_written_can_be_read() {
        let mut updates = vec![player(), CharacterUpdate::default()];
        updates.push(CharacterUpdate { equipment: None, ..player() });
        let on_foot = Equipment { mount: None, ..Default::default() };
        updates.push(CharacterUpdate { equipment: Some(on_foot), ..player() });
        let flags = |i: u8| CharacterUpdate {
            is_poisoned: i & 1 != 0,
            is_petrified: i & 2 != 0,
            is_faint: i & 4 != 0,
            deflects: i & 8 != 0,
            has_haste: i & 16 != 0,
            has_other_enchantment: i & 32 != 0,
            team: i >> 6,
            ..player()
        };
        updates.extend((0..=255).map(flags));
        assert_eq!(read(&written(&updates)), updates);
    }

    #[test]
    fn packets_may_end_too_early() {
        let bytes = written(&[player()]);
        let short = |size: usize| {
            let mut bytes = bytes[..3 + size].to_vec();
            bytes[2] = bytes[3..].iter().fold(0, |sum, byte| sum.wrapping_add(*byte));
            read(&bytes)
        };
        assert_eq!(short(10), []);
        // The weapons are there, but not all of the equipment
        assert_eq!(short(18)[0], CharacterUpdate { equipment: None, ..player() });
        assert_eq!(short(19), [player()]);
    }
}
