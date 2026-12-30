// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Native regression for repeated contact and learned regional spells in the Desert.
use super::test_room::TestRoom;
use crate::prelude::*;

fn place(r: &mut TestRoom, h: Character, x: f32, y: f32) {
    let z = r.room_heightmap_height(r.common.roombuffer, x, y);
    r.mem.set_floats(h.ptr(), &[x, y, z, x, y]);
    r.mem.set_floats(h.velocity_x().ptr(), &[0.0; 3]);
}

fn party(r: &mut TestRoom, count: usize) -> Vec<Character> {
    let mut heroes = Vec::new();
    for p in 0..count {
        r.object.global_spawn_class = 1;
        let h = r.spawn("CPLAYER", [p as f32 * 15.0 - 10.0, -16.0], TEAM_GOOD, 0);
        r.mem.set_u16(LOCAL_PLAYER_CHARACTER + p as u32 * 2, h.number());
        r.input.player_device_type[p] = PLAYER_DEVICE_KEYBOARD + p as u8;
        r.input.player_device_controls_active[p] = 1;
        r.mem[h.strength()] = 20;
        r.mem[h.dexterity()] = 10;
        r.mem[h.intelligence()] = 50;
        r.mem[h.mana_max()] = 100;
        r.mem[h.mana()] = 100;
        r.equip(h, 0, 369);
        r.equip(h, 1, 360);
        r.mem.set(h.spin(), 16384);
        heroes.push(h);
    }
    heroes
}

#[test]
fn desert_boss_one_staff_swing_is_one_contact() {
    for count in [1, 2, 4] {
        for (script, distance) in [("CDWEAVE", 3.0), ("CDTOMB", 4.0)] {
            let mut r = TestRoom::new();
            let heroes = party(&mut r, count);
            let h = heroes[0];
            let b = r.spawn(script, [0.0, 0.0], TEAM_MONSTER, 0);
            r.mem.set(b.ai_timer(), 60000);
            r.mem.set(b.reload_right_timer(), 60000); // Isolate the staff collision from body contact.
            r.run(80);
            place(&mut r, h, 0.0, -distance);
            place(&mut r, b, 0.0, 0.0);
            r.mem.set(h.spin(), 16384);
            r.mem.set(b.spin(), 49152);
            r.mem.set(b.invincible_timer(), 0);
            for kind in 0..7 {
                r.mem[b.defense(kind)] = 0;
            }
            r.run(3);
            let before = r.mem[b.hits()];
            r.press(h, 1);
            r.release(h, 1);
            let mut hit_ticks = Vec::new();
            for t in 0..40 {
                let hp = r.mem[b.hits()];
                r.run(1);
                if r.mem[b.hits()] < hp {
                    hit_ticks.push(t);
                }
            }
            println!("party {count}, {script}: {before} -> {}, contacts at {hit_ticks:?}", r.mem[b.hits()]);
            assert_eq!(hit_ticks.len(), 1, "one physical swing must give one contact: {script}");
            assert!(r.mem[b.hits()] < before && r.mem[b.hits()] > 0);
            // Explicit independently scheduled damage ticks still use the normal spell damage API.
            let hp = r.mem[b.hits()];
            r.damage_character_by(h.number() as i32, b.number() as i32, (DAMAGE_FIRE as i32) << 16 | 2 << 8);
            r.damage_character_by(h.number() as i32, b.number() as i32, (DAMAGE_FIRE as i32) << 16 | 2 << 8);
            assert_eq!(r.mem[b.hits()], hp - 4);
        }
    }
}

