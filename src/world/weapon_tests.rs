// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Weapons in the hands of players, with the scripts of `datadir`.

use super::test_room::TestRoom;
use crate::prelude::*;

const LEFT: u8 = 0;
const RIGHT: u8 = 1;

const QUIVER_10: u16 = 10;
const BOW: u16 = 56;
const LONG_BOW: u16 = 60;
const THROWING_AXE: u16 = 256;
const GREAT_THROWING_AXE: u16 = 264;
const SPEAR: u16 = 272;
const WAR_SPEAR: u16 = 280;
const WILDWOOD_BOW: u16 = 288;

const SOLDIER: u8 = 0;
const MODEL_RIGHT: i32 = 544;
/// `THROW_AWAY` of ITHROW
const AWAY: u8 = 255;
const EAST: u16 = 0;

/// Somebody with these in the hands, who is strong enough and looks to an enemy.
fn fight([left, right]: [u16; 2], distance: f32) -> (TestRoom, Character, Character) {
    let mut room = TestRoom::new();
    let player = room.spawn_player([0.0, 0.0], SOLDIER);
    for (field, value) in [(player.strength(), 40), (player.dexterity(), 30), (player.intelligence(), 5)] {
        room.mem[field] = value;
    }
    (0..16).for_each(|i| room.mem.set_item(player.item(i), 0));
    room.mem.set(player.spin(), EAST);
    let enemy = room.spawn("CSQUIRE", [distance, 0.0], TEAM_MONSTER, 0);
    room.mem.set(enemy.ai_timer(), 0);
    room.mem[enemy.hits_max()] = 100;
    room.mem[enemy.hits()] = 100;
    (0..7).for_each(|kind| room.mem[enemy.defense(kind)] = 0);
    room.equip(player, LEFT, left);
    room.equip(player, RIGHT, right);
    room.run(5);
    (room, player, enemy)
}

impl TestRoom {
    fn tap(&mut self, ch: Character, button: u8) {
        self.hold_button(ch, button);
        self.run(2);
        self.let_go_of(ch, button);
    }

    /// Particles that look like a weapon.
    fn in_the_air(&self) -> Vec<Particle> {
        let is_there = |i: &u16| self.object.main_particle_on[*i as usize] != 0 && self.thrown.is_weapon(*i);
        (0..MAX_PARTICLE).filter(is_there).map(|i| Particle::nth(i as u32)).collect()
    }

    /// Runs until that is true, and gives the number of frames that it took.
    fn wait(&mut self, frames: u32, is_done: impl Fn(&TestRoom) -> bool) -> Option<u32> {
        (0..frames).find(|_| {
            self.run(1);
            is_done(self)
        })
    }

    fn hand_is_empty(&self, ch: Character, hand: u8) -> bool {
        let model = if hand == LEFT { ch.left_model() } else { ch.right_model() };
        self.mem.u32(model.ptr()) == NULL
    }

    fn lost_hits(&self, ch: Character) -> u8 {
        100 - self.mem[ch.hits()]
    }
}

#[test]
fn axes_fly_and_come_back() {
    let (mut room, player, enemy) = fight([0, THROWING_AXE], 8.0);
    assert!(!room.hand_is_empty(player, RIGHT));
    room.tap(player, RIGHT);
    room.wait(60, |room| !room.in_the_air().is_empty()).expect("it's thrown");
    assert!(room.hand_is_empty(player, RIGHT));
    room.wait(30, |room| room.lost_hits(enemy) > 0).expect("it hits");
    assert_eq!(room.lost_hits(enemy), 2 + 4 + 1, "a tenth of the strength helps, and there is a wound");
    room.wait(30, |room| room.in_the_air().is_empty()).expect("it's back");
    room.wait(80, |room| !room.hand_is_empty(player, RIGHT)).expect("it's in the hand");
    room.tap(player, RIGHT);
    room.wait(60, |room| !room.in_the_air().is_empty()).expect("again");
}

#[test]
fn spears_thrust_when_the_button_is_let_go() {
    let (mut room, player, enemy) = fight([0, SPEAR], 4.0);
    room.tap(player, RIGHT);
    room.wait(60, |room| room.lost_hits(enemy) > 0).expect("the thrust hits");
    assert!(room.in_the_air().is_empty() && !room.hand_is_empty(player, RIGHT));
}

#[test]
fn spears_fly_when_the_button_is_held() {
    let (mut room, player, enemy) = fight([0, SPEAR], 8.0);
    room.hold_button(player, RIGHT);
    room.run(25);
    assert_eq!(room.mem[player.action()], ACTION_STAND, "not yet");
    room.wait(60, |room| !room.in_the_air().is_empty()).expect("it's thrown while the button is still held");
    room.let_go_of(player, RIGHT);
    room.wait(30, |room| room.lost_hits(enemy) > 0).expect("it hits");
    room.wait(120, |room| room.in_the_air().is_empty()).expect("it's gone");
    room.wait(80, |room| !room.hand_is_empty(player, RIGHT)).expect("it's in the hand");
}

