// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What only Priests, Elves and Druids can do, with the scripts of `datadir`.

use super::test_room::TestRoom;
use crate::prelude::*;

const SOLDIER: u8 = 0;
const PRIEST: u8 = 2;
const ELF: u8 = 4;
const DRUID: u8 = 8;

const LEFT: u8 = 0;
const RIGHT: u8 = 1;
const SPECIAL_1: u8 = 2;
const SPECIAL_2: u8 = 3;

// Items
const TALK: u16 = 2;
const RITES: u16 = 4;
const TAME: u16 = 133;
const SHAPE: u16 = 134;
const HAMMER: u16 = 184;
const MISSILE_ORB: u16 = 232;

// Rites
const BOLT: i32 = 1;
const SANCTUARY: i32 = 2;
const WARD: i32 = 3;
const CLEANSE: i32 = 4;
const BLESS: i32 = 5;
const CONSECRATION: i32 = 6;

const WHEEL_SECTORS: i32 = 0;
const WHEEL_PICKED: i32 = 1;
const WHEEL_HIDDEN: i32 = 7;
const AIM_STATE: i32 = 0;
const BLESSING_WARD: i32 = 0;
const BLESSING_BLESS: i32 = 1;
const BLESSING_REST: i32 = 3;

impl TestRoom {
    fn stats(&mut self, ch: Character, level: u8, stat: u8) {
        self.mem[ch.level()] = level;
        for field in [ch.strength(), ch.dexterity(), ch.intelligence()] {
            self.mem[field] = stat;
        }
    }

    fn foe(&mut self, script: &str, place: [f32; 2]) -> Character {
        let enemy = self.spawn(script, place, TEAM_MONSTER, 0);
        self.mem.set(enemy.ai_timer(), 0);
        self.mem[enemy.hits_max()] = 100;
        self.mem[enemy.hits()] = 100;
        (0..7).for_each(|kind| self.mem[enemy.defense(kind)] = 0);
        enemy
    }

    fn lost(&self, ch: Character) -> u8 {
        self.mem[ch.hits_max()] - self.mem[ch.hits()]
    }

    fn wheel_is(&self, ch: Character, what: i32) -> i32 {
        self.wheel_get(ch.number() as i32, what)
    }

    fn is_aiming(&self, ch: Character) -> bool {
        self.aim_get(ch.number() as i32, AIM_STATE) == 1
    }

    /// Everything that a player does for a rite, except for aiming.
    fn pick_rite(&mut self, priest: Character, rite: i32) {
        self.push(SPECIAL_2);
        self.play(20);
        assert_eq!(self.wheel_is(priest, WHEEL_SECTORS), 6);
        self.wheel_set(priest.number() as i32, WHEEL_PICKED, rite);
        self.let_go(SPECIAL_2);
        self.play(2);
        assert_eq!(self.wheel_is(priest, WHEEL_SECTORS), 0);
    }

    /// Returns the mana that it took.
    fn pray(&mut self, priest: Character, rite: i32) -> u8 {
        let mana = self.mem[priest.mana()];
        self.pick_rite(priest, rite);
        assert!(self.is_aiming(priest));
        self.push(SPECIAL_2);
        self.play(3);
        self.let_go(SPECIAL_2);
        self.play(1);
        let used = mana - self.mem[priest.mana()];
        self.play(1);
        assert!(!self.is_aiming(priest));
        used
    }

    fn blessing(&self, ch: Character, what: i32) -> i32 {
        self.blessing_get(ch.number() as i32, what)
    }
}

// ---- Priests

fn new_priest(level: u8, stat: u8) -> (TestRoom, Character) {
    let mut room = TestRoom::new();
    let priest = room.spawn_player([0.0, 0.0], PRIEST);
    room.stats(priest, level, stat);
    room.mem[priest.mana_max()] = 20;
    room.mem[priest.mana()] = 20;
    room.play(3);
    (room, priest)
}

#[test]
fn priests_begin_with_their_rites() {
    let mut room = TestRoom::new();
    let priest = room.spawn_player([0.0, 0.0], PRIEST);
    assert_eq!(room.mem.item(priest.weapon(SPECIAL_2 as u32)), RITES);
    assert_eq!((room.mem.item(priest.weapon(RIGHT as u32)), room.mem.item(priest.item(1))), (HAMMER, TALK));
    assert_eq!((room.mem[priest.mana()], room.mem[priest.mana_max()]), (8, 8));
}

#[test]
fn healers_of_old_games_become_priests() {
    let mut room = TestRoom::new();
    let priest = room.spawn_player([0.0, 0.0], PRIEST);
    room.mem.set_item(priest.weapon(SPECIAL_2 as u32), TALK);
    room.mem[priest.mana_max()] = 0;
    room.mem[priest.mana()] = 0;
    room.mem.set_item(priest.weapon(RIGHT as u32), MISSILE_ORB);
    room.play(5);
    assert_eq!((0..16).filter(|i| room.mem.item(priest.item(*i)) == RITES).count(), 1);
    assert_eq!(room.mem[priest.mana_max()], 8);

    let enemy = room.foe("CSQUIRE", [0.0, 8.0]);
    room.push(RIGHT);
    room.play(40);
    assert_eq!((room.lost(enemy), room.mem[priest.mana()]), (0, 8), "they can't use orbs");
}

#[test]
fn a_tap_aims_and_the_next_one_shoots() {
    let (mut room, priest) = new_priest(1, 20);
    let enemy = room.foe("CSQUIRE", [0.0, 12.0]);
    room.push(SPECIAL_2);
    room.play(6);
    assert_eq!(room.wheel_is(priest, WHEEL_HIDDEN), 1);
    room.let_go(SPECIAL_2);
    room.play(2);
    assert!(room.is_aiming(priest));
    room.play(30);
    assert!(room.is_aiming(priest), "it waits for the player");
    room.push(SPECIAL_2);
    room.play(2);
    room.let_go(SPECIAL_2);
    room.play(40);
    assert_eq!((room.lost(enemy), room.mem[priest.mana()]), (4, 19));
}

#[test]
fn walking_and_other_buttons() {
    let (mut room, priest) = new_priest(1, 20);
    room.point([1.0, 0.0]);
    room.push(SPECIAL_2);
    room.play(10);
    let before = room.place(priest);
    assert!(before[X].abs() + before[Y].abs() > 0.2, "nobody stops for a wheel that isn't there: {before:?}");
    room.point([0.0, 0.0]);
    room.let_go(SPECIAL_2);
    room.play(2);
    assert!(room.is_aiming(priest));
    room.push(RIGHT);
    room.play(4);
    assert!(!room.is_aiming(priest));
    assert_eq!(room.mem[priest.mana()], 20);
    assert_eq!(room.mem[priest.action()], ACTION_STAND, "that button only cancels");
}

#[test]
fn rites_need_a_target() {
    let (mut room, priest) = new_priest(1, 20);
    assert_eq!(room.pray(priest, BOLT), 0);
}

#[test]
fn unknown_rites_dont_even_aim() {
    let (mut room, priest) = new_priest(1, 50);
    room.pick_rite(priest, WARD);
    assert!(!room.is_aiming(priest));
    room.mem[priest.level()] = 2;
    room.pick_rite(priest, WARD);
    assert!(room.is_aiming(priest));
}

#[test]
fn the_bolt_burns_the_undead() {
    let (mut room, priest) = new_priest(1, 50);
    let zombi = room.foe("CZOMBI", [0.0, 10.0]);
    // It comes out of the ground
    room.mem[zombi.alpha()] = 255;
    room.mem.set(zombi.flags(), CHAR_GRAVITY_ON);
    room.mem[zombi.action()] = ACTION_STAND;
    room.mem[zombi.default_action()] = ACTION_STAND;
    assert_eq!(room.pray(priest, BOLT), 1);
    room.play(30);
    assert_eq!(room.lost(zombi), 10);
}

#[test]
fn a_wall_is_in_the_way() {
    let (mut room, priest) = new_priest(1, 50);
    room.foe("CSQUIRE", [0.0, 10.0]);
    room.set_floor(6.0, |_, y| (4.0..7.0).contains(&y));
    assert_eq!(room.pray(priest, BOLT), 0);
}

#[test]
fn sanctuary_heals_who_needs_it_most() {
    let (mut room, priest) = new_priest(1, 30);
    let friend = room.spawn("CPLAYER", [2.0, 0.0], TEAM_GOOD, SOLDIER);
    for (ch, hits) in [(priest, 29), (friend, 10)] {
        room.mem[ch.hits_max()] = 30;
        room.mem[ch.hits()] = hits;
    }
    assert_eq!(room.pray(priest, SANCTUARY), 2);
    assert_eq!(room.particles("PSANCT").len(), 1);
    let images=["LITEALT0","LITEALT1","LITEALT3"].map(|name|room.file(name,SDF_FILE_IS_RGB));
    assert!(room.particles("PSANCT").iter().any(|p|images.contains(&room.model_slot_get_ptr(p.image().ptr()))));
    room.play(60);
    assert_eq!(room.pray(priest, SANCTUARY), 0, "one is enough");
    room.play(300);
    assert_eq!(room.mem[friend.hits()], 16, "it had 3 hits, and 3 more for intelligence");
    assert!(room.particles("PSANCT").is_empty());
}

#[test]
fn ward_softens_hits() {
    let (mut room, priest) = new_priest(2, 30);
    let enemy = room.foe("CSQUIRE", [0.0, 12.0]);
    assert_eq!(room.pray(priest, WARD), 2);
    assert_eq!(room.blessing(priest, BLESSING_WARD), 3);
    room.play(2);
    assert_eq!(room.particles("PBLESS").len(), 1);

    room.mem[priest.hits_max()] = 50;
    room.mem[priest.hits()] = 50;
    (0..7).for_each(|kind| room.mem[priest.defense(kind)] = 0);
    for left in [48, 46, 44, 39] {
        room.damage_character_by(enemy.number() as i32, priest.number() as i32, 1 << 16 | 5 << 8);
        assert_eq!(room.mem[priest.hits()], left);
        room.mem.set(priest.invincible_timer(), 0);
    }
    room.play(2);
    assert!(room.particles("PBLESS").is_empty());
}

#[test]
fn cleanse_needs_poison() {
    let (mut room, priest) = new_priest(3, 30);
    assert_eq!(room.pray(priest, CLEANSE), 0);
    room.mem.set(priest.poison_timer(), 300);
    assert_eq!(room.pray(priest, CLEANSE), 1);
    assert_eq!(room.mem.get(priest.poison_timer()), 0);
}

#[test]
fn blessed_weapons_hit_harder() {
    let (mut room, priest) = new_priest(5, 35);
    assert_eq!(room.pray(priest, BLESS), 2);
    assert_eq!(room.blessing(priest, BLESSING_BLESS), 2);
    let number = priest.number() as i32;
    assert_eq!(room.call("PBLESS.WEAPONBONUS", &[number]), 2);
    assert_eq!(room.call("PBLESS.WEAPONBONUS", &[number]), 0, "that was the same hit");
    room.play(490);
    assert_eq!(room.blessing(priest, BLESSING_BLESS), 0);
    assert!(room.particles("PBLESS").is_empty());
}

#[test]
fn consecration_hurts_everybody_near() {
    let (mut room, priest) = new_priest(8, 40);
    let squires = [[3.0, 0.0], [-3.0, 0.0], [12.0, 0.0]].map(|place| room.foe("CSQUIRE", place));
    assert_eq!(room.pray(priest, CONSECRATION), 4);
    let images=["LITESEA0","LITESEA1","LITESEA3"].map(|name|room.file(name,SDF_FILE_IS_RGB));
    assert!(room.particles("PCOLLECT").iter().any(|p|images.contains(&room.model_slot_get_ptr(p.image().ptr()))
        && room.mem.get(p.width())==11.0 && room.mem.get(p.flags())&PART_CHAR_COLLISION_ON==0));
    assert_eq!(squires.map(|squire| room.lost(squire)), [4, 4, 0]);
    assert!(room.blessing(priest, BLESSING_REST) > 300);
    room.play(60);
    room.pick_rite(priest, CONSECRATION);
    assert!(!room.is_aiming(priest), "it has to rest");
}

#[test]
fn holy_bolt_reaches_a_distant_enemy_with_unchanged_damage_and_cost() {
    let (mut room, priest) = new_priest(1, 20);
    let enemy = room.foe("CSQUIRE", [0.0, 31.5]);
    assert_eq!(room.pray(priest, BOLT), 1);
    room.play(75);
    assert_eq!(room.lost(enemy), 4);
    assert!(room.particles("PHOLY").is_empty());
}

#[test]
fn holy_bolt_keeps_target_range_height_and_wall_limits() {
    let (mut room, priest) = new_priest(1, 20);
    let enemy = room.foe("CSQUIRE", [0.0, 31.5]);
    let args = [priest.ptr() as i32, BOLT, enemy.ptr() as i32];
    assert_eq!(room.call("IRITES.ISTARGET", &args), 1);
    room.mem.set(enemy.y(), 32.5);
    assert_eq!(room.call("IRITES.ISTARGET", &args), 0);
    room.mem.set(enemy.y(), 31.5);
    room.mem.set(enemy.z(), 6.5);
    assert_eq!(room.call("IRITES.ISTARGET", &args), 0);
    room.mem.set(enemy.z(), 0.0);
    // The original eight-part sampling would have missed this narrow wall.
    room.set_floor(6.0, |_, y| (y - 5.9).abs() < 0.8);
    assert_eq!(room.call("IRITES.ISTARGET", &args), 0);
    assert_eq!(room.pray(priest, BOLT), 0);
    assert_eq!(room.lost(enemy), 0);
}

#[test]
fn consecration_can_be_placed_farther_without_a_larger_circle() {
    let (mut room, priest) = new_priest(8, 40);
    let enemies = [[0.0, 10.0], [4.5, 10.0], [6.5, 10.0], [0.0, 3.0]]
        .map(|place| room.foe("CSQUIRE", place));
    room.pick_rite(priest, CONSECRATION);
    let player = priest.number() as i32;
    assert_eq!(room.aim_get(player, AIM_RANGE), 11000);
    room.aim_set(player, 3, 10000); // aim y, 10 feet from the priest
    room.play(2);
    room.push(SPECIAL_2);
    room.play(3);
    room.let_go(SPECIAL_2);
    room.play(2);
    assert_eq!(room.mem[priest.mana()], 16);
    assert_eq!(enemies.map(|enemy| room.lost(enemy)), [4, 4, 0, 0]);
    assert!(room.blessing(priest, BLESSING_REST) > 300);
}

#[test]
fn priest_support_aim_ranges_stay_original() {
    for (rite, range) in [(SANCTUARY, 6000), (WARD, 6000), (CLEANSE, 6000), (BLESS, 8000)] {
        let (mut room, priest) = new_priest(8, 40);
        room.pick_rite(priest, rite);
        assert_eq!(room.aim_get(priest.number() as i32, AIM_RANGE), range);
    }
}

#[test]
fn being_hurt_ends_it() {
    let (mut room, priest) = new_priest(1, 20);
    let enemy = room.foe("CSQUIRE", [0.0, 12.0]);
    room.pick_rite(priest, BOLT);
    assert!(room.is_aiming(priest));
    room.damage_character_by(enemy.number() as i32, priest.number() as i32, 1 << 16 | 5 << 8);
    room.play(2);
    assert!(!room.is_aiming(priest));
}

// ---- Elves

/// An Elf and an animal of this kind.  The variant is a part of the colors.
fn new_elf(script: &str, variant: u8, level: u8, stat: u8) -> (TestRoom, Character, Character) {
    let mut room = TestRoom::new();
    let elf = room.spawn_player([0.0, 0.0], ELF);
    room.stats(elf, level, stat);
    room.mem[elf.hits_max()] = 20;
    room.mem[elf.hits()] = 20;
    let animal = room.animal(script, variant, [0.0, 4.0]);
    (room, elf, animal)
}