#[test]
fn desert_boss_extended_rig_and_first_visible_contact() {
    for (script, model, distance, radius, height) in
        [("CDWEAVE", "DWEAVER", 3.0, 2.2, 7), ("CDTOMB", "DTOMB", 4.0, 3.25, 5)]
    {
        for mode in 2..=5u8 {
            let mut r = TestRoom::new();
            let h = party(&mut r, 1)[0];
            let b = r.spawn(script, [0.0, 0.0], TEAM_MONSTER, 0);
            r.mem.set(b.ai_timer(), 60000);
            r.mem.set(b.reload_right_timer(), 60000); // Isolate authored attack contact.
            let rdy = r.file(model, SDF_FILE_IS_RDY);
            assert_eq!(r.mem.u16(rdy + 4), 376);
            assert_eq!(r.mem.get(b.box_size()), radius);
            assert_eq!(r.mem[b.height()], height);
            r.run(80);
            place(&mut r, h, 0.0, distance);
            place(&mut r, b, 0.0, 0.0);
            r.mem.set(b.spin(), 16384);
            r.mem.set(b.invincible_timer(), 0);
            r.mem[h.hits_max()] = 100;
            r.mem[h.hits()] = 100;
            r.mem.set(h.invincible_timer(), 0);
            r.mem[b.ai_state()] = mode;
            r.mem[b.charge()] = 1;
            r.mem[b.action()] = [11, 12, 15, 14][(mode - 2) as usize];
            let duration = if script == "CDWEAVE" { 72 } else { 84 };
            let contact_tick = duration / 2;
            r.mem.set(b.third_event_timer(), duration);
            r.mem.set(b.goto_x(), 0.0);
            r.mem.set(b.goto_y(), distance);
            let mut seen = std::collections::BTreeSet::new();
            let mut contacts = Vec::new();
            for t in 0..=duration {
                let before = r.mem[h.hits()];
                r.run(1);
                if r.mem[b.ai_state()] == mode {
                    seen.insert(r.mem.get(b.frame()));
                }
                if r.mem[h.hits()] < before {
                    contacts.push(t);
                }
            }
            println!("{script} mode {mode} has {} poses, contact ticks {contacts:?}", seen.len());
            assert!(seen.len() >= 40, "interpolated pose count");
            assert!(contacts.len() <= 1, "the contact may damage the party only once");
            if let Some(&contact) = contacts.first() {
                assert!((contact_tick - 2..=contact_tick + 2).contains(&contact));
            }
        }
    }
}

#[test]
fn desert_challenge_ranged_selection_and_cadence_by_boss() {
    for (script, kind, duration, pause) in [("CDWEAVE", 0, 72, 108), ("CDTOMB", 1, 84, 128)] {
        let mut r = TestRoom::new();
        let h = party(&mut r, 1)[0];
        let b = r.spawn(script, [0.0, 0.0], TEAM_MONSTER, 0);
        r.mem.set(b.ai_timer(), 60000);
        r.mem.set(b.reload_right_timer(), 60000);
        r.run(80);
        place(&mut r, b, 0.0, 0.0);
        place(&mut r, h, 0.0, if kind == 0 { 9.0 } else { 6.8 });
        r.mem.set(b.spin(), 16384);
        r.mem.set(b.second_event_timer(), 0);
        r.mem[b.ai_mode()] = 0;
        r.mem[b.ai_state()] = 0;
        r.mem.set(b.ai_timer(), 1);
        r.run(4);
        assert_eq!(r.mem[b.ai_state()], 4, "{script}: must begin the ranged attack rather than chase");
        assert!((duration - 5..=duration).contains(&r.mem.get(b.third_event_timer())));
        assert!((pause - 5..=pause).contains(&r.mem.get(b.second_event_timer())));
        r.mem[b.ai_mode()] = 3;
        assert_eq!(r.call_for(b, "CDSBOSS.PICKATTACK", &[kind, h.ptr() as i32]), 3);
    }
}

