// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What companions and mounts do, with the scripts of `datadir`.

use super::test_room::TestRoom;
use crate::prelude::*;

// What DEFINE.TXT calls them, for the scripts
const ATTACK: u8 = 0;
const FOLLOW: u8 = 1;
const WANDER: u8 = 3;
const ATTACK_FOLLOW: u8 = 4;
const RALLY: u8 = 5;
const STAND: u8 = 6;
const DOOR: u8 = 8;

const LEFT: u8 = 0;
const RIGHT: u8 = 1;
const SPECIAL_2: u8 = 3;

const JUMP: u16 = 1;
const GONNE: u16 = 8;
const QUIVER_1: u16 = 19;
const AMMO_10: u16 = 20;
const HEAL: u16 = 34;
const BOW: u16 = 56;
const SPELL_HASTE: u16 = 251;

const SQUIRE: u8 = 0;
const APPRENTICE: u8 = 128;

const NOBODY: u16 = 65535;
/// `SCRIPT_BUMP_DAMAGE`: it hurts who it touches
const BUMP_DAMAGE: u8 = 1;

fn length([x, y]: [f32; 2]) -> f32 {
    (x * x + y * y).sqrt()
}

impl TestRoom {
    fn squire(&mut self, place: [f32; 2]) -> Character {
        self.spawn("CSQUIRE", place, TEAM_GOOD, SQUIRE)
    }

    /// Somebody to attack, who does nothing.
    fn enemy(&mut self, place: [f32; 2]) -> Character {
        let ch = self.spawn("CSQUIRE", place, TEAM_MONSTER, SQUIRE);
        self.mem.set(ch.ai_timer(), 0);
        ch
    }

    fn order(&mut self, ch: Character, state: u8, target: u16) {
        self.mem[ch.ai_state()] = state;
        self.mem.set(ch.target(), target);
    }

    fn heart(&mut self, [x, y]: [f32; 2]) -> Particle {
        let script = self.file("PHEART", SDF_FILE_IS_RUN);
        let heart = Particle::from_ptr(self.obj_spawn(PARTICLE, x, y, 1.0, script, MAX_PARTICLE)).unwrap();
        self.mem.set(heart.owner(), MAX_CHARACTER);
        self.run(80);
        heart
    }

    fn state(&self, ch: Character) -> u8 {
        self.mem[ch.ai_state()]
    }

    fn carry(&mut self, ch: Character, items: &[u16]) {
        for (i, item) in items.iter().enumerate() {
            self.mem.set_item(ch.item(i as u32), *item);
        }
    }

    fn hold(&mut self, ch: Character, button: u8, item: u16) {
        self.mem.set_item(ch.weapon(button as u32), item);
    }

    fn has_flag(&self, ch: Character, flag: u16) -> bool {
        self.mem.get(ch.flags()) & flag != 0
    }
}

// ---- orders

#[test]
fn companions_come_back_when_the_target_of_an_order_is_gone() {
    let mut room = TestRoom::new();
    let squire = room.squire([0.0, 0.0]);
    for order in [RALLY, DOOR] {
        room.order(squire, order, NOBODY);
        room.think(squire);
        assert_eq!(room.state(squire), FOLLOW, "{order}");
    }
}

#[test]
fn a_knocked_out_companion_remembers_the_rally() {
    let mut room = TestRoom::new();
    let squire = room.squire([0.0, 0.0]);
    let player = room.spawn_player([0.0, 40.0], 0);
    room.order(squire, RALLY, player.number());
    room.mem[squire.default_action()] = ACTION_KNOCK_OUT;
    room.think(squire);
    assert_eq!(room.state(squire), RALLY);
}

#[test]
fn companions_follow_a_leader_who_aims_at_nobody() {
    let mut room = TestRoom::new();
    let squire = room.squire([0.0, 0.0]);
    let player = room.spawn_player([0.0, 40.0], 0);
    room.mem.set(player.target(), NOBODY);
    room.order(squire, FOLLOW, NOBODY);
    room.think(squire);
    assert_eq!(room.state(squire), FOLLOW);
    let [_, y] = room.steps(squire);
    assert!(y > 10.0, "{y}");
}

