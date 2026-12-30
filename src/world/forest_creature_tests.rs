// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What the creatures and the traps of the Forest do, with the scripts of `datadir`.

use super::forest_tests::{forest_rooms, new_map};
use super::test_room::TestRoom;
use crate::prelude::*;

/// Every creature, with the frames that are enough to hurt somebody who stands 8 in front of it
const CREATURES: [(&str, u32); 7] = [
    ("CJPFROG", 200),
    ("CJPJAG", 200),
    ("CJPMONK", 200),
    ("CJPTATU", 300),
    ("CJPCENT", 200),
    ("CJPDRAG", 200),
    ("CJPPLANT", 0),
];

const ROOTS: u8 = 0;
const SPORES: u8 = 64;
const THORNS: u8 = 128;

const SOLDIER: u8 = 0;
const HUBBIN: u8 = 7;

const HITS: u8 = 200;
const BLOCK: u8 = 18;

impl TestRoom {
    pub(super) fn creature(&mut self, script: &str, place: [f32; 2]) -> Character {
        self.spawn(script, place, TEAM_MONSTER, 0)
    }

    /// A player who doesn't do anything, and doesn't die soon.
    pub(super) fn victim(&mut self, place: [f32; 2]) -> Character {
        let ch = self.spawn_player(place, SOLDIER);
        self.make_strong(ch);
        ch
    }

    pub(super) fn make_strong(&mut self, ch: Character) {
        self.mem[ch.hits_max()] = HITS;
        self.mem[ch.hits()] = HITS;
        self.mem[ch.level()] = 1;
        for kind in 0..7 {
            self.mem[ch.defense(kind)] = 0;
        }
    }

    pub(super) fn hits_lost(&self, ch: Character) -> u8 {
        HITS - self.mem[ch.hits()]
    }

    /// How many frames it takes until this is true.
    pub(super) fn frames_until(&mut self, most: u32, is_done: impl Fn(&TestRoom) -> bool) -> Option<u32> {
        (0..most).find(|_| {
            self.run(1);
            is_done(self)
        })
    }

    pub(super) fn hurt(&mut self, target: Character, attacker: Character, amount: u16) {
        self.script.current_object_data = attacker.ptr();
        self.mem.set(target.invincible_timer(), 0);
        self.mem.set(attacker.target(), target.number());
        self.damage_target(0, amount, 0);
    }

    pub(super) fn name(&mut self, ch: Character) -> String {
        self.run_function(ch, FAST_FUNCTION_GETNAME);
        let letters = (0..).map(|i| self.mem[NAME_STRING + i]).take_while(|letter| *letter != 0);
        letters.map(|letter| letter as char).collect()
    }

    pub(super) fn distance(&self, a: Character, b: Character) -> f32 {
        let [a, b] = [self.place(a), self.place(b)];
        (a[X] - b[X]).hypot(a[Y] - b[Y])
    }
}

#[test]
fn they_come_and_hurt_players_and_companions() {
    let mut room = TestRoom::new();
    for (script, frames) in CREATURES.into_iter().filter(|(_, frames)| *frames > 0) {
        room.obj_setup();
        let player = room.victim([0.0, 8.0]);
        room.creature(script, [0.0, 0.0]);
        let took = room.frames_until(frames, |room| room.hits_lost(player) > 0);
        assert!(took.is_some(), "{script} doesn't hurt a player");
        assert!((1..=5).contains(&room.hits_lost(player)), "{script}: {}", room.hits_lost(player));

        room.obj_setup();
        let squire = room.spawn("CSQUIRE", [0.0, 8.0], TEAM_GOOD, 0);
        room.make_strong(squire);
        room.mem.set(squire.ai_timer(), 0);
        room.creature(script, [0.0, 0.0]);
        let took = room.frames_until(frames, |room| room.hits_lost(squire) > 0);
        assert!(took.is_some(), "{script} doesn't hurt a companion");
    }
}

