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
    for (gun, sector) in [(GONNE, AMMO_SECTOR), (SNIPER, AMMO_SECTOR), (BAZOOKA, BAZOOKA_SECTOR)] {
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
    assert_eq!(room.chance(gnome, TANKE_SECTOR), 0, "only Gnomes can build inventions");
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
fn the_sniper_and_gonne_use_the_same_rounds() {
    let (mut room, gnome) = new_gnome(30, 5);
    room.tinker(gnome, SNIPER_SECTOR);
    assert!(!room.has(gnome, SNIPER), "it needs level 6");
    room.mem[gnome.level()] = 6;
    room.tinker(gnome, SNIPER_SECTOR);
    assert!(room.has(gnome, SNIPER));
    assert_eq!(room.ammo_get(gnome.ptr() as i32, 0), 6);
    assert_eq!(room.mem[gnome.shots(0)], 0);
    room.tinker(gnome, SNIPER_SECTOR);
    room.tinker(gnome, SNIPER_SECTOR);
    assert_eq!((room.ammo_get(gnome.ptr() as i32, 0), room.mem[gnome.shots(1)]), (18, 0));

    let enemy = room.target([12.0, 0.0]);
    room.equip(gnome, RIGHT, SNIPER);
    room.shoot(gnome);
    assert_eq!(room.ammo_get(gnome.ptr() as i32, 0), 17);
    assert!((7 + 1..=9 + 1).contains(&(100 - room.mem[enemy.hits()])), "{}", room.mem[enemy.hits()]);

    room.equip(gnome, RIGHT, GONNE);
    room.shoot(gnome);
    assert_eq!(room.ammo_get(gnome.ptr() as i32, 0), 16);
    (0..16).for_each(|i| room.mem.set_item(gnome.item(i), 0));
    room.equip(gnome, RIGHT, SNIPER);
    let hits = room.mem[enemy.hits()];
    room.shoot(gnome);
    assert_eq!((room.ammo_get(gnome.ptr() as i32, 0), room.mem[enemy.hits()]), (0, hits));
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
    assert!(can_use(GNOME, SNIPER) && can_use(GNOME, BAZOOKA) && can_use(GNOME, GONNE));
    assert!(!can_use(SOLDIER, SNIPER) && !can_use(SOLDIER, BAZOOKA) && !can_use(SOLDIER, GONNE));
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

// The ordinary item paths, not a separate reserve attached to either weapon.
#[test]
fn ammo_stacks_craft_pickup_purchase_transfer_and_discard() {
    use super::ammo::item_for;
    let (mut room, player) = new_gnome(50, 10);
    let address = player.ptr() as i32;
    room.mem.set_item(player.item(3), item_for(49));
    room.tinker(player, AMMO_SECTOR);
    assert_eq!(room.ammo_get(address, 0), 59);
    assert_eq!(room.mem.item(player.item(3)), item_for(50));
    assert_eq!(room.mem.item(player.item(0)), item_for(9));

    // Native inventory path: move 9 rounds onto a stack of 45 and keep the 4-round excess.
    room.mem.set_item(player.item(3), item_for(45));
    let window = room.open_status(player);
    assert_ne!(room.call_as(window.ptr(), "WSTATUS.ICONSWAP", &[224, 227]), 0);
    assert_eq!(room.mem.item(player.item(3)), item_for(50));
    assert_eq!(room.mem.item(player.item(0)), item_for(4));
    room.mem.set_item(window.shop_item(0), AMMO_10);
    room.mem.set(player.money(), 1000);
    // The selected inventory slot is already a stack; a purchase must not exchange it.
    assert_ne!(room.call_as(window.ptr(), "WSTATUS.ICONSWAP", &[140, 224]), 0);
    assert_eq!(room.mem.item(player.item(0)), item_for(14));
    assert_eq!(room.mem.item(player.item(3)), item_for(50));
    assert_eq!(room.mem.get(player.money()), 1000, "ammunition retains its original price");
    // The pickup function used by drops and chests can add to a full bag if there is room in a stack.
    for i in 0..16 {
        if i != 0 && i != 3 {
            room.mem.set_item(player.item(i), 34);
        }
    }
    assert_ne!(room.call_for(player, "GENERIC.GIVEITEMTOCHARACTER", &[address, AMMO_10 as i32]), 0);
    assert_eq!(room.mem.item(player.item(0)), item_for(24));
    assert_eq!(room.call_for(player, "GENERIC.GIVEITEMTOCHARACTER", &[address, item_for(27) as i32]), 0);
    assert_eq!(room.ammo_get(address, 0), 74);
    room.tinker(player, AMMO_SECTOR);
    assert_eq!(room.mem.item(player.item(0)), item_for(34));
    room.mem.set_item(window.shop_item(0), AMMO_10);
    assert_ne!(room.call_as(window.ptr(), "WSTATUS.ICONSWAP", &[140, 224]), 0);
    assert_eq!(room.mem.item(player.item(0)), item_for(44));
    assert_eq!(room.call_as(window.ptr(), "WSTATUS.ICONSWAP", &[140, 224]), 0);
    assert_eq!(room.ammo_get(address, 0), 94);
    assert_ne!(room.call_as(window.ptr(), "WSTATUS.ICONSWAP", &[224, 140]), 0);
    assert_eq!(room.ammo_get(address, 0), 50, "selling removes exactly the selected stack");
    assert_ne!(room.call_as(window.ptr(), "WSTATUS.ICONSWAP", &[227, 254]), 0);
    assert_eq!(room.ammo_get(address, 0), 0, "discard removes exactly the selected stack");
}

fn ammo_players(room: &mut TestRoom, count: u32) -> Vec<Character> {
    let mut players = Vec::new();
    for i in 0..count {
        let player = room.spawn_player([i as f32 * 8.0 - 10.0, 0.0], GNOME);
        for slot in 0..16 {
            room.mem.set_item(player.item(slot), 0);
        }
        for field in [player.intelligence(), player.dexterity(), player.strength()] {
            room.mem[field] = 50;
        }
        room.mem[player.level()] = 10;
        room.mem[player.hits_max()] = 50;
        room.mem[player.hits()] = 50;
        players.push(player);
    }
    for (i, player) in players.iter().enumerate() {
        room.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, player.number());
        room.input.player_device_type[i] = PLAYER_DEVICE_JOYSTICK_1 + i as u8;
        room.input.player_device_controls_active[i] = 1;
    }
    players
}

#[test]
fn ammo_players_have_independent_pools_with_one_two_or_four_players() {
    use super::ammo::item_for;
    for n in [1, 2, 4] {
        let mut room = TestRoom::new();
        let players = ammo_players(&mut room, n);
        for (i, player) in players.iter().enumerate() {
            room.mem.set_item(player.item(15), item_for(49));
            assert!(room.ammo_set(player.ptr() as i32, 0, 10 + i as i32));
        }
        for (i, player) in players.iter().enumerate() {
            assert_eq!(room.mem.item(player.item(15)), item_for(50));
            assert_eq!(room.mem.item(player.item(0)), item_for(9 + i as u16));
            room.equip(*player, RIGHT, GONNE);
            room.shoot(*player);
            assert_eq!(room.ammo_get(player.ptr() as i32, 0), 58 + i as i32);
            room.equip(*player, RIGHT, SNIPER);
            room.shoot(*player);
            assert_eq!(room.ammo_get(player.ptr() as i32, 0), 57 + i as i32);
            assert_eq!(room.mem[player.shots(1)], 0);
        }
        for (i, player) in players.iter().enumerate() {
            assert_eq!(room.ammo_get(player.ptr() as i32, 0), 57 + i as i32);
        }
    }
}

/// Native, headless screenshot of WSTATUS in one, two and four player viewports.
#[test]
#[ignore = "visual inspection, offscreen display"]
fn ammo_hud_native_capture() {
    use crate::graphics::camera::Camera;
    let mut room = TestRoom::new();
    let output = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("ammo-hud-native");
    std::fs::create_dir_all(&output).unwrap();
    let inputs = output.join("inputs.txt");
    let frames = output.join("frames.txt");
    std::fs::write(&inputs, "seed 5\n999 end\n").unwrap();
    crate::playtest::start(inputs.to_str().unwrap(), frames.to_str().unwrap()).unwrap();
    room.engine.play_game_active = true;
    assert!(room.display_setup((1440, 900), false));
    room.display_load_all_textures();
    crate::playtest::stop_recording_for_benchmark();
    room.display.line_mode = 3;
    room.display.volumetric_shadows_on = false;
    let players = ammo_players(&mut room, 4);
    let script = room.file("WSTATUS", SDF_FILE_IS_RUN);
    for (i, player) in players.iter().enumerate() {
        room.mem.set_str(player.name().ptr(), &format!("Player {}", i + 1));
        if i == 1 {
            room.mem[player.mana_max()] = 8;
            room.mem[player.mana()] = 4;
        }
        match i {
            0 => {
                assert!(room.ammo_set(player.ptr() as i32, 0, 59));
                room.equip(*player, RIGHT, GONNE);
                room.mem.set_item(player.item(8), 10);
                room.mem.set_item(player.item(9), 13);
            }
            1 => {
                assert!(room.ammo_set(player.ptr() as i32, 0, 32));
                room.equip(*player, RIGHT, SNIPER);
            }
            2 => {
                room.mem[player.class()] = 4;
                room.mem.set_item(player.item(8), 13);
                room.equip(*player, 0, 288);
                room.equip(*player, RIGHT, 0);
            }
            _ => {
                room.mem[player.shots(1)] = 0;
                room.equip(*player, RIGHT, BAZOOKA);
            }
        }
    }
    // The mixed HUD is exercised with real bought companions and an Elf-owned rat.
    for i in [0usize, 1] {
        let player = players[i];
        room.mem.set(player.money(), 1000);
        let window = room.obj_spawn(WINDOW, 0.0, 0.0, i as f32, script, 65535);
        room.call_as(window, "PSHOP.SETUPSHOPINVENTORY", &[window as i32, 14]);
        let child =
            Character::from_ptr(
                room.call_as(window, "WSTATUS.BUYCOMPANION", &[window as i32, player.ptr() as i32, 0]) as Ptr
            )
            .expect("purchased helper");
        assert_eq!(room.mem.get(child.owner()), player.number());
        assert_eq!(room.call_as(window, "WSTATUS.COMPANIONCOUNT", &[player.ptr() as i32]), 1);
        room.obj_destroy(window);
    }
    let rat = room.spawn("CRAT", [6.0, 4.0], TEAM_GOOD, 0);
    room.mem.set(rat.owner(), players[2].number());
    room.mem[rat.hits_max()] = 12;
    room.mem[rat.hits()] = 7;
    room.run(1);
    room.character_bone_frame_all();
    for (n, melee) in [(1usize, false), (2, false), (4, false), (4, true)] {
        if n == 2 {
            room.equip(players[0], 0, 56);
        }
        if melee {
            room.equip(players[0], 0, 0);
            room.equip(players[0], RIGHT, 256);
            room.equip(players[3], RIGHT, 0);
        }
        let mut windows = Vec::new();
        let width = room.system_get(crate::script::system::SYS_SCREENPARAMS, 0, 2) as f32;
        for (i, player) in players.iter().enumerate() {
            room.input.player_device_type[i] = if i < n { PLAYER_DEVICE_JOYSTICK_1 + i as u8 } else { 0 };
            if i < n {
                room.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, player.number());
                let ptr = room.obj_spawn(WINDOW, (i as f32 + 0.5) * width / n as f32, 0.0, i as f32, script, 65535);
                windows.push(ptr);
            } else {
                room.mem.set_u16(LOCAL_PLAYER_CHARACTER + i as u32 * 2, MAX_CHARACTER);
            }
        }
        room.split.is_wanted = n > 1;
        room.split_update();
        assert_eq!(room.split.is_on(), n > 1);
        let cam = Camera {
            turn: [0, 2400],
            turn_add: [0; 2],
            distance: 31.0,
            wanted_distance: 31.0,
            target: [-4.0, 0.0, 3.0],
        };
        for (i, camera) in room.split.cameras().enumerate() {
            *camera = Camera {
                turn: [0, 2400],
                turn_add: [0; 2],
                distance: 22.0,
                wanted_distance: 22.0,
                target: [i as f32 * 8.0 - 10.0, 0.0, 3.0],
            };
        }
        gl::skip(false);
        display_zbuffer_write_on();
        room.display_clear_buffers();
        if n > 1 {
            room.draw_views();
        } else {
            room.display_look_from(&cam);
            display_texture_off();
            display_blend_off();
            display_shade_off();
            display_zbuffer_on();
            display_cull_on();
            room.draw_world();
        }
        room.gl_load_matrix(WINDOW_CAMERA_MATRIX);
        display_zbuffer_off();
        display_texture_on();
        display_blend_trans();
        display_cull_on();
        room.windows_update();
        crate::playtest::drawing::save_picture(
            output
                .join(if melee { "4-players-melee.bmp".to_owned() } else { format!("{n}-players.bmp") })
                .to_str()
                .unwrap(),
        )
        .unwrap();
        for ptr in windows {
            room.obj_destroy(ptr);
        }
    }
}

