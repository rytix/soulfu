// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! What the rites of Priests do for a while: Ward takes a part of the next hits, and Bless makes weapons
//! better.  See `IRITES.SRC` for who gets them.
//!
//! It isn't in saved games.  Leaving the room or being defeated ends all of it.

use crate::prelude::*;

const WARD_FRAMES: u32 = 720;
const WARD_HITS: u8 = 3;
const BLESS_FRAMES: u32 = 480;
/// Only one hit in this time is better, or fast weapons would get much more out of it.
const BLESS_PAUSE: u32 = 12;

/// The frames are those when it's over.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Blessing {
    ward: u8,
    ward_hits: u8,
    ward_end: u32,
    bless: u8,
    bless_end: u32,
    bless_pause_end: u32,
    /// Until the Priest can consecrate again
    rest_end: u32,
}

impl Blessing {
    fn ward(&self, frame: u32) -> u8 {
        if self.ward_hits > 0 && frame < self.ward_end {
            self.ward
        } else {
            0
        }
    }

    fn bless(&self, frame: u32) -> u8 {
        if frame < self.bless_end {
            self.bless
        } else {
            0
        }
    }

    fn give_ward(&mut self, strength: u8, frame: u32) {
        (self.ward, self.ward_hits, self.ward_end) = (strength, WARD_HITS, frame + WARD_FRAMES);
    }

    fn give_bless(&mut self, strength: u8, frame: u32) {
        (self.bless, self.bless_end) = (strength, frame + BLESS_FRAMES);
    }

    /// What's left of the damage of a hit.  Something always gets through.
    fn absorb(&mut self, damage: u16, frame: u32) -> u16 {
        let ward = self.ward(frame) as u16;
        if ward == 0 || damage == 0 {
            return damage;
        }
        self.ward_hits -= 1;
        damage.saturating_sub(ward).max(1)
    }

    /// What a weapon does more now.
    fn bonus(&self, frame: u32) -> u8 {
        if frame < self.bless_pause_end {
            0
        } else {
            self.bless(frame)
        }
    }
}

#[derive(Clone)]
pub struct BlessingState {
    characters: [Blessing; MAX_CHARACTER as usize],
}

impl Default for BlessingState {
    fn default() -> Self {
        BlessingState { characters: [Blessing::default(); MAX_CHARACTER as usize] }
    }
}

impl BlessingState {
    pub(crate) fn delay_for_practice(&mut self, elapsed: u32) {
        for b in &mut self.characters {
            for time in [&mut b.ward_end, &mut b.bless_end, &mut b.bless_pause_end, &mut b.rest_end] {
                if *time != 0 {
                    *time = time.saturating_add(elapsed);
                }
            }
        }
    }

    /// The number belongs to another character now, or that one was defeated.
    pub fn forget(&mut self, character: u16) {
        self.characters[character as usize] = Blessing::default();
    }

    pub fn forget_all(&mut self) {
        *self = Self::default();
    }
}

impl Game {
    /// What Ward leaves of the damage of an attack, after the armor.
    pub fn blessing_absorb(&mut self, ch: Character, damage: u16) -> u16 {
        let frame = self.engine.main_game_frame;
        self.blessing.characters[ch.number() as usize].absorb(damage, frame)
    }
}

// ---- what the scripts ask for

const BLESSING_WARD: i32 = 0;
const BLESSING_BLESS: i32 = 1;
const BLESSING_BONUS: i32 = 2;
const BLESSING_REST: i32 = 3;

impl Game {
    /// Ward and Bless need their strength, and the rest a number of frames.  `BLESSING_BONUS` tells that a
    /// weapon used it.
    pub fn blessing_set(&mut self, character: i32, what: i32, value: i32) {
        let frame = self.engine.main_game_frame;
        let Some(blessing) = self.blessing.characters.get_mut(character as usize) else { return };
        match what {
            BLESSING_WARD => blessing.give_ward(value as u8, frame),
            BLESSING_BLESS => blessing.give_bless(value as u8, frame),
            BLESSING_BONUS => blessing.bless_pause_end = frame + BLESS_PAUSE,
            BLESSING_REST => blessing.rest_end = frame + value as u32,
            _ => log!("ERROR:  A script wanted to change {what} of a blessing"),
        }
    }

    pub fn blessing_get(&self, character: i32, what: i32) -> i32 {
        let frame = self.engine.main_game_frame;
        let Some(blessing) = self.blessing.characters.get(character as usize) else { return 0 };
        match what {
            BLESSING_WARD => blessing.ward(frame) as i32,
            BLESSING_BLESS => blessing.bless(frame) as i32,
            BLESSING_BONUS => blessing.bonus(frame) as i32,
            BLESSING_REST => blessing.rest_end.saturating_sub(frame) as i32,
            _ => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ward_takes_a_part_of_three_hits() {
        let mut blessing = Blessing::default();
        assert_eq!(blessing.absorb(5, 0), 5);
        blessing.give_ward(3, 100);
        assert_eq!(blessing.absorb(0, 101), 0, "that wasn't a hit");
        assert_eq!(blessing.absorb(5, 102), 2);
        assert_eq!(blessing.absorb(2, 103), 1);
        assert_eq!(blessing.absorb(1, 104), 1);
        assert_eq!((blessing.ward(105), blessing.absorb(5, 105)), (0, 5));
    }

    #[test]
    fn everything_ends() {
        let mut blessing = Blessing::default();
        blessing.give_ward(3, 100);
        blessing.give_bless(2, 100);
        assert_eq!((blessing.ward(100 + WARD_FRAMES - 1), blessing.ward(100 + WARD_FRAMES)), (3, 0));
        assert_eq!((blessing.bless(100 + BLESS_FRAMES - 1), blessing.bless(100 + BLESS_FRAMES)), (2, 0));
        assert_eq!(blessing.absorb(5, 100 + WARD_FRAMES), 5);
    }

    #[test]
    fn the_bonus_needs_a_pause() {
        let mut game = Box::<Game>::default();
        game.engine.main_game_frame = 50;
        game.blessing_set(3, BLESSING_BLESS, 2);
        assert_eq!((game.blessing_get(3, BLESSING_BONUS), game.blessing_get(4, BLESSING_BONUS)), (2, 0));
        game.blessing_set(3, BLESSING_BONUS, 0);
        assert_eq!((game.blessing_get(3, BLESSING_BONUS), game.blessing_get(3, BLESSING_BLESS)), (0, 2));
        game.engine.main_game_frame += BLESS_PAUSE;
        assert_eq!(game.blessing_get(3, BLESSING_BONUS), 2);
        game.blessing.forget(3);
        assert_eq!(game.blessing_get(3, BLESSING_BONUS), 0);
        assert_eq!(game.blessing_get(MAX_CHARACTER as i32, BLESSING_WARD), 0);
    }
}