#[test]
fn they_leave_each_other_alone() {
    let mut room = TestRoom::new();
    for (script, _) in CREATURES {
        room.obj_setup();
        let creature = room.creature(script, [0.0, 0.0]);
        let other = room.creature("CJPJAG", [0.0, 3.5]);
        let hits = room.mem[other.hits()];
        room.run(150);
        assert_eq!(room.mem[other.hits()], hits, "{script}");
        assert!(room.is_alive(creature), "{script}: idle patrol cannot hurt allies");
    }
}

#[test]
fn an_attack_hurts_once_and_then_there_is_a_pause() {
    let mut room = TestRoom::new();
    for (script, damage, pause) in [
        ("CJPJAG", 3, 56),
        ("CJPMONK", 3, 66),
        ("CJPTATU", 3, 84),
        ("CJPCENT", 3, 58),
        ("CJPDRAG", 3, 78),
        ("CJPPLANT", 4, 84),
    ] {
        room.obj_setup();
        let player = room.victim([0.0, 2.8]);
        let creature=room.creature(script, [0.0, 0.0]);
        let source=creature.number() as usize;
        let mut first=None;
        let mut second=None;
        let mut bodies=0;
        // Body collisions and authored attacks are independent native events:
        // the former are permitted in locomotion, each at most once per 60
        // ticks. Do not mistake a valid body pulse during recovery for an
        // early repeated scripted attack, as happened with the armadillo.
        for tick in 0..370 {
            let before=room.hits_lost(player);
            let previous=room.damage.hostile_contact_last[source];
            room.run(1);
            let after=room.hits_lost(player);
            let contact=room.damage.hostile_contact_last[source];
            if contact!=previous {
                let at=contact.expect("new native contact pulse");
                assert!(previous.is_none_or(|last|at.wrapping_sub(last)>=60),
                    "{script}: duplicate body pulse");
                if after>before {
                    assert!((1..=3).contains(&(after-before)),"{script}: invalid body damage");
                    bodies+=1;
                }
                continue;
            }
            if after>before {
                assert_eq!(after-before,damage,"{script}: authored strike damage");
                if first.is_none() { first=Some(tick); }
                else { second=Some(tick);break; }
            }
            if first.is_none() && tick>=119 {break;}
            if first.is_some_and(|at|tick>=at+250) {break;}
        }
        println!("{script}: authored hits {first:?}/{second:?}; {bodies} independent body hits");
        let first=first.expect("first authored attack must actually damage a player");
        assert!(first<120,"{script}: attack must not stall");
        let took=second.map(|tick|tick-first-1);
        // The one who was hurt may be pushed away, so it can take longer.
        assert!(took.is_some_and(|frames|frames>=pause-12 && frames<250),"{script}: {took:?}");
    }
}

#[test]
fn a_shield_helps() {
    let mut room = TestRoom::new();
    for script in ["CJPJAG", "CJPMONK", "CJPTATU", "CJPCENT", "CJPDRAG", "CJPPLANT"] {
        room.obj_setup();
        let player = room.victim([0.0, 2.8]);
        room.mem.set(player.spin(), 49152);
        room.creature(script, [0.0, 0.0]);
        for _ in 0..120 {
            room.mem[player.default_action()] = BLOCK;
            room.mem[player.action()] = BLOCK;
            room.run(1);
        }
        assert_eq!(room.hits_lost(player), 0, "{script}");
    }
}

#[test]
fn who_steps_aside_is_not_hurt() {
    let mut room = TestRoom::new();
    for script in ["CJPFROG", "CJPJAG", "CJPMONK", "CJPTATU", "CJPCENT", "CJPDRAG", "CJPPLANT"] {
        room.obj_setup();
        let player = room.victim([0.0, 3.0]);
        let creature = room.creature(script, [0.0, 0.0]);
        let is_attacking = |room: &TestRoom| room.mem[creature.charge()] == 1;
        assert!(room.frames_until(60, is_attacking).is_some(), "{script}");
        room.mem.set(player.x(), 9.0);
        room.mem.set(player.y(), -3.0);
        room.mem.set(player.goto(), [9.0, -3.0]);
        assert!(room.frames_until(60, |room| room.mem[creature.charge()] == 2).is_some(), "{script}");
        assert_eq!(room.hits_lost(player), 0, "{script}");
    }
}

