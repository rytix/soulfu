// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

//! Explicit, bounded byte representation of the R2 offline protocol.
//! No socket, encryption, authentication, compression or allocation on decode.
use super::{Compatibility, Input, Intent, Player, FramePlayer, Session, Snapshot,
    PROTOCOL, PLAYERS, ACTION_MASK, LIMIT};

const MAGIC: [u8; 4] = *b"SFK1";
const INPUT_TAG: u8 = 1;
const SNAPSHOT_TAG: u8 = 2;
const HEADER_LEN: usize = 4 + 1 + 2 + 32;
const SESSION_LEN: usize = 8 + 1 + 8;
pub const INPUT_LEN: usize = HEADER_LEN + SESSION_LEN + 8 + 3;
const SNAPSHOT_BASE: usize = HEADER_LEN + 8 + SESSION_LEN + 8 + PLAYERS;
const PLAYER_PAYLOAD: usize = 8 + 4 + 4 + 1 + 2 + 2 + 8;
pub const MAX_MESSAGE_LEN: usize = SNAPSHOT_BASE + PLAYERS * PLAYER_PAYLOAD;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Message { Input(Input), Snapshot(Snapshot) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WireError {
    TooLong, Truncated, TrailingBytes, BadMagic, BadTag, BadVersion, BadValue,
}

struct Reader<'a> { bytes: &'a [u8], at: usize }
impl<'a> Reader<'a> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], WireError> {
        let end = self.at.checked_add(N).ok_or(WireError::Truncated)?;
        let chunk = self.bytes.get(self.at..end).ok_or(WireError::Truncated)?;
        let result: [u8; N] = chunk.try_into().map_err(|_| WireError::Truncated)?;
        self.at = end;
        Ok(result)
    }
    fn byte(&mut self) -> Result<u8, WireError> { Ok(self.take::<1>()?[0]) }
    fn u16(&mut self) -> Result<u16, WireError> { Ok(u16::from_le_bytes(self.take()?)) }
    fn u64(&mut self) -> Result<u64, WireError> { Ok(u64::from_le_bytes(self.take()?)) }
    fn i32(&mut self) -> Result<i32, WireError> { Ok(i32::from_le_bytes(self.take()?)) }
    fn session(&mut self) -> Result<Session, WireError> {
        let s = Session { server_epoch: self.u64()?, slot: usize::from(self.byte()?), generation: self.u64()? };
        validate_session(s)?;
        Ok(s)
    }
}

fn validate_session(s: Session) -> Result<(), WireError> {
    if s.slot >= PLAYERS || s.generation == 0 { return Err(WireError::BadValue); }
    Ok(())
}

fn validate_input(input: Input) -> Result<(), WireError> {
    if input.compatibility.protocol != PROTOCOL { return Err(WireError::BadVersion); }
    validate_session(input.session)?;
    if input.sequence == 0 || !input.intent.valid() { return Err(WireError::BadValue); }
    Ok(())
}

fn validate_frame(f: FramePlayer) -> Result<(), WireError> {
    if f.generation == 0 || f.player.equipment > 4095
        || f.player.held_actions & !ACTION_MASK != 0
        || f.player.position.iter().any(|p| !(-LIMIT..=LIMIT).contains(p)) {
        return Err(WireError::BadValue);
    }
    Ok(())
}

fn validate_snapshot(s: Snapshot) -> Result<(), WireError> {
    if s.compatibility.protocol != PROTOCOL { return Err(WireError::BadVersion); }
    validate_session(s.recipient)?;
    if s.server_epoch != s.recipient.server_epoch { return Err(WireError::BadValue); }
    if s.players[s.recipient.slot].map(|p| p.generation) != Some(s.recipient.generation) {
        return Err(WireError::BadValue);
    }
    for p in s.players.into_iter().flatten() { validate_frame(p)?; }
    Ok(())
}

fn write_session(out: &mut Vec<u8>, s: Session) {
    out.extend_from_slice(&s.server_epoch.to_le_bytes());
    out.push(s.slot as u8); // validated before writing.
    out.extend_from_slice(&s.generation.to_le_bytes());
}

