// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later. See main.rs.

use super::test_room::TestRoom;
use crate::prelude::*;

const MYSTIC: u8 = 5;
const ARTS: u16 = 378;
const ENCHANT: u16 = 379;
const FLAME: u16 = 380;
const ICE: u16 = 381;
const SWORD: u16 = 144;

fn hero(room: &mut TestRoom, int: u8) -> Character {
    let hero = room.spawn_player([0., 0.], MYSTIC);
    room.mem[hero.intelligence()] = int;
    room.mem[hero.dexterity()] = int;
    room.mem[hero.mana_max()] = 20;
    room.mem[hero.mana()] = 20;
    room.mem.set(hero.ai_timer(), 0);
    room.mem[hero.action()] = ACTION_STAND;
    hero
}

fn foe(room: &mut TestRoom, xy: [f32; 2], team: u8) -> Character {
    let foe = room.spawn("CPORC", xy, team, 0);
    room.mem[foe.hits()] = 100;
    room.mem[foe.hits_max()] = 100;
    room.mem.set(foe.ai_timer(), 500);
    room.mem.set(foe.owner(), MAX_CHARACTER);
    for kind in 0..7 {
        room.mem[foe.defense(kind)] = 0;
    }
    foe
}

fn reset_art(room: &mut TestRoom, hero: Character) {
    room.mem[hero.action()] = ACTION_STAND;
    room.mem[hero.default_action()] = ACTION_STAND;
    // Fixture resets are deliberately instantaneous: restore the native stand pose
    // too, rather than re-entering the same rune halfway through its old clip.
    room.mem.set(hero.frame(), 1);
    room.mystic_set(hero.number() as i32, 0, 0);
}

// Advance actual native frames until the single authored impact event; do not
// call Impact directly or bypass the character's animation.
fn cast_rune(room: &mut TestRoom, hero: Character, art: i32) -> i32 {
    let mana = room.mem[hero.mana()];
    let result = room.call_for(hero, "IRUNES.CAST", &[hero.ptr() as i32, art]);
    if result == 1 {
        assert_eq!(room.mem[hero.mana()], mana, "windup must not spend mana");
        assert!((50..=59).contains(&room.mem[hero.action()]));
        let hit = (0..40).any(|_| {
            room.run(1);
            room.mystic_get(hero.number() as i32, 5) == 1
        });
        assert!(hit, "art {art} never reached its native impact marker");
    }
    result
}

#[test]
fn all_start_rolls_have_a_usable_enchant_and_legacy_skill_recovers() {
    let mut room = TestRoom::new();
    let h = room.spawn_player([0., 0.], MYSTIC);
    assert!((11..=15).contains(&room.mem[h.hits()]));
    assert!((10..=14).contains(&room.mem[h.mana()]));
    assert!((0..=4).contains(&room.mem[h.intelligence()]));
    assert!((15..=19).contains(&room.mem[h.dexterity()]));
    assert_eq!(room.mem.item(h.weapon(1)), SWORD);
    assert_eq!(room.mem.item(h.weapon(2)), 1);
    assert_eq!(room.mem.item(h.weapon(3)), ARTS);
    assert_eq!(room.mem.item(h.item(0)), 3);
    assert_eq!(room.mem.item(h.weapon(0)), ENCHANT);
    assert_eq!(room.mem.item(h.item(3)), 2);
    for slot in (0..16).map(|i| h.item(i)).chain((0..4).map(|i| h.weapon(i))) {
        let item = room.mem.item(slot);
        assert!(!(232..=255).contains(&item), "legacy orb {item} in initial loadout");
    }
    for orb in 232..=255 {
        if ![241,254,255].contains(&orb) {
            assert_eq!(room.call_for(h, "CLASSES.ISALLOWED", &[h.ptr() as i32,orb]), 0);
        }
    }
    for (art, need) in [(1,10),(2,15),(3,20),(4,25),(5,30)] {
        room.mem[h.intelligence()] = 50;
        room.mem[h.dexterity()] = need-1;
        assert_eq!(room.call_for(h, "IRUNES.ISKNOWN", &[h.ptr() as i32,art]), 0);
        room.mem[h.intelligence()] = 0;
        room.mem[h.dexterity()] = need;
        assert_eq!(room.call_for(h, "IRUNES.ISKNOWN", &[h.ptr() as i32,art]), 1);
    }
    for int in 0..=4 {
        for mana in 8..=12 {
            room.mem[h.intelligence()] = int;
            room.mem[h.mana_max()] = mana;
            room.mem[h.mana()] = mana;
            assert_eq!(room.call_for(h, "CLASSES.CANUSE", &[h.ptr() as i32, ENCHANT as i32]), 1);
        }
    }
    room.mem.set_item(h.weapon(3), 2);
    room.mem.set_item(h.item(3), 0);
    room.call_for(h, "CLASSES.GIVESKILL", &[h.ptr() as i32]);
    assert_eq!(room.mem.item(h.weapon(3)), ARTS);
    assert_eq!((0..16).filter(|i| room.mem.item(h.item(*i)) == 2).count(), 1);
}

#[test]
fn only_mystic_players_cast_brands_without_replacing_wizard_pages() {
    let mut room = TestRoom::new();
    let h = hero(&mut room, 50);
    for class in 0..9 {
        room.mem[h.class()] = class;
        for orb in [ENCHANT, FLAME, ICE, 241, 254, 255] {
            assert_eq!(
                room.call_for(h, "CLASSES.CANUSE", &[h.ptr() as i32, orb as i32]),
                i32::from(class == MYSTIC),
                "class {class} orb {orb}"
            );
            assert_eq!(room.call_for(h, "IBRAND.ALLOWSCASTER", &[h.ptr() as i32]), i32::from(class == MYSTIC));
            assert_eq!(room.call_for(h, "IBRAND.CANCAST", &[h.ptr() as i32, orb as i32]), i32::from(class == MYSTIC));
            assert_eq!(
                room.call_for(h, "ARCANE.ISPAGE", &[h.ptr() as i32, orb as i32]),
                i32::from(class == 1 && orb < 256)
            );
        }
        assert_eq!(room.call_for(h, "CLASSES.CANUSE", &[h.ptr() as i32, ARTS as i32]), i32::from(class == MYSTIC));
    }
    let enemy = foe(&mut room, [5., 5.], TEAM_MONSTER);
    assert_eq!(room.call_for(enemy, "IBRAND.ALLOWSCASTER", &[enemy.ptr() as i32]), 1);
    for (old, new) in [(241, ENCHANT), (254, FLAME), (255, ICE)] {
        assert_eq!(room.call_for(enemy, "IBRAND.CANCAST", &[enemy.ptr() as i32, old]), 1);
        assert_eq!(room.call_for(enemy, "IBRAND.CANCAST", &[enemy.ptr() as i32, new as i32]), 0);
        assert_eq!(room.call_for(enemy, "CLASSES.ISALLOWED", &[enemy.ptr() as i32, old]), 1);
        assert_eq!(room.call_for(enemy, "CLASSES.ISALLOWED", &[enemy.ptr() as i32, new as i32]), 0);
    }
}

#[test]
fn all_three_physical_brands_charge_normal_mana_and_tier_gold() {
    let mut room = TestRoom::new();
    let h = hero(&mut room, 25);
    room.mem[h.intelligence()] = 0;
    let ally = room.spawn("CPLAYER", [2., 0.], TEAM_GOOD, 0);
    room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2, ally.number());
    room.input.player_device_type[1] = PLAYER_DEVICE_JOYSTICK_1;
    room.equip(ally, 1, SWORD);
    for (orb, original, cost, gold) in [(ENCHANT, 241, 8, 110), (FLAME, 254, 12, 260), (ICE, 255, 16, 260)] {
        room.equip(h, 0, orb);
        room.equip(ally, 1, SWORD);
        reset_art(&mut room, h);
        room.mem[h.mana()] = 20;
        room.mem[h.mana_tapped()] = 0;
        room.mem.set(h.money(), 1000);
        room.script.enchant_cursor_character = h.number();
        room.script.enchant_cursor_target = ally.number();
        room.script.enchant_cursor_target_item = 243;
        room.script.enchant_cursor_itemindex = orb;
        room.call_enchantment_function();
        assert_eq!(room.mem.item(ally.weapon(1)), SWORD | (original & 3));
        assert_eq!(room.mem[h.mana()], 20 - cost);
        assert_eq!(room.mem[h.mana_tapped()], 0);
        assert_eq!(room.mem.get(h.money()), 1000 - gold);
        reset_art(&mut room, h);
        room.call_enchantment_function();
        assert_eq!(room.mem.item(ally.weapon(1)), SWORD | (original & 3), "no stacking");
        assert_eq!(room.mem[h.mana()], 20 - cost);
        assert_eq!(room.mem.get(h.money()), 1000 - gold, "no charge for duplicate");
        assert!(room.particles("PTWSIGIL").is_empty());
    }
    reset_art(&mut room, h);
    room.equip(h, 1, SWORD);
    room.equip(h, 0, ENCHANT);
    room.mem[h.intelligence()] = 0;
    room.mem[h.mana_max()] = 8;
    room.mem[h.mana()] = 8;
    room.mem[h.mana_tapped()] = 0;
    room.mem.set(h.money(), 109);
    room.script.enchant_cursor_target = h.number();
    room.script.enchant_cursor_itemindex = ENCHANT;
    room.call_enchantment_function();
    assert_eq!(room.mem.item(h.weapon(1)), SWORD);
    assert_eq!(room.mem[h.mana()], 8);
    assert_eq!(room.mem.get(h.money()), 109);
    assert_eq!(room.mem[h.mana_tapped()], 0);
    room.mem.set(h.money(), 110);
    reset_art(&mut room, h);
    room.call_enchantment_function();
    assert_eq!(room.mem.item(h.weapon(1)), SWORD | 1);
    assert_eq!(room.mem[h.mana()], 0);
    assert_eq!(room.mem.get(h.money()), 0);
    assert_eq!(room.mem[h.mana_tapped()], 0);
}