#[test]
fn a_hit_stops_the_attack() {
    let mut room = TestRoom::new();
    for (script, _) in CREATURES {
        room.obj_setup();
        let player = room.victim([0.0, 3.0]);
        let creature = room.creature(script, [0.0, 0.0]);
        assert!(room.frames_until(60, |room| room.mem[creature.charge()] == 1).is_some(), "{script}");
        room.hurt(creature, player, 1);
        room.run(50);
        assert_eq!(room.hits_lost(player), 0, "{script}");
        assert!(room.particles("PFRGSPIT").is_empty(), "{script}");
    }
}

#[test]
fn they_die_once_and_give_experience() {
    let mut room = TestRoom::new();
    for (script, _) in CREATURES {
        room.obj_setup();
        let player = room.victim([0.0, 20.0]);
        let creature = room.creature(script, [0.0, 0.0]);
        let given = room.mem.get(creature.experience_given());
        assert!((5..=8).contains(&given), "{script}: {given}");
        room.hurt(creature, player, 100);
        let took = room.frames_until(120, |room| !room.is_alive(creature));
        assert!(took.is_some_and(|frames| frames > 10), "{script}: {took:?}");
        let experience = room.mem.get(player.experience());
        assert!((2..=given * 2).contains(&experience), "{script}: {experience} of {given}");
        assert_eq!(room.hits_lost(player), 0, "{script}");
    }
}

#[test]
fn more_players_find_stronger_ones() {
    let mut room = TestRoom::new();
    let hits = |players: usize| {
        room.obj_setup();
        for device in room.input.player_device_type.iter_mut().take(players) {
            *device = PLAYER_DEVICE_KEYBOARD;
        }
        let plant = room.creature("CJPPLANT", [0.0, 0.0]);
        room.mem[plant.hits()]
    };
    // Approved ordinary-hostile party scaling: +25% per additional player, rounded to nearest HP.
    assert_eq!([0, 1, 2, 3, 4].map(hits), [14, 14, 18, 21, 25]);
}

#[test]
fn a_frog_poisons_with_its_spit() {
    let mut room = TestRoom::new();
    let player = room.victim([0.0, 7.0]);
    let frog = room.creature("CJPFROG", [0.0, 0.0]);
    assert!(room.frames_until(60, |room| !room.particles("PFRGSPIT").is_empty()).is_some());
    assert!(room.distance(player, frog) > 6.0, "it doesn't have to come closer");
    assert!(room.frames_until(30, |room| room.hits_lost(player) > 0).is_some());
    assert_eq!(room.hits_lost(player), 2);
    assert!((290..=300).contains(&room.mem.get(player.poison_timer())), "{}", room.mem.get(player.poison_timer()));
    assert!(room.particles("PFRGSPIT").is_empty());

    // The second one doesn't add up
    let place = room.place(player);
    room.mem.set(player.goto(), place);
    let lost = room.hits_lost(player);
    room.frames_until(200, |room| room.hits_lost(player) > lost + 1);
    assert!(room.mem.get(player.poison_timer()) <= 300);
}

#[test]
fn a_frog_does_not_spit_over_a_hill() {
    let mut room = TestRoom::new();
    room.set_floor(3.0, |_, y| (3.0..5.0).contains(&y));
    room.victim([0.0, 7.0]);
    room.creature("CJPFROG", [0.0, 0.0]);
    assert_eq!(room.frames_until(200, |room| !room.particles("PFRGSPIT").is_empty()), None);
}

