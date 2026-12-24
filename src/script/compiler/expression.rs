// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Figures out in which order a line of a script has to be done, and with which types.
//!
//! The scripts have A + B * C, but the instructions want A, B, C, *, +: the values come before what uses them.

use super::words::Word;
use super::{Report, Type};
use crate::script::instructions::*;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Value,
    Operator,
    Function,
    /// Parentheses and commas
    Separator,
}

/// What comes after the instruction.
#[derive(Debug, PartialEq)]
pub enum Data {
    None,
    Number(i32),
    /// The number of a text, which isn't known until everything is linked
    Text,
}

/// A word of the line, and what it does.
pub struct Token {
    pub text: Word,
    pub kind: Kind,
    pub opcode: u8,
    pub data: Data,
    /// The type of what it leaves on the stack.  None if it isn't known yet
    pub result: Option<Type>,
    /// How many values it takes from the stack
    pub takes: i32,
    /// The types of those values.  Operators take any type
    pub arguments: Option<Vec<Type>>,
    /// What the result has to be turned into for the one that takes it
    pub conversion: Option<Type>,
}

impl Token {
    pub fn new(text: Word, kind: Kind, opcode: u8) -> Self {
        Token { text, kind, opcode, data: Data::None, result: None, takes: 0, arguments: None, conversion: None }
    }

    /// 1 if it opens a parenthesis, and -1 if it closes one.
    fn nesting(&self) -> i32 {
        match self.text[0] {
            b'(' => 1,
            b')' => -1,
            _ => 0,
        }
    }

    /// What has a higher priority is done first.
    fn priority(&self) -> Option<i32> {
        match (self.kind, self.opcode) {
            (Kind::Operator, OPCODE_INCREMENT | OPCODE_DECREMENT) => Some(9),
            (Kind::Operator, OPCODE_LOGICALNOT | OPCODE_NEGATE) => Some(8),
            (Kind::Function, _) => Some(7),
            (Kind::Operator, OPCODE_MULTIPLY | OPCODE_DIVIDE | OPCODE_MODULUS) => Some(6),
            (Kind::Operator, OPCODE_ADD | OPCODE_SUBTRACT) => Some(5),
            (Kind::Operator, OPCODE_BITWISEAND..=OPCODE_BITWISERIGHT) => Some(4),
            (Kind::Operator, OPCODE_ISEQUAL..=OPCODE_ISLESSER) => Some(3),
            (Kind::Operator, OPCODE_LOGICALAND | OPCODE_LOGICALOR) => Some(2),
            (Kind::Separator, _) if self.text[0] == b',' => Some(1),
            (Kind::Operator, OPCODE_EQUALS) => Some(0),
            _ => None,
        }
    }
}

pub struct Expression {
    tokens: Vec<Token>,
    /// The numbers of the tokens, in the order that they're done
    order: Vec<usize>,
}

impl Expression {
    pub fn new(tokens: Vec<Token>, report: &mut Report) -> Self {
        let mut expression = Expression { tokens, order: vec![] };
        if expression.tokens.iter().map(Token::nesting).sum::<i32>() == 0 {
            expression.sort(0..expression.tokens.len(), false);
        } else {
            report.error("Unbalanced parentheses");
        }
        expression.find_types(report);
        expression
    }

    pub fn in_order(&self) -> impl Iterator<Item = &Token> {
        self.order.iter().map(|i| &self.tokens[*i])
    }

    // ---- the order

    /// Puts a part of the line in order.  If it's too complex, that's done with the parts at both sides of what
    /// has the lowest priority.
    fn sort(&mut self, mut part: Range<usize>, changes_signs: bool) {
        // A - (B + C) is right like this, but A - B + C has to be A - (B - C)
        if changes_signs {
            let mut level = 0;
            for token in &mut self.tokens[part.clone()] {
                level += token.nesting();
                if level == 0 && token.kind == Kind::Operator {
                    token.opcode = match token.opcode {
                        OPCODE_ADD => OPCODE_SUBTRACT,
                        OPCODE_SUBTRACT => OPCODE_ADD,
                        opcode => opcode,
                    };
                }
            }
        }

        // Ignore parentheses around everything...  Those of (A) + (B) too, so the lowest level isn't always 0
        while !part.is_empty() && self.tokens[part.start].nesting() == 1 && self.tokens[part.end - 1].nesting() == -1 {
            part = part.start + 1..part.end - 1;
        }
        if part.is_empty() {
            return;
        }
        let mut level = 0;
        let mut levels = vec![];
        for i in part.clone() {
            let nesting = self.tokens[i].nesting();
            level += nesting;
            if nesting == 0 {
                levels.push((i, level));
            }
        }
        let lowest_level = levels.iter().map(|(_, level)| *level).min();
        let has_groups = self.tokens[part.clone()].iter().any(|token| token.nesting() == 1);

        let mut lowest: Option<(i32, usize)> = None;
        let mut highest = 0;
        for (i, _) in levels.into_iter().filter(|(_, level)| Some(*level) == lowest_level) {
            let Some(priority) = self.tokens[i].priority() else { continue };
            highest = highest.max(priority);
            // Of several * or /, the last one is done last
            if lowest.is_none_or(|(lowest, _)| priority < lowest || (priority == 6 && lowest == 6)) {
                lowest = Some((priority, i));
            }
        }
        match lowest {
            None => self.sort_simple(part, true),
            Some((priority, _)) if priority == highest && !has_groups && !matches!(priority, 0 | 1 | 7) => {
                self.sort_simple(part, false)
            }
            Some((_, lowest)) => self.sort_sides(part, lowest),
        }
    }

