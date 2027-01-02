// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Wheels, to pick one of many things while a button is held.
//!
//! Scripts open one for a local player when a button is pressed, draw it, and ask what was picked when the
//! button is let go.  Sector 1 is at the top, and the others follow clockwise.  0 is the center: nothing.

use crate::prelude::*;

/// How far the stick or the mouse has to be from the center, compared to all the way.
const CENTER: f32 = 0.25;
/// Sectors keep what they have until it's this far from their middle.  Half a sector would be the border, and
/// without the rest the wheel would jump between two of them.
const HOLD: f32 = 0.58;
/// A key that is held goes to the next sector after this many frames, and then faster.
const FIRST_STEP: u32 = 22;
const NEXT_STEP: u32 = 9;
/// From the middle of the wheel to where the mouse is all the way, in units of the window that shows it.
const MOUSE_RADIUS: f32 = 21.0;

/// What a player does with it in a frame.
#[derive(Clone, Copy)]
enum Aim {
    Stick([f32; 2]),
    /// The keys for walking, and the place of the mouse compared to the wheel
    Keyboard([f32; 2], [f32; 2]),
}

#[derive(Clone, Copy, Default)]
struct Wheel {
    character: u16,
    /// The button that opened it
    button: u8,
    sectors: u8,
    sector: u8,
    /// It was picked by something else, so aiming does nothing
    is_locked: bool,
    /// The frame when the button was let go.  It stays as it is until the script asks.
    let_go: Option<u32>,
    mouse: Option<[f32; 2]>,
    /// The key that is held: -1 for left and 1 for right
    direction: i32,
    dpad_navigation: bool,
    next_step: u32,
    /// Until this frame nobody sees it, and the player still walks.  Who lets go before that only tapped the button.
    shown_at: u32,
}

impl Wheel {
    fn is_hidden(&self, frame: u32) -> bool {
        self.let_go.unwrap_or(frame) < self.shown_at
    }

    fn aim(&mut self, aim: Aim, frame: u32) {
        if self.is_locked || self.let_go.is_some() {
            return;
        }
        match aim {
            Aim::Stick(place) => self.point_to(place.map(whole_stick)),
            Aim::Keyboard(keys, mouse) => {
                // It doesn't pick what happens to be below the mouse when it opens
                if self.mouse.is_some_and(|before| before != mouse) {
                    self.point_to(mouse);
                }
                self.mouse = Some(mouse);
                self.step(keys, frame);
            }
        }
    }

    /// Picks the sector in this direction.  Down is positive.
    fn point_to(&mut self, [x, y]: [f32; 2]) {
        if (x * x + y * y).sqrt() < CENTER {
            self.sector = 0;
            return;
        }
        let sectors = self.sectors as f32;
        let place = (x.atan2(-y) / (2.0 * PI) * sectors).rem_euclid(sectors);
        let distance = (place - (self.sector as f32 - 1.0)).abs();
        if self.sector == 0 || distance.min(sectors - distance) > HOLD {
            self.sector = (place + 0.5) as u8 % self.sectors + 1;
        }
    }

    /// Left and right go around, up is the first one, and down is none.
    fn step(&mut self, [x, y]: [f32; 2], frame: u32) {
        let direction = if y.abs() > 0.5 { 0 } else { (x > 0.5) as i32 - (x < -0.5) as i32 };
        if y.abs() > 0.5 {
            self.sector = (y < 0.0) as u8;
        }
        let is_new = direction != self.direction;
        if direction != 0 && (is_new || frame >= self.next_step) {
            let before = if self.sector == 0 { (direction < 0) as i32 } else { self.sector as i32 };
            self.sector = (before - 1 + direction).rem_euclid(self.sectors as i32) as u8 + 1;
            self.next_step = frame + if is_new { FIRST_STEP } else { NEXT_STEP };
        }
        self.direction = direction;
    }
}