#[test]
fn an_armadillo_rolls_and_stops_in_time() {
    const CURL: u8 = 32;
    const OPEN: u8 = 33;
    let mut room = TestRoom::new();
    let player = room.victim([0.0, 14.0]);
    let armadillo = room.creature("CJPTATU", [0.0, 0.0]);
    let mut actions = vec![];
    let source = armadillo.number() as usize;
    let mut body_damage = 0;
    for tick in 0..400 {
        let previous = room.damage.hostile_contact_last[source];
        let before = room.hits_lost(player);
        room.run(1);
        let after = room.hits_lost(player);
        let contact = room.damage.hostile_contact_last[source];
        if after > before {
            assert_ne!(contact, previous, "tick {tick}: rolling or opening must not inflict an independent attack");
            let at = contact.expect("actual native body contact");
            assert!(previous.is_none_or(|last| at.wrapping_sub(last) >= 60));
            assert_eq!(after-before, 1, "ordinary armadillo body contact damage");
            body_damage += after-before;
        }
        let action = room.mem[armadillo.action()];
        if actions.last() != Some(&action) {
            actions.push(action);
        }
        if action == ACTION_BASH_LEFT {
            break;
        }
    }
    let first: Vec<u8> = actions.iter().copied().skip_while(|action| *action != CURL).collect();
    assert_eq!(first[..3], [CURL, ACTION_WALK, OPEN], "{actions:?}");
    assert_eq!(*actions.last().unwrap(), ACTION_BASH_LEFT, "{actions:?}");
    assert!(body_damage <= 1, "one ordinary body collision at most");
    assert_eq!(room.hits_lost(player), body_damage, "rolling and opening cause no separate strike");
    assert!(room.distance(player, armadillo) > 1.8,
        "rolling must brake before crowding the target: distance {}, body damage {body_damage}",room.distance(player,armadillo));

    // An intentional actual body overlap still hurts the player. The safer
    // approach must not be obtained by disabling native creature contact.
    let mut room=TestRoom::new();
    let player=room.victim([0.0,1.5]);
    let armadillo=room.creature("CJPTATU",[0.0,0.0]);
    room.mem.set(armadillo.ai_timer(),60);
    room.run(1);
    assert_eq!(room.hits_lost(player),1,"real armadillo body overlap");
    assert!(room.damage.hostile_contact_last[armadillo.number() as usize].is_some());
}

#[test]
fn hunters_do_not_run_into_holes_or_water() {
    let mut room = TestRoom::new();
    for (script, _) in CREATURES.into_iter().filter(|(script, _)| !["CJPDRAG", "CJPPLANT"].contains(script)) {
        for is_water in [false, true] {
            room.obj_setup();
            room.set_water(WATER_TYPE_WATER, -100.0);
            let depth = if is_water {
                room.set_water(WATER_TYPE_WATER, 0.0);
                -5.0
            } else {
                -30.0
            };
            room.set_floor(depth, |_, y| (8.0..16.0).contains(&y));
            room.victim([0.0, 20.0]);
            let creature = room.creature(script, [0.0, 0.0]);
            // Keep the actual last native steps before failure, including the
            // difference between the AI-selected direction and root motion.
            let mut trace = std::collections::VecDeque::with_capacity(24);
            for tick in 0..400 {
                let p = room.mem.get(creature.position());
                let floor = room.room_heightmap_height(room.common.roombuffer, p[X], p[Y]);
                let v = room.mem.get(creature.velocity());
                let goto = room.mem.get(creature.goto());
                if trace.len() == 24 { trace.pop_front(); }
                trace.push_back((tick, p, floor, v, goto, room.mem[creature.hits()], room.mem[creature.action()], room.mem.get(creature.ai_timer())));
                room.run(1);
                assert!(room.is_alive(creature), "{script}, water {is_water}, died after tick {tick}; last native (tick,position,floor,velocity,goto,hp,action,ai_timer): {trace:?}");
            }
            let [_, y] = room.place(creature);
            assert!(y < 8.5, "{script}, water {is_water}: {y}; last native trace: {trace:?}");
        }
    }
}