impl TestRoom {
    fn animal(&mut self, script: &str, variant: u8, place: [f32; 2]) -> Character {
        let animal = self.spawn(script, place, TEAM_MONSTER, variant << 6);
        self.mem[animal.hits_max()] = 8;
        self.mem[animal.hits()] = 8;
        self.mem[animal.strength()] = 5;
        self.mem.set(animal.ai_timer(), 30000);
        animal
    }

    /// The nearest animal, which a tap is enough for.
    fn tame(&mut self, elf: Character, frames: u32) {
        self.push(SPECIAL_2);
        self.play(30);
        assert!(self.is_aiming(elf));
        self.let_go(SPECIAL_2);
        self.play(2 + frames);
        assert!(!self.is_aiming(elf));
    }

    fn is_friend_of(&self, animal: Character, elf: Character) -> bool {
        self.mem[animal.team()] == TEAM_GOOD && self.mem.get(animal.owner()) == elf.number()
    }
}

#[test]
fn elves_tame_animals() {
    let (mut room, elf, rat) = new_elf("CRAT", 0, 1, 20);
    assert_eq!(room.mem.item(elf.weapon(SPECIAL_2 as u32)), TAME);
    room.tame(elf, 20);
    assert!(!room.is_friend_of(rat, elf), "it takes a moment");
    room.play(20);
    assert!(room.is_friend_of(rat, elf));
    assert_eq!((room.mem[rat.hits_max()], room.mem[rat.hits()], room.mem[rat.strength()]), (11, 8, 10));

    room.mem[elf.level()] = 5;
    room.mem[elf.strength()] = 40;
    room.play(2);
    assert_eq!((room.mem[rat.hits_max()], room.mem[rat.strength()]), (15, 15), "it grows with the Elf");
}

#[test]
fn some_need_a_better_elf() {
    for (script, variant, level, stat, listens) in [
        ("CWUFF", 1, 4, 50, false),
        ("CWUFF", 1, 5, 20, true),
        ("CTRANCH", 0, 1, 10, true),
        ("CTRANCH", 1, 4, 50, false),
        ("CTRANCH", 1, 5, 20, true),
        ("CTRANCH", 2, 7, 50, false),
        ("CTRANCH", 2, 8, 35, true),
        ("CTRANCH", 3, 10, 50, false),
        ("CSQUIRE", 0, 10, 50, false),
    ] {
        let (mut room, elf, animal) = new_elf(script, variant, level, stat);
        room.tame(elf, 40);
        assert_eq!(room.is_friend_of(animal, elf), listens, "{script} {variant}");
    }
}

#[test]
fn nobody_may_disturb_them() {
    for is_elf in [true, false] {
        let (mut room, elf, rat) = new_elf("CRAT", 0, 1, 20);
        let enemy = room.foe("CSQUIRE", [30.0, 0.0]);
        room.tame(elf, 10);
        let (hurt, attacker) = if is_elf { (elf, enemy) } else { (rat, elf) };
        room.damage_character_by(attacker.number() as i32, hurt.number() as i32, 1 << 16 | 3 << 8);
        room.play(60);
        assert!(!room.is_friend_of(rat, elf));
    }
    let (mut room, elf, rat) = new_elf("CRAT", 0, 1, 20);
    room.tame(elf, 10);
    room.push(RIGHT);
    room.play(60);
    assert!(!room.is_friend_of(rat, elf), "the player changed their mind");
}

#[test]
fn another_companion_needs_a_second_time() {
    let (mut room, elf, rat) = new_elf("CRAT", 0, 1, 20);
    room.tame(elf, 40);
    assert!(room.is_friend_of(rat, elf));
    let wuff = room.animal("CWUFF", 0, [3.0, 0.0]);
    room.tame(elf, 36);
    assert!(room.is_friend_of(rat, elf) && !room.is_friend_of(wuff, elf));
    assert_eq!(room.tame_get(elf.number() as i32, TAME_COMPANION), rat.number() as i32);
    assert_eq!(room.tame_get(wuff.number() as i32,4),1,"pending selected animal remains calm through confirmation");
    room.tame(elf, 36);
    assert!(!room.is_friend_of(rat, elf) && room.is_friend_of(wuff, elf));
    assert_eq!(room.tame_get(elf.number() as i32, TAME_COMPANION), wuff.number() as i32);
    assert_eq!((room.mem[rat.team()], room.mem[rat.hits_max()], room.mem[rat.strength()]), (TEAM_NEUTRAL, 8, 5));
}

#[test]
fn a_tamed_tranch_follows() {
    let (mut room, elf, tranch) = new_elf("CTRANCH", 0, 5, 20);
    room.tame(elf, 40);
    assert!(room.is_friend_of(tranch, elf));
    room.mem.set(elf.x(), 40.0);
    room.mem.set(tranch.ai_timer(), 1);
    room.play(120);
    assert!(room.place(tranch)[X] > 5.0, "{:?}", room.place(tranch));
}

#[test]
fn tamed_lab_rat_resumes_ai_and_follows_elf_without_manual_timer_reset() {
    for initial_timer in [0, 30000] {
        let (mut room, elf, rat) = new_elf("CRAT", 1, 1, 20);
        room.mem.set(rat.ai_timer(), initial_timer);
        room.tame(elf, 40);
        assert!(room.is_friend_of(rat, elf), "lab rat is successfully tamed");
        assert!(room.mem.get(rat.ai_timer()) > 0, "lab rat must be scheduled after taming (initial timer {initial_timer})");
        let initial = room.place(rat);
        room.mem.set(elf.x(), 40.0);
        room.play(120);
        let end = room.place(rat);
        assert!(end[0] > initial[0] + 5.0, "timer {initial_timer}: {initial:?} -> {end:?}; target {} state {} timer {}", room.mem.get(rat.target()), room.mem[rat.ai_state()], room.mem.get(rat.ai_timer()));
    }
}

#[test]
fn tamed_lab_rat_follows_its_elf_in_duo() {
    let (mut room, elf, rat) = new_elf("CRAT", 1, 1, 20);
    room.object.global_spawn_class = SOLDIER;
    let other = room.spawn("CPLAYER", [0.0, 12.0], TEAM_GOOD, 0);
    room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2, other.number());
    room.input.player_device_type[1] = PLAYER_DEVICE_JOYSTICK_1;
    room.mem[other.hits_max()] = 80;
    room.mem[other.hits()] = 80;
    room.mem.set(other.ai_timer(), 0);
    room.tame(elf, 40);
    assert!(room.is_friend_of(rat, elf));
    room.mem.set(elf.x(), 35.0);
    room.play(120);
    assert!(room.place(rat)[X] > 5.0, "lab rat should follow its Elf, not the nearby second hero; position {:?}, target {}", room.place(rat), room.mem.get(rat.target()));
}

#[test]
fn gray_and_white_rats_follow_either_elf_in_actual_duo_split() {
    for variant in [0,1] {
        for player in [0usize,1] {
            let (mut room,elf,rat)=new_elf("CRAT",variant,1,20);
            room.object.global_spawn_class=SOLDIER;
            let other=room.spawn("CPLAYER",[0.,12.],TEAM_GOOD,0);
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER+u32::from((1-player)as u16)*2,other.number());
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER+u32::from(player as u16)*2,elf.number());
            room.input.player_device_type=[PLAYER_DEVICE_KEYBOARD,PLAYER_DEVICE_JOYSTICK_1,0,0];
            room.input.player_device_controls_active[1]=1;
            room.mem[other.hits_max()]=80;room.mem[other.hits()]=80;room.mem.set(other.ai_timer(),0);
            room.engine.play_game_active=true;
            room.display.screen_x=1280;room.display.screen_y=720;
            room.display.virtual_x=533.3333;room.display.virtual_y=300.;
            room.split.is_wanted=true;room.split_update();
            assert!(room.split.is_on());
            room.tame_set(i32::from(elf.number()),1,i32::from(rat.number()));
            room.play(40);
            assert!(room.is_friend_of(rat,elf),"variant {variant}, player {player}: not captured");
            let start=room.place(rat);
            room.mem.set(elf.x(),35.);
            room.play(120);
            let end=room.place(rat);
            assert!(end[0]>start[0]+5.,"variant {variant}, player {player}: {start:?} -> {end:?}, state {}, timer {}",room.mem[rat.ai_state()],room.mem.get(rat.ai_timer()));
        }
    }
}

#[test]
fn elf_tame_reach_is_doubled_for_aim_and_actual_capture() {
    for (distance, allowed) in [(5.5, true), (11.5, true), (12.5, false)] {
        let (mut room, elf, rat) = new_elf("CRAT", 0, 1, 20);
        room.mem.set(rat.y(), distance);
        room.mem.set(rat.goto_y(), distance);
        assert_eq!(room.tame_get(elf.number() as i32, 3), 12000);
        assert_eq!(room.can_tame(elf.number() as i32, rat.number() as i32), allowed);
        room.push(SPECIAL_2);
        room.play(30);
        assert!(room.is_aiming(elf));
        assert_eq!(room.aim_get(elf.number() as i32, 1), 12000);
        room.let_go(SPECIAL_2);
        room.play(45);
        assert_eq!(room.is_friend_of(rat, elf), allowed, "at {distance} feet");
        assert_eq!(
            room.tame_get(elf.number() as i32, 2),
            if allowed { rat.number() as i32 } else { MAX_CHARACTER as i32 }
        );
    }
}

fn pet_window(room: &mut TestRoom, player: usize) -> Window {
    let script = room.file("WSTATUS", SDF_FILE_IS_RUN);
    Window::from_ptr(room.obj_spawn(WINDOW, 0.0, 0.0, player as f32, script, 65535)).unwrap()
}

fn pet_height(room: &mut TestRoom, window: Window) -> f32 {
    room.call_as(window.ptr(), "WSTATUS.HEIGHT", &[window.ptr() as i32]);
    room.script.return_float
}

fn assert_closed_pet_height(room: &mut TestRoom, window: Window) {
    let binding = room.mem.get(window.binding());
    let hero = Character::nth(u32::from(binding));
    let mana = if room.mem[hero.mana_max()] > 0 { 1 } else { 0 };
    let ammo = room.call("WSTATUS.AMMOROWS", &[hero.ptr() as i32]);
    let expected = 2.75 + (mana + ammo) as f32 * 1.25;
    assert!((pet_height(room, window) - expected).abs() < 0.01,
        "companion does not increase the player HUD; XP and real resources determine its height");
}

#[test]
fn elf_pet_hud_tracks_living_companion_and_switches() {
    let (mut room, elf, rat) = new_elf("CRAT", 0, 1, 20);
    let window = pet_window(&mut room, 0);
    assert_closed_pet_height(&mut room, window);
    room.tame(elf, 40);
    assert_eq!(room.tame_get(elf.number() as i32, 2), rat.number() as i32);
    assert_closed_pet_height(&mut room, window);
    room.mem[rat.hits()] = 4;
    room.play(2);
    assert_eq!(room.mem[rat.hits()], 4);
    let wuff = room.animal("CWUFF", 0, [3.0, 0.0]);
    assert!(room.can_tame(elf.number() as i32, wuff.number() as i32), "candidate starts in reach");
    room.tame(elf, 50);
    assert_eq!(room.tame_get(elf.number() as i32, 2), rat.number() as i32);
    room.tame(elf, 50);
    assert_eq!(
        room.tame_get(elf.number() as i32, 2),
        wuff.number() as i32,
        "switch: elf {:?}, wuff {:?}, target {}, hp {}",
        room.place(elf),
        room.place(wuff),
        room.mem.get(wuff.target()),
        room.mem[wuff.hits()]
    );
    room.mem[wuff.hits()] = 0;
    assert_eq!(room.tame_get(elf.number() as i32, 2), MAX_CHARACTER as i32);
    assert_closed_pet_height(&mut room, window);
}

#[test]
fn companion_and_ammo_are_independent_in_mixed_local_players() {
    for count in [1usize, 2, 4] {
        let mut room = TestRoom::new();
        let mut players = Vec::new();
        let mut windows = Vec::new();
        for i in 0..count {
            let class = [ELF, 3, SOLDIER, 3][i];
            room.object.global_spawn_class = class;
            let hero = room.spawn("CPLAYER", [i as f32 * 16.0, -6.0], TEAM_GOOD, 0);
            room.stats(hero, 10, 50);
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, hero.number());
            room.input.player_device_type[i] = PLAYER_DEVICE_JOYSTICK_1 + i as u8;
            room.input.player_device_controls_active[i] = 1;
            players.push(hero);
            windows.push(pet_window(&mut room, i));
        }
        let elf = players[0];
        room.equip(elf, LEFT, 288);
        room.mem.set_item(elf.item(8), 13);
        let rat = room.animal("CRAT", 0, [0.0, 4.0]);
        room.display.map_side_xy = [1.0, 0.0];
        room.input.player_device_button_pressed[0][SPECIAL_2 as usize] = true;
        for _ in 0..30 {
            room.character_local_player_control();
            room.run(1);
        }
        assert!(room.is_aiming(elf));
        room.input.player_device_button_unpressed[0][SPECIAL_2 as usize] = true;
        for _ in 0..42 {
            room.character_local_player_control();
            room.run(1);
        }
        assert_eq!(room.tame_get(elf.number() as i32, TAME_COMPANION), rat.number() as i32);
        assert_eq!(room.call_as(windows[0].ptr(), "WSTATUS.COMPANIONCOUNT", &[elf.ptr() as i32]), 1);
        assert_eq!(room.call("WSTATUS.AMMOROWS", &[elf.ptr() as i32]), 1);
        let arrows = room.call("WSTATUS.ARROWAMMO", &[elf.ptr() as i32]);
        assert!(arrows >= 7);
        assert_closed_pet_height(&mut room, windows[0]);
        for i in 1..count {
            let hero = players[i];
            let window = windows[i];
            room.mem.set(hero.money(), 1000);
            room.call_as(window.ptr(), "PSHOP.SETUPSHOPINVENTORY", &[window.ptr() as i32, 14]);
            let helper = Character::from_ptr(room.call_as(
                window.ptr(),
                "WSTATUS.BUYCOMPANION",
                &[window.ptr() as i32, hero.ptr() as i32, 0],
            ) as Ptr)
            .expect("real companion purchase");
            assert_eq!(room.mem.get(helper.owner()), hero.number());
            assert_eq!(room.call_as(window.ptr(), "WSTATUS.COMPANIONCOUNT", &[hero.ptr() as i32]), 1);
            if i == 2 {
                assert!(!room.ammo_set(hero.ptr() as i32, 0, 20));
                assert_eq!(room.call("WSTATUS.AMMOROWS", &[hero.ptr() as i32]), 0);
            } else {
                room.equip(hero, RIGHT, if i == 1 { 8 } else { 304 });
                assert!(room.ammo_set(hero.ptr() as i32, 0, 20));
                assert_eq!(room.call("WSTATUS.AMMOROWS", &[hero.ptr() as i32]), 1);
                let before = room.ammo_get(hero.ptr() as i32, 0);
                room.mem[helper.hits()] = 0;
                assert_eq!(room.call_as(window.ptr(), "WSTATUS.COMPANIONCOUNT", &[hero.ptr() as i32]), 0);
                assert_eq!(room.ammo_get(hero.ptr() as i32, 0), before);
            }
        }
        room.mem[rat.hits()] = 0;
        assert_eq!(room.call_as(windows[0].ptr(), "WSTATUS.COMPANIONCOUNT", &[elf.ptr() as i32]), 0);
        assert_eq!(room.call("WSTATUS.ARROWAMMO", &[elf.ptr() as i32]), arrows);
    }
}

