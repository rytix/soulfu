// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What G'nomes make with Tinker, with the scripts of `datadir`.

use super::test_room::TestRoom;
use crate::prelude::*;

const SOLDIER: u8 = 0;
const GNOME: u8 = 3;

const RIGHT: u8 = 1;
const SPECIAL_1: u8 = 2;

// Items
const TINKER: u16 = 7;
const GONNE: u16 = 8;
const AMMO_10: u16 = 20;
const AMMO_9: u16 = 21;
const SNIPER: u16 = 296;
const BAZOOKA: u16 = 304;

// What the wheel has
const AMMO_SECTOR: i32 = 1;
const SNIPER_SECTOR: i32 = 5;
const BAZOOKA_SECTOR: i32 = 6;
const FIRST_HAT_SECTOR: i32 = 7;
const TANKE_SECTOR: i32 = 13;
const COPTER_SECTOR: i32 = 15;

const COLLECTOR: u8 = 1;
const SCANNER: u8 = 2;
const SIGHTS: u8 = 3;
const ENGINEER: u8 = 4;
const GUARDIAN: u8 = 5;
const CROWN: u8 = 6;

const WHEEL_SECTORS: i32 = 0;
const WHEEL_PICKED: i32 = 1;

fn new_gnome(intelligence: u8, level: u8) -> (TestRoom, Character) {
    let mut room = TestRoom::new();
    let gnome = room.spawn_player([0.0, 0.0], GNOME);
    room.mem[gnome.intelligence()] = intelligence;
    room.mem[gnome.level()] = level;
    room.mem.set(gnome.spin(), 0);
    (0..16).for_each(|i| room.mem.set_item(gnome.item(i), 0));
    room.mem.set_item(gnome.weapon(SPECIAL_1 as u32), TINKER);
    room.mem.set_item(gnome.weapon(RIGHT as u32), 0);
    (room, gnome)
}

impl TestRoom {
    fn wheel_of(&self, ch: Character) -> [i32; 2] {
        [WHEEL_SECTORS, WHEEL_PICKED].map(|what| self.wheel_get(ch.number() as i32, what))
    }

    /// Everything that a player does to make something.
    fn tinker(&mut self, ch: Character, sector: i32) {
        self.hold_button(ch, SPECIAL_1);
        self.run(5);
        assert_eq!(self.wheel_of(ch), [16, 0]);
        self.wheel_set(ch.number() as i32, WHEEL_PICKED, sector);
        self.let_go_of(ch, SPECIAL_1);
        self.run(1);
        assert_eq!(self.wheel_of(ch), [0, 0]);
        self.run(60);
    }

    /// Without the luck that it needs the first time.
    fn wear(&mut self, ch: Character, hat: u8) {
        self.mem[ch.hats_known()] |= 1 << hat;
        self.mem[ch.hat_worn()] = 0;
        self.call_for(ch, "INVENT.USEHAT", &[ch.ptr() as i32, hat as i32]);
    }

    fn chance(&mut self, ch: Character, sector: i32) -> i32 {
        self.call_for(ch, "INVENT.CHANCEOFWORKING", &[ch.ptr() as i32, sector])
    }

    fn has(&self, ch: Character, item: u16) -> bool {
        (0..16).any(|i| self.mem.item(ch.item(i)) == item)
    }

    fn target(&mut self, place: [f32; 2]) -> Character {
        let enemy = self.spawn("CSQUIRE", place, TEAM_MONSTER, 0);
        self.mem.set(enemy.ai_timer(), 0);
        self.mem[enemy.hits_max()] = 100;
        self.mem[enemy.hits()] = 100;
        (0..7).for_each(|kind| self.mem[enemy.defense(kind)] = 0);
        enemy
    }

    fn shoot(&mut self, ch: Character) {
        self.hold_button(ch, RIGHT);
        self.run(3);
        self.let_go_of(ch, RIGHT);
        self.run(130);
    }

    fn particles(&self, script: &str) -> Vec<Particle> {
        let file = self.file(script, SDF_FILE_IS_RUN);
        let is_it = |i: &u16| {
            self.object.main_particle_on[*i as usize] != 0
                && self.object.main_particle_script_start[*i as usize] == file
        };
        (0..MAX_PARTICLE).filter(is_it).map(|i| Particle::nth(i as u32)).collect()
    }
}

// ---- the wheel