#[test]
fn mystic_five_techniques_respect_target_cost_and_combo() {
    let mut room = TestRoom::new();
    let h = hero(&mut room, 40);
    let front = foe(&mut room, [0., 2.9], TEAM_MONSTER);
    let rear = foe(&mut room, [0., -2.9], TEAM_MONSTER);
    let friend = foe(&mut room, [2.9, 0.], TEAM_GOOD);
    let pet = foe(&mut room, [-2.9, 0.], TEAM_MONSTER);
    room.mem.set(pet.owner(), h.number());
    assert_eq!(cast_rune(&mut room, h, 1), 1);
    assert_eq!(room.mem[front.hits()], 94);
    assert_eq!(room.mem[rear.hits()], 100);
    assert_eq!(room.mem[h.mana()], 19);
    reset_art(&mut room, h);
    room.mem.set(front.position(), [0., 2.9, 0.]);
    room.mem.set(front.velocity(), [0.; 3]);
    room.mem.set(front.goto(), [0., 2.9]);
    assert_eq!(cast_rune(&mut room, h, 2), 1);
    assert_eq!(room.mem[front.hits()], 88);
    assert_eq!(room.mem[rear.hits()], 94);
    assert_eq!(room.mem[friend.hits()], 100);
    assert_eq!(room.mem[pet.hits()], 100);
    assert_eq!(room.mem[h.mana()], 17);
    reset_art(&mut room, h);
    assert_eq!(room.call_for(h, "IRUNES.CAST", &[h.ptr() as i32, 5]), 0);
    assert_eq!(room.mem[h.mana()], 17);
    reset_art(&mut room, h);
    assert_eq!(cast_rune(&mut room, h, 3), 1);
    assert_eq!(room.mem[h.mana()], 15);
    assert!(room.mystic_get(h.number() as i32, 2) > 0);
    let before = room.mem[h.hits()];
    for kind in 0..7 {
        room.mem[h.defense(kind)] = 0;
    }
    room.damage_character_by(front.number() as i32, h.number() as i32, 6 << 8);
    assert_eq!(room.mem[h.hits()], before - 2);
    assert!(room.mystic_chilled(front.number()));
    assert_eq!(room.mystic_get(h.number() as i32, 2), 0);
    assert_eq!(room.mem[friend.hits()], 100);
}

#[test]
fn mystic_arcane_step_is_short_and_cannot_cross_a_wall() {
    let mut room = TestRoom::new();
    // A genuine native heightmap corridor, with a wall inserted and removed.
    room.set_floor(0., |x, y| x.abs() < 5. && (-2. ..12.).contains(&y));
    let h = hero(&mut room, 30);
    let f = foe(&mut room, [0., 6.2], TEAM_MONSTER);
    let reset = |r: &mut TestRoom| {
        reset_art(r, h);
        r.mem[h.mana()] = 20;
        r.mem.set(h.position(), [0.; 3]);
        r.mem.set(h.velocity(), [0.; 3]);
        r.mem.set(h.goto(), [0.; 2]);
        r.mem.set(h.spin(), 16384);
        r.character_bone_frame_all();
    };
    assert_eq!(room.call_for(h, "IRUNES.STEPLIMIT", &[h.ptr() as i32]), 12);
    room.set_floor(7., |x, y| x.abs() < 2. && (1.5..2.1).contains(&y));
    assert_eq!(room.call_for(h, "IRUNES.CAST", &[h.ptr() as i32, 4]), 0);
    assert_eq!(room.place(h), [0., 0.]);
    assert_eq!(room.mem[h.mana()], 20);
    room.set_floor(0., |x, y| x.abs() < 2. && (1.5..2.1).contains(&y));
    assert_eq!(room.call_for(h, "IRUNES.STEPLIMIT", &[h.ptr() as i32]), 12);
    assert_eq!(cast_rune(&mut room, h, 4), 1);
    assert!((room.place(h)[1] - 3.).abs() < 0.02);
    assert_eq!(room.mem[h.mana()], 17);
    assert_eq!(room.mem[f.hits()], 93);

    // A closer Porc must shorten the step rather than overlap its large body.
    reset(&mut room);
    room.mem.set(f.position(), [0., 5.9, 0.]);
    room.mem.set(f.goto(), [0., 5.9]);
    room.mem.set(f.velocity(), [0.; 3]);
    room.mem[f.action()] = ACTION_STAND;
    room.mem[f.default_action()] = ACTION_STAND;
    room.mem.set(f.ai_timer(), 500);
    room.mem[f.hits()] = 100;
    assert_eq!(room.call_for(h, "IRUNES.STEPLIMIT", &[h.ptr() as i32]), 11);
    assert_eq!(cast_rune(&mut room, h, 4), 1);
    let traveled = room.place(h)[1];
    assert!(
        (traveled - 2.75).abs() < 0.02,
        "Porc actual travel {traveled}, steps {}, target {:?}",
        room.mystic_get(h.number() as i32, 8),
        room.place(f)
    );
    assert!(5.9 - traveled >= room.mem.get(h.box_size()) + room.mem.get(f.box_size()) + 0.09);
    assert_eq!(room.mem[f.hits()], 93);
    assert_eq!(room.mem[h.mana()], 17);

    // Less than one foot of corridor gives no motion, hit or cost.
    reset(&mut room);
    room.set_floor(7., |x, y| x.abs() < 2. && (0.9..1.4).contains(&y));
    assert!(room.call_for(h, "IRUNES.STEPLIMIT", &[h.ptr() as i32]) < 4);
    assert_eq!(room.call_for(h, "IRUNES.CAST", &[h.ptr() as i32, 4]), 0);
    assert_eq!(room.place(h), [0.; 2]);
    assert_eq!(room.mem[h.mana()], 20);
    room.set_floor(0., |x, y| x.abs() < 2. && (0.9..1.4).contains(&y));

    // A clear corridor permits an untargeted dash without hitting an ally.
    room.mem[f.team()] = TEAM_GOOD;
    room.mem.set(f.position(), [0., 6.2, 0.]);
    let ally_hp = room.mem[f.hits()];
    assert_eq!(cast_rune(&mut room, h, 4), 1);
    assert!((room.place(h)[1] - 3.).abs() < 0.02);
    assert_eq!(room.mem[h.mana()], 17);
    assert_eq!(room.mem[f.hits()], ally_hp);
    reset(&mut room);

    // A real second local player obstructs the path and cannot take damage.
    room.mem[f.team()] = TEAM_MONSTER;
    let ally = room.spawn("CPLAYER", [0., 2.], TEAM_GOOD, 0);
    room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2, ally.number());
    room.input.player_device_type[1] = PLAYER_DEVICE_JOYSTICK_1;
    let alive = room.mem[ally.hits()];
    assert_eq!(room.call_for(h, "IRUNES.CAST", &[h.ptr() as i32, 4]), 0);
    assert_eq!(room.place(h), [0.; 2]);
    assert_eq!(room.mem[h.mana()], 20);
    assert_eq!(room.mem[ally.hits()], alive);
    room.mem.set(ally.position(), [8., 8., 0.]);
    room.mem.set(f.position(), [8., -8., 0.]);

    // The actual siege champion's native model has a larger footprint. Aim at
    // the outer body, stop clear of it, and perform one real strike.
    let boss = room.spawn("CDWBRUTE", [0., 7.], TEAM_MONSTER, 0);
    room.mem.set(boss.owner(), MAX_CHARACTER);
    room.mem[boss.hits()] = 100;
    room.mem[boss.hits_max()] = 100;
    for kind in 0..7 {
        room.mem[boss.defense(kind)] = 0;
    }
    let radius = room.mem.get(boss.box_size());
    assert!(radius > 2.0);
    let distance = 3. + radius + 0.5;
    room.mem.set(boss.position(), [0., distance, 0.]);
    // The real Brute starts with a 157-frame entrance march. This stationary
    // collision fixture retains its real 2.8ft footprint and damage script,
    // but uses the normal stand pose and no pending entrance/AI timer.
    room.mem.set(boss.goto(), [0., distance]);
    room.mem.set(boss.velocity(), [0.; 3]);
    room.mem[boss.action()] = ACTION_STAND;
    room.mem[boss.default_action()] = ACTION_STAND;
    let stand = room.model_slot_get_ptr(boss.base_model().ptr());
    let stand_frame = room.mem.u16(stand + 6 + 2 * ACTION_STAND as u32);
    room.mem.set(boss.frame(), stand_frame);
    room.mem[boss.ai_state()] = 0;
    room.mem.set(boss.ai_timer(), 500);
    room.mem.set(boss.refresh_timer(), 500);
    room.mem.set(boss.event_timer(), 0);
    room.mem.set(boss.second_event_timer(), 0);
    room.mem.set(boss.third_event_timer(), 0);
    let steps = room.call_for(h, "IRUNES.STEPLIMIT", &[h.ptr() as i32]);
    assert!((4..12).contains(&steps));
    assert_eq!(cast_rune(&mut room, h, 4), 1);
    let traveled = room.place(h)[1];
    assert!(
        (traveled - steps as f32 * 0.25).abs() < 0.02,
        "boss actual travel {traveled}, steps {}, target {:?}",
        room.mystic_get(h.number() as i32, 8),
        room.place(boss)
    );
    assert!(distance - traveled >= radius + room.mem.get(h.box_size()) + 0.09);
    assert_eq!(room.mem[boss.hits()], 93);
    assert_eq!(room.mem[h.mana()], 17);
    println!(
        "Step full 3ft, Porc short 2.75ft, boss short {traveled:.2}ft radius {radius:.2}; wall/ally/no-target free"
    );
}