#[test]
fn companion_side_panel_does_not_change_player_stats_height() {
    let (mut room, elf, rat) = new_elf("CRAT", 0, 1, 20);
    let window = pet_window(&mut room, 0);
    room.tame(elf, 40);
    assert_eq!(room.tame_get(elf.number() as i32, TAME_COMPANION), rat.number() as i32);
    assert_eq!(room.call_as(window.ptr(), "WSTATUS.COMPANIONCOUNT", &[elf.ptr() as i32]), 1);
    assert_closed_pet_height(&mut room, window);
    room.mem[elf.mana()] = 6;
    room.mem[elf.mana_max()] = 8;
    assert_closed_pet_height(&mut room, window);
    room.call_as(window.ptr(), "WSTATUS.SHOWPAGE", &[window.ptr() as i32, 1]);
    assert!((pet_height(&mut room, window) - 8.75).abs() < 0.01);
    room.mem[rat.hits()] = 0;
    assert_eq!(room.call_as(window.ptr(), "WSTATUS.COMPANIONCOUNT", &[elf.ptr() as i32]), 0);
    assert!((pet_height(&mut room, window) - 8.75).abs() < 0.01);
}

#[test]
fn companion_side_panel_opens_real_purchased_helpers_and_closes_when_dead() {
    use crate::ui::focus::Action;
    let mut room = TestRoom::new();
    let hero = room.spawn_player([0.0, 0.0], SOLDIER);
    room.stats(hero, 5, 50);
    room.mem.set(hero.money(), 1000);
    let window = pet_window(&mut room, 0);
    room.call_as(window.ptr(), "PSHOP.SETUPSHOPINVENTORY", &[window.ptr() as i32, 14]);
    let squire = Character::from_ptr(room.call_as(
        window.ptr(),
        "WSTATUS.BUYCOMPANION",
        &[window.ptr() as i32, hero.ptr() as i32, 0],
    ) as Ptr)
    .expect("native purchase");
    let apprentice = Character::from_ptr(room.call_as(
        window.ptr(),
        "WSTATUS.BUYCOMPANION",
        &[window.ptr() as i32, hero.ptr() as i32, 1],
    ) as Ptr)
    .expect("native purchase");
    assert_eq!(room.mem.get(hero.money()), 600);
    for helper in [squire, apprentice] {
        assert_eq!(room.mem.get(helper.owner()), hero.number());
    }
    assert_eq!(room.call_as(window.ptr(), "WSTATUS.COMPANIONCOUNT", &[hero.ptr() as i32]), 2);
    room.call_as(window.ptr(), "WSTATUS.CLOSEPANELS", &[window.ptr() as i32]);
    room.input.player_device_type[0] = PLAYER_DEVICE_JOYSTICK_1;
    room.input.mouse_is_elsewhere = true;
    room.engine.play_game_active = true;
    room.call_as(window.ptr(), "WSTATUS.OPENPANELS", &[window.ptr() as i32, hero.ptr() as i32]);
    room.windows_update();
    let first = Character::from_ptr(room.call_as(window.ptr(), "WBAG.HELPER", &[hero.ptr() as i32, 0]) as Ptr)
        .expect("first listed helper");
    assert!(
        room.action_at_widget_for_test(0, window.ptr(), 700, Action::Confirm),
        "side panel is a focusable shortcut"
    );
    let script = room.file("WSTATUS", SDF_FILE_IS_RUN);
    room.fast_run_script(script, FAST_FUNCTION_REFRESH, window.ptr());
    let helper_window = room.object.main_window_order[..room.object.main_used_window_count as usize]
        .iter()
        .copied()
        .map(|number| Window::nth(number as u32))
        .find(|candidate| room.mem.get(candidate.binding()) == first.number())
        .unwrap_or_else(|| {
            panic!(
                "real helper inventory for {}, active windows {:?}",
                first.number(),
                room.object.main_window_order[..room.object.main_used_window_count as usize]
                    .iter()
                    .map(|&n| (n, room.mem.get(Window::nth(n as u32).binding())))
                    .collect::<Vec<_>>()
            )
        });
    room.mem[first.hits()] = 0;
    let script = room.file("WHELPER", SDF_FILE_IS_RUN);
    room.fast_run_script(script, FAST_FUNCTION_REFRESH, helper_window.ptr());
    assert!(!room.object.main_window_order[..room.object.main_used_window_count as usize]
        .contains(&(helper_window.number())));
    assert_eq!(room.call_as(window.ptr(), "WSTATUS.COMPANIONCOUNT", &[hero.ptr() as i32]), 1);
}

#[test]
fn elf_pet_hud_in_independent_local_viewports() {
    use crate::{graphics::gl, playtest};
    let mut room = TestRoom::new();
    let mut heroes = Vec::new();
    let mut pets = Vec::new();
    let mut windows = Vec::new();
    for (i, [x, y]) in [[-25.0, -25.0], [25.0, -25.0], [-25.0, 25.0], [25.0, 25.0]].into_iter().enumerate() {
        room.object.global_spawn_class = ELF;
        let hero = room.spawn("CPLAYER", [x, y], TEAM_GOOD, 0);
        room.mem.set_str(hero.name().ptr(), &format!("Elf {}", i + 1));
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, hero.number());
        room.input.player_device_type[i] = PLAYER_DEVICE_JOYSTICK_1 + i as u8;
        room.input.player_device_controls_active[i] = 1;
        room.stats(hero, 5, 30);
        let pet = room.animal("CRAT", 0, [x, y + 10.0]);
        heroes.push(hero);
        pets.push(pet);
        windows.push(pet_window(&mut room, i));
    }
    let capture = std::env::var_os("ELF_HUD_CAPTURE").is_some();
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("elf-hud-native");
    if capture {
        std::fs::create_dir_all(&output).unwrap();
        let inputs = output.join("inputs.txt");
        let frames = output.join("frames.txt");
        std::fs::write(&inputs, "seed 17\n999 end\n").unwrap();
        playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
        room.engine.play_game_active = true;
        assert!(room.display_setup((1280, 720), false));
        room.display_load_all_textures();
        playtest::stop_recording_for_benchmark();
    }
    let picture = |room: &mut TestRoom, name: &str| {
        if !capture {
            return;
        }
        gl::skip(false);
        room.mem.slice_mut(COLOR_TEMP, 3).copy_from_slice(&[40, 40, 40]);
        room.display_clear_buffers();
        room.gl_load_matrix(WINDOW_CAMERA_MATRIX);
        display_zbuffer_off();
        display_texture_on();
        display_blend_trans();
        display_cull_on();
        room.windows_update();
        playtest::drawing::save_picture(output.join(name).to_str().unwrap()).unwrap();
        gl::skip(true);
    };
    room.engine.play_game_active = true;
    room.display.screen_x = 1280;
    room.display.screen_y = 720;
    room.display.virtual_x = 533.3333;
    room.display.virtual_y = 300.0;
    room.split.is_wanted = true;
    room.split_update();
    assert!(room.split.is_on());
    picture(&mut room, "four-before.bmp");
    for buttons in &mut room.input.player_device_button_pressed {
        buttons[SPECIAL_2 as usize] = true;
    }
    room.play(30);
    for i in 0..4 {
        assert!(room.is_aiming(heroes[i]), "player {i} aiming");
        room.input.player_device_button_unpressed[i][SPECIAL_2 as usize] = true;
    }
    room.play(45);
    for i in 0..4 {
        assert!(room.is_friend_of(pets[i], heroes[i]), "player {i} tame");
        assert_eq!(room.tame_get(heroes[i].number() as i32, 2), pets[i].number() as i32);
        assert_closed_pet_height(&mut room, windows[i]);
        room.mem[pets[i].hits()] = [12, 9, 6, 3][i].min(room.mem[pets[i].hits_max()]);
    }
    room.input.mouse_is_elsewhere = true;
    picture(&mut room, "four-after.bmp");
    // Each local panel belongs to its own Elf. Only the first player's pet dies.
    room.mem[pets[0].hits()] = 0;
    assert_closed_pet_height(&mut room, windows[0]);
    for &window in windows.iter().skip(1) {
        assert_closed_pet_height(&mut room, window);
    }
    picture(&mut room, "four-death.bmp");
    // Two players, then one, using the same actual status windows.
    for i in [3usize, 0] {
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, MAX_CHARACTER);
        room.obj_destroy(windows[i].ptr());
    }
    room.split_update();
    assert!(room.split.is_on());
    picture(&mut room, "two-after.bmp");
    room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2 * 2, MAX_CHARACTER);
    room.obj_destroy(windows[2].ptr());
    room.split_update();
    assert!(!room.split.is_on());
    picture(&mut room, "one-after.bmp");
    room.mem[heroes[1].mana()] = 5;
    room.mem[heroes[1].mana_max()] = 8;
    picture(&mut room, "one-mana-after.bmp");
    room.call_as(windows[1].ptr(), "WSTATUS.SHOWPAGE", &[windows[1].ptr() as i32, 1]);
    picture(&mut room, "one-expanded-after.bmp");
}

const AIM_RANGE: i32 = 1;
const TAME_COMPANION: i32 = 2;
const TAME_REACH: i32 = 3;

#[test]
fn tame_reaches_twice_as_far_but_not_through_walls() {
    for (distance, listens) in [(11.8, true), (12.2, false)] {
        let (mut room, elf, rat) = new_elf("CRAT", 0, 1, 20);
        room.mem.set(rat.y(), distance);
        room.mem.set(rat.goto_y(), distance);
        assert_eq!(room.can_tame(elf.number() as i32, rat.number() as i32), listens);
        assert_eq!(room.tame_get(elf.number() as i32, TAME_REACH), 12000);
        room.push(SPECIAL_2);
        room.play(20);
        assert_eq!(room.aim_get(elf.number() as i32, AIM_RANGE), 12000);
        room.let_go(SPECIAL_2);
        room.play(42);
        assert_eq!(room.is_friend_of(rat, elf), listens);
    }

    let (mut room, elf, rat) = new_elf("CRAT", 0, 1, 20);
    room.mem.set(rat.y(), 11.8);
    room.mem.set(rat.goto_y(), 11.8);
    room.set_floor(8.0, |_, y| (y - 8.0).abs() < 0.65);
    assert!(!room.can_tame(elf.number() as i32, rat.number() as i32));
    room.tame(elf, 40);
    assert!(!room.is_friend_of(rat, elf));
}

#[test]
fn each_local_elf_only_sees_their_living_companion() {
    for count in [1, 2, 4] {
        let mut room = TestRoom::new();
        let mut pairs = Vec::new();
        for player in 0..count {
            let x = (player as f32 - (count - 1) as f32 / 2.0) * 20.0;
            room.object.global_spawn_class = ELF;
            let elf = room.spawn("CPLAYER", [x, -6.0], TEAM_GOOD, 0);
            room.stats(elf, 10, 50);
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + player as u32 * 2, elf.number());
            room.input.player_device_type[player] = PLAYER_DEVICE_KEYBOARD + player as u8;
            room.input.player_device_controls_active[player] = 1;
            let rat = room.animal("CRAT", 0, [x, 5.0]);
            pairs.push((elf, rat));
        }
        room.display.map_side_xy = [1.0, 0.0];
        for (elf, _) in &pairs {
            assert_eq!(room.tame_get(elf.number() as i32, TAME_COMPANION), MAX_CHARACTER as i32);
        }
        for buttons in room.input.player_device_button_pressed.iter_mut().take(count) {
            buttons[SPECIAL_2 as usize] = true;
        }
        for _ in 0..30 {
            room.character_local_player_control();
            room.run(1);
        }
        for (elf, _) in &pairs {
            assert_eq!(room.aim_get(elf.number() as i32, AIM_RANGE), 12000);
        }
        for buttons in room.input.player_device_button_unpressed.iter_mut().take(count) {
            buttons[SPECIAL_2 as usize] = true;
        }
        for _ in 0..42 {
            room.character_local_player_control();
            room.run(1);
        }

        for (player, (elf, pet)) in pairs.iter().enumerate() {
            assert!(room.is_friend_of(*pet, *elf), "player {player}");
            assert_eq!(room.tame_get(elf.number() as i32, TAME_COMPANION), pet.number() as i32);
            room.mem[pet.hits()] = 3 + player as u8;
            assert_eq!(room.tame_get(elf.number() as i32, TAME_COMPANION), pet.number() as i32);
        }
        // Owner loss and death must remove the panel, not point to a stale slot.
        let (elf, pet) = pairs[0];
        room.mem.set(pet.owner(), MAX_CHARACTER);
        assert_eq!(room.tame_get(elf.number() as i32, TAME_COMPANION), MAX_CHARACTER as i32);
        room.mem.set(pet.owner(), elf.number());
        room.mem[pet.hits()] = 0;
        assert_eq!(room.tame_get(elf.number() as i32, TAME_COMPANION), MAX_CHARACTER as i32);
        for (elf, pet) in pairs.iter().skip(1) {
            assert_eq!(room.tame_get(elf.number() as i32, TAME_COMPANION), pet.number() as i32);
        }
    }
}

#[test]
fn elf_pet_survives_native_room_transfer_without_duplication() {
    let (mut room, elf, rat) = new_elf("CRAT", 0, 5, 30);
    let window = pet_window(&mut room, 0);
    room.tame(elf, 40);
    assert!(room.is_friend_of(rat, elf));
    let original_hits = 4;
    room.mem[rat.hits()] = original_hits;
    assert_closed_pet_height(&mut room, window);
    room.call("MAPGEN.SETUP", &[]);
    room.call("MAPGEN.SETCURRENTROOM", &[0]);
    // This is a campaign transfer, not the transactional Castle Arena.
    let arena = room.file("ARENA000", SDF_FILE_IS_SRF) as i32;
    let destination = super::forest_tests::neighbors(&room, 0)
        .into_iter()
        .find(|next| room.map_get(*next, MAP_ROOM_SRF) != Some(arena))
        .expect("a real campaign exit from Castle");
    for next in [destination, 0, destination, 0] {
        room.call("CDOOR.CHANGEROOM", &[next, 0]);
        assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(next));
        assert!(room.is_friend_of(rat, elf));
        assert_eq!(room.mem[rat.hits()], original_hits);
        assert_eq!(room.tame_get(elf.number() as i32, TAME_COMPANION), rat.number() as i32);
        assert_closed_pet_height(&mut room, window);
        let owned = (0..MAX_CHARACTER as u32)
            .map(Character::nth)
            .filter(|&animal| room.is_alive(animal) && room.is_friend_of(animal, elf))
            .count();
        assert_eq!(owned, 1, "room transfer shouldn't multiply the companion");
    }
    room.mem[rat.hits()] = 0;
    assert_eq!(room.tame_get(elf.number() as i32, TAME_COMPANION), MAX_CHARACTER as i32);
    assert_closed_pet_height(&mut room, window);
}