#[test]
fn a_centipede_and_a_dragonfly_move_without_steps_in_their_models() {
    let mut room = TestRoom::new();
    for (script, speed) in [("CJPCENT", 0.165), ("CJPDRAG", 0.235)] {
        room.obj_setup();
        room.victim([0.0, 14.0]);
        let creature = room.creature(script, [0.0, 0.0]);
        // It finishes what it does first
        room.run(45);
        let [_, before] = room.place(creature);
        room.run(20);
        let [_, after] = room.place(creature);
        assert!((after - before - speed * 20.0).abs() < 0.2, "{script}: {}", after - before);
    }
}

#[test]
fn a_centipede_stops_in_front_of_who_it_attacks() {
    let mut room = TestRoom::new();
    // Also when it still has to turn there
    for place in [[0.0, 12.0], [5.0, 2.0]] {
        room.obj_setup();
        let player = room.victim(place);
        let centipede = room.creature("CJPCENT", [0.0, 0.0]);
        let mut nearest = f32::MAX;
        for _ in 0..250 {
            room.run(1);
            nearest = nearest.min(room.distance(player, centipede));
        }
        // It would run through the player before its animation ends
        assert!(nearest > 3.0 && room.hits_lost(player) > 0, "{place:?}: {nearest}");
    }
}

#[test]
fn a_centipede_bends_where_it_walks() {
    let mut room = TestRoom::new();
    let player = room.victim([0.0, 12.0]);
    let centipede = room.creature("CJPCENT", [0.0, 0.0]);
    let joints = |room: &TestRoom, bone: u32| -> [f32; 3] {
        let bones = room.character.temp_character_bone_frame[centipede.number() as usize];
        room.mem.floats(bones + 61 * 24 + bone * 24)
    };
    // Nothing moved to somewhere else, before it walks
    let [head, tail] = [joints(&room, 1), joints(&room, 50)];
    assert!(head[Y] > 1.0 && tail[Y] < -1.0, "{head:?} {tail:?}");
    assert!(tail[X].abs() < 2.0);
    room.run(25);
    room.mem.set(player.position(), [14.0, 4.0, 0.0]);
    room.mem.set(player.goto(), [14.0, 4.0]);
    room.run(45);
    let [head, tail] = [joints(&room, 1), joints(&room, 50)];
    let long = (head[X] - tail[X]).hypot(head[Y] - tail[Y]);
    assert!(head[X] > tail[X] + 1.0 && head.iter().chain(&tail).all(|i| i.is_finite()));
    assert!((2.0..7.0).contains(&long), "{long}");
}

#[test]
fn a_dragonfly_dives() {
    let mut room = TestRoom::new();
    let player = room.victim([0.0, 4.0]);
    let dragonfly = room.creature("CJPDRAG", [0.0, 0.0]);
    let heights: Vec<f32> = (0..90)
        .map(|_| {
            room.run(1);
            room.mem.get(dragonfly.z())
        })
        .collect();
    let highest = heights.iter().copied().fold(0.0, f32::max);
    assert!(highest > 1.7 && highest < 3.5, "{highest}");
    assert!(room.hits_lost(player) > 0);
    assert!((heights[80] - 1.7).abs() < 0.6, "{}", heights[80]);
}

#[test]
fn a_plant_turns_but_stays() {
    let mut room = TestRoom::new();
    let player = room.victim([-3.0, -1.0]);
    let plant = room.creature("CJPPLANT", [0.0, 0.0]);
    room.think(plant);
    room.character_bone_frame_all();
    room.run(2);
    let front = [room.mem.get(plant.front_x()), room.mem.get(plant.front_y())];
    assert!(front[X] < -0.9 && front[Y] < -0.2, "{front:?}");
    assert!(room.frames_until(60, |room| room.hits_lost(player) > 0).is_some());
    room.hurt(plant, player, 1);
    room.run(100);
    assert_eq!(room.place(plant), [0.0, 0.0]);
}