#[test]
fn ammo_starting_bag_and_native_loot_keep_every_round() {
    use super::ammo::item_for;
    let mut room = TestRoom::new();
    let gnome = room.spawn_player([0.0, 0.0], GNOME);
    assert_eq!(room.ammo_get(gnome.ptr() as i32, 0), 30);
    assert_eq!(room.mem.item(gnome.item(2)), item_for(30));
    for slot in 0..16 {
        room.mem.set_item(gnome.item(slot), 34);
    }
    room.mem.set_item(gnome.item(3), item_for(49));
    room.mem.set(gnome.ai_timer(), 0);
    let script = room.file("PDROP", SDF_FILE_IS_RUN);
    let ptr = room.obj_spawn(PARTICLE, 0.0, 0.0, 1.0, script, MAX_PARTICLE);
    let drop = Particle::from_ptr(ptr).unwrap();
    room.mem.set_item(drop.item(), AMMO_10);
    room.mem.set(drop.target(), gnome.number());
    room.mem[drop.event()] = EVENT_HIT_CHARACTER;
    room.fast_run_script(script, FAST_FUNCTION_EVENT, ptr);
    assert_eq!(room.ammo_get(gnome.ptr() as i32, 0), 49, "pickup cannot accept only part");
    assert_eq!(room.mem.item(drop.item()), AMMO_10);
    assert_ne!(room.object.main_particle_on[drop.number() as usize], 0, "drop stays on the ground");
    room.mem.set_item(gnome.item(7), 0);
    room.fast_run_script(script, FAST_FUNCTION_EVENT, ptr);
    assert_eq!(room.ammo_get(gnome.ptr() as i32, 0), 59);
    assert_eq!(room.mem.item(gnome.item(3)), item_for(50));
    assert_eq!(room.mem.item(gnome.item(7)), item_for(9));
    assert_eq!(room.object.main_particle_on[drop.number() as usize], 0);
}

