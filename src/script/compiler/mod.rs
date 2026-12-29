// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Turns the source of the scripts (.SRC) into instructions (.RUN).
//!
//! There are three stages, because scripts call functions of each other:
//!
//! 1. [`make_header`] lists the functions and the texts of a script.
//! 2. [`compile`] adds the instructions.  It has to know the functions of all other scripts.
//! 3. [`link`] fills in where those functions are, and the numbers of the files.
//!
//! None of them knows the rest of the game.  They take what they need as arguments, and give back the new file.

/// The second stage: lines and what's in them
mod code;
/// Names that stand for something else
mod definitions;
/// The order and the types in a line
mod expression;
/// The header, and the last stage
mod run_file;
/// Splits a text into words
mod words;

#[cfg(test)]
mod tests;

pub use code::compile;
pub use definitions::{Definitions, Scope};
pub use run_file::function_place;
pub use run_file::{link, make_header};
pub use words::Source;

use crate::prelude::*;
use std::fmt::Display;

/// What a script needs to know about the other files.
pub trait Files {
    /// The number of a .RUN file, and what's in it.  The name has no extension
    fn run_file(&self, script: &[u8]) -> Option<(u32, &[u8])>;
    /// The number of a file like `TROLL.RDY`
    fn number_of(&self, name: &[u8]) -> Option<u32>;
}

/// What a variable has, or what a function takes or gives back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Type {
    Int,
    Float,
}

impl Type {
    fn from_name(word: &[u8]) -> Option<Type> {
        match word {
            b"INT" => Some(Type::Int),
            b"FLOAT" => Some(Type::Float),
            _ => None,
        }
    }

    fn from_letter(letter: u8) -> Type {
        if letter == VAR_FLOAT {
            Type::Float
        } else {
            Type::Int
        }
    }

    fn letter(self) -> u8 {
        match self {
            Type::Int => VAR_INT,
            Type::Float => VAR_FLOAT,
        }
    }
}

/// Writes the errors to the log.
pub struct Report {
    file: String,
    line: i32,
    has_errors: bool,
}

impl Report {
    pub fn new(file: &[u8]) -> Self {
        Report { file: words::show(file), line: 0, has_errors: false }
    }

    fn error(&mut self, what: impl Display) {
        log!("ERROR:  {}(line {}), {what}", self.file, self.line);
        self.has_errors = true;
    }
}

// ---- what the game asks for

#[derive(Default)]
pub struct CompilerState {
    /// What's in DEFINE.TXT, and the numbers of the texts
    definitions: Definitions,
    /// For the message on the screen
    pub has_errors: bool,
}

impl Files for Game {
    fn run_file(&self, script: &[u8]) -> Option<(u32, &[u8])> {
        let index = self.sdf_find_filetype(script, SDF_FILE_IS_RUN);
        (index != NULL).then(|| (self.sdf_index_to_num(index) as u32, self.sdf_file(index)))
    }

    fn number_of(&self, name: &[u8]) -> Option<u32> {
        let index = self.sdf_find_index(name);
        (index != NULL).then(|| self.sdf_index_to_num(index) as u32)
    }
}

impl Game {
    /// Reads DEFINE.TXT, and the numbers of the texts.  Returns FALSE if DEFINE.TXT isn't there.
    pub fn load_definitions(&mut self) -> bool {
        let index = self.sdf_find_index("DEFINE.TXT");
        if index == NULL {
            log!("ERROR:  DEFINE.TXT could not be found in the database");
            return false;
        }
        log!("INFO:   Setting up the global #defines...");
        let mut definitions = Definitions::new(self.sdf_file(index), &mut Report::new(b"DEFINE.TXT"));
        let texts = self.sdf_find_index("TEXTS.TXT");
        if texts != NULL {
            definitions.read(self.sdf_file(texts), Scope::Everywhere, &mut Report::new(b"TEXTS.TXT"));
        }
        for (i, property) in definitions.properties.iter().enumerate() {
            self.object.property_type[i] = property.kind;
            self.object.property_offset[i] = property.offset;
        }
        self.compiler.definitions = definitions;
        true
    }

