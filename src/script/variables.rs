// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The variables of the scripts, and the properties of the objects, like `self.hits`.

use crate::prelude::*;

// The types of the variables and properties
pub const VAR_INT: u8 = b'I';
pub const VAR_FLOAT: u8 = b'F';
// Only properties have these
pub const VAR_STRING: u8 = b'S';
pub const VAR_TEXT: u8 = b'T';
pub const VAR_BYTE: u8 = b'B';
pub const VAR_WORD: u8 = b'W';
pub const VAR_FILE: u8 = b'P'; // The data of a file
pub const VAR_ITEM: u8 = b'E'; // The number of an item, in two bytes that aren't together

/// Scripts have integers and floats, and they turn one into the other when they have to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Number {
    Int(i32),
    Float(f32),
}

impl Number {
    pub fn int(self) -> i32 {
        match self {
            Number::Int(value) => value,
            Number::Float(value) => value as i32,
        }
    }

    pub fn float(self) -> f32 {
        match self {
            Number::Int(value) => value as f32,
            Number::Float(value) => value,
        }
    }
}

/// The variables of a function that's running.  The first ones are its arguments.
#[derive(Default)]
pub struct Variables {
    pub ints: [i32; MAX_VARIABLE as usize],
    pub floats: [f32; MAX_VARIABLE as usize],
}

/// Something that a script can read and change.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    Int(usize),
    Float(usize),
    /// The number of the property, and where it is
    Property(u8, Ptr),
    /// The code isn't of a variable
    Invalid(u8),
}

impl Game {
    /// Finds which variable or property a command is about.  A property has one more byte at `address`, which
    /// goes past it.
    pub fn script_place(&self, code: u8, address: &mut Ptr, variables: &Variables) -> Place {
        let number = (code & (MAX_VARIABLE - 1)) as usize;
        match code & 224 {
            128 => Place::Int(number),
            160 => {
                // The variable has the start of the object's data...
                let property = self.mem[*address];
                *address += 1;
                let offset = self.object.property_offset[property as usize] as u32;
                Place::Property(property, variables.ints[number] as u32 + offset)
            }
            192 => Place::Float(number),
            _ => Place::Invalid(code),
        }
    }

    /// What's in a variable or property.  Strings and text are a pointer...  Can be used with FileWriteByte...
    pub fn place_value(&self, place: Place, variables: &Variables) -> Option<Number> {
        Some(match place {
            Place::Int(number) => Number::Int(variables.ints[number]),
            Place::Float(number) => Number::Float(variables.floats[number]),
            Place::Property(property, at) => match self.object.property_type[property as usize] {
                VAR_INT => Number::Int(self.mem.i32(at)),
                VAR_FLOAT => Number::Float(self.mem.f32(at)),
                VAR_BYTE => Number::Int(self.mem[at] as i32),
                VAR_WORD => Number::Int(self.mem.u16(at) as i32),
                VAR_FILE => Number::Int(self.model_slot_get_ptr(at) as i32),
                VAR_ITEM => Number::Int(self.item_at(at) as i32),
                _ => Number::Int(at as i32),
            },
            Place::Invalid(_) => return None,
        })
    }

    /// Changes a variable or property.  An integer can also be a pointer to a text, for the properties that
    /// have one.
    pub fn set_place(&mut self, place: Place, value: Number, variables: &mut Variables) {
        match place {
            Place::Int(number) => variables.ints[number] = value.int(),
            Place::Float(number) => variables.floats[number] = value.float(),
            Place::Property(property, at) => match (self.object.property_type[property as usize], value) {
                (VAR_INT, _) => self.mem.set_i32(at, value.int()),
                (VAR_FLOAT, _) => self.mem.set_f32(at, value.float()),
                (VAR_BYTE, _) => self.mem[at] = value.int() as u8,
                (VAR_WORD, _) => self.mem.set_u16(at, value.int() as u16),
                (VAR_FILE, Number::Int(file)) => self.model_slot_set_ptr(at, file as u32),
                (VAR_ITEM, _) => {
                    self.put_item(at, value.int());
                }
                (VAR_STRING, Number::Int(text)) => self.set_text_property(at, text as u32, 15),
                (VAR_TEXT, Number::Int(text)) => self.set_text_property(at, text as u32, 63),
                (_, Number::Int(_)) => {}
                (kind, Number::Float(_)) => {
                    // Strings and text can't get a float copied into 'em...
                    log!("ERROR:  Invalid property {}-{} for f_equals command", property, kind as char);
                }
            },
            Place::Invalid(code) => {
                let command = if matches!(value, Number::Int(_)) { "equals" } else { "f_equals" };
                log!("ERROR:  Invalid variable {} for {} command", code, command);
            }
        }
    }

    /// Copies a text up to its end, or up to `longest` letters.
    fn set_text_property(&mut self, to: Ptr, from: Ptr, longest: u32) {
        let mut length = 0;
        while length < longest && self.mem[from + length] != 0 {
            self.mem[to + length] = self.mem[from + length];
            length += 1;
        }
        self.mem[to + length] = 0;
    }

