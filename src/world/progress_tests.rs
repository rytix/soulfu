// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! How players get on: food, mana, badges, exploring, chests, merchants and dying, with the scripts of `datadir`.

use super::experience::*;
use super::test_room::TestRoom;
use crate::prelude::*;

const FULL: u16 = 36000;
const BADGE: u8 = 255;
const WIZARD: u8 = 1;

// Numbers of items
const HEAL: u16 = 34;
const ONE_UP: u16 = 47;
const FISH: u16 = 124;
const SHORT_SWORD: u16 = 144;

const GENERAL_SHOP: i32 = 0;
const WEAPON_SHOP: i32 = 1;

fn new_player() -> (TestRoom, Character) {
    let mut room = TestRoom::new();
    let player = room.spawn_player([0.0, 0.0], 0);
    // Learns as much as is given
    room.mem[player.intelligence()] = 15;
    room.mem[player.level()] = 1;
    room.mem.set(player.experience(), 0);
    empty_bag(&mut room, player);
    (room, player)
}

fn empty_bag(room: &mut TestRoom, player: Character) {
    (0..16).for_each(|i| room.mem.set_item(player.item(i), 0));
}

fn said(room: &TestRoom, words: &str) -> bool {
    (0..16).any(|i| room.mem.str(room.message_line(i)).contains(words))
}

// ---- food and mana

#[test]
fn food_lasts_twice_as_long_as_its_number() {
    let (mut room, player) = new_player();
    room.mem.set(player.food(), 100);
    room.run(100);
    assert_eq!(room.mem.get(player.food()), 50);
    let hits = room.mem[player.hits()];
    room.run(100);
    assert_eq!(room.mem[player.hits()], hits - 1);
    assert_eq!(room.mem.get(player.food()), 1800, "a minute until the next one");
}

#[test]
fn those_who_never_eat_do_not_starve() {
    let (mut room, player) = new_player();
    room.mem.set(player.food(), 0);
    let hits = room.mem[player.hits()];
    room.run(10);
    assert_eq!((room.mem.get(player.food()), room.mem[player.hits()]), (0, hits));
}

#[test]
fn a_meal_is_enough_and_monster_meat_helps() {
    let (mut room, player) = new_player();
    for (food, before, after) in [
        ("IFISH", 100, FULL),
        ("IFOOD", 100, FULL),
        ("IPORC", 100, FULL),
        ("IMEAT", 100, 18100),
        ("IMEAT", 30000, FULL),
    ] {
        room.mem.set(player.food(), before);
        room.call_for(player, &format!("{food}.EFFECT"), &[player.ptr() as i32]);
        assert_eq!(room.mem.get(player.food()), after, "{food}");
    }
}

#[test]
fn clever_wizards_get_mana_faster() {
    let (mut room, player) = new_player();
    let mut wait = |class: u8, intelligence: u8| {
        room.mem[player.class()] = class;
        room.mem[player.intelligence()] = intelligence;
        room.call_for(player, "MREGEN.PLAYERMANATIMER", &[]);
        room.mem.get(player.third_event_timer())
    };
    assert_eq!([0, 10, 50, 60].map(|intelligence| wait(WIZARD, intelligence)), [480, 420, 180, 180]);
    assert_eq!(wait(0, 10), 1700);
}

// ---- badges are an honor, and don't forbid anything

#[test]
fn badges_do_not_forbid_food_nor_healing() {
    let (mut room, player) = new_player();
    (0..5).for_each(|i| room.mem[player.virtue(i)] = BADGE);
    room.mem.set(player.food(), 100);
    room.call_for(player, "IMEAT.EVENT", &[]);
    assert_eq!(room.mem.get(player.food()), 18100);
    room.mem[player.hits_max()] = 20;
    room.mem[player.hits()] = 1;
    room.mem[player.hits_tapped()] = 0;
    room.call_for(player, "IHEAL.EVENT", &[]);
    assert!(room.mem[player.hits()] > 1);
}

