// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Native staff attack timing, equipment and visual capture.
use super::test_room::TestRoom;
use crate::prelude::*;

fn staff_room(staff: u16, hand: u8, small: bool) -> (TestRoom, Character, Character) {
    let mut room = TestRoom::new();
    let wizard = room.spawn_player([0.0, 0.0], 1);
    room.mem[wizard.strength()] = 20;
    room.mem[wizard.dexterity()] = 10;
    room.mem[wizard.intelligence()] = 60;
    room.mem.set(wizard.spin(), 16384);
    room.equip(wizard, 1 - hand, if hand == 1 { 365 } else { 0 });
    room.equip(wizard, hand, staff);
    room.arcane_set(wizard.number() as i32, 7, 16);
    if small {
        // Small-rig compatibility only; this does not grant staff access to other classes.
        let rig = room.file("PLAYERSM", SDF_FILE_IS_RDY);
        room.model_slot_set_ptr(wizard.base_model().ptr(), rig);
    }
    let enemy = room.spawn("CSQUIRE", [0.0, 2.0], TEAM_MONSTER, 0);
    room.mem.set(enemy.ai_timer(), 60000);
    room.mem[enemy.hits_max()] = 100;
    room.mem[enemy.hits()] = 100;
    for kind in 0..7 {
        room.mem[enemy.defense(kind)] = 0;
    }
    room.run(5);
    (room, wizard, enemy)
}

fn is_staff_action(action: u8, hand: u8) -> bool {
    action == 48 + hand
}

#[test]
fn staff_motion_native_timing_and_damage() {
    for small in [false] {
        for hand in [1] {
            for staff in 360..365 {
                let (mut room, wizard, enemy) = staff_room(staff, hand, small);
                room.press(wizard, hand);
                assert_eq!(room.mem[wizard.action()], ACTION_STAND);
                room.release(wizard, hand);
                let action = room.mem[wizard.action()];
                assert!(is_staff_action(action, hand), "staff {staff} grip {hand} small {small}: {action}");
                let reload = if hand == 0 {
                    room.mem.get(wizard.reload_left_timer())
                } else {
                    room.mem.get(wizard.reload_right_timer())
                };
                assert_eq!(reload, 40);
                let mut attack_frames = 0;
                let mut first_hit = None;
                let mut events = Vec::new();
                let mut prior = None;
                for tick in 0..40 {
                    room.run(1);
                    if is_staff_action(room.mem[wizard.action()], hand) {
                        attack_frames += 1;
                    }
                    if room.mem[enemy.hits()] < 100 && first_hit.is_none() {
                        first_hit = Some(tick);
                    }
                    let now = room.particles("PATTACK");
                    if let Some(p) = now.first() {
                        if prior != Some(p.ptr()) {
                            events.push(tick);
                            prior = Some(p.ptr());
                        }
                    }
                }
                println!("staff={staff} small={small} hand={hand} action={action} reload={reload} frames={attack_frames} particle={events:?} hit={first_hit:?} hp={}", room.mem[enemy.hits()]);
                assert_eq!(attack_frames, 25);
                assert!(events.len() <= 1, "attack must not spawn twice");
                // Both baseline and candidate use the same attack script, damage and reload.
                assert_eq!(first_hit, Some(11), "the visible contact occurs at the physical hit");
                assert_eq!(
                    room.mem[enemy.hits()],
                    [95, 94, 93, 93, 93][(staff - 360) as usize],
                    "same damage as original attack"
                );
                assert_eq!(room.mem[wizard.action()], ACTION_STAND);
            }
        }
    }
}

#[test]
fn staff_motion_leaves_the_ordinary_mace_attack_unchanged() {
    let mut room = TestRoom::new();
    let soldier = room.spawn_player([0.0, 0.0], 0);
    room.mem[soldier.strength()] = 50;
    room.mem[soldier.dexterity()] = 10;
    room.equip(soldier, 1, 208); // ITEM_MACE
    room.run(5);
    room.press(soldier, 1);
    assert_eq!(room.mem[soldier.action()], 11); // ACTION_BASH_RIGHT
    assert_eq!(room.call("CLASSES.CANCARRY", &[soldier.ptr() as i32, 360]), 0);
}