#[test]
fn followers_have_different_places() {
    let mut room = TestRoom::new();
    let player = room.spawn_player([0.0, 40.0], 0);
    room.mem.set(player.target(), NOBODY);
    let goals = [-5.0, 0.0, 5.0].map(|x| {
        let squire = room.squire([x, 0.0]);
        room.order(squire, FOLLOW, NOBODY);
        room.think(squire);
        let ([x, y], [steps_x, steps_y]) = (room.place(squire), room.steps(squire));
        [x + steps_x, y + steps_y]
    });
    for (one, other) in [(0, 1), (1, 2), (0, 2)] {
        assert!(length([goals[one][0] - goals[other][0], goals[one][1] - goals[other][1]]) > 4.0, "{goals:?}");
    }
}

/// Says something with the talk item, with the stick to one side.
fn say(room: &mut TestRoom, player: Character, axis: u8) {
    let talk = room.file("ITALK", SDF_FILE_IS_RUN);
    room.mem[player.action()] = ACTION_SPECIAL_4 as u8;
    room.mem[player.button_axis()] = axis;
    room.fast_run_script(talk, FAST_FUNCTION_UNPRESSED, player.ptr());
}

#[test]
fn hey_calls_the_companions() {
    let mut room = TestRoom::new();
    let squire = room.squire([0.0, 0.0]);
    let player = room.spawn_player([0.0, 40.0], 0);
    room.mem.set(squire.ai_timer(), 10);
    say(&mut room, player, 0);
    assert_eq!(room.state(squire), RALLY);
    assert_eq!(room.mem.get(squire.target()), player.number());
}

#[test]
fn companions_can_be_sent_to_the_door_that_the_player_is_at() {
    let mut room = TestRoom::new();
    let squire = room.squire([0.0, 0.0]);
    let door = room.spawn("CDOOR", [0.0, 50.0], TEAM_NEUTRAL, 0);
    let [x, y] = room.place(door);
    let player = room.spawn_player([x, y], 0);
    room.mem.set(squire.ai_timer(), 10);
    say(&mut room, player, 2); // Left
    assert_eq!(room.state(squire), DOOR);
    assert_eq!(room.mem.get(squire.target()), door.number());
}

#[test]
fn a_standing_companion_turns_to_the_enemy_but_stays() {
    let mut room = TestRoom::new();
    let squire = room.squire([0.0, 0.0]);
    let enemy = room.enemy([2.5, -3.5]);
    room.mem[enemy.hits_max()] = 200;
    room.mem[enemy.hits()] = 200;
    room.order(squire, STAND, NOBODY);
    room.mem.set(squire.ai_timer(), 1);
    let mut farthest: f32 = 0.0;
    for _ in 0..300 {
        room.run(1);
        farthest = farthest.max(length(room.place(squire)));
    }
    assert_eq!(room.state(squire), STAND);
    assert!(room.mem.get(squire.front_y()) < -0.7, "{}", room.mem.get(squire.front_y()));
    assert!(room.mem[enemy.hits()] < 200);
    assert!(farthest < 4.0, "{farthest}");
}

#[test]
fn a_standing_companion_still_drinks_potions() {
    let mut room = TestRoom::new();
    let squire = room.squire([0.0, 0.0]);
    room.carry(squire, &[HEAL]);
    room.mem[squire.hits()] = 2;
    room.order(squire, STAND, NOBODY);
    room.mem.set(squire.ai_timer(), 1);
    room.run(200);
    assert!(room.mem[squire.hits()] > 2);
}

#[test]
fn an_allied_porc_keeps_its_order_at_a_wall() {
    let mut room = TestRoom::new();
    let porc = room.spawn("CPORC", [0.0, 0.0], TEAM_GOOD, 0);
    room.mem.set(porc.ai_timer(), 10);
    room.order(porc, STAND, NOBODY);
    room.tell(porc, EVENT_HIT_WALL);
    assert_eq!(room.state(porc), STAND);
    room.think(porc);
    assert_eq!(room.state(porc), STAND);
}