#[test]
fn tinker_makes_what_the_wheel_shows() {
    let (mut room, gnome) = new_gnome(50, 1);
    room.tinker(gnome, AMMO_SECTOR);
    assert!(room.has(gnome, AMMO_10));
    let before = room.mem[gnome.hits()];
    room.tinker(gnome, 0);
    assert_eq!(room.mem[gnome.hits()], before, "the center does nothing");
}

#[test]
fn guns_pick_their_own_shots() {
    for (gun, sector) in [(GONNE, AMMO_SECTOR), (SNIPER, SNIPER_SECTOR), (BAZOOKA, BAZOOKA_SECTOR)] {
        let (mut room, gnome) = new_gnome(50, 10);
        room.equip(gnome, RIGHT, gun);
        room.hold_button(gnome, SPECIAL_1);
        room.run(5);
        room.hold_button(gnome, RIGHT);
        room.run(1);
        assert_eq!(room.wheel_of(gnome), [16, sector]);
        assert!((ACTION_SPECIAL_10..=ACTION_SPECIAL_11).contains(&(room.mem[gnome.action()] as usize)));
    }
}

#[test]
fn the_wheel_closes_when_somebody_interrupts() {
    let (mut room, gnome) = new_gnome(50, 1);
    room.hold_button(gnome, SPECIAL_1);
    room.run(5);
    room.mem[gnome.action()] = ACTION_STUN_BEGIN as u8;
    room.mem[gnome.default_action()] = ACTION_STUN as u8;
    room.run(1);
    assert_eq!(room.wheel_of(gnome), [0, 0]);
    room.let_go_of(gnome, SPECIAL_1);
    room.run(60);
    assert_eq!(room.wheel_of(gnome), [0, 0]);
}

// ---- how well it works

#[test]
fn gnomes_are_better_with_vehicles_but_cant_skip_the_intelligence() {
    let (mut room, gnome) = new_gnome(25, 1);
    let chance = room.chance(gnome, TANKE_SECTOR);
    assert_eq!(chance, (200 - (45 - 25) * 5) / 2 + 10);
    room.mem[gnome.level()] = 5;
    assert_eq!(room.chance(gnome, TANKE_SECTOR), chance + 5);
    room.mem[gnome.level()] = 8;
    assert_eq!(room.chance(gnome, TANKE_SECTOR), chance + 10);
    room.mem[gnome.class()] = SOLDIER;
    assert_eq!(room.chance(gnome, TANKE_SECTOR), chance - 10);
    room.mem[gnome.class()] = GNOME;
    room.wear(gnome, ENGINEER);
    assert_eq!(room.chance(gnome, TANKE_SECTOR), chance + 10, "too stupid for this hat");
    room.mem[gnome.intelligence()] = 35;
    assert_eq!(room.chance(gnome, TANKE_SECTOR), 90, "that's the most");
    room.mem[gnome.intelligence()] = 24;
    assert_eq!(room.chance(gnome, TANKE_SECTOR), 0);
}

#[test]
fn hats_have_to_be_learned_once() {
    let (mut room, gnome) = new_gnome(19, 1);
    let collector = FIRST_HAT_SECTOR;
    room.tinker(gnome, collector);
    assert_eq!((room.mem[gnome.hats_known()], room.mem[gnome.hat_worn()]), (0, 0));
    room.mem[gnome.intelligence()] = 20;
    assert_eq!(room.chance(gnome, collector), 70);
    let hits = room.mem[gnome.hits()];
    for _ in 0..20 {
        if room.mem[gnome.hat_worn()] == 0 {
            room.tinker(gnome, collector);
        }
    }
    assert_eq!((room.mem[gnome.hats_known()], room.mem[gnome.hat_worn()]), (1 << COLLECTOR, COLLECTOR));
    assert_eq!(room.mem[gnome.hits()], hits, "going wrong is free");
    assert_eq!(room.chance(gnome, collector), 100);
    room.tinker(gnome, collector);
    assert_eq!((room.mem[gnome.hats_known()], room.mem[gnome.hat_worn()]), (1 << COLLECTOR, 0));
}

// ---- what hats do

#[test]
fn the_guardian_hat_is_armor() {
    let (mut room, gnome) = new_gnome(40, 1);
    let defense = |room: &TestRoom| [0, 1, 3].map(|kind| room.mem[gnome.defense(kind)]);
    room.run_function(gnome, FAST_FUNCTION_DEFENSERATING);
    let [edge, bash, fire] = defense(&room);
    room.wear(gnome, GUARDIAN);
    assert_eq!(defense(&room), [edge + 4, bash + 4, fire + 2]);
    room.mem[gnome.intelligence()] = 39;
    room.run_function(gnome, FAST_FUNCTION_DEFENSERATING);
    assert_eq!(defense(&room), [edge, bash, fire]);
}

