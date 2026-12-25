// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The compiled scripts (.RUN).
//!
//! They start with a header, and the instructions come after it.  All numbers have the highest byte first.
//!
//! | Bytes | Header                                                                                  |
//! |-------|-----------------------------------------------------------------------------------------|
//! | 32    | Where the functions are that the game calls, like Spawn() (0 for those that aren't there)|
//! | 2     | The number of functions                                                                 |
//! | 2     | The number of texts                                                                     |
//! |       | The functions: where they are (2 bytes), name, type of the result and of the arguments  |
//! |       | The texts: where the instruction has its number (2 bytes), and the text itself          |
//!
//! Names, types and texts end with a 0.

use super::definitions::{Definitions, Scope};
use super::words::{show, text_of, Source};
use super::{Files, Report, Type};
use crate::base::defs::*;
use crate::log;
use crate::script::instructions::*;

const FAST_FUNCTIONS: [(&[u8], usize); 13] = [
    (b"SPAWN", FAST_FUNCTION_SPAWN as usize),
    (b"REFRESH", FAST_FUNCTION_REFRESH as usize),
    (b"EVENT", FAST_FUNCTION_EVENT as usize),
    (b"AISCRIPT", FAST_FUNCTION_AISCRIPT as usize),
    (b"BUTTONEVENT", FAST_FUNCTION_BUTTONEVENT as usize),
    (b"GETNAME", FAST_FUNCTION_GETNAME as usize),
    (b"UNPRESSED", FAST_FUNCTION_UNPRESSED as usize),
    (b"FRAMEEVENT", FAST_FUNCTION_FRAMEEVENT as usize),
    (b"MODELSETUP", FAST_FUNCTION_MODELSETUP as usize),
    (b"DEFENSERATING", FAST_FUNCTION_DEFENSERATING as usize),
    (b"SETUP", FAST_FUNCTION_SETUP as usize),
    (b"DIRECTUSAGE", FAST_FUNCTION_DIRECTUSAGE as usize),
    (b"ENCHANTUSAGE", FAST_FUNCTION_ENCHANTUSAGE as usize),
];

const COUNTS: usize = MAX_FAST_FUNCTION as usize * 2;
/// A text that no instruction uses yet
const UNUSED: u16 = 65535;
/// A file that isn't there
const NO_FILE: u32 = 65535;

// ---- reading

pub struct Function<'a> {
    /// Where it is in the header
    pub entry: usize,
    /// Where its instructions are
    place: u16,
    name: &'a [u8],
    /// The result comes first, and then the arguments
    types: &'a [u8],
}

impl Function<'_> {
    pub fn result(&self) -> Type {
        self.types.first().map_or(Type::Int, |letter| Type::from_letter(*letter))
    }

    pub fn arguments(&self) -> Vec<Type> {
        self.types.iter().skip(1).map(|letter| Type::from_letter(*letter)).collect()
    }
}

struct Text<'a> {
    entry: usize,
    place: u16,
    text: &'a [u8],
}

struct Header<'a> {
    functions: Vec<Function<'a>>,
    texts: Vec<Text<'a>>,
    end: usize,
}

impl<'a> Header<'a> {
    fn read(run: &'a [u8]) -> Self {
        let mut functions = vec![];
        let mut texts = vec![];
        let mut entry = COUNTS + 4;
        for _ in 0..number_at(run, COUNTS) {
            let name = text_at(run, entry + 2);
            let types = text_at(run, entry + 2 + name.len() + 1);
            functions.push(Function { entry, place: number_at(run, entry), name, types });
            entry += 2 + name.len() + 1 + types.len() + 1;
        }
        for _ in 0..number_at(run, COUNTS + 2) {
            let text = text_at(run, entry + 2);
            texts.push(Text { entry, place: number_at(run, entry), text });
            entry += 2 + text.len() + 1;
        }
        Header { functions, texts, end: entry }
    }
}

fn number_at(run: &[u8], at: usize) -> u16 {
    run.get(at..at + 2).map_or(0, |bytes| u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn text_at(run: &[u8], at: usize) -> &[u8] {
    run.get(at..).unwrap_or_default().split(|letter| *letter == 0).next().unwrap_or_default()
}

/// Finds a function by its name alone.
pub fn find_own_function<'a>(run: &'a [u8], name: &[u8]) -> Option<Function<'a>> {
    Header::read(run).functions.into_iter().find(|function| function.name == name)
}

/// Finds a function that's called in a script, and the number of its file.  Names like `PNUMBER.SPAWN` have the
/// script that it's in.  The other ones are in the same script or in GENERIC.
pub fn find_function<'a>(files: &'a dyn Files, script: &[u8], name: &[u8]) -> Option<(u32, Function<'a>)> {
    let find = |script: &[u8], name: &[u8]| {
        let (number, run) = files.run_file(script)?;
        Some((number, find_own_function(run, name)?))
    };
    match name.iter().position(|letter| *letter == b'.') {
        Some(dot) => find(&name[..dot], &name[dot + 1..]),
        None => find(script, name).or_else(|| find(b"GENERIC", name)),
    }
}

/// Where the instructions of a function start, for the tests that call it.
#[cfg(test)]
pub fn function_place(files: &dyn Files, script: &[u8], name: &[u8]) -> Option<u16> {
    find_own_function(files.run_file(script)?.1, name).map(|function| function.place)
}

// ---- making the header