#[test]
fn a_porc_steps_away_from_the_friend_in_its_way() {
    let mut room = TestRoom::new();
    let porc = room.spawn("CPORC", [0.0, 0.0], TEAM_MONSTER, 0);
    let friend = room.spawn("CPORC", [2.0, 4.0], TEAM_MONSTER, 0);
    room.mem.set(porc.ai_timer(), 10);
    room.mem[porc.action()] = ACTION_WALK;
    room.bump(porc, friend);
    assert!(room.steps(porc)[0] < -4.0, "{:?}", room.steps(porc));
}

// ---- hearts

#[test]
fn a_hurt_follower_picks_up_a_heart() {
    let mut room = TestRoom::new();
    let porc = room.spawn("CPORC", [0.0, 0.0], TEAM_GOOD, 0);
    room.heart([15.0, 0.0]);
    room.mem[porc.hits()] = 1;
    room.order(porc, WANDER, NOBODY);
    room.mem.set(porc.ai_timer(), 1);
    room.run(400);
    assert!(room.mem[porc.hits()] > 1);
}

#[test]
fn a_heart_without_a_way_to_it_is_left_alone() {
    let mut room = TestRoom::new();
    room.set_islands(&[[0.0, 0.0], [40.0, 0.0]]);
    let squire = room.squire([0.0, 0.0]);
    room.heart([42.0, 0.0]);
    room.mem[squire.hits()] = 1;
    room.order(squire, FOLLOW, NOBODY);
    for _ in 0..20 {
        room.think(squire);
        let [x, y] = room.steps(squire);
        assert!(x < 25.0 || y.abs() > 4.0, "{x} {y}");
    }
}

#[test]
fn nobody_waits_forever_for_a_heart_that_is_out_of_reach() {
    for script in ["CPORC", "CSQUIRE"] {
        let mut room = TestRoom::new();
        let companion = room.spawn(script, [0.0, 0.0], TEAM_GOOD, 0);
        let player = room.spawn_player([-40.0, 0.0], 0);
        let heart = room.heart([15.0, 0.0]);
        room.mem.set(heart.z(), 40.0);
        room.mem[companion.hits()] = 1;
        room.order(companion, FOLLOW, player.number());
        room.mem.set(companion.ai_timer(), 1);
        room.run(200);
        assert!(room.place(companion)[0] > 10.0, "{script} doesn't even try");
        room.run(600);
        assert!(room.place(companion)[0] < 0.0, "{script} still waits at {:?}", room.place(companion));
    }
}

#[test]
fn a_heart_goes_to_who_needs_it_more_and_is_closer() {
    let mut room = TestRoom::new();
    let squire = room.squire([0.0, 0.0]);
    let other = room.squire([20.0, 3.0]);
    room.heart([20.0, 0.0]);
    room.mem[squire.hits()] = 5;
    room.mem[other.hits()] = 2;
    assert_eq!(goes_to_heart(&mut room, squire), 0);
    // It's too far away to take it...
    room.mem.set(other.x(), -50.0);
    assert_eq!(goes_to_heart(&mut room, squire), 1);
}

/// Whether the squire decides to take the nearest heart.
fn goes_to_heart(room: &mut TestRoom, squire: Character) -> i32 {
    room.order(squire, FOLLOW, NOBODY);
    room.call_for(squire, "CSQUIRE.COLLECTHEART", &[0])
}

// ---- dangerous ground

/// Where a companion ends up that wants to follow somebody on the other side.
fn cross(room: &mut TestRoom, script: &str) -> (Character, [f32; 2]) {
    let ch = room.spawn(script, [0.0, 0.0], TEAM_GOOD, 0);
    let player = room.spawn_player([0.0, 50.0], 0);
    room.mem.set(player.target(), NOBODY);
    room.order(ch, FOLLOW, NOBODY);
    room.mem.set(ch.ai_timer(), 1);
    for _ in 0..30 {
        room.run(20);
        if !room.is_alive(ch) || room.mem[ch.hits()] == 0 {
            break;
        }
        room.mem[ch.ai_state()] = FOLLOW;
    }
    (ch, room.place(ch))
}

fn in_the_way(_: f32, y: f32) -> bool {
    (15.0..30.0).contains(&y)
}

#[test]
fn companions_stop_before_a_pit() {
    let mut room = TestRoom::new();
    room.set_floor(-39.0, in_the_way);
    let (squire, [_, y]) = cross(&mut room, "CSQUIRE");
    assert!(room.is_alive(squire) && y < 16.0, "{y}");
}