#[test]
#[ignore = "requires an explicitly isolated QA home"]
fn ammo_save_load_roundtrip() {
    use super::ammo::item_for;
    let qa_home = std::env::var_os("SOULFU_AMMO_QA_HOME").expect("set a dedicated QA home");
    assert_eq!(Some(qa_home.clone()), std::env::var_os("HOME"));
    assert_eq!(Some(qa_home.clone()), std::env::var_os("USERPROFILE"));
    assert_eq!(
        std::path::Path::new(&qa_home),
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("qa-home")
    );
    let (mut room, player) = new_gnome(50, 10);
    let address = player.ptr() as i32;
    // The current save format keeps intentionally separate stacks and exact positions.
    room.mem.set_item(player.item(3), item_for(44));
    room.mem.set_item(player.item(11), item_for(9));
    room.mem.set_item(player.item(12), 7);
    room.mem[player.shots(1)] = 3;
    room.save_game(903);
    room.mem.set_item(player.item(3), 0);
    room.mem.set_item(player.item(11), 0);
    room.load_game(903);
    assert_eq!(room.mem.item(player.item(3)), item_for(44));
    assert_eq!(room.mem.item(player.item(11)), item_for(9));
    assert_eq!(room.mem.item(player.item(12)), 7);
    assert_eq!(room.ammo_get(address, 0), 53);
    assert_eq!(room.mem[player.shots(1)], 3);
    // Construct an old save by removing only the new marker and using the old cartridge field.
    for slot in 0..16 {
        room.mem.set_item(player.item(slot), 0);
    }
    for slot in [2, 3, 4] {
        room.mem.set_item(player.item(slot), AMMO_10);
    }
    room.mem.set_item(player.item(1), 7);
    room.mem[player.shots(0)] = 12;
    room.save_game(904);
    let path = crate::home_path("SAVE904.DAT").unwrap();
    let mut bytes = std::fs::read(&path).unwrap();
    assert!(bytes.ends_with(b"AMMOSIEG\0"));
    bytes.truncate(bytes.len() - 9);
    std::fs::write(&path, bytes).unwrap();
    room.load_game(904);
    assert_eq!(room.ammo_get(address, 0), 42);
    assert_eq!(room.mem.item(player.item(2)), item_for(42));
    assert_eq!(room.mem.item(player.item(1)), 7);
    assert_eq!(room.mem[player.shots(0)], 0);
    assert_eq!(room.mem[player.shots(1)], 3);
    // A legacy Soldier may have received a Gnome weapon and ammunition in older builds.
    // Loading does not discard or reassign those items, but use and re-equipping are refused.
    room.mem[player.class()] = SOLDIER;
    room.mem.set_item(player.weapon(RIGHT as u32), GONNE);
    room.mem.set_item(player.item(2), item_for(42));
    room.mem[player.shots(0)] = 12;
    room.save_game(905);
    let path = crate::home_path("SAVE905.DAT").unwrap();
    let mut bytes = std::fs::read(&path).unwrap();
    assert!(bytes.ends_with(b"AMMOSIEG\0"));
    bytes.truncate(bytes.len() - 9);
    std::fs::write(path, bytes).unwrap();
    room.load_game(905);
    assert_eq!(room.mem[player.class()], SOLDIER);
    assert_eq!(room.mem.item(player.weapon(RIGHT as u32)), GONNE);
    assert_eq!(room.mem.item(player.item(2)), item_for(42));
    assert_eq!(room.mem[player.shots(0)], 12);
    assert_eq!(room.call_for(player, "CLASSES.CANUSE", &[address, GONNE as i32]), 0);
    assert!(!room.ammo_set(address, 1, 0));
    let window = room.open_status(player);
    assert_ne!(room.call_as(window.ptr(), "WSTATUS.ICONSWAP", &[243, 224]), 0);
    assert_eq!(room.mem.item(player.item(0)), GONNE);
    assert_eq!(room.call_as(window.ptr(), "WSTATUS.ICONSWAP", &[224, 243]), 0);
    assert_eq!(room.mem.item(player.item(0)), GONNE);
}

