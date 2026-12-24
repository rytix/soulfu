// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Turns the lines of a script into instructions.

use super::definitions::{Definitions, Scope};
use super::expression::{Data, Expression, Kind, Token};
use super::run_file::{find_function, find_own_function, place_function, place_text};
use super::words::{show, text_of, Source, Word};
use super::{Files, Report, Type};
use crate::base::mem::{scan_float, scan_int};
use crate::script::instructions::*;
use crate::script::variables::VAR_FLOAT;

/// The second stage of the compilation: puts the instructions after the header.  All scripts must have a header
/// by now, because that's how the others know their functions.  Returns None if there's something wrong.
pub fn compile(
    script: &[u8],
    source: &[u8],
    header: &[u8],
    definitions: &Definitions,
    files: &dyn Files,
) -> Option<Vec<u8>> {
    let mut report = Report::new(script);
    let mut definitions = definitions.clone();
    definitions.read(source, Scope::Script, &mut report);
    let mut compiler = Compiler {
        script,
        files,
        definitions,
        report,
        run: header.to_vec(),
        result: Type::Int,
        ints: Variables::default(),
        floats: Variables::default(),
        blocks: vec![],
        depth: 0,
        needs_block: false,
    };
    let mut source = Source::new(source);
    while let Some(indent) = source.next_line() {
        compiler.report.line = source.line;
        if source.has_code() {
            compiler.read_line(indent, &mut source);
        }
    }
    compiler.finish()
}

/// The jumps over the lines that are inside of an if, an else or a while.  They have the place where the jump
/// has its destination.
#[derive(Clone, Copy)]
enum Block {
    If(usize),
    Else(usize),
    /// Where the condition starts, and the jump that leaves
    While(usize, usize),
}

/// The variables of one type in the current function.
#[derive(Default)]
struct Variables {
    count: usize,
    is_set: [bool; MAX_VARIABLE as usize],
}

struct Compiler<'a> {
    script: &'a [u8],
    files: &'a dyn Files,
    definitions: Definitions,
    report: Report,
    /// The header, and the instructions until now
    run: Vec<u8>,
    /// What the current function gives back
    result: Type,
    ints: Variables,
    floats: Variables,
    /// The last one at each depth.  They stay here when they end
    blocks: Vec<Option<Block>>,
    /// How deep the last line was
    depth: usize,
    /// The last line was an if, an else or a while, so the next one has to be deeper
    needs_block: bool,
}

