// SoulFu - 3D Rogue-like dungeon crawler
// Copyright (C) 2007 Aaron Bishop
// Free software under the GNU General Public License, version 3 or later.  See main.rs.

//! The color of the light in a room.
//!
//! Rooms only know how bright each of their corners is.  Here that becomes a color: warm sun and cool shadows in the
//! town, and a tone for each area below the ground.  Black stays black, and the brightest places stay as they are.

use crate::prelude::*;

/// How much red, green and blue each area gets, where the light is neither dark nor bright.
const AREA_TONES: [[i32; 3]; 7] = [
    [14, 5, -6],   // Cellar
    [-6, 12, 8],   // Sewers
    [-7, 6, 19],   // Caves
    [10, 5, -2],   // Upper dungeon
    [4, -3, 14],   // Lower dungeon
    [19, 6, -9],   // Mines
    [-10, -2, 23], // Abyss
];
/// Between shadow and sun
const SUNLIGHT: i32 = 168;
/// How far the light of lava goes up
const GLOW_HEIGHT: f32 = 8.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RoomLight {
    White,
    Town,
    Below {
        tone: [i32; 3],
        /// How high the lava is, if there's any
        lava: Option<f32>,
    },
}

impl RoomLight {
    pub fn new(flags: u8, level: u8, area: u8, lava: Option<f32>) -> RoomLight {
        if flags & MAP_ROOM_FLAG_OUTSIDE != 0 {
            return if flags & MAP_ROOM_FLAG_TOWN != 0 { RoomLight::Town } else { RoomLight::White };
        }
        let tone = usize::from(area).checked_sub(1).and_then(|area| AREA_TONES.get(area));
        match tone.filter(|_| level > 0) {
            Some(tone) => RoomLight::Below { tone: *tone, lava },
            None => RoomLight::White,
        }
    }

    /// The color for a brightness, at a height.
    pub fn color(self, brightness: u8, height: f32) -> [u8; 3] {
        let value = brightness as i32;
        let color = match self {
            RoomLight::White => [value; 3],
            RoomLight::Town => {
                let shade = value * (SUNLIGHT - value).max(0) / 640;
                let sun = (value - SUNLIGHT).max(0);
                [value + sun / 7 - shade / 3, value + shade / 3, value + shade - sun / 6]
            }
            RoomLight::Below { tone, lava } => {
                let glow = lava.map_or(0, |lava| glow(height - lava));
                let glow = [glow, glow / 3, -glow / 4];
                // It's the strongest in the middle, and nothing for black and white
                let strength = value * (255 - value);
                std::array::from_fn(|i| value + (tone[i] + glow[i]) * strength / 16256)
            }
        };
        color.map(|channel| channel.clamp(0, 255) as u8)
    }
}

/// How strong the light of lava is, at a height above it.
fn glow(height: f32) -> i32 {
    if (-1.0..GLOW_HEIGHT).contains(&height) {
        ((GLOW_HEIGHT - height.max(0.0)) * 4.0) as i32
    } else {
        0
    }
}

impl Game {
    /// The light of the current room.
    pub fn room_light(&self) -> RoomLight {
        let room = self.map.map_current_room;
        if room >= self.map.num_map_room {
            return RoomLight::White;
        }
        let data = MAP_ROOM_DATA + room as u32 * 40;
        let lava = (self.room.room_water_type == WATER_TYPE_LAVA).then_some(self.room.room_water_level);
        RoomLight::new(self.mem[data + 13], self.mem[data + 12], self.mem[data + 31], lava)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELLAR: u8 = 1;
    const MINES: u8 = 6;

    #[test]
    fn each_place_has_its_light() {
        assert_eq!(RoomLight::new(MAP_ROOM_FLAG_TOWN | MAP_ROOM_FLAG_OUTSIDE, 0, 0, None), RoomLight::Town);
        assert_eq!(RoomLight::new(MAP_ROOM_FLAG_OUTSIDE, 3, CELLAR, None), RoomLight::White);
        assert_eq!(RoomLight::new(0, 0, CELLAR, None), RoomLight::White);
        assert_eq!(RoomLight::new(0, 1, 0, None), RoomLight::White);
        assert_eq!(RoomLight::new(0, 1, 200, None), RoomLight::White);
        assert_eq!(RoomLight::new(0, 1, CELLAR, None), RoomLight::Below { tone: [14, 5, -6], lava: None });
    }

    #[test]
    fn black_and_white_keep_their_color_below_the_ground() {
        for area in 1..=7 {
            let light = RoomLight::new(0, 1, area, Some(0.0));
            assert_eq!((light.color(0, 0.0), light.color(255, 0.0)), ([0; 3], [255; 3]));
        }
        assert_eq!(RoomLight::White.color(77, 0.0), [77; 3]);
    }

    #[test]
    fn the_town_has_warm_sun_and_cool_shadows() {
        assert_eq!(RoomLight::Town.color(168, 0.0), [168; 3]);
        let [r, _, b] = RoomLight::Town.color(230, 0.0);
        assert!(r > 230 && b < 230);
        let [r, g, b] = RoomLight::Town.color(84, 0.0);
        assert!(r < 84 && g > 84 && b > g);
    }

    #[test]
    fn lava_glows_on_what_is_near() {
        let light = RoomLight::new(0, 1, MINES, Some(-10.0));
        let without = RoomLight::new(0, 1, MINES, None).color(128, 0.0);
        assert_eq!(light.color(128, 0.0), without);
        let near = light.color(128, -10.0);
        assert!(near[0] > without[0] && near[2] < without[2]);
        assert_eq!(light.color(128, -12.0), without);
    }
}
