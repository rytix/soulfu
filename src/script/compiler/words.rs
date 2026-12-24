// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Splits the text of a script into words.

/// A name or number, a text, or a symbol.  Names are in capital letters, and texts start with ".
pub type Word = Vec<u8>;

const MAX_LETTERS: usize = 127;

/// Symbols of two characters.
const PAIRS: [&[u8; 2]; 11] = [b">>", b"<<", b"&&", b"||", b">=", b"<=", b"==", b"++", b"--", b"//", b"!="];

/// Reads a text of the datafile, where every line ends with a 0.
pub struct Source<'a> {
    text: &'a [u8],
    at: usize,
    /// The number of the current line, from 0
    pub line: i32,
    is_on_line: bool,
    /// The - of -5 belongs to the number, but not the one of A-5
    has_sign: bool,
    /// A text of the current line has no end, or too many letters
    pub has_open_text: bool,
}

impl<'a> Source<'a> {
    pub fn new(text: &'a [u8]) -> Self {
        Source { text, at: 0, line: 0, is_on_line: false, has_sign: true, has_open_text: false }
    }

    /// Goes to the next line that has something on it, and tells how deep it is.  Each level has 2 spaces.
    pub fn next_line(&mut self) -> Option<usize> {
        if self.is_on_line {
            self.skip_line();
        }
        while self.text.get(self.at) == Some(&0) {
            self.at += 1;
            self.line += 1;
        }
        self.is_on_line = true;
        self.has_sign = true;
        self.has_open_text = false;
        let start = self.at;
        self.skip_spaces();
        (start < self.text.len()).then_some((self.at - start) / 2)
    }

    /// Tells if a new line has more than a comment or a #define.  One / is enough for a comment there:
    /// there's one like that in GENERIC.SRC.
    pub fn has_code(&self) -> bool {
        !matches!(self.peek(), 0 | b'#' | b'/')
    }

    /// Goes past something, if it's what comes next.
    pub fn skip(&mut self, what: &[u8]) -> bool {
        let is_next = self.rest().starts_with(what);
        if is_next {
            self.at += what.len();
        }
        is_next
    }

    /// Everything that wasn't read yet, also the next lines.
    pub fn rest(&self) -> &'a [u8] {
        self.text.get(self.at..).unwrap_or_default()
    }

    /// Reads the next word of the line, if there's another one before the comment.
    pub fn next_word(&mut self) -> Option<Word> {
        self.skip_spaces();
        match *self.rest() {
            [] | [0, ..] => None,
            [b'\'', letter, b'\'', ..] => {
                self.at += 3;
                Some(letter.to_string().into_bytes())
            }
            [b'"', ..] => Some(self.read_text()),
            [first, ..] if is_name(first) => {
                self.has_sign = false;
                let name = self.read_while(vec![], is_name);
                Some(name.to_ascii_uppercase())
            }
            _ => self.read_symbol(),
        }
    }

    fn peek(&self) -> u8 {
        self.text.get(self.at).copied().unwrap_or(0)
    }

    fn skip_line(&mut self) {
        while self.peek() != 0 {
            self.at += 1;
        }
    }

    fn skip_spaces(&mut self) {
        while self.peek() == b' ' {
            self.at += 1;
        }
    }

    fn read_while(&mut self, mut word: Word, belongs: fn(u8) -> bool) -> Word {
        while word.len() < MAX_LETTERS && belongs(self.peek()) {
            word.push(self.peek());
            self.at += 1;
        }
        word
    }

    fn read_text(&mut self) -> Word {
        self.at += 1;
        let mut word = vec![b'"'];
        while word.len() < MAX_LETTERS - 1 && !matches!(self.peek(), 0 | b'"') {
            let mut letter = self.peek();
            self.at += 1;
            if letter == b'\\' && self.peek().is_ascii_digit() {
                // It's the number of the letter
                letter = 0;
                while self.peek().is_ascii_digit() {
                    letter = letter.wrapping_mul(10).wrapping_add(self.peek() - b'0');
                    self.at += 1;
                }
            }
            word.push(letter);
        }
        if self.skip(b"\"") {
            word.push(b'"');
        } else {
            self.has_open_text = true;
            self.skip_line();
        }
        self.has_sign = false;
        // A letter with number 0 is the end
        let end = word.iter().position(|letter| *letter == 0).unwrap_or(word.len());
        word.truncate(end);
        word
    }

    fn read_symbol(&mut self) -> Option<Word> {
        let mut word = vec![self.peek()];
        self.at += 1;
        if PAIRS.contains(&&[word[0], self.peek()]) {
            word.push(self.peek());
            self.at += 1;
        }
        if word == b"//" {
            self.skip_line();
            return None;
        }
        if !self.has_sign {
            self.has_sign = true;
        } else if word[0] == b'-' && self.peek().is_ascii_digit() {
            word = self.read_while(word, |letter| letter == b'.' || letter.is_ascii_digit());
            self.has_sign = false;
        }
        if [&b")"[..], b"--", b"++", b"%"].contains(&&word[..]) {
            self.has_sign = false;
        }
        Some(word)
    }
}

fn is_name(letter: u8) -> bool {
    letter.is_ascii_alphanumeric() || letter == b'_' || letter == b'.'
}

/// What's between the quotes of a text.
pub fn text_of(word: &[u8]) -> &[u8] {
    word[1..].split_last().map_or(&[], |(_, text)| text)
}

/// For messages.  The game's letters have 1 byte.
pub fn show(word: &[u8]) -> String {
    word.iter().map(|letter| *letter as char).collect()
}
