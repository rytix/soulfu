// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What the computers send to each other.
//!
//! | Byte | What it is                                      |
//! |------|-------------------------------------------------|
//! | 0    | [`CHAT`] or [`ROOM_UPDATE`]                     |
//! | 1    | a random number, that the data is hidden with   |
//! | 2    | the sum of the data, to tell if it arrived well |
//! | 3    | the data...                                     |

/// Somebody says something: the class, the name and the text.
pub const CHAT: u8 = 0;
/// The characters that the sender has in a room.  The original also had names for kinds that it never sent:
/// 1 to tell that it's still there, 3 to ask for a game, and 4 to accept that.
pub const ROOM_UPDATE: u8 = 2;

const HEADER_SIZE: usize = 3;
const MAX_TEXT: usize = 250;

/// A packet to send.
pub struct PacketWriter {
    bytes: Vec<u8>,
}

impl PacketWriter {
    pub fn new(kind: u8) -> Self {
        PacketWriter { bytes: vec![kind, 0, 0] }
    }

    pub fn add(&mut self, number: u8) {
        self.bytes.push(number);
    }

    pub fn add_short(&mut self, number: u16) {
        self.bytes.extend(number.to_be_bytes());
    }

    pub fn add_text(&mut self, text: &[u8]) {
        self.bytes.extend(text);
        self.bytes.push(0);
    }

    /// Hides the data with a random number and the table of RANDOM.DAT.
    pub fn finish(mut self, seed: u8, table: &[u8]) -> Vec<u8> {
        self.bytes[1] = seed;
        self.bytes[2] = sum(&self.bytes[HEADER_SIZE..]);
        for (i, byte) in self.bytes.iter_mut().enumerate().skip(HEADER_SIZE) {
            *byte = byte.wrapping_add(key(seed, i, table));
        }
        self.bytes
    }
}

/// A packet that somebody sent.
pub struct PacketReader {
    pub kind: u8,
    data: Vec<u8>,
    at: usize,
}

impl PacketReader {
    /// Returns None if it didn't arrive well.
    pub fn new(packet: &[u8], table: &[u8]) -> Option<Self> {
        let [kind, seed, expected_sum, data @ ..] = packet else { return None };
        let show = |(i, byte): (usize, &u8)| byte.wrapping_sub(key(*seed, i + HEADER_SIZE, table));
        let data: Vec<u8> = data.iter().enumerate().map(show).collect();
        (sum(&data) == *expected_sum).then_some(PacketReader { kind: *kind, data, at: 0 })
    }

    /// How many bytes weren't read yet.
    pub fn left(&self) -> usize {
        self.data.len().saturating_sub(self.at)
    }

    /// Returns 0 after the end.
    pub fn read(&mut self) -> u8 {
        let number = self.data.get(self.at).copied().unwrap_or(0);
        self.at += 1;
        number
    }

    pub fn read_short(&mut self) -> u16 {
        u16::from_be_bytes([self.read(), self.read()])
    }

    pub fn read_text(&mut self) -> &[u8] {
        let rest = self.data.get(self.at..).unwrap_or_default();
        let text = rest.split(|letter| *letter == 0).next().unwrap_or_default();
        self.at += text.len() + 1;
        &text[..text.len().min(MAX_TEXT)]
    }
}

fn sum(data: &[u8]) -> u8 {
    data.iter().fold(0, |sum, byte| sum.wrapping_add(*byte))
}

/// The size of the table is a power of 2.
fn key(seed: u8, position: usize, table: &[u8]) -> u8 {
    let entry = (seed as usize + 2173).wrapping_sub(position) & table.len().wrapping_sub(1);
    table.get(entry).copied().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> Vec<u8> {
        (0..=255_u8).map(|i| i.wrapping_mul(167).wrapping_add(13)).collect()
    }

    #[test]
    fn what_is_written_can_be_read() {
        let mut packet = PacketWriter::new(CHAT);
        packet.add(200);
        packet.add_text(b"Aaron");
        packet.add_text(b"");
        packet.add_short(0xABCD);
        packet.add_text(&[b'x'; 300]);
        packet.add(7);
        let bytes = packet.finish(99, &table());
        assert_eq!(bytes[..2], [CHAT, 99]);
        assert!(!bytes.windows(5).any(|window| window == b"Aaron"));

        let mut packet = PacketReader::new(&bytes, &table()).unwrap();
        assert_eq!((packet.kind, packet.read()), (CHAT, 200));
        assert_eq!(packet.read_text(), b"Aaron");
        assert_eq!(packet.read_text(), b"");
        assert_eq!(packet.read_short(), 0xABCD);
        assert_eq!(packet.read_text(), [b'x'; MAX_TEXT]);
        assert_eq!((packet.left(), packet.read(), packet.left()), (1, 7, 0));
        // There's nothing after the end
        assert_eq!((packet.read(), packet.read_short(), packet.left()), (0, 0, 0));
        assert_eq!(packet.read_text(), b"");
    }

    #[test]
    fn packets_with_mistakes_are_ignored() {
        let mut packet = PacketWriter::new(ROOM_UPDATE);
        packet.add_short(12);
        let bytes = packet.finish(3, &table());
        assert!(PacketReader::new(&bytes, &table()).is_some());
        for i in 1..bytes.len() {
            let mut bytes = bytes.clone();
            bytes[i] ^= 4;
            assert!(PacketReader::new(&bytes, &table()).is_none(), "{i}");
        }
        assert!(PacketReader::new(&bytes[..2], &table()).is_none());
        assert!(PacketReader::new(&[], &table()).is_none());
    }

    #[test]
    fn the_original_would_read_it() {
        // Entry (seed + 2173 - position) of the table is added to each byte
        let table = table();
        let mut packet = PacketWriter::new(ROOM_UPDATE);
        packet.add(10);
        packet.add(250);
        let bytes = packet.finish(5, &table);
        let hidden =
            [10_u8.wrapping_add(table[(5 + 2173 - 3) % 256]), 250_u8.wrapping_add(table[(5 + 2173 - 4) % 256])];
        assert_eq!(bytes, [ROOM_UPDATE, 5, 4, hidden[0], hidden[1]]);
        // It also works without the table
        assert_eq!(PacketWriter::new(CHAT).finish(5, &[]), [CHAT, 5, 0]);
    }
}