/// Sticks do nothing near their center, in each direction.  Without this it would be hard to point between two
/// directions.
fn whole_stick(value: f32) -> f32 {
    if value == 0.0 {
        0.0
    } else {
        value * (1.0 - JOY_STICK_TOLERANCE) + value.signum() * JOY_STICK_TOLERANCE
    }
}

/// Where a wheel is on the screen, and how big its units are.  Everybody has a corner.
fn layout(corner: usize, [width, height]: [f32; 2]) -> ([f32; 2], f32) {
    let unit = f32::min(3.6, width / 58.0);
    let x = if corner & 1 == 0 { 14.0 * unit } else { width - 14.0 * unit };
    let y = if corner < 2 { 17.0 * unit } else { height - 34.0 - 17.0 * unit };
    ([x, y], unit)
}

#[derive(Default)]
pub struct WheelState {
    /// One for each local player
    wheels: [Option<Wheel>; MAX_LOCAL_PLAYER as usize],
}

impl Game {
    /// Points the wheel of a local player.  Returns false if there is none or if it's hidden, and otherwise the
    /// player can't walk.
    pub fn wheel_update(&mut self, player: usize, ch: Character) -> bool {
        let Some(mut wheel) = self.wheel.wheels[player] else { return false };
        let frame = self.engine.main_game_frame;
        let is_alone = self.mem.get(ch.mount()) >= MAX_CHARACTER && self.mem.get(ch.petrify_timer()) == 0;
        let is_ignored = wheel.let_go.is_some_and(|let_go| frame > let_go + 1);
        if wheel.character != ch.number() || self.mem[ch.hits()] == 0 || !is_alone || is_ignored {
            self.wheel_close(player);
            return false;
        }

        let input = self.input.player_device_xy[player];
        let mut dpad = None;
        if (matches!(self.mem[ch.class()], 1 | 5) && wheel.sectors == 5 || self.mem[ch.class()]==7 && wheel.sectors==3)
            && self.input.player_device_type[player] >= PLAYER_DEVICE_JOYSTICK_1
        {
            let pad = (self.input.player_device_type[player] - PLAYER_DEVICE_JOYSTICK_1) as usize;
            let buttons = &self.input.joystick_button_down[pad];
            let direction =
                [i32::from(buttons[23]) - i32::from(buttons[22]), i32::from(buttons[21]) - i32::from(buttons[20])];
            if direction != [0, 0] {
                wheel.dpad_navigation = true;
            } else if input[0].abs() > 0.25 || input[1].abs() > 0.25 {
                wheel.dpad_navigation = false;
            }
            if wheel.dpad_navigation {
                dpad = Some(direction.map(|value| value as f32));
            }
        }
        let aim = if let Some(aim)=self.network_remote_wheel_aim(player){Aim::Stick(aim)}else if self.input.player_device_type[player] == PLAYER_DEVICE_KEYBOARD {
            let (([x, y], unit), mouse) = self.wheel_layout(player);
            Aim::Keyboard(input, [mouse[X] - x, mouse[Y] - y].map(|value| value / (unit * MOUSE_RADIUS)))
        } else {
            Aim::Stick(input)
        };
        if frame >= wheel.shown_at {
            if let Some(direction) = dpad.filter(|_| !wheel.is_locked) {
                wheel.step(direction, frame);
            } else {
                wheel.aim(aim, frame);
            }
        }
        if self.mem[ch.class()] != 1 && self.input.player_device_button_unpressed[player][wheel.button as usize] {
            wheel.let_go = wheel.let_go.or(Some(frame));
        }
        self.wheel.wheels[player] = Some(wheel);
        !wheel.is_hidden(frame)
    }

    /// Where the wheel of a player is, and the mouse.  With a part of the screen for each, all are in the same
    /// corner of it.
    fn wheel_layout(&self, player: usize) -> (([f32; 2], f32), [f32; 2]) {
        let (size, mouse) = self.player_screen(player);
        (layout(if self.split.is_on() { 0 } else { player }, size), mouse)
    }

