// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! Things that get in the way, such as doors and trees.  They can be seen through when they're between the camera and
//! the players, which depends on where they face.

use crate::prelude::*;

/// Something that a script asked for.
#[derive(Clone, Copy)]
struct SeeThrough {
    /// Another character can have the same number later, but with another script
    script: Ptr,
    /// It's never less solid than this
    least: u8,
    /// What it has now.  The script may change that for something else.
    alpha: u8,
}

pub struct SeeThroughState {
    characters: [Option<SeeThrough>; MAX_CHARACTER as usize],
}

impl Default for SeeThroughState {
    fn default() -> Self {
        Self { characters: [None; MAX_CHARACTER as usize] }
    }
}

/// How solid something is that faces there, for a camera with this right side.
fn alpha(front: [f32; 2], side: [f32; 2], least: u8) -> u8 {
    let [x, y] = side.map(|side| (side * 100.0) as i32 as f32);
    let dot = front[X] * (-0.01 * y) + front[Y] * (0.01 * x);
    ((dot * 200.0 + 192.0) as i32).clamp(least as i32, 255) as u8
}

impl Game {
    /// Changes all of them for another camera.
    pub fn see_through_from(&mut self, side: [f32; 2]) {
        for i in 0..MAX_CHARACTER as usize {
            let Some(thing) = self.see_through.characters[i] else { continue };
            let ch = Character::nth(i as u32);
            let is_there =
                self.object.main_character_on[i] != 0 && self.object.main_character_script_start[i] == thing.script;
            if is_there && self.mem[ch.alpha()] == thing.alpha {
                self.show_through(ch, thing, side);
            } else {
                self.see_through.characters[i] = None;
            }
        }
    }

    fn show_through(&mut self, ch: Character, mut thing: SeeThrough, side: [f32; 2]) {
        thing.alpha = alpha([self.mem.get(ch.front_x()), self.mem.get(ch.front_y())], side, thing.least);
        self.mem[ch.alpha()] = thing.alpha;
        self.see_through.characters[ch.number() as usize] = Some(thing);
    }
}

// ---- what the scripts ask for

impl Game {
    /// Makes a character as solid as the camera needs it, but not less than `least`.  Scripts do this in every
    /// frame, because characters can turn.
    pub fn see_through_set(&mut self, character: i32, least: i32) {
        if (0..MAX_CHARACTER as i32).contains(&character) {
            let script = self.object.main_character_script_start[character as usize];
            let thing = SeeThrough { script, least: least.clamp(0, 255) as u8, alpha: 0 };
            self.show_through(Character::nth(character as u32), thing, self.display.map_side_xy);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_depends_on_the_camera() {
        // The right side is x, so the camera looks along y
        let side = [1.0, 0.0];
        assert_eq!(alpha([0.0, 1.0], side, 64), 255);
        assert_eq!(alpha([1.0, 0.0], side, 64), 192);
        assert_eq!(alpha([0.0, -1.0], side, 64), 64);
        assert_eq!(alpha([0.0, -1.0], side, 128), 128);
        // From the other side it's the other way around
        assert_eq!(alpha([0.0, 1.0], [-1.0, 0.0], 64), 64);
    }
}