#[test]
fn badges_do_not_forbid_companions() {
    let (mut room, player) = new_player();
    room.engine.paying_customer = 1;
    room.mem[player.intelligence()] = 30;
    let mut helpers = |badge| {
        room.mem[player.virtue(0)] = badge;
        room.call_for(player, "GENERIC.MAXHELPERS", &[player.ptr() as i32, 0])
    };
    let without = helpers(0);
    assert!(without >= 3);
    assert_eq!(helpers(BADGE), without);
}

// ---- exploring

/// Adds a room to the map, without a way to the others.
fn add_room(room: &mut TestRoom, level: u8) {
    let file = room.file("ARENA000", SDF_FILE_IS_SRF);
    let x = room.map.num_map_room as f32 * 300.0;
    room.map_add_room(file, x, 0.0, 0, 0, 0, level, 0, 0, 0, 65535, 0);
}

#[test]
fn new_rooms_teach_and_old_ones_do_not_punish() {
    let (mut room, player) = new_player();
    [0, 4, 4].iter().for_each(|level| add_room(&mut room, *level));
    assert_eq!(room.map.num_map_room, 3);
    room.mem[player.virtue(1)] = 10;
    let mut enter = |number: i32| {
        room.call("MAPGEN.SETCURRENTROOM", &[number]);
        (room.mem.get(player.experience()), room.mem[player.virtue(1)])
    };
    assert_eq!(enter(0), (0, 10), "everybody knows the first one");
    assert_eq!(enter(1), (8, 11));
    assert_eq!(enter(0), (8, 11));
    assert_eq!(enter(1), (8, 11));

    // A map shows it, but nobody was there
    room.mem[MAP_ROOM_DATA + 2 * 40 + 13] |= MAP_ROOM_FLAG_FOUND;
    room.mem[player.level()] = 5;
    room.mem.set(player.experience(), 1500);
    room.call("MAPGEN.SETCURRENTROOM", &[2]);
    assert_eq!(room.mem.get(player.experience()), 1500 + 24 + 4 * 3);
}

#[test]
fn chests_teach_from_level_5_and_say_what_they_need() {
    let (mut room, player) = new_player();
    let chest = room.spawn("CCHEST", [0.0, 5.0], TEAM_NEUTRAL, 0);
    let open = |room: &mut TestRoom, keys: u8| {
        room.mem.set(player.ai_timer(), 0);
        room.mem[player.keys()] = keys;
        room.call_for(chest, "CCHEST.UNLOCKEFFECT", &[chest.ptr() as i32, player.ptr() as i32, 1])
    };
    assert_eq!(open(&mut room, 0), 0);
    assert!(said(&room, "It's locked."));
    room.message_reset();
    open(&mut room, 0);
    assert!(!said(&room, "It's locked."), "not all the time");

    (0..16).for_each(|i| room.mem.set_item(player.item(i), HEAL));
    room.mem.set(chest.reload_right_timer(), 0);
    assert_eq!(open(&mut room, 1), 0);
    assert!(said(&room, "Your bag is full."));
    assert_eq!(room.mem[player.keys()], 1);

    empty_bag(&mut room, player);
    room.mem[player.level()] = 5;
    room.mem.set(player.experience(), 1500);
    assert_eq!(open(&mut room, 1), 1);
    assert_eq!(room.mem[player.keys()], 0);
    assert_eq!(room.mem.get(player.experience()), 1515);
}

// ---- merchants

fn ask(room: &mut TestRoom, player: Character, shop: i32) {
    room.message_reset();
    room.call("PSHOP.ASKFORFAVOR", &[player.ptr() as i32, shop]);
}