#[test]
fn desert_challenge_vortex_locks_and_both_bosses_allow_late_dodge() {
    for (script, mode, duration, contact, distance) in [
        ("CDWEAVE", 4, 72, 36, 7.0),
        ("CDTOMB", 4, 84, 42, 5.5),
    ] {
        for dodged in [false, true] {
            let mut r = TestRoom::new();
            let h = party(&mut r, 1)[0];
            let b = r.spawn(script, [0.0, 0.0], TEAM_MONSTER, 0);
            r.mem.set(b.ai_timer(), 60000);
            r.mem.set(b.reload_right_timer(), 60000);
            r.run(80);
            place(&mut r, h, 0.0, distance);
            place(&mut r, b, 0.0, 0.0);
            r.mem.set(b.spin(), 16384);
            r.mem[h.hits_max()] = 100;
            r.mem[h.hits()] = 100;
            for i in 0..7 {
                r.mem[h.defense(i)] = 0;
            }
            r.mem.set(h.invincible_timer(), 0);
            r.mem[b.ai_state()] = mode;
            r.mem[b.charge()] = 1;
            r.mem[b.action()] = 15;
            r.mem.set(b.target(), h.number());
            r.mem.set(b.third_event_timer(), duration);
            r.mem.set(b.goto_x(), 0.0);
            r.mem.set(b.goto_y(), distance);
            r.run(6);
            if script == "CDWEAVE" {
                place(&mut r, h, 0.0, distance + 1.0);
                r.run(7);
                assert!((r.mem.get(b.goto_y()) - (distance + 1.0)).abs() < 0.25, "vortex must acquire a later position");
            }
            // A clear lateral lane remains after the warning locks. The locked
            // marker cannot follow this move, and the authored damage stays 5.
            if dodged {
                place(&mut r, h, 5.5, distance);
            }
            let locked = r.mem.get(b.goto_y());
            let mut hits = Vec::new();
            while r.mem.get(b.third_event_timer()) > 0 {
                let timer = r.mem.get(b.third_event_timer());
                let hp = r.mem[h.hits()];
                r.run(1);
                if r.mem[h.hits()] < hp {
                    hits.push((timer, hp-r.mem[h.hits()]));
                }
                if script == "CDWEAVE" && r.mem[b.ai_state()] == mode {
                    assert!((r.mem.get(b.goto_y()) - locked).abs() < 0.25);
                }
            }
            if dodged {
                assert!(hits.is_empty(), "{script}: warning must have a safe lateral lane {hits:?}");
            } else {
                assert_eq!(hits.len(), 1, "{script}: standing in the marked area must be punished");
                assert_eq!(hits[0].1, 5);
                assert!((contact - 1..=contact + 1).contains(&hits[0].0));
            }
        }
    }
}

#[test]
fn desert_challenge_body_contact_has_one_second_pulse_and_vertical_safety() {
    for script in ["CDWEAVE", "CDTOMB"] {
        for count in [1, 2, 4] {
            let mut r = TestRoom::new();
            let heroes = party(&mut r, count);
            let b = r.spawn(script, [0.0, 0.0], TEAM_MONSTER, 0);
            r.mem.set(b.ai_timer(), 60000);
            for &h in &heroes {
                r.mem[h.hits_max()] = 100;
                r.mem[h.hits()] = 100;
                for i in 0..7 {
                    r.mem[h.defense(i)] = 0;
                }
                r.mem.set(h.invincible_timer(), 0);
            }
            let touching = |r: &mut TestRoom| {
                let radius = r.mem.get(b.box_size()) + r.mem.get(heroes[0].box_size());
                for (i, &h) in heroes.iter().enumerate() {
                    let direction = [[0.0, 1.0], [0.0, -1.0], [1.0, 0.0], [-1.0, 0.0]][i];
                    place(r, h, direction[X]*radius, direction[Y]*radius);
                }
            };
            touching(&mut r);
            r.run(2);
            assert!(heroes.iter().all(|h| r.mem[h.hits()] == 100), "no body hit during entrance");
            for &h in &heroes {
                place(&mut r, h, 15.0, 15.0);
            }
            r.run(77);
            // All local players sharing the same pulse are evaluated independently.
            touching(&mut r);
            r.mem.set(b.reload_right_timer(), 0);
            r.run(1);
            assert!(heroes.iter().all(|h| r.mem[h.hits()] == 98), "{script} party {count}: first touch");
            assert!(r.mem.get(b.reload_right_timer()) >= 59);
            for _ in 0..30 {
                touching(&mut r);
                for &h in &heroes {
                    r.mem.set(h.invincible_timer(), 0);
                }
                r.run(1);
            }
            assert!(heroes.iter().all(|h| r.mem[h.hits()] == 98), "contact must not tick every frame");
            for &h in &heroes {
                place(&mut r, h, 15.0, 15.0);
            }
            r.run(64);
            assert!(heroes.iter().all(|h| r.mem[h.hits()] == 98), "no distant damage");
            touching(&mut r);
            r.run(1);
            assert!(heroes.iter().all(|h| r.mem[h.hits()] == 96), "re-entry after cooldown");
            r.mem.set(b.reload_right_timer(), 0);
            touching(&mut r);
            for &h in &heroes {
                r.mem.set(h.invincible_timer(), 0);
                let above_boss = r.mem.get(b.z()) + r.mem[b.height()] as f32 + 2.0;
                r.mem.set(h.z(), above_boss);
            }
            r.run(1);
            assert!(heroes.iter().all(|h| r.mem[h.hits()] == 96), "must not hit above the body");
            touching(&mut r);
            r.mem[b.script_flags()] |= 16; // SCRIPT_BOSS_DEFEAT
            r.run(1);
            assert!(heroes.iter().all(|h| r.mem[h.hits()] == 96), "defeated boss cannot touch damage");
        }
    }
}

