// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The names that scripts use for something else: every `#define`, their variables, and the properties of
//! the objects.

use super::words::{Source, Word};
use super::Report;
use crate::base::mem::scan_int;
use crate::log;
use crate::script::variables::{VAR_FILE, VAR_INT};

// The localized campaign adds many named texts. This is only a compile-time
// Vec limit; it does not change bytecode, object layouts, or saves.
const MAX_DEFINES: usize = 4096;
/// The number of a property has 1 byte
const MAX_PROPERTIES: usize = 256;
/// The most words of a line that are looked at
const MAX_WORDS: usize = 64;
/// The most letters of a line that become the value of a name...
const MAX_LETTERS: usize = 128;

/// Where a name is known.
#[derive(Clone, Copy, PartialEq)]
pub enum Scope {
    Everywhere,
    Script,
    Function,
}

#[derive(Clone)]
struct Define {
    name: Word,
    value: Word,
    scope: Scope,
}

/// The x of window.x
#[derive(Clone)]
pub struct Property {
    name: Word,
    /// One of the VAR_ constants
    pub kind: u8,
    /// Where it is in the data of the object
    pub offset: u16,
}

#[derive(Clone, Default)]
pub struct Definitions {
    defines: Vec<Define>,
    pub properties: Vec<Property>,
}

impl Definitions {
    /// Reads what's in DEFINE.TXT.
    pub fn new(text: &[u8], report: &mut Report) -> Self {
        let mut definitions = Definitions::default();
        definitions.read(text, Scope::Everywhere, report);
        let mut source = Source::new(text);
        while source.next_line().is_some() {
            report.line = source.line;
            if source.skip(b"#proper") {
                let [name, kind, offset] = [(); 3].map(|_| source.next_word());
                if let (Some(name), Some(kind), Some(offset)) = (name, kind, offset) {
                    definitions.add_property(name, kind[0], &offset, report);
                }
            }
        }
        log!("INFO:   {} of {MAX_PROPERTIES} properties used", definitions.properties.len());
        log!("INFO:   {} of {MAX_DEFINES} defines used", definitions.defines.len());
        definitions
    }

    /// Adds every `#define` of a text.
    pub fn read(&mut self, text: &[u8], scope: Scope, report: &mut Report) {
        let mut source = Source::new(text);
        while source.next_line().is_some() {
            report.line = source.line;
            if source.skip(b"#define") {
                if let Some(name) = source.next_word() {
                    self.add(name, source.rest(), scope, report);
                }
            }
        }
    }

    /// Adds a name.  If there's already one like it, that one stays.
    pub fn add(&mut self, name: Word, value: &[u8], scope: Scope, report: &mut Report) {
        if self.defines.len() < MAX_DEFINES {
            let value = self.value_of(value.trim_ascii_start());
            self.defines.push(Define { name, value, scope });
        } else {
            report.error("There are too many defines");
        }
    }

    /// Forgets all names that are only known in the current function.
    pub fn leave_function(&mut self) {
        self.defines.retain(|define| define.scope != Scope::Function);
    }

    /// Reads the words of a line, with what the names stand for in place of them.
    pub fn read_words(&self, source: &mut Source) -> Vec<Word> {
        let mut words = vec![];
        while words.len() < MAX_WORDS {
            let Some(word) = source.next_word() else { break };
            if let Some(value) = self.find(&word) {
                let mut value = Source::new(value);
                words.extend(std::iter::from_fn(|| value.next_word()).take(MAX_WORDS - words.len()));
                source.has_open_text |= value.has_open_text;
            } else {
                words.push(word);
            }
            if let Some(property) = words.last().and_then(|word| self.find_property(word)) {
                words.pop();
                words.push(property);
            }
        }
        words
    }

    fn find(&self, name: &[u8]) -> Option<&Word> {
        self.defines.iter().find(|define| define.name == name).map(|define| &define.value)
    }

    /// Changes something like `WINDOW.X` to `I0.8`.  Functions of other scripts look the same, but they
    /// aren't found here.
    fn find_property(&self, word: &[u8]) -> Option<Word> {
        if !matches!(word[0], b'A'..=b'Z' | b'_') {
            return None;
        }
        let dot = word.iter().position(|letter| *letter == b'.')?;
        let object = self.find(&word[..dot])?;
        let property = self.properties.iter().position(|property| property.name == word[dot + 1..])?;
        Some([object, &b"."[..], property.to_string().as_bytes()].concat())
    }

    /// Values can have names that were defined before.
    fn value_of(&self, text: &[u8]) -> Word {
        let mut source = Source::new(&text[..text.len().min(MAX_LETTERS)]);
        let mut value = Word::new();
        while let Some(word) = source.next_word() {
            value.extend(self.find(&word).unwrap_or(&word));
            value.push(b' ');
            value.truncate(MAX_LETTERS - 1);
        }
        if value.last() == Some(&b' ') {
            value.pop();
        }
        value
    }

    fn add_property(&mut self, mut name: Word, mut kind: u8, offset: &[u8], report: &mut Report) {
        if self.properties.len() < MAX_PROPERTIES {
            name.truncate(7);
            if kind == VAR_INT && (name == b"IMAGE" || name == b"IMAGE2") {
                kind = VAR_FILE;
            }
            let offset = scan_int(offset).unwrap_or(8) as u16;
            self.properties.push(Property { name, kind, offset });
        } else {
            report.error("There are too many properties");
        }
    }
}


#[cfg(test)]
#[test]
fn localization_define_capacity_keeps_global_and_script_symbols_accessible() {
    let mut report = Report::new(b"DEFINE");
    let source = (0..2100).map(|i| format!("#define TEXT_TEST_{i} {i}\0")).collect::<String>();
    let mut definitions = Definitions::new(source.as_bytes(), &mut report);
    assert!(!report.has_errors);
    definitions.read(b"#define FRUSTUMY 10\0", Scope::Script, &mut report);
    assert!(!report.has_errors);
    assert_eq!(definitions.find(b"TEXT_TEST_2099").unwrap().as_slice(), b"2099");
    assert_eq!(definitions.find(b"FRUSTUMY").unwrap().as_slice(), b"10");
}