#[test]
fn tamed_elf_pet_and_inventory_are_restored_after_arena_return_on_next_frame() {
    let (mut room, elf, rat) = new_elf("CRAT", 0, 5, 30);
    room.tame(elf, 40);
    assert!(room.is_friend_of(rat, elf));
    room.call("MAPGEN.SETUP", &[]);
    room.call("MAPGEN.SETCURRENTROOM", &[0]);
    room.mem[rat.hits()] = 4;
    room.mem.set_item(rat.item(0), 1552);
    room.mem.set_item(rat.item(1), 34);
    room.mem.set_item(elf.item(0), 124);
    let owner = room.mem.get(rat.owner());
    let original_hits = room.mem[rat.hits()];
    let original_bag = [room.mem.item(rat.item(0)), room.mem.item(rat.item(1))];
    let original_elf_item = room.mem.item(elf.item(0));
    let destination = super::arena_gate_tests::training_entry(&mut room, elf);
    assert!(room.arena_training.active());
    assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(destination));
    assert!(room.is_friend_of(rat, elf));
    assert_eq!(room.mem.get(rat.owner()), owner);
    assert_eq!(room.tame_get(elf.number() as i32, TAME_COMPANION), rat.number() as i32);
    // Practice-only damage, ownership and item changes must never leak into the campaign.
    room.mem[rat.hits()] = 1;
    room.mem.set(rat.owner(), MAX_CHARACTER);
    room.mem.set_item(rat.item(0), 0);
    room.mem.set_item(rat.item(1), 0);
    room.mem.set_item(elf.item(0), 0);
    room.call("CDOOR.CHANGEROOM", &[0, 0]);
    assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(destination), "rollback waits for the game update");
    assert!(room.arena_training.active());
    room.run(1);
    assert_eq!(room.map_get(0, MAP_ROOM_CURRENT), Some(0));
    assert!(!room.arena_training.active());
    assert!(room.is_alive(rat) && room.is_friend_of(rat, elf));
    assert_eq!(room.mem.get(rat.owner()), owner);
    assert_eq!(room.mem[rat.hits()], original_hits);
    assert_eq!([room.mem.item(rat.item(0)), room.mem.item(rat.item(1))], original_bag);
    assert_eq!(room.mem.item(elf.item(0)), original_elf_item);
    assert_eq!(room.tame_get(elf.number() as i32, TAME_COMPANION), rat.number() as i32);
    let owned = (0..MAX_CHARACTER as u32)
        .map(Character::nth)
        .filter(|&animal| room.is_alive(animal) && room.is_friend_of(animal, elf))
        .count();
    assert_eq!(owned, 1);
}

#[test]
fn elf_tame_does_not_reach_across_a_thin_wall() {
    let (mut room, elf, rat) = new_elf("CRAT", 0, 1, 20);
    room.mem.set(rat.y(), 11.8);
    room.mem.set(rat.goto_y(), 11.8);
    // Less than a foot and between the former one-foot sampling points.
    room.set_floor(8.0, |_, y| (y - 8.5).abs() < 0.20);
    assert!(!room.can_tame(elf.number() as i32, rat.number() as i32));
    room.tame(elf, 40);
    assert!(!room.is_friend_of(rat, elf));
}

// ---- Druids

const WOLF: u8 = 1;
const SPIDER: u8 = 2;
const BEAR: u8 = 3;
const BAT: u8 = 4;
const DRACO: u8 = 5;

const SHAPE_JUMP: i32 = 2;
const SHAPE_REST: i32 = 4;

fn new_druid(strength: u8) -> (TestRoom, Character) {
    let mut room = TestRoom::new();
    let druid = room.spawn_player([0.0, 0.0], DRUID);
    room.stats(druid, 1, strength);
    room.mem[druid.hits_max()] = 50;
    room.mem[druid.hits()] = 50;
    room.play(5);
    (room, druid)
}

/// It looks to the enemies at `[0.0, y]`.
fn new_animal(shape: u8) -> (TestRoom, Character) {
    let (mut room, druid) = new_druid(50);
    room.pick_shape(druid, shape);
    room.play(12);
    assert_eq!(room.mem[druid.chosen()], shape);
    room.mem.set(druid.spin(), 16384);
    room.play(1);
    (room, druid)
}

impl TestRoom {
    fn pick_shape(&mut self, druid: Character, shape: u8) {
        self.push(SPECIAL_2);
        self.play(16);
        assert_eq!(self.wheel_is(druid, WHEEL_SECTORS), 5);
        self.wheel_set(druid.number() as i32, WHEEL_PICKED, shape as i32);
        self.let_go(SPECIAL_2);
        self.play(2);
        assert_eq!(self.wheel_is(druid, WHEEL_SECTORS), 0);
    }

    fn click(&mut self, button: u8) {
        self.push(button);
        self.play(2);
        self.let_go(button);
        self.play(1);
    }

    fn is_flying(&self, druid: Character) -> bool {
        self.shape_get(druid.number() as i32, SHAPE_JUMP) == 1
    }

    fn height_of(&self, ch: Character) -> f32 {
        self.mem.get(ch.z())
    }
}

#[test]
fn druids_begin_without_mana() {
    let mut room = TestRoom::new();
    let druid = room.spawn_player([0.0, 0.0], DRUID);
    assert_eq!(room.mem.item(druid.weapon(SPECIAL_2 as u32)), SHAPE);
    assert_eq!(room.mem[druid.mana_max()], 0);
    assert!(room.mem[druid.strength()] >= 13, "enough for the wolf");
    room.mem[druid.mana_max()] = 5;
    room.play(2);
    assert_eq!(room.mem[druid.mana_max()], 0);
}

#[test]
fn a_tap_makes_a_human_again() {
    let (mut room, druid) = new_druid(50);
    let model = room.mem.u32(druid.base_model().ptr());
    room.pick_shape(druid, WOLF);
    assert_eq!(room.mem[druid.chosen()], 0, "it takes a moment");
    room.play(12);
    assert_eq!(room.mem[druid.chosen()], WOLF);
    assert_ne!(room.mem.u32(druid.base_model().ptr()), model);

    room.click(SPECIAL_2);
    room.play(12);
    assert_eq!(room.mem[druid.chosen()], 0);
    assert_eq!(room.mem.u32(druid.base_model().ptr()), model);
    assert!(room.shape_get(druid.number() as i32, SHAPE_REST) > 150);
    room.pick_shape(druid, WOLF);
    room.play(12);
    assert_eq!(room.mem[druid.chosen()], 0, "too early");
}

#[test]
fn shapes_need_strength() {
    let (mut room, druid) = new_druid(24);
    for (shape, result) in [(BEAR, 0), (SPIDER, SPIDER), (DRACO, SPIDER)] {
        room.pick_shape(druid, shape);
        room.play(50);
        assert_eq!(room.mem[druid.chosen()], result);
    }
}

#[test]
fn being_hurt_stops_the_change() {
    let (mut room, druid) = new_druid(50);
    room.pick_shape(druid, BEAR);
    room.mem[druid.hits()] -= 1;
    room.play(20);
    assert_eq!(room.mem[druid.chosen()], 0);
}

#[test]
fn shapes_change_armor_and_end_with_the_life() {
    let (mut room, druid) = new_druid(50);
    let armor = room.mem[druid.defense(0)];
    room.pick_shape(druid, BEAR);
    room.play(12);
    assert_eq!(room.mem[druid.defense(0)], armor + 2);
    room.mem[druid.hits()] = 0;
    room.play(3);
    assert_eq!(room.mem[druid.chosen()], BEAR);
    room.mem[druid.hits()] = 20;
    room.play(2);
    assert_eq!((room.mem[druid.chosen()], room.mem[druid.defense(0)]), (0, armor));
}

/// How much the enemy, a friend and another enemy lose, after some frames.
fn strike(shape: u8, button: u8, foe: [f32; 2], other: [f32; 2]) -> [u8; 3] {
    let (mut room, _) = new_animal(shape);
    let [enemy, second] = [foe, other].map(|place| room.foe("CSQUIRE", place));
    let friend = room.spawn("CSQUIRE", [0.5, 1.5], TEAM_GOOD, 0);
    room.mem.set(friend.ai_timer(), 0);
    room.click(button);
    room.play(45);
    [enemy, friend, second].map(|ch| room.lost(ch))
}

#[test]
fn druid_r3_wolf_contact_and_authored_cadence() {
    // Pounce covers almost four feet in its five airborne approach ticks.
    // Keep a real hostile Squire, but begin outside the combined body hulls
    // until the authored strike. A body stun is not animation-frame skipping.
    for (button, action, contact, distance) in [(LEFT, ACTION_BASH_LEFT, 15, 6.4), (RIGHT, ACTION_BASH_RIGHT as u8, 11, 3.0)] {
        let (mut room, druid) = new_animal(WOLF);
        room.mem[druid.dexterity()] = 50;
        room.mem[druid.enchant_flags()] |= ENCHANT_FLAG_HASTE;
        let enemy = room.foe("CSQUIRE", [0.0, distance]);
        let hero_hp = room.mem[druid.hits()];
        let model = room.model_slot_get_ptr(druid.base_model().ptr());
        let first = room.mem.u16(model + 6 + u32::from(action) * 2);
        room.push(button);
        room.play(1);
        room.let_go(button);
        assert_eq!(room.mem[druid.action()], action);
        assert_eq!(room.mem.get(druid.frame()), first);
        for age in 1..=contact {
            room.play(1);
            assert_eq!(room.mem[druid.hits()], hero_hp,
                "button {button} age {age}: interrupted by actual body collision {:?}; hero {:?}, foe {:?}",
                room.damage.hostile_contact_last[enemy.number() as usize], room.place(druid), room.place(enemy));
            assert_eq!(room.mem[druid.action()], action, "button {button} age {age}: authored action must remain active");
            assert_eq!(room.mem.get(druid.frame()), first + age, "button {button} age {age}: no DEX/Haste frame skipping");
            if age < contact {
                assert_eq!(room.lost(enemy), 0, "no early damage before the visible strike");
            }
        }
        assert!(room.lost(enemy) > 0, "visual contact must actually damage the target");
    }
}

#[test]
fn animals_bite() {
    let behind = [0.0, -3.0];
    assert_eq!(strike(WOLF, LEFT, [0.0, 4.0], behind), [2 + 5 + 2 + 1, 0, 0]);
    assert_eq!(strike(WOLF, RIGHT, [0.0, 3.0], behind), [2 + 5, 0, 0]);
    assert_eq!(strike(SPIDER, LEFT, [0.0, 4.0], behind), [1 + 5 + 1, 0, 0]);
    assert_eq!(strike(BAT, LEFT, [0.0, 3.0], behind), [1 + 5 + 2, 0, 0]);
    assert_eq!(strike(DRACO, LEFT, [0.0, 4.0], behind), [3 + 5 + 2, 0, 0]);
}

#[test]
fn druid_breaks_native_statues_but_not_decorative_guardians() {
    let (mut room, _) = new_animal(BEAR);
    let statue = room.spawn("CSTATUE", [0.0, 3.5], TEAM_NEUTRAL, 0);
    let decorative = room.spawn("CDWFSTAT", [2.8, 3.2], TEAM_NEUTRAL, 0);
    let initial = room.mem[statue.hits()];
    room.click(LEFT);
    room.play(45);
    assert!(!room.is_alive(statue) || room.mem[statue.hits()] < initial, "real breakable statue must take a native strike");
    for _ in 0..5 {
        if !room.is_alive(statue) { break; }
        room.click(LEFT);
        room.play(45);
    }
    assert!(!room.is_alive(statue), "CSTATUE must shatter using its unmodified native Event");
    assert!(room.is_alive(decorative));
    assert_eq!(room.mem[decorative.hits()], 255);
}

#[test]
fn druid_ally_contact_knocks_without_damage_or_stealing_enemy_hit() {
    let (mut room, _) = new_animal(WOLF);
    room.object.global_spawn_class = SOLDIER;
    let ally = room.spawn("CPLAYER", [0.8, 2.8], TEAM_GOOD, 0);
    room.mem.set(ally.ai_timer(), 0);
    let hp = room.mem[ally.hits()];
    let wounds = room.mem[ally.hits_tapped()];
    let enemy = room.foe("CSQUIRE", [-0.8, 3.7]);
    room.click(RIGHT);
    room.play(14);
    assert_eq!(room.mem[ally.hits()], hp, "friendly impact must deal zero HP damage");
    assert_eq!(room.mem[ally.hits_tapped()], wounds);
    assert!(room.mem.get(ally.damage_timer()) > 0, "ally must receive a native hit reaction");
    assert!(room.lost(enemy) > 0, "an ally in reach must not suppress the enemy strike");
}

#[test]
fn bears_hit_several() {
    assert_eq!(strike(BEAR, LEFT, [1.5, 3.5], [-1.5, 3.5]), [10, 0, 10]);
    assert_eq!(strike(BEAR, LEFT, [0.0, 4.0], [0.0, -3.0]), [10, 0, 0]);
    assert_eq!(strike(BEAR, RIGHT, [0.0, 3.5], [0.0, -3.5]), [8, 0, 8], "that's all around");
    assert_eq!(strike(BEAR, RIGHT, [0.0, 3.5], [0.0, -6.5]), [8, 0, 0]);
}

#[test]
fn druid_web_sonar_and_breath_hit_once() {
    let web = strike(SPIDER, RIGHT, [0.0, 5.0], [0.0, 12.0]);
    assert_eq!(web, [6, 0, 0]);
    let sonar = strike(BAT, RIGHT, [0.0, 8.0], [0.0, -4.0]);
    assert_eq!(sonar, [6, 0, 6]);
    let breath = strike(DRACO, RIGHT, [0.0, 10.0], [1.6, 10.0]);
    assert_eq!(breath, [12, 0, 12]);
}

#[test]
fn druid_web_reaches_near_and_far_but_not_through_a_wall() {
    // A target in the old reach can still be hit, and the new far target is hit once.
    assert_eq!(strike(SPIDER, RIGHT, [0.0, 5.0], [0.0, 12.0]), [6, 0, 0]);
    assert_eq!(strike(SPIDER, RIGHT, [0.0, 8.0], [0.0, 12.0]), [6, 0, 0]);
    let (mut room, _) = new_animal(SPIDER);
    let foe = room.foe("CSQUIRE", [0.0, 8.0]);
    room.set_floor(8.0, |_, y| (y - 4.5).abs() < 0.20);
    room.click(RIGHT);
    room.play(25);
    assert_eq!(room.lost(foe), 0, "cannot web through wall");
}

#[test]
fn druid_spider_venom_is_native_and_not_stacked() {
    let (mut room, druid) = new_animal(SPIDER);
    // The actual leap travels roughly three feet before contact at age 5.
    // Four feet initially overlaps the combined hulls (0.85+0.85) during
    // windup; since real hostile body contact is now enabled, that is an
    // interrupt test, not an isolated venom hit. This gap is still reached
    // by the real leap before its native 4.4ft+target-radius strike.
    let enemy = room.foe("CSQUIRE", [0.0, 5.8]);
    let hp=room.mem[druid.hits()];
    let source=enemy.number() as usize;
    room.click(LEFT);
    room.play(15);
    let time = room.mem.get(enemy.poison_timer());
    println!("Spider venom: hero HP {hp}/{}; target HP {}; timer {time}; body pulse {:?}; hero {:?}, target {:?}",
        room.mem[druid.hits()],room.mem[enemy.hits()],room.damage.hostile_contact_last[source],
        room.mem.get(druid.position()),room.mem.get(enemy.position()));
    assert_eq!(room.mem[druid.hits()],hp,"uninterrupted native bite");
    assert!(room.lost(enemy)>0,"actual bite must damage target");
    assert!((250..=300).contains(&time),"native venom timer {time}");
    room.play(30);
    assert!(room.mem.get(enemy.poison_timer()) < time);
}

#[test]
fn druid_web_waits_for_a_prey_and_never_repeats() {
    let (mut room, druid) = new_animal(SPIDER);
    let enemy = room.foe("CSQUIRE", [0.0, 12.0]);
    room.mem[enemy.hits_max()] = 50;
    room.mem[enemy.hits()] = 50;
    room.click(RIGHT);
    room.play(20);
    assert_eq!(room.lost(enemy), 0);
    room.mem.set(enemy.position(), [0.0, 8.0, 0.0]);
    room.play(10);
    assert!(room.lost(enemy) > 0);
    assert_eq!(room.shape_slow(enemy), 0.6);
    let lost = room.lost(enemy);
    room.play(50);
    assert_eq!(room.lost(enemy), lost);
    assert_eq!(room.shape_slow(enemy), 1.0);
    assert_eq!(room.mem[druid.mana()], 0);
}