#[test]
fn desert_guarded_body_pulses_play_one_block_per_hero_and_preserve_authored_strikes() {
    for script in ["CDTOMB", "CDWEAVE"] {
        for (count, mixed) in [(1, false), (2, false), (2, true), (4, false)] {
            let mut r = TestRoom::new();
            let heroes = party(&mut r, count);
            let b = r.spawn(script, [0.0, 0.0], TEAM_MONSTER, 0);
            r.mem.set(b.ai_timer(), 60000);
            for (i, &h) in heroes.iter().enumerate() {
                r.mem[h.hits_max()] = 100;
                r.mem[h.hits()] = 100;
                if !mixed || i == 0 {
                    r.equip(h, 0, 48); // native ISHIELD
                }
                for kind in 0..7 {
                    r.mem[h.defense(kind)] = 0;
                }
            }
            r.run(80);
            let block = r.file("BLOCK", SDF_FILE_IS_RAW);
            let guarded = if mixed { 1 } else { count };
            // Recreate persistent contact because physical hulls separate on
            // each collision update. Do not reset the attacker's pulse timer.
            let touching = |r: &mut TestRoom| {
                place(r, b, 0.0, 0.0);
                for (i, &h) in heroes.iter().enumerate() {
                    let radius = r.mem.get(b.box_size()) + r.mem.get(h.box_size());
                    let (dx, dy, spin) = [(0.0, -1.0, 16384), (0.0, 1.0, 49152),
                        (1.0, 0.0, 32768), (-1.0, 0.0, 0)][i];
                    place(r, h, dx*radius, dy*radius);
                    r.mem.set(h.spin(), spin);
                    r.mem.set(h.front_x(), -dx);
                    r.mem.set(h.front_y(), -dy);
                    r.mem.set(h.invincible_timer(), 0);
                    if i < guarded {
                        r.mem[h.action()] = ACTION_BLOCK as u8;
                        r.mem[h.default_action()] = ACTION_BLOCK as u8;
                    }
                }
            };
            touching(&mut r);
            for &h in heroes.iter().take(guarded) {
                r.mem[h.action()] = ACTION_STAND;
                r.mem[h.default_action()] = ACTION_STAND;
                r.press(h, 0);
                assert_eq!(r.mem[h.default_action()], ACTION_BLOCK as u8);
            }
            r.mem.set(b.reload_right_timer(), 0);
            let mut heard = Vec::new();
            for tick in 0..125 {
                touching(&mut r);
                let _ = crate::sound::trace_test_effects(true);
                r.run(1);
                let effects = crate::sound::trace_test_effects(false);
                let blocks = effects.iter().filter(|e| e.0 == b.ptr() && e.1 == block).count();
                if blocks > 0 {
                    heard.push((tick, blocks));
                }
            }
            println!("{script} {count} party mixed={mixed}: block pulses {heard:?}");
            assert_eq!(heard.len(), 3);
            assert_eq!(heard[0], (0, guarded));
            assert!(heard.iter().all(|&(_, n)| n == guarded));
            assert!(heard.windows(2).all(|w| (59..=61).contains(&(w[1].0 - w[0].0))));
            assert!(heroes.iter().take(guarded).all(|h| r.mem[h.hits()] == 100));
            if mixed {
                assert_eq!(r.mem[heroes[1].hits()], 94, "other hero's real contact damage");
            }

            // An authored slam midway through the body cooldown must still
            // play its own real BLOCK cue once per shield, not be suppressed.
            touching(&mut r);
            r.mem[b.ai_state()] = 3;
            r.mem[b.charge()] = 1;
            r.mem[b.action()] = 12;
            let contact = if script == "CDTOMB" { 42 } else { 36 };
            r.mem.set(b.third_event_timer(), contact);
            assert!(r.mem.get(b.reload_right_timer()) > 40);
            let _ = crate::sound::trace_test_effects(true);
            r.call_for(b, "CDSBOSS.REFRESH", &[if script == "CDTOMB" { 1 } else { 0 }]);
            let effects = crate::sound::trace_test_effects(false);
            assert_eq!(effects.iter().filter(|e| e.0 == b.ptr() && e.1 == block).count(), guarded);
            assert_eq!(r.mem[b.charge()], 2);
            let _ = crate::sound::trace_test_effects(true);
            r.call_for(b, "CDSBOSS.REFRESH", &[if script == "CDTOMB" { 1 } else { 0 }]);
            assert!(!crate::sound::trace_test_effects(false).iter().any(|e| e.0 == b.ptr() && e.1 == block));
        }
    }
}

