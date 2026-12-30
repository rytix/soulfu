// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Game controllers.  The library `gilrs` finds them, and knows which button is where.

use gilrs::ev::filter::{axis_dpad_to_button, Filter};
use gilrs::{Axis, Button, GamepadId, Gilrs, GilrsBuilder};

/// Button numbers start at 1, in the order of an Xbox controller: A, B, X, Y, LB, RB, Back,
/// Start, left stick, right stick.  These act like buttons too:
pub const PAD_BUTTON_UP: u32 = 20;
pub const PAD_BUTTON_DOWN: u32 = 21;
pub const PAD_BUTTON_LEFT: u32 = 22;
pub const PAD_BUTTON_RIGHT: u32 = 23;
pub const PAD_BUTTON_LEFT_TRIGGER: u32 = 26;
pub const PAD_BUTTON_RIGHT_TRIGGER: u32 = 29;

pub const MAX_GAMEPAD: usize = 4;
/// How far a trigger has to be pulled, from 0.0 to 1.0.
const TRIGGER_LIMIT: f32 = 0.52;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gamepad {
    /// Bit 1 is button 1.
    pub buttons: u32,
    /// Stick positions from -1.0 to 1.0, where positive y is down.
    pub left: [f32; 2],
    pub right: [f32; 2],
}

/// The game's button numbers.  Other controllers have the same buttons in the same places, with
/// other names on them.
const GAMEPAD_BUTTONS: [(Button, u32); 14] = [
    (Button::South, 1),
    (Button::East, 2),
    (Button::West, 3),
    (Button::North, 4),
    (Button::LeftTrigger, 5),
    (Button::RightTrigger, 6),
    (Button::Select, 7),
    (Button::Start, 8),
    (Button::LeftThumb, 9),
    (Button::RightThumb, 10),
    (Button::DPadUp, PAD_BUTTON_UP),
    (Button::DPadDown, PAD_BUTTON_DOWN),
    (Button::DPadLeft, PAD_BUTTON_LEFT),
    (Button::DPadRight, PAD_BUTTON_RIGHT),
];

/// Who has which controller.
pub struct Gamepads {
    system: Gilrs,
    players: Players<GamepadId>,
}

type Players<T> = [Option<T>; MAX_GAMEPAD];

impl Gamepads {
    pub fn new() -> Result<Gamepads, String> {
        // The game decides by itself how far a stick has to be moved
        let builder = GilrsBuilder::new().with_default_filters(false).set_update_state(false);
        let system = builder.build().map_err(|e| e.to_string())?;
        Ok(Gamepads { system, players: Players::default() })
    }

    pub fn read(&mut self) -> [Option<Gamepad>; MAX_GAMEPAD] {
        while let Some(event) = self.system.next_event().filter_ev(&axis_dpad_to_button, &mut self.system) {
            self.system.update(&event);
        }
        let connected: Vec<_> = self.system.gamepads().map(|(id, _)| id).collect();
        assign(&mut self.players, &connected);
        self.players.map(|id| {
            let pad = self.system.connected_gamepad(id?)?;
            let pulled = |button| pad.button_data(button).map_or(0.0, |data| data.value());
            Some(gamepad(|button| pad.is_pressed(button), pulled, |axis| pad.value(axis)))
        })
    }
}

/// Players keep their controller if somebody else's is unplugged.  A new one goes to the first who
/// has none.
fn assign<T: Copy + PartialEq>(players: &mut Players<T>, connected: &[T]) {
    for player in players.iter_mut() {
        *player = player.filter(|pad| connected.contains(pad));
    }
    for pad in connected {
        if !players.contains(&Some(*pad)) {
            if let Some(free) = players.iter_mut().find(|player| player.is_none()) {
                *free = Some(*pad);
            }
        }
    }
}

/// `pulled` is for the triggers, which count as buttons.
fn gamepad(pressed: impl Fn(Button) -> bool, pulled: impl Fn(Button) -> f32, axis: impl Fn(Axis) -> f32) -> Gamepad {
    let mut buttons = 0;
    for (button, number) in GAMEPAD_BUTTONS {
        buttons |= (pressed(button) as u32) << number;
    }
    buttons |= ((pulled(Button::LeftTrigger2) > TRIGGER_LIMIT) as u32) << PAD_BUTTON_LEFT_TRIGGER;
    buttons |= ((pulled(Button::RightTrigger2) > TRIGGER_LIMIT) as u32) << PAD_BUTTON_RIGHT_TRIGGER;
    // The library has positive y at the top
    Gamepad {
        buttons,
        left: [axis(Axis::LeftStickX), -axis(Axis::LeftStickY)],
        right: [axis(Axis::RightStickX), -axis(Axis::RightStickY)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gamepads_are_translated() {
        let pressed = |button| matches!(button, Button::South | Button::Start | Button::DPadLeft);
        let pulled = |button| if button == Button::RightTrigger2 { 1.0 } else { 0.5 };
        let axis = |axis| match axis {
            Axis::LeftStickY => 1.0,
            Axis::RightStickX => 0.5,
            _ => 0.0,
        };
        let buttons = 1 << 1 | 1 << 8 | 1 << PAD_BUTTON_LEFT | 1 << PAD_BUTTON_RIGHT_TRIGGER;
        assert_eq!(gamepad(pressed, pulled, axis), Gamepad { buttons, left: [0.0, -1.0], right: [0.5, 0.0] });
    }

    #[test]
    fn players_keep_their_gamepads() {
        let mut players = Players::default();
        assign(&mut players, &[1, 2]);
        assert_eq!(players, [Some(1), Some(2), None, None]);
        assign(&mut players, &[2]);
        assert_eq!(players, [None, Some(2), None, None]);
        assign(&mut players, &[2, 3]);
        assert_eq!(players, [Some(3), Some(2), None, None]);
        assign(&mut players, &[2, 3, 4, 5, 6]);
        assert_eq!(players, [Some(3), Some(2), Some(4), Some(5)]);
    }
}
