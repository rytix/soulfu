// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The messages on the screen.
//!
//! The scripts read each line from its address, so the lines are in the game's memory.  How a message becomes
//! lines, and what happens to bad words, only has to do with texts.

use crate::base::mem::scan_int;
use crate::prelude::*;

const MAX_LINES: u32 = 16;
/// With the 0 at the end
const LINE_SIZE: usize = 128;
const MAX_NAME: usize = 16;
/// At the start of a line that belongs to the message above
const INDENT: &[u8] = b"     ";
/// How many letters can be missing at the end of a line, to keep a word in one piece
const MAX_MISSING: usize = 10;
const INSTEAD_OF_BAD_WORDS: &[u8; 4] = b"@#$&";

pub struct MessageState {
    /// Where the next line goes.  The most recent one is before that
    next_line: u32,
    /// How many letters fit in a line of the window, and one more
    pub line_size: u16,
    /// From BADWORDS.TXT, in lowercase
    bad_words: Vec<Vec<u8>>,
}

impl Default for MessageState {
    fn default() -> Self {
        Self { next_line: 0, line_size: 42, bad_words: vec![] }
    }
}

impl Game {
    /// Reads the list of bad words.
    pub fn message_setup(&mut self) {
        let index = self.sdf_find_filetype("BADWORDS", SDF_FILE_IS_TXT);
        self.message.bad_words = if index == NULL { vec![] } else { read_bad_words(self.sdf_file(index)) };
    }

    /// Forgets all messages.
    pub fn message_reset(&mut self) {
        self.mem.fill(MESSAGE_BUFFER, 0, MAX_LINES * LINE_SIZE as u32);
        self.message.next_line = 0;
    }

    /// Shows a message, which can take several lines.  The name of who says it can be NULL.
    pub fn message_add(&mut self, text: Ptr, speaker: Ptr) {
        if text == NULL {
            return;
        }
        let speaker = (speaker != NULL).then(|| self.mem.cstr(speaker));
        let width = (self.message.line_size as usize).clamp(1, LINE_SIZE) - 1;
        for line in split_lines(speaker, self.mem.cstr(text), width) {
            self.mem.strcpy(MESSAGE_BUFFER + self.message.next_line * LINE_SIZE as u32, &line[..]);
            self.message.next_line = (self.message.next_line + 1) % MAX_LINES;
        }
    }

    /// The address of a line.  0 is the most recent one.
    pub fn message_line(&self, number: i32) -> Ptr {
        let line = self.message.next_line.wrapping_sub(1).wrapping_sub(number as u32) % MAX_LINES;
        MESSAGE_BUFFER + line * LINE_SIZE as u32
    }

    /// Hides the bad words of something that a player wrote.
    pub fn message_sanitize(&mut self, text: Ptr) {
        if text == NULL {
            return;
        }
        let mut letters = self.mem.cstr(text).to_vec();
        let bad_words = std::mem::take(&mut self.message.bad_words);
        hide_bad_words(&mut letters, &bad_words, || self.random_number());
        self.message.bad_words = bad_words;
        self.mem.slice_mut(text, letters.len() as u32).copy_from_slice(&letters);
    }
}

/// The lines of a message, that starts with the name of who says it.
fn split_lines(speaker: Option<&[u8]>, text: &[u8], width: usize) -> Vec<Vec<u8>> {
    let mut lines = vec![];
    let mut line = match speaker {
        Some(name) => [&name[..name.len().min(MAX_NAME)], b": "].concat(),
        None => vec![],
    };
    let mut rest = text;
    while !rest.is_empty() {
        let room = width.saturating_sub(line.len()).max(1);
        let (now, later) = if rest.len() <= room {
            (rest, &rest[rest.len()..])
        } else {
            match (room.saturating_sub(MAX_MISSING)..=room).rev().find(|i| rest[*i] == b' ') {
                Some(space) => (&rest[..space], &rest[space + 1..]),
                None => rest.split_at(room),
            }
        };
        line.extend(now);
        lines.push(std::mem::replace(&mut line, INDENT.to_vec()));
        rest = later;
    }
    lines
}

/// The first line of the file is the number of words.
fn read_bad_words(file: &[u8]) -> Vec<Vec<u8>> {
    let mut lines = file.split(|letter| *letter == 0);
    let count = lines.next().and_then(scan_int).unwrap_or(0).max(0) as usize;
    lines.take(count).filter(|word| !word.is_empty()).map(<[u8]>::to_vec).collect()
}

/// Puts symbols in place of the letters of bad words.
fn hide_bad_words(text: &mut [u8], bad_words: &[Vec<u8>], mut random_number: impl FnMut() -> u8) {
    for start in 0..text.len() {
        let Some(size) = bad_words.iter().find_map(|word| match_word(&text[start..], word)) else { continue };
        let mut symbol = random_number();
        for letter in text[start..start + size].iter_mut().rev().filter(|letter| letter.is_ascii_alphabetic()) {
            *letter = INSTEAD_OF_BAD_WORDS[symbol as usize % INSTEAD_OF_BAD_WORDS.len()];
            symbol += if random_number() > 192 { 2 } else { 1 };
        }
    }
}