    /// Does the first stage for every script that has one of the flags.  Those with errors lose their .RUN file.
    /// Returns TRUE if there weren't any.
    pub fn make_script_headers(&mut self, mask: u8) -> bool {
        self.compile_stage(1, SDF_FILE_IS_SRC, mask, |game, index, script| {
            let run = make_header(script, game.sdf_file(index), &game.compiler.definitions);
            game.replace_run_file(script, run)
        })
    }

    /// The second stage, for the same scripts.
    pub fn compile_scripts(&mut self, mask: u8) -> bool {
        self.compile_stage(2, SDF_FILE_IS_SRC, mask, |game, index, script| {
            let Some((_, header)) = game.run_file(script) else {
                log!("ERROR:  Header file for {}.SRC wasn't generated, can't compile", words::show(script));
                return false;
            };
            let run = compile(script, game.sdf_file(index), header, &game.compiler.definitions, game);
            game.replace_run_file(script, run)
        })
    }

    /// The last stage, for all scripts.  When one of them is deleted because of an error, it starts again without
    /// it.
    pub fn link_scripts(&mut self) {
        while !self.compile_stage(3, SDF_FILE_IS_RUN, SDF_ALL, |game, index, script| {
            if DEVTOOL {
                log!("INFO:     Linking {}.RUN", words::show(script));
            }
            let Some(run) = link(script, game.sdf_file(index), game) else {
                return game.replace_run_file(script, None);
            };
            // It has the same size, and it has to stay where it is, because it may be running
            let data = game.sdf_index_get_data(index);
            game.mem.slice_mut(data, run.len() as u32).copy_from_slice(&run);
            true
        }) {}
    }

    /// Does the work for every file of a type.  It gets where the file is in the index, and its name.
    fn compile_stage(
        &mut self,
        stage: i32,
        filetype: u8,
        mask: u8,
        work: impl Fn(&mut Game, Ptr, &[u8]) -> bool,
    ) -> bool {
        log!("INFO:   Performing stage {stage} of compilation...");
        let mut has_errors = false;
        for i in 0..self.datafile.sdf_num_files as u32 {
            if stage == 3 {
                self.startup_refresh();
            }
            let index = self.datafile.sdf_index + (i << 4);
            let kind = self.mem[index + 4];
            if kind & mask != 0 && kind & 15 == filetype {
                let script = self.mem.slice(index + 8, 8).split(|letter| *letter == 0).next().unwrap_or_default();
                let script = script.to_vec();
                if !work(self, index, &script) {
                    has_errors = true;
                    log!("FOUND:    Found error in stage {stage} of {}", words::show(&script));
                }
            }
        }
        if has_errors {
            log!("INFO:   Had trouble with at least one of the files...");
            self.compiler.has_errors = true;
        } else {
            log!("INFO:   Completed stage {stage} of compilation...");
        }
        !has_errors
    }

    /// Puts a compiled script in place of the old one.  If there's none, because of an error, the old one is
    /// deleted.
    fn replace_run_file(&mut self, script: &[u8], run: Option<Vec<u8>>) -> bool {
        let mut index = self.sdf_find_filetype(script, SDF_FILE_IS_RUN);
        let old = if index != NULL { self.sdf_index_get_data(index) } else { NULL };
        let Some(run) = run else {
            if index != NULL {
                self.mem.free(old);
                self.mem[index + 4] = SDF_FILE_IS_UNUSED;
            }
            return false;
        };
        if index == NULL && !self.sdf_has_index_room() {
            log!("ERROR:  {} : No room left to add file, program must be restarted", words::show(script));
            return false;
        }
        let size = run.len() as u32;
        let data = self.mem.malloc(size);
        if data == NULL {
            log!("ERROR:  {} : Not enough memory", words::show(script));
            return false;
        }
        if index == NULL {
            index = self.sdf_get_new_index();
            if index == NULL {
                self.mem.free(data);
                return false;
            }
        }
        self.mem.slice_mut(data, size).copy_from_slice(&run);
        self.sdf_index_set_data(index, data);
        self.sdf_write_unsigned_int(index + 4, size);
        self.mem[index + 4] = SDF_FILE_IS_RUN;
        self.mem.fill(index + 8, 0, 8);
        self.mem.slice_mut(index + 8, script.len() as u32).copy_from_slice(script);
        self.mem.free(old);
        true
    }
}