#[test]
fn all_have_names() {
    let mut room = TestRoom::new();
    let names: Vec<String> = CREATURES
        .into_iter()
        .map(|(script, _)| {
            let creature = room.creature(script, [0.0, 0.0]);
            room.name(creature)
        })
        .collect();
    let expected = [
        "Poison Frog",
        "Shadow Jaguar",
        "Capuchin",
        "Armadillo",
        "Giant Centipede",
        "Giant Dragonfly",
        "Carnivorous Plant",
    ];
    assert_eq!(names, expected);
}

// ---- traps

/// The trap, and somebody who runs into it.
fn set_off(subtype: u8, place: [f32; 2]) -> (TestRoom, Character, Character) {
    let mut room = TestRoom::new();
    let trap = room.spawn("CELTRAP", [0.0, 0.0], TEAM_MONSTER, subtype);
    let player = room.victim([20.0, 0.0]);
    room.run(60);
    assert_eq!(room.mem[trap.alpha()], 0);
    assert_eq!(room.name(trap), "");
    room.mem.set(player.x(), place[X]);
    room.mem.set(player.y(), place[Y]);
    room.mem.set(player.goto(), place);
    assert!(room.frames_until(10, |room| room.mem[trap.alpha()] == 255).is_some());
    (room, trap, player)
}

#[test]
fn roots_hold_for_a_moment() {
    let (mut room, trap, player) = set_off(ROOTS, [3.0, 0.0]);
    assert_eq!(room.name(trap), "Grasping Roots");
    let is_held = |room: &TestRoom| room.mem[player.action()] == ACTION_STUN_BEGIN as u8;
    room.run(30);
    assert!(!is_held(&room), "there's time to run away");
    assert!(room.frames_until(15, is_held).is_some());
    assert!(room.frames_until(60, |room| room.mem[player.action()] == ACTION_STAND).is_some());
    assert_eq!(room.hits_lost(player), 0);
}

#[test]
fn spores_poison() {
    let (mut room, trap, player) = set_off(SPORES, [3.0, 0.0]);
    assert_eq!(room.name(trap), "Spore Cluster");
    room.run(30);
    assert_eq!(room.mem.get(player.poison_timer()), 0);
    room.run(60);
    let poison = room.mem.get(player.poison_timer());
    assert!((250..=360).contains(&poison), "{poison}");
}

#[test]
fn thorns_fly_to_all_sides() {
    let (mut room, trap, player) = set_off(THORNS, [4.0, 0.0]);
    assert_eq!(room.name(trap), "Thorn Flower");
    room.frames_until(40, |room| !room.particles("PTHORN").is_empty());
    assert_eq!(room.particles("PTHORN").len(), 8);
    room.run(20);
    assert_eq!(room.hits_lost(player), 2);
    assert!(room.particles("PTHORN").is_empty());
}

#[test]
fn who_runs_away_from_a_trap_is_fine() {
    for subtype in [ROOTS, SPORES, THORNS] {
        let (mut room, trap, player) = set_off(subtype, [3.0, 0.0]);
        room.mem.set(player.x(), 20.0);
        room.mem.set(player.goto(), [20.0, 0.0]);
        room.run(100);
        assert_eq!((room.hits_lost(player), room.mem.get(player.poison_timer())), (0, 0));
        // And it's hidden again, until somebody comes back
        assert_eq!(room.mem[trap.alpha()], 0);
        room.run(200);
        room.mem.set(player.x(), 3.0);
        room.mem.set(player.goto(), [3.0, 0.0]);
        assert!(room.frames_until(10, |room| room.mem[trap.alpha()] == 255).is_some());
    }
}

