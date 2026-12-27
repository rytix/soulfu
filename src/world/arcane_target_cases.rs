// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.
//! Native spell scripts on each release-based page, with explicit confirmation.
use super::test_room::TestRoom;
use crate::prelude::*;

const TARGETED: [(u16, u8); 13] = [
    (236, 0),
    (240, 1),
    (241, 4),
    (246, 6),
    (247, 2),
    (248, 6),
    (249, 4),
    (250, 3),
    (251, 6),
    (252, 6),
    (253, 6),
    (254, 6),
    (255, 6),
];

fn player(room: &mut TestRoom, spell: u16) -> Character {
    let ch = room.spawn_player([0.0, -8.0], 1);
    let n = ch.number() as i32;
    room.mem[ch.intelligence()] = 50;
    room.mem[ch.mana_max()] = 60;
    room.mem[ch.mana()] = 60;
    room.input.player_device_controls_active[0] = 1;
    room.display.map_side_xy = [1.0, 0.0];
    assert!(room.arcane_set(n, 2, spell as i32));
    assert!(room.arcane_set(n, 17, spell as i32));
    ch
}

fn step(room: &mut TestRoom) {
    room.character_local_player_control();
    room.run(1);
}

fn press(room: &mut TestRoom) {
    // Exercise each registered native page directly; integrated physical action tests
    // exercise the mage-mode gesture layer separately, including one/two/four players.
    let ch = Character::nth(room.mem.u16(LOCAL_PLAYER_CHARACTER) as u32);
    let spell = room.arcane_get(ch.number() as i32, 17) as u16;
    assert!(room.arcane_target_click(ch, 2, spell));
    step(room);
}

fn release(room: &mut TestRoom) {
    room.input.player_device_button_unpressed[0][2] = true;
    step(room);
}

#[test]
fn all_thirteen_targeted_pages_preview_cancel_and_confirm_without_double_charge() {
    for (spell, cost) in TARGETED {
        let mut room = TestRoom::new();
        let ch = player(&mut room, spell);
        if matches!(spell, 241 | 254 | 255) {
            // The native item enchantment uses the target's held legacy weapon.
            room.equip(ch, 1, 136);
        }
        if spell == 236 {
            room.mem[ch.enchant_flags()] |= 64;
        }
        let foe =
            if matches!(spell, 247 | 253) { Some(room.spawn("CRAT", [8.0, -8.0], TEAM_MONSTER, 0)) } else { None };
        if let Some(foe) = foe {
            room.mem.set(foe.invincible_timer(), 0);
            room.mem.set(foe.ai_timer(), 600);
        }
        let mana = room.mem[ch.mana()];
        let flags = room.mem[ch.enchant_flags()];
        let held = room.mem.item(ch.weapon(1));
        let place = room.place(ch);
        press(&mut room);
        assert!(room.arcane_target_active(ch), "spell {spell}: prepare");
        assert_eq!(room.mem[ch.mana()], mana, "spell {spell}: first click");
        release(&mut room);
        assert!(room.arcane_target_active(ch), "spell {spell}: release is not confirm");
        room.arcane_target_cancel(ch);
        assert!(!room.arcane_target_active(ch), "spell {spell}: cancelled");
        assert_eq!(room.mem[ch.mana()], mana, "spell {spell}: cancellation cost");
        assert_eq!(room.mem[ch.enchant_flags()], flags, "spell {spell}: cancellation effect");
        assert_eq!(room.mem.item(ch.weapon(1)), held, "spell {spell}: cancellation item");
        assert_eq!(room.place(ch), place, "spell {spell}: cancellation movement");

        // Another physical click starts a fresh target. The native cursor is
        // centred over self for buffs/brand; move it eight feet for an enemy or XY spell.
        press(&mut room);
        assert!(room.arcane_target_active(ch), "spell {spell}: fresh cursor");
        if matches!(spell, 240 | 247 | 248 | 250 | 253) {
            room.mem[ch.last_waypoint()] = 168;
            room.mem[ch.next_waypoint()] = 128;
        }
        release(&mut room);
        assert_eq!(room.mem[ch.mana()], mana, "spell {spell}: preview before confirm");
        if let Some(foe) = foe {
            assert_eq!(room.mem.get(ch.target()), foe.number(), "spell {spell}: enemy selected");
        }
        press(&mut room);
        assert!(!room.arcane_target_active(ch), "spell {spell}: confirmation closes reticle");
        assert_eq!(room.mem[ch.mana()], mana.saturating_sub(cost), "spell {spell}: one valid charge");
        if spell == 236 {
            assert_eq!(room.mem[ch.enchant_flags()] & 64, 0, "explicit self-disenchant");
        }
        if spell == 240 {
            assert_ne!(room.place(ch), place);
        }
        release(&mut room);
        assert_eq!(room.mem[ch.mana()], mana.saturating_sub(cost), "spell {spell}: second release cannot charge again");
    }
}

#[test]
fn invalid_ground_for_three_xy_pages_is_free() {
    for spell in [240, 248, 250] {
        let mut room = TestRoom::new();
        let ch = player(&mut room, spell);
        room.set_floor(-24.0, |x, y| (x - 12.0).abs() < 6.0 && (y + 8.0).abs() < 6.0);
        let place = room.place(ch);
        let mana = room.mem[ch.mana()];
        press(&mut room);
        assert!(room.arcane_target_active(ch));
        // The native targeting cursor has no problem looking at a pit;
        // the commit must nevertheless reject the invalid destination before charging.
        room.mem[ch.last_waypoint()] = 188;
        room.mem[ch.next_waypoint()] = 128;
        release(&mut room);
        press(&mut room);
        assert_eq!(room.mem[ch.mana()], mana, "spell {spell}: invalid ground");
        assert_eq!(room.place(ch), place, "spell {spell}: invalid ground");
        assert_eq!(room.mem[ch.action()], ACTION_STAND, "spell {spell}: no cast animation");
        assert!(!room.arcane_target_active(ch));
    }
}