#[test]
fn druid_sonar_reveals_without_changing_original_alpha_or_boss_control() {
    let (mut room, _) = new_animal(BAT);
    let enemy = room.foe("CSQUIRE", [0.0, 8.0]);
    let boss = room.foe("CSQUIRE", [4.0, 2.0]);
    room.mem[enemy.alpha()] = 15;
    room.mem[boss.script_flags()] |= 2 | 4;
    room.click(RIGHT);
    room.play(12);
    assert_eq!(room.mem[enemy.alpha()], 15);
    assert!(room.shape_visible_alpha(enemy) >= 185);
    assert_eq!(room.shape_slow(boss), 1.0);
    room.play(130);
    assert_eq!(room.shape_visible_alpha(enemy), 15);
}

#[test]
fn druid_breath_cancelled_by_damage_and_walls() {
    let (mut room, druid) = new_animal(DRACO);
    let enemy = room.foe("CSQUIRE", [0.0, 10.0]);
    room.click(RIGHT);
    room.play(4);
    room.mem[druid.hits()] -= 1;
    room.play(35);
    assert_eq!(room.lost(enemy), 0);
    let (mut room, _) = new_animal(DRACO);
    let enemy = room.foe("CSQUIRE", [0.0, 10.0]);
    room.set_floor(13.0, |_, y| (5.0..=6.5).contains(&y));
    room.click(RIGHT);
    room.play(45);
    assert_eq!(room.lost(enemy), 0);
}

#[test]
fn druid_coop_two_hands_and_mana_are_independent() {
    for count in [1usize, 2, 4] {
        let mut room = TestRoom::new();
        let mut heroes = Vec::new();
        for i in 0..count {
            let hero = room.spawn_player([i as f32 * 18.0, 0.0], DRUID);
            room.stats(hero, 1, 50);
            room.mem[hero.hits_max()] = 50;
            room.mem[hero.hits()] = 50;
            heroes.push(hero);
        }
        for (i, hero) in heroes.iter().enumerate() {
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, hero.number());
            room.input.player_device_type[i] = PLAYER_DEVICE_JOYSTICK_1 + i as u8;
            room.input.player_device_controls_active[i] = 1;
        }
        room.play(5);
        for buttons in room.input.player_device_button_pressed.iter_mut().take(count) {
            buttons[SPECIAL_2 as usize] = true;
        }
        room.play(16);
        for (i, hero) in heroes.iter().enumerate() {
            assert_eq!(room.wheel_is(*hero, WHEEL_SECTORS), 5);
            room.wheel_set(hero.number() as i32, WHEEL_PICKED, (if i % 2 == 0 { DRACO } else { BAT }) as i32);
            room.input.player_device_button_unpressed[i][SPECIAL_2 as usize] = true;
        }
        room.play(50);
        for (i, hero) in heroes.iter().enumerate() {
            assert_eq!(room.mem[hero.chosen()], if i % 2 == 0 { DRACO } else { BAT });
        }
        for hero in &heroes {
            room.mem.set(hero.spin(), 16384);
        }
        room.play(1);
        let enemies: Vec<_> = (0..count).map(|i| room.foe("CSQUIRE", [i as f32 * 18.0, 8.0])).collect();
        room.input.player_device_button_pressed[0][RIGHT as usize] = true;
        room.play(2);
        room.input.player_device_button_unpressed[0][RIGHT as usize] = true;
        room.play(45);
        assert!(room.lost(enemies[0]) > 0);
        for i in 1..count {
            assert_eq!(room.lost(enemies[i]), 0);
        }
        for hero in heroes {
            assert_eq!(room.mem[hero.mana()], 0);
            assert_eq!(room.mem[hero.hits()], 50);
        }
    }
}

#[test]
fn strong_animals_get_through_armor() {
    let (mut room, _) = new_animal(WOLF);
    let enemy = room.foe("CSQUIRE", [0.0, 3.0]);
    room.mem[enemy.defense(0)] = 6;
    room.click(RIGHT);
    room.play(20);
    assert_eq!(room.lost(enemy), 7 + 2 - 6);
}

#[test]
fn bats_and_dracos_fly() {
    for (shape, height) in [(BAT, 5.0), (DRACO, 7.0)] {
        let (mut room, druid) = new_animal(shape);
        room.click(SPECIAL_1);
        room.play(120);
        assert!(room.is_flying(druid));
        assert!((room.height_of(druid) - height).abs() < 1.0, "{}", room.height_of(druid));

        let before = room.place(druid);
        room.point([0.0, 1.0]);
        room.play(30);
        room.point([0.0, 0.0]);
        let after = room.place(druid);
        assert!((after[X] - before[X]).hypot(after[Y] - before[Y]) > 3.0, "{before:?} {after:?}");

        room.click(SPECIAL_1);
        room.play(60);
        assert!(!room.is_flying(druid) && room.height_of(druid) < 0.5);
    }
}

#[test]
fn druid_flight_dodges_ground_shockwaves_but_not_guardian_sweep() {
    for shape in [BAT, DRACO] {
        let (mut room, druid) = new_animal(shape);
        room.click(SPECIAL_1);
        room.play(120);
        assert!(room.is_flying(druid));
        assert!(room.height_of(druid) > 3.4);
        room.map.forest_quest.set_stage(3, 1);
        let guardian = room.spawn("CJROOTBS", [0.0, -6.0], TEAM_MONSTER, 0);
        room.mem.set(guardian.ai_timer(), 65535);
        room.mem.set(guardian.spin(), 16384);
        room.play(1);
        room.mem.set(druid.invincible_timer(), 0);
        let before = room.mem[druid.hits()];
        room.call_for(guardian, "CJROOTBS.STOMPCONTACT", &[]);
        assert_eq!(room.mem[druid.hits()], before, "ground-only stomp must miss a flying Druid");
        room.call_for(guardian, "CJROOTBS.SWEEPCONTACT", &[]);
        assert!(room.mem[druid.hits()] < before, "an actual high sweep must reach shape {shape}");
    }
}

#[test]
fn druid_flying_forms_can_be_reached_by_jaguar_actual_leap() {
    for shape in [BAT, DRACO] {
        let (mut room, druid) = new_animal(shape);
        room.click(SPECIAL_1);
        room.play(120);
        assert!(room.is_flying(druid));
        let jaguar = room.spawn("CSOVJAG", [0.0, -6.0], TEAM_MONSTER, 0);
        room.mem.set(jaguar.spin(), 16384);
        let before = room.mem[druid.hits()];
        for _ in 0..600 {
            room.play(1);
            if room.mem[druid.hits()] < before {
                break;
            }
        }
        assert!(room.mem[druid.hits()] < before, "Jaguar must reach flying shape {shape}");
    }
}

#[test]
fn flying_stops_with_the_shape() {
    let (mut room, druid) = new_animal(BAT);
    room.play(40);
    room.click(SPECIAL_1);
    room.play(60);
    room.click(SPECIAL_2);
    room.play(60);
    assert_eq!(room.mem[druid.chosen()], 0);
    assert!(!room.is_flying(druid) && room.height_of(druid) < 0.5);
}

#[test]
fn nobody_flies_over_a_pit() {
    let (mut room, druid) = new_animal(DRACO);
    room.set_floor(-34.0, |x, y| x.hypot(y) > 9.0);
    room.click(SPECIAL_1);
    room.play(60);
    assert!(room.is_flying(druid));
    room.point([0.0, 1.0]);
    room.play(150);
    let [x, y] = room.place(druid);
    assert!(room.is_flying(druid) && x.hypot(y) < 10.5, "{x} {y}");
}

#[test]
fn wolves_jump_far() {
    let (mut room, druid) = new_animal(WOLF);
    room.click(SPECIAL_1);
    room.play(4);
    assert!(room.height_of(druid) > 0.5);
    room.play(60);
    assert!(room.height_of(druid) < 0.2);
    assert_eq!(room.mem[druid.default_action()], ACTION_STAND);
}

#[test]
fn others_never_get_shapes() {
    let mut room = TestRoom::new();
    let soldier = room.spawn_player([0.0, 0.0], SOLDIER);
    room.equip(soldier, SPECIAL_2, SHAPE);
    room.push(SPECIAL_2);
    room.play(20);
    assert_eq!(room.wheel_is(soldier, WHEEL_SECTORS), 0);
}

#[test]
fn tower_mobs_astral_owl_taming() {
    for (script, level, stat, expected) in [
        ("CWTSTRIX", 8, 35, true),
        ("CWTSTRIX", 7, 50, false),
        ("CWTSTRIX", 8, 34, false),
        ("CWTFOLIO", 10, 50, false),
        ("CWTINK", 10, 50, false),
        ("CWTNOVIC", 10, 50, false),
        ("CWTPLATE", 10, 50, false),
        ("CWTLECT", 10, 50, false),
        ("CWTLUMEN", 10, 50, false),
    ] {
        let (mut room, elf, mob) = new_elf(script, 0, level, stat);
        assert_eq!(room.can_tame(elf.number() as i32, mob.number() as i32), expected, "{script}");
        room.tame(elf, 40);
        assert_eq!(room.is_friend_of(mob, elf), expected, "{script}");
        if expected {
            room.mem.set(elf.x(), 40.0);
            room.mem.set(mob.ai_timer(), 1);
            room.play(120);
            assert!(room.place(mob)[X] > 5.0, "owl follows");
        }
    }
}