#[test]
fn ammo_hud_tracks_equipped_weapons_and_independent_types() {
    for n in [1, 2, 4] {
        let mut room = TestRoom::new();
        let players = ammo_players(&mut room, n);
        for (i, p) in players.iter().enumerate() {
            let addr = p.ptr() as i32;
            room.equip(*p, 0, 0);
            room.equip(*p, RIGHT, 256);
            assert_eq!(room.call("WSTATUS.AMMOROWS", &[addr]), 0, "throwing axe needs no ammunition");
            room.mem.set_item(p.item(8), 10);
            room.mem.set_item(p.item(9), 19);
            assert!(room.ammo_set(addr, 0, 12 + i as i32));
            room.equip(*p, 0, 56 + (i % 4) as u16);
            room.equip(*p, RIGHT, GONNE);
            assert_eq!(room.call("WSTATUS.AMMOROWS", &[addr]), 2);
            let mana = if room.mem[p.mana_max()] > 0 { 1 } else { 0 };
            assert_eq!(room.call("WSTATUS.COMBATRESOURCEROWS", &[addr]), 2 + mana);
            assert_eq!(room.call("WSTATUS.ARROWAMMO", &[addr]), 11);
            assert_eq!(room.call("WSTATUS.GUNAMMOTYPE", &[addr]), 1);
            assert_eq!(room.ammo_get(addr, 0), 12 + i as i32);
            room.equip(*p, RIGHT, SNIPER);
            assert_eq!(room.call("WSTATUS.GUNAMMOTYPE", &[addr]), 1);
            room.mem[p.shots(1)] = 3;
            room.equip(*p, RIGHT, BAZOOKA);
            assert_eq!(room.call("WSTATUS.GUNAMMOTYPE", &[addr]), 2);
            assert_eq!(room.call("WSTATUS.AMMOROWS", &[addr]), 2);
            room.equip(*p, RIGHT, 0);
            room.mem[p.class()] = 4;
            room.equip(*p, 0, 288);
            assert_eq!(room.call("WSTATUS.AMMOROWS", &[addr]), 1, "Elf Wildwood bow");
            assert_eq!(room.call("WSTATUS.ARROWAMMO", &[addr]), 11);
            room.equip(*p, 0, 0);
            assert_eq!(room.call("WSTATUS.AMMOROWS", &[addr]), 0);
            assert_eq!(room.call("WSTATUS.COMBATRESOURCEROWS", &[addr]), mana);
            assert_eq!(room.ammo_get(addr, 0), 12 + i as i32, "do not delete legacy stock");
        }
    }
}