#[test]
fn learned_regional_pages_cast_once_with_actual_staff_input() {
    for count in [1, 2, 4] {
        for id in 355..=357 {
            let mut r = TestRoom::new();
            let heroes = party(&mut r, count);
            let h = heroes[0];
            place(&mut r, h, 0.0, -4.0);
            let target = r.spawn("CDSMOB", [0.0, 0.0], TEAM_MONSTER, 0);
            r.mem.set(target.ai_timer(), 60000);
            r.mem[target.hits_max()] = 100;
            r.mem[target.hits()] = 100;
            for kind in 0..7 {
                r.mem[target.defense(kind)] = 0;
            }
            r.mem.set(target.invincible_timer(), 0);
            r.run(5);
            let n = h.number() as i32;
            assert!(r.arcane_set(n, 0, id));
            assert!(r.arcane_set(n, 1, id));
            assert!(r.arcane_set(n, 17, id));
            r.press(h, 1);
            r.engine.main_game_frame += 30;
            r.arcane_controls(0, h);
            r.release(h, 1);
            assert_eq!(r.arcane_get(n, 5), 1);
            r.mem[h.mana()] = 100;
            r.press(h, 2);
            r.release(h, 2);
            let spent = if id == 357 { 3 } else { 2 };
            assert_eq!(r.mem[h.mana()], 100 - spent);
            r.run(20);
            if id == 356 {
                assert!(r.mem.get(h.invincible_timer()) > 0, "Mirage Step evasion");
                assert_eq!(r.mem[target.hits()], 100);
            } else {
                assert!(r.mem[target.hits()] < 100, "regional damage page {id}");
            }
            assert!(!r.arcane_target_active(h));
            assert_eq!(r.mem.item(h.weapon(1)), 360);
            assert_eq!(r.mem.item(h.weapon(0)), 369);
            println!("party {count}, spell {id}: target hp {}, mage mana {}", r.mem[target.hits()], r.mem[h.mana()]);
        }
    }
}

