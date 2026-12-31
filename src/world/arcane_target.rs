// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.
//! Two-click aiming for learned Wizard pages, without changing ordinary orbs.
use crate::prelude::*;
use crate::script::interpreter::MODEL_LEFT_FILE;

/// Pages that preview in Event and cast in Unpressed.
/// Frost Nova is instant; Astral Judgment requires an enemy.
pub fn targeted_spell(id: u16) -> bool {
    matches!(id, 236 | 240 | 241 | 246..=254 | 375)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pending {
    button: u8,
    item: u16,
    hits: u8,
    started: u32,
    previewed: Option<u32>,
}

/// This is transient UI state. It is deliberately not encoded in a saved journal.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Targeting {
    pending: Option<Pending>,
    confirming: bool,
}

impl Game {
    pub fn arcane_target_active(&self, ch: Character) -> bool {
        self.arcane.0[ch.number() as usize].targeting.pending.is_some()
    }

    /// True only during the synchronous final item callback, never a physical release.
    pub fn arcane_target_confirming(&self, ch: Character) -> bool {
        self.arcane.0[ch.number() as usize].targeting.confirming
    }

    fn target_valid(&self, ch: Character, pending: Pending) -> bool {
        let n = ch.number() as i32;
        let Some(player) = self.character_player(n) else { return false };
        self.object.main_character_on[ch.number() as usize] != 0
            && self.mem[ch.class()] == 1
            && self.mem[ch.hits()] > 0
            && self.mem[ch.hits()] >= pending.hits
            && self.mem.get(ch.petrify_timer()) == 0
            && [ACTION_STAND, ACTION_WALK, ACTION_JUMP, ACTION_DOUBLE as u8].contains(&self.mem[ch.action()])
            && self.mem.get(ch.mount()) >= MAX_CHARACTER
            && !self.menu.is_busy(player)
            && self.wheel_get(n, 0) == 0
            && self.arcane_get(n, 15 + pending.button as i32) == pending.item as i32
    }

    /// Clear native enchantment cursor state without firing the Unpressed callback.
    /// Ordinary orbs and other classes are unaffected unless a learned page was actually aiming.
    pub fn arcane_target_cancel(&mut self, ch: Character) {
        let state = &mut self.arcane.0[ch.number() as usize].targeting;
        if state.pending.take().is_some() {
            state.confirming = false;
            self.clear_target_cursor(ch, true);
        }
    }

    fn clear_target_cursor(&mut self, ch: Character, cancel: bool) {
        self.mem[ch.other_flags()] &= !(OTHER_FLAG_ENCHANT_CENTER | OTHER_FLAG_ENCHANT_MOVED) as u8;
        self.mem[ch.last_waypoint()] = 128;
        self.mem[ch.next_waypoint()] = 128;
        if cancel {
            self.mem.set(ch.target(), MAX_CHARACTER);
        }
        self.mem.set(ch.goto_x(), self.mem.get(ch.x()));
        self.mem.set(ch.goto_y(), self.mem.get(ch.y()));
    }

    /// The gesture layer calls this only on a new click/tap, never on held or released frames.
    /// Returns true if it consumed the gesture. A different button cancels instead of attacking.
    pub fn arcane_target_click(&mut self, ch: Character, button: u8, item: u16) -> bool {
        if button >= 4 || self.mem[ch.class()] != 1 {
            return false;
        }
        let n = ch.number() as usize;
        if let Some(pending) = self.arcane.0[n].targeting.pending {
            if button != pending.button || item != pending.item || !self.target_valid(ch, pending) {
                self.arcane_target_cancel(ch);
                return true;
            }
            // A single physical frame cannot prepare and confirm the same spell.
            if pending.started == self.engine.main_game_frame {
                return true;
            }
            // A cursor that did not open cannot be confirmed.
            if self.mem[ch.other_flags()] & OTHER_FLAG_ENCHANT_CENTER as u8 == 0 {
                self.arcane_target_cancel(ch);
                return true;
            }
            // The last preview may have happened before the latest pointer movement.
            if let Some(player) = self.character_player(n as i32) {
                if self.input.mouse_keyboard_profile[player] {
                    if self.mouse_floor_target(player).is_none() {
                        self.arcane_target_cancel(ch);
                        return true;
                    }
                    self.arcane_target_preview(ch);
                    if !self.arcane_target_active(ch) {
                        return true;
                    }
                }
            }
            let target = self.mem.get(ch.target());
            if target < MAX_CHARACTER && self.object.main_character_on[target as usize] == 0 {
                self.arcane_target_cancel(ch);
                return true;
            }
            self.arcane.0[n].targeting.pending = None;
            self.arcane.0[n].targeting.confirming = true;
            self.arcane_target_callback(ch, pending, FAST_FUNCTION_UNPRESSED);
            self.arcane.0[n].targeting.confirming = false;
            self.clear_target_cursor(ch, false);
            return true;
        }

        if !targeted_spell(item) {
            return false;
        }
        let pending =
            Pending { button, item, hits: self.mem[ch.hits()], started: self.engine.main_game_frame, previewed: None };
        if self.target_valid(ch, pending) {
            // Do not inherit cursor coordinates from a previous item or player.
            self.clear_target_cursor(ch, true);
            self.arcane.0[n].targeting.pending = Some(pending);
            self.arcane_target_preview(ch);
        }
        true
    }