#[test]
fn gnome_exclusive_items_are_never_acquired_by_other_classes() {
    use super::ammo::item_for;
    let mut room = TestRoom::new();
    let p = ammo_players(&mut room, 1)[0];
    let address = p.ptr() as i32;
    let restricted = [TINKER, GONNE, 9, 33, SNIPER, BAZOOKA, AMMO_10, item_for(50), item_for(11)];
    for class in [0, 1, 2, 4, 5, 6, 7, 8] {
        room.mem[p.class()] = class;
        for item in restricted {
            assert_eq!(
                room.call_for(p, "GENERIC.GIVEITEMTOCHARACTER", &[address, item as i32]),
                0,
                "class {class} item {item}"
            );
            assert_eq!(room.call_for(p, "CLASSES.CANUSE", &[address, item as i32]), 0);
        }
        assert!(!room.ammo_set(address, 0, 10));
        assert!(!room.ammo_set(address, 1, 0));
        assert_eq!(room.call_for(p, "INVENT.CANMAKE", &[address, COPTER_SECTOR]), 0);
        assert_eq!(room.call_for(p, "INVENT.USEHAT", &[address, 1]), 0);
        assert_eq!(room.mem[p.hat_worn()], 0);
        assert_ne!(room.call_for(p, "GENERIC.GIVEITEMTOCHARACTER", &[address, 10]), 0, "arrows remain shared");
        assert_ne!(
            room.call_for(p, "GENERIC.GIVEITEMTOCHARACTER", &[address, 38]),
            0,
            "general explosives remain shared"
        );
        assert_ne!(room.call_for(p, "GENERIC.GIVEITEMTOCHARACTER", &[address, 34]), 0, "potions remain shared");
        for slot in 0..16 {
            room.mem.set_item(p.item(slot), 0);
        }
    }
}