    /// Everything has the same priority, so it goes from left to right.
    fn sort_simple(&mut self, part: Range<usize>, has_only_values: bool) {
        for i in part.clone() {
            if self.tokens[i].kind != Kind::Operator {
                if has_only_values {
                    self.place_value(&part, i);
                }
            } else if matches!(self.tokens[i].opcode, OPCODE_INCREMENT | OPCODE_DECREMENT) {
                self.place(i);
                self.place_value(&part, i.wrapping_sub(1));
            } else {
                self.place_value(&part, i.wrapping_sub(1));
                self.place_value(&part, i + 1);
                self.place(i);
            }
        }
    }

    fn sort_sides(&mut self, part: Range<usize>, middle: usize) {
        let (left, right) = (part.start..middle, middle + 1..part.end);
        match (self.tokens[middle].kind, self.tokens[middle].opcode) {
            (Kind::Function, _) | (Kind::Operator, OPCODE_EQUALS) => {
                self.sort(right, false);
                self.place(middle);
                self.sort(left, false);
            }
            (Kind::Operator, OPCODE_LOGICALNOT | OPCODE_NEGATE) => {
                self.sort(right, false);
                self.place(middle);
            }
            (_, opcode) => {
                self.sort(left, false);
                self.sort(right, opcode == OPCODE_SUBTRACT);
                self.place(middle);
            }
        }
    }

    fn place(&mut self, i: usize) {
        if self.tokens[i].kind != Kind::Separator && !self.order.contains(&i) {
            self.order.push(i);
        }
    }

    fn place_value(&mut self, part: &Range<usize>, i: usize) {
        if part.contains(&i) && self.tokens[i].kind == Kind::Value {
            self.place(i);
        }
    }

    // ---- the types

    /// Finds the type of every result, and where integers have to become floats or the other way around.
    fn find_types(&mut self, report: &mut Report) {
        let mut is_taken = vec![false; self.tokens.len()];
        for i in 0..self.order.len() {
            let token = self.order[i];
            // The last one that isn't taken yet is the last argument
            let count = self.tokens[token].takes.max(0) as usize;
            let taken: Vec<usize> =
                self.order[..i].iter().rev().copied().filter(|other| !is_taken[*other]).take(count).collect();
            for other in &taken {
                is_taken[*other] = true;
            }

            let mut needed = self.type_of_variable(i, report).or(Some(Type::Int));
            if self.tokens[token].opcode == OPCODE_EQUALS && i > 0 {
                needed = self.tokens[self.order[i - 1]].result;
            }
            let has_arguments = self.tokens[token].arguments.is_some();
            if count > 0 && !has_arguments {
                if taken.iter().any(|other| self.tokens[*other].result == Some(Type::Float)) {
                    needed = Some(Type::Float);
                }
                // Operators for floats come 32 after those for integers
                if needed == Some(Type::Float) && self.tokens[token].opcode <= OPCODE_NEGATE {
                    self.tokens[token].opcode += OPCODE_F_EQUALS - OPCODE_EQUALS;
                }
            }
            let opcode = self.tokens[token].opcode;
            if count > 0 && self.tokens[token].result.is_none() {
                let is_condition = (OPCODE_F_ISEQUAL..=OPCODE_F_LOGICALNOT).contains(&opcode);
                self.tokens[token].result = if is_condition { Some(Type::Int) } else { needed };
            }
            for (n, other) in taken.into_iter().enumerate() {
                if let Some(arguments) = &self.tokens[token].arguments {
                    needed = Some(arguments[count - 1 - n]);
                }
                if self.tokens[other].result != needed {
                    self.tokens[other].conversion = needed;
                }
            }
        }

        // One value has to be left at the end.  The variable that = sets doesn't count
        let is_setting = |token: &&Token| matches!(token.opcode, OPCODE_EQUALS | OPCODE_F_EQUALS);
        let left = self.in_order().map(|token| 1 - token.takes).sum::<i32>()
            - self.in_order().filter(is_setting).count() as i32;
        if left != 1 {
            report.error(format!("Wrong number of arguments ({} to -1)", -left));
        }
    }

    /// What =, ++ and -- change comes right after them.
    fn type_of_variable(&self, i: usize, report: &mut Report) -> Option<Type> {
        let opcode = self.tokens[self.order[i]].opcode;
        if !matches!(opcode, OPCODE_EQUALS | OPCODE_INCREMENT | OPCODE_DECREMENT) {
            return None;
        }
        let variable = self.order.get(i + 1).map(|other| &self.tokens[*other]);
        let Some(variable) = variable.filter(|i| (PUSH_INT_VARIABLE..PUSH_INT_0).contains(&i.opcode)) else {
            report.error("Invalid storage variable to left of =, ++, or, --");
            return None;
        };
        if opcode == OPCODE_EQUALS && i == 0 {
            report.error("Missing value to right of =");
        }
        variable.result
    }
}