/// Tells how much of the text the word takes, if the text starts with it.  Letters can be repeated, and there can
/// be symbols between them: "D.D.aarn" is also "darn".
fn match_word(text: &[u8], word: &[u8]) -> Option<usize> {
    let mut missing = word.iter();
    let mut last = None;
    let mut next = missing.next();
    for (i, letter) in text.iter().map(u8::to_ascii_lowercase).enumerate() {
        if next.is_none() {
            return Some(i);
        }
        if !letter.is_ascii_lowercase() {
            continue;
        }
        if next == Some(&letter) {
            last = next;
            next = missing.next();
        } else if last != Some(&letter) {
            return None;
        }
    }
    next.is_none().then_some(text.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(speaker: Option<&str>, text: &str, width: usize) -> Vec<String> {
        let lines = split_lines(speaker.map(str::as_bytes), text.as_bytes(), width);
        lines.into_iter().map(|line| String::from_utf8(line).unwrap()).collect()
    }

    #[test]
    fn long_messages_take_several_lines() {
        assert_eq!(lines(None, "Hello there", 11), ["Hello there"]);
        assert_eq!(lines(Some("Aaron"), "Hello", 11), ["Aaron: Hell", "     o"]);
        assert_eq!(lines(Some("Aaron"), "Hello", 12), ["Aaron: Hello"]);
        assert_eq!(lines(Some("A name that is too long"), "Hi", 41), ["A name that is t: Hi"]);
        let text = "The quick brown fox jumps over the lazy dog";
        assert_eq!(lines(None, text, 20), ["The quick brown fox", "     jumps over the", "     lazy dog"]);
        // The space is right after the end of the line
        assert_eq!(lines(None, text, 19), ["The quick brown fox", "     jumps over the", "     lazy dog"]);
        assert_eq!(lines(None, "", 20), [""; 0]);
        assert_eq!(lines(Some("Aaron"), "", 20), [""; 0]);
    }

    #[test]
    fn long_words_are_cut() {
        assert_eq!(lines(None, "a bcdefghijklmnop", 12), ["a bcdefghijk", "     lmnop"]);
        // 10 letters may be missing, but not 11
        assert_eq!(lines(None, "a bcdefghijklmnop", 11), ["a", "     bcdefg", "     hijklm", "     nop"]);
    }

    #[test]
    fn messages_always_end() {
        let text = "Even   when the window is much too narrow for abcdefghijklmnopqrstuvwxyz ";
        for width in 0..100 {
            let lines = lines(Some("Aaron"), text, width);
            let letters = |text: &str| text.replace(' ', "");
            assert_eq!(letters(&lines.concat()), letters(&format!("Aaron:{text}")), "{width}");
            assert!(lines.iter().all(|line| line.len() <= width.max(8)), "{width}");
        }
    }

    #[test]
    fn bad_words_are_hidden() {
        let bad_words = read_bad_words(b"2\0darn\0heck\0not this one\0");
        assert_eq!(bad_words, [b"darn", b"heck"]);
        let hide = |text: &str| {
            let mut letters = text.as_bytes().to_vec();
            hide_bad_words(&mut letters, &bad_words, || 0);
            String::from_utf8(letters).unwrap()
        };
        assert_eq!(hide("What the heck?"), "What the &$#@?");
        assert_eq!(hide("DARN it"), "&$#@ it");
        // Up to where the word is complete
        assert_eq!(hide("D-d.aa rrnn"), "$-#.@& $#@n");
        assert_eq!(hide("dark, dar, arn"), "dark, dar, arn");
    }

    #[test]
    fn the_scripts_get_the_most_recent_line_first() {
        let mut game = Box::<Game>::default();
        assert_eq!(game.mem.str(game.message_line(0)), "");
        let text = game.mem.malloc(100);
        for i in 0..20 {
            game.mem.set_str(text, &format!("Message {i}"));
            game.message_add(text, NULL);
        }
        assert_eq!(game.mem.str(game.message_line(0)), "Message 19");
        assert_eq!(game.mem.str(game.message_line(15)), "Message 4");
        game.message_add(NULL, NULL);
        game.message_reset();
        assert!((0..16).all(|i| game.mem.str(game.message_line(i)).is_empty()));

        // Lines can't be longer than the memory for them
        game.message.line_size = 500;
        game.mem.set_str(text, &"x".repeat(99));
        let long = game.mem.malloc(400);
        game.mem.set_str(long, &"y".repeat(300));
        game.message_add(text, NULL);
        game.message_add(long, NULL);
        assert_eq!([3, 2, 1, 0].map(|i| game.mem.str(game.message_line(i)).len()), [99, 127, 127, 5 + 51]);
    }
}