    /// Adds something to a variable or property, and gives back what it was before.  Strings and text can't
    /// do that.
    pub fn add_to_place(&mut self, place: Place, amount: i32, variables: &mut Variables) -> Option<Number> {
        let old = self.place_value(place, variables)?;
        match place {
            Place::Int(number) => variables.ints[number] += amount,
            Place::Float(number) => variables.floats[number] += amount as f32,
            Place::Property(property, at) => match self.object.property_type[property as usize] {
                VAR_INT => self.mem.set_i32(at, old.int() + amount),
                VAR_FLOAT => self.mem.set_f32(at, old.float() + amount as f32),
                VAR_BYTE => self.mem[at] += amount as u8,
                VAR_WORD => self.mem.set_u16(at, (old.int() + amount) as u16),
                VAR_ITEM => {
                    self.put_item(at, old.int() + amount);
                }
                _ => return None,
            },
            Place::Invalid(_) => return None,
        }
        Some(old)
    }

    /// Reads a number that's written in the script, right after its command.
    pub fn script_number(&mut self, kind: u8, address: &mut Ptr, file_start: Ptr) -> Option<Number> {
        let at = *address;
        let (value, size) = match kind {
            0 => (Number::Int(0), 0),
            1 => (Number::Int(1), 0),
            2 => (Number::Float(1.0), 0),
            3 => (Number::Int(self.mem.i8(at) as i32), 1),
            4 => (Number::Int(self.sdf_read_unsigned_short(at) as i16 as i32), 2),
            5 => (Number::Int(self.sdf_read_unsigned_int(at) as i32), 4),
            6 => (Number::Float(self.sdf_read_float(at)), 4),
            7 => return None,
            8 => {
                // File-relative pointer offset
                let offset = self.sdf_read_unsigned_int(at);
                (Number::Int(if offset != 0 { (file_start + offset) as i32 } else { 0 }), 4)
            }
            9 => {
                // File data reference by SDF file number
                let file = self.sdf_read_unsigned_int(at);
                (Number::Int(if file < 65535 { self.sdf_get_file_data(file as i32) as i32 } else { 0 }), 4)
            }
            _ => {
                log!("ERROR:  Invalid extended at 0x{:04x}", kind | 224);
                return None;
            }
        };
        *address += size;
        Some(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Properties number 0, 1, 2... of these types, 100 bytes from each other.
    fn game_with(types: &[u8]) -> (Box<Game>, Ptr) {
        let mut game = Box::<Game>::default();
        for (i, kind) in types.iter().enumerate() {
            game.object.property_type[i] = *kind;
            game.object.property_offset[i] = i as u16 * 100;
        }
        let object = game.mem.malloc(1000);
        (game, object)
    }

    #[test]
    fn numbers_fit_in_the_property() {
        let types = [VAR_INT, VAR_FLOAT, VAR_BYTE, VAR_WORD];
        let (mut game, object) = game_with(&types);
        let mut variables = Variables::default();
        let kept = [Number::Int(70000), Number::Float(70000.0), Number::Int(70000 & 255), Number::Int(70000 & 65535)];
        for value in [Number::Int(70000), Number::Float(70000.75)] {
            for (i, kept) in kept.into_iter().enumerate() {
                let place = Place::Property(i as u8, object + i as u32 * 100);
                game.set_place(place, value, &mut variables);
                let kept = if types[i] == VAR_FLOAT { value } else { kept };
                assert_eq!(game.place_value(place, &variables).map(Number::float), Some(kept.float()));
            }
        }
    }

    #[test]
    fn increments_give_back_the_old_value() {
        let (mut game, object) = game_with(&[VAR_BYTE, VAR_WORD, VAR_FLOAT, VAR_TEXT]);
        let mut variables = Variables::default();
        for (i, old, new) in [(0, 0, 255), (1, 0, 65535), (2, 0, -1)] {
            let place = Place::Property(i, object + i as u32 * 100);
            assert_eq!(game.add_to_place(place, -1, &mut variables).map(Number::int), Some(old));
            assert_eq!(game.place_value(place, &variables).map(Number::int), Some(new));
        }
        assert_eq!(game.add_to_place(Place::Property(3, object + 300), 1, &mut variables), None);
        assert_eq!(game.mem[object + 300], 0, "a text doesn't change");
    }

    #[test]
    fn items_have_big_numbers() {
        let (mut game, _) = game_with(&[VAR_ITEM]);
        let mut variables = Variables::default();
        game.item.types.get_mut(300).unwrap().script = 1000;
        let slot = Character::nth(3).weapon(0);
        let place = Place::Property(0, slot.ptr());
        game.set_place(place, Number::Int(300), &mut variables);
        assert_eq!(game.place_value(place, &variables), Some(Number::Int(300)));
        for wrong in [301, 4096, 65536, -1] {
            game.set_place(place, Number::Int(wrong), &mut variables);
            assert_eq!(game.mem.item(slot), 300, "{wrong} isn't an item");
        }
        assert_eq!(game.add_to_place(place, 1, &mut variables), Some(Number::Int(300)));
        assert_eq!(game.mem.item(slot), 300);
        game.set_place(place, Number::Float(255.0), &mut variables);
        assert_eq!(game.add_to_place(place, -1, &mut variables), Some(Number::Int(255)));
        assert_eq!(game.mem.item(slot), 254);
    }

    #[test]
    fn long_texts_are_cut() {
        let (mut game, object) = game_with(&[VAR_STRING]);
        let text = game.mem.malloc(100);
        game.mem.set_str(text, "The quick brown fox");
        let place = Place::Property(0, object);
        game.set_place(place, Number::Int(text as i32), &mut Variables::default());
        assert_eq!(game.mem.str(object), "The quick brown");
    }
}
