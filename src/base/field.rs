// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Names for the values in the game's memory.
//!
//! The scripts read and change characters, particles and windows by themselves, so what these are made
//! of has to stay at the same place in the memory.  [`record!`] gives a name and a type to those places:
//!
//! ```text
//! let ch = Character::nth(3);
//! self.mem.set(ch.frame(), self.mem.get(ch.frame()) + 1);
//! self.mem[ch.hits()] -= 1; // Single bytes can be used directly
//! ```

use crate::base::mem::{Mem, Ptr};
use std::marker::PhantomData;
use std::ops::{Index, IndexMut};

/// Where a value of type `T` is in the game's memory.
#[derive(Clone, Copy)]
pub struct Field<T> {
    at: Ptr,
    kind: PhantomData<T>,
}

impl<T> Field<T> {
    pub fn new(at: Ptr) -> Self {
        Field { at, kind: PhantomData }
    }

    /// The address, for the code that works with those.
    #[inline(always)]
    pub fn ptr(self) -> Ptr {
        self.at
    }
}

/// Something that a [`Field`] can have in it.
pub trait Value: Sized {
    fn read(mem: &Mem, at: Ptr) -> Self;
    fn write(self, mem: &mut Mem, at: Ptr);
}

macro_rules! values {
    ($($ty:ty: $get:ident $set:ident;)*) => {$(
        impl Value for $ty {
            #[inline(always)]
            fn read(mem: &Mem, at: Ptr) -> Self {
                mem.$get(at)
            }
            #[inline(always)]
            fn write(self, mem: &mut Mem, at: Ptr) {
                mem.$set(at, self);
            }
        }
    )*};
}

values! {
    u16: u16 set_u16;
    u32: u32 set_u32;
    f32: f32 set_f32;
}

impl<const N: usize> Value for [f32; N] {
    #[inline(always)]
    fn read(mem: &Mem, at: Ptr) -> Self {
        mem.floats(at)
    }
    #[inline(always)]
    fn write(self, mem: &mut Mem, at: Ptr) {
        mem.set_floats(at, &self);
    }
}

impl Mem {
    #[inline(always)]
    pub fn get<T: Value>(&self, field: Field<T>) -> T {
        T::read(self, field.at)
    }

    #[inline(always)]
    pub fn set<T: Value>(&mut self, field: Field<T>, value: T) {
        value.write(self, field.at);
    }
}

impl Index<Field<u8>> for Mem {
    type Output = u8;
    #[inline(always)]
    fn index(&self, field: Field<u8>) -> &u8 {
        &self[field.at]
    }
}

impl IndexMut<Field<u8>> for Mem {
    #[inline(always)]
    fn index_mut(&mut self, field: Field<u8>) -> &mut u8 {
        &mut self[field.at]
    }
}

/// Makes a type that tells where the data of something is, with a function for each of its fields.
///
/// A field is written as `name: type = position, "name in the scripts";`.  With `name[4]` there are
/// 4 of them in a row, and the function takes the number of one.
macro_rules! record {
    (
        $(#[$about:meta])*
        $record:ident $(, $count:ident of $size:ident bytes at $start:ident)? {
            $($(#[$doc:meta])* $field:ident $([$number:literal])?: $ty:ty = $at:literal $(, $script:literal)*;)*
        }
    ) => {
        $(#[$about])*
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub struct $record(Ptr);

        // The names are there to be used sooner or later
        #[allow(dead_code)]
        impl $record {
            $(
                /// The one with this number, starting with 0.
                #[inline(always)]
                pub fn nth(number: u32) -> Self {
                    $record($start + number * $size as u32)
                }

                /// The one that has its data here, if there's one.
                pub fn from_ptr(at: Ptr) -> Option<Self> {
                    (Self::nth(0).0..=Self::nth($count as u32 - 1).0).contains(&at).then_some($record(at))
                }

                pub fn number(self) -> u16 {
                    ((self.0 - $start) as i32 / $size) as u16
                }
            )?

            /// For data that is somewhere else, or that was already checked.
            #[inline(always)]
            pub fn at(at: Ptr) -> Self {
                $record(at)
            }

            /// Where the data is, for the scripts and the code that works with addresses.
            #[inline(always)]
            pub fn ptr(self) -> Ptr {
                self.0
            }

            $(record!(@field $(#[$doc])* $field $([$number])?: $ty = $at);)*

            /// Position, type, size and names in the scripts of each field.
            #[cfg(test)]
            const FIELDS: &'static [(u32, &'static str, u32, &'static [&'static str])] =
                &[$(($at, stringify!($ty), size_of::<$ty>() as u32, &[$($script),*])),*];
        }
    };
    (@field $(#[$doc:meta])* $field:ident: $ty:ty = $at:literal) => {
        $(#[$doc])*
        #[inline(always)]
        pub fn $field(self) -> Field<$ty> {
            Field::new(self.0 + $at)
        }
    };
    (@field $(#[$doc:meta])* $field:ident[$number:literal]: $ty:ty = $at:literal) => {
        $(#[$doc])*
        #[inline(always)]
        pub fn $field(self, number: u32) -> Field<$ty> {
            Field::new(self.0 + $at + number * size_of::<$ty>() as u32)
        }
    };
}
pub(crate) use record;