    /// Call also from the active/inactive controls path, even if petrification
    /// prevents character movement this frame.
    pub fn arcane_target_validate(&mut self, ch: Character) {
        let pending = self.arcane.0[ch.number() as usize].targeting.pending;
        if pending.is_some_and(|p| !self.target_valid(ch, p)) {
            self.arcane_target_cancel(ch)
        }
    }
    /// Run after this frame's gotoxy/physical button handling, before character movement.
    /// ENCHANT.Event handles the native reticle, movement and target snapping without casting.
    /// It must not run twice in a game frame.
    pub fn arcane_target_preview(&mut self, ch: Character) {
        let n = ch.number() as usize;
        let Some(mut pending) = self.arcane.0[n].targeting.pending else { return };
        if !self.target_valid(ch, pending) {
            self.arcane_target_cancel(ch);
            return;
        }
        let frame = self.engine.main_game_frame;
        if pending.previewed == Some(frame) {
            return;
        }
        pending.previewed = Some(frame);
        self.arcane.0[n].targeting.pending = Some(pending);
        if let Some(player) = self.character_player(n as i32) {
            if self.input.mouse_keyboard_profile[player] {
                let Some([x, y]) = self.mouse_floor_target(player) else {
                    // A mouse outside the owner's image cannot choose a new target.
                    // The confirmation path cancels instead of casting at the stale one.
                    if self.mem[ch.other_flags()] & OTHER_FLAG_ENCHANT_CENTER as u8 != 0 {
                        return;
                    }
                    self.arcane_target_cancel(ch);
                    return;
                };
                let from = [self.mem.get(ch.x()), self.mem.get(ch.y())];
                // ENCHANT.SRC uses byte offsets with a 128 center and five units/foot;
                // the native range limit is 120 units (24 feet). Do not bypass its
                // first-event stats/action validation or its wall/target checks.
                let offset = [(x - from[0]) * 5.0, (y - from[1]) * 5.0];
                let distance = offset[0].hypot(offset[1]);
                let scale = if distance > 120.0 { 120.0 / distance } else { 1.0 };
                if self.mem[ch.other_flags()] & OTHER_FLAG_ENCHANT_CENTER as u8 != 0 {
                    self.mem[ch.last_waypoint()] = (128.0 + offset[0] * scale).round() as u8;
                    self.mem[ch.next_waypoint()] = (128.0 + offset[1] * scale).round() as u8;
                }
                // Native preview still handles position validity and target snapping.
                self.mem.set(ch.goto_x(), from[0]);
                self.mem.set(ch.goto_y(), from[1]);
            }
        }
        self.arcane_target_callback(ch, pending, FAST_FUNCTION_EVENT);
        // A rejected spell (statistics, action, mana) never opened the aiming cursor.
        if self.mem[ch.other_flags()] & OTHER_FLAG_ENCHANT_CENTER as u8 == 0 {
            self.arcane_target_cancel(ch);
        }
    }

