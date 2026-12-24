// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Names for the values in the game's memory.
//!
//! The scripts read and change the characters by themselves, so what a character is made of has to
//! stay at the same place in the memory.  [`record!`] gives a name and a type to those places:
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

/// Makes a function for each field of a record, which tells where it is.
///
/// A field is written as `name: type = position, "name in the scripts";`.  With `name[4]` there are
/// 4 of them in a row, and the function takes the number of one.
macro_rules! record {
    ($record:ident { $($(#[$doc:meta])* $field:ident $([$count:literal])?: $ty:ty = $at:literal $(, $script:literal)*;)* }) => {
        // The names are there to be used sooner or later
        #[allow(dead_code)]
        impl $record {
            $(record!(@field $(#[$doc])* $field $([$count])?: $ty = $at);)*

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
            Field::new(self.ptr() + $at)
        }
    };
    (@field $(#[$doc:meta])* $field:ident[$count:literal]: $ty:ty = $at:literal) => {
        $(#[$doc])*
        #[inline(always)]
        pub fn $field(self, number: u32) -> Field<$ty> {
            Field::new(self.ptr() + $at + number * size_of::<$ty>() as u32)
        }
    };
}
pub(crate) use record;