#[test]
fn mystic_native_melee_regains_mana_once_per_three_strikes_and_enables_soul_rend() {
    let mut room = TestRoom::new();
    let h = hero(&mut room, 40);
    let f = foe(&mut room, [0., 2.4], TEAM_MONSTER);
    room.mem[h.mana()] = 1;
    room.mem[h.strength()] = 10;
    room.mem[h.dexterity()] = 10;
    room.input.player_device_controls_active[0] = 1;
    // Native CPORC and hero hulls total 2.85ft. Use their real combined
    // radius plus a small approach margin, not overlapping bodies (2.4ft).
    // R25 A/B proves overlapping bodies stun either animation rig before
    // its first native attack event, so do not suppress contact in gameplay.
    let distance: f32 = room.mem.get(h.box_size()) + room.mem.get(f.box_size()) + 0.15;
    assert!(distance > 2.4 && distance <= 3.2);
    for strike in 0..3 {
        // Keep the training foe in the actual short sword range after stagger.
        room.mem.set(h.position(), [0., 0., 0.]);
        room.mem.set(h.spin(), 16384);
        room.mem.set(h.velocity(), [0.; 3]);
        room.mem.set(h.goto(), [0., 0.]);
        room.mem[h.action()] = ACTION_STAND;
        room.mem[h.default_action()] = ACTION_STAND;
        room.mem.set(h.frame(), 1);
        room.mem.set(h.reload_right_timer(), 0);
        room.mem.set(f.position(), [0., distance, 0.]);
        room.mem.set(f.velocity(), [0.; 3]);
        room.mem.set(f.goto(), [0., distance]);
        room.mem.set(f.ai_timer(), 500);
        room.character_bone_frame_all();
        let before = room.mem[f.hits()];
        room.hold_button(h, 1);
        room.run(2);
        room.let_go_of(h, 1);
        let hit = (0..90).any(|_| {
            room.run(1);
            room.mem[f.hits()] < before
        });
        assert!(hit, "strike {strike} missed");
        room.run(45);
        assert_eq!(room.mystic_get(h.number() as i32, 1), strike + 1);
        assert_eq!(room.mem[h.mana()], if strike == 2 { 2 } else { 1 });
    }
    room.mem[h.mana()] = 8;
    room.mem[h.dexterity()] = 40; // Soul Rend now requires DEX, not INT.
    reset_art(&mut room, h);
    // A struck foe may stagger away; use the real current height and put it back
    // within the Soul Rend radius so the test measures the attack, not pursuit.
    let [x, y, z] = room.mem.get(h.position());
    room.mem.set(f.position(), [x, y + distance, z]);
    room.mem.set(f.velocity(), [0.; 3]);
    assert_eq!(room.call_for(h, "IRUNES.PROBLEMWITH", &[h.ptr() as i32, 5]), 0);
    let before = room.mem[f.hits()];
    let back = foe(&mut room,[x,y-distance],TEAM_MONSTER);
    room.mem.set(back.position(),[x,y-distance,z]);
    assert_eq!(cast_rune(&mut room, h, 5), 1);
    assert_eq!(room.mem[f.hits()], before - 9);
    assert_eq!(room.mem[back.hits()],91,"Soul Rend's visible radial burst reaches the rear");
    assert_eq!(room.mystic_get(h.number() as i32, 1), 0);
    assert_eq!(room.mem[h.mana()], 4);
}

#[test]
fn mystic_wheel_tap_hold_cancel_and_locked_selection() {
    let mut room = TestRoom::new();
    let h = hero(&mut room, 10);
    let f = foe(&mut room, [0., 3.], TEAM_MONSTER);
    room.input.player_device_controls_active[0] = 1;
    room.push(3);
    room.play(20);
    assert_eq!(room.wheel_get(h.number() as i32, 0), 5);
    room.wheel_set(h.number() as i32, 1, 5);
    room.let_go(3);
    room.play(2);
    assert_eq!(room.mem[h.chosen()], 0);
    assert_eq!(room.mem[h.mana()], 20);
    room.mem[h.dexterity()] = 40;
    room.mem[h.intelligence()] = 40;
    room.push(3);
    room.play(20);
    room.wheel_set(h.number() as i32, 1, 2);
    room.let_go(3);
    room.play(2);
    assert_eq!(room.mem[h.chosen()], 2);
    assert_eq!(room.mem[h.mana()], 20);
    room.push(3);
    room.play(20);
    room.wheel_set(h.number() as i32, 1, 0);
    room.let_go(3);
    room.play(2);
    assert_eq!(room.mem[h.chosen()], 2);
    assert_eq!(room.mem[h.mana()], 20);
    room.push(3);
    room.play(2);
    room.let_go(3);
    room.play(2);
    assert_eq!(room.mem[h.mana()], 20);
    room.run(24);
    assert_eq!(room.mem[h.mana()], 18);
    assert!(room.mem[f.hits()] < 100);
}

#[test]
fn mystic_guaranteed_shelves_restore_the_original_stock() {
    use crate::world::map::MAP_ROOM_SRF;
    let mut room = TestRoom::new();
    room.call("MAPGEN.SETUP", &[]);
    let h = hero(&mut room, 25);
    let file = room.file("WSTATUS", SDF_FILE_IS_RUN);
    let ptr = room.obj_spawn(WINDOW, 0., 0., 0., file, 65535);
    let w = Window::from_ptr(ptr).unwrap();
    room.mem.set(w.binding(), h.number());
    for (town, kind, orb) in [("TOWN000", 3, ENCHANT), ("ELFTWN0", 3, FLAME), ("CAVESTN0", 7, ICE)] {
        let srf = room.file(town, SDF_FILE_IS_SRF);
        let n = (0..room.map.num_map_room as i32).find(|&n| room.map_get(n, MAP_ROOM_SRF) == Some(srf as i32)).unwrap();
        room.call("MAPGEN.SETCURRENTROOM", &[n]);
        room.mem.set(w.stat(5), 0);
        room.call_as(ptr, "PSHOP.SETUPSHOPINVENTORY", &[ptr as i32, kind]);
        let before: Vec<_> = (0..6).map(|i| room.mem.item(w.shop_item(i))).collect();
        assert!(before.iter().all(|&i| i != 0));
        assert_eq!(room.call("PSHOP.MYSTICSHELFAVAILABLE", &[kind]), 1);
        assert_eq!(room.call_as(ptr, "PSHOP.MYSTICSHELF", &[ptr as i32]), 1);
        assert_eq!(room.mem.item(w.shop_item(0)), orb);
        room.mem.set_item(h.item(5), 0);
        room.mem.set(h.money(), 1000);
        room.call_as(ptr, "WSTATUS.ICONSWAP", &[140, 229]);
        assert_eq!(room.mem.item(h.item(5)), orb);
        assert_eq!(room.mem.get(h.money()), if orb == ENCHANT { 900 } else { 500 });
        assert_eq!(room.call_as(ptr, "PSHOP.MYSTICSHELF", &[ptr as i32]), 1);
        let after: Vec<_> = (0..6).map(|i| room.mem.item(w.shop_item(i))).collect();
        assert_eq!(after, before);
    }
}

#[test]
fn mystic_party_wheels_are_independent_for_1_2_4_local_players() {
    for count in [1usize, 2, 4] {
        let mut room = TestRoom::new();
        let heroes: Vec<_> = (0..count).map(|p| room.spawn_player([p as f32 * 9., 0.], MYSTIC)).collect();
        for (p, h) in heroes.iter().enumerate() {
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2 * p as u32, h.number());
            room.input.player_device_type[p] =
                if p == 0 { PLAYER_DEVICE_KEYBOARD } else { PLAYER_DEVICE_JOYSTICK_1 + p as u8 - 1 };
            room.input.player_device_controls_active[p] = 1;
            room.mem[h.dexterity()] = 40;
    room.mem[h.intelligence()] = 40;
            room.mem[h.mana_max()] = 20;
            room.mem[h.mana()] = 20;
            room.input.player_device_button_pressed[p][3] = true;
        }
        for _ in 0..20 {
            room.character_local_player_control();
            room.run(1);
        }
        for (p, h) in heroes.iter().enumerate() {
            assert_eq!(room.wheel_get(h.number() as i32, 0), 5);
            let angle = p as f32 * 2.0 * PI / 5.0;
            room.input.player_device_xy[p] = [angle.sin(), -angle.cos()];
            assert!(room.wheel_update(p, *h));
            assert_eq!(room.wheel_get(h.number() as i32, 1), p as i32 + 1);
            room.input.player_device_button_unpressed[p][3] = true;
        }
        for _ in 0..2 {
            room.character_local_player_control();
            room.run(1);
        }
        for (p, h) in heroes.iter().enumerate() {
            assert_eq!(room.mem[h.chosen()], p as u8 + 1);
            assert_eq!(room.mem[h.mana()], 20);
            assert_eq!(room.wheel_get(h.number() as i32, 0), 0);
        }
    }
}

#[test]
fn mystic_non_weapon_damage_never_builds_combo_or_mana() {
    let mut room = TestRoom::new();
    let h = hero(&mut room, 40);
    let f = foe(&mut room, [0., 3.], TEAM_MONSTER);
    let ally = foe(&mut room, [3., 0.], TEAM_GOOD);
    let pet = foe(&mut room, [-3., 0.], TEAM_MONSTER);
    room.mem.set(pet.owner(), h.number());
    room.mem[h.mana()] = 4;
    for victim in [f, ally, pet, h] {
        for _ in 0..3 {
            room.damage_character_by(h.number() as i32, victim.number() as i32, 1 << 8);
            room.engine.main_game_frame += 30;
        }
    }
    assert_eq!(room.mystic_get(h.number() as i32, 1), 0);
    assert_eq!(room.mem[h.mana()], 4);
}

#[test]
fn mystic_selection_and_orbs_survive_save_without_new_payload() {
    let mut room = TestRoom::new();
    room.call("MAPGEN.SETUP", &[]);
    room.call("MAPGEN.SETCURRENTROOM", &[0]);
    let h = hero(&mut room, 40);
    room.mem[h.chosen()] = 4;
    room.mem.set_item(h.item(5), FLAME);
    room.mem.set_item(h.item(6), ICE);
    room.mystic_set(h.number() as i32, 2, 120);
    room.save_game(989);
    room.mem[h.chosen()] = 1;
    room.mem.set_item(h.weapon(3), 0);
    room.mem.set_item(h.item(5), 0);
    room.load_game(989);
    let h = Character::nth(room.mem.u16(LOCAL_PLAYER_CHARACTER) as u32);
    assert_eq!(room.mem[h.chosen()], 4);
    assert_eq!(room.mem.item(h.weapon(3)), ARTS);
    assert_eq!(room.mem.item(h.item(5)), FLAME);
    assert_eq!(room.mem.item(h.item(6)), ICE);
    assert_eq!(room.mystic_get(h.number() as i32, 2), 0);
}

#[test]
fn mystic_wheel_actual_dpad_and_mouse_selection() {
    let mut room = TestRoom::new();
    let h = hero(&mut room, 40);
    let n = h.number() as i32;
    room.input.player_device_type[0] = PLAYER_DEVICE_JOYSTICK_1;
    room.input.player_device_controls_active[0] = 1;
    room.push(3);
    room.play(20);
    room.input.player_device_xy[0] = [0., -1.];
    assert!(room.wheel_update(0, h));
    assert_eq!(room.wheel_get(n, 1), 1);
    room.input.player_device_xy[0] = [0., 0.];
    room.input.joystick_button_down[0][23] = true;
    assert!(room.wheel_update(0, h));
    assert_eq!(room.wheel_get(n, 1), 2);
    room.input.joystick_button_down[0][23] = false;
    room.let_go(3);
    room.play(2);
    assert_eq!(room.mem[h.chosen()], 2);
    assert_eq!(room.mem[h.mana()], 20);
    room.input.player_device_type[0] = PLAYER_DEVICE_KEYBOARD;
    room.display.virtual_x = 200.;
    room.display.virtual_y = 120.;
    room.push(3);
    room.play(20);
    let x = room.wheel_get(n, 2) as f32 / 1000.;
    let y = room.wheel_get(n, 3) as f32 / 1000.;
    let unit = 6. + room.wheel_get(n, 4) as f32 / 600.;
    room.input.mouse_x = x;
    room.input.mouse_y = y;
    room.wheel_update(0, h);
    let angle = 2. * PI / 5. * 2.;
    room.input.mouse_x = x + angle.sin() * 7.1 * unit;
    room.input.mouse_y = y - angle.cos() * 7.1 * unit;
    assert!(room.wheel_update(0, h));
    assert_eq!(room.wheel_get(n, 1), 3);
    room.let_go(3);
    room.play(2);
    assert_eq!(room.mem[h.chosen()], 3);
    assert_eq!(room.mem[h.mana()], 20);
}