#[test]
fn companions_do_not_set_off_traps() {
    let mut room = TestRoom::new();
    for subtype in [ROOTS, SPORES, THORNS] {
        room.obj_setup();
        let trap = room.spawn("CELTRAP", [0.0, 0.0], TEAM_MONSTER, subtype);
        let squire = room.spawn("CSQUIRE", [2.0, 0.0], TEAM_GOOD, 0);
        let hits = room.mem[squire.hits()];
        room.run(100);
        assert_eq!((room.mem[trap.alpha()], room.mem[squire.hits()]), (0, hits));
    }
}

#[test]
fn hubbins_see_traps() {
    let mut room = TestRoom::new();
    let trap = room.spawn("CELTRAP", [0.0, 0.0], TEAM_MONSTER, ROOTS);
    room.spawn_player([10.0, 0.0], HUBBIN);
    room.run(100);
    assert_eq!(room.mem[trap.alpha()], 50);
    assert_eq!(room.name(trap), "Grasping Roots");
}

/// All of them are in the rooms, and stay there while the player is at the gate.
#[test]
fn the_forest_has_all_of_them() {
    let (mut room, _) = new_map();
    let mut found = [0; CREATURES.len() + 1];
    for number in forest_rooms(&mut room) {
        room.call("MAPGEN.SETCURRENTROOM", &[number]);
        room.call("CDOOR.CHANGEROOM", &[number, 0]);
        room.run(1);
        for (i, script) in CREATURES.map(|(script, _)| script).into_iter().chain(["CELTRAP"]).enumerate() {
            let script = room.file(script, SDF_FILE_IS_RUN);
            let is_it = |ch: &u16| {
                room.object.main_character_on[*ch as usize] != 0
                    && room.object.main_character_script_start[*ch as usize] == script
            };
            found[i] += (0..MAX_CHARACTER).filter(is_it).count();
        }
        room.run(60);
    }
    assert!(found.iter().all(|count| *count > 0), "{found:?}");
}

#[test]
fn normal_forest_hostiles_patrol_and_plant_stays_rooted() {
    let mut room = TestRoom::new();
    for (script, _) in CREATURES {
        room.obj_setup();
        let mob = room.creature(script, [0.0, 0.0]);
        let mut moved: f32 = 0.0;
        for _ in 0..210 {
            room.run(1);
            let [x, y] = room.place(mob);
            moved = moved.max(x.hypot(y));
        }
        assert!(room.is_alive(mob), "{script}");
        if script == "CJPPLANT" {
            assert!(moved < 0.1, "rooted plant moved");
        } else {
            assert!(moved > 1.2, "{script} did not patrol: {moved}");
        }
    }
}

#[test]
fn forest_frog_covers_more_ground_with_native_airborne_hop() {
    let mut room = TestRoom::new();
    room.victim([0.0, 18.0]);
    let frog = room.creature("CJPFROG", [0.0, 0.0]);
    // The old authored gait was 11 moving poses of 38, with a total
    // nominal 1.296ft per hop including its dexterity correction.
    // The new velocity is applied only on those 11 airborne poses.
    room.run(130);
    let [x, y] = room.place(frog);
    assert!(y > 5.2 && x.abs() < 1.0, "frog pursuit from 18ft: {x},{y}");
}

#[test]
fn forest_owned_mobile_fauna_keeps_legacy_no_enemy_idle() {
    let mut room = TestRoom::new();
    for (script, _) in CREATURES {
        room.obj_setup();
        let owner = room.spawn_player([0.0, -15.0], 0);
        let pet = room.spawn(script, [0.0, 0.0], TEAM_GOOD, 0);
        room.mem.set(pet.owner(), owner.number());
        room.run(100);
        let [x, y] = room.place(pet);
        assert!(x.hypot(y) < 0.1, "{script} companion gained hostile patrol");
    }
}