#[test]
fn spears_fall_when_they_hit_nothing() {
    let (mut room, player, enemy) = fight([SPEAR, 0], 0.0);
    room.mem.set(enemy.x(), -20.0);
    room.hold_button(player, LEFT);
    room.wait(90, |room| !room.in_the_air().is_empty()).expect("the left hand can do it too");
    let spear = room.in_the_air()[0];
    room.run(17 + 20);
    let place = [spear.x(), spear.z()].map(|field| room.mem.get(field));
    assert!(place[0] > 10.0 && place[1] < 0.5, "it's on the floor: {place:?}");
    room.run(5);
    assert_eq!(room.mem.get(spear.x()), place[0], "and stays there");
}

#[test]
fn the_other_hand_has_to_wait() {
    let (mut room, player, _) = fight([THROWING_AXE, GREAT_THROWING_AXE], 8.0);
    room.tap(player, LEFT);
    room.wait(60, |room| room.mem[player.throw_state(0)] == AWAY).expect("it's thrown");
    room.hold_button(player, RIGHT);
    for _ in 0..40 {
        room.run(1);
        assert_eq!(room.mem[player.throw_state(1)], 0);
    }
    room.wait(80, |room| room.mem[player.throw_state(1)] == AWAY).expect("it's the turn of the other one");
}

#[test]
fn heavy_weapons_go_through_armor() {
    for (item, defense, damage) in [
        (THROWING_AXE, 4, 6 - 4 + 1),
        (THROWING_AXE, 5, 6 + 1 - 5 + 1),
        (THROWING_AXE, 8, 1),
        (WAR_SPEAR, 9, 8 + 4 - 9 + 1),
        // A weakness only counts once
        (WAR_SPEAR, 200, 8 * 2 + 1),
    ] {
        let (mut room, player, enemy) = fight([0, item], 8.0);
        room.call_for(player, "ITHROW.THROW", &[player.ptr() as i32, MODEL_RIGHT, item as i32]);
        room.mem[enemy.defense(0)] = defense;
        room.wait(40, |room| room.in_the_air().iter().all(|part| room.mem[part.misc(5)] != 0));
        assert_eq!(room.lost_hits(enemy), damage, "{item} {defense}");
    }
}

#[test]
fn arrows_hit_harder_with_dexterity() {
    // The arrow does 1 to 3, and some of them are critical
    let least_damage = |bow: u16, dexterity: u8| {
        let (mut room, player, enemy) = fight([bow, 0], 8.0);
        room.mem[player.strength()] = 50;
        room.mem[player.dexterity()] = dexterity;
        // Bad archers need a few of them
        let hits = (0..60).filter_map(|_| {
            room.mem.set_item(player.item(0), QUIVER_10);
            room.mem[enemy.hits()] = 100;
            room.mem[enemy.action()] = ACTION_STAND;
            room.mem.set(enemy.x(), 8.0);
            room.tap(player, LEFT);
            room.run(90);
            Some(room.lost_hits(enemy)).filter(|hits| *hits > 0)
        });
        hits.min().expect("some of them hit")
    };
    let wound = 1;
    assert_eq!(least_damage(BOW, 9), 1 + wound);
    assert_eq!(least_damage(BOW, 40), 1 + 4 + wound);
    assert_eq!(least_damage(LONG_BOW, 40), 1 + 1 + 4 + wound);
    assert_eq!(least_damage(WILDWOOD_BOW, 40), 1 + 1 + 2 + 4 + wound);
}

#[test]
fn wildwood_bows_are_in_the_woods() {
    let [wooden, metal] = [0, 3];
    let [town, upper, lower] = [1, 4, 5];
    let mut room = TestRoom::new();
    let mut treasure =
        |area: i32, kind: i32, item: u16| room.call("CCHEST.WILDWOODTREASURE", &[area, kind, item as i32]) as u16;
    assert_eq!(treasure(upper, metal, LONG_BOW + 2), WILDWOOD_BOW);
    assert_eq!(treasure(upper, metal, BOW), BOW);
    assert_eq!(treasure(town, metal, LONG_BOW), LONG_BOW);
    let bows = (0..1600).filter(|_| treasure(lower, wooden, BOW) == WILDWOOD_BOW).count();
    assert!((60..150).contains(&bows), "{bows}");
}

#[test]
fn others_see_a_wildwood_bow_as_a_bow() {
    let room = TestRoom::new();
    assert_eq!(room.item.types.family(WILDWOOD_BOW as i32), LONG_BOW);
    assert_eq!(room.item.types.family(WILDWOOD_BOW as i32 + 2), LONG_BOW + 2);
}
