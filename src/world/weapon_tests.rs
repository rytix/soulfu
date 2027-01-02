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

/// Actual item tap and native projectile collision, with a stationary practice
/// target. Isolate base-damage dice from retaliation, cumulative wounds, and
/// death; each shot has the normal equipped item and consumes a real arrow.
/// The old 60-tap sample let a retaliating squire kill the player after eight
/// shots, so it could miss a legal minimum roll without a damage regression.
#[test]
fn arrows_hit_harder_with_dexterity() {
    use std::collections::BTreeSet;
    // The normal native HP loss is raw bow damage plus its original one wound.
    // Basic / enchanted / long / crafted regional and Wildwood, with legal DEX.
    for (bow, dex, minimum, maximum) in [
        (BOW, 10, 2u8, 4u8), (BOW, 40, 4, 6),
        (BOW+1, 18, 3, 5), (BOW+1, 22, 4, 6),
        (BOW+2, 30, 5, 7), (BOW+3, 30, 5, 7),
        (LONG_BOW, 20, 4, 6), (LONG_BOW, 40, 5, 7),
        (LONG_BOW+1, 40, 6, 8), (LONG_BOW+2, 45, 7, 9),
        (LONG_BOW+3, 50, 7, 9),
        (1588, 30, 3, 6), (1720, 40, 5, 7),
        (WILDWOOD_BOW, 40, 7, 9), (WILDWOOD_BOW, 50, 7, 9),
    ] {
        let (mut room, player, target) = fight([bow, 0], 8.0);
        room.mem[player.strength()] = 50;
        room.mem[player.dexterity()] = dex;
        let mut observed = BTreeSet::new();
        let expected: BTreeSet<_> = (minimum..=maximum).collect();
        for seed in 0..128u16 {
            // Reset fixture only between shots. No changes to projectile
            // velocity, scripted damage, or collision on the actual flight.
            for part in room.particles("PARROW") {
                room.obj_destroy(part.ptr());
            }
            room.mem.set_floats(player.ptr(), &[0., 0., 0., 0., 0.]);
            room.mem.set(player.floor_z(), 0.);
            room.mem.set_floats(player.velocity_x().ptr(), &[0.; 3]);
            room.mem.set(player.spin(), EAST);
            room.mem[player.hits()] = room.mem[player.hits_max()];
            room.mem[player.hits_tapped()] = 0;
            room.mem[player.action()] = ACTION_STAND;
            room.mem.set(player.reload_left_timer(), 0);
            room.mem.set(player.invincible_timer(), 600);
            room.mem.set_floats(target.ptr(), &[8., 0., 0., 8., 0.]);
            room.mem.set(target.floor_z(), 0.);
            room.mem.set_floats(target.velocity_x().ptr(), &[0.; 3]);
            room.mem[target.hits()] = 100;
            room.mem[target.hits_tapped()] = 0;
            room.mem[target.action()] = ACTION_STAND;
            room.mem.set(target.ai_timer(), 65535);
            room.mem.set(target.invincible_timer(), 0);
            let flags = room.mem.get(target.flags()) | CHAR_NO_BACKSTAB as u16; // normal (non-critical) arrow roll only
            room.mem.set(target.flags(), flags);
            for d in 0..7 {
                room.mem[target.defense(d)] = 0;
            }
            room.mem.set_item(player.item(0), QUIVER_10);
            room.character_bone_frame_all();
            room.random.next_random = seed;
            room.tap(player, LEFT);
            for _ in 0..90 {
                room.run(1);
                let hit = room.lost_hits(target);
                if hit > 0 {
                    assert!(
                        (minimum..=maximum).contains(&hit),
                        "bow {bow}, dex {dex}, seed {seed}: damage {hit} outside authored range"
                    );
                    assert_ne!(room.mem.item(player.item(0)), QUIVER_10, "native shot consumes arrow");
                    observed.insert(hit);
                    break;
                }
            }
            // Once hit, native aggro may arm the squire for the next tick; the
            // next iteration resets its practice fixture, not its damage.
            if observed == expected {
                break;
            }
        }
        println!("bow {bow}, DEX{dex}, controlled native rolls {observed:?} expected {expected:?}");
        assert_eq!(
            observed, expected,
            "the exact minimum and maximum and middle roll must all occur on real projectile contact"
        );
    }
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

/// The normal button event schedules each arrow. Verify the reload timer and
/// actual native animation/arrow consumption, not a fabricated frame counter.
#[test]
fn elf_bows_keep_native_draw_and_a_finite_recovery_at_every_tier() {
    for (bow, dex) in [(56u16, 18u8), (57, 22), (58, 30), (59, 35),
                      (60, 20), (61, 40), (62, 45), (63, 50),
                      (1588, 30), (1720, 40), (288, 45), (288, 50)] {
        let mut room = TestRoom::new();
        let elf = room.spawn_player([0., 0.], 4);
        room.mem[elf.dexterity()] = dex;
        for i in 0..16 { room.mem.set_item(elf.item(i), 0); }
        room.mem.set_item(elf.item(0), QUIVER_10);
        room.equip(elf, LEFT, bow);
        room.mem.set(elf.spin(), EAST);
        room.run(2);
        let old = 65 - (65 * u16::from(dex.min(50))) / 50;
        let expected = old.max(25);
        let mut starts = Vec::new();
        let mut shots = Vec::new();
        let mut last_quiver = QUIVER_10;
        for tick in 0..260u32 {
            if starts.len() < 3 && room.mem.get(elf.reload_left_timer()) == 0
                && matches!(room.mem[elf.action()], ACTION_STAND | ACTION_WALK) {
                room.press(elf, LEFT);
                room.release(elf, LEFT);
                assert_eq!(room.mem[elf.action()], ACTION_FIRE_BEGIN as u8, "bow {bow} DEX {dex}");
                assert_eq!(room.mem.get(elf.reload_left_timer()), expected, "bow {bow} DEX {dex}");
                starts.push(tick);
            }
            room.run(1);
            let quiver = room.mem.item(elf.item(0));
            if quiver != last_quiver {
                assert_eq!(quiver, last_quiver + 1, "one native arrow per action");
                shots.push(tick);
                last_quiver = quiver;
            }
            if shots.len() == 3 && matches!(room.mem[elf.action()], ACTION_STAND | ACTION_WALK) { break; }
        }
        assert_eq!(starts.len(), 3, "bow {bow} DEX {dex}: {starts:?}");
        assert_eq!(shots.len(), 3, "bow {bow} DEX {dex}: {shots:?}");
        assert!(starts.windows(2).all(|v| v[1]-v[0] >= u32::from(expected)));
        assert!(starts.windows(2).all(|v| v[1]-v[0] <= u32::from(expected)+10));
        assert!(shots.iter().zip(&starts).all(|(shot,start)| *shot >= *start && *shot-*start <= 32));
    }
}

#[test]
fn non_elf_bow_recovery_keeps_original_dex_scaling() {
    let mut room = TestRoom::new();
    let hero = room.spawn_player([0., 0.], SOLDIER);
    room.mem[hero.dexterity()] = 50;
    room.mem.set_item(hero.item(0), QUIVER_10);
    room.equip(hero, LEFT, LONG_BOW);
    room.run(2);
    room.press(hero, LEFT);
    room.release(hero, LEFT);
    assert_eq!(room.mem[hero.action()], ACTION_FIRE_BEGIN as u8);
    assert_eq!(room.mem.get(hero.reload_left_timer()), 0, "no broad bow nerf");
}

/// Preserve actual useful HP damage even for the starter magic bow against
/// the original armored Porc. Keep unmodified natural armor and HP at all
/// three points; the shot may be resisted, but the original wound remains.
#[test]
fn elf_bows_still_hurt_naturally_armored_enemies_early_middle_and_late() {
    for (bow,dex,low,high) in [(BOW+1,18u8,2u16,4u16),
                              (LONG_BOW,30,3,5),
                              (WILDWOOD_BOW,45,6,8)] {
        let mut room=TestRoom::new();
        let elf=room.spawn_player([0.,0.],4);
        room.mem[elf.dexterity()]=dex;
        for i in 0..16 { room.mem.set_item(elf.item(i),0); }
        room.mem.set_item(elf.item(0),QUIVER_10);
        room.equip(elf,LEFT,bow);
        room.mem.set(elf.spin(),EAST);
        let foe=room.spawn("CPORC",[8.,0.],TEAM_MONSTER,0);
        room.mem.set(foe.spin(),EAST);
        room.mem.set(foe.ai_timer(),65535);
        // Suppress critical rolls only, retaining genuine native defenses.
        let foe_flags=room.mem.get(foe.flags())|CHAR_NO_BACKSTAB as u16;
        room.mem.set(foe.flags(),foe_flags);
        room.run(2);
        let defense=room.mem[foe.defense(0)];
        let wound_def=room.mem[foe.defense(DAMAGE_WOUND as u32)];
        assert!(defense >= 3 && defense < 128);
        assert_eq!(wound_def,0,"natural Porc's original wound armor");
        room.damage.balance_probe=Some(Vec::new());
        room.press(elf,LEFT);
        room.release(elf,LEFT);
        for _ in 0..90 {
            room.run(1);
            if room.damage.balance_probe.as_ref().unwrap().iter()
                .any(|e|e.victim==foe.number() && e.attacker==elf.number()) { break; }
        }
        let log=room.damage.balance_probe.take().unwrap();
        let e=log.iter().find(|e|e.victim==foe.number() && e.attacker==elf.number()).expect("real arrow hits armored Porc");
        assert!((low..=high).contains(&e.requested), "raw bow {bow} DEX{dex}: {}",e.requested);
        assert_eq!(e.requested_wound,1);
        assert_eq!(e.mitigated,e.requested.saturating_sub(u16::from(defense)));
        assert_eq!(e.mitigated_wound,1);
        assert!(e.hp_before>e.hp_after,"the actual armored enemy still loses HP");
        println!("bow {bow} DEX{dex}: raw {}+{}w, armor {defense}, mitigated {}+{}w, HP {}->{}",
            e.requested,e.requested_wound,e.mitigated,e.mitigated_wound,e.hp_before,e.hp_after);
    }
}

#[test]
fn strength_weapon_balance_targets_only_current_player_items() {
    let mut r=TestRoom::new();
    let hero=r.spawn_player([0.,0.],6);
    let enemy=r.spawn("CPORC",[10.,0.],TEAM_MONSTER,0);
    let pet=r.spawn("CRAT",[-10.,0.],TEAM_GOOD,0);
    // Exact, scoped player bonuses. The high-end weapons are unchanged.
    for (item,bonus) in [(184,0),(192,1),(193,1),(200,1),(207,1),(208,0),(216,0),
                         (224,0),(144,0),(152,0),(176,0),(136,0),(1568,2),(1576,2),
                         (1696,1),(1704,0),(256,0),(264,0),(272,0),(280,0)] {
        assert_eq!(r.call("PATTACK.STRENGTHWEAPONBONUS",&[hero.ptr() as i32,item]),bonus,"hero {item}");
        assert_eq!(r.call("PATTACK.STRENGTHWEAPONBONUS",&[enemy.ptr() as i32,item]),0,"enemy {item}");
        assert_eq!(r.call("PATTACK.STRENGTHWEAPONBONUS",&[pet.ptr() as i32,item]),0,"companion {item}");
    }
}

#[test]
fn strength_weapon_balance_native_forest_axe_hits_harder() {
    let (mut r,hero,enemy)=fight([0,1568],3.5);
    r.mem[hero.dexterity()]=0; // no random critical
    r.mem.set(enemy.ai_timer(),60000);
    r.damage.balance_probe=Some(Vec::new());
    r.tap(hero,RIGHT);
    r.wait(120,|room|room.lost_hits(enemy)>0).expect("native Forest axe actually hits");
    let recorded=r.damage.balance_probe.take().unwrap();
    let hit=recorded.iter().find(|h|h.victim==enemy.number()&&h.attacker==hero.number()).expect("physical hit recorded");
    // Base 1..2 + STR40/10 + two new points. Original damage was 5..6.
    assert!((7..=8).contains(&hit.requested),"actual raw {}",hit.requested);
    assert_eq!(hit.requested_wound,1);
}

#[test]
fn kat_strength_weapons_assets_and_pure_strength_requirements() {
    let mut r=TestRoom::new();
    let hero=r.spawn_player([0.,0.],6);
    r.mem[hero.dexterity()]=0;
    r.mem[hero.intelligence()]=0;
    for (item,req,model) in [(1880,30,"KZEDICT"),(1888,35,"KZRELIC"),(1896,40,"KZABYSS")] {
        for variant in 0..8i32 {
            let t=r.item.types.get(item+variant).expect("registered weapon variant");
            assert_eq!((t.strength,t.dexterity,t.intelligence),(req,0,0),"item {item}+{variant}");
        }
        r.mem[hero.strength()]=req-1;
        assert_eq!(r.call("WBAG.FITS",&[hero.ptr() as i32,item,243]),0);
        r.mem[hero.strength()]=req;
        assert_ne!(r.call("WBAG.FITS",&[hero.ptr() as i32,item,243]),0);
        let model=r.file(model,SDF_FILE_IS_RDY);
        for hand in [LEFT,RIGHT] {
            r.equip(hero,hand,item as u16);
            let m=if hand==LEFT{hero.left_model()}else{hero.right_model()};
            assert_eq!(r.model_slot_get_ptr(m.ptr()),model);
            assert_eq!(r.model_slot_texture(m.ptr(),0),r.file("KZFORGE",SDF_FILE_IS_RGB));
        }
    }
    for (item,model) in [(THROWING_AXE,"THRAX1"),(GREAT_THROWING_AXE,"THRAX2"),(200,"HATCHET"),(216,"BAXE"),
                        (1592,"FHHATCH"),(1728,"DVHATCH"),(SPEAR,"SPEAR"),(WAR_SPEAR,"LANCE")] {
        r.equip(hero,RIGHT,item);
        assert_eq!(r.model_slot_get_ptr(hero.right_model().ptr()),r.file(model,SDF_FILE_IS_RDY),"item {item} has own model");
    }
}

#[test]
fn kat_strength_weapons_thrower_retains_native_return() {
    for (item,model) in [(THROWING_AXE,"THRAX1"),(GREAT_THROWING_AXE,"THRAX2")] {
        let (mut r,hero,enemy)=fight([0,item],8.0);
        let model=r.file(model,SDF_FILE_IS_RDY);
        assert_eq!(r.model_slot_get_ptr(hero.right_model().ptr()),model);
        r.mem.set(enemy.ai_timer(),60000);
        r.tap(hero,RIGHT);
        r.wait(60,|room| !room.in_the_air().is_empty()).expect("native flight");
        assert!(r.hand_is_empty(hero,RIGHT));
        r.wait(90,|room|room.in_the_air().is_empty()).expect("native return");
        r.wait(80,|room|!room.hand_is_empty(hero,RIGHT)).expect("native hand restores");
        assert_eq!(r.model_slot_get_ptr(hero.right_model().ptr()),model);
    }
}

#[test]
fn kat_strength_weapons_local_and_guest_merchant_shelves() {
    use crate::world::map::MAP_ROOM_SRF;
    let mut r=TestRoom::new();
    r.call("MAPGEN.SETUP",&[]);
    let h=r.spawn_player([0.,0.],6);
    for (town,kind,expected) in [("TOWN000",1,vec![184,192,200]),("CAVESTN0",5,vec![208,256,272]),
                                  ("MINESTN0",9,vec![1880,224,256,272,264]),
                                  ("WIZCITY0",1,vec![1880,1888,1896,224,264,280])] {
        let srf=r.file(town,SDF_FILE_IS_SRF)as i32;
        let room=(0..r.map.num_map_room as i32).find(|&n|r.map_get(n,MAP_ROOM_SRF)==Some(srf)).expect("campaign town");
        if town=="MINESTN0" {r.map.dwarf_siege=crate::world::dwarf_siege::DwarfSiege::from_saved(5);}
        r.call("MAPGEN.SETCURRENTROOM",&[room]);
        for script in ["WSTATUS","WCOOPINV"] {
            let run=r.file(script,SDF_FILE_IS_RUN);
            let ptr=r.obj_spawn(WINDOW,0.,0.,0.,run,65535);
            let w=Window::from_ptr(ptr).unwrap();
            r.mem.set(w.binding(),h.number());
            r.mem.set(w.stat(5),0);
            if script=="WCOOPINV" {
                assert_eq!(r.call_as(ptr,"WCOOPINV.LOADSTOCK",&[kind]),4,"load {town} {script}");
            } else {
                r.call_as(ptr,"PSHOP.SETUPSHOPINVENTORY",&[ptr as i32,kind]);
            }
            let first:Vec<u16>=(0..6).map(|i|r.mem.item(w.shop_item(i))).collect();
            if script=="WCOOPINV" {
                assert_eq!(r.call_as(ptr,"WCOOPINV.NEXTSHELF",&[kind]),1);
            } else {
                assert_eq!(r.call_as(ptr,"PSHOP.STRENGTHSHELF",&[ptr as i32]),1,"shelf {town} {script}");
            }
            let shelf:Vec<u16>=(0..6).map(|i|r.mem.item(w.shop_item(i))).filter(|&id|id!=0).collect();
            assert_eq!(shelf,expected,"{town} {script}");
            if script=="WCOOPINV" {
                assert_eq!(r.call_as(ptr,"WCOOPINV.NEXTSHELF",&[kind]),1);
            } else {
                assert_eq!(r.call_as(ptr,"PSHOP.STRENGTHSHELF",&[ptr as i32]),1,"shelf {town} {script}");
            }
            let restored:Vec<u16>=(0..6).map(|i|r.mem.item(w.shop_item(i))).collect();
            assert_eq!(restored,first,"{town} original stock restored");
            r.obj_destroy(w.ptr());
        }
    }
}
