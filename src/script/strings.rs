// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What the scripts do with texts.  The sizes count the 0 at the end.

use crate::prelude::*;

impl Game {
    /// Whether two texts are the same.  One that isn't there is like an empty one.
    pub fn string_compare(&self, first: Ptr, second: Ptr) -> bool {
        let text = |at| if at == NULL { b"" } else { self.mem.cstr(at) };
        text(first) == text(second)
    }

    /// Puts a text at the end of another one.
    pub fn string_append(&mut self, to: Ptr, mut from: Ptr, size: i32) {
        let mut length = self.mem.strlen(to);
        while length < size - 1 && self.mem[from] != 0 {
            self.mem[to + length as u32] = self.mem[from];
            from += 1;
            length += 1;
        }
        self.mem[to + length as u32] = 0;
    }

    /// Puts a number at the end of a text.
    pub fn string_append_number(&mut self, to: Ptr, number: i32, size: i32) {
        // The lowest number has no positive one, and the original only writes its sign
        let text = if number == i32::MIN { "-".to_string() } else { number.to_string() };
        let mut length = self.mem.strlen(to);
        for digit in text.into_bytes() {
            if length < size - 1 {
                self.mem[to + length as u32] = digit;
                length += 1;
            }
        }
        self.mem[to + length as u32] = 0;
    }

    /// Chops some characters off the left side of a string.
    pub fn string_chop_left(&mut self, mut text: Ptr, count: i32) {
        if self.mem.strlen(text) > count {
            // Copy data from further ahead back to the start of the string...
            let mut from = text + count as u32;
            while self.mem[from] != 0 {
                self.mem[text] = self.mem[from];
                from += 1;
                text += 1;
            }
        }
        self.mem[text] = 0;
    }

    /// Chops some characters off the right side of a string.
    pub fn string_chop_right(&mut self, text: Ptr, count: i32) {
        let left = (self.mem.strlen(text) - count).max(0);
        self.mem[text + left as u32] = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changed(text: &str, change: impl FnOnce(&mut Game, Ptr)) -> String {
        let mut game = Box::<Game>::default();
        let at = game.mem.malloc(100);
        game.mem.set_str(at, text);
        change(&mut game, at);
        game.mem.str(at)
    }

    #[test]
    fn texts_dont_get_longer_than_their_size() {
        assert_eq!(changed("Hits ", |game, text| game.string_append_number(text, -120, 100)), "Hits -120");
        assert_eq!(changed("Hits ", |game, text| game.string_append_number(text, 0, 100)), "Hits 0");
        assert_eq!(changed("Hits ", |game, text| game.string_append_number(text, -120, 8)), "Hits -1");
        assert_eq!(changed("Hits ", |game, text| game.string_append(text, text, 8)), "Hits Hi");
    }

    #[test]
    fn a_text_that_isnt_there_is_empty() {
        let mut game = Box::<Game>::default();
        let [sword, other, empty] = ["Sword", "Sword", ""].map(|text| {
            let at = game.mem.malloc(10);
            game.mem.set_str(at, text);
            at
        });
        assert!(game.string_compare(sword, other));
        assert!(game.string_compare(NULL, empty));
        assert!(!game.string_compare(NULL, sword));
    }

    #[test]
    fn chopping_more_than_there_is_leaves_nothing() {
        assert_eq!(changed("Sword", |game, text| game.string_chop_left(text, 2)), "ord");
        assert_eq!(changed("Sword", |game, text| game.string_chop_right(text, 2)), "Swo");
        for count in [5, 6, 100] {
            assert_eq!(changed("Sword", |game, text| game.string_chop_left(text, count)), "");
            assert_eq!(changed("Sword", |game, text| game.string_chop_right(text, count)), "");
        }
    }
}