#[test]
fn gnome_class_trade_pickup_purchase_and_legacy_bags_are_atomic() {
    use super::ammo::item_for;
    for n in [2, 4] {
        let mut room = TestRoom::new();
        let players = ammo_players(&mut room, n);
        let gnome = players[0];
        let other = players[1];
        room.mem[other.class()] = 4;
        let status = room.file("WSTATUS", SDF_FILE_IS_RUN);
        let window = Window::from_ptr(room.obj_spawn(WINDOW, 0.0, 0.0, 1.0, status, 65535)).unwrap();
        let donor = Window::from_ptr(room.obj_spawn(WINDOW, 0.0, 0.0, 0.0, status, 65535)).unwrap();
        room.mem.set(other.money(), 1000);
        room.mem.set_item(other.item(0), 34);
        for item in [GONNE, SNIPER, BAZOOKA, 9, 33, item_for(50)] {
            room.mem.set_item(window.shop_item(0), item);
            assert_eq!(room.call_as(window.ptr(), "WSTATUS.ICONSWAP", &[140, 224]), 0);
            assert_eq!(room.mem.item(other.item(0)), 34);
            assert_eq!(room.mem.get(other.money()), 1000);
            room.mem.set_item(gnome.item(0), item);
            room.mem.set(window.stat(11), gnome.number());
            assert_eq!(room.call_as(window.ptr(), "WSTATUS.ICONSWAP", &[224, 224]), 0);
            assert_eq!(room.mem.item(gnome.item(0)), item);
            assert_eq!(room.mem.item(other.item(0)), 34);
            room.call_as(donor.ptr(), "WBAG.PICK", &[224]);
            assert_eq!(room.call_as(donor.ptr(), "WBAG.GIVETO", &[gnome.ptr() as i32, other.ptr() as i32]), 0);
            assert_eq!(room.mem.item(gnome.item(0)), item);
        }
        // A legacy box remains readable and movable, but cannot receive a merge or be equipped.
        room.mem.set_item(other.item(0), item_for(12));
        room.mem.set_item(gnome.item(0), item_for(10));
        room.mem.set(window.stat(11), gnome.number());
        assert_eq!(room.call_as(window.ptr(), "WSTATUS.ICONSWAP", &[224, 224]), 0);
        assert_eq!(room.mem.item(other.item(0)), item_for(12));
        assert_eq!(room.mem.item(gnome.item(0)), item_for(10));
        assert_eq!(room.call_as(window.ptr(), "WSTATUS.ICONSWAP", &[224, 245]), 0);
        assert_ne!(room.call_as(window.ptr(), "WSTATUS.ICONSWAP", &[224, 225]), 0);
        assert_eq!(room.mem.item(other.item(1)), item_for(12));
        let script = room.file("PDROP", SDF_FILE_IS_RUN);
        let ptr = room.obj_spawn(PARTICLE, 0.0, 0.0, 1.0, script, MAX_PARTICLE);
        let drop = Particle::from_ptr(ptr).unwrap();
        room.mem.set_item(drop.item(), item_for(10));
        room.mem.set(drop.target(), other.number());

        room.mem[drop.event()] = EVENT_HIT_CHARACTER;
        room.fast_run_script(script, FAST_FUNCTION_EVENT, ptr);
        assert_eq!(room.mem.item(drop.item()), item_for(10));
        assert_ne!(room.object.main_particle_on[drop.number() as usize], 0);
        room.mem.set(drop.target(), gnome.number());
        room.fast_run_script(script, FAST_FUNCTION_EVENT, ptr);
        assert_eq!(room.object.main_particle_on[drop.number() as usize], 0);
        assert_eq!(room.ammo_get(gnome.ptr() as i32, 0), 20);
        // A Gnome can still recover a legacy exclusive item from a non-Gnome.
        room.mem.set(donor.stat(11), other.number());
        assert_ne!(room.call_as(donor.ptr(), "WSTATUS.ICONSWAP", &[225, 225]), 0);
        assert_eq!(room.mem.item(gnome.item(1)), item_for(12));
        assert_eq!(room.mem.item(other.item(1)), 0);
        // A legacy owner may also return rounds to an existing Gnome box (not a swap).
        room.mem.set_item(other.item(1), item_for(15));
        room.mem.set(donor.stat(11), other.number());
        assert_ne!(room.call_as(donor.ptr(), "WSTATUS.ICONSWAP", &[225, 225]), 0);
        assert_eq!(room.mem.item(gnome.item(1)), item_for(27));
        assert_eq!(room.mem.item(other.item(1)), 0);
    }
}