pub fn encode(message: Message) -> Result<Vec<u8>, WireError> {
    let (tag, compatibility) = match message {
        Message::Input(i) => { validate_input(i)?; (INPUT_TAG, i.compatibility) }
        Message::Snapshot(s) => { validate_snapshot(s)?; (SNAPSHOT_TAG, s.compatibility) }
    };
    let mut out = Vec::with_capacity(MAX_MESSAGE_LEN);
    out.extend_from_slice(&MAGIC);
    out.push(tag);
    out.extend_from_slice(&compatibility.protocol.to_le_bytes());
    out.extend_from_slice(&compatibility.content_hash);
    match message {
        Message::Input(i) => {
            write_session(&mut out, i.session);
            out.extend_from_slice(&i.sequence.to_le_bytes());
            out.extend_from_slice(&[i.intent.x as u8, i.intent.y as u8, i.intent.held_actions]);
        }
        Message::Snapshot(s) => {
            out.extend_from_slice(&s.server_epoch.to_le_bytes());
            write_session(&mut out, s.recipient);
            out.extend_from_slice(&s.tick.to_le_bytes());
            for p in s.players {
                match p {
                    None => out.push(0),
                    Some(f) => {
                        out.push(1);
                        out.extend_from_slice(&f.generation.to_le_bytes());
                        out.extend_from_slice(&f.player.position[0].to_le_bytes());
                        out.extend_from_slice(&f.player.position[1].to_le_bytes());
                        out.push(f.player.held_actions);
                        out.extend_from_slice(&f.player.health.to_le_bytes());
                        out.extend_from_slice(&f.player.equipment.to_le_bytes());
                        out.extend_from_slice(&f.acknowledged_sequence.to_le_bytes());
                    }
                }
            }
        }
    }
    Ok(out)
}