#[test]
#[ignore = "explicit native offscreen Mystic art and wheel inspection"]
fn mystic_native_capture() {
    use crate::graphics::camera::Camera;
    use std::path::Path;
    let mut room = TestRoom::new();
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("mystic-native-r3-clear");
    std::fs::create_dir_all(&out).unwrap();
    let inp = out.join("inputs.txt");
    std::fs::write(&inp, "seed 5\n999 end\n").unwrap();
    crate::playtest::start(inp.to_str().unwrap(), out.join("frames.txt").to_str().unwrap()).unwrap();
    room.engine.play_game_active = true;
    assert!(room.display_setup((1440, 900), false));
    room.display_load_all_textures();
    crate::playtest::stop_recording_for_benchmark();
    // The actual original Castle courtyard is a native textured environment.
    // Its geometry and collision remain untouched; only the cast actors are staged.
    let town = room.file("TOWN000", SDF_FILE_IS_SRF);
    let walls = room.file("WALLSET0", SDF_FILE_IS_DDD);
    room.map_enter_room(town, walls, -1);
    room.obj_setup();
    room.call("MAPGEN.SETUP", &[]);
    room.call("MAPGEN.SETCURRENTROOM", &[0]);
    let mut candidates: Vec<_> =
        (-16..=16).flat_map(|i| (-16..=16).map(move |j| (i * i + j * j, i as f32 * 2., j as f32 * 2.))).collect();
    candidates.sort_by_key(|p| p.0);
    let [cx, cy, cz] = candidates
        .iter()
        .find_map(|&(_, x, y)| {
            let z = room.room_heightmap_height(room.common.roombuffer, x, y);
            if !(-30. ..12.).contains(&z) {
                return None;
            }
            let open = (-4..=4).all(|i| {
                (-4..=4).all(|j| {
                    let floor =
                        room.room_heightmap_height(room.common.roombuffer, x + i as f32 * 2., y + j as f32 * 2.);
                    (floor - z).abs() < 0.35
                })
            });
            open.then_some([x, y, z])
        })
        .expect("flat legal open Castle courtyard for native capture");
    println!("Native Castle anchor [{cx:.2},{cy:.2},{cz:.2}]");
    let locate = |r: &mut TestRoom, c: Character, x: f32, y: f32| {
        r.mem.set(c.position(), [cx + x, cy + y, cz]);
        r.mem.set(c.floor_z(), cz);
        r.mem.set(c.goto(), [cx + x, cy + y]);
        r.mem.set(c.velocity(), [0.; 3]);
        r.mem.set(c.ai_timer(), 3000);
        let flags = r.mem.get(c.flags()) | CHAR_ON_GROUND;
        r.mem.set(c.flags(), flags);
    };
    let h = hero(&mut room, 10);
    let n = h.number() as i32;
    locate(&mut room, h, 0., 0.);
    room.mem.set(h.spin(), 16384);
    room.mem.set_str(h.name().ptr(), "Mystic");
    room.input.player_device_type[0] = PLAYER_DEVICE_JOYSTICK_1;
    room.input.player_device_controls_active[0] = 1;
    room.input.player_device_button[0][..5].copy_from_slice(&[3, 2, 1, 4, 6]);
    let file = room.file("WSTATUS", SDF_FILE_IS_RUN);
    let width = room.system_get(crate::script::system::SYS_SCREENPARAMS, 0, 2) as f32;
    let status = Window::from_ptr(room.obj_spawn(WINDOW, width * 0.5, 0., 0., file, 65535)).unwrap();
    let pic = |r: &mut TestRoom, name: &str, offset: [f32; 2]| {
        r.character_bone_frame_all();
        gl::skip(false);
        display_zbuffer_write_on();
        r.display_clear_buffers();
        r.display_look_from(&Camera {
            turn: [59000, 4300],
            turn_add: [0; 2],
            distance: 16.,
            wanted_distance: 16.,
            target: [cx + offset[0], cy + offset[1], cz + 2.5],
        });
        display_texture_off();
        display_blend_off();
        display_shade_off();
        display_zbuffer_on();
        display_cull_on();
        r.draw_world();
        r.gl_load_matrix(WINDOW_CAMERA_MATRIX);
        display_zbuffer_off();
        display_texture_on();
        display_blend_trans();
        display_cull_on();
        r.windows_update();
        crate::playtest::drawing::save_picture(out.join(name).to_str().unwrap()).unwrap();
    };
    room.run(12);
    pic(&mut room, "00-warmup.bmp", [0., 0.]);
    room.push(3);
    room.play(20);
    assert_eq!(room.wheel_get(n, 0), 5);
    room.input.player_device_xy[0] = [0., -1.];
    room.wheel_update(0, h);
    pic(&mut room, "01-tier-I-wheel.bmp", [0., 0.]);
    room.input.player_device_xy[0] = [-0.95, -0.31];
    room.wheel_update(0, h);
    assert_eq!(room.wheel_get(n, 1), 5);
    pic(&mut room, "02-locked-tier-V.bmp", [0., 0.]);
    room.input.player_device_xy[0] = [0., 0.];
    room.wheel_update(0, h);
    room.let_go(3);
    room.play(2);
    room.mem[h.dexterity()] = 40;
    room.mem[h.intelligence()] = 40;
    room.push(3);
    room.play(20);
    room.input.player_device_xy[0] = [0.95, -0.31];
    room.wheel_update(0, h);
    assert_eq!(room.wheel_get(n, 1), 2);
    pic(&mut room, "03-tier-II-selected.bmp", [0., 0.]);
    room.let_go(3);
    room.play(2);
    assert_eq!(room.mem[h.chosen()], 2);
    room.input.player_device_xy[0] = [0., 0.];
    // Smaller native rats keep the Mystic's physical sword trajectory visible.
    // The Porc is used only for the actual hostile sword attack and riposte.
    let rat = |r: &mut TestRoom, xy: [f32; 2]| {
        let f = r.spawn("CRAT", xy, TEAM_MONSTER, 0);
        r.mem[f.hits()] = 100;
        r.mem[f.hits_max()] = 100;
        r.mem.set(f.ai_timer(), 3000);
        r.mem.set(f.owner(), MAX_CHARACTER);
        for kind in 0..7 {
            r.mem[f.defense(kind)] = 0;
        }
        f
    };
    let f = rat(&mut room, [cx, cy + 3.3]);
    let rear = rat(&mut room, [cx + 3.3, cy]);
    locate(&mut room, f, 0., 3.3);
    locate(&mut room, rear, 3.3, 0.);
    room.mem[h.mana()] = 20;
    room.push(3);
    room.play(2);
    room.let_go(3);
    room.play(2);
    assert_eq!(room.mem[f.hits()], 100);
    for frame in 0..13 {
        pic(&mut room, &format!("04-flame-{frame}.bmp"), [0., 0.]);
        room.run(3);
    }
    assert!(room.mem[f.hits()] < 100 && room.mem[rear.hits()] < 100);
    locate(&mut room, f, 8., 8.);
    locate(&mut room, rear, -8., -8.);
    locate(&mut room, h, 0., 0.);
    room.run(80);
    reset_art(&mut room, h);
    assert_eq!(room.call_for(h, "IRUNES.CAST", &[h.ptr() as i32, 3]), 1);
    for frame in 0..9 {
        pic(&mut room, &format!("05-guard-{frame}.bmp"), [0., 0.]);
        room.run(3);
    }
    let rip = foe(&mut room, [cx, cy + 2.4], TEAM_MONSTER);
    locate(&mut room, rip, 0., 2.4);
    room.mem[rip.hits()] = 100;
    room.mem[h.hits_max()] = 20;
    room.mem[h.hits()] = 20;
    room.mem.set(rip.ai_timer(), 500);
    for kind in 0..7 {
        room.mem[h.defense(kind)] = 0;
    }
    // Real hostile native weapon attack into the Frost Guard, never direct damage.
    room.equip(rip, 1, SWORD);
    room.mem[rip.strength()] = 10;
    room.mem[rip.dexterity()] = 10;
    room.mem.set(rip.spin(), 49152);
    room.mem[rip.action()] = ACTION_STAND;
    room.mem[rip.default_action()] = ACTION_STAND;
    room.mem.set(rip.reload_right_timer(), 0);
    room.character_bone_frame_all();
    room.hold_button(rip, 1);
    room.run(2);
    room.let_go_of(rip, 1);
    assert!(
        (0..40).any(|_| {
            room.run(1);
            room.mystic_get(n, 6) > 0
        }),
        "actual hostile blade must trigger Frost Guard"
    );
    assert!(room.mem[h.hits()] < 20 && room.mem[h.hits()] >= 16);
    assert!(room.mystic_get(n, 6) > 0);
    assert!((0..65).any(|_| {
        room.run(1);
        room.mem[h.action()] == ACTION_STAND
    }));
    locate(&mut room, h, 0., 0.);
    locate(&mut room, rip, 0., 2.4);
    room.mem.set(h.spin(), 16384);
    room.mem.set(h.reload_right_timer(), 0);
    room.character_bone_frame_all();
    room.hold_button(h, 1);
    room.run(2);
    room.let_go_of(h, 1);
    assert_eq!(room.mem[h.action()], 61);
    for frame in 0..8 {
        pic(&mut room, &format!("05-riposte-{frame}.bmp"), [0., 0.]);
        room.run(3);
    }
    assert!(room.mem[rip.hits()] < 100);
    assert_eq!(room.mystic_get(n, 6), 0);
    locate(&mut room, rip, -12., -12.);
    locate(&mut room, f, 8., 8.);
    locate(&mut room, rear, -8., -8.);
    room.run(80);
    locate(&mut room, f, 0., 3.3);
    locate(&mut room, h, 0., 0.);
    room.mem.set(h.spin(), 16384);
    room.character_bone_frame_all();
    reset_art(&mut room, h);
    let hp_before = room.mem[f.hits()];
    assert_eq!(room.call_for(h, "IRUNES.CAST", &[h.ptr() as i32, 1]), 1);
    for frame in 0..10 {
        pic(&mut room, &format!("06-slash-{frame}.bmp"), [0., 0.]);
        room.run(3);
    }
    assert!(room.mem[f.hits()] < hp_before, "captured art must land its native hit");
    locate(&mut room, f, 8., 8.);
    room.run(80);
    locate(&mut room, h, 0., 0.);
    locate(&mut room, f, 0., 5.5);
    room.mem.set(h.spin(), 16384);
    room.character_bone_frame_all();
    reset_art(&mut room, h);
    assert_eq!(room.call_for(h, "IRUNES.STEPLIMIT", &[h.ptr() as i32]), 12);
    pic(&mut room, "07-step-before.bmp", [0., 2.7]);
    let hp_before = room.mem[f.hits()];
    assert_eq!(room.call_for(h, "IRUNES.CAST", &[h.ptr() as i32, 4]), 1);
    for frame in 0..8 {
        pic(&mut room, &format!("07-step-{frame}.bmp"), [0., 2.7]);
        room.run(3);
    }
    assert!(room.mem[f.hits()] < hp_before, "captured art must land its native hit");
    room.mystic.forget(h.number());
    room.mem[h.mana()] = 12;
    room.mem[h.strength()] = 10;
    room.mem[h.dexterity()] = 10;
    for strike in 0..3 {
        locate(&mut room, h, 0., 0.);
        locate(&mut room, f, 0., 2.2);
        room.mem.set(h.spin(), 16384);
        room.mem.set(h.reload_right_timer(), 0);
        room.mem[f.hits()] = 100;
        room.mem.set(f.ai_timer(), 500);
        reset_art(&mut room, h);
        room.character_bone_frame_all();
        room.hold_button(h, 1);
        room.run(2);
        room.let_go_of(h, 1);
        assert!((0..90).any(|_| {
            room.run(1);
            room.mem[f.hits()] < 100
        }));
        room.run(45);
        assert_eq!(room.mystic_get(n, 1), strike + 1);
    }
    locate(&mut room, f, 8., 8.);
    room.run(60);
    locate(&mut room, h, 0., 0.);
    locate(&mut room, f, 0., 3.3);
    locate(&mut room, rear, 3.3, 0.);
    reset_art(&mut room, h);
    let hp_before = room.mem[f.hits()];
    assert_eq!(room.call_for(h, "IRUNES.CAST", &[h.ptr() as i32, 5]), 1);
    for frame in 0..13 {
        pic(&mut room, &format!("08-soul-{frame}.bmp"), [0., 0.]);
        room.run(3);
    }
    assert!(room.mem[f.hits()] < hp_before, "captured art must land its native hit");
    locate(&mut room, f, 8., 8.);
    locate(&mut room, rear, -8., -8.);
    reset_art(&mut room, h);
    room.mem.set_item(h.item(5), FLAME);
    room.mem.set_item(h.item(6), ICE);
    room.call_as(status.ptr(), "WSTATUS.OPENPANELS", &[status.ptr() as i32, h.ptr() as i32]);
    for (slot, name) in
        [(226, "09-enchant-inventory.bmp"), (229, "10-flame-inventory.bmp"), (230, "11-ice-inventory.bmp")]
    {
        room.call_as(status.ptr(), "WBAG.PICK", &[slot]);
        pic(&mut room, name, [0., 0.]);
        room.call_as(status.ptr(), "WBAG.GOBACK", &[]);
    }
    room.call_as(status.ptr(), "PSHOP.SETUPSHOPINVENTORY", &[status.ptr() as i32, 3]);
    assert_eq!(room.call_as(status.ptr(), "PSHOP.MYSTICSHELF", &[status.ptr() as i32]), 1);
    room.call_as(status.ptr(), "WBAG.PICK", &[140]);
    pic(&mut room, "12-mystic-merchant.bmp", [0., 0.]);
}