/// The first stage of the compilation.  Returns None if there's something wrong.
pub fn make_header(script: &[u8], source: &[u8], definitions: &Definitions) -> Option<Vec<u8>> {
    let mut report = Report::new(script);
    let mut definitions = definitions.clone();
    definitions.read(source, Scope::Script, &mut report);

    let mut functions = vec![];
    let mut texts = vec![];
    let (mut function_count, mut text_count) = (0_u16, 0_u16);
    let mut source = Source::new(source);
    while let Some(indent) = source.next_line() {
        report.line = source.line;
        if !source.has_code() {
            continue;
        }
        if indent == 0 {
            if let Some(function) = read_function(&mut source, &mut report) {
                functions.extend(function);
                function_count += 1;
            }
        } else {
            for word in definitions.read_words(&mut source).iter().filter(|word| word[0] == b'"') {
                texts.extend(UNUSED.to_be_bytes());
                texts.extend(text_of(word));
                texts.push(0);
                text_count += 1;
            }
        }
    }
    if function_count == 0 {
        report.error("No functions found");
    }

    let mut run = vec![0; COUNTS];
    run.extend(function_count.to_be_bytes());
    run.extend(text_count.to_be_bytes());
    run.extend(functions);
    run.extend(texts);
    (!report.has_errors).then_some(run)
}

/// Turns a line like `int GetMax(int a, float b)` into an entry of the header.
fn read_function(source: &mut Source, report: &mut Report) -> Option<Vec<u8>> {
    let mut words = std::iter::from_fn(|| source.next_word());
    let mut name = words.next()?;
    let mut result = Type::Int;
    if let Some(kind) = Type::from_name(&name) {
        result = kind;
        name = words.next().unwrap_or_default();
    }
    if words.next().is_none_or(|word| word != b"(") {
        report.error(format!("function symbol '{}' not followed by ()", show(&name)));
        return None;
    }
    let mut entry = vec![0, 0];
    entry.extend(name);
    entry.push(0);
    entry.push(result.letter());
    entry.extend(words.filter_map(|word| Type::from_name(&word)).map(Type::letter));
    entry.push(0);
    Some(entry)
}

/// Tells the header where the instructions of a function start.  They'll be at the end of what's there now.
pub fn place_function(run: &mut [u8], entry: usize) {
    let place = run.len() as u16;
    run[entry..entry + 2].copy_from_slice(&place.to_be_bytes());
}

/// Finds a text that no instruction uses yet, and tells the header that the number of the next one will be at
/// the end of what's there now.  Returns FALSE if there's no text like that.
pub fn place_text(run: &mut [u8], text: &[u8]) -> bool {
    let header = Header::read(run);
    let Some(entry) = header.texts.iter().find(|i| i.place == UNUSED && i.text == text).map(|text| text.entry) else {
        return false;
    };
    place_function(run, entry);
    true
}

// ---- linking

/// The last stage of the compilation: fills in where the functions of other scripts are, and the numbers of the
/// files.  It has to be done again when any of those change.  Returns None if there's something wrong.
pub fn link(script: &[u8], run: &[u8], files: &dyn Files) -> Option<Vec<u8>> {
    let header = Header::read(run);
    let mut linked = run.to_vec();
    for function in &header.functions {
        if let Some((_, place)) = FAST_FUNCTIONS.iter().find(|(name, _)| *name == function.name) {
            linked[*place..place + 2].copy_from_slice(&function.place.to_be_bytes());
        }
    }

    let mut has_errors = false;
    for text in &header.texts {
        let (opcode, number) = match text.text.strip_prefix(b"FILE:") {
            None => (PUSH_TEXT, text.entry as u32 + 2),
            Some(name) => match files.number_of(name) {
                Some(number) => (PUSH_FILE, number),
                // A script that has errors was deleted
                None if is_script(name) => (PUSH_FILE, 0),
                None => {
                    log!("ERROR:  {} : File {} couldn't be found", show(script), show(name));
                    has_errors = true;
                    continue;
                }
            },
        };
        let place = text.place as usize;
        if text.place != UNUSED && place > header.end && place + 4 <= linked.len() {
            linked[place - 1] = opcode;
            linked[place..place + 4].copy_from_slice(&number.to_be_bytes());
        }
    }
    if has_errors {
        return None;
    }

    let mut at = header.end;
    while at < run.len() {
        let opcode = run[at];
        at += 1;
        if opcode != OPCODE_CALLFUNCTION {
            at += data_size(opcode);
            continue;
        }
        if at + 19 >= run.len() {
            log!("ERROR:  Ran out of data while parsing {}.RUN", show(script));
            return None;
        }
        // Where the function is, where to go on, where the types of its arguments are, and its file...  The name
        // is there to do this again
        let name = text_at(run, at + 16);
        let next = at + 16 + name.len() + 1;
        let (place, arguments, file) = match find_function(files, script, name) {
            Some((file, function)) => {
                (function.place as u32, (function.entry + 2 + function.name.len() + 2) as u32, file)
            }
            // Functions that aren't there are just ignored
            None => (0, 0, NO_FILE),
        };
        for (i, number) in [place, next as u32, arguments, file].into_iter().enumerate() {
            linked[at + i * 4..at + i * 4 + 4].copy_from_slice(&number.to_be_bytes());
        }
        at = next;
    }
    Some(linked)
}

fn is_script(name: &[u8]) -> bool {
    let name = name.to_ascii_uppercase();
    let extension = name.iter().position(|letter| *letter == b'.').map(|dot| &name[dot + 1..]);
    name.len() > 4 && extension.is_some_and(|extension| extension.starts_with(b"RUN"))
}