    fn arcane_target_callback(&mut self, ch: Character, pending: Pending, function: u32) {
        // A preview can run outside a script. Set the calling character and item grip
        // explicitly, and restore the caller's globals after the native callback.
        let (object, item, grip, event, handled) = (
            self.script.current_object_data,
            self.item.global_item_index,
            self.item.weapon_setup_grip,
            self.mem[ch.event()],
            self.engine.global_button_handled,
        );
        self.script.current_object_data = ch.ptr();
        self.item.weapon_setup_grip = (MODEL_LEFT_FILE + 24 * i32::from(pending.button)) as u16;
        self.mem[ch.event()] = pending.button | if function == FAST_FUNCTION_UNPRESSED { 8 } else { 0 };
        self.item_run_function(pending.item, function);
        self.mem[ch.event()] = event;
        self.item.weapon_setup_grip = grip;
        self.item.global_item_index = item;
        self.script.current_object_data = object;
        self.engine.global_button_handled = handled;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_thirteen_release_based_pages_are_targeted() {
        let actual: Vec<_> = (232..=255).chain(370..=375).filter(|&id| targeted_spell(id)).collect();
        assert_eq!(actual, [236, 240, 241, 246, 247, 248, 249, 250, 251, 252, 253, 254, 375]);
        assert!(!targeted_spell(360));
        assert!(!targeted_spell(365));
    }

    use crate::world::test_room::TestRoom;

    fn wizards(count: usize, spell: u16) -> (TestRoom, Vec<Character>) {
        let mut room = TestRoom::new();
        let mut chars = Vec::new();
        for player in 0..count {
            let x = (player as f32 - (count - 1) as f32 / 2.0) * 20.0;
            room.object.global_spawn_class = 1;
            let ch = room.spawn("CPLAYER", [x, -8.0], TEAM_GOOD, 0);
            room.mem.set_u16(LOCAL_PLAYER_CHARACTER + player as u32 * 2, ch.number());
            room.input.player_device_type[player] = PLAYER_DEVICE_KEYBOARD + player as u8;
            room.input.player_device_controls_active[player] = 1;
            room.mem[ch.intelligence()] = 50;
            room.mem[ch.mana_max()] = 50;
            room.mem[ch.mana()] = 50;
            let n = ch.number() as i32;
            assert!(room.arcane_set(n, 2, spell as i32));
            assert!(room.arcane_set(n, 17, spell as i32));
            assert!(room.arcane_set(n, 2, 232));
            assert!(room.arcane_set(n, 18, 232));
            room.press(ch, 1);
            room.engine.main_game_frame += super::super::arcane::STAFF_GESTURE_TICKS;
            room.arcane_controls(player, ch);
            room.release(ch, 1);
            assert_eq!(room.arcane_get(n, 5), 1);
            chars.push(ch);
        }
        room.display.map_side_xy = [1.0, 0.0];
        (room, chars)
    }

    fn frames(room: &mut TestRoom, count: u32) {
        for _ in 0..count {
            room.character_local_player_control();
            room.run(1);
        }
    }

    #[test]
    fn real_two_clicks_for_one_two_and_four_local_wizards() {
        for count in [1, 2, 4] {
            let (mut room, chars) = wizards(count, 240);
            let start: Vec<_> = chars.iter().map(|&ch| room.place(ch)).collect();
            for buttons in room.input.player_device_button_pressed.iter_mut().take(count) {
                buttons[2] = true;
            }
            frames(&mut room, 1);
            for &ch in &chars {
                assert!(room.arcane_target_active(ch));
                assert_eq!(room.mem[ch.mana()], 50);
            }
            for player in 0..count {
                room.input.player_device_button_unpressed[player][2] = true;
                room.input.player_device_xy[player] = [0.0, 1.0];
            }
            frames(&mut room, 7);
            for (i, &ch) in chars.iter().enumerate() {
                assert!(room.arcane_target_active(ch));
                assert_eq!(room.mem[ch.mana()], 50);
                assert_eq!(room.place(ch), start[i]);
                assert_ne!([room.mem[ch.last_waypoint()], room.mem[ch.next_waypoint()]], [128, 128]);
            }
            for player in 0..count {
                room.input.player_device_button_pressed[player][2] = true;
                room.input.player_device_xy[player] = [0.0, 0.0];
            }
            frames(&mut room, 1);
            let landed: Vec<_> = chars.iter().map(|&ch| room.place(ch)).collect();
            for (i, &ch) in chars.iter().enumerate() {
                assert!(!room.arcane_target_active(ch));
                assert_eq!(room.mem[ch.mana()], 49);
                let d = [landed[i][0] - start[i][0], landed[i][1] - start[i][1]];
                assert!(d[0] * d[0] + d[1] * d[1] > 16.0, "player {i}: {d:?}");
            }
            for buttons in room.input.player_device_button_unpressed.iter_mut().take(count) {
                buttons[2] = true;
            }
            frames(&mut room, 4);
            for (i, &ch) in chars.iter().enumerate() {
                assert_eq!(room.mem[ch.mana()], 49);
                assert_eq!(room.place(ch), landed[i]);
            }
        }
    }

    #[test]
    fn a_targeted_page_can_cancel_without_casting_or_spending() {
        let (mut room, chars) = wizards(1, 240);
        let ch = chars[0];
        let place = room.place(ch);
        room.input.player_device_button_pressed[0][2] = true;
        frames(&mut room, 1);
        room.input.player_device_button_unpressed[0][2] = true;
        room.input.player_device_xy[0] = [1.0, 0.0];
        frames(&mut room, 7);
        assert!(room.arcane_target_active(ch));
        // A different, ordinarily instant spell button cancels rather than firing.
        room.input.player_device_xy[0] = [0.0, 0.0];
        room.input.player_device_button_pressed[0][3] = true;
        frames(&mut room, 1);
        assert!(!room.arcane_target_active(ch));
        assert_eq!(room.mem[ch.mana()], 50);
        assert_eq!(room.place(ch), place);
        assert_eq!(room.mem[ch.other_flags()] & OTHER_FLAG_ENCHANT_CENTER as u8, 0);

        // The next click opens a fresh cursor. Losing health cancels it.
        room.input.player_device_button_unpressed[0][3] = true;
        room.input.player_device_button_pressed[0][2] = true;
        frames(&mut room, 1);
        assert!(room.arcane_target_active(ch));
        room.mem[ch.hits()] -= 1;
        room.arcane_target_validate(ch);
        assert!(!room.arcane_target_active(ch));
        assert_eq!(room.mem[ch.mana()], 50);
        // Physical release never fires the old learned spell.
        room.input.player_device_button_unpressed[0][2] = true;
        frames(&mut room, 1);
        assert_eq!(room.mem[ch.mana()], 50);
    }

    #[test]
    fn invalid_xy_confirmation_costs_nothing_and_instant_pages_stay_instant() {
        let (mut room, chars) = wizards(1, 240);
        let ch = chars[0];
        let place = room.place(ch);
        room.input.player_device_button_pressed[0][2] = true;
        frames(&mut room, 1);
        room.input.player_device_button_unpressed[0][2] = true;
        frames(&mut room, 1);
        room.input.player_device_button_pressed[0][2] = true;
        frames(&mut room, 1);
        // The centred target is inside Teleport's four-foot exclusion radius.
        assert!(!room.arcane_target_active(ch));
        assert_eq!(room.mem[ch.mana()], 50);
        assert_eq!(room.place(ch), place);
        room.input.player_device_button_unpressed[0][2] = true;
        frames(&mut room, 1);
        room.mem[ch.action()] = ACTION_STAND;
        room.input.player_device_button_pressed[0][3] = true;
        frames(&mut room, 1);
        assert_eq!(room.mem[ch.mana()], 49, "Magic Missile fires on first click");
        assert!(!room.arcane_target_active(ch));
    }

    #[test]
    fn legacy_teleport_retains_hold_and_release_for_allowed_class_and_rejects_mystic() {
        // The old physical Teleport orb (240) is still legal for generic
        // characters, but the approved Mystic kit now permits only its
        // physical enchantments and Runic Arts. Never route either through
        // the learned Wizard page cursor.
        for (class, allowed) in [(0, true), (5, false)] {
            let mut room = TestRoom::new();
            let ch = room.spawn_player([0.0, 0.0], class);
            room.equip(ch, 2, 240);
            room.mem[ch.intelligence()] = 50;
            room.mem[ch.mana_max()] = 50;
            room.mem[ch.mana()] = 50;
            assert_eq!(room.call_for(ch, "CLASSES.CANUSE", &[ch.ptr() as i32, 240]) != 0, allowed);
            room.input.player_device_controls_active[0] = 1;
            room.display.map_side_xy = [1.0, 0.0];
            room.input.player_device_button_pressed[0][2] = true;
            frames(&mut room, 1);
            room.input.player_device_xy[0] = [1.0, 0.0];
            frames(&mut room, 7);
            assert_eq!(room.mem[ch.mana()], 50, "holding never consumes mana");
            assert!(!room.arcane_target_active(ch));
            room.input.player_device_button_unpressed[0][2] = true;
            room.input.player_device_xy[0] = [0.0, 0.0];
            frames(&mut room, 1);
            assert_eq!(room.mem[ch.mana()], if allowed { 49 } else { 50 });
            assert!(!room.arcane_target_active(ch));
        }
    }
}