#[test]
fn mira_gives_three_keys_for_one_fish() {
    let (mut room, player) = new_player();
    room.mem.set_item(player.item(3), FISH);
    ask(&mut room, player, GENERAL_SHOP);
    assert!(said(&room, "Mira: My kittens are hungry."));
    assert_eq!(room.mem.item(player.item(3)), FISH, "she only asked");

    room.mem[player.keys()] = 23;
    ask(&mut room, player, GENERAL_SHOP);
    assert_eq!((room.mem.item(player.item(3)), room.mem[player.keys()]), (FISH, 23), "there's no room for the keys");

    room.mem[player.keys()] = 2;
    ask(&mut room, player, GENERAL_SHOP);
    assert_eq!((room.mem.item(player.item(3)), room.mem[player.keys()]), (0, 5));
    assert_eq!(room.mem.get(player.experience()), 60);

    room.mem.set_item(player.item(3), FISH);
    ask(&mut room, player, GENERAL_SHOP);
    assert_eq!((room.mem.item(player.item(3)), room.mem[player.keys()]), (FISH, 5), "only once");
}

#[test]
fn bram_pays_for_a_sword_from_level_3() {
    let (mut room, player) = new_player();
    room.mem.set_item(player.item(0), SHORT_SWORD);
    room.mem.set(player.money(), 0);
    (0..2).for_each(|_| ask(&mut room, player, WEAPON_SHOP));
    assert!(said(&room, "Bram: Come back at level 3."));

    room.mem[player.level()] = 3;
    room.mem.set(player.experience(), 250);
    ask(&mut room, player, WEAPON_SHOP);
    assert!(said(&room, "Bram: The watch needs a blade."));
    // Another kind of sword won't do
    room.mem.set_item(player.item(0), SHORT_SWORD + 1);
    ask(&mut room, player, WEAPON_SHOP);
    assert_eq!(room.mem.get(player.money()), 0);

    room.mem.set_item(player.item(0), SHORT_SWORD);
    room.mem.set(player.money(), 961);
    ask(&mut room, player, WEAPON_SHOP);
    assert_eq!((room.mem.item(player.item(0)), room.mem.get(player.money())), (SHORT_SWORD, 961));

    room.mem.set(player.money(), 960);
    ask(&mut room, player, WEAPON_SHOP);
    assert_eq!((room.mem.item(player.item(0)), room.mem.get(player.money())), (0, 1000));
    assert_eq!(room.mem.get(player.experience()), 370);
}

#[test]
fn favors_stay_with_a_player_who_changes_shape() {
    let (mut room, player) = new_player();
    ask(&mut room, player, GENERAL_SHOP);
    let favors = room.mem[player.favors()];
    assert_ne!(favors, 0);
    let wuff = room.file("CWUFF", SDF_FILE_IS_RUN);
    room.call_for(player, "IMORPH.MORPHTARGET", &[player.ptr() as i32, wuff as i32, 0]);
    // The new character has the same number
    assert_eq!(room.object.main_character_script_start[player.number() as usize], wuff);
    assert_eq!(room.mem[player.favors()], favors);
}

// ---- the status window

impl TestRoom {
    /// Opens the status window of a player, who enters the game with it, in a town.
    pub fn open_status(&mut self, player: Character) -> Window {
        let script = self.file("WSTATUS", SDF_FILE_IS_RUN);
        let window = Window::from_ptr(self.obj_spawn(WINDOW, 0.0, 0.0, 0.0, script, 65535)).unwrap();
        add_room(self, 0);
        self.mem[MAP_ROOM_DATA + 13] = MAP_ROOM_FLAG_TOWN;
        self.leave(player);
        self.refresh(window);
        assert!(self.is_alive(player));
        window
    }

    /// What happens to a player who dies.
    fn leave(&mut self, player: Character) {
        let index = player.number() as usize;
        self.object.main_character_reserve_on[index] = 1;
        self.object.main_character_on[index] = 0;
    }

    fn refresh(&mut self, window: Window) {
        let script = self.file("WSTATUS", SDF_FILE_IS_RUN);
        self.fast_run_script(script, FAST_FUNCTION_REFRESH, window.ptr());
    }

    /// Lets go of all buttons, or presses one for a frame.
    fn use_window(&mut self, window: Window, button: Option<usize>) {
        self.input.player_device_button_pressed_copy[0] = [false; 4];
        if let Some(button) = button {
            self.input.player_device_button_pressed_copy[0][button] = true;
        }
        self.refresh(window);
        self.input.player_device_button_pressed_copy[0] = [false; 4];
    }
}