#[test]
fn mystic_nonmystic_forced_legacy_or_new_orb_cannot_cast_or_equip() {
    let mut room = TestRoom::new();
    let h = hero(&mut room, 50);
    room.input.player_device_controls_active[0] = 1;
    room.mem[h.class()] = 0;
    let w = room.open_status(h);
    for orb in [241, 254, 255, ENCHANT, FLAME, ICE] {
        room.equip(h, 1, SWORD);
        room.equip(h, 0, orb);
        room.mem[h.mana()] = 20;
        room.mem[h.mana_tapped()] = 0;
        room.script.enchant_cursor_active = false;
        room.press(h, 0);
        room.run(2);
        room.release(h, 0);
        room.run(2);
        assert_eq!(room.mem.item(h.weapon(1)), SWORD);
        assert_eq!(room.mem[h.mana()], 20);
        assert!(!room.script.enchant_cursor_active);
        room.item.global_item_index = orb;
        assert_eq!(room.call_as(w.ptr(), "IBRAND.DIRECTUSAGE", &[]), 0);
        assert!(!room.script.enchant_cursor_active);
        room.script.enchant_cursor_character = h.number();
        room.script.enchant_cursor_target = h.number();
        room.script.enchant_cursor_target_item = 243;
        room.script.enchant_cursor_itemindex = orb;
        room.call_enchantment_function();
        assert_eq!(room.mem.item(h.weapon(1)), SWORD);
        assert_eq!(room.mem[h.mana()], 20);
        room.mem.set_item(h.weapon(0), 0);
        room.mem.set_item(h.item(0), orb);
        room.call_as(w.ptr(), "WBAG.PICK", &[224]);
        assert_eq!(room.call_as(w.ptr(), "WBAG.ISALLOWED", &[h.ptr() as i32, 2]), 0);
        assert_eq!(room.call_as(w.ptr(), "WBAG.USEITEM", &[224]), 0);
        assert!(!room.script.enchant_cursor_active);
        room.call_as(w.ptr(), "WSTATUS.ICONSWAP", &[224, 242]);
        assert_eq!(room.mem.item(h.weapon(0)), 0);
        assert_eq!(room.mem.item(h.item(0)), orb);
    }
}

#[test]
fn mystic_enchanted_melee_variants_and_spear_each_count_one_native_strike() {
    // Independent encounters per variant, with three genuine attached
    // weapon hits on fresh hostile targets. Fire (146) has lingering burn
    // particles, wounds and retaliation; they must not pollute the next
    // weapon's fixture or kill the low-level training hero.
    for item in [SWORD | 1, SWORD | 2, SWORD | 3, 272] {
        let mut room = TestRoom::new();
        let h = hero(&mut room, 40);
        room.mem[h.strength()] = 40;
        room.mem[h.dexterity()] = 20;
        room.input.player_device_controls_active[0] = 1;
        room.mystic.forget(h.number());
        room.mem[h.mana()] = 1;
        room.equip(h, 1, item);
        for strike in 0..3 {
            let f = foe(&mut room, [0., 4.0], TEAM_MONSTER);
            let safe_gap: f32 = room.mem.get(h.box_size()) + room.mem.get(f.box_size()) + 0.15;
            assert!(safe_gap > 2.4 && safe_gap <= 3.2);
            let distance = if item == 272 { 3.8_f32.max(safe_gap) } else { safe_gap };
            room.mem.set(h.position(), [0., 0., 0.]);
            room.mem.set(h.spin(), 16384);
            room.mem.set(h.velocity(), [0.; 3]);
            room.mem.set(h.goto(), [0., 0.]);
            room.mem[h.action()] = ACTION_STAND;
            room.mem[h.default_action()] = ACTION_STAND;
            room.mem.set(h.frame(), 1);
            room.mem.set(h.reload_right_timer(), 0);
            room.mem.set(f.position(), [0., distance, 0.]);
            room.mem.set(f.velocity(), [0.; 3]);
            room.mem.set(f.goto(), [0., distance]);
            room.mem.set(f.ai_timer(), 500);
            room.character_bone_frame_all();
            assert!(room.is_alive(h) && room.mem[h.hits()] > 0);
            assert_eq!(room.call_for(h, "IRUNES.HASBLADE", &[h.ptr() as i32]), i32::from(item != 272));
            assert_eq!(room.mystic_get(h.number() as i32, 1), strike, "rhythm before strike");
            let before_hp = room.mem[h.hits()];
            room.hold_button(h, 1);
            room.run(2);
            room.let_go_of(h, 1);
            let hit = room.mem[f.hits()] < 100 || (0..90).any(|_| {
                room.run(1);
                room.mem[f.hits()] < 100
            });
            let hero_pos: [f32; 3] = room.mem.get(h.position());
            let foe_pos: [f32; 3] = room.mem.get(f.position());
            assert!(hit, "item {item} strike {strike}: hero hp {before_hp}->{}, action {}, reload {}, target hp {}, hero {hero_pos:?}, foe {foe_pos:?}, rhythm {}",
                room.mem[h.hits()],room.mem[h.action()],room.mem.get(h.reload_right_timer()),room.mem[f.hits()],room.mystic_get(h.number() as i32,1));
            assert_eq!(room.mystic_get(h.number() as i32, 1), strike + 1, "actual attached hit, not elemental aftereffect");
            // The hit target is not destroyed/reused: isolate its subsequent
            // native burn/wound/aggro state outside the training distance.
            // Keep the regular 45-frame recovery and all actual hero state.
            let far = [18.0 + strike as f32 * 5.0, 18.0];
            room.mem.set(f.position(), [far[0],far[1],0.]);
            room.mem.set(f.velocity(), [0.;3]);
            room.mem.set(f.goto(), far);
            room.mem.set(f.ai_timer(), 60000);
            room.run(45);
            assert_eq!(room.mystic_get(h.number() as i32, 1), strike + 1, "item {item} strike {strike}");
            assert_eq!(room.mem[h.mana()], if strike == 2 { 2 } else { 1 });
        }
    }
}