#[test]
#[ignore = "bounded native offscreen Druid visual evidence"]
fn druid_native_five_form_capture() {
    use crate::graphics::{camera::Camera, gl};
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/druid-native");
    std::fs::create_dir_all(&output).unwrap();
    let input = output.join("inputs.txt");
    let frames = output.join("frames.txt");
    std::fs::write(&input, "seed 5\n999 end\n").unwrap();
    crate::playtest::start(input.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    let mut room = TestRoom::new();
    room.engine.play_game_active = true;
    assert!(room.display_setup((1120, 840), false));
    room.display_load_all_textures();
    crate::playtest::stop_recording_for_benchmark();
    room.display.line_mode = 3;
    room.display.volumetric_shadows_on = false;
    let cap = |room: &mut TestRoom, hero: Character, label: &str| {
        room.character_bone_frame_all();
        gl::skip(false);
        let pos = room.place(hero);
        let cam = Camera {
            turn: [9000, 6800],
            turn_add: [0; 2],
            distance: 20.0,
            wanted_distance: 20.0,
            target: [pos[X], pos[Y] + 2.0, 2.1],
        };
        display_zbuffer_write_on();
        room.display_clear_buffers();
        room.display_look_from(&cam);
        display_texture_off();
        display_blend_off();
        display_shade_off();
        display_zbuffer_on();
        display_cull_on();
        room.draw_world();
        gl::show::<()>(|_, _| Ok(())).unwrap();
        crate::playtest::drawing::save_picture(output.join(format!("{label}.bmp")).to_str().unwrap()).unwrap();
        gl::skip(true);
    };
    for (shape, name, button, contact, distance) in [
        (WOLF, "wolf", LEFT, 16, 4.0),
        (SPIDER, "spider", RIGHT, 10, 9.0),
        (BEAR, "bear", RIGHT, 24, 3.5),
        (BAT, "bat", RIGHT, 10, 5.5),
        (DRACO, "draco", RIGHT, 21, 8.0),
    ] {
        room.obj_setup();
        let hero = room.spawn_player([0.0, 0.0], DRUID);
        room.stats(hero, 1, 50);
        room.mem[hero.hits()] = 50;
        room.mem[hero.hits_max()] = 50;
        room.play(5);
        room.pick_shape(hero, shape);
        room.play(15);
        assert_eq!(room.mem[hero.chosen()], shape);
        room.mem.set(hero.spin(), 16384);
        room.play(1);
        let enemy = room.foe("CSQUIRE", [0.0, distance]);
        cap(&mut room, hero, &format!("{name}-idle"));
        room.click(button);
        for t in 3..=contact + 5 {
            if [contact - 4, contact, contact + 4].contains(&t) {
                cap(&mut room, hero, &format!("{name}-{t:02}"));
            }
            room.play(1);
        }
        if shape == SPIDER {
            room.mem.set(enemy.position(), [0.0, 4.0, 0.0]);
            room.play(6);
            cap(&mut room, hero, "spider-trigger");
        }
        println!("DRUID_NATIVE,{name},damage={},mana={}", room.lost(enemy), room.mem[hero.mana()]);
        assert_eq!(room.mem[hero.mana()], 0);
    }
}

#[test]
fn druid_r1_native_material_bindings_keep_collision_and_human_return() {
    // The model slot indices match DEFINE.TXT. Use the named Character fields.
    const CHEST: u32 = 2;
    const PADS: u32 = 4;
    const HEAD: u32 = 6;
    for (shape, base, extra, eye_slot, eye) in [
        (WOLF, "KDF1", Some((CHEST, "KDF1B")), HEAD, Some("=KDF1E")),
        (SPIDER, "KDF2", None, 0, Some("=KDF2E")),
        (BEAR, "KDF3", None, 0, None),
        (BAT, "KDF4", Some((CHEST, "KDF4B")), CHEST, Some("=KDF4E")),
        (DRACO, "KDF5", None, 0, Some("=KDF5E")),
    ] {
        let (mut room, druid) = new_animal(shape);
        let model = room.model_slot_get_ptr(druid.base_model().ptr());
        assert_eq!(model, room.file(base, SDF_FILE_IS_RDY));
        if let Some((slot, file)) = extra {
            assert_eq!(room.model_slot_get_ptr(druid.model(slot).ptr()), room.file(file, SDF_FILE_IS_RDY));
        }
        if shape == WOLF {
            assert_eq!(room.model_slot_get_ptr(druid.model(HEAD).ptr()), room.file("KDF1H", SDF_FILE_IS_RDY));
        }
        assert_eq!(room.model_slot_get_ptr(druid.model(PADS).ptr()), NULL);
        if let Some(eye) = eye {
            assert_eq!(room.model_slot_texture(druid.model(eye_slot).ptr(), 3), room.file(eye, SDF_FILE_IS_RGB));
        }
        assert!((room.mem.get(druid.box_size()) - 0.85).abs() < 0.0001);
        assert_eq!(room.mem[druid.height()], 5);
        assert_eq!(room.mem[druid.team()], TEAM_GOOD);
        room.click(SPECIAL_2);
        room.play(35);
        assert_eq!(room.mem[druid.chosen()], 0);
        assert_ne!(room.model_slot_get_ptr(druid.base_model().ptr()), model);
        assert_eq!(room.mem[druid.mana()], 0);
    }
}

#[test]
fn druid_r1_vfx_native_noncolliding_and_cancelled() {
    for (shape, image, distance) in
        [(SPIDER, "=KDXWEB", 9.0), (BEAR, "=KDXSLAM", 3.5), (BAT, "=KDXECHO", 5.5), (DRACO, "=KDXFIR0", 8.0)]
    {
        let (mut room, druid) = new_animal(shape);
        let enemy = room.foe("CSQUIRE", [0.0, distance]);
        let asset = room.file(image, SDF_FILE_IS_RGB);
        let mut seen = false;
        room.click(RIGHT);
        for _ in 0..45 {
            room.play(1);
            for part in room.particles("PDRUFX") {
                let flags = room.mem.get(part.flags());
                assert_eq!(flags & (PART_CHAR_COLLISION_ON | PART_WALL_COLLISION_ON), 0);
                assert!(flags & PART_SPIN_ON != 0);
                if room.model_slot_get_ptr(part.image().ptr()) == asset {
                    assert!(flags & PART_FLAT_ON != 0);
                    assert!(room.mem.get(part.width()) > 0.0 && room.mem.get(part.length()) > 0.0);
                    seen = true;
                }
            }
        }
        assert!(seen, "missing visible native sprite: {image}");
        if shape == SPIDER {
            room.mem.set(enemy.position(), [0.0, 4.0, 0.0]);
            room.play(4);
            assert_eq!(room.lost(enemy), 6);
            room.play(20);
            assert!(room.particles("PDRUFX").is_empty());
        } else {
            assert!(room.lost(enemy) > 0);
        }
        assert_eq!(room.mem[druid.mana()], 0);
    }
    let (mut room, druid) = new_animal(DRACO);
    let enemy = room.foe("CSQUIRE", [0.0, 10.0]);
    room.click(RIGHT);
    room.play(5);
    let heat = room.file("=KDXHEAT", SDF_FILE_IS_RGB);
    assert!(room.particles("PDRUFX").iter().any(|p| room.model_slot_get_ptr(p.image().ptr()) == heat));
    room.mem[druid.hits()] -= 1;
    room.play(30);
    assert_eq!(room.lost(enemy), 0);
    assert!(room.particles("PDRUFX").is_empty());
}

#[test]
fn druid_r2_all_thirty_actual_transformations_keep_native_model_and_clock() {
    let mut room = TestRoom::new();
    for from in 0..6u8 {
        for to in 0..6u8 {
            if from == to {
                continue;
            }
            room.obj_setup();
            room.shape_land_all();
            let hero = room.spawn_player([0.0, 0.0], DRUID);
            room.stats(hero, 1, 50);
            room.mem[hero.hits_max()] = 50;
            room.mem[hero.hits()] = 50;
            room.play(5);
            if from != 0 {
                room.pick_shape(hero, from);
                room.play(50);
            }
            assert_eq!(room.mem[hero.chosen()], from);
            let native_model = room.model_slot_get_ptr(hero.base_model().ptr());
            // Actual local wheel release, or the existing short tap to human.
            if to == 0 {
                room.click(SPECIAL_2);
            } else {
                room.pick_shape(hero, to);
            }
            assert_eq!(room.mem[hero.chosen()], from);
            let mut prep = 0;
            let mut arrival = 0;
            let mut committed = false;
            for _ in 0..20 {
                let chosen = room.mem[hero.chosen()];
                if chosen == to {
                    committed = true;
                } else {
                    assert_eq!(chosen, from);
                }
                if let Some(route) = room.shape_transition_visual(hero) {
                    assert_eq!((route.from, route.to, route.shape()), (from, to, chosen));
                    if route.tick < 10 {
                        prep += 1;
                        assert!(!committed);
                    } else {
                        arrival += 1;
                        assert!(committed);
                    }
                    let frame = room.mem.get(hero.frame());
                    let old_pos = room.mem.get(hero.position());
                    let old_flags = room.mem.get(hero.flags());
                    let old_model = room.model_slot_get_ptr(hero.base_model().ptr());
                    let stack = room.mem.enter();
                    let scratch = room.mem.alloca(super::druid_transition::POSE_BYTES);
                    let actual = room.druid_transition_draw_pose(hero, scratch);
                    assert_eq!(actual, Some(route), "{from}->{to}, tick {}", route.tick);
                    room.mem.leave(stack);
                    assert_eq!(room.mem.get(hero.frame()), frame);
                    assert_eq!(room.mem.get(hero.position()), old_pos);
                    assert_eq!(room.mem.get(hero.flags()), old_flags);
                    assert_eq!(room.model_slot_get_ptr(hero.base_model().ptr()), old_model);
                }
                room.play(1);
            }
            assert!(committed && prep > 0 && arrival > 0, "{from}->{to} prep{prep}, arrival{arrival}");
            assert_eq!(room.mem[hero.chosen()], to);
            assert_ne!(room.model_slot_get_ptr(hero.base_model().ptr()), native_model);
            assert!(room.shape_transition_visual(hero).is_none());
            assert_eq!(room.mem[hero.mana()], 0);
            assert!((room.mem.get(hero.box_size()) - 0.85).abs() < 0.0001);
        }
    }
}

#[test]
fn druid_r2_cancelled_windup_and_arrival_never_hold_real_attack() {
    let (mut room, hero) = new_druid(50);
    room.pick_shape(hero, WOLF);
    assert!(room.shape_transition_visual(hero).is_some());
    room.mem[hero.hits()] -= 1;
    room.play(15);
    assert_eq!(room.mem[hero.chosen()], 0);
    assert!(room.shape_transition_visual(hero).is_none());
    room.play(5);
    room.pick_shape(hero, WOLF);
    for _ in 0..12 {
        if room.mem[hero.chosen()] == WOLF {
            break;
        }
        room.play(1);
    }
    assert_eq!(room.mem[hero.chosen()], WOLF);
    room.mem.set(hero.spin(), 16384);
    let foe = room.foe("CSQUIRE", [0.0, 3.0]);
    room.click(RIGHT);
    assert!(room.shape_transition_visual(hero).is_none());
    room.play(30);
    assert!(room.lost(foe) > 0, "no extra arrival lock");
    assert_eq!(room.mem[hero.mana()], 0);
}

#[test]
fn druid_equipped_weapon_and_armor_affect_transformed_combat() {
    let hit = |weapon| {
        let (mut r, h) = new_animal(WOLF);
        r.mem[h.dexterity()] = 50;
        r.equip(h, 0, 0);
        r.equip(h, 1, weapon);
        let foe = r.foe("CSQUIRE", [0.0, 3.0]);
        r.click(RIGHT);
        r.play(25);
        r.lost(foe)
    };
    let bare = hit(0);
    let dagger = hit(136);
    let blade = hit(176);
    let magic = hit(177);
    assert!(bare < dagger && dagger < blade && blade < magic, "{bare}/{dagger}/{blade}/{magic}");
    let (mut r, h) = new_animal(BEAR);
    r.mem.set_item(h.body_armor(), 0);
    r.run_function(h, FAST_FUNCTION_DEFENSERATING);
    let bare = r.mem[h.defense(0)];
    r.mem.set_item(h.body_armor(), 88);
    r.run_function(h, FAST_FUNCTION_DEFENSERATING);
    let armored = r.mem[h.defense(0)];
    assert!(armored > bare, "equipped body armor must protect the transformed bear");
    assert_eq!(r.mem[h.chosen()], BEAR);
}
#[test]
fn elf_selected_wuff_is_calm_during_aim_but_another_still_cancels_by_contact() {
    let (mut room,elf,wuff)=new_elf("CWUFF",0,1,20);
    room.mem.set(wuff.position(),[3.0,0.0,0.0]);
    room.mem.set(wuff.goto(),[3.0,0.0]);
    let hp=room.mem[elf.hits()];
    room.push(SPECIAL_2);
    room.play(6);
    assert!(room.is_aiming(elf));
    assert_eq!(room.mem[elf.hits()],hp,"selected wild Wuff cannot cancel the actual aiming via body contact");
    assert_eq!(room.tame_get(wuff.number() as i32,4),1);
    let other=room.animal("CWUFF",0,[-3.0,0.0]);
    assert_eq!(room.tame_get(other.number() as i32,4),0,"a different eligible animal is not pacified");
    room.play(8);
    assert!(room.mem[elf.hits()]<hp,"unselected body's native collision damage remains enabled");
    assert!(!room.is_aiming(elf),"real third-party harm still interrupts aiming");
    assert!(!room.is_friend_of(wuff,elf));
}

#[test]
fn tamed_lab_rat_obeys_original_talk_commands() {
    for (axis, expected) in [(1,5u8),(8,7),(4,6),(2,9)] {
        let (mut room, elf, rat) = new_elf("CRAT", 1, 1, 20);
        room.mem.set(rat.ai_timer(), 0);
        room.tame(elf, 40);
        assert!(room.is_friend_of(rat, elf));
        assert!(room.mem.get(rat.ai_timer()) > 0);
        let _door = room.spawn("CDOOR", [0.0, 40.0], TEAM_NEUTRAL, 0);
        let talk = room.file("ITALK", SDF_FILE_IS_RUN);
        room.mem[elf.action()] = ACTION_SPECIAL_4 as u8;
        room.mem[elf.button_axis()] = axis;
        room.fast_run_script(talk, FAST_FUNCTION_UNPRESSED, elf.ptr());
        assert_eq!(room.mem[rat.ai_state()], expected, "axis {axis}");
        if axis == 1 { assert_eq!(room.mem.get(rat.target()), elf.number()); }
        if axis == 2 { assert_eq!(room.mem.get(rat.target()), elf.number()); assert_eq!(room.mem[rat.ai_mode()],137); }
        if axis == 4 {
            let position = room.place(rat);
            room.play(90);
            assert_eq!(room.mem[rat.ai_state()], 6);
            let end = room.place(rat);
            assert!((end[0]-position[0]).abs()+(end[1]-position[1]).abs()<2.0);
        }
        eprintln!("lab rat command axis {axis}: state {expected} verified");
    }
}

#[test]
fn forest_fauna_domestication_and_orders() {
    for (script, level, dex) in [("CJPFROG",1,20),("CJPMONK",1,20),("CJPJAG",5,20),
                                 ("CJPTATU",5,20),("CJPCENT",5,20),("CJPDRAG",5,20)] {
        let (mut room, elf, animal) = new_elf(script,0,level,dex);
        assert!(room.can_tame(elf.number() as i32, animal.number() as i32), "{script}: eligible");
        room.tame(elf,40);
        assert!(room.is_friend_of(animal,elf), "{script}: domesticated");
        assert_eq!(room.tame_get(elf.number() as i32,2),animal.number() as i32);
        assert_eq!(room.call_as(animal.ptr(),"CFOREST.ELFPET",&[]),1);
        let before=room.place(animal);
        room.mem.set(elf.x(),25.0);
        room.play(150);
        let after=room.place(animal);
        assert!(after[0] > before[0]+3.0,"{script}: follows owner: {before:?} -> {after:?}");
        let talk=room.file("ITALK",SDF_FILE_IS_RUN);
        for (axis,state) in [(4,6u8),(8,7),(1,5),(2,9)] {
            let door=if axis==2 { Some(room.spawn("CDOOR",[45.0,10.0],TEAM_NEUTRAL,0)) } else {None};
            room.mem[elf.action()]=ACTION_SPECIAL_4 as u8;
            room.mem[elf.button_axis()]=axis;
            room.fast_run_script(talk,FAST_FUNCTION_UNPRESSED,elf.ptr());
            assert_eq!(room.mem[animal.ai_state()],state,"{script}: command {axis}");
            if door.is_some() {assert_eq!(room.mem.get(animal.target()),elf.number()); assert_eq!(room.mem[animal.ai_mode()],137);}
        }
        eprintln!("{script}: capture, physical follow and all four command entries verified");
    }
}

fn fauna_issue_order(room: &mut TestRoom, elf: Character, axis: u8) {
    let talk=room.file("ITALK",SDF_FILE_IS_RUN);
    room.mem[elf.action()]=ACTION_SPECIAL_4 as u8;
    room.mem[elf.button_axis()]=axis;
    room.fast_run_script(talk,FAST_FUNCTION_UNPRESSED,elf.ptr());
}

#[test]
fn fauna_desert_and_owl_obey_orders_without_overwriting_combat_state() {
    for kind in 0..7u8 {
        let mut room=TestRoom::new();
        let elf=room.spawn_player([0.0,0.0],ELF);
        room.stats(elf,8,35);
        let script=if kind==6 {"CWTSTRIX"} else {"CDSMOB"};
        let animal=room.spawn(script,[0.,3.],TEAM_MONSTER,if kind==6 {0} else {kind*32});
        if kind==4 {
            room.mem.set(animal.z(),0.);
            room.mem.set(animal.floor_z(),0.);
            room.mem.set(animal.flags(),CHAR_GRAVITY_ON|CHAR_FINISH_ACTION);
            room.mem[animal.ai_state()]=1;
            room.mem.set(animal.reload_right_timer(),120);
        }
        if kind==5 {
            room.mem[animal.alpha()]=255;
            room.mem.set(animal.flags(),CHAR_GRAVITY_ON|CHAR_FINISH_ACTION);
            room.mem[animal.ai_state()]=1;
        }
        assert!(room.can_tame(elf.number() as i32,animal.number() as i32),"{script} {kind}: eligible");
        room.tame_set(elf.number() as i32,1,animal.number() as i32);
        room.run(40);
        assert!(room.is_friend_of(animal,elf),"{script} {kind}: captured");
        let native_state=room.mem[animal.ai_state()];
        for (axis, mode) in [(4,6),(8,7),(1,5),(2,9)] {
            if axis==2 {room.spawn("CDOOR",[24.,0.],TEAM_NEUTRAL,0);}
            fauna_issue_order(&mut room,elf,axis);
            assert_eq!(room.call_as(animal.ptr(),"CFOREST.PETORDERMODE",&[animal.ptr() as i32]),mode,"{script} {kind} axis={axis}");
            if kind<6 {assert_eq!(room.mem[animal.ai_state()],native_state,"desert combat aistate intact");}
        }
        fauna_issue_order(&mut room,elf,4);
        let before=room.place(animal);
        room.mem.set(elf.x(),20.);
        room.mem.set(elf.goto_x(),20.);
        room.play(90);
        let guarded=room.place(animal);
        assert!((guarded[0]-before[0]).abs()+(guarded[1]-before[1]).abs()<3.0,"{script} {kind} guard {before:?} -> {guarded:?}");
        fauna_issue_order(&mut room,elf,1);
        room.play(180);
        let following=room.place(animal);
        assert!(following[0]>guarded[0]+2.0,"{script} {kind} follow {guarded:?} -> {following:?}; owner {:?}, timer {}, mode {}, target {}, goto {:?}, action {}",room.place(elf),room.mem.get(animal.ai_timer()),room.mem[animal.ai_mode()],room.mem.get(animal.target()),[room.mem.get(animal.goto_x()),room.mem.get(animal.goto_y())],room.mem[animal.action()]);
        eprintln!("{script} {kind}: captured, four orders, actual guard and follow");
    }
}

#[test]
fn fauna_bats_can_be_tamed_in_normal_flight() {
    for variant in 0..4u8 {
        let (mut room,elf,bat)=new_elf("CBAT",variant,8,35);
        assert_eq!(room.mem[bat.action()],ACTION_JUMP);
        assert!(room.can_tame(elf.number() as i32,bat.number() as i32),"bat variant {variant}");
        room.tame(elf,40);
        assert!(room.is_friend_of(bat,elf),"bat variant {variant} capture");
        for (axis,mode) in [(4,6u8),(8,7),(1,5),(2,9)] {
            if axis==2 {room.spawn("CDOOR",[24.,0.],TEAM_NEUTRAL,0);}
            fauna_issue_order(&mut room,elf,axis);
            assert_eq!(room.mem[bat.ai_state()],mode, "bat {variant} order {axis}");
        }
        fauna_issue_order(&mut room,elf,4);
        room.run(90);
        assert_eq!(room.mem[bat.ai_state()],6,"bat stands without random swoop");
        eprintln!("bat {variant}: in-flight capture and orders verified");
    }
}

#[test]
fn fauna_forest_jaguar_executes_guard_charge_and_survival() {
    let (mut room,elf,jaguar)=new_elf("CJPJAG",0,5,25);
    room.tame(elf,40);
    assert!(room.is_friend_of(jaguar,elf));
    fauna_issue_order(&mut room,elf,4);
    let start=room.place(jaguar);
    room.mem.set(elf.x(),-12.0);
    room.mem.set(elf.goto_x(),-12.0);
    let enemy=room.foe("CSQUIRE",[20.0,4.0]);
    room.play(90);
    let guard=room.place(jaguar);
    assert!((guard[0]-start[0]).abs()+(guard[1]-start[1]).abs()<3.0,"guard moved {start:?} -> {guard:?}");
    fauna_issue_order(&mut room,elf,8);
    room.play(240);
    let attacked=room.place(jaguar);
    assert!(attacked[0]>guard[0]+5.0,"charge {guard:?}->{attacked:?}");
    assert!(room.lost(enemy)>0,"charge should hit enemy: position {attacked:?} target {:?} state {}",room.mem.get(jaguar.target()),room.mem[jaguar.ai_state()]);
    fauna_issue_order(&mut room,elf,2);
    assert_eq!(room.mem[jaguar.ai_mode()],137);
    room.play(45);
    assert_eq!(room.mem[jaguar.ai_mode()],137);
    fauna_issue_order(&mut room,elf,1);
    assert_ne!(room.mem[jaguar.ai_mode()],137);
    eprintln!("Jaguar guard, attack damage, survival and follow verified");
}

#[test]
fn mystic_disenchant_is_exclusive_and_has_no_int_requirement(){
    use crate::script::system::SYS_ITEMREGISTRYINT;
    let mut r=TestRoom::new();
    assert_eq!(r.item_registry_get(SYS_ITEMREGISTRYINT,236),0);
    for class in 0..9u8{
        let h=r.spawn_player([0.,0.],class);
        let args=[h.ptr()as i32,236];
        assert_eq!(r.call("CLASSES.CANCARRY",&args),i32::from(class==5),"class {class} carry");
        assert_eq!(r.call("CLASSES.ISALLOWED",&args),i32::from(class==5),"class {class} use");
        if class==1 {assert!(!r.arcane_set(i32::from(h.number()),2,236));assert_eq!(r.arcane_get(i32::from(h.number()),104),0);}
        if class==5 {r.mem[h.intelligence()]=0;assert_eq!(r.call("CLASSES.REQUIREDINT",&args),0);}
        r.obj_destroy(h.ptr());
    }
}

#[test]
fn hubbin_two_new_daggers_preserve_variants_models_and_dex_requirements(){
    use crate::script::system::{SYS_ITEMREGISTRYSCRIPT,SYS_ITEMREGISTRYICON,SYS_ITEMREGISTRYDEX,SYS_ITEMREGISTRYPRICE};
    let mut r=TestRoom::new();let h=r.spawn_player([0.,0.],7);
    for (id,model,icon,script,dex,price,low,high) in [(1864,"HBSHAD","=HBSHAD","IHBSHAD",8,24,0,3),(1872,"HBECLIP","=HBECLI","IHBECL",30,820,2,5)]{
        for v in 0..8{
            assert_eq!(r.item.types.family(id+v),136+v as u16);
            assert_eq!(r.item_registry_get(SYS_ITEMREGISTRYSCRIPT,id+v),r.file(script,SDF_FILE_IS_RUN)as i32);
            assert_eq!(r.item_registry_get(SYS_ITEMREGISTRYICON,id+v),r.file(icon,SDF_FILE_IS_RGB)as i32);
            assert_eq!(r.item_registry_get(SYS_ITEMREGISTRYDEX,id+v),dex);
        }
        assert_eq!(r.item_registry_get(SYS_ITEMREGISTRYPRICE,id),price);
        assert!(r.item_get_type_name(id as u16));
        assert_eq!((r.item.damage[1],r.item.damage[2]),(low,high));
        r.equip(h,1,id as u16);
        assert_eq!(r.model_slot_get_ptr(h.right_model().ptr()),r.file(model,SDF_FILE_IS_RDY));
    }
}
#[test]
fn captured_rat_wakes_after_native_transfer_and_keeps_following_real_player_input() {
    let (mut room, elf, rat) = new_elf("CRAT", 0, 1, 20);
    room.tame(elf, 40);
    assert!(room.is_friend_of(rat,elf));
    room.call("MAPGEN.SETUP",&[]);
    room.call("MAPGEN.SETCURRENTROOM",&[0]);
    room.run(1);
    // A dormant timer persists across CDOOR in the legacy engine. It must not
    // turn the companion into a static statue or make ITALK skip its orders.
    room.mem.set(rat.ai_timer(),0);
    room.mem[rat.last_waypoint()] = 254;
    room.mem[rat.next_waypoint()] = 253;
    let arena=room.file("ARENA000",SDF_FILE_IS_SRF) as i32;
    let next=super::forest_tests::neighbors(&room,0).into_iter()
        .find(|&n|room.map_get(n,MAP_ROOM_SRF)!=Some(arena)).unwrap();
    assert_eq!(room.call("CDOOR.CHANGEROOM",&[next,0]),1);
    assert!(room.is_friend_of(rat,elf));
    room.play(3);
    assert!(room.mem.get(rat.ai_timer())>0,"dormant rat must resume its decisions after CDOOR");
    assert_eq!(room.tame_get(elf.number() as i32,TAME_COMPANION),rat.number() as i32);
    // Isolate the real map's geometry from battles and keep the actual door
    // and solid props, whose collision blocked real followers before.
    for i in 0..MAX_CHARACTER {
        let c=Character::nth(i as u32);
        if room.is_alive(c) && matches!(room.mem[c.team()],TEAM_MONSTER|TEAM_EVIL) { room.obj_destroy(c.ptr()); }
    }
    let floor=|r:&TestRoom,p:[f32;2]|r.room_heightmap_height(r.common.roombuffer,p[0],p[1]);
    let start=room.place(elf);
    let z=floor(&room,start);
    let dir=[[0.,1.],[1.,0.],[0.,-1.],[-1.,0.]].into_iter().find(|d|
        [2.,4.,6.,8.,10.,12.].into_iter().all(|t|(floor(&room,[start[0]+d[0]*t,start[1]+d[1]*t])-z).abs()<1.0))
        .expect("native entry has a walkable corridor");
    let pet_start=room.place(rat);
    room.point(dir); room.play(85); room.point([0.,0.]); room.play(75);
    let hero_end=room.place(elf); let pet_end=room.place(rat);
    let moved=|a:[f32;2],b:[f32;2]|(a[0]-b[0]).hypot(a[1]-b[1]);
    println!("native transfer {} hero {start:?}->{hero_end:?} rat {pet_start:?}->{pet_end:?}, AI {} target {}",next,room.mem[rat.ai_state()],room.mem.get(rat.target()));
    assert!(moved(start,hero_end)>4.0,"hero used real movement input");
    assert!(moved(pet_start,pet_end)>3.0,"captured rat should actually walk after transfer");
    assert!(room.is_friend_of(rat,elf));
}

#[test]
fn captured_rats_follow_live_controller_in_cellar_solo_and_split_near_walls() {
    // Great (brown/gray, subtype 0), Lab (white, 1) and Plague (2) rats.
    for variant in [0,1,2] {
        for player in [0usize,1] {
            let mut r=TestRoom::new();
            let srf=r.file("CELLR000",SDF_FILE_IS_SRF);
            let walls=r.file("WALLSET0",SDF_FILE_IS_DDD);
            r.map_enter_room(srf,walls,-1); r.obj_setup();
            let floor=|r:&TestRoom,p:[f32;2]|r.room_heightmap_height(r.common.roombuffer,p[0],p[1]);
            // Start with the proven native cellar capture corridor. Arbitrary
            // edge sampling can select an obstructed line of sight or a raised
            // platform (the animal factory spawns at z=0).
            let anchor=(-10..=10).flat_map(|x|(-10..=10).map(move|y|[x as f32,y as f32])).find(|&p|{
                let h=floor(&r,p);
                h.abs()<10.&&[0.,4.,8.,12.,16.].into_iter().all(|d|(floor(&r,[p[0],p[1]+d])-h).abs()<0.8)
                && (floor(&r,[p[0]+6.,p[1]])-h).abs()<0.8
            }).expect("CELLR000 walkable start");
            let elf=if player==1 {
                let soldier=r.spawn_player([anchor[0]+6.,anchor[1]],SOLDIER);
                r.mem[soldier.hits_max()]=100;r.mem[soldier.hits()]=100;
                r.object.global_spawn_class=ELF;
                let elf=r.spawn("CPLAYER",anchor,TEAM_GOOD,0);
                r.mem.set_u16(LOCAL_PLAYER_CHARACTER+2,elf.number());
                r.input.player_device_type[1]=PLAYER_DEVICE_JOYSTICK_1;
                r.input.player_device_controls_active[1]=1;
                elf
            } else { r.spawn_player(anchor,ELF) };
            r.stats(elf,5,20);r.mem[elf.hits_max()]=50;r.mem[elf.hits()]=50;
            let rat=r.animal("CRAT",variant,[anchor[0],anchor[1]+4.]);
            r.engine.play_game_active=true;
            if player==1 {
                r.display.screen_x=1280;r.display.screen_y=720;r.display.virtual_x=533.3333;r.display.virtual_y=300.;
                r.split.is_wanted=true;r.split_update();assert!(r.split.is_on());
            }
            r.input.player_device_button_pressed[player][SPECIAL_2 as usize]=true;
            r.play(30);
            assert!(r.is_aiming(elf));
            r.input.player_device_button_unpressed[player][SPECIAL_2 as usize]=true;
            r.play(45);
            assert!(r.is_friend_of(rat,elf),"actual capture variant {variant}, P{player}, anchor {anchor:?}, elf {:?}, rat {:?}",r.place(elf),r.place(rat));
            assert!(!r.is_aiming(elf));
            let initial=r.place(rat); let hero_start=r.place(elf);
            let moved=|a:[f32;2],b:[f32;2]|(a[0]-b[0]).hypot(a[1]-b[1]);
            // A direct approach toward the pet can legitimately halt
            // inside its follow distance. Steer around it and along the
            // existing unobstructed corridor using physical input only.
            let walk_to=|r:&mut TestRoom,goal:[f32;2],frames:usize| {
                for _ in 0..frames {
                    let here=r.place(elf);
                    let d=[goal[0]-here[0],goal[1]-here[1]];
                    let len=d[0].hypot(d[1]);
                    if len<0.9 {break;}
                    let side=r.player_side(player);
                    let d=[d[0]/len,d[1]/len];
                    r.input.player_device_xy[player]=[d[0]*side[0]+d[1]*side[1],-d[0]*side[1]+d[1]*side[0]];
                    r.play(8);
                }
                r.input.player_device_xy[player]=[0.,0.];
            };
            // The known capture corridor runs toward positive Y. Walking on
            // its inner side before passing the rat avoids colliding with it.
            for offset in [[3.,0.],[3.,8.],[3.,16.],[0.,16.]] {
                walk_to(&mut r,[anchor[0]+offset[0],anchor[1]+offset[1]],12);
                if moved(r.place(elf),initial)>10.0 {break;}
            }
            assert!(moved(r.place(elf),initial)>8.0,"hero must actually move beyond follow radius; variant {variant} P{player} hero {:?}, rat initial {initial:?}",r.place(elf));
            r.play(90);
            let end=r.place(rat);let hero_end=r.place(elf);
            println!("variant {variant} P{player} native cellar anchor {anchor:?} hero {hero_start:?}->{hero_end:?}, rat {initial:?}->{end:?}, AI {} action {} timer {}",r.mem[rat.ai_state()],r.mem[rat.action()],r.mem.get(rat.ai_timer()));
            assert!(moved(hero_start,hero_end)>4.0);
            assert!(moved(initial,end)>2.0,"rat must actually walk");
            assert!(moved(hero_end,end)<moved(hero_end,initial),"rat must get closer to the actual moving Elf");
            assert!(r.is_friend_of(rat,elf));
            // Then approach the side wall under actual controls, without
            // changing the position or waypoint state of either actor.
            let side=r.player_side(player);
            r.input.player_device_xy[player]=[-side[0],side[1]];
            r.play(65);
            r.input.player_device_xy[player]=[0.,0.];
            r.play(80);
            let wall_hero=r.place(elf);let wall_rat=r.place(rat);
            println!("side-wall approach P{player} variant {variant}: hero {hero_end:?}->{wall_hero:?}, rat {end:?}->{wall_rat:?}");
            if moved(wall_hero,end)>6.0 {
                assert!(moved(end,wall_rat)>1.0,"rat cannot become inert when approaching the edge");
                assert!(moved(wall_hero,wall_rat)<moved(wall_hero,end),"rat must follow owner near the edge");
            }
            assert!(r.is_friend_of(rat,elf));
        }
    }
}
#[test]
fn actual_first_cellar_player_two_captures_rat_with_physical_button_and_follows(){
    for variant in [0,1]{
        let mut r=TestRoom::new();
        let srf=r.file("CELLR000",SDF_FILE_IS_SRF);
        let walls=r.file("WALLSET0",SDF_FILE_IS_DDD);
        r.map_enter_room(srf,walls,-1);
        r.obj_setup();
        let floor=|r:&TestRoom,p:[f32;2]|r.room_heightmap_height(r.common.roombuffer,p[0],p[1]);
        let anchor=(-10..=10).flat_map(|x|(-10..=10).map(move|y|[x as f32,y as f32])).find(|&p|{
            let h=floor(&r,p);
            h.abs()<10.&&[0.,4.,8.,12.,16.].into_iter().all(|d|(floor(&r,[p[0],p[1]+d])-h).abs()<0.8)
            && (floor(&r,[p[0]+6.,p[1]])-h).abs()<0.8
        }).expect("CELLR000 walkable start");
        let soldier=r.spawn_player([anchor[0]+6.,anchor[1]],SOLDIER);
        r.object.global_spawn_class=ELF;
        let elf=r.spawn("CPLAYER",anchor,TEAM_GOOD,0);
        r.stats(elf,1,20);r.mem[elf.hits_max()]=20;r.mem[elf.hits()]=20;
        r.mem.set_u16(LOCAL_PLAYER_CHARACTER,soldier.number());
        r.mem.set_u16(LOCAL_PLAYER_CHARACTER+2,elf.number());
        r.input.player_device_type[1]=PLAYER_DEVICE_JOYSTICK_1;
        r.input.player_device_controls_active[1]=1;
        let rat=r.animal("CRAT",variant,[anchor[0],anchor[1]+4.]);
        r.engine.play_game_active=true;
        r.display.screen_x=1280;r.display.screen_y=720;r.display.virtual_x=533.3333;r.display.virtual_y=300.;
        r.split.is_wanted=true;r.split_update();assert!(r.split.is_on());
        r.input.player_device_button_pressed[1][SPECIAL_2 as usize]=true;
        r.play(30);
        assert!(r.is_aiming(elf),"player 2 aim");
        r.input.player_device_button_unpressed[1][SPECIAL_2 as usize]=true;
        r.play(45);
        assert!(!r.is_aiming(elf),"capture aim must clear");
        assert!(r.is_friend_of(rat,elf),"variant {variant} captured by player2");
        let before=r.place(rat);
        // Other hostile creatures can be closer to player 1 than the Elf.
        let enemy=r.foe("CRAT",[anchor[0]+6.,anchor[1]]);
        r.mem[enemy.hits_max()]=50;
        r.mem[enemy.hits()]=50;
        r.mem[soldier.hits_max()]=100;
        r.mem[soldier.hits()]=100;
        r.mem.set(elf.y(),anchor[1]+16.);
        let owner_start=r.place(elf);
        let distance_before=(owner_start[0]-before[0]).hypot(owner_start[1]-before[1]);
        r.play(180);
        let owner_after=r.place(elf);
        let following=r.place(rat);
        let distance_after=(owner_after[0]-following[0]).hypot(owner_after[1]-following[1]);
        assert!(distance_after<distance_before,"rat must close distance to player 2: {distance_before}->{distance_after}");
        let after=r.place(rat);
        println!("CELLR000 player2 variant {variant} rat {before:?} -> {after:?} target {} state {} timer {}",r.mem.get(rat.target()),r.mem[rat.ai_state()],r.mem.get(rat.ai_timer()));
        assert!((after[0]-before[0]).hypot(after[1]-before[1])>1.5,"actual room rat must move after capture");
    }
}
/// Optional local developer diagnosis from a copied, read-only QA save.
/// Never writes, ships or requires the player's save for the normal suite.
#[test]
fn rat_qa_save_live_diagnostic() {
    let Some(path)=std::env::var_os("SOULFU_RAT_QA_SAVE") else{return;};
    let path=std::path::PathBuf::from(path);
    let mut r=TestRoom::new();
    let load=|r:&mut TestRoom|{
        let file=r.fopen(path.to_str().unwrap(),"rb");
        assert_ne!(file,NULL);
        r.load_campaign_data(file,0);r.files.close(file);
    };
    load(&mut r);
    let number=r.map.map_current_room;
    r.call("MAPGEN.SETCURRENTROOM",&[number as i32]);
    load(&mut r); // the actual WLOADER preserves the fully serialized actors
    r.engine.play_game_active=true;
    let elf=Character::nth(u32::from(r.mem.u16(LOCAL_PLAYER_CHARACTER)));
    let rat=Character::nth(r.tame_get(elf.number() as i32,2)as u32);
    assert!(r.is_friend_of(rat,elf));
    r.input.player_device_type[0]=PLAYER_DEVICE_KEYBOARD;
    let dump=|r:&TestRoom,label:&str|{
        let pos=r.mem.get(rat.position());
        let owner=r.mem.get(elf.position());
        let floor=|x,y|r.room_heightmap_height(r.common.roombuffer,x,y);
        let [x,y,_]=pos;
        let dx=owner[0]-x;let dy=owner[1]-y;let dist=dx.hypot(dy);
        println!("{label} room {} elf {:?} rat {:?} goto {:?} vel {:?} floor {} water {} action {} dact {} frame {} ai {} timer {} flags {} hold {} dist {}",
            r.map.map_current_room,owner,pos,r.mem.get(rat.goto()),r.mem.get(rat.velocity()),r.mem.get(rat.floor_z()),r.room.room_water_level,
            r.mem[rat.action()],r.mem[rat.default_action()],r.mem.get(rat.frame()),r.mem[rat.ai_state()],r.mem.get(rat.ai_timer()),r.mem.get(rat.flags()),r.tame_holding(rat),dist);
        for steps in 0..=12{
            let t=(steps as f32*0.6)/dist.max(0.01);
            let p=[x+dx*t,y+dy*t];
            let side=[dy/dist.max(0.01)*0.9,-dx/dist.max(0.01)*0.9];
            println!("  s{steps} xy {p:?} center {} left {} right {}",floor(p[0],p[1]),floor(p[0]+side[0],p[1]+side[1]),floor(p[0]-side[0],p[1]-side[1]));
        }
    };
    dump(&r,"loaded");
    for n in 0..6 {
        r.play(60);
        dump(&r,&format!("tick {}",60*(n+1)));
    }
    let rooms=super::forest_tests::neighbors(&r,number as i32);
    println!("connected rooms: {rooms:?}");
    if let Some(next)=rooms.into_iter().find(|&n|r.map_get(n,MAP_ROOM_SRF)==Some(r.file("TOWNST0",SDF_FILE_IS_SRF)as i32)) {
        println!("native transfer to {next} -> {}",r.call("CDOOR.CHANGEROOM",&[next,0]));
        dump(&r,"after transfer");
        r.play(60);
        dump(&r,"after transfer, tick60");
    }
}
/// Castle's pre-Cellar staircase (TOWNST0), with the real roster seeded by
/// the playtest. No manufactured animal, emptied room, or teleport recovery.
#[test]
fn native_castle_rat_capture_ignores_stale_other_player_aim() {
    let mut r=TestRoom::new();
    let elf=r.spawn_player([0.,0.],ELF);
    r.engine.play_game_active=true;
    r.call("MAPGEN.SETUP",&[]);
    let srf=r.file("TOWNST0",SDF_FILE_IS_SRF);
    let n=(0..r.map.num_map_room as i32).find(|&n|r.map_get(n,MAP_ROOM_SRF)==Some(srf as i32)).unwrap();
    r.mem[MAP_ROOM_DATA+n as u32*40+10]=114; // live QA native roster
    r.call("MAPGEN.SETCURRENTROOM",&[n]);
    let rat_script=r.file("CRAT",SDF_FILE_IS_RUN);
    let rats:Vec<_>=(0..MAX_CHARACTER).map(|i|Character::nth(u32::from(i)))
        .filter(|&ch|r.is_alive(ch) && r.mem[ch.team()]==TEAM_MONSTER
            && r.object.main_character_script_start[ch.number() as usize]==rat_script
            && r.mem[ch.equip_colors(0)]<128).collect();
    assert!(!rats.is_empty(),"real Castle room has a common rat");
    let floor=|r:&TestRoom,p:[f32;2]|r.room_heightmap_height(r.common.roombuffer,p[0],p[1]);
    let props:Vec<_>=(0..MAX_CHARACTER).map(|i|Character::nth(u32::from(i)))
        .filter(|&c|r.is_alive(c)&&r.mem[c.team()]==TEAM_NEUTRAL
            && r.mem.get(c.flags())&CHAR_NO_COLLISION==0 && r.mem.get(c.box_size())>0.2)
        .map(|c|(r.place(c),r.mem.get(c.box_size()))).collect();
    let free=|p:[f32;2]|props.iter().all(|&(q,rad)|(p[0]-q[0]).hypot(p[1]-q[1])>rad+1.4);
    let mut chosen=None;
    for &rat in &rats{
        let p=r.place(rat);let z=floor(&r,p);
        for d in [[1.,0.],[-1.,0.],[0.,1.],[0.,-1.],[0.707,0.707],[-0.707,0.707],[0.707,-0.707],[-0.707,-0.707]] {
            let anchor=[p[0]+d[0]*4.5,p[1]+d[1]*4.5];
            let clear=(0..6).all(|i|{
                let distance=4.5+i as f32*2.5;
                let q=[p[0]+d[0]*distance,p[1]+d[1]*distance];
                free(q) && (floor(&r,q)-z).abs()<1.1
                    && [-1.0,1.0].into_iter().all(|side|(floor(&r,[q[0]+d[1]*side,q[1]-d[0]*side])-z).abs()<1.2)
            });
            if clear {chosen=Some((rat,anchor,d));break;}
        }
        if chosen.is_some(){break;}
    }
    let (rat,anchor,away)=chosen.expect("native Castle capture and retreat corridor among the actual props");
    // This regression isolates ownership/control from combat, retaining every
    // authored collidable prop and door. Only unrelated hostiles are removed.
    for i in 0..MAX_CHARACTER {
        let c=Character::nth(u32::from(i));
        if c!=rat && r.is_alive(c) && r.mem[c.team()]==TEAM_MONSTER{r.obj_destroy(c.ptr());}
    }
    let z=floor(&r,anchor);
    r.mem.set_floats(elf.ptr(),&[anchor[0],anchor[1],z,anchor[0],anchor[1]]);
    r.mem.set(elf.floor_z(),z);r.mem.set(elf.velocity(),[0.;3]);
    r.mem.set(elf.invincible_timer(),600);
    r.mem.set(rat.velocity(),[0.;3]);
    r.stats(elf,1,20);
    r.input.player_device_type[0]=PLAYER_DEVICE_KEYBOARD;
    let stale_p2=|r:&mut TestRoom|{
        // Leaving a previous split game may leave an old aim slot even
        // after the hero's actor number is reused by a fresh solo hero.
        r.mem.set_u16(LOCAL_PLAYER_CHARACTER,MAX_CHARACTER);
        r.mem.set_u16(LOCAL_PLAYER_CHARACTER+2,elf.number());
        r.mem[elf.event()]=SPECIAL_2;
        r.aim_set(elf.number() as i32,1,12000);
        assert_eq!(r.aim_get(elf.number()as i32,0),1);
        r.mem.set_u16(LOCAL_PLAYER_CHARACTER+2,MAX_CHARACTER);
        r.mem.set_u16(LOCAL_PLAYER_CHARACTER,elf.number());
        assert_eq!(r.aim_get(elf.number()as i32,0),0);
    };
    stale_p2(&mut r);
    // The old aim_users enumerator returns this Elf even though P1 isn't
    // aiming. Consequently its companion was reset to its own xy each tick.
    assert_eq!(r.aim_users(TAME).count(),0,"stale P2 ring must not become P1's active ring");
    r.tame(elf,45);
    assert!(r.is_friend_of(rat,elf),"real input captures the authored Castle rat");
    assert_eq!(r.aim_users(TAME).count(),0,"capture consumes its ring");
    stale_p2(&mut r);
    assert!(!r.tame_holding(rat),"stale foreign slot must not freeze the captured rat");
    let from=r.place(rat);let hero_start=r.place(elf);
    r.point(away);r.play(65);r.point([0.,0.]);r.play(90);
    let to=r.place(rat);let hero_end=r.place(elf);
    let dist=|a:[f32;2],b:[f32;2]|(a[0]-b[0]).hypot(a[1]-b[1]);
    println!("real TOWNST0 native roster rat {:?} -> {:?}, owner {:?} -> {:?}",from,to,hero_start,hero_end);
    assert!(dist(hero_start,hero_end)>4.0,"owner actually walked beyond resting follow distance");
    assert!(dist(from,to)>2.0,"rat must physically move despite stale aim");
    assert!(dist(hero_end,to)<dist(hero_end,from),"rat closes distance to its own moving Elf");
}

// The real status HUD calls WBAG.CharacterName on every visible frame, even
// when no inventory is open. Merely obtaining the pet's name must not reset
// its AI countdown or waypoint, which otherwise freezes it forever at timer 5.
#[test]
fn companion_hud_name_query_never_freezes_tamed_rat() {
    for (species,variant) in [("CRAT",0),("CRAT",1),("CTRANCH",0)] {
        let (mut room, elf, pet)=new_elf(species,variant,1,20);
        room.tame(elf,45);
        assert!(room.is_friend_of(pet,elf),"captured {species} variant {variant}");
        let name_arg=[pet.ptr() as i32];
        room.mem.set(pet.ai_timer(),9);
        let [x,y]=room.mem.get(pet.goto());
        room.mem.set(pet.goto(),[x+1.0,y+1.0]);
        let previous=room.mem.get(pet.goto());
        room.call("WBAG.CHARACTERNAME",&name_arg);
        assert_eq!(room.mem.get(pet.ai_timer()),9,"name query changed {species} decision timer");
        assert_eq!(room.mem.get(pet.goto()),previous,"name query changed {species} walking destination");
        let before=room.place(pet);
        let own_before=room.place(elf);
        room.point([1.,0.]);
        for _ in 0..180 {
            room.play(1);
            // WSTATUS.DrawCompanions -> WBAG.CharacterName -> GetName
            room.call("WBAG.CHARACTERNAME",&name_arg);
        }
        let after=room.place(pet);
        let own_after=room.place(elf);
        assert!((own_after[0]-own_before[0]).hypot(own_after[1]-own_before[1])>5.0);
        assert!((after[0]-before[0]).hypot(after[1]-before[1])>2.0,
            "{species} variant {variant} remained at {before:?} despite the HUD and moving Elf {own_after:?}");
    }
}

#[test]
fn talk_companion_marker_only_on_living_tamed_fauna() {
    let (mut room, elf, rat) = new_elf("CRAT",0,1,20);
    let wild = room.animal("CRAT",0,[10.,5.]);
    assert!(room.tamed_marker_characters().is_empty());
    room.tame(elf,40);
    assert_eq!(room.tamed_marker_characters(),vec![rat]);
    assert!(!room.is_visible_companion(wild));
    room.mem[rat.hits()]=0;
    assert!(room.tamed_marker_characters().is_empty());
    room.mem[rat.hits()]=1;
    room.mem.set(rat.owner(),MAX_CHARACTER);
    assert!(room.tamed_marker_characters().is_empty());
}

#[test]
fn talk_companion_overlay_selects_only_the_five_command_icons() {
    let mut room=TestRoom::new();
    let hero=room.spawn_player([0.,0.],ELF);
    let mut excluded = None;
    for image in ["=ASK","=CHARGE","=FOLLOW","=STAND","=THROUGH","=GHEART","=EXCLAIM"] {
        let ptr=room.call_with_floats("PEXCLAIM.EFFECT",&[1],&[0.,0.,3.,2.]) as Ptr;
        let part=Particle::from_ptr(ptr).unwrap();
        let data=room.file(image,SDF_FILE_IS_RGB);
        room.model_slot_set_ptr(part.image().ptr(),data);
        if image == "=EXCLAIM" { excluded=Some(part.number()); }
    }
    let overlay=room.talk_overlay_particles();
    assert_eq!(overlay.len(),6);
    assert!(!overlay.contains(&excluded.unwrap()));
    room.mem[hero.action()]=ACTION_STAND;
    room.call_for(hero,"ITALK.EVENT",&[]);
    assert_eq!(room.talk_overlay_particles().len(),7);
}
#[test]
fn survival_companion_collects_real_heart_and_returns_to_follow() {
    let (mut room,elf,rat)=new_elf("CRAT",0,1,20);
    room.tame(elf,40);
    assert!(room.is_friend_of(rat,elf));
    fauna_issue_order(&mut room,elf,4);
    let before=room.mem[rat.hits_max()];
    room.mem[rat.hits()]=before;
    let p=room.place(rat);
    let z=room.mem.get(rat.z());
    room.call_with_floats("PHEART.EFFECT",&[0],&[p[0]+6.,p[1],z+2.,0.,0.,0.]);
    let heart=room.particles("PHEART")[0];
    for _ in 0..600 {
        room.play(1);
        if room.mem[heart.alpha()]==253 { break; }
    }
    assert_eq!(room.mem[heart.alpha()],253,"real heart settled");
    room.mem[rat.hits()]=before-1;
    room.mem[rat.hits_tapped()]=0;
    fauna_issue_order(&mut room,elf,2);
    assert_eq!(room.mem[rat.ai_mode()],137);
    room.play(150);
    assert_eq!(room.mem[rat.hits()],before,"companion should collect real heart in survival");
    assert_eq!(room.mem[rat.ai_mode()],137);
    fauna_issue_order(&mut room,elf,1);
    assert_ne!(room.mem[rat.ai_mode()],137);
}
#[test]
fn survival_companion_escapes_enemy_without_attacking() {
    let (mut room,elf,rat)=new_elf("CRAT",0,1,20);
    room.tame(elf,40);
    let p=room.place(rat);
    let enemy=room.foe("CSQUIRE",[p[0]+3.,p[1]]);
    let distance=|r:&TestRoom|{let a=r.place(rat);let b=r.place(enemy);(a[0]-b[0]).hypot(a[1]-b[1])};
    let before=distance(&room);
    fauna_issue_order(&mut room,elf,2);
    room.play(90);
    assert!(distance(&room)>before+2.0,"escape should increase distance: {before} -> {}",distance(&room));
    assert_eq!(room.lost(enemy),0,"survival does not initiate combat");
    assert_eq!(room.mem[rat.ai_mode()],137);
}