// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Aiming at a place in the room, for what a player does to somebody else.
//!
//! An item opens it for a local player, who then moves the place instead of walking.  Letting go of the button
//! of the item confirms, and any other button cancels.  The item asks for the place and for what happened, and
//! draws what it wants, see `AIMING.SRC`.

use crate::prelude::*;

/// How far the place goes in a frame.
const SPEED: f32 = 0.70;
/// Sticks aren't always exactly in the middle.
const CENTER: f32 = 0.15;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum State {
    #[default]
    Aiming,
    Confirmed,
    Cancelled,
}

#[derive(Clone, Copy, Default)]
struct Aim {
    character: u16,
    /// The button that has the item, and the item.  It's over when that isn't there anymore.
    button: u8,
    item: u16,
    /// What the character had when it began.  Being hurt cancels.
    hits: u8,
    range: f32,
    /// From the character to the place
    offset: [f32; 2],
    is_moving: bool,
    /// Players are asked more often than once in a frame, if the computer is fast
    moved: Option<u32>,
    state: State,
    /// The frame when it was confirmed or cancelled.  It stays as it is until the script asks.
    ended: u32,
}

impl Aim {
    fn move_by(&mut self, direction: [f32; 2]) {
        self.is_moving = direction[X] * direction[X] + direction[Y] * direction[Y] > CENTER * CENTER;
        if self.is_moving {
            self.put([X, Y].map(|i| self.offset[i] + direction[i] * SPEED));
        }
    }

    fn put(&mut self, offset: [f32; 2]) {
        let distance = (offset[X] * offset[X] + offset[Y] * offset[Y]).sqrt();
        let scale = if distance > self.range { self.range / distance } else { 1.0 };
        self.offset = offset.map(|value| value * scale);
    }

    fn end(&mut self, state: State, frame: u32) {
        if self.state == State::Aiming {
            (self.state, self.ended) = (state, frame);
        }
    }

    /// `pressed` and `let_go` are what the player just did with each button.
    fn use_buttons(&mut self, pressed: [bool; 4], let_go: [bool; 4], frame: u32) {
        let own = self.button as usize;
        if (0..4).any(|button| button != own && pressed[button]) {
            self.end(State::Cancelled, frame);
        }
        if let_go[own] {
            self.end(State::Confirmed, frame);
        }
    }
}

#[derive(Default)]
pub struct AimState {
    /// One for each local player
    aims: [Option<Aim>; MAX_LOCAL_PLAYER as usize],
}

impl Game {
    /// Moves the place that a local player aims at.  Returns false if there is none, and otherwise the player
    /// can't walk or do something else.
    pub fn aim_update(&mut self, player: usize, ch: Character) -> bool {
        let Some(mut aim) = self.aim.aims[player] else { return false };
        let frame = self.engine.main_game_frame;
        let is_ignored = aim.state != State::Aiming && frame > aim.ended + 1;
        let has_item = self.mem.item(ch.weapon(aim.button as u32)) == aim.item;
        if aim.character != ch.number() || is_ignored || !has_item || self.mem[ch.hits()] == 0 {
            self.aim_close(player);
            return false;
        }

        if !self.character_is_free(ch) || self.mem[ch.hits()] < aim.hits {
            aim.end(State::Cancelled, frame);
        }
        let mouse_profile = self.effective_mouse_profile(player);
        if mouse_profile && aim.state == State::Aiming {
            // Update the cursor point even on its release frame, before confirmation.
            if let Some(point) = self.mouse_floor_target(player) {
                let from = [self.mem.get(ch.x()), self.mem.get(ch.y())];
                let old = aim.offset;
                aim.put([point[0] - from[0], point[1] - from[1]]);
                aim.is_moving = (aim.offset[0] - old[0]).hypot(aim.offset[1] - old[1]) > 0.01;
                aim.moved = Some(frame);
            } else {
                aim.is_moving = false;
                // Don't confirm a stale place when the pointer leaves its viewport,
                // crosses a window or is being used for camera motion.
                if self.input.player_device_button_unpressed[player][aim.button as usize] {
                    aim.end(State::Cancelled, frame);
                }
            }
        }
        let pressed = std::mem::take(&mut self.input.player_device_button_pressed[player]);
        aim.use_buttons(
            std::array::from_fn(|button| pressed[button]),
            std::array::from_fn(|button| self.input.player_device_button_unpressed[player][button]),
            frame,
        );
        if !mouse_profile && aim.state == State::Aiming && aim.moved != Some(frame) {
            aim.moved = Some(frame);
            // Up is where the camera looks
            let [x, y] = self.input.player_device_xy[player];
            let side = if self.remote_actor_valid(player){[1.,0.]}else{self.player_side(player)};
            aim.move_by([x * side[X] - y * side[Y], x * side[Y] + y * side[X]]);
        }
        self.aim.aims[player] = Some(aim);
        true
    }