#[test]
fn mystic_r3_runes_require_a_held_sword_and_cancel_before_impact() {
    let mut room = TestRoom::new();
    let h = hero(&mut room, 40);
    let f = foe(&mut room, [0., 3.3], TEAM_MONSTER);
    for item in [0, 136, 184, 224, 272] {
        room.equip(h, 1, item);
        room.equip(h, 0, 0);
        reset_art(&mut room, h);
        assert_eq!(room.call_for(h, "IRUNES.HASBLADE", &[h.ptr() as i32]), 0);
        assert_eq!(room.call_for(h, "IRUNES.CAST", &[h.ptr() as i32, 1]), 0);
        assert_eq!(room.mem[h.mana()], 20);
    }
    for item in [144, 145, 146, 147, 152, 160, 168, 176, 1688, 1848] {
        room.equip(h, 1, item);
        assert_eq!(room.call_for(h, "IRUNES.HASBLADE", &[h.ptr() as i32]), 1, "sword {item}");
    }
    room.equip(h, 1, 0);
    room.equip(h, 0, SWORD);
    assert_eq!(room.call_for(h, "IRUNES.CAST", &[h.ptr() as i32, 1]), 1);
    assert_eq!(room.mem[h.action()], 50);
    room.run(5);
    assert_eq!(room.mem[f.hits()], 100);
    assert_eq!(room.mem[h.mana()], 20);
    room.mem[h.action()] = ACTION_STUN_BEGIN as u8;
    room.run(35);
    assert_eq!(room.mem[f.hits()], 100);
    assert_eq!(room.mem[h.mana()], 20);
    assert_eq!(room.mystic_get(h.number() as i32, 4), 0);
    reset_art(&mut room, h);
    assert_eq!(cast_rune(&mut room, h, 1), 1);
    assert_eq!(room.mem[f.hits()], 94);
    assert_eq!(room.mem[h.mana()], 19);
    assert_eq!(room.mystic_get(h.number() as i32, 1), 0);
    room.run(40);
    assert_eq!(room.mem[f.hits()], 94, "one impact, no duplicate attack");
}

#[test]
fn mystic_r3_no_hit_when_blade_is_swapped_mid_windup() {
    let mut room = TestRoom::new();
    let h = hero(&mut room, 40);
    let f = foe(&mut room, [0., 3.3], TEAM_MONSTER);
    assert_eq!(room.call_for(h, "IRUNES.CAST", &[h.ptr() as i32, 1]), 1);
    room.run(5);
    room.equip(h, 1, 152);
    room.run(40);
    assert_eq!(room.mem[f.hits()], 100);
    assert_eq!(room.mem[h.mana()], 20);
}

#[test]
fn mystic_r3_frost_riposte_is_a_real_single_native_sword_strike() {
    let mut room = TestRoom::new();
    let h = hero(&mut room, 40);
    let f = foe(&mut room, [0., 3.3], TEAM_MONSTER);
    let n = h.number() as i32;
    // Frost Guard uses the approved sword attribute threshold, not INT.
    // Below DEX 20 the cast is rejected before any animation even begins.
    room.mem[h.dexterity()] = 19;
    assert_eq!(room.call_for(h,"IRUNES.ISKNOWN",&[h.ptr() as i32,3]),0);
    room.mem[h.dexterity()] = 20;
    assert_eq!(room.call_for(h,"IRUNES.ISKNOWN",&[h.ptr() as i32,3]),1);
    room.mem[h.strength()] = 10;
    room.mem[h.hits()] = 20;
    room.mem[h.hits_max()] = 20;
    for kind in 0..7 {
        room.mem[h.defense(kind)] = 0;
    }
    assert_eq!(cast_rune(&mut room, h, 3), 1);
    assert!(room.mystic_get(n, 2) > 0);
    room.damage_character_by(f.number() as i32, h.number() as i32, 6 << 8);
    assert_eq!(room.mem[h.hits()], 18);
    assert!(room.mystic_get(n, 6) > 0);
    // Live damage can flinch the hero; wait for ordinary recovery.
    assert!((0..65).any(|_| {
        room.run(1);
        room.mem[h.action()] == ACTION_STAND
    }));
    // Preserve the real Porc and normal shield/riposte mechanics. The old
    // 2.4ft fixture places these two native hulls inside each other
    // (Porc 2.0 + player 0.85), so approved body-contact damage restuns
    // the recovering hero before any sword button can execute.
    let radius = room.mem.get(h.box_size()) + room.mem.get(f.box_size());
    let distance = radius + 0.15;
    let hero_z = room.room_heightmap_height(room.common.roombuffer, 0., 0.);
    let foe_z = room.room_heightmap_height(room.common.roombuffer, 0., distance);
    room.mem.set(h.position(), [0., 0., hero_z]);
    room.mem.set(h.goto(), [0.; 2]);
    room.mem.set(h.velocity(), [0.; 3]);
    room.mem.set(h.spin(), 16384);
    room.mem.set(f.position(), [0., distance, foe_z]);
    room.mem.set(f.goto(), [0., distance]);
    room.mem.set(f.velocity(), [0.; 3]);
    room.character_bone_frame_all();
    assert!(room.mystic_get(n, 6) > 0, "counter token survives the native recovery");
    assert_eq!(room.mem[h.action()], ACTION_STAND);
    assert_eq!(room.mem[h.hits()], 18, "no second body hit during recovery");
    room.input.player_device_controls_active[0] = 1;
    room.hold_button(h, 1);
    room.run(2);
    room.let_go_of(h, 1);
    println!("Riposte input: native hull radius {radius}, gap {distance}, action {}, token {}, hero HP {}",
        room.mem[h.action()], room.mystic_get(n, 6), room.mem[h.hits()]);
    assert_eq!(room.mem[h.hits()], 18, "no artificial body collision in the sword windup");
    assert_eq!(room.mem[h.action()], 61);
    assert_eq!(room.mem[f.hits()], 100);
    room.run(4);
    assert_eq!(room.mem[f.hits()], 100);
    assert!((0..30).any(|_| {
        room.run(1);
        room.mem[f.hits()] < 100
    }));
    assert_eq!(room.mystic_get(n, 6), 0);
    assert_eq!(room.mystic_get(n, 1), 1);
    assert_eq!(room.mem[h.mana()], 18);
    let after_hit = room.mem[f.hits()];
    room.run(25);
    assert_eq!(room.mem[f.hits()], after_hit, "one native riposte, not a second impact");
}

#[test]
fn mystic_r3_simultaneous_real_buttons_keep_1_2_4_players_independent() {
    for count in [1usize, 2, 4] {
        let mut room = TestRoom::new();
        let heroes: Vec<_> = (0..count).map(|p| room.spawn_player([p as f32 * 10., 0.], MYSTIC)).collect();
        let foes: Vec<_> = (0..count).map(|p| foe(&mut room, [p as f32 * 10., 3.3], TEAM_MONSTER)).collect();
        for (p, h) in heroes.iter().enumerate() {
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + 2 * p as u32, h.number());
            room.input.player_device_type[p] =
                if p == 0 { PLAYER_DEVICE_KEYBOARD } else { PLAYER_DEVICE_JOYSTICK_1 + p as u8 - 1 };
            room.input.player_device_controls_active[p] = 1;
            room.mem[h.dexterity()] = 40;
    room.mem[h.intelligence()] = 40;
            room.mem[h.mana_max()] = 20;
            room.mem[h.mana()] = 20;
            room.mem[h.chosen()] = 1 + (p % 2) as u8;
            room.mem.set(h.spin(), 16384);
            if p % 2 == 1 {
                room.equip(*h, 0, SWORD);
                room.equip(*h, 1, 0);
            }
            room.input.player_device_button_pressed[p][3] = true;
        }
        room.character_bone_frame_all();
        for _ in 0..2 {
            room.character_local_player_control();
            room.run(1);
        }
        for p in 0..count {
            room.input.player_device_button_unpressed[p][3] = true;
        }
        for _ in 0..2 {
            room.character_local_player_control();
            room.run(1);
        }
        for (p, h) in heroes.iter().enumerate() {
            assert_eq!(room.mem[h.action()], if p % 2 == 0 { 51 } else { 52 });
            assert_eq!(room.mem[h.mana()], 20);
            assert_eq!(room.mem[foes[p].hits()], 100);
        }
        room.run(40);
        for (p, h) in heroes.iter().enumerate() {
            assert_eq!(room.mem[h.mana()], if p % 2 == 0 { 19 } else { 18 });
            assert_eq!(room.mem[foes[p].hits()], 94);
            assert_eq!(room.mystic_get(h.number() as i32, 1), 0);
        }
    }
}

#[test]
fn mystic_r3_step_stops_at_a_new_obstacle_during_lunge() {
    let mut room = TestRoom::new();
    room.set_floor(0., |x, y| x.abs() < 5. && (-2. ..12.).contains(&y));
    let h = hero(&mut room, 30);
    let f = foe(&mut room, [0., 6.2], TEAM_MONSTER);
    let n = h.number() as i32;
    assert_eq!(room.call_for(h, "IRUNES.CAST", &[h.ptr() as i32, 4]), 1);
    assert!((0..10).any(|_| {
        room.run(1);
        room.mystic_get(n, 8) > 0
    }));
    assert!((room.place(h)[1] - 0.5).abs() < 0.02);
    room.set_floor(7., |x, y| x.abs() < 2. && (1.5..2.1).contains(&y));
    for _ in 0..25 {
        room.run(1);
        assert!(room.place(h)[1] < 1.0, "crossed a new wall during rune dash");
    }
    assert_eq!(room.mem[f.hits()], 100);
    assert_eq!(room.mem[h.mana()], 17, "paid only for the genuine initial movement");
}

#[test]
fn mystic_r3_native_rig_all_twelve_clips_and_original_frame_count() {
    let mut room = TestRoom::new();
    let h = hero(&mut room, 40);
    let soldier = room.spawn_player([10., 0.], 0);
    let rune = room.model_slot_get_ptr(h.base_model().ptr());
    let ordinary = room.model_slot_get_ptr(soldier.base_model().ptr());
    assert_ne!(rune, ordinary);
    assert_eq!(room.mem.u16(rune + 4), 1020);
    assert_eq!(room.mem.u16(ordinary + 4), 690);
    for action in 0..50 {
        assert_eq!(room.mem.u16(rune + 6 + action * 2), room.mem.u16(ordinary + 6 + action * 2));
    }
    for (action, start) in [690, 717, 744, 780, 816, 842, 868, 889, 910, 945, 980, 1000].into_iter().enumerate() {
        assert_eq!(room.mem.u16(rune + 6 + (action as u32 + 50) * 2), start);
        assert_eq!(room.mem.u16(ordinary + 6 + (action as u32 + 50) * 2), 65535);
    }
}