    /// The button that is held, while the player sees a wheel.
    pub fn wheel_button(&self, player: usize) -> Option<usize> {
        let wheel = self.wheel.wheels[player]?;
        (!wheel.is_hidden(self.engine.main_game_frame)).then_some(wheel.button as usize)
    }

    pub fn wheel_close(&mut self, player: usize) {
        self.wheel.wheels[player] = None;
    }
}

// ---- what the scripts ask for

const WHEEL_SECTORS: i32 = 0;
const WHEEL_PICKED: i32 = 1;
const WHEEL_X: i32 = 2;
const WHEEL_Y: i32 = 3;
const WHEEL_SCALE: i32 = 4;
const WHEEL_KEYBOARD: i32 = 5;
const WHEEL_COUNT: i32 = 6;
const WHEEL_HIDDEN: i32 = 7;

impl Game {
    /// Opens a wheel with so many sectors, or closes it with 0.  The button is the one that the character is told
    /// about now.  `WHEEL_PICKED` picks one of them, whatever the player points to.
    /// `WHEEL_HIDDEN` hides it for so many frames.
    pub fn wheel_set(&mut self, character: i32, what: i32, value: i32) {
        let Some(player) = self.character_player(character) else { return };
        let value = value.clamp(0, 64) as u8;
        let frame = self.engine.main_game_frame;
        match what {
            WHEEL_SECTORS if value == 0 => self.wheel_close(player),
            WHEEL_SECTORS => {
                let button = self.mem[Character::nth(character as u32).event()] & 3;
                let wheel = Wheel { character: character as u16, button, sectors: value, ..Default::default() };
                self.wheel.wheels[player] = Some(wheel);
            }
            WHEEL_PICKED => {
                if let Some(wheel) = &mut self.wheel.wheels[player] {
                    (wheel.sector, wheel.is_locked) = (value.min(wheel.sectors), true);
                }
            }
            WHEEL_HIDDEN => {
                if let Some(wheel) = &mut self.wheel.wheels[player] {
                    wheel.shown_at = frame + value as u32;
                }
            }
            _ => log!("ERROR:  A script wanted to change {what} of a wheel"),
        }
    }