#[test]
fn companions_stop_before_lava() {
    let mut room = TestRoom::new();
    room.set_floor(-3.0, in_the_way);
    room.set_water(WATER_TYPE_LAVA, -1.0);
    let (squire, [_, y]) = cross(&mut room, "CSQUIRE");
    assert_eq!(room.mem[squire.hits()], room.mem[squire.hits_max()], "{y}");
    assert!(y < 16.0, "{y}");
}

#[test]
fn companions_stop_before_quicksand() {
    let mut room = TestRoom::new();
    room.set_floor(-10.0, in_the_way);
    room.set_water(WATER_TYPE_SAND, -1.0);
    let (_, [_, y]) = cross(&mut room, "CSQUIRE");
    assert!(y < 16.0, "{y}");
}

#[test]
fn companions_swim_to_the_other_side() {
    let mut room = TestRoom::new();
    room.set_floor(-10.0, in_the_way);
    room.set_water(WATER_TYPE_WATER, -1.0);
    let (squire, [_, y]) = cross(&mut room, "CSQUIRE");
    assert!(y > 30.0, "{y}");
    assert_eq!(room.mem[squire.hits()], room.mem[squire.hits_max()]);
}

#[test]
fn a_kitten_does_not_drown() {
    let mut room = TestRoom::new();
    room.set_floor(-10.0, |_, _| true);
    room.set_water(WATER_TYPE_WATER, -1.0);
    let kitten = room.spawn("CKITTEN", [0.0, 0.0], TEAM_GOOD, 0);
    room.run(900);
    assert!(room.is_alive(kitten));
    assert_eq!(room.mem[kitten.hits()], room.mem[kitten.hits_max()]);
}

// ---- weapons

#[test]
fn an_apprentice_preserves_but_cannot_use_a_legacy_gonne() {
    let mut room = TestRoom::new();
    let apprentice = room.spawn("CSQUIRE", [0.0, 0.0], TEAM_GOOD, APPRENTICE);
    room.enemy([0.0, 30.0]);
    room.hold(apprentice, RIGHT, GONNE);
    room.hold(apprentice, LEFT, 0);
    room.carry(apprentice, &[AMMO_10]);
    room.order(apprentice, ATTACK_FOLLOW, NOBODY);
    room.mem.set(apprentice.ai_timer(), 1);
    room.run(60);
    // A legacy character may still own the gun and cartridges, but only G'nomes can use them.
    assert!((0..16).any(|i| room.mem.item(apprentice.item(i)) == AMMO_10));
    assert!(
        (0..4).any(|i| room.mem.item(apprentice.weapon(i)) == GONNE)
            || (0..16).any(|i| room.mem.item(apprentice.item(i)) == GONNE)
    );
}

#[test]
fn an_apprentice_without_ammo_does_not_shoot() {
    let mut room = TestRoom::new();
    let apprentice = room.spawn("CSQUIRE", [0.0, 0.0], TEAM_GOOD, APPRENTICE);
    room.enemy([0.0, 30.0]);
    room.hold(apprentice, RIGHT, GONNE);
    room.hold(apprentice, LEFT, 0);
    room.order(apprentice, ATTACK_FOLLOW, NOBODY);
    room.think(apprentice);
    assert!(room.pressed(apprentice).is_empty());
}

#[test]
fn a_bow_works_in_any_hand() {
    for button in [LEFT, RIGHT, SPECIAL_2] {
        let mut room = TestRoom::new();
        let squire = room.squire([0.0, 0.0]);
        room.enemy([0.0, 15.0]);
        room.hold(squire, button, BOW);
        room.carry(squire, &[QUIVER_1]);
        room.order(squire, ATTACK_FOLLOW, NOBODY);
        room.think(squire);
        assert_eq!(room.pressed(squire), [button]);
    }
}