#[test]
fn mystic_r3_step_can_whiff_when_a_target_runs_away_during_windup() {
    let mut room = TestRoom::new();
    room.set_floor(0., |x, y| x.abs() < 5. && (-2. ..18.).contains(&y));
    let h = hero(&mut room, 30);
    let f = foe(&mut room, [0., 6.2], TEAM_MONSTER);
    assert_eq!(room.call_for(h, "IRUNES.CAST", &[h.ptr() as i32, 4]), 1);
    room.mem.set(f.goto(), [0., 18.]);
    room.mem.set(f.spin(), 16384);
    room.mem.set(f.velocity(), [0., 0.65, 0.]);
    room.mem[f.action()] = ACTION_WALK;
    room.mem[f.default_action()] = ACTION_WALK;
    room.run(22);
    assert!(room.place(f)[1] > 7., "target must leave the reach through native movement");
    assert!((room.place(h)[1] - 3.).abs() < 0.02);
    assert_eq!(room.mem[f.hits()], 100);
    assert_eq!(room.mem[h.mana()], 17);
}

#[test]
fn mystic_free_casts_before_an_enemy_arrives_and_pays_for_empty_swings() {
    let mut room = TestRoom::new();
    let h = hero(&mut room, 40);
    for (art, cost) in [(1, 1), (2, 2), (3, 2)] {
        reset_art(&mut room, h);
        room.mem[h.mana()] = 20;
        assert_eq!(cast_rune(&mut room, h, art), 1, "no hostile target for art {art}");
        assert_eq!(room.mem[h.mana()], 20 - cost);
    }
    reset_art(&mut room, h);
    room.mem[h.mana()] = 20;
    let rat = foe(&mut room, [0., 8.], TEAM_MONSTER);
    assert_eq!(room.call_for(h, "IRUNES.CAST", &[h.ptr() as i32, 1]), 1);
    assert_eq!(room.mem[rat.hits()], 100);
    assert_eq!(room.mem[h.mana()], 20);
    room.run(3);
    room.mem.set(rat.position(), [0., 2.9, 0.]);
    room.mem.set(rat.goto(), [0., 2.9]);
    room.mem.set(rat.velocity(), [0.; 3]);
    assert!((0..40).any(|_| {
        room.run(1);
        room.mystic_get(h.number() as i32, 5) == 1
    }));
    assert_eq!(room.mem[rat.hits()], 94);
    assert_eq!(room.mem[h.mana()], 19);
    room.run(40);
    assert_eq!(room.mem[rat.hits()], 94, "single impact");
}
#[test]
fn mystic_enchant_gold_uses_actual_loot_tiers_and_prevents_resale_profit() {
    let mut room = TestRoom::new();
    for (item, tier) in [(144, 1), (48, 2), (92, 4), (168, 5), (176, 6), (1688, 4), (1848, 5)] {
        assert_eq!(room.call("IBRAND.ENCHANTTIER", &[item]), tier, "gear {item}");
    }
    for (item, expected) in [(144, 110), (48, 140), (92, 260), (168, 350), (176, 460)] {
        let result = item | 1;
        assert_eq!(room.call("IBRAND.ENCHANTGOLD", &[item, result]), expected);
        let base_price = room.item.types.get(item).unwrap().price;
        let enchanted_price = room.item.types.get(result).unwrap().price;
        assert!(expected >= (enchanted_price as i32 >> 1) - (base_price as i32 >> 1));
    }
    assert_eq!(room.call("IBRAND.ENCHANTGOLD", &[144, 144]), 0);
    assert_eq!(room.call("IBRAND.ENCHANTGOLD", &[34, 36]), 50);
}
#[test]
fn mystic_rune_damage_and_reach_follow_equipped_blade() {
    let mut r = TestRoom::new();
    let h = hero(&mut r, 40);
    let target = foe(&mut r, [0., 4.2], TEAM_MONSTER);
    for (blade,power,range) in [(144,2,44),(152,3,51),(160,4,56),(168,5,51),(176,6,56),(177,7,56)] {
        reset_art(&mut r,h);
        r.equip(h,1,blade);
        r.mem[h.mana()] = 20;
        r.mem[target.hits()] = 100;
        r.mem.set(target.position(), [0., 4.2, 0.]);
        r.mem.set(target.goto(),[0.,4.2]);
        r.mem.set(target.velocity(),[0.;3]);
        assert_eq!(r.call_for(h,"IRUNES.BLADEPOWER",&[h.ptr() as i32,1]),power);
        assert_eq!(r.call_for(h,"IRUNES.BLADEREACH",&[h.ptr() as i32,1]),range);
        assert_eq!(cast_rune(&mut r,h,1),1);
        assert_eq!(r.mem[target.hits()],100-(power as u8+4), "blade {blade} must reach and scale");
    }
}
#[test]
fn mystic_mana_only_enchant_and_shared_tower_gear_no_int() {
    let mut room=TestRoom::new();
    let h=hero(&mut room,40);
    room.mem[h.intelligence()]=0;
    room.mem[h.mana_max()]=20;
    for (orb,cost) in [(379,8),(380,12),(381,16),(241,8),(254,12),(255,16)]{
        assert_eq!(room.call_for(h,"CLASSES.REQUIREDINT",&[h.ptr() as i32,orb]),0);
        assert_eq!(room.call_for(h,"CLASSES.REQUIREDMANA",&[h.ptr() as i32,orb]),cost);
        assert_eq!(room.call_for(h,"WBAG.ISSTRONGENOUGH",&[h.ptr() as i32,orb]),1);
        room.mem[h.mana_max()]=cost as u8-1;
        assert_eq!(room.call_for(h,"WBAG.ISSTRONGENOUGH",&[h.ptr() as i32,orb]),0);
        room.mem[h.mana_max()]=20;
    }
    for item in [1816,1824,1848] {
        assert_eq!(room.call_for(h,"CLASSES.REQUIREDINT",&[h.ptr() as i32,item]),0);
        assert_eq!(room.call_for(h,"CLASSES.REQUIREDDEX",&[h.ptr() as i32,item]),30);
        assert_eq!(room.call_for(h,"WBAG.ISSTRONGENOUGH",&[h.ptr() as i32,item]),1);
    }
    room.mem[h.class()]=2;
    assert_eq!(room.call_for(h,"CLASSES.REQUIREDINT",&[h.ptr() as i32,1824]),30);
    assert_eq!(room.call_for(h,"CLASSES.REQUIREDDEX",&[h.ptr() as i32,1824]),0);
}
#[test]
fn mystic_wide_front_slash_contacts_allies_without_damage() {
    let mut r=TestRoom::new();
    let h=hero(&mut r,40);
    let left=foe(&mut r,[-3.5,2.0],TEAM_MONSTER);
    let right=foe(&mut r,[3.5,2.0],TEAM_MONSTER);
    let rear=foe(&mut r,[0.,-3.5],TEAM_MONSTER);
    let ally=foe(&mut r,[0.,4.0],TEAM_GOOD);
    let before=r.mem[ally.hits()];
    let wound=r.mem[ally.hits_max()];
    assert_eq!(cast_rune(&mut r,h,1),1);
    assert!(r.mem[left.hits()]<100 && r.mem[right.hits()]<100,"both flanks in the animation's front arc take damage");
    assert_eq!(r.mem[rear.hits()],100,"rear is outside Arcane Slash");
    assert_eq!(r.mem[ally.hits()],before,"allies take zero damage");
    assert_eq!(r.mem[ally.hits_max()],wound);
    let [x,y,_]=r.mem.get(ally.position());
    assert!(r.particles("PSPARK").iter().any(|p| {
        let dx=r.mem.get(p.x())-x;
        let dy=r.mem.get(p.y())-y;
        dx*dx+dy*dy<1.5
    }),"ally gets contact feedback");
    assert_eq!(r.mem[h.mana()],19,"one native cast");
}

#[test]
fn mystic_circular_and_step_reach_match_the_attack_shapes() {
    let mut r=TestRoom::new();
    let h=hero(&mut r,40);
    let front=foe(&mut r,[0.,4.2],TEAM_MONSTER);
    let rear=foe(&mut r,[0.,-4.2],TEAM_MONSTER);
    let ally=foe(&mut r,[4.1,0.],TEAM_GOOD);
    assert_eq!(cast_rune(&mut r,h,2),1);
    assert!(r.mem[front.hits()]<100 && r.mem[rear.hits()]<100,"Flame Cleave is a circular sweep");
    assert_eq!(r.mem[ally.hits()],100);
    assert_eq!(r.call_with_floats("IRUNES.STEPCONE",&[h.ptr() as i32,ally.ptr() as i32],&[0.,0.]),0,"step thrust excludes side ally");
    assert_eq!(r.call_with_floats("IRUNES.STEPCONE",&[h.ptr() as i32,front.ptr() as i32],&[0.,0.]),1,"step thrust includes forward target");
}
#[test]
fn mystic_new_art_tracks_native_impact_and_equipped_range() {
    for (art,names) in [(1,["LITEEDG0","LITEEDG1","LITEEDG2","LITEEDG3"]),
                        (2,["LITECLV0","LITECLV1","LITECLV2","LITECLV3"])] {
        let mut r=TestRoom::new();
        let h=hero(&mut r,40);
        r.equip(h,1,SWORD);
        r.mem.set(h.spin(),16384);
        r.run(3);
        reset_art(&mut r,h);
        let images=names.map(|name|r.file(name,SDF_FILE_IS_RGB));
        let mana=r.mem[h.mana()];
        assert_eq!(r.call_for(h,"IRUNES.CAST",&[h.ptr() as i32,art]),1);
        assert_eq!(r.mem[h.mana()],mana);
        assert!(!r.particles("PEMBER").iter().any(|p|images.contains(&r.model_slot_get_ptr(p.image().ptr()))));
        assert!((0..40).any(|_|{r.run(1);r.mystic_get(h.number() as i32,5)==1}));
        let p=r.particles("PEMBER").into_iter().find(|p|images.contains(&r.model_slot_get_ptr(p.image().ptr())))
            .expect("new arc must start on the actual authored impact");
        assert!(r.mem.get(p.flags())&PART_FLAT_ON!=0);
        assert_eq!(r.mem.get(p.flags())&PART_CHAR_COLLISION_ON,0);
        assert!(r.mem.get(p.width())>8.0,"arc uses real weapon reach");
        let first=r.model_slot_get_ptr(p.image().ptr());
        r.run(5);
        assert_ne!(r.model_slot_get_ptr(p.image().ptr()),first,"animation advances on logic time");
        assert!(images.contains(&r.model_slot_get_ptr(p.image().ptr())));
    }
}