    /// The characters that are really aiming with this item now. A pending
    /// aim in a slot from an old local party must not freeze an animal whose
    /// new owner happens to have inherited the old character number.
    pub fn aim_users(&self, item: u16) -> impl Iterator<Item = Character> + '_ {
        self.aim.aims.iter().enumerate().filter_map(move |(player, aim)| {
            let aim = aim.as_ref()?;
            let number = self.mem.u16(LOCAL_PLAYER_CHARACTER + player as u32 * 2);
            if aim.item != item || number != aim.character || number >= MAX_CHARACTER
                || self.object.main_character_on[number as usize] == 0
                || aim.state == State::Cancelled
                || (aim.state == State::Confirmed && self.engine.main_game_frame > aim.ended.saturating_add(1))
            { return None; }
            let ch = Character::nth(u32::from(number));
            (self.mem[ch.hits()] > 0 && self.mem.item(ch.weapon(u32::from(aim.button))) == item).then_some(ch)
        })
    }

    /// A consumed targeted ability cannot retain a ring in another slot or
    /// hold a newly captured companion. Only the specified character/item
    /// is cleared; another player's actual aim and other abilities survive.
    pub(crate) fn aim_finish_item(&mut self, ch: Character, item: u16) {
        for aim in &mut self.aim.aims {
            if aim.is_some_and(|aim| aim.character == ch.number() && aim.item == item) {
                *aim = None;
            }
        }
    }

    /// The button of the item that a player aims with.
    pub fn aim_button(&self, player: usize) -> Option<usize> {
        self.aim.aims[player].filter(|aim| aim.state == State::Aiming).map(|aim| aim.button as usize)
    }

    pub fn aim_close(&mut self, player: usize) {
        self.aim.aims[player] = None;
    }

    /// Whether the character stands or walks, and nothing else.
    pub fn character_is_free(&self, ch: Character) -> bool {
        matches!(self.mem[ch.action()], ACTION_STAND | ACTION_WALK)
            && self.mem[ch.hits()] > 0
            && self.mem.get(ch.mount()) >= MAX_CHARACTER
            && self.mem.get(ch.petrify_timer()) == 0
    }
}

// ---- what the scripts ask for

const AIM_STATE: i32 = 0;
const AIM_RANGE: i32 = 1;
const AIM_X: i32 = 2;
const AIM_Y: i32 = 3;
const AIM_MOVING: i32 = 4;

impl Game {
    /// `AIM_RANGE` opens it, for the item and the button that the character is told about now, and 0 closes it.
    /// Everything about places is in thousandths.
    pub fn aim_set(&mut self, character: i32, what: i32, value: i32) {
        let Some(player) = self.character_player(character) else { return };
        let ch = Character::nth(character as u32);
        let value = value as f32 * 0.001;
        let place = [ch.x(), ch.y()].map(|field| self.mem.get(field));
        match what {
            AIM_RANGE if value <= 0.0 => self.aim_close(player),
            AIM_RANGE => {
                let button = self.mem[ch.event()] & 3;
                self.aim.aims[player] = Some(Aim {
                    character: ch.number(),
                    button,
                    item: self.mem.item(ch.weapon(button as u32)),
                    hits: self.mem[ch.hits()],
                    range: value,
                    ..Default::default()
                });
            }
            AIM_X | AIM_Y => {
                if let Some(aim) = &mut self.aim.aims[player] {
                    let i = if what == AIM_X { X } else { Y };
                    let mut offset = aim.offset;
                    offset[i] = value - place[i];
                    aim.put(offset);
                }
            }
            _ => log!("ERROR:  A script wanted to change {what} of where a player aims"),
        }
    }

    /// 0 for everything if the character doesn't aim.
    pub fn aim_get(&self, character: i32, what: i32) -> i32 {
        let Some(player) = self.character_player(character) else { return 0 };
        let Some(aim) = &self.aim.aims[player] else { return 0 };
        let ch = Character::nth(character as u32);
        match what {
            AIM_STATE => aim.state as i32 + 1,
            AIM_RANGE => (aim.range * 1000.0) as i32,
            AIM_X => ((self.mem.get(ch.x()) + aim.offset[X]) * 1000.0) as i32,
            AIM_Y => ((self.mem.get(ch.y()) + aim.offset[Y]) * 1000.0) as i32,
            AIM_MOVING => aim.is_moving as i32,
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aim() -> Aim {
        Aim { button: 2, range: 6.0, ..Default::default() }
    }

    fn only(button: usize) -> [bool; 4] {
        std::array::from_fn(|i| i == button)
    }

    #[test]
    fn it_stays_in_range() {
        let mut aim = aim();
        (0..5).for_each(|_| aim.move_by([1.0, 0.0]));
        assert!((aim.offset[X] - 3.5).abs() < 0.001 && aim.is_moving);
        (0..50).for_each(|_| aim.move_by([1.0, 1.0]));
        let [x, y] = aim.offset;
        assert!((x.hypot(y) - 6.0).abs() < 0.001, "{x} {y}");
        aim.move_by([0.1, 0.0]);
        assert!(!aim.is_moving && aim.offset == [x, y], "that's only a stick that isn't in the middle");
    }

    #[test]
    fn its_own_button_confirms_and_others_cancel() {
        let mut aim = aim();
        aim.use_buttons(only(2), [false; 4], 1);
        aim.use_buttons([false; 4], only(1), 2);
        assert_eq!(aim.state, State::Aiming, "somebody let go of what was pressed before");
        let mut other = aim;
        aim.use_buttons([false; 4], only(2), 3);
        assert_eq!((aim.state, aim.ended), (State::Confirmed, 3));
        other.use_buttons(only(0), only(2), 3);
        assert_eq!(other.state, State::Cancelled);
        other.use_buttons([false; 4], only(2), 4);
        assert_eq!((other.state, other.ended), (State::Cancelled, 3));
    }
}