pub fn decode(bytes: &[u8]) -> Result<Message, WireError> {
    if bytes.len() > MAX_MESSAGE_LEN { return Err(WireError::TooLong); }
    let mut r = Reader { bytes, at: 0 };
    if r.take::<4>()? != MAGIC { return Err(WireError::BadMagic); }
    let tag = r.byte()?;
    if tag != INPUT_TAG && tag != SNAPSHOT_TAG { return Err(WireError::BadTag); }
    let protocol = r.u16()?;
    if protocol != PROTOCOL { return Err(WireError::BadVersion); }
    let compatibility = Compatibility { protocol, content_hash: r.take()? };
    let message = match tag {
        INPUT_TAG => {
            if bytes.len() > INPUT_LEN { return Err(WireError::TrailingBytes); }
            let input = Input {
                compatibility,
                session: r.session()?,
                sequence: r.u64()?,
                intent: Intent {
                    x: r.byte()? as i8, y: r.byte()? as i8, held_actions: r.byte()?,
                },
            };
            validate_input(input)?;
            Message::Input(input)
        }
        SNAPSHOT_TAG => {
            let server_epoch = r.u64()?;
            let recipient = r.session()?;
            let tick = r.u64()?;
            let mut players = [None; PLAYERS];
            for p in &mut players {
                match r.byte()? {
                    0 => (),
                    1 => {
                        let f = FramePlayer {
                            generation: r.u64()?,
                            player: Player {
                                position: [r.i32()?, r.i32()?],
                                held_actions: r.byte()?,
                                health: r.u16()?,
                                equipment: r.u16()?,
                            },
                            acknowledged_sequence: r.u64()?,
                        };
                        validate_frame(f)?;
                        *p = Some(f);
                    }
                    _ => return Err(WireError::BadValue),
                }
            }
            let snapshot = Snapshot { compatibility, server_epoch, recipient, tick, players };
            validate_snapshot(snapshot)?;
            Message::Snapshot(snapshot)
        }
        _ => return Err(WireError::BadTag),
    };
    if r.at != bytes.len() { return Err(WireError::TrailingBytes); }
    Ok(message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::{Client, Host, Reject};
    const VERSION: Compatibility = Compatibility { protocol: PROTOCOL, content_hash: [0xa5; 32] };

    fn sample() -> (Input, Snapshot) {
        let mut h = Host::new(VERSION.content_hash, 0x1122334455667788);
        let a = h.join(VERSION).unwrap();
        let b = h.join(VERSION).unwrap();
        let mut ca = Client::new(VERSION, a);
        let i = ca.input(Intent { x:-1, y:1, held_actions:8 }).unwrap();
        h.receive(a, i).unwrap();
        h.set_equipment(b, 4095).unwrap();
        h.step().unwrap();
        (i, h.snapshot(a).unwrap())
    }

    #[test]
    fn explicit_exact_lengths_roundtrip_and_full_item_id() {
        let (i,s) = sample();
        let one = encode(Message::Input(i)).unwrap();
        let all = encode(Message::Snapshot(s)).unwrap();
        assert_eq!(INPUT_LEN, 67);
        assert_eq!(MAX_MESSAGE_LEN, 132);
        assert_eq!(one.len(), INPUT_LEN);
        assert_eq!(all.len(), MAX_MESSAGE_LEN);
        assert_eq!(&one[..7], b"SFK1\x01\x01\x00");
        assert_eq!(&one[HEADER_LEN..HEADER_LEN+8], &0x1122334455667788u64.to_le_bytes());
        assert_eq!(decode(&one), Ok(Message::Input(i)));
        assert_eq!(decode(&all), Ok(Message::Snapshot(s)));
        assert_eq!(s.players[1].unwrap().player.equipment, 4095);
        let mut only = s;
        only.players[1] = None;
        assert_eq!(encode(Message::Snapshot(only)).unwrap().len(), SNAPSHOT_BASE + PLAYER_PAYLOAD);
    }

    #[test]
    fn every_truncated_prefix_and_trailing_byte_rejected() {
        let (i,s) = sample();
        for original in [encode(Message::Input(i)).unwrap(), encode(Message::Snapshot(s)).unwrap()] {
            for length in 0..original.len() { assert!(decode(&original[..length]).is_err(), "prefix {length}"); }
            let mut extra = original.clone();
            extra.push(0);
            assert!(decode(&extra).is_err());
        }
        assert_eq!(decode(&vec![0; MAX_MESSAGE_LEN+1]), Err(WireError::TooLong));
        assert_eq!(decode(&vec![0; 65536]), Err(WireError::TooLong));
    }

    #[test]
    fn rejects_illegal_fields_and_unknown_tags() {
        let (i,s) = sample();
        let original = encode(Message::Input(i)).unwrap();
        for (offset, value, expected) in [
            (0, 0, WireError::BadMagic), (4, 99, WireError::BadTag),
            (5, 99, WireError::BadVersion), (HEADER_LEN+8, 8, WireError::BadValue),
            (INPUT_LEN-3, 127, WireError::BadValue), (INPUT_LEN-1, 0x80, WireError::BadValue),
        ] {
            let mut corrupt = original.clone(); corrupt[offset] = value;
            assert_eq!(decode(&corrupt), Err(expected));
        }
        let mut no_generation = original;
        no_generation[HEADER_LEN+9..HEADER_LEN+17].fill(0);
        assert_eq!(decode(&no_generation), Err(WireError::BadValue));
        let mut bad_snapshot = s;
        bad_snapshot.players[0] = None;
        assert_eq!(encode(Message::Snapshot(bad_snapshot)), Err(WireError::BadValue));
        bad_snapshot = s;
        bad_snapshot.players[1].as_mut().unwrap().player.equipment = 4096;
        assert_eq!(encode(Message::Snapshot(bad_snapshot)), Err(WireError::BadValue));
        let mut corrupt_snapshot = encode(Message::Snapshot(s)).unwrap();
        let first_present = HEADER_LEN+8+SESSION_LEN+8;
        corrupt_snapshot[first_present] = 7;
        assert_eq!(decode(&corrupt_snapshot), Err(WireError::BadValue));
    }

    #[test]
    fn deterministic_mutation_corpus_is_bounded_and_canonical_when_valid() {
        let (i,s) = sample();
        let mut count = 0;
        let mut check = |bytes: &[u8]| {
            // Accepted mutations can be valid alternate messages. Require canonical
            // roundtrip, not rejection of every possible bit flip.
            if let Ok(m) = decode(bytes) { assert_eq!(encode(m).unwrap(), bytes); }
            count += 1;
        };
        for base in [encode(Message::Input(i)).unwrap(), encode(Message::Snapshot(s)).unwrap()] {
            for idx in 0..base.len() {
                for bit in 0..8 {
                    let mut b = base.clone(); b[idx] ^= 1 << bit; check(&b);
                }
            }
        }
        let mut state = 0x4ad31c27u32;
        for len in 0..=(MAX_MESSAGE_LEN+8) {
            for _ in 0..16 {
                let mut bytes = vec![0u8; len];
                for b in &mut bytes {
                    state ^= state << 13; state ^= state >> 17; state ^= state << 5;
                    *b = state as u8;
                }
                check(&bytes);
            }
        }
        println!("Checked {count} deterministic mutated/random messages");
    }

    #[test]
    fn byte_codec_is_not_authentication_host_still_checks_identity_and_replay() {
        let mut h = Host::new(VERSION.content_hash, 9);
        let a = h.join(VERSION).unwrap();
        let b = h.join(VERSION).unwrap();
        let mut ca = Client::new(VERSION, a);
        let i = ca.input(Intent::default()).unwrap();
        let Message::Input(decoded) = decode(&encode(Message::Input(i)).unwrap()).unwrap() else { panic!() };
        assert_eq!(h.receive(b, decoded), Err(Reject::InvalidSession));
        h.receive(a, decoded).unwrap();
        assert_eq!(h.receive(a, decoded), Err(Reject::Stale));
        let mut different_content = decoded;
        different_content.compatibility.content_hash = [0;32];
        let Message::Input(decoded) = decode(&encode(Message::Input(different_content)).unwrap()).unwrap() else { panic!() };
        assert_eq!(h.receive(a, decoded), Err(Reject::Incompatible));
    }
}