// Tower sidegrades recover the native same-requirement weapon curve. Check
// actual emitted attached attack particles, not only displayed item names.
#[test]
fn tower_weapon_tier_progression_emits_native_damage_and_rune_power() {
    let mut room=TestRoom::new();
    room.set_water(WATER_TYPE_WATER,-50.0);
    assert_eq!(room.call("ITWGEAR.WEAPONLOW",&[1832]),4);
    assert_eq!(room.call("ITWGEAR.WEAPONHIGH",&[1832]),6);
    assert_eq!(room.call("ITWGEAR.WEAPONLOW",&[1848]),3);
    assert_eq!(room.call("ITWGEAR.WEAPONHIGH",&[1848]),5);
    for (class,item,low,high) in [(2u8,1832u16,6u8,8u8),(5u8,1848u16,5u8,7u8)] {
        room.obj_setup();
        let h=room.spawn_player([0.0,0.0],class);
        room.mem[h.strength()]=20;
        room.mem[h.dexterity()]=30;
        room.mem[h.intelligence()]=30;
        room.equip(h,0,0);
        room.equip(h,1,item);
        if class==5 {
            assert_eq!(room.call_for(h,"IRUNES.BLADEPOWER",&[h.ptr() as i32,1]),4);
        }
        room.run(2);
        room.press(h,1);
        room.release(h,1);
        let mut emitted=Vec::new();
        for _ in 0..45 {
            room.run(1);
            for p in room.particles("PATTACK") {
                if room.mem.get(p.owner())==h.number() {
                    let amount=room.mem[p.misc(6)];
                    assert!((low..=high).contains(&amount),"tower item {item} actual attached damage {amount}");
                    emitted.push(amount);
                }
            }
            if !emitted.is_empty(){break;}
        }
        assert!(!emitted.is_empty(),"tower item {item} fired no native attack");
    }
}
#[test]
fn mystic_orb_tooltips_show_real_requirements_for_all_observers_and_cast_at_zero_int() {
    use crate::script::system::SYS_ITEMREGISTRYNAME;
    let mut room=TestRoom::new();
    let h=hero(&mut room,25);
    room.mem[h.intelligence()]=0;
    let w=room.open_status(h);
    for (orb,original,cost,gold) in [(379u16,241u16,8u8,110u16),(380,254,12,260),(381,255,16,260),
                                   (241,241,8,110),(254,254,12,260),(255,255,16,260)] {
        // Actual inventory tooltip via its native GetName path, also from
        // a wrong-class spectator who would previously see 40 INT, 6 MANA.
        for class in [0u8,MYSTIC] {
            room.mem[h.class()]=class;
            room.mem[h.mana_max()]=cost-1;
            room.mem[h.mana()]=cost-1;
            room.script.current_object_data=w.ptr();
            assert_ne!(room.system_get(SYS_ITEMREGISTRYNAME,i32::from(orb),0),0);
            let name=String::from_utf8_lossy(room.mem.cstr(NAME_STRING)).to_string();
            assert!(!name.contains(" INT"),"orb {orb} class {class}: {name}");
            assert!(name.contains(&format!("{} MANA",cost)),"orb {orb} class {class}: {name}");
            assert_eq!(room.call_as(w.ptr(),"WBAG.FITS",&[h.ptr() as i32,i32::from(orb),242]),0);
            room.mem[h.mana_max()]=cost;
            room.mem[h.mana()]=cost;
            assert_eq!(room.call_as(w.ptr(),"WBAG.FITS",&[h.ptr() as i32,i32::from(orb),242]),i32::from(class==MYSTIC));
            room.script.current_object_data=w.ptr();
            room.system_get(SYS_ITEMREGISTRYNAME,i32::from(orb),0);
            let name=String::from_utf8_lossy(room.mem.cstr(NAME_STRING)).to_string();
            assert!(!name.contains("NEED"),"full capacity should be sufficient: {name}");
        }
        room.mem[h.class()]=MYSTIC;
        reset_art(&mut room,h);
        room.equip(h,1,SWORD);
        room.equip(h,0,0);
        room.mem.set_item(h.item(0),orb);
        room.call_as(w.ptr(),"WSTATUS.ICONSWAP",&[224,242]);
        assert_eq!(room.mem.item(h.weapon(0)),orb,"ordinary inventory equip at zero INT");
        assert_eq!(room.mem.item(h.item(0)),0);
        room.mem[h.mana_max()]=cost;
        room.mem[h.mana()]=cost;
        room.mem[h.mana_tapped()]=0;
        room.mem.set(h.money(),1000);
        // Same native targeting confirmation as the inventory's Use action.
        room.script.enchant_cursor_character=h.number();
        room.script.enchant_cursor_target=h.number();
        room.script.enchant_cursor_target_item=243;
        room.script.enchant_cursor_itemindex=orb;
        room.call_enchantment_function();
        assert_eq!(room.mem.item(h.weapon(1)),SWORD|(original&3));
        assert_eq!(room.mem[h.mana()],0);
        assert_eq!(room.mem[h.mana_tapped()],0);
        assert_eq!(room.mem.get(h.money()),1000-gold);
        assert_eq!(room.mem[h.intelligence()],0);
        assert!(room.particles("PTWSIGIL").is_empty(),"no Wizard page effect");
        // Wrong class cannot confirm this same orb even with full mana/gold.
        reset_art(&mut room,h);
        room.mem[h.class()]=0;
        room.equip(h,1,SWORD);
        room.mem[h.mana()]=cost;
        room.mem.set(h.money(),1000);
        room.script.enchant_cursor_character=h.number();
        room.script.enchant_cursor_target=h.number();
        room.script.enchant_cursor_target_item=243;
        room.script.enchant_cursor_itemindex=orb;
        room.call_enchantment_function();
        assert_eq!(room.mem.item(h.weapon(1)),SWORD);
        assert_eq!(room.mem[h.mana()],cost);
        assert_eq!(room.mem.get(h.money()),1000);
    }
    // Keep reused legacy Wizard rune pages and genuine nonplayer original
    // spells apart from the three physical Mystic-only copies.
    room.mem[h.class()]=1;
    for (orb,int,mana) in [(241,20,4),(254,40,6),(255,40,6)] {
        assert_eq!(room.call_for(h,"ARCANE.ISPAGE",&[h.ptr() as i32,orb]),1);
        assert_eq!(room.call_for(h,"CLASSES.REQUIREDINT",&[h.ptr() as i32,orb]),int);
        assert_eq!(room.call_for(h,"CLASSES.REQUIREDMANA",&[h.ptr() as i32,orb]),mana);
    }
    let npc=room.spawn("CPORC",[8.,0.],TEAM_MONSTER,0);
    assert_eq!(room.call_for(npc,"CLASSES.REQUIREDINT",&[npc.ptr() as i32,254]),40);
    assert_eq!(room.call_for(npc,"CLASSES.REQUIREDMANA",&[npc.ptr() as i32,254]),6);
}

// Diagnostic only: actual native R24 vs legacy animation with the same
// successful pre-revamp melee fixture. Do not weaken production range.
#[test]
fn mystic_r24_diagnose_first_native_strike_pose_vs_body_contact() {
    let mut results = Vec::new();
    for (rig, invincible) in [("PLAYER",false),("KPLRAN",false),("PLAYER",true),("KPLRAN",true)] {
        let mut room=TestRoom::new();
        let h=hero(&mut room,40);
        let f=foe(&mut room,[0.,2.4],TEAM_MONSTER);
        room.mem[h.strength()]=40;
        room.mem[h.dexterity()]=20;
        room.input.player_device_controls_active[0]=1;
        room.mystic.forget(h.number());
        room.mem[h.mana()]=1;
        room.equip(h,1,SWORD|1);
        let model=room.file(rig,SDF_FILE_IS_RDY);
        room.model_slot_set_ptr(h.base_model().ptr(),model);
        room.mem.set(h.position(),[0.,0.,0.]);
        room.mem.set(h.spin(),16384);
        room.mem.set(h.velocity(),[0.;3]);
        room.mem.set(h.goto(),[0.,0.]);
        room.mem[h.action()]=ACTION_STAND;
        room.mem[h.default_action()]=ACTION_STAND;
        room.mem.set(h.reload_right_timer(),0);
        room.mem.set(f.position(),[0.,2.4,0.]);
        room.mem.set(f.velocity(),[0.;3]);
        room.mem.set(f.goto(),[0.,2.4]);
        room.mem[f.hits()]=100;
        room.mem.set(f.ai_timer(),500);
        if invincible { room.mem.set(h.invincible_timer(),600); }
        room.character_bone_frame_all();
        let mut samples=Vec::new();
        let mut first_hit=None;
        let hp_before=room.mem[h.hits()];
        room.hold_button(h,1);
        for tick in 0..92 {
            if tick==2 { room.let_go_of(h,1); }
            room.run(1);
            let hp=room.mem[f.hits()];
            if hp<100 && first_hit.is_none() { first_hit=Some(tick); }
            let attacks=room.particles("PATTACK").into_iter().filter(|p|room.mem.get(p.owner())==h.number())
                .map(|p|[room.mem.get(p.x()),room.mem.get(p.y()),room.mem.get(p.z())]).collect::<Vec<[f32;3]>>();
            if !attacks.is_empty() || [0,1,2,8,16,24,32,48,90].contains(&tick) {
                let hpos:[f32;3]=room.mem.get(h.position());
                let fpos:[f32;3]=room.mem.get(f.position());
                samples.push((tick,room.mem[h.action()],room.mem.get(h.frame()),hpos,fpos,room.mem[h.hits()],hp,attacks));
            }
        }
        let rhythm=room.mystic_get(h.number() as i32,1);
        eprintln!("R24 probe rig={rig} guard={invincible} hit={first_hit:?} rhythm={rhythm} hero_hp={hp_before}->{} samples={samples:?}",room.mem[h.hits()]);
        results.push((rig,invincible,first_hit,rhythm,hp_before,room.mem[h.hits()]));
    }
    // Overlapping body contact interrupts both rigs before the attack;
    // isolated protection in this diagnostic alone proves the underlying
    // attached weapon event still lands identically in both animations.
    for &(_,guard,hit,rhythm,before,after) in &results {
        if guard {
            assert!(hit.is_some() && rhythm==1 && after==before,"protected native contact {results:?}");
        } else {
            assert!(hit.is_none() && rhythm==0 && after<before,"real hostile overlap {results:?}");
        }
    }
    assert_eq!(results[0].2,results[1].2);
    assert_eq!(results[2].2,results[3].2,"both native animation rigs reach the same event tick");
}
