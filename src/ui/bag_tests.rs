// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What players do with their items in the inventory, with `WBAG.SRC` and the scripts of the items.

use crate::prelude::*;
use crate::world::test_room::TestRoom;

// Numbers of items
const SHORT_SWORD: u16 = 144;
const HEAL: u16 = 34;
const ICE_BRAND: u16 = 255;

// Slots, as the scripts count them
const FIRST: i32 = 224;
const LEFT: i32 = 242;
const RIGHT: i32 = 243;
const HEAD: i32 = 246;

// What the list has, as in WBAG.SRC
const SELL: i32 = 1;
const USE: i32 = 2;
const TO_RIGHT: i32 = 4;
const TAKE_OFF: i32 = 8;
const GIVE: i32 = 10;
const DISCARD: i32 = 11;

/// A player with one item in the first slot, and nothing in the hands.
fn player_with(item: u16) -> (TestRoom, Character, Window) {
    let mut room = TestRoom::new();
    let player = room.spawn_player([0.0, 0.0], 0);
    for i in 0..16 {
        room.mem.set_item(player.item(i), 0);
    }
    for stat in [player.strength(), player.dexterity(), player.intelligence(), player.mana(), player.mana_max()] {
        room.mem[stat] = 50;
    }
    let window = room.open_status(player);
    for slot in [LEFT, RIGHT] {
        put(&mut room, player, slot, 0);
    }
    put(&mut room, player, FIRST, item);
    (room, player, window)
}

fn put(room: &mut TestRoom, ch: Character, slot: i32, item: u16) {
    room.put_item(ch.ptr() + slot as u32, item as i32);
}

fn item(room: &TestRoom, ch: Character, slot: i32) -> u16 {
    room.item_at(ch.ptr() + slot as u32)
}

impl TestRoom {
    /// Asks a function of WBAG something about the player.
    fn bag(&mut self, window: Window, function: &str, arguments: &[i32]) -> bool {
        self.call_as(window.ptr(), &format!("WBAG.{function}"), arguments) != 0
    }
}

#[test]
fn a_sword_goes_to_a_hand_and_back() {
    let (mut room, player, window) = player_with(SHORT_SWORD);
    let ptr = player.ptr() as i32;
    assert!(room.bag(window, "PICK", &[FIRST]));
    assert!(!room.bag(window, "ISALLOWED", &[ptr, SELL]), "there's no shop");
    assert!(!room.bag(window, "ISALLOWED", &[ptr, TAKE_OFF]));
    assert!(!room.bag(window, "ISALLOWED", &[ptr, GIVE]), "nobody is there");
    assert!(room.bag(window, "ISALLOWED", &[ptr, TO_RIGHT]));
    room.bag(window, "DO", &[ptr, TO_RIGHT]);
    assert_eq!((item(&room, player, FIRST), item(&room, player, RIGHT)), (0, SHORT_SWORD));

    room.bag(window, "PICK", &[RIGHT]);
    assert!(!room.bag(window, "ISALLOWED", &[ptr, TO_RIGHT]), "it's already there");
    assert!(room.bag(window, "ISALLOWED", &[ptr, TAKE_OFF]));
    room.bag(window, "DO", &[ptr, TAKE_OFF]);
    assert_eq!((item(&room, player, FIRST), item(&room, player, RIGHT)), (SHORT_SWORD, 0));
}

#[test]
fn weak_players_cannot_hold_everything() {
    let (mut room, player, window) = player_with(SHORT_SWORD);
    let fits = [player.ptr() as i32, SHORT_SWORD as i32, RIGHT];
    assert!(room.bag(window, "FITS", &fits));
    assert!(!room.bag(window, "FITS", &[fits[0], fits[1], HEAD]), "it isn't a hat");
    room.mem[player.strength()] = 0;
    room.mem[player.dexterity()] = 0;
    assert!(!room.bag(window, "FITS", &fits));
}

#[test]
fn a_full_bag_keeps_what_is_worn() {
    let (mut room, player, window) = player_with(HEAL);
    let ptr = player.ptr() as i32;
    (0..16).for_each(|i| put(&mut room, player, FIRST + i, HEAL));
    put(&mut room, player, RIGHT, SHORT_SWORD);
    room.bag(window, "PICK", &[RIGHT]);
    assert!(!room.bag(window, "DO", &[ptr, TAKE_OFF]));
    assert_eq!(item(&room, player, RIGHT), SHORT_SWORD);
}

#[test]
fn potions_are_used_up() {
    let (mut room, player, window) = player_with(HEAL);
    room.mem[player.hits_max()] = 20;
    room.mem[player.hits()] = 5;
    room.bag(window, "PICK", &[FIRST]);
    assert!(room.bag(window, "ISALLOWED", &[player.ptr() as i32, USE]));
    room.bag(window, "DO", &[player.ptr() as i32, USE]);
    assert_eq!(item(&room, player, FIRST), 0);
    assert!(room.mem[player.hits()] > 5);
}

#[test]
fn helpers_get_items_until_their_bag_is_full() {
    let (mut room, player, window) = player_with(HEAL);
    let helper = room.spawn("CSQUIRE", [6.0, 0.0], TEAM_GOOD, 0);
    room.mem.set(helper.owner(), player.number());
    room.mem[helper.hits()] = 10;
    (0..8).for_each(|i| put(&mut room, helper, FIRST + i, 0));
    let [ptr, other] = [player.ptr() as i32, helper.ptr() as i32];

    room.bag(window, "PICK", &[FIRST]);
    assert!(room.bag(window, "ISALLOWED", &[ptr, GIVE]));
    room.bag(window, "GIVETO", &[ptr, other]);
    assert_eq!((item(&room, player, FIRST), item(&room, helper, FIRST)), (0, HEAL));

    (0..8).for_each(|i| put(&mut room, helper, FIRST + i, HEAL));
    put(&mut room, player, FIRST, HEAL);
    room.bag(window, "PICK", &[FIRST]);
    assert!(!room.bag(window, "GIVETO", &[ptr, other]));
    assert_eq!(item(&room, player, FIRST), HEAL, "it doesn't get lost");
}

#[test]
fn an_orb_waits_for_an_item_and_can_be_called_off() {
    let (mut room, player, window) = player_with(ICE_BRAND);
    let ptr = player.ptr() as i32;
    put(&mut room, player, RIGHT, SHORT_SWORD);
    room.bag(window, "PICK", &[FIRST]);
    room.bag(window, "DO", &[ptr, USE]);
    assert!(room.script.enchant_cursor_active);
    assert!(room.bag(window, "GOBACK", &[]));
    assert!(!room.script.enchant_cursor_active);
    assert!(!room.bag(window, "GOBACK", &[]), "now the window closes");

    room.bag(window, "PICK", &[FIRST]);
    room.bag(window, "DO", &[ptr, USE]);
    room.bag(window, "PICK", &[RIGHT]);
    assert_eq!(room.script.enchant_cursor_target_item as i32, RIGHT);
    assert_eq!(room.mem[player.mana()], 44, "it took its mana");
    assert_eq!(item(&room, player, FIRST), ICE_BRAND, "orbs stay");
}

#[test]
fn nobody_throws_away_what_cannot_be_sold() {
    let (mut room, player, window) = player_with(SHORT_SWORD);
    let ptr = player.ptr() as i32;
    room.bag(window, "PICK", &[FIRST]);
    assert!(room.bag(window, "ISALLOWED", &[ptr, DISCARD]));
    room.bag(window, "DO", &[ptr, DISCARD]);
    assert_eq!(item(&room, player, FIRST), SHORT_SWORD, "there's a question first");
}
