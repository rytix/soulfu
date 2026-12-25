// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The high scores, which `WHISCORE.SRC` keeps in CONFIG.DAT.

use crate::prelude::*;
use crate::world::test_room::TestRoom;

const START: u32 = 384;
const ENTRY: u32 = 20;
const ENTRIES: u32 = 100;
const NOBODY: [u8; ENTRY as usize] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 0];

fn scores(room: &TestRoom) -> Ptr {
    room.sdf_index_get_data(room.sdf_find_index("CONFIG.DAT")) + START
}

fn entry(room: &TestRoom, number: u32) -> Vec<u8> {
    room.mem.slice(scores(room) + number * ENTRY, ENTRY).to_vec()
}

/// Name and score of an entry.
fn result(room: &TestRoom, number: u32) -> (String, u32) {
    let entry = entry(room, number);
    let name = entry.iter().take_while(|letter| **letter != 0).map(|letter| *letter as char).collect();
    (name, entry[16] as u32 * 256 + entry[17] as u32)
}

/// A table with as many entries, from 5000 down.
fn room_with_scores(count: u32) -> TestRoom {
    let mut room = TestRoom::new();
    let start = scores(&room);
    for number in 0..ENTRIES {
        let at = start + number * ENTRY;
        room.mem.slice_mut(at, ENTRY).copy_from_slice(&NOBODY);
        if number < count {
            room.mem.set_str(at, &format!("N{number}"));
            let score = 5000 - number as u16 * 10;
            room.mem.slice_mut(at + 16, 2).copy_from_slice(&score.to_be_bytes());
            room.mem[at + 18] = 0;
        }
    }
    room
}

/// Adds a player with this score, and returns what the script says.
fn add(room: &mut TestRoom, name: &str, score: u16) -> i32 {
    let player = room.spawn_player([0.0, 0.0], 0);
    room.mem.set_str(player.name().ptr(), name);
    room.mem.set(player.experience(), score);
    for virtue in 0..5 {
        room.mem[player.virtue(virtue)] = 0;
    }
    room.mem.set(player.money(), 0);
    room.call("WHISCORE.ADDCHARACTER", &[player.number() as i32])
}

#[test]
fn a_new_score_goes_between_the_others() {
    let mut room = room_with_scores(ENTRIES);
    let settings = room.mem.slice(scores(&room) - START, START).to_vec();
    add(&mut room, "Middle", 4985);
    assert_eq!(result(&room, 1), ("N1".into(), 4990));
    assert_eq!(result(&room, 2), ("Middle".into(), 4985));
    assert_eq!(result(&room, 3), ("N2".into(), 4980));
    assert_eq!(result(&room, 99), ("N98".into(), 4020));
    assert_eq!(room.mem.slice(scores(&room) - START, START), settings);
}

#[test]
fn the_best_score_goes_first() {
    let mut room = room_with_scores(3);
    add(&mut room, "Best", 6000);
    assert_eq!(result(&room, 0), ("Best".into(), 6000));
    assert_eq!(result(&room, 1), ("N0".into(), 5000));
    assert_eq!(result(&room, 3), ("N2".into(), 4980));
    assert_eq!(entry(&room, 4), NOBODY);
}

#[test]
fn a_score_that_is_too_low_changes_nothing() {
    let mut room = room_with_scores(ENTRIES);
    let before = room.mem.slice(scores(&room), ENTRIES * ENTRY).to_vec();
    add(&mut room, "Low", 7);
    assert_eq!(room.mem.slice(scores(&room), ENTRIES * ENTRY), before);
}

#[test]
fn a_better_score_replaces_the_old_one() {
    let mut room = room_with_scores(4);
    add(&mut room, "N2", 7000);
    assert_eq!(result(&room, 0), ("N2".into(), 7000));
    assert_eq!(result(&room, 2), ("N1".into(), 4990));
    assert_eq!(result(&room, 3), ("N3".into(), 4970));
    assert_eq!(entry(&room, 4), NOBODY);
}

#[test]
fn deleting_stays_inside_of_the_table() {
    let mut room = room_with_scores(ENTRIES);
    let after = scores(&room) + ENTRIES * ENTRY;
    room.mem.fill(after, 77, ENTRY);
    room.call("WHISCORE.DELETEENTRY", &[10]);
    assert_eq!(result(&room, 10), ("N11".into(), 4890));
    assert_eq!(result(&room, 98), ("N99".into(), 4010));
    assert_eq!(entry(&room, 99), NOBODY);
    assert_eq!(room.mem.slice(after, ENTRY), [77; ENTRY as usize]);
}