#[test]
fn sights_and_smart_gnomes_handle_guns_better() {
    let (mut room, gnome) = new_gnome(30, 1);
    room.mem[gnome.dexterity()] = 10;
    let handling = |room: &mut TestRoom| room.call_for(gnome, "INVENT.HANDLING", &[gnome.ptr() as i32]);
    assert_eq!(handling(&mut room), 10 + 7);
    room.wear(gnome, SIGHTS);
    assert_eq!(handling(&mut room), 10 + 7 + 5);
    room.mem[gnome.class()] = SOLDIER;
    assert_eq!(handling(&mut room), 10);
}

#[test]
fn the_collector_pulls_coins() {
    let coins_and_money = |hat: u8| {
        let (mut room, gnome) = new_gnome(20, 1);
        room.mem.set(gnome.money(), 0);
        let script = room.file("PCOIN", SDF_FILE_IS_RUN);
        room.obj_spawn(PARTICLE, 5.0, 0.0, 0.3, script, MAX_PARTICLE);
        let coin = room.particles("PCOIN")[0];
        room.mem[coin.number_shown()] = 1;
        room.run(60);
        if hat != 0 {
            room.wear(gnome, hat);
        }
        room.run(100);
        (room.particles("PCOIN").len(), room.mem.get(gnome.money()))
    };
    assert_eq!(coins_and_money(0), (1, 0));
    assert_eq!(coins_and_money(COLLECTOR), (0, 1));
}

#[test]
fn the_scanner_marks_chests_and_hidden_enemies() {
    let (mut room, gnome) = new_gnome(25, 1);
    room.spawn("CCHEST", [10.0, 0.0], TEAM_NEUTRAL, 0);
    let enemy = room.target([0.0, 10.0]);
    room.run(30);
    assert_eq!(room.particles("PEXCLAIM").len(), 0);
    room.wear(gnome, SCANNER);
    room.run(3);
    assert_eq!(room.particles("PEXCLAIM").len(), 1);
    room.mem[enemy.alpha()] = 30;
    room.run(24);
    assert_eq!(room.particles("PEXCLAIM").len(), 2, "one for each");
}

#[test]
fn the_crown_repairs_vehicles() {
    let (mut room, gnome) = new_gnome(50, 1);
    room.object.global_spawn_owner = gnome.number();
    let tanke = room.spawn("CTANKE", [6.0, 0.0], TEAM_GOOD, 0);
    room.mem.set(tanke.owner(), gnome.number());
    room.mem[tanke.hits()] = 2;
    room.wear(gnome, CROWN);
    room.run(312 * 2);
    assert_eq!(room.mem[tanke.hits()], 4);
}

// ---- guns

#[test]
fn the_sniper_has_its_own_shots() {
    let (mut room, gnome) = new_gnome(30, 5);
    room.tinker(gnome, SNIPER_SECTOR);
    assert!(!room.has(gnome, SNIPER), "it needs level 6");
    room.mem[gnome.level()] = 6;
    room.tinker(gnome, SNIPER_SECTOR);
    assert!(room.has(gnome, SNIPER));
    assert_eq!(room.mem[gnome.shots(0)], 6);
    room.tinker(gnome, SNIPER_SECTOR);
    room.tinker(gnome, SNIPER_SECTOR);
    assert_eq!((room.mem[gnome.shots(0)], room.mem[gnome.shots(1)]), (12, 0));

    let enemy = room.target([12.0, 0.0]);
    room.equip(gnome, RIGHT, SNIPER);
    room.shoot(gnome);
    assert_eq!(room.mem[gnome.shots(0)], 11);
    assert!((7 + 1..=9 + 1).contains(&(100 - room.mem[enemy.hits()])), "{}", room.mem[enemy.hits()]);

    room.mem[gnome.shots(0)] = 0;
    let hits = room.mem[enemy.hits()];
    room.shoot(gnome);
    assert_eq!((room.mem[gnome.shots(0)], room.mem[enemy.hits()]), (0, hits));
}