impl Compiler<'_> {
    fn read_line(&mut self, indent: usize, source: &mut Source) {
        if indent == 0 {
            self.definitions.leave_function();
            self.ints = Variables::default();
            self.floats = Variables::default();
        }
        let words = self.definitions.read_words(source);
        if source.has_open_text {
            self.report.error("A text has no end, or more than 125 letters");
        }
        let Some(first) = words.first() else { return };
        if self.needs_block && indent <= self.depth {
            self.report.error("Conditional without a nest");
        }
        match (indent, Type::from_name(first)) {
            (0, _) => self.start_function(&words),
            (1, Some(kind)) => {
                for name in words[1..].iter().filter(|word| word[0] != b',') {
                    self.add_variable(kind, name, false);
                }
            }
            _ => self.add_statement(indent, words),
        }
    }

    // ---- functions and variables

    /// Reads a line like `int GetMax(int a, float b)`.
    fn start_function(&mut self, words: &[Word]) {
        if self.depth > 0 {
            self.end_function();
        }
        let result = Type::from_name(&words[0]);
        self.result = result.unwrap_or(Type::Int);
        let words = &words[result.is_some() as usize..];
        let Some(name) = words.first() else { return };
        let Some(entry) = find_own_function(&self.run, name).map(|function| function.entry) else {
            self.report.error(format!("Problem with function {} (corrupt header?)", show(name)));
            return;
        };
        place_function(&mut self.run, entry);
        // The name and the parenthesis come first
        let mut words = words.iter().skip(2);
        while let Some(word) = words.next() {
            if let Some(kind) = Type::from_name(word) {
                if let Some(name) = words.next() {
                    self.add_variable(kind, name, true);
                }
            }
        }
    }

    /// Every function ends like this, in case it has no return at the end.
    fn end_function(&mut self) {
        self.close_blocks(0, false);
        self.run.extend(match self.result {
            Type::Int => [PUSH_INT_1, OPCODE_RETURNINT],
            Type::Float => [PUSH_FLOAT_1, OPCODE_RETURNFLOAT],
        });
        self.depth = 0;
    }

    fn finish(mut self) -> Option<Vec<u8>> {
        if self.needs_block {
            self.report.error("Conditional without a nest");
        }
        self.end_function();
        if self.run.len() > u16::MAX as usize {
            self.report.error("The script is too long");
        }
        (!self.report.has_errors).then_some(self.run)
    }

    /// From now on, the name stands for something like I0.
    fn add_variable(&mut self, kind: Type, name: &Word, is_set: bool) {
        let variables = match kind {
            Type::Int => &mut self.ints,
            Type::Float => &mut self.floats,
        };
        let number = variables.count;
        if number < variables.is_set.len() {
            variables.is_set[number] = is_set;
            variables.count += 1;
            let value = format!("{}{number}", kind.letter() as char);
            self.definitions.add(name.clone(), value.as_bytes(), Scope::Function, &mut self.report);
        }
    }

    /// Variables need a value before they're used.
    fn check_variable(&mut self, opcode: u8, is_being_set: bool) {
        let (variables, letter) = match opcode {
            PUSH_INT_VARIABLE..PUSH_FLOAT_VARIABLE => (&mut self.ints, 'I'),
            PUSH_FLOAT_VARIABLE..PUSH_INT_0 => (&mut self.floats, 'F'),
            _ => return,
        };
        let number = opcode & (MAX_VARIABLE - 1);
        let is_set = &mut variables.is_set[number as usize];
        if !is_being_set {
            if !*is_set {
                self.report.error(format!("Variable {letter}{number:02} used before being set"));
            }
        } else if !(PUSH_PROPERTY..PUSH_FLOAT_VARIABLE).contains(&opcode) {
            *is_set = true;
        }
    }

    // ---- statements

    fn add_statement(&mut self, indent: usize, words: Vec<Word>) {
        if indent > self.depth && self.depth != 0 && self.block(self.depth).is_none() {
            self.report.error("Must have a conditional statement to indent");
        }
        let first = words[0].clone();
        self.close_blocks(indent, first == b"ELSE");
        self.depth = indent;
        self.needs_block = words.iter().any(|word| [&b"IF"[..], b"ELSE", b"WHILE"].contains(&&word[..]));

        let start = self.run.len();
        let mut tokens: Vec<Token> = vec![];
        for word in words {
            let token = self.read_token(word, tokens.last());
            tokens.push(token);
        }
        let expression = Expression::new(tokens, &mut self.report);
        self.write(&expression);

        if !self.report.has_errors && (first == b"IF" || first == b"WHILE") {
            // The jump is the last instruction
            let jump = self.run.len() - 2;
            if self.run[jump - 1] == OPCODE_IFFALSEJUMP {
                self.blocks.resize(self.blocks.len().max(indent + 1), None);
                self.blocks[indent] = Some(if first == b"IF" { Block::If(jump) } else { Block::While(start, jump) });
            } else {
                self.report.error("Praxis syllabication error");
            }
        }
    }

    fn block(&self, depth: usize) -> Option<Block> {
        self.blocks.get(depth).copied().flatten()
    }

    /// Ends everything that's deeper than the next line, which is where the jumps go to.
    fn close_blocks(&mut self, indent: usize, is_else: bool) {
        for depth in (indent.max(1)..self.depth).rev() {
            match self.block(depth) {
                Some(Block::If(jump)) => {
                    if is_else && depth == indent {
                        // The lines of the if go past those of the else
                        self.blocks[depth] = Some(Block::Else(self.run.len() + 1));
                        self.run.extend([OPCODE_JUMP, 0, 0]);
                    }
                    self.jump_to_here(jump);
                }
                Some(Block::Else(jump)) => self.jump_to_here(jump),
                Some(Block::While(start, jump)) => {
                    self.run.push(OPCODE_JUMP);
                    self.run.extend((start as u16).to_be_bytes());
                    self.jump_to_here(jump);
                }
                None => {}
            }
        }
    }

    fn jump_to_here(&mut self, jump: usize) {
        let here = self.run.len() as u16;
        self.run[jump..jump + 2].copy_from_slice(&here.to_be_bytes());
    }

    fn write(&mut self, expression: &Expression) {
        let mut is_being_set = false;
        // The jumps do everything for an else
        for token in expression.in_order().filter(|token| token.text != b"ELSE") {
            self.check_variable(token.opcode, is_being_set);
            // What = sets comes right after it
            is_being_set = matches!(token.opcode, OPCODE_EQUALS | OPCODE_F_EQUALS);

            self.run.push(token.opcode);
            let number = match token.data {
                Data::Number(number) => number,
                Data::None => 0,
                Data::Text => {
                    if !place_text(&mut self.run, text_of(&token.text)) {
                        self.report.error(format!("Problem with text {} (corrupt header?)", show(&token.text)));
                    }
                    0
                }
            };
            self.run.extend(&number.to_be_bytes()[4 - data_size(token.opcode)..]);
            if token.opcode == OPCODE_CALLFUNCTION {
                self.run.extend([0; 16]);
                self.run.extend(&token.text);
                self.run.push(0);
            }
            match token.conversion {
                Some(Type::Int) => self.run.push(OPCODE_TOINT),
                Some(Type::Float) => self.run.push(OPCODE_TOFLOAT),
                None => {}
            }
        }
    }

    // ---- what the words mean

    fn read_token(&mut self, word: Word, previous: Option<&Token>) -> Token {
        if matches!(word[0], b'(' | b')' | b',') {
            return Token::new(word, Kind::Separator, 0);
        }
        if let Some((_, opcode, takes)) = OPERATORS.iter().find(|(symbol, ..)| symbol.as_bytes() == word) {
            let is_negative = *opcode == OPCODE_SUBTRACT
                && previous.is_some_and(|token| token.kind != Kind::Value && token.text[0] != b')');
            let (opcode, takes) = if is_negative { (OPCODE_NEGATE, 1) } else { (*opcode, *takes) };
            return Token { takes, ..Token::new(word, Kind::Operator, opcode) };
        }
        if let Some((opcode, data, kind)) = self.read_value(&word) {
            return Token { data, result: Some(kind), ..Token::new(word, Kind::Value, opcode) };
        }
        self.read_function(word)
    }

    fn read_value(&self, word: &[u8]) -> Option<(u8, Data, Type)> {
        match word[0] {
            b'I' | b'F' => self.read_variable(word),
            b'0'..=b'9' | b'-' => read_number(word),
            // It becomes another instruction when everything is linked
            b'"' => Some((PUSH_INT_32, Data::Text, Type::Int)),
            _ => None,
        }
    }

    /// I5 and F5 are variables, and I5.8 is property 8 of the object in I5.
    fn read_variable(&self, word: &[u8]) -> Option<(u8, Data, Type)> {
        let digits = word[1..].iter().take(2).take_while(|letter| letter.is_ascii_digit()).count();
        let (number, rest) = word[1..].split_at(digits);
        let number = scan_int(number).filter(|number| *number < MAX_VARIABLE as i32)? as u8;
        if word[0] == b'F' {
            return Some((PUSH_FLOAT_VARIABLE + number, Data::None, Type::Float));
        }
        let property = rest.strip_prefix(b".").and_then(scan_int).filter(|property| *property >= 0);
        let Some(property) = property else {
            return Some((PUSH_INT_VARIABLE + number, Data::None, Type::Int));
        };
        let is_float = self.definitions.properties.get(property as usize).is_some_and(|i| i.kind == VAR_FLOAT);
        let kind = if is_float { Type::Float } else { Type::Int };
        Some((PUSH_PROPERTY + number, Data::Number(property), kind))
    }

    fn read_function(&mut self, word: Word) -> Token {
        let (opcode, arguments, result) = match &word[..] {
            b"ELSE" => return Token::new(word, Kind::Function, OPCODE_CALLFUNCTION),
            b"RETURN" if self.result == Type::Int => (OPCODE_RETURNINT, vec![Type::Int], None),
            b"RETURN" => (OPCODE_RETURNFLOAT, vec![Type::Float], None),
            name => {
                if let Some((_, opcode, arguments, result)) = FUNCTIONS.iter().find(|i| i.0.as_bytes() == name) {
                    let arguments = arguments.bytes().map(Type::from_letter).collect();
                    (*opcode, arguments, result.bytes().next().map(Type::from_letter))
                } else if let Some((_, function)) = find_function(self.files, self.script, name) {
                    (OPCODE_CALLFUNCTION, function.arguments(), Some(function.result()))
                } else {
                    self.report.error(format!("Unrecognized symbol {} found", show(name)));
                    return Token::new(word, Kind::Function, OPCODE_CALLFUNCTION);
                }
            }
        };
        let takes = arguments.len() as i32;
        Token { result, takes, arguments: Some(arguments), ..Token::new(word, Kind::Function, opcode) }
    }
}

fn read_number(word: &[u8]) -> Option<(u8, Data, Type)> {
    if word.contains(&b'.') {
        let number = scan_float(word)?;
        let opcode = if number == 1.0 { PUSH_FLOAT_1 } else { PUSH_FLOAT };
        return Some((opcode, Data::Number(number.to_bits() as i32), Type::Float));
    }
    let number = scan_int(word)?;
    let opcode = match number {
        0 => PUSH_INT_0,
        1 => PUSH_INT_1,
        -128..=127 => PUSH_INT_8,
        -32768..=32767 => PUSH_INT_16,
        _ => PUSH_INT_32,
    };
    Some((opcode, Data::Number(number), Type::Int))
}