#[test]
fn tier_five_vfx_tracks_actual_impact_and_preserves_effects() {
    for (id, cost) in [(370, 8), (371, 7), (373, 5)] {
        let mut r = TestRoom::new();
        let h = party(&mut r, 1)[0];
        let target = r.spawn(if id == 373 { "CSQUIRE" } else { "CDWEAVE" }, [4.0, 0.0], TEAM_MONSTER, 0);
        r.mem.set(target.ai_timer(), 60000);
        r.run(80);
        place(&mut r, h, 0.0, -8.0);
        place(&mut r, target, 4.0, 0.0);
        r.mem.set(h.spin(), 16384);
        r.mem.set(target.invincible_timer(), 0);
        r.mem[target.hits_max()] = 100;
        r.mem[target.hits()] = 100;
        for kind in 0..7 {
            r.mem[target.defense(kind)] = 0;
        }
        r.run(3);
        let n = h.number() as i32;
        assert!(r.arcane_set(n, 2, id));
        assert!(r.arcane_set(n, 17, id));
        r.press(h, 1);
        r.engine.main_game_frame += 30;
        r.arcane_controls(0, h);
        r.release(h, 1);
        assert_eq!(r.arcane_get(n, 5), 1);
        r.mem[h.mana()] = 100;
        let before = r.place(target);
        r.press(h, 2);
        r.release(h, 2);
        assert_eq!(r.mem[h.mana()], 100 - cost);
        r.run(5);
        if id == 370 {
            assert_eq!(r.mem[target.hits()], 100, "meteor must not damage while still descending");
            let rock = r.file("=ROCK0", SDF_FILE_IS_RGB);
            assert!(r.particles("PEMBER").iter().any(|p| r.model_slot_get_ptr(p.image().ptr()) == rock));
            let images=["LITEMET0","LITEMET1","LITEMET2","LITEMET3"].map(|n|r.file(n,SDF_FILE_IS_RGB));
            assert!(r.particles("PEMBER").iter().any(|p|images.contains(&r.model_slot_get_ptr(p.image().ptr()))));
            r.run(10);
            assert_eq!(r.mem[target.hits()], 97, "exact first meteor impact");
            let impact=["LITECRU0","LITECRU1","LITECRU2","LITECRU3"].map(|n|r.file(n,SDF_FILE_IS_RGB));
            assert!(r.particles("PDSFX").iter().any(|p|impact.contains(&r.model_slot_get_ptr(p.image().ptr()))));
            assert!(r.display.screen_shake_timer > 0);
        } else if id == 371 {
            assert_eq!(r.mem[target.hits()], 98, "first Blizzard tick");
            let snow = r.file("LITESNOW", SDF_FILE_IS_RGB);
            assert!(r.particles("PEMBER").iter().any(|p| r.model_slot_get_ptr(p.image().ptr()) == snow));
            assert!(r.particles("PDSFX").iter().any(|p| r.mem.get(p.width()) == 16.0));
            let images=["LITESNW0","LITESNW1","LITESNW2","LITESNW3"].map(|n|r.file(n,SDF_FILE_IS_RGB));
            assert!(r.particles("PDSFX").iter().any(|p|r.mem.get(p.width())==16.0
                && images.contains(&r.model_slot_get_ptr(p.image().ptr()))));
        } else {
            assert_eq!(r.mem[target.hits()], 100, "Singularity only draws enemies in");
            let images=["LITEVOI0","LITEVOI1","LITEVOI2","LITEVOI3"].map(|n|r.file(n,SDF_FILE_IS_RGB));
            assert!(r.particles("PEMBER").iter().any(|p|images.contains(&r.model_slot_get_ptr(p.image().ptr()))
                && r.mem.get(p.flags())&PART_CHAR_COLLISION_ON==0));
            // Ground animation overwrites velocity after moving each frame; measure real movement across field pulses.
            r.run(35);
            let after = r.place(target);
            println!("Singularity pull: {:?} -> {:?}", before, after);
            assert!(
                after[0].hypot(after[1]) + 0.2 < before[0].hypot(before[1]),
                "Singularity must physically draw a standing target towards its center"
            );
            let core = r.file("=ARCBHOL", SDF_FILE_IS_RGB);
            assert!(r.particles("PDSFX").iter().any(|p| {
                r.model_slot_get_ptr(p.image().ptr()) == core && r.mem.get(p.flags()) & PART_CHAR_COLLISION_ON == 0
            }));
        }
        println!("Tier V field {id}: target hp {} mana {}", r.mem[target.hits()], r.mem[h.mana()]);
    }
}
