// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Writing without a keyboard: letters on the screen, which can be picked with a gamepad.

use super::focus::{Action, First, Focus, Look, Widget};
use crate::prelude::*;

const ROWS: [&str; 4] = ["1234567890", "ABCDEFGHIJ", "KLMNOPQRST", "UVWXYZ-'. "];
/// Those that aren't letters, with how wide they are.
const COMMANDS: [(Key, &str, f32); 3] = [(Key::Size, "aA", 6.0), (Key::Delete, "<--", 6.8), (Key::Done, "OK", 6.0)];
/// All sizes are in letters.
const WIDTH: i32 = 20;
const HEIGHT: i32 = 9;
const ROW: f32 = 1.8;
const KEY_HEIGHT: f32 = 1.4;
const SCALE: f32 = 10.0;
/// All sides and corners, like `BORDER_FULL` of the scripts.
const BORDER: u16 = u16::MAX;
/// Above all questions that windows ask.
const LAYER: u8 = 255;

const DELETE: u8 = 8;
pub const ENTER: u8 = 13;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Key {
    Letter(u8),
    /// Capital letters or small ones
    Size,
    Delete,
    Done,
}

#[derive(Default)]
pub struct Letters {
    are_small: bool,
}

impl Letters {
    /// All keys with their labels and places, for letters of size 1.
    fn keys(&self) -> Vec<(Key, String, [f32; 4])> {
        let mut keys = vec![];
        let area = |x: f32, y: usize, w: f32| [x, y as f32 * ROW, x + w, y as f32 * ROW + KEY_HEIGHT];
        for (y, row) in ROWS.iter().enumerate() {
            for (x, letter) in row.chars().enumerate() {
                let letter = if self.are_small { letter.to_ascii_lowercase() } else { letter };
                let label = if letter == ' ' { '_' } else { letter };
                keys.push((Key::Letter(letter as u8), label.into(), area(x as f32 * 2.0 + 0.2, y, 1.6)));
            }
        }
        let mut x = 0.2;
        for (key, label, w) in COMMANDS {
            keys.push((key, label.into(), area(x, ROWS.len(), w)));
            x += w + 0.4;
        }
        keys
    }

    /// Returns what was written, for the keyboard buffer.
    fn update(&mut self, focus: &mut Focus, window: Ptr, [x, y]: [f32; 2]) -> Option<u8> {
        let mut picked = None;
        for (number, (key, _, [left, top, right, bottom])) in self.keys().into_iter().enumerate() {
            let area = [x + left * SCALE, y + top * SCALE, x + right * SCALE, y + bottom * SCALE];
            let first = if key == Key::Letter(b'A') { First::Always } else { First::No };
            let widget = Widget { window, item: number as u16, layer: LAYER, first, area, ..Default::default() };
            if focus.add(widget) == Look::Focused && focus.actions.take(Action::Confirm) {
                picked = Some(key);
            }
        }
        match picked? {
            Key::Letter(letter) => {
                // Names begin with a capital letter
                self.are_small = letter != b' ';
                Some(letter)
            }
            Key::Size => {
                self.are_small = !self.are_small;
                None
            }
            Key::Delete => Some(DELETE),
            Key::Done => Some(ENTER),
        }
    }
}

impl Game {
    /// Shows the letters and lets somebody pick one of them.  They're at the bottom of the screen, or at its top
    /// if the text is below them.
    pub fn letters_update(&mut self, letters: &mut Letters, focus: &mut Focus, window: Ptr) -> Option<u8> {
        let height = HEIGHT as f32 * SCALE;
        let x = (self.display.virtual_x - WIDTH as f32 * SCALE) * 0.5;
        let is_low = self.mem.get(Window::at(window).y()) < self.display.virtual_y * 0.5;
        let y = if is_low { self.display.virtual_y - height - 4.0 * SCALE } else { 2.0 * SCALE };
        let written = letters.update(focus, window, [x, y]);

        self.display_window(x, y, WIDTH as f32, HEIGHT as f32, SCALE, BORDER);
        self.display_color(WHITE);
        display_pick_texture(self.display.texture_ascii);
        for (_, label, [left, top, right, _]) in letters.keys() {
            let middle = x + (left + right - label.len() as f32) * 0.5 * SCALE;
            self.display_string(label.as_str(), middle, y + (top + 0.2) * SCALE, SCALE);
        }
        written
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::focus::Actions;

    /// Goes to a key and picks it.
    fn pick(letters: &mut Letters, focus: &mut Focus, key: Key) -> Option<u8> {
        let item = letters.keys().iter().position(|(other, ..)| *other == key).unwrap();
        for _ in 0..2 {
            focus.begin_frame(Actions::NONE);
            letters.update(focus, 1, [0.0; 2]);
        }
        focus.begin_frame(Actions::NONE);
        assert!(focus.go_to(1, item as u16));
        focus.actions = Actions::from([Action::Confirm]);
        letters.update(focus, 1, [0.0; 2])
    }

    #[test]
    fn names_begin_with_a_capital_letter() {
        let (mut letters, mut focus) = (Letters::default(), Focus::default());
        assert_eq!(pick(&mut letters, &mut focus, Key::Letter(b'B')), Some(b'B'));
        assert_eq!(pick(&mut letters, &mut focus, Key::Letter(b'o')), Some(b'o'));
        assert_eq!(pick(&mut letters, &mut focus, Key::Letter(b' ')), Some(b' '));
        assert_eq!(pick(&mut letters, &mut focus, Key::Letter(b'C')), Some(b'C'));
        assert_eq!(pick(&mut letters, &mut focus, Key::Size), None);
        assert_eq!(pick(&mut letters, &mut focus, Key::Letter(b'D')), Some(b'D'));
        assert_eq!(pick(&mut letters, &mut focus, Key::Delete), Some(DELETE));
        assert_eq!(pick(&mut letters, &mut focus, Key::Done), Some(ENTER));
    }

    #[test]
    fn keys_have_their_own_places() {
        let keys = Letters::default().keys();
        for (i, (_, _, a)) in keys.iter().enumerate() {
            assert!(a[2] <= WIDTH as f32 && a[3] <= HEIGHT as f32);
            assert!(keys[i + 1..].iter().all(|(_, _, b)| a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1]));
        }
    }
}