    /// 0 for everything if the character has none.
    pub fn wheel_get(&self, character: i32, what: i32) -> i32 {
        let Some(player) = self.character_player(character) else { return 0 };
        let Some(wheel) = self.wheel.wheels[player] else { return 0 };
        let (([x, y], unit), _) = self.wheel_layout(player);
        let frame = self.engine.main_game_frame;
        match what {
            WHEEL_SECTORS => wheel.sectors as i32,
            WHEEL_PICKED => wheel.sector as i32,
            WHEEL_X => (x * 1000.0) as i32,
            WHEEL_Y => (y * 1000.0) as i32,
            // The same numbers as SYS_WINDOWSCALE
            WHEEL_SCALE => ((unit - 6.0) * 600.0) as i32,
            WHEEL_KEYBOARD => (self.input.player_device_type[player] == PLAYER_DEVICE_KEYBOARD) as i32,
            WHEEL_COUNT => self.wheel.wheels.iter().flatten().filter(|wheel| !wheel.is_hidden(frame)).count() as i32,
            WHEEL_HIDDEN => wheel.is_hidden(frame) as i32,
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wheel(sector: u8) -> Wheel {
        Wheel { sectors: 16, sector, ..Default::default() }
    }

    /// A stick all the way in the direction of a sector, that can be between two of them.
    fn stick(sector: f32) -> Aim {
        let angle = (sector - 1.0) * PI / 8.0;
        let without_center = |value: f32| {
            let size = (value.abs() - JOY_STICK_TOLERANCE).max(0.0) / (1.0 - JOY_STICK_TOLERANCE);
            size * value.signum()
        };
        Aim::Stick([angle.sin(), -angle.cos()].map(without_center))
    }

    #[test]
    fn every_sector_can_be_reached_with_the_stick() {
        let mut wheel = wheel(0);
        for sector in (1..=16).chain((1..=16).rev()) {
            wheel.aim(stick(sector as f32), 0);
            assert_eq!(wheel.sector, sector);
        }
        wheel.aim(Aim::Stick([0.0, 0.0]), 0);
        assert_eq!(wheel.sector, 0);
    }

    #[test]
    fn borders_do_not_flicker() {
        let mut wheel = wheel(0);
        for (place, sector) in [(3.0, 3), (3.52, 3), (3.48, 3), (3.7, 4), (3.48, 4), (3.3, 3)] {
            wheel.aim(stick(place), 0);
            assert_eq!(wheel.sector, sector, "{place}");
        }
        // The last one is next to the first one
        wheel.aim(stick(16.0), 0);
        wheel.aim(stick(16.52), 0);
        assert_eq!(wheel.sector, 16);
        wheel.aim(stick(16.7), 0);
        assert_eq!(wheel.sector, 1);
    }

    #[test]
    fn keys_go_around() {
        let far = [5.0, 5.0];
        let mut wheel = wheel(0);
        let mut press = |keys: [f32; 2], frame: u32| {
            wheel.aim(Aim::Keyboard(keys, far), frame);
            wheel.sector
        };
        let [left, right, up, down, none]: [[f32; 2]; 5] =
            [[-1.0, 0.0], [1.0, 0.0], [0.0, -1.0], [0.0, 1.0], [0.0, 0.0]];
        assert_eq!(press(none, 0), 0, "the mouse has to move first");
        assert_eq!(press(left, 1), 16);
        assert_eq!(press(right, 2), 1);
        assert_eq!(press(right, 2 + FIRST_STEP - 1), 1);
        assert_eq!(press(right, 2 + FIRST_STEP), 2);
        assert_eq!(press(right, 2 + FIRST_STEP + NEXT_STEP), 3);
        assert_eq!(press(none, 50), 3);
        assert_eq!(press(down, 51), 0);
        assert_eq!(press(right, 52), 1);
        assert_eq!(press(left, 53), 16);
        assert_eq!(press(up, 54), 1);
    }

    #[test]
    fn the_mouse_points_when_it_moves() {
        let mut wheel = wheel(0);
        wheel.aim(Aim::Keyboard([0.0, 0.0], [0.6, 0.0]), 0);
        assert_eq!(wheel.sector, 0);
        wheel.aim(Aim::Keyboard([0.0, 0.0], [0.7, 0.0]), 1);
        assert_eq!(wheel.sector, 5);
        wheel.aim(Aim::Keyboard([0.0, 0.0], [0.1, 0.0]), 2);
        assert_eq!(wheel.sector, 0);
    }

    #[test]
    fn it_keeps_what_was_picked() {
        for picked in [Wheel { is_locked: true, ..wheel(5) }, Wheel { let_go: Some(1), ..wheel(5) }] {
            let mut wheel = picked;
            wheel.aim(Aim::Stick([0.0, 0.0]), 2);
            assert_eq!(wheel.sector, 5);
        }
    }

    #[test]
    fn a_tap_never_shows_it() {
        let hidden = Wheel { shown_at: 10, ..wheel(0) };
        assert_eq!((hidden.is_hidden(9), hidden.is_hidden(10)), (true, false));
        let tapped = Wheel { let_go: Some(9), ..hidden };
        assert!(tapped.is_hidden(11));
    }

    #[test]
    fn everybody_has_a_corner() {
        for width in [400.0, 533.0] {
            for player in 0..4 {
                let ([x, y], unit) = layout(player, [width, 300.0]);
                assert!(x >= 13.9 * unit && x <= width - 13.9 * unit && y >= 16.9 * unit && y <= 300.0 - 16.0 * unit);
                assert_eq!((x < width / 2.0, y < 150.0), (player % 2 == 0, player < 2));
            }
        }
    }
}