/// A player of level 5 who has died, and the window that shows it.
fn dead_player(is_town: bool) -> (TestRoom, Character, Window) {
    let (mut room, player) = new_player();
    room.mem[player.level()] = 5;
    room.mem.set(player.experience(), 2600);
    let window = room.open_status(player);
    assert_eq!(room.mem.get(player.experience()), 2600, "it only entered the game");
    if !is_town {
        room.mem[MAP_ROOM_DATA + 13] = 0;
    }
    room.mem[player.stat_points()] = 3;
    [player.strength(), player.dexterity(), player.intelligence()].iter().for_each(|stat| room.mem[*stat] = 30);
    [player.hits_max(), player.mana_max()].iter().for_each(|stat| room.mem[*stat] = 25);
    room.mem[player.mana()] = 0;
    room.mem[player.mana_tapped()] = 4;
    (0..16).for_each(|i| room.mem.set_item(player.item(i), FISH));
    room.mem.set(player.money(), 500);
    room.mem[player.hits()] = 0;
    room.leave(player);
    (room, player, window)
}

#[test]
fn death_only_takes_the_progress_to_the_next_level() {
    let (mut room, player, window) = dead_player(true);
    room.use_window(window, None);
    assert!(!room.is_alive(player), "it waits for a button");
    room.use_window(window, Some(0));
    assert!(room.is_alive(player));
    assert_eq!((room.mem[player.level()], room.mem.get(player.experience())), (5, 1500));
    let stats = [player.strength(), player.dexterity(), player.intelligence(), player.stat_points()];
    assert_eq!(stats.map(|stat| room.mem[stat]), [30, 30, 30, 3]);
    assert_eq!([player.hits(), player.mana(), player.mana_tapped()].map(|stat| room.mem[stat]), [25, 25, 0]);
    assert!((0..16).all(|i| room.mem.item(player.item(i)) == FISH), "it keeps its items");
    assert_eq!(room.mem.get(player.money()), 0, "but not the money");
}

#[test]
fn a_cup_brings_back_even_the_courageous() {
    let (mut room, player, window) = dead_player(false);
    room.mem[player.virtue(4)] = BADGE;
    room.use_window(window, Some(0));
    assert!(!room.is_alive(player), "there's no cup");
    room.mem.set_item(player.item(2), ONE_UP);
    room.use_window(window, Some(0));
    assert!(room.is_alive(player));
    assert_eq!(room.mem.item(player.item(2)), 0);
    assert_eq!(room.mem[player.level()], 5);
}

#[test]
fn shops_do_not_take_what_they_can_not_pay() {
    let (mut room, player) = new_player();
    let window = room.open_status(player);
    room.call("PSHOP.SETUPSHOPINVENTORY", &[window.ptr() as i32, GENERAL_SHOP]);
    let sell = |room: &mut TestRoom, money: u16| {
        room.mem.set(player.money(), money);
        room.mem.set_item(player.item(0), SHORT_SWORD);
        room.call_as(window.ptr(), "WSTATUS.ICONSWAP", &[224, 140]);
        (room.mem.get(player.money()), room.mem.item(player.item(0)))
    };
    let (price, item) = sell(&mut room, 0);
    assert!(price > 0 && item == 0);
    assert_eq!(sell(&mut room, 1000 - price), (1000, 0));
    assert_eq!(sell(&mut room, 1001 - price), (1001 - price, SHORT_SWORD));
    assert!(said(&room, "You can't carry that many coins."));
}

#[test]
fn scores_have_the_experience_of_all_levels() {
    let (mut room, player) = new_player();
    room.mem[player.level()] = 4;
    room.mem.set(player.experience(), 700);
    assert_eq!(room.give_experience(player.number() as i32, EXPERIENCE_GET_SCORE_XP, 0, false), 770);
}