#[test]
fn a_spell_is_cast_with_the_hand_that_has_it() {
    let mut room = TestRoom::new();
    let apprentice = room.spawn("CSQUIRE", [0.0, 0.0], TEAM_GOOD, APPRENTICE);
    room.script.global_luck_timer = 100;
    room.hold(apprentice, LEFT, 0);
    room.hold(apprentice, SPECIAL_2, SPELL_HASTE);
    room.order(apprentice, ATTACK_FOLLOW, NOBODY);
    room.think(apprentice);
    assert_eq!(room.pressed(apprentice), [SPECIAL_2]);
}

#[test]
fn a_squire_without_a_shield_stays_with_the_leader() {
    let mut room = TestRoom::new();
    let squire = room.squire([0.0, 0.0]);
    room.enemy([0.0, 45.0]);
    room.order(squire, ATTACK, NOBODY);
    room.think(squire);
    assert!([ATTACK_FOLLOW, FOLLOW].contains(&room.state(squire)), "{}", room.state(squire));
}

// ---- mounts

#[test]
fn companions_get_off_a_mount_that_cannot_move() {
    let mut room = TestRoom::new();
    let squire = room.squire([0.0, 0.0]);
    let wuff = room.spawn("CWUFF", [0.0, 0.0], TEAM_GOOD, 0);
    room.mount(squire, wuff);
    room.order(squire, FOLLOW, NOBODY);
    room.mem[wuff.default_action()] = ACTION_STUN as u8;
    room.think(squire);
    assert_eq!(room.mem.get(squire.mount()), NOBODY);
    assert_eq!(room.mem.get(wuff.rider()), NOBODY);
}

/// A player on a mount that is going somewhere.
fn ride(room: &mut TestRoom, script: &str, subtype: u8) -> Character {
    let player = room.spawn_player([0.0, 0.0], 0);
    let mount = room.spawn(script, [0.0, 0.0], TEAM_GOOD, subtype);
    room.mount(player, mount);
    room.mem.set(mount.goto_x(), 30.0);
    room.mem.set(mount.target(), 5);
    mount
}

#[test]
fn mounts_stop_when_the_rider_gets_off() {
    for script in ["CTANKE", "CWUFF", "CTRANCH", "CROWBOAT"] {
        let mut room = TestRoom::new();
        let mount = ride(&mut room, script, 0);
        room.mem.set(mount.velocity_x(), 0.5);
        room.dismount_from(mount);
        assert_eq!(room.steps(mount), [0.0, 0.0], "{script}");
        assert!(room.mem.get(mount.target()) >= MAX_CHARACTER, "{script}");
        if script == "CTANKE" {
            assert_eq!(room.mem.get(mount.velocity_x()), 0.0);
        }
    }
}

#[test]
fn a_wuff_does_not_leap_when_the_rider_gets_off() {
    let mut room = TestRoom::new();
    let wuff = ride(&mut room, "CWUFF", 0);
    room.mem[wuff.action()] = ACTION_BLOCK as u8;
    room.mem[wuff.default_action()] = ACTION_BLOCK as u8;
    room.mem[wuff.charge()] = 200;
    room.mem[wuff.button_axis()] = 16; // Left is held
    room.dismount_from(wuff);
    for _ in 0..30 {
        room.run(1);
        assert!(![ACTION_BLOCK as u8, ACTION_BASH_LEFT].contains(&room.mem[wuff.action()]));
    }
    assert_eq!(room.mem[wuff.charge()], 0);
}

/// What's left of somebody who has the action of blocking when a rat runs into them.
fn hits_after_a_rat(script: &str) -> (u8, u8) {
    let mut room = TestRoom::new();
    let target = room.spawn(script, [0.0, 0.0], TEAM_GOOD, 0);
    let rat = room.spawn("CRAT", [0.0, 2.0], TEAM_MONSTER, 0);
    room.mem[target.hits_max()] = 20;
    room.mem[target.hits()] = 20;
    room.mem[target.action()] = ACTION_BLOCK as u8;
    room.mem[target.default_action()] = ACTION_BLOCK as u8;
    room.bump(rat, target);
    (20, room.mem[target.hits()])
}

#[test]
fn a_wuff_that_crouches_to_leap_can_be_hurt() {
    let (before, after) = hits_after_a_rat("CWUFF");
    assert!(after < before);
    // Others have a shield...
    let (before, after) = hits_after_a_rat("CSQUIRE");
    assert_eq!(after, before);
}