#[test]
fn cartridges_go_through_armor() {
    let (mut room, gnome) = new_gnome(30, 6);
    let enemy = room.target([12.0, 0.0]);
    let mut bonus = |defense: u8, mastery: i32| {
        room.mem[enemy.defense(0)] = defense;
        room.call_for(gnome, "PGONNE.CARTRIDGEBONUS", &[enemy.ptr() as i32, mastery])
    };
    assert_eq!([bonus(0, 0), bonus(4, 0), bonus(5, 0), bonus(20, 0), bonus(200, 0)], [5, 5, 6, 10, 5]);
    assert_eq!([bonus(0, 4), bonus(5, 4), bonus(20, 4)], [9, 9 + 5, 9 + 9 + 10]);
}

#[test]
fn rockets_hurt_groups_but_no_friends() {
    let (mut room, gnome) = new_gnome(45, 8);
    room.mem[gnome.shots(1)] = 2;
    room.equip(gnome, RIGHT, BAZOOKA);
    let enemies = [[12.0, 0.0], [13.0, 4.0]].map(|place| room.target(place));
    let friend = room.target([12.0, -4.0]);
    room.mem[friend.team()] = TEAM_GOOD;
    room.shoot(gnome);
    assert_eq!(room.mem[gnome.shots(1)], 1);
    // Being good with it helps against more than one
    let lost = enemies.map(|enemy| 100 - room.mem[enemy.hits()]);
    assert_eq!(lost, [6 + 2 + 1; 2]);
    assert_eq!(room.mem[friend.hits()], 100);
}

#[test]
fn others_cant_use_these_guns() {
    let (mut room, gnome) = new_gnome(50, 10);
    let mut can_use = |class: u8, item: u16| {
        room.mem[gnome.class()] = class;
        room.call_for(gnome, "INVENT.CANUSE", &[gnome.ptr() as i32, item as i32]) != 0
    };
    assert!(can_use(GNOME, SNIPER) && can_use(GNOME, BAZOOKA) && can_use(SOLDIER, GONNE));
    assert!(!can_use(SOLDIER, SNIPER) && !can_use(SOLDIER, BAZOOKA));
}

#[test]
fn balls_still_come_from_the_bag() {
    let (mut room, gnome) = new_gnome(20, 1);
    room.mem.set_item(gnome.item(0), AMMO_10);
    room.equip(gnome, RIGHT, GONNE);
    room.shoot(gnome);
    assert_eq!(room.mem.item(gnome.item(0)), AMMO_9);
}

#[test]
fn vehicles_can_go_wrong_and_right() {
    let (mut room, gnome) = new_gnome(45, 1);
    room.mem[gnome.hits_max()] = 200;
    let mut copters = 0;
    let mut lost = vec![];
    for _ in 0..12 {
        room.mem[gnome.hits()] = 200;
        room.mem[gnome.action()] = ACTION_STAND;
        room.tinker(gnome, COPTER_SECTOR);
        for i in (0..MAX_CHARACTER).filter(|i| room.object.main_character_on[*i as usize] != 0).collect::<Vec<_>>() {
            let ch = Character::nth(i as u32);
            if ch != gnome && room.mem.get(ch.owner()) == gnome.number() {
                copters += 1;
                assert_eq!(room.mem[ch.hits()], 12 + 3);
                room.obj_destroy(ch.ptr());
            }
        }
        lost.push(200 - room.mem[gnome.hits()]);
    }
    assert!(copters >= 6, "{copters}");
    assert!(lost.iter().all(|hits| [0, 8].contains(hits)), "{lost:?}");
    assert_eq!(copters + lost.iter().filter(|hits| **hits != 0).count(), 12);
}

#[test]
fn hats_and_shots_stay_with_a_gnome_who_changes_shape() {
    let (mut room, gnome) = new_gnome(50, 10);
    room.wear(gnome, CROWN);
    room.mem[gnome.shots(0)] = 5;
    room.mem[gnome.shots(1)] = 3;
    let kept = |room: &TestRoom| {
        [gnome.hats_known(), gnome.hat_worn(), gnome.shots(0), gnome.shots(1)].map(|field| room.mem[field])
    };
    let before = kept(&room);
    assert_eq!(before, [1 << CROWN, CROWN, 5, 3]);
    let wuff = room.file("CWUFF", SDF_FILE_IS_RUN);
    room.call_for(gnome, "IMORPH.MORPHTARGET", &[gnome.ptr() as i32, wuff as i32, 0]);
    assert_eq!(room.object.main_character_script_start[gnome.number() as usize], wuff);
    assert_eq!(kept(&room), before);
}