#[test]
fn a_wuff_runs_out_of_breath() {
    let mut room = TestRoom::new();
    let wuff = ride(&mut room, "CWUFF", 128);
    room.run(30);
    room.press(wuff, SPECIAL_2);
    assert_eq!(room.mem[wuff.default_action()], ACTION_THRUST_LEFT);
    room.run(120);
    assert_ne!(room.mem[wuff.default_action()], ACTION_THRUST_LEFT);
}

#[test]
fn stronger_tranches_think_faster() {
    for (subtype, expected) in [(0, 31..=40), (3, 16..=25)] {
        let mut room = TestRoom::new();
        let tranch = room.spawn("CTRANCH", [0.0, 0.0], TEAM_GOOD, subtype << 6);
        for _ in 0..20 {
            room.think(tranch);
            assert!((11..=20).contains(&room.mem.get(tranch.ai_timer())), "nobody is there");
        }
        room.enemy([0.0, 40.0]);
        for _ in 0..20 {
            room.think(tranch);
            let timer = room.mem.get(tranch.ai_timer());
            assert!(expected.contains(&timer), "{subtype}: {timer}");
        }
    }
}

#[test]
fn a_tranch_stops_its_attack_when_the_rider_gets_off() {
    let mut room = TestRoom::new();
    let tranch = ride(&mut room, "CTRANCH", 0);
    room.mem[tranch.action()] = ACTION_BASH_LEFT;
    room.mem[tranch.script_flags()] |= BUMP_DAMAGE;
    room.dismount_from(tranch);
    assert_eq!(room.mem[tranch.action()], ACTION_STAND);
    assert_eq!(room.mem[tranch.script_flags()] & BUMP_DAMAGE, 0);
}

#[test]
fn a_carrion_flies_with_the_button_that_has_the_jump() {
    for button in [LEFT, RIGHT, SPECIAL_2] {
        let mut room = TestRoom::new();
        let carrion = room.spawn("CCARRION", [0.0, 0.0], TEAM_GOOD, 0);
        room.hold(carrion, button, JUMP);
        room.press(carrion, button);
        assert!(room.has_flag(carrion, CHAR_HOVER_ON), "{button}");
        room.release(carrion, button);
        assert!(!room.has_flag(carrion, CHAR_HOVER_ON) && room.has_flag(carrion, CHAR_GRAVITY_ON), "{button}");
    }
}

#[test]
fn a_rowboat_comes_down_when_the_rider_that_made_it_fly_is_gone() {
    let mut room = TestRoom::new();
    let boat = room.spawn("CROWBOAT", [0.0, 0.0], TEAM_NEUTRAL, 0);
    let flags = room.mem.get(boat.flags());
    room.mem.set(boat.flags(), (flags | CHAR_HOVER_ON) & !CHAR_GRAVITY_ON);
    room.think(boat);
    room.run(30);
    assert!(!room.has_flag(boat, CHAR_HOVER_ON) && room.has_flag(boat, CHAR_GRAVITY_ON));
}

// ---- monsters

const SPORK_WRAITHE: u8 = 192;
const DAMAGE_VOLT: u32 = 5;

/// Defeats a Lumpkin at [0, 0], and tells how far each of the others wants to go from there.
fn flights(room: &mut TestRoom, others: &[[f32; 2]]) -> Vec<f32> {
    let victim = room.spawn("CLUMPKIN", [0.0, 0.0], TEAM_MONSTER, 0);
    let others: Vec<_> = others.iter().map(|place| room.spawn("CLUMPKIN", *place, TEAM_MONSTER, 0)).collect();
    for ch in &others {
        let place = room.place(*ch);
        room.mem.set(ch.goto_x(), place[0]);
        room.mem.set(ch.goto_y(), place[1]);
    }
    room.damage_character(victim.number(), 0, 32000, 0, TEAM_GOOD);
    let goal = |ch: &Character| length([room.mem.get(ch.goto_x()), room.mem.get(ch.goto_y())]);
    others.iter().map(|ch| goal(ch) - length(room.place(*ch))).collect()
}

#[test]
fn lumpkins_run_when_one_of_them_falls() {
    let mut room = TestRoom::new();
    let steps = flights(&mut room, &[[10.0, 0.0], [-6.0, 8.0], [0.0, 25.0]]);
    assert!((steps[0] - 6.0).abs() < 0.01 && (steps[1] - 6.0).abs() < 0.01, "{steps:?}");
    assert_eq!(steps[2], 0.0, "it's too far away to see it");
}

#[test]
fn lumpkins_do_not_run_into_holes_or_when_somebody_is_only_hurt() {
    let mut room = TestRoom::new();
    room.set_floor(-10.0, |x, _| x > 13.0);
    let steps = flights(&mut room, &[[10.0, 0.0], [-10.0, 0.0]]);
    assert_eq!(steps[0], 0.0);
    assert!(steps[1] > 5.0);

    let mut room = TestRoom::new();
    let hurt = room.spawn("CLUMPKIN", [0.0, 0.0], TEAM_MONSTER, 0);
    let other = room.spawn("CLUMPKIN", [10.0, 0.0], TEAM_MONSTER, 0);
    room.mem[hurt.hits()] = 50;
    let before = room.steps(other);
    room.damage_character(hurt.number(), 0, 5, 0, TEAM_GOOD);
    assert!(room.mem[hurt.hits()] > 0);
    assert_eq!(room.steps(other), before);
}

/// Lets a monster that looks to the north think, and tells if a spark hurt somebody at that place.
fn spark_hits(monster: &str, subtype: u8, team: u8, place: [f32; 2]) -> bool {
    let mut room = TestRoom::new();
    let monster = room.spawn(monster, [0.0, 0.0], team, subtype);
    let target = room.enemy(place);
    room.mem[target.team()] = TEAM_GOOD;
    room.mem[target.hits_max()] = 100;
    room.mem[target.hits()] = 100;
    // The armor of a squire is enough against sparks
    room.mem[target.defense(DAMAGE_VOLT)] = 0;
    room.think(monster);
    let is_warned = !room.particles("PSPARK").is_empty();
    assert!(room.particles("PBEAM").is_empty(), "the sparks come first");
    // Its AI doesn't think again, so nothing else can hurt
    room.mem.set(monster.ai_timer(), 0);
    room.run(100);
    let is_hurt = room.mem[target.hits()] < 100;
    assert_eq!(is_warned, is_hurt);
    is_hurt
}

#[test]
fn watchers_and_spork_wraithes_throw_sparks() {
    assert!(spark_hits("CWATCHER", 0, TEAM_MONSTER, [0.0, 20.0]));
    assert!(spark_hits("CWATCHER", 0, TEAM_MONSTER, [0.0, -8.0]), "close, and behind it");
    assert!(!spark_hits("CWATCHER", 0, TEAM_MONSTER, [0.0, -20.0]));
    assert!(!spark_hits("CWATCHER", 0, TEAM_MONSTER, [0.0, 40.0]));
    assert!(!spark_hits("CWATCHER", 0, TEAM_GOOD, [0.0, 20.0]), "friends don't");

    assert!(spark_hits("CWRAITHE", SPORK_WRAITHE, TEAM_MONSTER, [0.0, 20.0]));
    assert!(!spark_hits("CWRAITHE", SPORK_WRAITHE, TEAM_MONSTER, [0.0, 8.0]), "it has a weapon for that");
    assert!(!spark_hits("CWRAITHE", 0, TEAM_MONSTER, [0.0, 20.0]));
}

#[test]
fn sparks_need_a_pause() {
    let mut room = TestRoom::new();
    let watcher = room.spawn("CWATCHER", [0.0, 0.0], TEAM_MONSTER, 0);
    let target = room.enemy([0.0, 20.0]);
    room.mem[target.team()] = TEAM_GOOD;
    room.mem[target.hits_max()] = 200;
    room.mem[target.hits()] = 200;
    let mut sparks = 0;
    let mut was_there = false;
    for _ in 0..400 {
        room.mem.set(watcher.spin(), 16384);
        room.think(watcher);
        room.run(1);
        let is_there = !room.particles("PBEAM").is_empty();
        sparks += (is_there && !was_there) as i32;
        was_there = is_there;
    }
    assert_eq!(sparks, 3, "every 100 frames, and 30 for the warning");
}
